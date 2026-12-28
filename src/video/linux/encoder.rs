//! Görüntü kodlayıcı (GStreamer): önce ekran kartı (VA-API, NVENC), H.264'te ekran kartı kodlayamıyorsa işlemci.

use super::gst::{self, Boru, Kare};
use super::renk::Nv12;
use super::transport::{Bicim, EncodedFrame};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Bir kodlayıcı öğesi
struct Tanim {
    oge: &'static str,
    ad: &'static str,
    bicim: Bicim,
    /// Kabul ettiği piksel biçimi
    piksel: &'static str,
    /// Bit hızı ayarının adı; bit/sn ise `bit` (yoksa kbit/sn)
    hiz: &'static str,
    bit: bool,
    /// Anahtar kare aralığı ayarı ve en çok değeri
    aralik: &'static str,
    aralik_en_cok: u32,
    /// İşlemciyle kodlayanlarda iş parçacığı sayısı ayarının adı
    parcacik: Option<&'static str>,
    ayar: &'static [(&'static str, &'static str)],
}

const VA: &[(&str, &str)] = &[("rate-control", "cbr"), ("b-frames", "0"), ("ref-frames", "1"), ("target-usage", "6")];
const VAAPI: &[(&str, &str)] = &[("rate-control", "cbr"), ("max-bframes", "0"), ("quality-level", "6")];
/// Düşük gecikme: B karesi ve ileri bakış yok
const NV: &[(&str, &str)] = &[("preset", "low-latency-hq"), ("rc-mode", "cbr-ld-hq"), ("zerolatency", "true"), ("bframes", "0")];

const fn va(oge: &'static str, bicim: Bicim) -> Tanim {
    Tanim { oge, ad: "VA-API", bicim, piksel: "NV12", hiz: "bitrate", bit: false, aralik: "key-int-max", aralik_en_cok: 1024, parcacik: None, ayar: VA }
}
const fn vaapi(oge: &'static str, bicim: Bicim) -> Tanim {
    Tanim { oge, ad: "VA-API", bicim, piksel: "NV12", hiz: "bitrate", bit: false, aralik: "keyframe-period", aralik_en_cok: 1024, parcacik: None, ayar: VAAPI }
}
const fn nv(oge: &'static str, bicim: Bicim) -> Tanim {
    Tanim { oge, ad: "NVIDIA NVENC", bicim, piksel: "NV12", hiz: "bitrate", bit: false, aralik: "gop-size", aralik_en_cok: i32::MAX as u32, parcacik: None, ayar: NV }
}

/// Tercih sırasıyla
const KODLAYICILAR: &[Tanim] = &[
    va("vah264enc", Bicim::H264),
    va("vah264lpenc", Bicim::H264),
    nv("nvh264enc", Bicim::H264),
    vaapi("vaapih264enc", Bicim::H264),
    Tanim {
        oge: "x264enc",
        ad: "x264",
        bicim: Bicim::H264,
        piksel: "NV12",
        hiz: "bitrate",
        bit: false,
        aralik: "key-int-max",
        aralik_en_cok: i32::MAX as u32,
        parcacik: Some("threads"),
        ayar: &[("tune", "zerolatency"), ("speed-preset", "superfast"), ("vbv-buf-capacity", "300")],
    },
    Tanim {
        oge: "openh264enc",
        ad: "OpenH264",
        bicim: Bicim::H264,
        piksel: "I420",
        hiz: "bitrate",
        bit: true,
        aralik: "gop-size",
        aralik_en_cok: i32::MAX as u32,
        parcacik: Some("multi-thread"),
        // "screen": masaüstü görüntüsünde "camera"dan ~%40 az veri (ölçüldü)
        ayar: &[("usage-type", "screen"), ("rate-control", "bitrate"), ("complexity", "low"), ("enable-frame-skip", "false"), ("slice-mode", "auto")],
    },
    va("vah265enc", Bicim::Hevc),
    va("vah265lpenc", Bicim::Hevc),
    nv("nvh265enc", Bicim::Hevc),
    vaapi("vaapih265enc", Bicim::Hevc),
    va("vaav1enc", Bicim::Av1),
    va("vaav1lpenc", Bicim::Av1),
    nv("nvav1enc", Bicim::Av1),
];

/// İşlemciyle kodlarken kullanılacak iş parçacığı sayısı. Kendi haline bırakılınca x264 sanal çekirdekleri de doldurup
/// iki kat güç harcıyor, üstelik kareyi daha geç bitiriyordu (4 çekirdek, 8 sanal: 1080p60'ta 3 iş parçacığı bir
/// çekirdeğin %173'ü yerine %85'i, 9,4 ms yerine 6,3 ms; görüntü de daha az bölündüğü için biraz daha iyi).
fn is_parcacigi(w: u32, h: u32, fps: u32) -> usize {
    static CEKIRDEK: OnceLock<usize> = OnceLock::new();
    // Aynı çekirdeği paylaşan sanal işlemcilerin listesi aynıdır.
    let cekirdek = *CEKIRDEK.get_or_init(|| {
        let sanal = std::thread::available_parallelism().map_or(2, |n| n.get());
        let ayri: HashSet<_> = (0..sanal).filter_map(|i| std::fs::read(format!("/sys/devices/system/cpu/cpu{i}/topology/thread_siblings_list")).ok()).collect();
        if ayri.is_empty() { sanal } else { ayri.len() }
    });
    let oran = w as f64 * h as f64 * fps as f64 / (1920.0 * 1080.0 * 60.0);
    let gereken = if oran <= 0.5 { 2 } else if oran <= 2.0 { 3 } else { 8 };
    gereken.min(cekirdek.max(2))
}

impl Tanim {
    /// `kaynak`tan kodlanmış akışa giden bölüm. Kodlayıcının adı `kod` olur. `kamera`: görüntü ekranın değil kameranın.
    fn tarif(&self, w: u32, h: u32, fps: u32, kbps: u32, anahtar_arasi: u32, kamera: bool) -> String {
        let mut a: Vec<(&str, String)> = self.ayar.iter().map(|(k, v)| (*k, if kamera && *k == "usage-type" { "camera" } else { v }.to_string())).collect();
        if let Some(p) = self.parcacik {
            a.push((p, is_parcacigi(w, h, fps).to_string()));
        }
        a.push((self.hiz, self.hiz_degeri(kbps)));
        // Sınırın dışındaki değer yok sayılırdı: kodlayıcı kendi kısa aralığını kullanırdı.
        a.push((self.aralik, anahtar_arasi.min(self.aralik_en_cok).to_string()));
        let coz = match self.bicim {
            Bicim::H264 => "h264parse config-interval=-1",
            Bicim::Hevc => "h265parse config-interval=-1",
            Bicim::Av1 => "av1parse",
        };
        format!(
            "videoscale add-borders=true n-threads=2 ! videoconvert n-threads=2 ! video/x-raw,format={},width={w},height={h},pixel-aspect-ratio=1/1,colorimetry=bt709 \
             ! {} name=kod{} ! {coz}",
            self.piksel,
            self.oge,
            gst::ayarlar(self.oge, &a)
        )
    }

    fn hiz_degeri(&self, kbps: u32) -> String {
        if self.bit { kbps as u64 * 1000 } else { kbps as u64 }.to_string()
    }
}

/// `appsrc` tarifi: `en`×`boy` NV12 (bkz. `renk`). Arkası yetişemezse eski kare atılır (bellek dolmasın).
pub(super) fn kaynak(en: u32, boy: u32, fps: u32) -> String {
    let ayar = gst::ayarlar("appsrc", &[("max-buffers", "6".into()), ("max-bytes", "0".into()), ("max-time", "0".into()), ("leaky-type", "downstream".into())]);
    format!("appsrc name=giris is-live=true format=time{ayar} caps=video/x-raw,format=NV12,width={en},height={boy},framerate={fps}/1,colorimetry=bt709")
}

/// Bu bilgisayarda çalışmadığı görülen öğeler
static BOZUK: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);

fn bozuk(t: &Tanim) {
    BOZUK.lock().unwrap().get_or_insert_default().insert(t.oge);
}

fn adaylar(bicim: Bicim) -> impl Iterator<Item = &'static Tanim> {
    let bozuk = BOZUK.lock().unwrap().clone().unwrap_or_default();
    KODLAYICILAR.iter().filter(move |t| t.bicim == bicim && !bozuk.contains(t.oge) && gst::var(t.oge))
}

/// Çalışan kodlayıcılar: kurulu olması yetmez, küçük bir görüntüyle denenir.
fn calisan() -> &'static Vec<(&'static Tanim, Bicim)> {
    static C: OnceLock<Vec<(&'static Tanim, Bicim)>> = OnceLock::new();
    C.get_or_init(|| Bicim::HEPSI.into_iter().filter_map(|b| Some((HwEncoder::yeni(b, (640, 368), (640, 368), 30, 1000).ok()?.tanim, b))).collect())
}

/// H.264 için kullanılacak kodlayıcının adı (yoksa boş)
pub fn list_encoders() -> Vec<(String, String)> {
    calisan().iter().filter(|(_, b)| *b == Bicim::H264).map(|(t, _)| (t.ad.to_string(), t.oge.to_string())).collect()
}

/// Bu bilgisayarın kodlayabildiği biçimler
pub fn kodlanabilen() -> Vec<Bicim> {
    calisan().iter().map(|(_, b)| *b).collect()
}

/// Kayıt için H.264 bölümü (`kaynak`tan sonra gelir)
pub(super) fn h264_tarifi(w: u32, h: u32, fps: u32, kbps: u32) -> Result<String, String> {
    let (t, _) = calisan().iter().find(|(_, b)| *b == Bicim::H264).ok_or(H264_YOK)?;
    Ok(t.tarif(w, h, fps, kbps, fps * 2, false))
}

const H264_YOK: &str = "H.264 kodlayıcı bulunamadı (paket adı: gstreamer1.0-plugins-bad)";

pub struct HwEncoder {
    tanim: &'static Tanim,
    boru: Boru,
    renk: Nv12,
    pub name: String,
    pub bicim: Bicim,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Verilen karelerin boyutu
    pub giris: (u32, u32),
    kbps: u32,
    verilen: u64,
    alinan: u64,
    ilk: Option<Instant>,
}

impl HwEncoder {
    /// Tercih sırasındaki ilk çalışan kodlayıcıyla `giris` boyutundaki kareleri `cikis` boyutunda kodlar.
    pub fn yeni(bicim: Bicim, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<HwEncoder, String> {
        HwEncoder::sec(bicim, giris, cikis, fps, kbps, false)
    }

    /// Kamera görüntüsü için H.264 kodlayıcı (kareler `nv12` ile verilir)
    pub(super) fn kamera(giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<HwEncoder, String> {
        HwEncoder::sec(Bicim::H264, giris, cikis, fps, kbps, true)
    }

    fn sec(bicim: Bicim, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32, kamera: bool) -> Result<HwEncoder, String> {
        let mut hata = None;
        for t in adaylar(bicim) {
            match HwEncoder::dene(t, giris, cikis, fps, kbps, kamera) {
                Ok(e) => return Ok(e),
                Err(e) => {
                    if std::env::var_os("GOS_GST").is_some() {
                        eprintln!("{}: {e}", t.oge);
                    }
                    if cikis == (640, 368) {
                        bozuk(t); // deneme boyutunda bile çalışmıyor
                    }
                    hata.get_or_insert(e);
                }
            }
        }
        Err(hata.unwrap_or_else(|| if bicim == Bicim::H264 { H264_YOK.into() } else { format!("Ekran kartın {} kodlayamıyor", bicim.ad()) }))
    }

    fn dene(t: &'static Tanim, giris: (u32, u32), (w, h): (u32, u32), fps: u32, kbps: u32, kamera: bool) -> Result<HwEncoder, String> {
        let cikti = match t.bicim {
            Bicim::H264 => "video/x-h264,stream-format=byte-stream,alignment=au",
            Bicim::Hevc => "video/x-h265,stream-format=byte-stream,alignment=au",
            Bicim::Av1 => "video/x-av1,stream-format=obu-stream,alignment=tu",
        };
        // Anahtar kareler istendikçe üretilir; düzenli olanlar seyrektir.
        let tarif = format!("{} ! {} ! {cikti} ! appsink name=cikis sync=false", kaynak(giris.0, giris.1, fps), t.tarif(w, h, fps, kbps, fps * 300, kamera));
        let boru = Boru::kur(&tarif, &["giris", "kod", "cikis"])?;
        boru.oynat()?;
        let mut e = HwEncoder {
            tanim: t,
            boru,
            renk: Nv12::default(),
            name: t.ad.to_string() + if t.parcacik.is_some() { " (işlemci)" } else { "" },
            bicim: t.bicim,
            width: w,
            height: h,
            fps,
            giris,
            kbps,
            verilen: 0,
            alinan: 0,
            ilk: None,
        };
        // Sürücü kurulu görünüp çalışmayabilir: siyah karelerden çıktı gelmeden kodlayıcı seçilmez.
        let siyah = vec![0u8; giris.0 as usize * giris.1 as usize * 4];
        for i in 0..4 {
            e.ham(&siyah, i, false)?;
            if e.bekle(Duration::from_millis(if i < 3 { 60 } else { 3000 }))? {
                while e.alinan < e.verilen && e.bekle(Duration::from_millis(60))? {}
                return Ok(e);
            }
        }
        Err("Kodlayıcı görüntü üretmiyor".into())
    }

    fn bekle(&mut self, sure: Duration) -> Result<bool, String> {
        let son = Instant::now() + sure;
        loop {
            if self.boru.al("cikis", Duration::from_millis(10)).is_some() {
                self.cikti();
                return Ok(true);
            }
            if let Some(h) = self.boru.hata() {
                return Err(h);
            }
            if Instant::now() > son {
                return Ok(false);
            }
        }
    }

    fn cikti(&mut self) {
        self.alinan += 1;
        self.ilk = None;
    }

    /// Kodlayıcının içinde bekleyen kare az mı? (İşlemciyle kodlarken yetişilemiyorsa kare atlanır, gecikme birikmez.)
    pub fn wants_input(&self) -> bool {
        self.verilen.saturating_sub(self.alinan) < if self.tanim.parcacik.is_some() { 2 } else { 4 }
    }

    /// Ekran kartı değil, işlemci kodluyor
    pub fn islemcide(&self) -> bool {
        self.tanim.parcacik.is_some()
    }

    /// Kare verildiği hâlde uzun süredir çıkmıyor mu?
    pub fn takildi(&self) -> bool {
        self.ilk.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) && !self.wants_input()
    }

    pub fn bekleyen_var(&self) -> bool {
        self.alinan < self.verilen
    }

    /// Çıkan kareler. Kodlayıcıda kare varsa ilkinin çıkması en çok `bekle` süresince beklenir.
    pub fn poll(&mut self, bekle: Duration) -> Result<Vec<EncodedFrame>, String> {
        let mut v = Vec::new();
        while let Some(p) = self.boru.al("cikis", if v.is_empty() && self.bekleyen_var() { bekle } else { Duration::ZERO }) {
            self.cikti();
            v.push(EncodedFrame { data: p.veri, key: p.anahtar, ts_ms: (p.zaman.unwrap_or(0) / 1_000_000) as u32 });
        }
        match self.boru.hata() {
            Some(e) => Err(e),
            None => Ok(v),
        }
    }

    /// `giris` boyutunda bir kare verir.
    pub fn encode(&mut self, kare: &Kare, ts_ms: u64, anahtar: bool) -> Result<(), String> {
        self.ham(kare.piksel(), ts_ms, anahtar)
    }

    pub(super) fn ham(&mut self, bgrx: &[u8], ts_ms: u64, anahtar: bool) -> Result<(), String> {
        let kare = self.renk.cevir(bgrx, self.giris.0, self.giris.1)?;
        self.yolla(anahtar, |b, sure| b.ver_kare("giris", &kare, ts_ms * 1_000_000, sure))
    }

    /// `giris` boyutunda NV12 kare verir.
    pub(super) fn nv12(&mut self, kare: &[u8], ts_ms: u64, anahtar: bool) -> Result<(), String> {
        self.yolla(anahtar, |b, sure| b.ver("giris", kare, ts_ms * 1_000_000, sure))
    }

    fn yolla(&mut self, anahtar: bool, ver: impl FnOnce(&Boru, u64) -> Result<(), String>) -> Result<(), String> {
        if anahtar {
            self.boru.anahtar_iste("cikis");
        }
        ver(&self.boru, 1_000_000_000 / self.fps as u64)?;
        self.verilen += 1;
        self.ilk.get_or_insert_with(Instant::now);
        Ok(())
    }

    pub fn set_bitrate(&mut self, kbps: u32) {
        if kbps != self.kbps {
            self.kbps = kbps;
            self.boru.ayarla("kod", self.tanim.hiz, &self.tanim.hiz_degeri(kbps));
        }
    }

    pub fn bitrate(&self) -> u32 {
        self.kbps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kurulu her kodlayıcı gerçekten kodlamalı; istenince anahtar kare vermeli, hız değişimine uymalı.
    /// `cargo test --release kodlayicilar_calisir -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn kodlayicilar_calisir() {
        let (en, boy, fps) = (1920u32, 1080u32, 60u32);
        println!("biçimler {:?}, H.264: {:?}", kodlanabilen(), list_encoders());
        let mut calisan = 0;
        for t in KODLAYICILAR.iter().filter(|t| gst::var(t.oge)) {
            let mut e = match HwEncoder::dene(t, (en, boy), (en, boy), fps, 8000, false) {
                Ok(e) => e,
                Err(h) => {
                    println!("{}: {h}", t.oge);
                    continue;
                }
            };
            calisan += 1;
            let mut kare = vec![0u8; (en * boy * 4) as usize];
            let (mut anahtarlar, mut sure, mut boyut) = (Vec::new(), Vec::new(), [0usize; 2]);
            let t0 = Instant::now();
            let n = 240u64;
            let mut k = 0;
            for i in 0..n {
                // Solda kayan yazı benzeri sayfa, sağda hareketli renk geçişi
                for (y, satir) in kare.chunks_exact_mut(en as usize * 4).enumerate() {
                    for (x, p) in satir.chunks_exact_mut(4).enumerate() {
                        if x < en as usize / 2 {
                            let yy = y as u64 + i * 4;
                            let harf = (x as u64 / 10).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (yy / 20).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
                            let nokta = (harf >> ((x as u64 % 10 / 2) + yy % 20 / 2 * 5)) & 1 == 1 && yy % 20 < 14 && harf % 5 != 0;
                            p.fill(if nokta { 30 } else { 245 });
                        } else {
                            let v = ((x as f32 * 0.01 + i as f32 * 0.1).sin() * (y as f32 * 0.013 - i as f32 * 0.05).cos() * 100.0 + 128.0) as u8;
                            p.copy_from_slice(&[v, 255 - v, v / 2 + 60, 0]);
                        }
                    }
                }
                if i == n / 2 {
                    e.set_bitrate(2000);
                }
                let a = Instant::now();
                e.ham(&kare, 100 + i * 16, i == 0 || i == 100).unwrap();
                while !e.wants_input() || (i + 1 == n && e.bekleyen_var() && a.elapsed() < Duration::from_millis(500)) || a.elapsed() < Duration::from_millis(2) {
                    for f in e.poll(Duration::ZERO).unwrap() {
                        if f.key {
                            anahtarlar.push(k);
                        }
                        boyut[(k >= n / 2) as usize] += f.data.len();
                        k += 1;
                        sure.push(a.elapsed().as_secs_f32() * 1e3);
                    }
                    assert!(!e.takildi(), "{} takıldı", t.oge);
                    std::thread::sleep(Duration::from_micros(200));
                }
            }
            sure.sort_by(f32::total_cmp);
            let mb = |b: usize| b as f64 * 8.0 / (n as f64 / 2.0 / fps as f64) / 1e6;
            println!(
                "{}: {k}/{n} kare, {:.0} kare/sn, ortanca {:.1} ms, anahtar {anahtarlar:?}, {:.1} → {:.1} Mbps",
                t.oge,
                n as f64 / t0.elapsed().as_secs_f64(),
                sure[sure.len() / 2],
                mb(boyut[0]),
                mb(boyut[1])
            );
            assert!(k >= n - 4 && anahtarlar.iter().any(|a| (99..=103).contains(a)), "{}", t.oge);
        }
        assert!(calisan > 0);
    }
}
