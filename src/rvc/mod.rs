//! RVC v2 ile gerçek zamanlı ses dönüştürme (ekran kartında: Windows'ta DirectML, Linux'ta Vulkan üzerinden WebGPU).
//!
//! Beatrice'ten farkı: hazır model çok, ama gecikmesi yüksek ve ekran kartı ister. Ayrı bir iş parçacığında
//! 60 ms'lik bloklarla çalışır:
//! 1. Son 1 sn'lik giriş 16 kHz'e indirilir; HuBERT ile "ne söylendiği" çıkarılır (20 ms'de bir, 768 sayı).
//! 2. Perde, RMVPE ağıyla 10 ms'de bir bulunur; kısa boşlukları doldurulur ve **sabit** bir aralık kadar kaydırılır: konuşanın
//!    ortalama perdesi hedefe denk gelir, tonlaması (bağırması dâhil) olduğu gibi kalır.
//! 3. RVC ağı bunlardan modelin sesini üretir: kodlayıcı bütün pencereyi görür (kısa görürse sözcükler bozulur), ses
//!    yalnızca sondan üretilir.
//! 4. Çıkışın düzeyi girişinkine eşitlenir (40 ms'lik pencereyle), bloklar SOLA ile (en benzer konumda çapraz
//!    geçiş) birleştirilir.
//!
//! Bütün uzunluklar sabittir: ekran kartı çizgeyi bir kez hazırlar, her blok çok daha hızlı biter. Üretecin
//! çizgesi (`rvc*.onnx`) ağırlıksızdır; ağırlıklar kullanıcının `.pth` dosyasından (`pth`) okunup eklenir.
//!
//! ONNX Runtime, ekran kartı kitaplığı, `hubert_fp16.onnx` ve `rmvpe.onnx` uygulamayla gelmez: isteyen "RVC desteği"ni kurar (`DESTEK`).

pub(crate) mod perde;
pub(crate) mod pth;

use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

const SR: usize = 48_000;
/// 10 ms: üretecin adımı
const FRAME: usize = SR / 100;
const BLOK: usize = 6 * FRAME;
/// Bir bloğun maliyeti uzunluğuna neredeyse bağlı değildir: 60 ms'ye yetişemeyen kartta blok buna kadar uzar
/// (gecikme artar, ses kesilmez). Üretecin sol bağlamı `T` içinden gider; daha uzunu sesi bozar.
const EN_COK_BLOK: usize = 12 * FRAME;
/// HuBERT penceresi
const GECMIS: usize = 100 * FRAME;
/// HuBERT'in bu pencereden verdiği 10 ms'lik kare sayısı (sonda 20 ms sağ pay kalır); kodlayıcı hepsini görür.
const KARE: usize = ((GECMIS / 3 - 400) / 320 + 1) * 2;
const GECIS: usize = 2 * FRAME;
const ARAMA: usize = FRAME;
/// Sese çevrilen kare sayısı: şablonlar `KARE` ve bu uzunlukla üretildi.
const T: usize = 24;
/// RMVPE'nin gördüğü kare sayısı (32'nin katı); ilk `PERDE_SOL` karenin solu eksik olduğundan kullanılmaz.
const PERDE: usize = 32;
const PERDE_SOL: usize = 8;
const PAY: usize = FRAME * 2;
const EN_COK_PAY: usize = 12 * FRAME;
/// Bunun altı sessizlik sayılır (−80 dBFS): ekran kartı boşuna çalıştırılmaz.
const SESSIZ: f32 = 1e-4;

/// RVC desteğinin dosyaları ve boyutları
#[cfg(windows)]
pub const DESTEK: [(&str, u64); 4] =
    [("DirectML.dll", 18_527_776), ("onnxruntime.dll", 17_328_152), ("hubert_fp16.onnx", 189_002_832), ("rmvpe.onnx", 95_182_144)];
#[cfg(not(windows))]
pub const DESTEK: [(&str, u64); 4] =
    [("libonnxruntime_providers_webgpu.so", 17_387_560), ("libonnxruntime.so", 34_824_680), ("hubert_fp16.onnx", 189_002_832), ("rmvpe.onnx", 95_182_144)];

const ORT: &str = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };

/// Destek dosyaları eksiksiz mi?
pub fn kurulu(klasor: &Path) -> bool {
    DESTEK.iter().all(|(ad, n)| std::fs::metadata(klasor.join(ad)).is_ok_and(|m| m.len() == *n))
}

const TELEMETRI: &str = "ORT_DISABLE_TELEMETRY";

/// ONNX Runtime'ın Linux derlemesi ve WebGPU eklentisi açılışta Microsoft'a kullanım verisi gönderir ve kalıcı bir cihaz
/// kimliği yazar; `with_telemetry(false)` bunun yalnızca bir bölümünü kapatır. Hepsini kapatan bu değişken kitaplıklar
/// yüklenmeden konmalıdır. Başka iş parçacığı yokken, programın en başında çağrılır; çağrılmadıysa Linux'ta RVC açılmaz.
pub fn telemetri_kapat() {
    std::env::set_var(TELEMETRI, "1");
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ───────────────────────────── Çalışma ortamı ─────────────────────────────

struct Ortam {
    env: ort::environment::Environment,
    hubert: Mutex<Session>,
    rmvpe: Mutex<Session>,
}

/// Kitaplıklar süreç boyunca yüklü kalır; ağlar yalnızca bir RVC sesi açıkken ekran kartında yer tutar.
static ORTAM: Mutex<(Option<ort::environment::Environment>, Weak<Ortam>)> = Mutex::new((None, Weak::new()));

/// Linux'ta ekran kartı WebGPU eklentisiyle (Vulkan; NVIDIA, AMD ve Intel) kullanılır. Windows'ta yalnızca ölçüm için:
/// destek klasöründe eklenti varsa testler onu dener.
#[cfg(any(not(windows), test))]
mod webgpu {
    use super::*;
    use ort::environment::Environment;
    use ort::memory::DeviceType;

    pub const EKLENTI: &str = if cfg!(windows) { "onnxruntime_providers_webgpu.dll" } else { "libonnxruntime_providers_webgpu.so" };
    const AD: &str = "WebGpuExecutionProvider";

    pub fn yukle(env: &Environment, klasor: &Path) -> Result<(), String> {
        env.register_ep_library("gos-webgpu", klasor.join(EKLENTI)).map_err(err)?;
        #[cfg(test)]
        for d in env.devices() {
            let h = d.hardware_device();
            println!("aygıt: {:?} {:?} {:?} {}", d.ep(), h.ty(), h.vendor(), h.id());
        }
        Ok(())
    }

    /// Eklenti yüklendi mi (yüklendiyse DirectML yerine o kullanılır)
    #[cfg(windows)]
    pub fn var(env: &Environment) -> bool {
        env.devices().any(|d| d.ep().is_ok_and(|e| e == AD))
    }

    pub fn oturum(env: &Environment, b: ort::session::builder::SessionBuilder) -> Result<ort::session::builder::SessionBuilder, String> {
        // Kart verilmezse ONNX Runtime sessizce işlemciye düşer; orada bu ağlar gerçek zamana yetişmez.
        let kart = env.devices().find(|d| d.ep().is_ok_and(|e| e == AD) && d.hardware_device().ty() == DeviceType::GPU);
        // Fiziksel kartı bu aygıt değil, eklentinin kendisi seçer: iki kartlı dizüstünde güçlü olanı istenir.
        // Windows'taki ölçüm de Linux'un yolundan (Vulkan) yapılır.
        let secenek = [("powerPreference", "high-performance"), ("dawnBackendType", "Vulkan")].map(|(a, d)| (format!("{AD}.{a}"), d.to_string()));
        b.with_devices([kart.ok_or("Vulkan destekleyen bir ekran kartı bulunamadı")?], Some(&secenek)).map_err(err)
    }
}

/// DirectML.dll'yi tam yoluyla önceden yükler; yoksa Windows'un eski sürümü bulunabilir.
#[cfg(windows)]
fn directml_yukle(p: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(ad: *const u16) -> *mut std::ffi::c_void;
    }
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    // Bilerek bırakılır: süreç boyunca yüklü kalır.
    (!unsafe { LoadLibraryW(w.as_ptr()) }.is_null()).then_some(()).ok_or_else(|| "DirectML.dll yüklenemedi".into())
}

#[cfg(not(windows))]
fn oturum(env: &ort::environment::Environment) -> Result<ort::session::builder::SessionBuilder, String> {
    webgpu::oturum(env, Session::builder(env).map_err(err)?.with_optimization_level(GraphOptimizationLevel::All).map_err(err)?)
}

#[cfg(windows)]
fn oturum(env: &ort::environment::Environment) -> Result<ort::session::builder::SessionBuilder, String> {
    #[cfg(test)]
    if webgpu::var(env) {
        return webgpu::oturum(env, Session::builder(env).map_err(err)?.with_optimization_level(GraphOptimizationLevel::All).map_err(err)?);
    }
    let ep = ort::ep::DirectML::default().with_performance_preference(ort::ep::directml::PerformancePreference::HighPerformance);
    Session::builder(env)
        .map_err(err)?
        .with_memory_pattern(false)
        .map_err(err)?
        .with_parallel_execution(false)
        .map_err(err)?
        .with_execution_providers([ep.build().error_on_failure()])
        .map_err(err)?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(err)
}

fn ortam(klasor: &Path) -> Result<Arc<Ortam>, String> {
    // Windows'taki WebGPU ölçümü başka bir ONNX Runtime sürümü ister (1.32.0; eklenti 1.24.4'te çöküyor).
    let olcum = cfg!(all(test, windows)) && klasor.join("onnxruntime_providers_webgpu.dll").is_file();
    if !olcum && !kurulu(klasor) {
        return Err("RVC desteği kurulu değil".into());
    }
    if (olcum || cfg!(not(windows))) && std::env::var_os(TELEMETRI).is_none_or(|v| v != "1") {
        return Err("ONNX Runtime'ın veri göndermesi kapatılmamış".into());
    }
    let mut g = ORTAM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(o) = g.1.upgrade() {
        return Ok(o);
    }
    let env = match &g.0 {
        Some(e) => e.clone(),
        None => {
            #[cfg(windows)]
            directml_yukle(&klasor.join("DirectML.dll"))?;
            let e = ort::init_from(klasor.join(ORT)).map_err(err)?.with_name("gos").with_telemetry(false).build().map_err(err)?;
            #[cfg(any(not(windows), test))]
            if klasor.join(webgpu::EKLENTI).is_file() {
                webgpu::yukle(&e, klasor)?;
            }
            g.0 = Some(e.clone());
            e
        }
    };
    let hubert = oturum(&env)?
        .with_dimension_override("n", (GECMIS / 3) as i64)
        .map_err(err)?
        .commit_from_file(klasor.join("hubert_fp16.onnx"))
        .map_err(err)?;
    let rmvpe = oturum(&env)?.commit_from_file(klasor.join("rmvpe.onnx")).map_err(err)?;
    let o = Arc::new(Ortam { env, hubert: Mutex::new(hubert), rmvpe: Mutex::new(rmvpe) });
    o.icerik(vec![0.0; GECMIS / 3])?;
    o.perde(&[0.0; GECMIS / 3])?;
    g.1 = Arc::downgrade(&o);
    Ok(o)
}

impl Ortam {
    fn icerik(&self, x16: Vec<f32>) -> Result<Vec<f32>, String> {
        let mut s = self.hubert.lock().unwrap();
        let t = Tensor::from_array(([1usize, x16.len()], x16)).map_err(err)?;
        let o = s.run(ort::inputs![t]).map_err(err)?;
        let (b, v) = o[0].try_extract_tensor::<f32>().map_err(err)?;
        if b[..] != [1, (KARE / 2) as i64, 768] {
            return Err("HuBERT beklenmeyen boyutta çıktı verdi".into());
        }
        Ok(v.to_vec())
    }

    /// Son `PERDE` karenin perdesi (Hz, 0 = ötümsüz). `i`. değer, sondan `PERDE - 1 - i` kare önceki ânın perdesidir.
    fn perde(&self, x16: &[f32]) -> Result<[f32; PERDE], String> {
        let x = x16[x16.len() - (PERDE - 1) * 160..].to_vec();
        let mut s = self.rmvpe.lock().unwrap();
        let o = s.run(ort::inputs![Tensor::from_array(([1usize, x.len()], x)).map_err(err)?]).map_err(err)?;
        let (_, v) = o[0].try_extract_tensor::<f32>().map_err(err)?;
        let f: [f32; PERDE] = v.try_into().map_err(|_| "RMVPE beklenmeyen boyutta çıktı verdi")?;
        Ok(f.map(|f| if f.is_finite() { f } else { 0.0 }))
    }
}

// ───────────────────────────── Üreteç ─────────────────────────────

fn varint(o: &mut Vec<u8>, mut v: u64) {
    while v >= 128 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}

fn varint_boy(v: u64) -> usize {
    (64 - (v | 1).leading_zeros() as usize).div_ceil(7)
}

/// Şablonun sonuna ağırlıkları ekler. Protobuf'ta art arda yazılan aynı alanlar birleşir; bu yüzden şablonu
/// çözmeye gerek kalmaz: ModelProto.graph (7) → GraphProto.initializer (5) → TensorProto.
fn model_yap(sablon: &[u8], p: &pth::Pth) -> Vec<u8> {
    let bayt: usize = p.agirlik.values().map(|t| t.veri.len() * 4 + 256).sum();
    let mut m = Vec::with_capacity(sablon.len() + bayt);
    m.extend_from_slice(sablon);
    for (ad, t) in &p.agirlik {
        let mut bas = Vec::new();
        for b in &t.boyut {
            bas.push(1 << 3);
            varint(&mut bas, *b as u64);
        }
        bas.extend([2 << 3, 1]); // FLOAT
        let ad = format!("n.{ad}");
        bas.push(8 << 3 | 2);
        varint(&mut bas, ad.len() as u64);
        bas.extend(ad.as_bytes());
        bas.push(9 << 3 | 2);
        let veri = t.veri.len() as u64 * 4;
        varint(&mut bas, veri);
        let tensor = bas.len() as u64 + veri;
        m.push(7 << 3 | 2);
        varint(&mut m, 1 + varint_boy(tensor) as u64 + tensor);
        m.push(5 << 3 | 2);
        varint(&mut m, tensor);
        m.extend(bas);
        t.veri.iter().for_each(|v| m.extend(v.to_le_bytes()));
    }
    m
}

/// Olağan blok süresinin yürüyen ortalaması (sn). Üst sınır, tek bir takılmanın bloğu kalıcı olarak uzatmasını önler.
fn olagan_yeni(olagan: f32, sure: f32) -> f32 {
    olagan + 0.1 * (sure.min(EN_COK_BLOK as f32 / SR as f32) - olagan)
}

/// `sure` sn'de işlenen bir blok için gereken uzunluk: beşte bir pay kalır. 20 ms'nin katıdır (HuBERT'in adımı).
fn blok_sec(sure: f32) -> usize {
    ((sure * SR as f32 / 0.8 / (2 * FRAME) as f32).ceil() as usize * 2 * FRAME).clamp(BLOK, EN_COK_BLOK)
}

struct Uretec {
    s: Session,
    hiz: usize,
    rng: Rng,
    /// Ağın rastgelelik girdileri (`[192, KARE]` ve `[T · kare boyu]`). Sesle birlikte kayar: bir an her blokta aynı
    /// rastgelelikle üretilir, bloklar daha iyi birleşir.
    rnd: Vec<f32>,
    gur: Vec<f32>,
}

impl Uretec {
    fn ac(o: &Ortam, yol: &Path) -> Result<Uretec, String> {
        let p = pth::oku(&std::fs::read(yol).map_err(|e| format!("Model okunamadı: {e}"))?)?;
        let sablon: &[u8] = match p.hiz {
            32_000 => include_bytes!("rvc32k.onnx"),
            40_000 => include_bytes!("rvc40k.onnx"),
            _ => include_bytes!("rvc48k.onnx"),
        };
        let m = model_yap(sablon, &p);
        let hiz = p.hiz as usize;
        drop(p);
        let s = oturum(&o.env)?.commit_from_memory(&m).map_err(|e| format!("Model açılamadı: {e}"))?;
        let mut rng = Rng(0x2545_F491_4F6C_DD1D);
        let mut g = |n: usize| (0..n).map(|_| rng.normal()).collect::<Vec<f32>>();
        let (rnd, gur) = (g(192 * KARE), g(T * hiz / 100));
        let mut u = Uretec { s, hiz, rng, rnd, gur };
        u.uret(&[0.0; KARE * 768], &[0.0; KARE], BLOK)?;
        Ok(u)
    }

    /// İçerik ve perde (Hz, 0 = ötümsüz) → son `T` karenin sesi, modelin örnekleme hızında
    fn uret(&mut self, icerik: &[f32], perde: &[f32; KARE], blok: usize) -> Result<Vec<f32>, String> {
        let n = T * self.hiz / 100;
        for k in self.rnd.chunks_mut(KARE).chain([&mut self.gur[..]]) {
            let yeni = k.len() - if k.len() == KARE { blok / FRAME } else { blok / FRAME * self.hiz / 100 };
            k.copy_within(k.len() - yeni.., 0);
            k[yeni..].iter_mut().for_each(|v| *v = self.rng.normal());
        }
        let t = |b: Vec<usize>, v: Vec<f32>| Tensor::from_array((b, v)).map_err(err);
        let o = self
            .s
            .run(ort::inputs![
                "phone" => t(vec![1, KARE, 768], icerik.to_vec())?,
                "pitch" => Tensor::from_array(([1usize, KARE], perde.map(kaba).to_vec())).map_err(err)?,
                "pitchf" => t(vec![1, T], perde[KARE - T..].to_vec())?,
                "sid" => Tensor::from_array(([1usize], vec![0i64])).map_err(err)?,
                "rnd" => t(vec![1, 192, KARE], self.rnd.clone())?,
                "gur" => t(vec![1, n], self.gur.clone())?,
            ])
            .map_err(err)?;
        let (_, v) = o[0].try_extract_tensor::<f32>().map_err(err)?;
        if v.len() != n || v.iter().any(|x| !x.is_finite()) {
            return Err("Model geçersiz ses üretti".into());
        }
        Ok(v.to_vec())
    }
}

/// xorshift64 ve Box–Muller
struct Rng(u64);
impl Rng {
    fn uni(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 + 0.5) / (1u64 << 24) as f32
    }
    fn normal(&mut self) -> f32 {
        let (u, v) = (self.uni(), self.uni());
        (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
    }
}

/// RVC'nin kaba perde kodu (1..255, mel ölçeğinde)
fn kaba(f0: f32) -> i64 {
    let mel = |f: f32| 1127.0 * (1.0 + f / 700.0).ln();
    if f0 <= 0.0 {
        return 1;
    }
    (((mel(f0) - mel(50.0)) * 254.0 / (mel(1100.0) - mel(50.0)) + 1.0).round() as i64).clamp(1, 255)
}

/// Pencereli sinc ile hız değiştirme (katsayılar bir kez hesaplanır; oran küçük bir kesirdir)
struct Hiz {
    /// Çıkıştaki her `L` örnek için süzgeç
    h: Vec<Vec<f32>>,
    m: usize,
}

const YARI: usize = 16;

impl Hiz {
    /// `giris`·L/M = `cikis`
    fn new(giris: usize, cikis: usize) -> Hiz {
        let g = (1..=giris.min(cikis)).rev().find(|d| giris % d == 0 && cikis % d == 0).unwrap();
        let (l, m) = (cikis / g, giris / g);
        let kes = (l as f64 / m as f64).min(1.0) * 0.95;
        let yari = (YARI as f64 / kes).ceil() as isize;
        let h = (0..l)
            .map(|i| {
                let t = (i * m % l) as f64 / l as f64;
                let mut s: Vec<f64> = (1 - yari..=yari)
                    .map(|k| {
                        let d = k as f64 - t;
                        let x = std::f64::consts::PI * d * kes;
                        let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                        sinc * (0.5 + 0.5 * (std::f64::consts::PI * d / yari as f64).cos())
                    })
                    .collect();
                let top: f64 = s.iter().sum();
                s.iter_mut().for_each(|v| *v /= top);
                s.into_iter().map(|v| v as f32).collect()
            })
            .collect();
        Hiz { h, m }
    }
    fn run(&self, x: &[f32]) -> Vec<f32> {
        let l = self.h.len();
        if l == 1 && self.m == 1 {
            return x.to_vec();
        }
        (0..x.len() * l / self.m)
            .map(|i| {
                let h = &self.h[i % l];
                let bas = (i * self.m / l) as isize + 1 - (h.len() / 2) as isize;
                h.iter().enumerate().map(|(k, h)| h * x[(bas + k as isize).clamp(0, x.len() as isize - 1) as usize]).sum()
            })
            .collect()
    }
}

// ───────────────────────────── Perde ve düzey ─────────────────────────────

/// Konuşanın ortalama perdesi (log2 Hz). İlk konuşmada öğrenilir, sonra çok yavaş değişir: hızlı izlenirse
/// bağırınca ya da heyecanlanınca kaydırma değişir, ses birkaç saniyede geri aşağı çekilir.
struct Konusan {
    log: f32,
    n: u32,
}

/// Başlangıç tahmininin (~140 Hz) ağırlığı, öğrenme süresi ve sonrasındaki hız (10 ms'lik ötümlü kare)
const ONSEL: u32 = 30;
const OGRENME: u32 = 400;
const YAVAS: f32 = 1.0 / 12_000.0;

/// Ses ya da model değişince yeniden öğrenilmesin diye uygulama açık kaldıkça saklanır.
static KONUSAN: Mutex<Konusan> = Mutex::new(Konusan { log: 7.13, n: 0 });

impl Konusan {
    fn ekle(&mut self, f: f32) {
        let l = f.log2().clamp(self.log - 1.0, self.log + 1.0);
        let hiz = if self.n < OGRENME { 1.0 / (self.n + ONSEL + 1) as f32 } else { YAVAS };
        self.log += hiz * (l - self.log);
        self.n = (self.n + 1).min(OGRENME);
    }
}

/// Perdesi bulunamayan kareler, ~150 ms içinde perdeli bir kare varsa aradan doldurulur: yoksa üreteç o anda
/// fısıltıya düşer ve ses pürüzlü çıkar. Uzun sessizlikler 0 kalır.
fn perde_doldur(f: &[f32], y: &mut [f32]) {
    const EN_UZAK: usize = 15;
    let mut once: Option<usize> = None;
    for k in 0..f.len() {
        if f[k] > 0.0 {
            once = Some(k);
            y[k] = f[k];
            continue;
        }
        let sol = once.filter(|s| k - s <= EN_UZAK);
        let sag = (k + 1..f.len().min(k + 1 + EN_UZAK)).find(|s| f[*s] > 0.0);
        y[k] = match (sol, sag) {
            (Some(a), Some(b)) => f[a] + (f[b] - f[a]) * (k - a) as f32 / (b - a) as f32,
            (Some(a), None) => f[a],
            (None, Some(b)) => f[b],
            (None, None) => 0.0,
        };
    }
}

/// `y[bas..]` bölümünün düzeyini girişinkine eşitler; `x[kay + i]`, `y[i]` ile aynı andır. Düzey 40 ms'lik pencereyle
/// ölçülür, kazanç aradan doldurulur: daha kısa pencere perdenin kendi titreşimini izleyip sese pürüz bindirir.
fn duzey_esitle(x: &[f32], kay: usize, y: &mut [f32], bas: usize) {
    let rms = |s: &[f32], orta: usize| {
        let s = &s[orta.saturating_sub(2 * FRAME)..(orta + 2 * FRAME).min(s.len())];
        (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
    };
    let n = (y.len() - bas) / FRAME;
    let g: Vec<f32> = (0..=n).map(|i| bas + i * FRAME).map(|o| (rms(x, kay + o) / rms(y, o).max(1e-3)).min(4.0)).collect();
    for (i, v) in y[bas..].iter_mut().enumerate() {
        let (k, t) = ((i / FRAME).min(n - 1), i as f32 / FRAME as f32);
        *v *= g[k] + (g[k + 1] - g[k]) * (t - k as f32).min(1.0);
    }
}

// ───────────────────────────── Akış ─────────────────────────────

/// Seçilen RVC sesi
#[derive(Clone, Debug, PartialEq)]
pub struct Ses {
    /// RVC desteğinin klasörü
    pub destek: PathBuf,
    /// `.pth`
    pub model: PathBuf,
    /// Hedef ortalama perde (Hz); 0 = konuşanın kendi perdesi
    pub perde: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Durum {
    Yukleniyor,
    Hazir,
    Hata,
}

struct Ortak {
    giris: Mutex<VecDeque<f32>>,
    var: Condvar,
    cikis: Mutex<VecDeque<f32>>,
    dur: AtomicBool,
    durum: Mutex<Durum>,
    /// Hedef perde (f32 bitleri): konuşurken değiştirilebilir
    perde: AtomicU32,
    /// Son bloğun süresi (µs)
    sure: AtomicU32,
    /// Blok uzunluğu (örnek)
    blok: AtomicU32,
}

/// Mikrofon iş parçacığındaki uç. Model hazır değilken ya da yetişemezken sessizlik verir: gerçek ses sızmaz.
pub struct Akis {
    o: Arc<Ortak>,
    dolu: bool,
    bekle: usize,
    pay: usize,
    kazanc: f32,
    son: f32,
    pub kesinti: u32,
    /// Son 5 sn'de kuyrukta en az kalan örnek: fazlaysa sessiz bir yerde atılıp gecikme geri alınır
    en_az: usize,
    sayac: usize,
    at: usize,
}

impl Akis {
    pub fn start(v: Ses) -> Akis {
        let o = Arc::new(Ortak {
            giris: Mutex::new(VecDeque::with_capacity(SR)),
            var: Condvar::new(),
            cikis: Mutex::new(VecDeque::with_capacity(SR)),
            dur: AtomicBool::new(false),
            durum: Mutex::new(Durum::Yukleniyor),
            sure: AtomicU32::new(0),
            blok: AtomicU32::new(BLOK as u32),
            perde: AtomicU32::new(v.perde.to_bits()),
        });
        let o2 = o.clone();
        let _ = std::thread::Builder::new().name("rvc".into()).spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| isci(&o2, &v)));
            if let Err(e) = r.unwrap_or_else(|_| Err("RVC beklenmedik şekilde durdu".into())) {
                eprintln!("RVC sesi: {e}");
                *o2.durum.lock().unwrap_or_else(|e| e.into_inner()) = Durum::Hata;
            }
        });
        Akis { o, dolu: false, bekle: 0, pay: PAY, kazanc: 0.0, son: 0.0, kesinti: 0, en_az: usize::MAX, sayac: 0, at: 0 }
    }

    pub fn durum(&self) -> Durum {
        self.o.durum.lock().unwrap_or_else(|e| e.into_inner()).to_owned()
    }
    pub fn set_perde(&self, hz: f32) {
        self.o.perde.store(hz.to_bits(), Ordering::Relaxed);
    }
    /// Son bloğun çevrilme süresi
    #[cfg(test)]
    fn blok_ms(&self) -> f32 {
        self.o.sure.load(Ordering::Relaxed) as f32 / 1e3
    }

    pub fn process(&mut self, x: &mut [f32]) {
        if self.durum() != Durum::Hazir {
            x.fill(0.0);
            return;
        }
        {
            let mut q = self.o.giris.lock().unwrap();
            q.extend(x.iter());
            let fazla = q.len().saturating_sub(SR / 2);
            q.drain(..fazla);
        }
        self.o.var.notify_one();
        let mut c = self.o.cikis.lock().unwrap();
        let blok = self.o.blok.load(Ordering::Relaxed) as usize;
        if !self.dolu && c.len() >= blok {
            self.dolu = true;
            // Takılmadan sonra birikeni at: gecikme büyümesin.
            let fazla = c.len() - blok;
            c.drain(..fazla);
            self.bekle = self.pay;
        }
        if self.at > 0 && self.dolu {
            let n = c.iter().take(self.at.min(c.len())).take_while(|v| v.abs() < 1e-3).count();
            c.drain(..n);
            self.at -= n;
        }
        for v in x.iter_mut() {
            let s = if !self.dolu || self.bekle > 0 {
                self.bekle = self.bekle.saturating_sub(1);
                None
            } else {
                let s = c.pop_front();
                if s.is_none() {
                    self.dolu = false;
                    self.kesinti += 1;
                    self.pay = (self.pay + FRAME).min(EN_COK_PAY);
                }
                s
            };
            // Kesintide ve dönüşte ~5 ms'lik yumuşak geçiş
            *v = match s {
                Some(s) => {
                    self.kazanc = (self.kazanc + 1.0 / 240.0).min(1.0);
                    self.son = s;
                    s * self.kazanc
                }
                None => {
                    self.kazanc = (self.kazanc - 1.0 / 240.0).max(0.0);
                    self.son * self.kazanc
                }
            };
        }
        if !self.dolu || self.bekle > 0 {
            (self.en_az, self.sayac, self.at) = (usize::MAX, 0, 0);
            return;
        }
        self.en_az = self.en_az.min(c.len());
        self.sayac += x.len();
        if self.sayac >= 5 * SR {
            self.at = self.en_az.saturating_sub(PAY);
            self.pay = (self.pay - FRAME / 4).max(PAY);
            (self.en_az, self.sayac) = (usize::MAX, 0);
        }
    }
}

impl Drop for Akis {
    fn drop(&mut self) {
        self.o.dur.store(true, Ordering::Relaxed);
        self.o.var.notify_all();
    }
}

fn isci(o: &Ortak, v: &Ses) -> Result<(), String> {
    let ort = ortam(&v.destek)?;
    let mut uretec = Uretec::ac(&ort, &v.model)?;
    let (asagi, yukari) = (Hiz::new(SR, 16_000), Hiz::new(uretec.hiz, SR));
    let mut h = vec![0f32; GECMIS];
    let mut f0 = [0f32; GECMIS / FRAME];
    let mut dolu = f0;
    let mut kuyruk = [0f32; GECIS];
    let mut sessiz = usize::MAX;
    // Bir bloğun olağan süresi (sn)
    let mut olagan = f32::MAX;
    for _ in 0..4 {
        let t = Instant::now();
        ort.icerik(asagi.run(&h))?;
        ort.perde(&asagi.run(&h))?;
        uretec.uret(&[0.0; KARE * 768], &[0.0; KARE], BLOK)?;
        olagan = olagan.min(t.elapsed().as_secs_f32());
    }
    olagan = olagan.min(EN_COK_BLOK as f32 / SR as f32);
    let mut blok = blok_sec(olagan);
    o.blok.store(blok as u32, Ordering::Relaxed);
    let gec: Vec<f32> = (0..GECIS).map(|i| 0.5 - 0.5 * (std::f32::consts::PI * (i as f32 + 0.5) / GECIS as f32).cos()).collect();
    let bas = KARE - T;
    *o.durum.lock().unwrap() = Durum::Hazir;
    loop {
        // Kart konuşurken açılıştakinden yavaş çıktıysa
        if blok_sec(olagan) > blok {
            blok = blok_sec(olagan);
            o.blok.store(blok as u32, Ordering::Relaxed);
        }
        {
            let mut q = o.giris.lock().unwrap();
            while q.len() < blok {
                if o.dur.load(Ordering::Relaxed) {
                    return Ok(());
                }
                q = o.var.wait_timeout(q, Duration::from_millis(100)).unwrap().0;
            }
            h.copy_within(blok.., 0);
            h[GECMIS - blok..].iter_mut().zip(q.drain(..blok)).for_each(|(a, b)| *a = b);
        }
        let t0 = Instant::now();
        f0.copy_within(blok / FRAME.., 0);
        f0[(GECMIS - blok) / FRAME..].fill(0.0);
        // Üretecin gördüğü bölüm bütünüyle sessizse ekran kartını çalıştırma.
        let yeni_sessiz = h[GECMIS - blok..].iter().all(|v| v.abs() < SESSIZ);
        sessiz = if yeni_sessiz { sessiz.saturating_add(blok) } else { 0 };
        if sessiz >= (T + 2) * FRAME {
            kuyruk.fill(0.0);
            // Sessizlik de işlenmiş ses kadar geç verilir; yoksa konuşma başlayınca ilk blok geç kalırdı.
            std::thread::sleep(Duration::from_secs_f32(olagan.min(blok as f32 / SR as f32)));
            o.cikis.lock().unwrap().extend(std::iter::repeat_n(0f32, blok));
            continue;
        }
        let x16 = asagi.run(&h);
        let f = ort.perde(&x16)?;
        // f[i], karenin başındaki perdedir; sonuncusu pencerenin bitimine denk gelir.
        f0[GECMIS / FRAME + 1 - PERDE + PERDE_SOL..].copy_from_slice(&f[PERDE_SOL..PERDE - 1]);
        let icerik = ort.icerik(x16)?;
        for k in (GECMIS - 2 * blok) / FRAME..(GECMIS - blok) / FRAME {
            // Sessiz mırıltı ve nefes ortalamayı kaydırmasın.
            let guc = h[k * FRAME..(k + 1) * FRAME].iter().map(|v| v * v).sum::<f32>();
            if f0[k] > 0.0 && guc > FRAME as f32 * 1e-4 {
                KONUSAN.lock().unwrap_or_else(|e| e.into_inner()).ekle(f0[k]);
            }
        }
        let mut phone = Vec::with_capacity(KARE * 768);
        let mut perde = [0f32; KARE];
        let hedef = f32::from_bits(o.perde.load(Ordering::Relaxed));
        let kaydirma = if hedef > 0.0 { hedef / KONUSAN.lock().unwrap_or_else(|e| e.into_inner()).log.exp2() } else { 1.0 };
        perde_doldur(&f0, &mut dolu);
        for (i, p) in perde.iter_mut().enumerate() {
            phone.extend_from_slice(&icerik[i / 2 * 768..(i / 2 + 1) * 768]);
            let f = dolu[i];
            if f > 0.0 {
                *p = (f * kaydirma).clamp(50.0, 1100.0);
            }
        }
        let mut y = yukari.run(&uretec.uret(&phone, &perde, blok)?);
        let y_bas = y.len() - blok - GECIS - ARAMA;
        duzey_esitle(&h, bas * FRAME, &mut y, y_bas);
        let yy = &y[y_bas..];

        // SOLA: önceki kuyrukla en uyumlu başlangıç
        let en = kuyruk.iter().map(|v| v * v).sum::<f32>() + 1e-9;
        let (mut yer, mut iyi) = (0, f32::MIN);
        for k in 0..=ARAMA {
            let s = &yy[k..k + GECIS];
            let (c, e) = s.iter().zip(&kuyruk).fold((0.0, 1e-9), |(c, e), (a, b)| (c + a * b, e + a * a));
            let u = c / (en * e).sqrt();
            if u > iyi {
                (yer, iyi) = (k, u);
            }
        }
        let mut ses = yy[yer..yer + blok].to_vec();
        for i in 0..GECIS {
            ses[i] = kuyruk[i] * (1.0 - gec[i]) + ses[i] * gec[i];
        }
        kuyruk.copy_from_slice(&yy[yer + blok..yer + blok + GECIS]);

        o.cikis.lock().unwrap().extend(ses);
        olagan = olagan_yeni(olagan, t0.elapsed().as_secs_f32());
        o.sure.store(t0.elapsed().as_micros() as u32, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kaba_perde() {
        for (f, k) in [(0.0, 1), (50.0, 1), (220.0, 60), (1100.0, 255), (5000.0, 255)] {
            assert_eq!(kaba(f), k, "{f} Hz");
        }
    }

    /// Bağırınca (perde iki katına çıkınca) kaydırma değişmemeli: çıkış da iki katına çıkıp orada kalmalı.
    #[test]
    fn bagirinca_perde_geri_cekilmez() {
        let mut k = Konusan { log: 7.13, n: 0 };
        (0..600).for_each(|_| k.ekle(120.0));
        assert!((k.log.exp2() - 120.0).abs() < 4.0, "{}", k.log.exp2());
        let once = k.log;
        (0..600).for_each(|_| k.ekle(240.0));
        assert!(12.0 * (k.log - once) < 1.0, "{} yarım ses", 12.0 * (k.log - once));
    }

    #[test]
    fn blok_karta_gore_uzar() {
        assert_eq!([0.0, 0.036, 0.047, 0.066, 0.09, 1.0].map(|s| blok_sec(s) / FRAME), [6, 6, 6, 10, 12, 12]);
        // Tek bir takılma bloğu uzatmaz, süren yavaşlık uzatır.
        assert_eq!(blok_sec(olagan_yeni(0.036, 5.0)), BLOK);
        assert_eq!(blok_sec((0..60).fold(0.036, |o, _| olagan_yeni(o, 0.2))), EN_COK_BLOK);
    }

    #[test]
    fn perde_bosluklari_dolar() {
        let mut f = [0f32; 100];
        (f[10], f[14], f[60]) = (100.0, 140.0, 200.0);
        let mut y = [0f32; 100];
        perde_doldur(&f, &mut y);
        assert_eq!((y[0], y[9], y[12], y[20], y[40], y[50], y[60], y[75], y[76]), (100.0, 100.0, 120.0, 140.0, 0.0, 200.0, 200.0, 200.0, 0.0));
    }

    /// Düzey girişi izlemeli ama 110 Hz'lik sesin titreşimini izleyip pürüz bindirmemeli.
    #[test]
    fn duzey_puruzsuz_izlenir() {
        let vurus = |i: usize| if i % 436 < 60 { 0.5 } else { 0.02 };
        let x: Vec<f32> = (0..T * FRAME + 4 * FRAME).map(|i| vurus(i) * if i < 14 * FRAME { 0.2 } else { 0.4 }).collect();
        let ham: Vec<f32> = (0..T * FRAME).map(|i| vurus(i + 200)).collect();
        let mut y = ham.clone();
        let bas = y.len() - BLOK - GECIS - ARAMA;
        duzey_esitle(&x, 0, &mut y, bas);
        assert_eq!(y[..bas], ham[..bas]);
        for i in (bas + 2 * FRAME..y.len() - FRAME).step_by(7) {
            assert!((y[i] / ham[i] - 0.4).abs() < 0.06, "{i}: {}", y[i] / ham[i]);
        }
    }

    #[test]
    fn hiz_degisimi() {
        let ton = |sr: usize, f: f32| (0..sr).map(|i| (std::f32::consts::TAU * f * i as f32 / sr as f32).sin()).collect::<Vec<_>>();
        let guc = |x: &[f32]| (x[2000..x.len() - 2000].iter().map(|v| v * v).sum::<f32>() / (x.len() - 4000) as f32).sqrt();
        for (a, b) in [(48_000, 16_000), (40_000, 48_000), (32_000, 48_000), (48_000, 48_000)] {
            let y = Hiz::new(a, b).run(&ton(a, 1000.0));
            assert_eq!(y.len(), b);
            let z = ton(b, 1000.0);
            let fark: Vec<f32> = y.iter().zip(&z).map(|(a, b)| a - b).collect();
            assert!(guc(&fark) < 0.01, "{a}→{b}: {}", guc(&fark));
        }
        assert!(guc(&Hiz::new(48_000, 16_000).run(&ton(48_000, 12_000.0))) < 0.01);
    }

    #[test]
    fn dosya_yoksa_gercek_ses_sizmaz() {
        let mut a = Akis::start(Ses { destek: "yok".into(), model: "yok.pth".into(), perde: 0.0 });
        for _ in 0..100 {
            let mut x = [0.5f32; 960];
            a.process(&mut x);
            assert!(x.iter().all(|v| *v == 0.0));
            if a.durum() == Durum::Hata {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("hata bildirilmedi");
    }

    /// Kaydı gerçek zamanlı hızda dönüştürür, gecikmeyi ve süreyi ölçer:
    /// GOS_RVC=dosya_klasörü GOS_MODEL=m.pth GOS_GIRIS=48k_mono.wav GOS_CIKIS=y.wav [GOS_PERDE=230] [GOS_GURULTU=60]
    /// (GOS_GURULTU: önce uygulamadaki gürültü bastırma, en fazla bu kadar dB.
    ///  GOS_YAVAS=1: ekran kartı yetişmese de hiçbir blok atlanmaz; hız için değil, sesin doğruluğu için)
    ///   cargo test --release --lib rvc_kayit -- --ignored --nocapture
    #[test]
    #[ignore]
    fn rvc_kayit() {
        telemetri_kapat();
        let e = |k: &str| std::env::var(k).ok();
        let b = std::fs::read(e("GOS_GIRIS").unwrap()).unwrap();
        let i = b.windows(4).position(|w| w == b"data").unwrap() + 8;
        let mut x: Vec<f32> = b[i..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        x.extend(vec![0.0; SR / 2]);
        x.truncate(x.len() / 960 * 960);
        if let Some(db) = e("GOS_GURULTU").and_then(|s| s.parse().ok()) {
            let mut d = crate::denoise::Uyuyan::new(db);
            x.chunks_exact_mut(960).for_each(|c| {
                d.process(c.try_into().unwrap());
            });
        }
        let t0 = Instant::now();
        let mut a = Akis::start(Ses {
            destek: e("GOS_RVC").unwrap().into(),
            model: e("GOS_MODEL").unwrap().into(),
            perde: e("GOS_PERDE").and_then(|s| s.parse().ok()).unwrap_or(0.0),
        });
        while a.durum() == Durum::Yukleniyor {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(a.durum(), Durum::Hazir);
        println!("yükleme {:.1} sn", t0.elapsed().as_secs_f32());
        let yaz = |y: &[f32]| {
            if let Some(p) = e("GOS_CIKIS") {
                let mut f = b[..i - 4].to_vec();
                f.extend(((y.len() * 2) as u32).to_le_bytes());
                y.iter().for_each(|v| f.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
                std::fs::write(p, f).unwrap();
            }
        };
        if e("GOS_YAVAS").is_some() {
            let mut y = vec![];
            let blok = a.o.blok.load(Ordering::Relaxed) as usize;
            for c in x.chunks_exact(blok) {
                a.o.giris.lock().unwrap().extend(c);
                a.o.var.notify_one();
                while a.o.cikis.lock().unwrap().len() < blok {
                    assert_eq!(a.durum(), Durum::Hazir);
                    std::thread::sleep(Duration::from_millis(5));
                }
                y.extend(a.o.cikis.lock().unwrap().drain(..));
            }
            println!("{} blok işlendi", y.len() / blok);
            return yaz(&y);
        }
        let (t0, mut y, mut sure) = (Instant::now(), x.clone(), vec![]);
        for (k, c) in y.chunks_mut(960).enumerate() {
            let bitis = t0 + Duration::from_millis(20 * k as u64);
            std::thread::sleep(bitis.saturating_duration_since(Instant::now()));
            a.process(c);
            if k % 3 == 0 {
                sure.push(a.blok_ms());
            }
        }
        sure.sort_by(f32::total_cmp);
        let zarf = |x: &[f32]| x.chunks(48).map(|c| c.iter().map(|v| v * v).sum::<f32>().sqrt()).collect::<Vec<_>>();
        let (ex, ey) = (zarf(&x), zarf(&y));
        let gec = (0..500).map(|l| (l, ex.iter().zip(&ey[l..]).map(|(a, b)| a * b).sum::<f32>())).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        println!(
            "gecikme {gec} ms, blok süresi ortanca {:.0} ms / %95 {:.0} / en çok {:.0} (sınır {}), kesinti {}, son durum {:?}",
            sure[sure.len() / 2],
            sure[sure.len() * 95 / 100],
            sure[sure.len() - 1],
            a.o.blok.load(Ordering::Relaxed) as usize * 1000 / SR,
            a.kesinti,
            a.durum()
        );
        yaz(&y);
    }
}
