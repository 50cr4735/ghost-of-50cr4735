//! Düşük gecikmeli, işlemcide çalışan yapay zekâ ses dönüştürücü (Beatrice 2 mimarisi).
//!
//! Project Beatrice'in açık kaynaklı (MIT) eğitim aracındaki ağların akış (streaming) biçiminde,
//! sıfırdan yazılmış çıkarım kodudur. Her 10 ms'lik giriş çerçevesi için bir kez çalışır:
//!
//! 1. 16 kHz giriş → PhoneExtractor (konuşma içeriği; 2,5 ms ileri bakış) + kNN benzeri vektör nicemleme
//! 2. PitchEstimator (perde; 22,5 ms ileri bakış) → otomatik perde kaydırma
//! 3. Konuşmacı gömmesi + vocoder ön ağı (çapraz dikkat ile ses rengi) → 2 çerçeve gecikme
//! 4. Perde işaretlerinde dürtü yanıtı üst üste ekleme + gürültü + son süzgeç → 24 kHz çıkış
//!
//! Toplam algoritmik gecikme ~28 ms; ekran kartı kullanılmaz.

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

/// 16 kHz girişte çerçeve (10 ms)
pub const HOP16: usize = 160;
/// 24 kHz çıkışta çerçeve (10 ms)
pub const HOP24: usize = 240;
/// Öz-dikkatin her fazda geriye baktığı konum sayısı (4 fazlı → 4 × 100 çerçeve = 4 s; eğitimdeki pencere)
const ATTN_WINDOW: usize = 100;
const PITCH_BINS: usize = 448;
/// Bu enerjinin (Beatrice perde özniteliği, 0,5·log10 güç) altı sessizlik sayılır (≈ −52 dBFS)
const GATE_ENERGY: f32 = -1.35;
const BINS_PER_OCTAVE: f32 = 96.0;

// ---------------------------------------------------------------- model ağırlıkları

pub(crate) fn f16_to_f32(h: u16) -> f32 {
    let s = ((h >> 15) as u32) << 31;
    let e = ((h >> 10) & 0x1f) as u32;
    let m = (h & 0x3ff) as u32;
    if e == 0 {
        let v = m as f32 * (1.0 / 16_777_216.0); // 2^-24
        if s != 0 {
            -v
        } else {
            v
        }
    } else if e == 31 {
        f32::from_bits(s | 0x7f80_0000 | (m << 13))
    } else {
        f32::from_bits(s | ((e + 112) << 23) | (m << 13))
    }
}

pub struct Weights {
    map: HashMap<String, (usize, Vec<usize>)>,
    data: Vec<f32>,
}

impl Weights {
    /// Beatrice 2 (2.0.0-rc) paketinin beş ağırlık dosyası (`aimodel::PARCALAR` sırasıyla). Dosyalarda yalnızca art
    /// arda fp16 sayılar vardır: düzen eğitim aracının yazış sırasıdır, boyut tutmazsa model geçersizdir.
    /// Katman normları komşu ağırlıklara katılmış olarak gelir; kalanlar etkisizdir (1, 0).
    pub fn yeni(p: &[&[u8]]) -> Result<Self, String> {
        let [pe, pi, g, s, kv] = p else { return Err(BOZUK.into()) };
        let mut w = Weights { map: HashMap::new(), data: Vec::new() };
        let mut o = Okuyucu { b: pe, w: &mut w };
        for (i, (c, g, k)) in [(16, 1, 10), (32, 16, 3), (64, 32, 3), (128, 64, 3), (128, 128, 3), (128, 128, 2)].into_iter().enumerate() {
            o.al(&format!("pe.fe{i}.w"), &[c, g, k])?;
        }
        o.birim("pe.proj_ln", 128);
        o.yigin("pe", [128, 128, 384], [9, 17], 20, true, Dikkat::Oz)?;
        o.katman("pe.head", 128, 128)?;
        o.bitti()?;
        o.b = pi;
        for (ad, i) in [("if0", 192), ("if1", 192), ("cr0", 256), ("cr1", 192)] {
            o.katman(&format!("pi.{ad}"), 192, i)?;
        }
        o.yigin("pi", [192, 192, 384], [3, 33], 9, true, Dikkat::Yok)?;
        o.katman("pi.head", PITCH_BINS, 192)?;
        o.bitti()?;
        o.b = g;
        o.katman("g.embed_phone", 256, 128)?;
        o.al("g.embed_qpitch", &[PITCH_BINS, 256])?;
        o.katman("g.embed_pf", 256, 4)?;
        o.yigin("voc.pre", [256, 256, 512], [7, 33], 4, true, Dikkat::Capraz)?;
        o.yigin("voc.ir", [256, 256, 512], [3, 33], 2, false, Dikkat::Yok)?;
        o.katman("voc.ir_post", 512, 256)?;
        o.al("voc.ir_window", &[512])?;
        o.yigin("voc.ap", [256, 256, 512], [3, 33], 1, false, Dikkat::Yok)?;
        o.al("voc.ap_post.w", &[240, 256])?;
        o.yigin("voc.pf", [256, 256, 512], [3, 33], 1, false, Dikkat::Yok)?;
        o.al("voc.pf_post.w", &[512, 256])?;
        o.bitti()?;
        // Ses başına: kod kitabı, gömme ve 384 anahtar/değer belirteci; biçimlendirici tablosu ortak
        const SES: usize = 512 * 128 + 256 + 384 * 128;
        let n = (s.len() / 2).saturating_sub(9 * 256) / SES;
        if n == 0 {
            return Err(BOZUK.into());
        }
        o.b = s;
        o.al("g.codebooks", &[n, 512, 128])?;
        o.al("g.spk", &[n, 256])?;
        o.al("g.formant", &[9, 256])?;
        o.al("g.kv_spk", &[n, 384, 128])?;
        o.bitti()?;
        // Baş başına [k, v] sırasıyla yazılmış; burada önce bütün k'ler, sonra bütün v'ler tutulur.
        o.b = kv;
        for i in 0..4 {
            let sira = |r: usize| (r % 64) / 32 * 128 + r / 64 * 32 + r % 32;
            o.al_sirali(&format!("voc.pre.b{i}.kv.w"), &[256, 128], sira)?;
            o.al_sirali(&format!("voc.pre.b{i}.kv.b"), &[256], sira)?;
        }
        o.bitti()?;
        if w.data.iter().all(|v| v.is_finite()) { Ok(w) } else { Err(BOZUK.into()) }
    }
    pub fn load(klasor: &Path) -> Result<Self, String> {
        let p = crate::aimodel::PARCALAR
            .iter()
            .map(|a| std::fs::read(klasor.join(a)).map_err(|e| format!("{a}: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        Self::yeni(&p.iter().map(|b| b.as_slice()).collect::<Vec<_>>())
    }
    pub fn konusmaci_sayisi(&self) -> usize {
        self.map.get("g.spk").map_or(0, |(_, s)| s[0])
    }
    fn get(&self, name: &str) -> Result<(&[f32], &[usize]), String> {
        let (off, shape) = self.map.get(name).ok_or_else(|| format!("modelde '{name}' yok"))?;
        let n: usize = shape.iter().product();
        Ok((&self.data[*off..*off + n], shape))
    }
    fn vec(&self, name: &str) -> Result<Vec<f32>, String> {
        Ok(self.get(name)?.0.to_vec())
    }
    fn has(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }
}

const BOZUK: &str = "Model dosyaları bozuk ya da desteklenmeyen bir sürümden";

#[derive(Clone, Copy, PartialEq)]
enum Dikkat {
    Yok,
    Oz,
    Capraz,
}

/// Ağırlık dosyasını baştan sona, beklenen düzenle okur.
struct Okuyucu<'a> {
    b: &'a [u8],
    w: &'a mut Weights,
}

impl Okuyucu<'_> {
    fn al(&mut self, ad: &str, sekil: &[usize]) -> Result<(), String> {
        self.al_sirali(ad, sekil, |r| r)
    }
    /// Dosyadaki r. satırı `sira(r)`. satıra koyar (satır: ilk boyut).
    fn al_sirali(&mut self, ad: &str, sekil: &[usize], sira: impl Fn(usize) -> usize) -> Result<(), String> {
        let n: usize = sekil.iter().product();
        if self.b.len() < n * 2 {
            return Err(BOZUK.into());
        }
        let (bu, kalan) = self.b.split_at(n * 2);
        self.b = kalan;
        let yer = self.yer(ad, sekil);
        let m = n / sekil[0];
        for (r, satir) in bu.chunks_exact(m * 2).enumerate() {
            let h = &mut self.w.data[yer + sira(r) * m..][..m];
            for (h, c) in h.iter_mut().zip(satir.chunks_exact(2)) {
                *h = f16_to_f32(u16::from_le_bytes([c[0], c[1]]));
            }
        }
        Ok(())
    }
    fn yer(&mut self, ad: &str, sekil: &[usize]) -> usize {
        let yer = self.w.data.len();
        self.w.data.resize(yer + sekil.iter().product::<usize>(), 0.0);
        self.w.map.insert(ad.into(), (yer, sekil.to_vec()));
        yer
    }
    /// Ağırlıklara katılmış katman normunun yerine etkisiz ölçek
    fn birim(&mut self, ad: &str, n: usize) {
        let y = self.yer(&format!("{ad}.w"), &[n]);
        self.w.data[y..].fill(1.0);
        self.yer(&format!("{ad}.b"), &[n]);
    }
    /// Ağırlık [çıkış, giriş] + sapma
    fn katman(&mut self, ad: &str, cikis: usize, giris: usize) -> Result<(), String> {
        self.al(&format!("{ad}.w"), &[cikis, giris])?;
        self.al(&format!("{ad}.b"), &[cikis])
    }
    fn norm(&mut self, ad: &str, n: usize) -> Result<(), String> {
        self.al(&format!("{ad}.w"), &[n])?;
        self.al(&format!("{ad}.b"), &[n])
    }
    fn yigin(&mut self, p: &str, [giris, c, ara]: [usize; 3], [k0, k]: [usize; 2], n: usize, normlu: bool, d: Dikkat) -> Result<(), String> {
        self.al(&format!("{p}.embed.w"), &[c, giris, k0])?;
        self.al(&format!("{p}.embed.b"), &[c])?;
        if normlu {
            self.norm(&format!("{p}.ln"), c)?;
        }
        for i in 0..n {
            let b = format!("{p}.b{i}");
            if d != Dikkat::Yok {
                self.birim(&format!("{b}.attn_ln"), c);
            }
            match d {
                Dikkat::Yok => {}
                Dikkat::Oz => {
                    // Dosyada baş başına [q, k, v]; burada önce bütün q'lar, sonra k'ler, sonra v'ler
                    let hd = c / HEADS;
                    let sira = |r: usize| r / hd % 3 * c + r / (3 * hd) * hd + r % hd;
                    self.al_sirali(&format!("{b}.in.w"), &[3 * c, c], sira)?;
                    self.al_sirali(&format!("{b}.in.b"), &[3 * c], sira)?;
                    self.katman(&format!("{b}.out"), c, c)?;
                }
                Dikkat::Capraz => {
                    self.katman(&format!("{b}.q"), 128, c)?;
                    self.katman(&format!("{b}.out"), c, 128)?;
                }
            }
            self.katman(&format!("{b}.dw"), c, k)?;
            if normlu {
                self.birim(&format!("{b}.ln"), c);
            }
            self.katman(&format!("{b}.pw1"), ara, c)?;
            self.katman(&format!("{b}.pw2"), c, ara)?;
        }
        if normlu {
            self.norm(&format!("{p}.final_ln"), c)?;
        }
        Ok(())
    }
    fn bitti(&self) -> Result<(), String> {
        if self.b.is_empty() { Ok(()) } else { Err(BOZUK.into()) }
    }
}

/// Doğru boyutta, küçük rastgele sayılardan oluşan parçalar (sınamalar için)
#[cfg(test)]
pub fn ornek_parcalar(sesler: usize) -> Vec<Vec<u8>> {
    let mut t = 1u32;
    [7_244_608, 3_499_136, 7_921_664, (114_944 * sesler + 2304) * 2, 264_192]
        .map(|n| {
            (0..n / 2)
                .flat_map(|_| {
                    t = t.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    f32_to_f16(((t >> 16) as f32 / 65_536.0 - 0.5) * 0.02).to_le_bytes()
                })
                .collect()
        })
        .to_vec()
}

// ---------------------------------------------------------------- hesap çekirdekleri

#[cfg(target_arch = "x86_64")]
fn has_fma() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c"))
}

/// 64 bit ARM'da (telefonlar) bunların karşılığı hep vardır.
#[cfg(not(target_arch = "x86_64"))]
fn has_fma() -> bool {
    cfg!(target_arch = "aarch64")
}

/// f32 → f16 (en yakına yuvarlama); ağırlıklar zaten f16'dan geldiği için kayıpsızdır.
fn f32_to_f16(v: f32) -> u16 {
    let x = v.to_bits();
    let s = ((x >> 16) & 0x8000) as u16;
    let e = ((x >> 23) & 0xff) as i32;
    let m = x & 0x7f_ffff;
    if e == 255 {
        return s | 0x7c00 | if m != 0 { 0x200 } else { 0 };
    }
    let e2 = e - 127 + 15;
    if e2 >= 31 {
        return s | 0x7c00;
    }
    if e2 <= 0 {
        if e2 < -10 {
            return s;
        }
        let m = m | 0x80_0000;
        let sh = (14 - e2) as u32;
        let half = 1u32 << (sh - 1);
        let r = m & ((1 << sh) - 1);
        let mut q = (m >> sh) as u16;
        if r > half || (r == half && q & 1 == 1) {
            q += 1;
        }
        return s | q;
    }
    let mut h = ((e2 as u32) << 10) | (m >> 13);
    let r = m & 0x1fff;
    if r > 0x1000 || (r == 0x1000 && h & 1 == 1) {
        h += 1;
    }
    s | h as u16
}

#[cfg(any(test, not(target_arch = "aarch64")))]
#[inline(always)]
fn dot_plain(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mut s = [0.0f32; 8];
    let mut ca = a.chunks_exact(8);
    let mut cb = b.chunks_exact(8);
    for (x, y) in (&mut ca).zip(&mut cb) {
        for i in 0..8 {
            s[i] += x[i] * y[i];
        }
    }
    let mut r = (s[0] + s[4]) + (s[1] + s[5]) + (s[2] + s[6]) + (s[3] + s[7]);
    for (x, y) in ca.remainder().iter().zip(cb.remainder()) {
        r += x * y;
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_fma(a: &[f32], b: &[f32]) -> f32 {
    use std::arch::x86_64::*;
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    let (mut s0, mut s1, mut s2, mut s3) = (_mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps());
    let mut i = 0;
    while i + 32 <= n {
        s0 = _mm256_fmadd_ps(_mm256_loadu_ps(pa.add(i)), _mm256_loadu_ps(pb.add(i)), s0);
        s1 = _mm256_fmadd_ps(_mm256_loadu_ps(pa.add(i + 8)), _mm256_loadu_ps(pb.add(i + 8)), s1);
        s2 = _mm256_fmadd_ps(_mm256_loadu_ps(pa.add(i + 16)), _mm256_loadu_ps(pb.add(i + 16)), s2);
        s3 = _mm256_fmadd_ps(_mm256_loadu_ps(pa.add(i + 24)), _mm256_loadu_ps(pb.add(i + 24)), s3);
        i += 32;
    }
    while i + 8 <= n {
        s0 = _mm256_fmadd_ps(_mm256_loadu_ps(pa.add(i)), _mm256_loadu_ps(pb.add(i)), s0);
        i += 8;
    }
    let s = _mm256_add_ps(_mm256_add_ps(s0, s1), _mm256_add_ps(s2, s3));
    let hi = _mm256_extractf128_ps(s, 1);
    let lo = _mm256_castps256_ps128(s);
    let q = _mm_add_ps(hi, lo);
    let q = _mm_add_ps(q, _mm_movehl_ps(q, q));
    let q = _mm_add_ss(q, _mm_shuffle_ps(q, q, 1));
    let mut r = _mm_cvtss_f32(q);
    while i < n {
        r += *pa.add(i) * *pb.add(i);
        i += 1;
    }
    r
}

/// Telefon işlemcileri (her 64 bit ARM'da NEON ve FMA vardır)
#[cfg(target_arch = "aarch64")]
#[inline]
fn dot_neon(a: &[f32], b: &[f32]) -> f32 {
    use std::arch::aarch64::*;
    let n = a.len().min(b.len());
    let (pa, pb) = (a.as_ptr(), b.as_ptr());
    // SAFETY: okunan her konum `n`den küçüktür.
    unsafe {
        let mut s = [vdupq_n_f32(0.0); 4];
        let mut i = 0;
        while i + 16 <= n {
            for (j, s) in s.iter_mut().enumerate() {
                *s = vfmaq_f32(*s, vld1q_f32(pa.add(i + j * 4)), vld1q_f32(pb.add(i + j * 4)));
            }
            i += 16;
        }
        while i + 4 <= n {
            s[0] = vfmaq_f32(s[0], vld1q_f32(pa.add(i)), vld1q_f32(pb.add(i)));
            i += 4;
        }
        let mut r = vaddvq_f32(vaddq_f32(vaddq_f32(s[0], s[1]), vaddq_f32(s[2], s[3])));
        while i < n {
            r += *pa.add(i) * *pb.add(i);
            i += 1;
        }
        r
    }
}

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    #[cfg(target_arch = "aarch64")]
    return dot_neon(a, b);
    #[cfg(not(target_arch = "aarch64"))]
    dot_x(a, b)
}

#[cfg(not(target_arch = "aarch64"))]
#[inline]
fn dot_x(a: &[f32], b: &[f32]) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if has_fma() {
        return unsafe { dot_fma(a, b) };
    }
    dot_plain(a, b)
}

/// f16 ağırlıklı matris-vektör çarpımı (F16C ile donanımda dönüştürme; bellek trafiği yarıya iner)
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma,f16c")]
unsafe fn matvec_f16(w: &[u16], b: Option<&[f32]>, x: &[f32], y: &mut [f32]) {
    use std::arch::x86_64::*;
    let n = x.len();
    let px = x.as_ptr();
    for (o, yo) in y.iter_mut().enumerate() {
        let pw = w.as_ptr().add(o * n);
        let (mut s0, mut s1, mut s2, mut s3) = (_mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps());
        let mut i = 0;
        while i + 32 <= n {
            s0 = _mm256_fmadd_ps(_mm256_cvtph_ps(_mm_loadu_si128(pw.add(i) as *const __m128i)), _mm256_loadu_ps(px.add(i)), s0);
            s1 = _mm256_fmadd_ps(_mm256_cvtph_ps(_mm_loadu_si128(pw.add(i + 8) as *const __m128i)), _mm256_loadu_ps(px.add(i + 8)), s1);
            s2 = _mm256_fmadd_ps(_mm256_cvtph_ps(_mm_loadu_si128(pw.add(i + 16) as *const __m128i)), _mm256_loadu_ps(px.add(i + 16)), s2);
            s3 = _mm256_fmadd_ps(_mm256_cvtph_ps(_mm_loadu_si128(pw.add(i + 24) as *const __m128i)), _mm256_loadu_ps(px.add(i + 24)), s3);
            i += 32;
        }
        while i + 8 <= n {
            s0 = _mm256_fmadd_ps(_mm256_cvtph_ps(_mm_loadu_si128(pw.add(i) as *const __m128i)), _mm256_loadu_ps(px.add(i)), s0);
            i += 8;
        }
        let s = _mm256_add_ps(_mm256_add_ps(s0, s1), _mm256_add_ps(s2, s3));
        let q = _mm_add_ps(_mm256_extractf128_ps(s, 1), _mm256_castps256_ps128(s));
        let q = _mm_add_ps(q, _mm_movehl_ps(q, q));
        let q = _mm_add_ss(q, _mm_shuffle_ps(q, q, 1));
        let mut r = _mm_cvtss_f32(q);
        while i < n {
            r += f16_to_f32(*pw.add(i)) * *px.add(i);
            i += 1;
        }
        *yo = r + b.map_or(0.0, |b| b[o]);
    }
}

/// Aynısı telefonda. Model (9 milyon ağırlık) saniyede 100 kez baştan sona okunur: yavaşlatan da pil harcayan da
/// hesaptan çok bellektir.
#[cfg(target_arch = "aarch64")]
unsafe fn matvec_f16(w: &[u16], b: Option<&[f32]>, x: &[f32], y: &mut [f32]) {
    use std::arch::aarch64::*;
    let n = x.len();
    let px = x.as_ptr();
    for (o, yo) in y.iter_mut().enumerate() {
        let pw = w[o * n..(o + 1) * n].as_ptr();
        let mut s = [vdupq_n_f32(0.0); 4];
        let mut i = 0;
        while i + 16 <= n {
            for j in 0..2 {
                let (h, k) = (vreinterpretq_f16_u16(vld1q_u16(pw.add(i + j * 8))), px.add(i + j * 8));
                s[j * 2] = vfmaq_f32(s[j * 2], vcvt_f32_f16(vget_low_f16(h)), vld1q_f32(k));
                s[j * 2 + 1] = vfmaq_f32(s[j * 2 + 1], vcvt_high_f32_f16(h), vld1q_f32(k.add(4)));
            }
            i += 16;
        }
        while i + 4 <= n {
            s[0] = vfmaq_f32(s[0], vcvt_f32_f16(vreinterpret_f16_u16(vld1_u16(pw.add(i)))), vld1q_f32(px.add(i)));
            i += 4;
        }
        let mut r = vaddvq_f32(vaddq_f32(vaddq_f32(s[0], s[1]), vaddq_f32(s[2], s[3])));
        while i < n {
            r += f16_to_f32(*pw.add(i)) * *px.add(i);
            i += 1;
        }
        *yo = r + b.map_or(0.0, |b| b[o]);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn matvec_fma(w: &[f32], b: Option<&[f32]>, x: &[f32], y: &mut [f32]) {
    let n = x.len();
    for (o, yo) in y.iter_mut().enumerate() {
        let d = dot_fma(&w[o * n..(o + 1) * n], x);
        *yo = d + b.map_or(0.0, |b| b[o]);
    }
}

/// Doğrusal katman (ağırlıklar [çıkış][giriş] satır öncelikli)
struct Lin {
    /// f32 ağırlıklar (işlemci f16'yı çeviremiyorsa) — aksi halde boş
    w: Vec<f32>,
    /// f16 ağırlıklar (`has_fma`)
    h: Vec<u16>,
    b: Option<Vec<f32>>,
    nin: usize,
    nout: usize,
}

impl Lin {
    fn new(w: Vec<f32>, b: Option<Vec<f32>>, nout: usize, nin: usize) -> Self {
        debug_assert_eq!(w.len(), nout * nin);
        if has_fma() {
            Lin { h: w.iter().map(|v| f32_to_f16(*v)).collect(), w: Vec::new(), b, nin, nout }
        } else {
            Lin { w, h: Vec::new(), b, nin, nout }
        }
    }
    fn load(ws: &Weights, p: &str, bias: bool) -> Result<Self, String> {
        let (w, s) = ws.get(&format!("{p}.w"))?;
        let b = if bias { Some(ws.vec(&format!("{p}.b"))?) } else { None };
        Ok(Lin::new(w.to_vec(), b, s[0], s[1..].iter().product()))
    }
    fn apply(&self, x: &[f32], y: &mut [f32]) {
        debug_assert_eq!(x.len(), self.nin);
        let y = &mut y[..self.nout];
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if !self.h.is_empty() {
            unsafe { matvec_f16(&self.h, self.b.as_deref(), x, y) };
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if has_fma() {
            unsafe { matvec_fma(&self.w, self.b.as_deref(), x, y) };
            return;
        }
        for (o, yo) in y.iter_mut().enumerate() {
            *yo = dot(&self.w[o * self.nin..(o + 1) * self.nin], x) + self.b.as_ref().map_or(0.0, |b| b[o]);
        }
    }
}

struct Ln {
    w: Vec<f32>,
    b: Vec<f32>,
}

impl Ln {
    fn load(ws: &Weights, p: &str) -> Result<Self, String> {
        Ok(Ln { w: ws.vec(&format!("{p}.w"))?, b: ws.vec(&format!("{p}.b"))? })
    }
    fn apply(&self, x: &mut [f32]) {
        let n = x.len() as f32;
        let m = x.iter().sum::<f32>() / n;
        let v = x.iter().map(|a| (a - m) * (a - m)).sum::<f32>() / n;
        let r = 1.0 / (v + 1e-5).sqrt();
        for ((a, w), b) in x.iter_mut().zip(&self.w).zip(&self.b) {
            *a = (*a - m) * r * w + b;
        }
    }
}

#[inline]
fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + (0.797_884_6 * (x + 0.044715 * x * x * x)).tanh())
}
#[inline]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

/// Nedensel (causal) tam konvolüsyon: son K giriş çerçevesinin penceresi üzerinde doğrusal katman.
/// `delay` > 0 ise çıkış, girişten `delay` çerçeve geride kalır (Beatrice CausalConv1d ile aynı).
struct CausalConv {
    lin: Lin,
    cin: usize,
    hist: Vec<f32>,
}

impl CausalConv {
    fn load(ws: &Weights, p: &str) -> Result<Self, String> {
        let (w, s) = ws.get(&format!("{p}.w"))?;
        let (o, i, k) = (s[0], s[1], s[2]);
        // [o][i][k] → [o][k][i]: pencere [k][i] düzeninde tutulur
        let mut r = vec![0.0; o * i * k];
        for a in 0..o {
            for c in 0..i {
                for t in 0..k {
                    r[a * k * i + t * i + c] = w[a * i * k + c * k + t];
                }
            }
        }
        Ok(CausalConv { lin: Lin::new(r, Some(ws.vec(&format!("{p}.b"))?), o, i * k), cin: i, hist: vec![0.0; i * k] })
    }
    fn step(&mut self, x: &[f32], y: &mut [f32]) {
        self.hist.copy_within(self.cin.., 0);
        let n = self.hist.len();
        self.hist[n - self.cin..].copy_from_slice(&x[..self.cin]);
        self.lin.apply(&self.hist, y);
    }
}

/// Derinlemesine (kanal başına) nedensel konvolüsyon
struct DwConv {
    w: Vec<f32>, // [k][c]
    b: Vec<f32>,
    k: usize,
    c: usize,
    hist: Vec<f32>, // [k][c]
}

impl DwConv {
    fn load(ws: &Weights, p: &str) -> Result<Self, String> {
        let (w, s) = ws.get(&format!("{p}.w"))?;
        let (c, k) = (s[0], s[1]);
        let mut r = vec![0.0; c * k];
        for ch in 0..c {
            for t in 0..k {
                r[t * c + ch] = w[ch * k + t];
            }
        }
        Ok(DwConv { w: r, b: ws.vec(&format!("{p}.b"))?, k, c, hist: vec![0.0; c * k] })
    }
    fn step(&mut self, x: &[f32], y: &mut [f32]) {
        self.hist.copy_within(self.c.., 0);
        let n = self.hist.len();
        self.hist[n - self.c..].copy_from_slice(x);
        y[..self.c].copy_from_slice(&self.b);
        for t in 0..self.k {
            let (w, h) = (&self.w[t * self.c..(t + 1) * self.c], &self.hist[t * self.c..(t + 1) * self.c]);
            for ((yv, wv), hv) in y.iter_mut().zip(w).zip(h) {
                *yv += wv * hv;
            }
        }
    }
}

const HEADS: usize = 4;

fn softmax(s: &mut [f32]) {
    let m = s.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut z = 0.0;
    for v in s.iter_mut() {
        *v = (*v - m).exp();
        z += *v;
    }
    let r = 1.0 / z;
    s.iter_mut().for_each(|v| *v *= r);
}

/// f32 matris-vektör (satırlar bitişik)
fn matvec32(w: &[f32], x: &[f32], y: &mut [f32]) {
    #[cfg(target_arch = "x86_64")]
    if has_fma() {
        unsafe { matvec_fma(w, None, x, y) };
        return;
    }
    let n = x.len();
    for (o, yo) in y.iter_mut().enumerate() {
        *yo = dot(&w[o * n..(o + 1) * n], x);
    }
}

/// Çok başlı dikkat. Anahtar/değerler baş başına bitişik: k[h][cap][hd]; ilk n satır geçerli.
fn attend(q: &[f32], k: &[f32], v: &[f32], cap: usize, n: usize, c: usize, scores: &mut Vec<f32>, out: &mut [f32]) {
    let hd = c / HEADS;
    out[..c].iter_mut().for_each(|o| *o = 0.0);
    scores.resize(n, 0.0);
    for h in 0..HEADS {
        let base = h * cap * hd;
        matvec32(&k[base..base + n * hd], &q[h * hd..(h + 1) * hd], &mut scores[..n]);
        softmax(&mut scores[..n]);
        let oh = &mut out[h * hd..(h + 1) * hd];
        for (j, &a) in scores[..n].iter().enumerate() {
            for (o, vv) in oh.iter_mut().zip(&v[base + j * hd..base + (j + 1) * hd]) {
                *o += a * vv;
            }
        }
    }
}

/// Öz-dikkat: zaman ekseni 4 faza bölünür, her faz kendi geçmişine nedensel bakar.
struct SelfAttn {
    ln: Ln,
    inp: Lin,
    out: Lin,
    k: [Vec<f32>; 4],
    v: [Vec<f32>; 4],
    len: [usize; 4],
    pos: [usize; 4],
}

/// Çapraz dikkat: sorgu çerçeveden, anahtar/değer konuşmacı gömmesinden (384 belirteç)
struct CrossAttn {
    ln: Ln,
    q: Lin,
    kv: Lin,
    out: Lin,
    k: Vec<f32>,
    v: Vec<f32>,
    n: usize,
}

enum Attn {
    No,
    Self_(SelfAttn),
    Cross(CrossAttn),
}

struct Block {
    attn: Attn,
    dw: DwConv,
    ln: Option<Ln>,
    pw1: Lin,
    pw2: Lin,
    t1: Vec<f32>,
    t2: Vec<f32>,
    t3: Vec<f32>,
    scores: Vec<f32>,
}

impl Block {
    fn load(ws: &Weights, p: &str) -> Result<Self, String> {
        let pw1 = Lin::load(ws, &format!("{p}.pw1"), true)?;
        let pw2 = Lin::load(ws, &format!("{p}.pw2"), true)?;
        let c = pw2.nout;
        let attn = if ws.has(&format!("{p}.in.w")) {
            let w = ATTN_WINDOW * c;
            Attn::Self_(SelfAttn {
                ln: Ln::load(ws, &format!("{p}.attn_ln"))?,
                inp: Lin::load(ws, &format!("{p}.in"), true)?,
                out: Lin::load(ws, &format!("{p}.out"), true)?,
                k: std::array::from_fn(|_| vec![0.0; w]),
                v: std::array::from_fn(|_| vec![0.0; w]),
                len: [0; 4],
                pos: [0; 4],
            })
        } else if ws.has(&format!("{p}.q.w")) {
            Attn::Cross(CrossAttn {
                ln: Ln::load(ws, &format!("{p}.attn_ln"))?,
                q: Lin::load(ws, &format!("{p}.q"), true)?,
                kv: Lin::load(ws, &format!("{p}.kv"), true)?,
                out: Lin::load(ws, &format!("{p}.out"), true)?,
                k: Vec::new(),
                v: Vec::new(),
                n: 0,
            })
        } else {
            Attn::No
        };
        let ln = if ws.has(&format!("{p}.ln.w")) { Some(Ln::load(ws, &format!("{p}.ln"))?) } else { None };
        let inter = pw1.nout;
        Ok(Block {
            attn,
            dw: DwConv::load(ws, &format!("{p}.dw"))?,
            ln,
            pw1,
            pw2,
            t1: vec![0.0; c.max(inter) * 3],
            t2: vec![0.0; c.max(inter) * 3],
            t3: vec![0.0; c.max(inter)],
            scores: Vec::new(),
        })
    }

    fn step(&mut self, x: &mut [f32], t: usize) {
        let c = x.len();
        match &mut self.attn {
            Attn::No => {}
            Attn::Self_(a) => {
                let y = &mut self.t1[..c];
                y.copy_from_slice(x);
                a.ln.apply(y);
                let qkv = &mut self.t2[..3 * c];
                a.inp.apply(y, qkv);
                let ph = t % 4;
                let p = a.pos[ph];
                let hd = c / HEADS;
                for h in 0..HEADS {
                    let d = (h * ATTN_WINDOW + p) * hd;
                    a.k[ph][d..d + hd].copy_from_slice(&qkv[c + h * hd..c + (h + 1) * hd]);
                    a.v[ph][d..d + hd].copy_from_slice(&qkv[2 * c + h * hd..2 * c + (h + 1) * hd]);
                }
                a.pos[ph] = (p + 1) % ATTN_WINDOW;
                a.len[ph] = (a.len[ph] + 1).min(ATTN_WINDOW);
                // Sıra softmax toplamını etkilemez: halka tampon olduğu gibi kullanılır.
                let o = &mut self.t3[..c];
                attend(&qkv[..c], &a.k[ph], &a.v[ph], ATTN_WINDOW, a.len[ph], c, &mut self.scores, o);
                a.out.apply(o, y);
                x.iter_mut().zip(y.iter()).for_each(|(a, b)| *a += b);
            }
            Attn::Cross(a) => {
                let y = &mut self.t1[..c];
                y.copy_from_slice(x);
                a.ln.apply(y);
                let qc = a.q.nout;
                let q = &mut self.t2[..qc];
                a.q.apply(y, q);
                let o = &mut self.t3[..qc];
                attend(q, &a.k, &a.v, a.n, a.n, qc, &mut self.scores, o);
                a.out.apply(o, y);
                x.iter_mut().zip(y.iter()).for_each(|(a, b)| *a += b);
            }
        }
        let h = &mut self.t1[..c];
        self.dw.step(x, h);
        if let Some(ln) = &self.ln {
            ln.apply(h);
        }
        let inter = self.pw1.nout;
        let u = &mut self.t2[..inter];
        self.pw1.apply(h, u);
        u.iter_mut().for_each(|v| *v = gelu(*v));
        let o = &mut self.t3[..c];
        self.pw2.apply(u, o);
        x.iter_mut().zip(o.iter()).for_each(|(a, b)| *a += b);
    }

    /// Çapraz dikkat için konuşmacı belirteçlerinden anahtar/değerleri hesaplar.
    fn set_speaker(&mut self, tokens: &[f32], n: usize) {
        if let Attn::Cross(a) = &mut self.attn {
            let qc = a.q.nout;
            let cin = a.kv.nin;
            a.k = vec![0.0; n * qc];
            a.v = vec![0.0; n * qc];
            let mut kv = vec![0.0; 2 * qc];
            let hd = qc / HEADS;
            for j in 0..n {
                a.kv.apply(&tokens[j * cin..(j + 1) * cin], &mut kv);
                for h in 0..HEADS {
                    let d = (h * n + j) * hd;
                    a.k[d..d + hd].copy_from_slice(&kv[h * hd..(h + 1) * hd]);
                    a.v[d..d + hd].copy_from_slice(&kv[qc + h * hd..qc + (h + 1) * hd]);
                }
            }
            a.n = n;
        }
    }
}

/// ConvNeXt yığını: gömme konvolüsyonu (+LN) → bloklar → (+son LN)
struct Stack {
    embed: CausalConv,
    ln: Option<Ln>,
    blocks: Vec<Block>,
    final_ln: Option<Ln>,
    t: usize,
}

impl Stack {
    fn load(ws: &Weights, p: &str) -> Result<Self, String> {
        let mut blocks = Vec::new();
        while ws.has(&format!("{p}.b{}.pw1.w", blocks.len())) {
            blocks.push(Block::load(ws, &format!("{p}.b{}", blocks.len()))?);
        }
        Ok(Stack {
            embed: CausalConv::load(ws, &format!("{p}.embed"))?,
            ln: if ws.has(&format!("{p}.ln.w")) { Some(Ln::load(ws, &format!("{p}.ln"))?) } else { None },
            blocks,
            final_ln: if ws.has(&format!("{p}.final_ln.w")) { Some(Ln::load(ws, &format!("{p}.final_ln"))?) } else { None },
            t: 0,
        })
    }
    fn channels(&self) -> usize {
        self.embed.lin.nout
    }
    fn step(&mut self, x: &[f32], y: &mut [f32]) {
        let y = &mut y[..self.channels()];
        self.embed.step(x, y);
        if let Some(ln) = &self.ln {
            ln.apply(y);
        }
        for b in &mut self.blocks {
            b.step(y, self.t);
        }
        if let Some(ln) = &self.final_ln {
            ln.apply(y);
        }
        self.t += 1;
    }
}

// ---------------------------------------------------------------- ağlar

/// Geçerli (dolgusuz) adımlı konvolüsyon + GELU (im2col + matris-vektör). x: [cin][len]
fn conv_valid_gelu(x: &[f32], cin: usize, len: usize, lin: &Lin, k: usize, stride: usize) -> (Vec<f32>, usize) {
    let lout = (len - k) / stride + 1;
    let cout = lin.nout;
    let mut y = vec![0.0; cout * lout];
    let mut col = vec![0.0; cin * k];
    let mut tmp = vec![0.0; cout];
    for t in 0..lout {
        for c in 0..cin {
            col[c * k..(c + 1) * k].copy_from_slice(&x[c * len + t * stride..c * len + t * stride + k]);
        }
        lin.apply(&col, &mut tmp);
        for o in 0..cout {
            y[o * lout + t] = gelu(tmp[o]);
        }
    }
    (y, lout)
}

struct PhoneExtractor {
    fe: Vec<(Lin, usize, usize, usize)>, // (ağırlık [cout][cin·k], cin, k, adım)
    proj_ln: Ln,
    stack: Stack,
    head: Lin,
    t1: Vec<f32>,
    t2: Vec<f32>,
}

impl PhoneExtractor {
    fn load(ws: &Weights) -> Result<Self, String> {
        let mut fe = Vec::new();
        for (i, st) in [5usize, 2, 2, 2, 2, 2].into_iter().enumerate() {
            let (w, s) = ws.get(&format!("pe.fe{i}.w"))?;
            fe.push((Lin::new(w.to_vec(), None, s[0], s[1] * s[2]), s[1], s[2], st));
        }
        Ok(PhoneExtractor {
            fe,
            proj_ln: Ln::load(ws, "pe.proj_ln")?,
            stack: Stack::load(ws, "pe")?,
            head: Lin::load(ws, "pe.head", true)?,
            t1: vec![0.0; 128],
            t2: vec![0.0; 128],
        })
    }
    /// win: 240 örnek (çerçeve başından 40 önce → 40 sonrası). Çıkış: VQ öncesi 128 boyutlu içerik.
    fn step(&mut self, win: &[f32], out: &mut [f32]) {
        let (mut x, mut len, mut cin) = (win.to_vec(), win.len(), 1);
        for (lin, ci, k, st) in &self.fe {
            debug_assert_eq!(*ci, cin);
            let (y, l) = conv_valid_gelu(&x, cin, len, lin, *k, *st);
            x = y;
            len = l;
            cin = lin.nout;
        }
        debug_assert_eq!(len, 1);
        self.proj_ln.apply(&mut x);
        self.stack.step(&x, &mut self.t1);
        self.t1.iter_mut().for_each(|v| *v = gelu(*v));
        self.head.apply(&self.t1, &mut self.t2);
        out[..128].copy_from_slice(&self.t2);
    }
}

/// Perde öznitelikleri: 560 örneklik pencere (16 kHz), Beatrice extract_pitch_features ile aynı.
struct PitchFeatures {
    fft: Arc<dyn RealToComplex<f32>>,
    buf: Vec<f32>,
    spec: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    prev: Vec<Complex<f32>>,
    first: bool,
    cosw: Vec<f32>,
}

impl PitchFeatures {
    const WIN: usize = 560;
    const NB: usize = 64;
    const MAXP: usize = 256;
    const CW: usize = 304;
    fn new(pl: &mut RealFftPlanner<f32>) -> Self {
        let fft = pl.plan_fft_forward(Self::WIN);
        let spec = fft.make_output_vec();
        let scratch = fft.make_scratch_vec();
        let cosw = (0..Self::WIN).map(|n| (std::f32::consts::PI * (n as f32 + 0.5) / Self::WIN as f32).sin()).collect();
        PitchFeatures { buf: fft.make_input_vec(), fft, spec, scratch, prev: vec![Complex::new(0.0, 0.0); Self::NB], first: true, cosw }
    }
    /// y: 560 örnek → (instfreq [192], fark işlevi [256], enerji)
    fn compute(&mut self, y: &[f32], inst: &mut [f32], corr: &mut [f32]) -> f32 {
        self.buf.copy_from_slice(&y[..Self::WIN]);
        let _ = self.fft.process_with_scratch(&mut self.buf, &mut self.spec, &mut self.scratch);
        for k in 0..Self::NB {
            let s = self.spec[k];
            inst[k] = (s.norm() + 1e-5).log10();
            let d = if self.first {
                Complex::new(0.0, 0.0)
            } else {
                let d = s * self.prev[k].conj();
                d / (d.norm() + 1e-5)
            };
            inst[Self::NB + k] = d.re;
            inst[2 * Self::NB + k] = d.im;
            self.prev[k] = s;
        }
        self.first = false;
        // YIN fark işlevi: d(τ) = Σ_j (y[256+j] − y[256+j−τ])², τ = 1..256
        let base = &y[Self::MAXP..Self::MAXP + Self::CW];
        for tau in 1..=Self::MAXP {
            let sh = &y[Self::MAXP - tau..Self::MAXP - tau + Self::CW];
            let mut acc = 0.0f32;
            for (a, b) in base.iter().zip(sh) {
                let d = a - b;
                acc += d * d;
            }
            corr[tau - 1] = (acc.max(0.0) * 2.0 / Self::CW as f32).sqrt();
        }
        let e: f32 = y.iter().zip(&self.cosw).map(|(a, w)| (a * w) * (a * w)).sum();
        e.max(1e-3).log10() * 0.5
    }
}

struct PitchEstimator {
    if0: Lin,
    if1: Lin,
    cr0: Lin,
    cr1: Lin,
    stack: Stack,
    head: Lin,
    a: Vec<f32>,
    b: Vec<f32>,
    c: Vec<f32>,
}

impl PitchEstimator {
    fn load(ws: &Weights) -> Result<Self, String> {
        Ok(PitchEstimator {
            if0: Lin::load(ws, "pi.if0", true)?,
            if1: Lin::load(ws, "pi.if1", true)?,
            cr0: Lin::load(ws, "pi.cr0", true)?,
            cr1: Lin::load(ws, "pi.cr1", true)?,
            stack: Stack::load(ws, "pi")?,
            head: Lin::load(ws, "pi.head", true)?,
            a: vec![0.0; 192],
            b: vec![0.0; 192],
            c: vec![0.0; 192],
        })
    }
    /// Bir öznitelik çerçevesi girer, bir önceki çerçevenin perde logitleri çıkar (gömme gecikmesi 1).
    fn step(&mut self, inst: &[f32], corr: &[f32], logits: &mut [f32]) {
        self.if0.apply(inst, &mut self.a);
        self.a.iter_mut().for_each(|v| *v = gelu(*v));
        self.if1.apply(&self.a, &mut self.b);
        self.cr0.apply(corr, &mut self.a);
        self.a.iter_mut().for_each(|v| *v = gelu(*v));
        self.cr1.apply(&self.a, &mut self.c);
        for (x, y) in self.b.iter_mut().zip(&self.c) {
            *x = gelu(*x + y);
        }
        self.stack.step(&self.b, &mut self.a);
        self.head.apply(&self.a, logits);
    }
}

/// Perde logitlerinden nicemlenmiş perde ve yardımcı öznitelikler (Beatrice sample_pitch)
fn sample_pitch(logits: &[f32], p: &mut Vec<f32>) -> (usize, [f32; 3]) {
    const BW: usize = 4;
    p.clear();
    p.extend_from_slice(&logits[..PITCH_BINS]);
    softmax(p);
    let unvoiced = p[0];
    p[0] = -100.0;
    let nb = PITCH_BINS - BW + 1;
    let band = |i: usize| p[i] + p[i + 1] + p[i + 2] + p[i + 3];
    let mut qb = 0;
    let mut best = f32::NEG_INFINITY;
    for i in 0..nb {
        let b = band(i);
        if b > best {
            best = b;
            qb = i;
        }
    }
    let bpo = BINS_PER_OCTAVE as usize;
    let half = if qb <= bpo { 0.0 } else { band((qb - bpo).max(1)) / (best + 1e-6) };
    let double = if qb > PITCH_BINS - BW - bpo { 0.0 } else { band((qb + bpo).min(PITCH_BINS - BW)) / (best + 1e-6) };
    let mut q = qb;
    for i in qb..qb + BW {
        if p[i] > p[q] {
            q = i;
        }
    }
    (q, [unvoiced, half, double])
}

/// Vocoder: ön ağ (çapraz dikkat) + dürtü yanıtı / gürültü / son süzgeç üreteçleri ve sinyal işleme.
struct Vocoder {
    pre: Stack,
    ir: Stack,
    ir_post: Lin,
    ap: Stack,
    ap_post: Lin,
    pf: Stack,
    pf_post: Lin,
    ir_window: Vec<f32>,
    // FFT planları
    ir_inv: Arc<dyn ComplexToReal<f32>>,
    n_fwd: Arc<dyn RealToComplex<f32>>,
    n_inv: Arc<dyn ComplexToReal<f32>>,
    p_fwd: Arc<dyn RealToComplex<f32>>,
    p_inv: Arc<dyn ComplexToReal<f32>>,
    hann: Vec<f32>,
    // durum
    phase: f64,
    periodic: Vec<f32>,
    noise: Vec<f32>,
    exc: Vec<f32>,
    folded: Vec<f32>,
    rng: u64,
    // geçici
    h: Vec<f32>,
    g: Vec<f32>,
    irv: Vec<f32>,
    apv: Vec<f32>,
    pfv: Vec<f32>,
    amp: Vec<f32>,
    ph: Vec<f32>,
    cspec: Vec<Complex<f32>>,
    rbuf: Vec<f32>,
    cbuf: Vec<Complex<f32>>,
    cbuf2: Vec<Complex<f32>>,
    rbuf2: Vec<f32>,
}

impl Vocoder {
    const IR: usize = 512;
    const PF_N: usize = 768;
    fn load(ws: &Weights, pl: &mut RealFftPlanner<f32>) -> Result<Self, String> {
        let ir_inv = pl.plan_fft_inverse(Self::IR);
        let n_fwd = pl.plan_fft_forward(2 * HOP24);
        let n_inv = pl.plan_fft_inverse(2 * HOP24);
        let p_fwd = pl.plan_fft_forward(Self::PF_N);
        let p_inv = pl.plan_fft_inverse(Self::PF_N);
        let n2 = 2 * HOP24;
        Ok(Vocoder {
            pre: Stack::load(ws, "voc.pre")?,
            ir: Stack::load(ws, "voc.ir")?,
            ir_post: Lin::load(ws, "voc.ir_post", true)?,
            ap: Stack::load(ws, "voc.ap")?,
            ap_post: Lin::load(ws, "voc.ap_post", false)?,
            pf: Stack::load(ws, "voc.pf")?,
            pf_post: Lin::load(ws, "voc.pf_post", false)?,
            ir_window: ws.vec("voc.ir_window")?,
            ir_inv,
            n_fwd,
            n_inv,
            p_fwd,
            p_inv,
            hann: (0..n2).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n2 as f32).cos()).collect(),
            phase: 0.0,
            periodic: vec![0.0; HOP24 + Self::IR + 1],
            noise: vec![0.0; n2],
            exc: vec![0.0; HOP24],
            folded: vec![0.0; Self::PF_N],
            rng: 0x9E37_79B9_7F4A_7C15,
            h: vec![0.0; 256],
            g: vec![0.0; 256],
            irv: vec![0.0; Self::IR],
            apv: vec![0.0; HOP24],
            pfv: vec![0.0; Self::IR],
            amp: vec![0.0; Self::IR / 2 + 1],
            ph: vec![0.0; Self::IR / 2 + 1],
            cspec: vec![Complex::new(0.0, 0.0); Self::PF_N / 2 + 1],
            rbuf: vec![0.0; Self::PF_N],
            cbuf: vec![Complex::new(0.0, 0.0); Self::PF_N / 2 + 1],
            cbuf2: vec![Complex::new(0.0, 0.0); Self::PF_N / 2 + 1],
            rbuf2: vec![0.0; Self::PF_N],
        })
    }

    fn uni(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 40) as f32 + 0.5) / (1u64 << 24) as f32
    }

    /// Ön ağ: x (256) girer; 2 çerçeve gecikmeli çıktı self.h'ye yazılır.
    fn prenet(&mut self, x: &[f32]) {
        self.pre.step(x, &mut self.h);
    }

    /// Ön ağ çıktısından (self.h) ve perdeden (Hz) 240 örnek üretir.
    fn synth(&mut self, f0: f32, out: &mut Vec<f32>) {
        // --- ağlar
        self.ir.step(&self.h, &mut self.g);
        self.g.iter_mut().for_each(|v| *v = silu(*v));
        self.ir_post.apply(&self.g, &mut self.irv);
        self.ap.step(&self.h, &mut self.g);
        self.g.iter_mut().for_each(|v| *v = silu(*v));
        self.ap_post.apply(&self.g, &mut self.apv);
        self.pf.step(&self.h, &mut self.g);
        self.g.iter_mut().for_each(|v| *v = silu(*v));
        self.pf_post.apply(&self.g, &mut self.pfv);
        self.pfv[0] += 1.0;

        // --- periyodik bileşen: perde işaretlerinde dürtü yanıtı (pencereli) üst üste ekleme
        let nb = Self::IR / 2 + 1;
        for k in 0..nb {
            self.amp[k] = self.irv[k].exp();
            self.ph[k] = if k == 0 || k == nb - 1 { 0.0 } else { self.irv[nb + k - 1] + if k % 2 == 1 { std::f32::consts::PI } else { 0.0 } };
        }
        let inc = f0 as f64 / 24000.0;
        for n in 0..HOP24 {
            let next = self.phase + inc;
            if next >= 1.0 {
                let numer = 1.0 - self.phase;
                let frac = (numer / (numer + (next - 1.0))) as f32;
                self.pulse(n, frac);
                self.phase = next - 1.0;
            } else {
                self.phase = next;
            }
        }

        // --- periyodik olmayan bileşen: biçimlendirilmiş gürültü (dikdörtgen analiz, Hann sentez)
        let n2 = 2 * HOP24;
        for i in 0..HOP24 {
            self.rbuf[i] = self.exc[i];
        }
        for i in 0..HOP24 {
            let u = self.uni() - 0.5;
            self.exc[i] = u;
            self.rbuf[HOP24 + i] = u;
        }
        {
            let (inp, spec) = (&mut self.rbuf[..n2], &mut self.cbuf[..HOP24 + 1]);
            let _ = self.n_fwd.process(inp, spec);
            spec[0] = Complex::new(0.0, 0.0);
            for k in 1..=HOP24 {
                spec[k] *= self.apv[k - 1];
            }
            spec[HOP24].im = 0.0;
            let _ = self.n_inv.process(spec, &mut self.rbuf2[..n2]);
        }
        let s = 1.0 / n2 as f32;
        for i in 0..n2 {
            self.noise[i] += self.rbuf2[i] * s * self.hann[i];
        }

        // --- son süzgeç (512 dokulu, çerçeve başına) ve üst üste ekleme
        let n3 = Self::PF_N;
        for i in 0..HOP24 {
            self.rbuf[i] = self.periodic[i] + self.noise[i];
        }
        self.rbuf[HOP24..n3].iter_mut().for_each(|v| *v = 0.0);
        let _ = self.p_fwd.process(&mut self.rbuf[..n3], &mut self.cbuf);
        self.rbuf2[..Self::IR].copy_from_slice(&self.pfv);
        self.rbuf2[Self::IR..n3].iter_mut().for_each(|v| *v = 0.0);
        let _ = self.p_fwd.process(&mut self.rbuf2[..n3], &mut self.cbuf2);
        for (a, b) in self.cbuf.iter_mut().zip(&self.cbuf2) {
            *a *= b;
        }
        self.cbuf[0].im = 0.0;
        self.cbuf[n3 / 2].im = 0.0;
        let _ = self.p_inv.process(&mut self.cbuf, &mut self.rbuf[..n3]);
        let s = 1.0 / n3 as f32;
        for i in 0..n3 {
            self.folded[i] += self.rbuf[i] * s;
        }
        out.extend_from_slice(&self.folded[..HOP24]);

        // --- tamponları kaydır
        self.folded.copy_within(HOP24.., 0);
        let l = self.folded.len();
        self.folded[l - HOP24..].iter_mut().for_each(|v| *v = 0.0);
        self.periodic.copy_within(HOP24.., 0);
        let l = self.periodic.len();
        self.periodic[l - HOP24..].iter_mut().for_each(|v| *v = 0.0);
        self.noise.copy_within(HOP24.., 0);
        self.noise[HOP24..].iter_mut().for_each(|v| *v = 0.0);
    }

    /// n. örnekte (kesirli gecikme `frac`) bir dürtü yanıtı ekler.
    fn pulse(&mut self, n: usize, frac: f32) {
        let nb = Self::IR / 2 + 1;
        let w = -std::f32::consts::TAU / Self::IR as f32 * frac;
        for k in 0..nb {
            let p = self.ph[k] + w * k as f32;
            self.cspec[k] = Complex::from_polar(self.amp[k], p);
        }
        self.cspec[0].im = 0.0;
        self.cspec[nb - 1].im = 0.0;
        let _ = self.ir_inv.process(&mut self.cspec[..nb], &mut self.rbuf2[..Self::IR]);
        let s = 1.0 / Self::IR as f32;
        for m in 0..Self::IR {
            self.periodic[n + m] += self.rbuf2[m] * s * self.ir_window[m];
        }
    }
}

// ---------------------------------------------------------------- dönüştürücü

/// Ses ayarları
#[derive(Clone, Debug)]
pub struct Voice {
    /// Modeldeki konuşmacı sırası
    pub spk: usize,
    /// Hedef ortalama perde (Hz). 0 → kaydırma yalnızca `kaydirma` ile.
    pub perde: f32,
    /// Perde dalgalanmasının ölçeği (1 = olduğu gibi)
    pub ifade: f32,
    /// Sabit kaydırma (yarım ton), `perde` = 0 iken
    pub kaydirma: f32,
    /// Biçimlendirici (formant) kaydırma, yarım ton (−2..2)
    pub formant: f32,
}

/// Hata ayıklama/doğrulama için ara çıktılar (çerçeve başına)
#[derive(Default)]
pub struct Trace {
    pub on: bool,
    pub frames: HashMap<&'static str, Vec<Vec<f32>>>,
}

impl Trace {
    fn put(&mut self, k: &'static str, v: &[f32]) {
        if self.on {
            self.frames.entry(k).or_default().push(v.to_vec());
        }
    }
}

pub struct Converter {
    pe: PhoneExtractor,
    pf: PitchFeatures,
    pi: PitchEstimator,
    voc: Vocoder,
    // üreteç gömmeleri
    embed_phone: Lin,
    embed_qpitch: Vec<f32>,
    embed_pf: Lin,
    cond: Vec<f32>,
    codebook: Vec<f32>,
    voice: Voice,
    // akış durumu
    buf: Vec<f32>,
    avg_bin: f32,
    n_voiced: u32,
    /// Sessizlik kapısı: kazanç ve tutma sayacı (çerçeve)
    gate: f32,
    hold: u32,
    // geçici
    phone: Vec<f32>,
    inst: Vec<f32>,
    corr: Vec<f32>,
    logits: Vec<f32>,
    prob: Vec<f32>,
    x: Vec<f32>,
    t: Vec<f32>,
    sims: Vec<(f32, usize)>,
    pub dbg: Trace,
}

/// Perde (Hz) ↔ Beatrice perde kutusu (55 Hz · 2^(q/96))
fn hz_to_bin(f: f32) -> f32 {
    BINS_PER_OCTAVE * (f / 55.0).log2()
}

impl Converter {
    pub fn new(ws: &Weights, voice: Voice) -> Result<Self, String> {
        let mut pl = RealFftPlanner::new();
        let pf = PitchFeatures::new(&mut pl);
        let mut c = Converter {
            pe: PhoneExtractor::load(ws)?,
            pf,
            pi: PitchEstimator::load(ws)?,
            voc: Vocoder::load(ws, &mut pl)?,
            embed_phone: Lin::load(ws, "g.embed_phone", true)?,
            embed_qpitch: ws.vec("g.embed_qpitch")?,
            embed_pf: Lin::load(ws, "g.embed_pf", true)?,
            cond: vec![0.0; 256],
            codebook: Vec::new(),
            voice: voice.clone(),
            buf: vec![0.0; 360],
            avg_bin: hz_to_bin(150.0),
            n_voiced: 0,
            gate: 0.0,
            hold: 0,
            phone: vec![0.0; 128],
            inst: vec![0.0; 192],
            corr: vec![0.0; 256],
            logits: vec![0.0; PITCH_BINS],
            prob: Vec::with_capacity(PITCH_BINS),
            x: vec![0.0; 256],
            t: vec![0.0; 256],
            sims: Vec::with_capacity(512),
            dbg: Trace::default(),
        };
        c.ses_kur(ws, voice)?;
        Ok(c)
    }

    /// Hedef perde ve tonlama konuşurken de değişebilir.
    pub fn ayarla(&mut self, perde: f32, ifade: f32) {
        (self.voice.perde, self.voice.ifade) = (perde, ifade);
    }

    fn ses_kur(&mut self, ws: &Weights, v: Voice) -> Result<(), String> {
        let (spk, s) = ws.get("g.spk")?;
        if v.spk >= s[0] {
            return Err(format!("modelde {} konuşmacı var, {} istendi", s[0], v.spk));
        }
        let (fm, _) = ws.get("g.formant")?;
        let fi = ((v.formant.clamp(-2.0, 2.0) + 2.0) * 2.0).round() as usize;
        for i in 0..256 {
            self.cond[i] = spk[v.spk * 256 + i] + fm[fi * 256 + i];
        }
        let (cb, cs) = ws.get("g.codebooks")?;
        let n = cs[1] * cs[2];
        self.codebook = cb[v.spk * n..(v.spk + 1) * n].to_vec();
        let (kv, ks) = ws.get("g.kv_spk")?;
        let m = ks[1] * ks[2];
        let tokens = &kv[v.spk * m..(v.spk + 1) * m];
        for b in &mut self.voc.pre.blocks {
            b.set_speaker(tokens, ks[1]);
        }
        self.voice = v;
        Ok(())
    }

    /// kNN-VC benzeri nicemleme: en benzer 4 kod sözcüğünün ortalaması
    fn vq(&mut self) {
        let x = &mut self.phone;
        let nrm = x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let c = x.len();
        self.sims.clear();
        for j in 0..self.codebook.len() / c {
            self.sims.push((dot(x, &self.codebook[j * c..(j + 1) * c]) / nrm, j));
        }
        let k = 4;
        self.sims.select_nth_unstable_by(k - 1, |a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        x.iter_mut().for_each(|v| *v = 0.0);
        for &(_, j) in &self.sims[..k] {
            for (a, b) in x.iter_mut().zip(&self.codebook[j * c..(j + 1) * c]) {
                *a += b / k as f32;
            }
        }
    }

    fn shift_pitch(&mut self, q: usize, unvoiced: f32, energy: f32) -> usize {
        if unvoiced < 0.5 && energy > -1.0 {
            self.n_voiced += 1;
            let a = (1.0 / self.n_voiced as f32).max(0.01);
            self.avg_bin += a * (q as f32 - self.avg_bin);
        }
        let v = &self.voice;
        let qf = if v.perde > 0.0 {
            hz_to_bin(v.perde) + v.ifade * (q as f32 - self.avg_bin)
        } else {
            q as f32 + v.kaydirma * BINS_PER_OCTAVE / 12.0
        };
        (qf.round() as isize).clamp(1, PITCH_BINS as isize - 1) as usize
    }

    /// 16 kHz giriş ekler; her tamamlanan 10 ms için `out`a 240 örnek (24 kHz) yazar.
    pub fn push16(&mut self, x: &[f32], out: &mut Vec<f32>) {
        self.buf.extend_from_slice(x);
        while self.buf.len() >= 560 {
            self.step(out);
            self.buf.drain(..HOP16);
        }
    }

    fn step(&mut self, out: &mut Vec<f32>) {
        // 1) içerik: çerçeve s
        let win: Vec<f32> = self.buf[320..560].to_vec();
        let mut ph = std::mem::take(&mut self.phone);
        self.pe.step(&win, &mut ph);
        self.phone = ph;
        self.dbg.put("phone_raw", &self.phone);
        self.vq();
        let r = 1.0 / (self.phone.iter().map(|v| v * v).sum::<f32>() / 128.0 + f32::EPSILON).sqrt();
        self.phone.iter_mut().for_each(|v| *v *= r);
        self.dbg.put("phone", &self.phone);
        // 2) perde: öznitelik çerçevesi s−1 → logit çerçevesi s−2; enerji çerçevesi s−1
        let y: Vec<f32> = self.buf[..560].to_vec();
        let energy = self.pf.compute(&y, &mut self.inst, &mut self.corr);
        self.dbg.put("energy", &[energy]);
        self.pi.step(&self.inst, &self.corr, &mut self.logits);
        self.dbg.put("pitch_logits", &self.logits);
        let (q, feats) = sample_pitch(&self.logits, &mut self.prob);
        let q2 = self.shift_pitch(q, feats[0], energy);
        let hz = 55.0 * (q2 as f32 / BINS_PER_OCTAVE).exp2();
        // 3) üreteç girişi x[s]
        self.embed_phone.apply(&self.phone, &mut self.x);
        self.embed_pf.apply(&[energy, feats[0], feats[1], feats[2]], &mut self.t);
        let qe = &self.embed_qpitch[q2 * 256..(q2 + 1) * 256];
        for i in 0..256 {
            self.x[i] = silu(self.x[i] + self.t[i] + qe[i] + self.cond[i]);
        }
        self.dbg.put("x", &self.x);
        // 4) vocoder: çerçeve s−2
        let xs = std::mem::take(&mut self.x);
        self.voc.prenet(&xs);
        self.x = xs;
        self.dbg.put("prenet", &self.voc.h);
        let n0 = out.len();
        self.voc.synth(hz, out);
        // Sessizlik kapısı: girişte konuşma yokken (DeepFilterNet sonrası ~−52 dBFS altı) model çıkışındaki
        // hafif uğultu/hışırtı duyulmasın. 200 ms tutma, ~50 ms'de kapanma, ~5 ms'de açılma.
        if energy > GATE_ENERGY {
            self.hold = 20;
        } else {
            self.hold = self.hold.saturating_sub(1);
        }
        let target = if self.hold > 0 { 1.0 } else { 0.0 };
        let rate = if target > self.gate { 1.0 / 120.0 } else { 1.0 / 1200.0 };
        for v in &mut out[n0..] {
            self.gate += (target - self.gate).clamp(-rate, rate);
            *v *= self.gate;
        }
        if self.dbg.on {
            let irv = self.voc.irv.clone();
            let apv = self.voc.apv.clone();
            let pfv = self.voc.pfv.clone();
            self.dbg.put("ir", &irv);
            self.dbg.put("ap", &apv);
            self.dbg.put("pf", &pfv);
            self.dbg.put("hz", &[hz]);
            let o = out[n0..].to_vec();
            self.dbg.put("y", &o);
        }
    }
}

// ---------------------------------------------------------------- 48 kHz uçları

/// Pencereli sinc alçak geçiren (Blackman)
fn lowpass(n: usize, fc: f32, gain: f32) -> Vec<f32> {
    let pi = std::f32::consts::PI;
    let mut h: Vec<f32> = (0..n)
        .map(|i| {
            let m = i as f32 - (n - 1) as f32 / 2.0;
            let s = if m == 0.0 { 2.0 * fc } else { (2.0 * pi * fc * m).sin() / (pi * m) };
            let w = 0.42 - 0.5 * (2.0 * pi * i as f32 / (n - 1) as f32).cos() + 0.08 * (4.0 * pi * i as f32 / (n - 1) as f32).cos();
            s * w
        })
        .collect();
    let s: f32 = h.iter().sum();
    h.iter_mut().for_each(|v| *v *= gain / s);
    h
}

/// 48 kHz → 16 kHz akış seyreltici
struct Down3 {
    h: Vec<f32>,
    hist: Vec<f32>,
    phase: usize,
}

impl Down3 {
    fn new() -> Self {
        let h: Vec<f32> = lowpass(96, 7400.0 / 48000.0, 1.0).into_iter().rev().collect();
        Down3 { hist: vec![0.0; h.len()], h, phase: 0 }
    }
    fn run(&mut self, x: &[f32], out: &mut Vec<f32>) {
        let n = self.h.len();
        for &v in x {
            self.hist.push(v);
            self.phase += 1;
            if self.phase == 3 {
                self.phase = 0;
                let l = self.hist.len();
                out.push(dot(&self.h, &self.hist[l - n..]));
            }
        }
        let l = self.hist.len();
        if l > 4 * n {
            self.hist.drain(..l - n);
        }
    }
}

/// 24 kHz → 48 kHz akış ara değerleyici (çok fazlı)
struct Up2 {
    h0: Vec<f32>,
    h1: Vec<f32>,
    hist: Vec<f32>,
}

impl Up2 {
    fn new() -> Self {
        let h = lowpass(64, 11000.0 / 48000.0, 2.0);
        // y[2m+r] = Σ_j h[2j+r]·x[m−j]  →  geçmişle iç çarpım için ters çevrilmiş fazlar
        let h0: Vec<f32> = h.iter().step_by(2).rev().cloned().collect();
        let h1: Vec<f32> = h.iter().skip(1).step_by(2).rev().cloned().collect();
        Up2 { hist: vec![0.0; h0.len()], h0, h1 }
    }
    fn run(&mut self, x: &[f32], out: &mut Vec<f32>) {
        let n = self.h0.len();
        for &v in x {
            self.hist.push(v);
            let l = self.hist.len();
            let w = &self.hist[l - n..];
            out.push(dot(&self.h0, w));
            out.push(dot(&self.h1, w));
        }
        let l = self.hist.len();
        if l > 4 * n {
            self.hist.drain(..l - n);
        }
    }
}

/// 48 kHz ses yolu için tam akış: seyreltme → dönüştürücü → ara değerleme.
pub struct Stream48 {
    pub conv: Converter,
    down: Down3,
    up: Up2,
    t16: Vec<f32>,
    t24: Vec<f32>,
    t48: Vec<f32>,
    q: VecDeque<f32>,
}

impl Stream48 {
    pub fn new(conv: Converter) -> Self {
        Stream48 { conv, down: Down3::new(), up: Up2::new(), t16: Vec::new(), t24: Vec::new(), t48: Vec::new(), q: VecDeque::new() }
    }
    /// Yerinde işler: giriş 48 kHz, çıkış aynı uzunlukta (ilk çağrılarda sessizlikle başlar).
    pub fn process(&mut self, x: &mut [f32]) {
        self.t16.clear();
        self.down.run(x, &mut self.t16);
        self.t24.clear();
        self.conv.push16(&self.t16, &mut self.t24);
        self.t48.clear();
        self.up.run(&self.t24, &mut self.t48);
        self.q.extend(self.t48.iter().copied());
        let pad = x.len().saturating_sub(self.q.len());
        for (i, v) in x.iter_mut().enumerate() {
            *v = if i < pad { 0.0 } else { self.q.pop_front().unwrap_or(0.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f16_donusum() {
        for v in [1.0f32, -2.0, 0.333_251_95, 5.960_464_5e-8, 65504.0, -0.000_061_035_156, 1234.0] {
            assert_eq!(f16_to_f32(f32_to_f16(v)), v, "{v}");
        }
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert!((f16_to_f32(0x3555) - 0.333_251_95).abs() < 1e-6);
        assert!((f16_to_f32(0x0001) - 5.960_464_5e-8).abs() < 1e-12);
    }

    #[test]
    fn nokta_carpim_ayni() {
        let a: Vec<f32> = (0..133).map(|i| (i as f32 * 0.37).sin()).collect();
        let b: Vec<f32> = (0..133).map(|i| (i as f32 * 0.11).cos()).collect();
        let r: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        assert!((dot(&a, &b) - r).abs() < 1e-4);
        // fp16 ağırlıklı çekirdek, her satır boyunda düz hesapla aynı
        for n in [1, 4, 7, 16, 21, 40, 128, 133] {
            let w: Vec<f32> = a.iter().cycle().take(n * 2).map(|v| f16_to_f32(f32_to_f16(*v))).collect();
            let l = Lin::new(w.clone(), Some(vec![0.5, -1.0]), 2, n);
            let mut y = [0.0; 2];
            l.apply(&b[..n], &mut y);
            for (o, y) in y.iter().enumerate() {
                let d: f32 = w[o * n..].iter().zip(&b[..n]).map(|(a, b)| a * b).sum::<f32>() + [0.5, -1.0][o];
                assert!((y - d).abs() < 1e-4, "{n}: {y} {d}");
            }
        }
        assert!((dot_plain(&a, &b) - r).abs() < 1e-4);
    }

    #[test]
    fn yeniden_ornekleme_ton() {
        // 1 kHz ton: 48k → 16k → (×1.5 yok) ; 24k ton → 48k genliği korunmalı
        let mut d = Down3::new();
        let x: Vec<f32> = (0..4800).map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48000.0).sin()).collect();
        let mut y = Vec::new();
        d.run(&x, &mut y);
        assert_eq!(y.len(), 1600);
        let rms = (y[400..].iter().map(|v| v * v).sum::<f32>() / 1200.0).sqrt();
        assert!((rms - 0.7071).abs() < 0.02, "{rms}");
        let mut u = Up2::new();
        let x: Vec<f32> = (0..2400).map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 24000.0).sin()).collect();
        let mut y = Vec::new();
        u.run(&x, &mut y);
        assert_eq!(y.len(), 4800);
        let rms = (y[1000..].iter().map(|v| v * v).sum::<f32>() / 3800.0).sqrt();
        assert!((rms - 0.7071).abs() < 0.02, "{rms}");
    }

    fn read_f32(p: &Path) -> Vec<f32> {
        std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
    }

    /// Resmi Beatrice (toplu, PyTorch) ara çıktılarıyla karşılaştırma.
    /// MOKOKO_BT_MODEL=model_klasoru MOKOKO_BT_REF=ref_klasoru [MOKOKO_BT_SPK=1] cargo test --release referans -- --ignored --nocapture
    #[test]
    #[ignore]
    fn referans() {
        let model = std::env::var("MOKOKO_BT_MODEL").expect("MOKOKO_BT_MODEL");
        let refd = std::path::PathBuf::from(std::env::var("MOKOKO_BT_REF").expect("MOKOKO_BT_REF"));
        let spk: usize = std::env::var("MOKOKO_BT_SPK").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
        let ws = Weights::load(Path::new(&model)).unwrap();
        let mut c = Converter::new(&ws, Voice { spk, perde: 0.0, ifade: 1.0, kaydirma: 0.0, formant: 0.0 }).unwrap();
        c.dbg.on = true;
        let shapes: serde_json::Value = serde_json::from_slice(&std::fs::read(refd.join("shapes.json")).unwrap()).unwrap();
        let x = read_f32(&refd.join("input16k.f32"));
        let mut out = Vec::new();
        let t0 = std::time::Instant::now();
        // sona 3 çerçeve sessizlik: son çerçeveler de üretilsin
        let mut xx = x.clone();
        xx.extend(std::iter::repeat(0.0).take(3 * 160 + 200));
        c.push16(&xx, &mut out);
        let el = t0.elapsed();
        let nsteps = c.dbg.frames["phone"].len();
        println!("{} adım, {:.2} ms/adım (gerçek zamanın %{:.1}'i)", nsteps, el.as_secs_f64() * 1e3 / nsteps as f64, el.as_secs_f64() * 1e3 / nsteps as f64 / 10.0 * 100.0);
        // (ad, akıştaki çerçeve kayması: ref çerçeve t = adım s − kayma)
        let mut worst = 0.0f64;
        for (name, lag) in [("phone_raw", 0usize), ("phone", 0), ("energy", 1), ("pitch_logits", 2), ("x", 0), ("prenet", 2), ("ir", 2), ("ap", 2), ("pf", 2), ("hz", 2)] {
            let sh = &shapes[name];
            let (tn, cn) = (sh[0].as_u64().unwrap() as usize, sh[1].as_u64().unwrap() as usize);
            let r = read_f32(&refd.join(format!("{name}.f32")));
            let got = &c.dbg.frames[name];
            let (mut se, mut sr, mut n) = (0.0f64, 0.0f64, 0);
            let mut per = Vec::new();
            for t in 8..tn - 2 {
                let s = t + lag;
                if s >= got.len() {
                    break;
                }
                let (mut fe, mut fr) = (0.0f64, 0.0f64);
                for k in 0..cn {
                    let a = r[t * cn + k] as f64;
                    let b = got[s][k] as f64;
                    fe += (a - b) * (a - b);
                    fr += a * a;
                }
                se += fe;
                sr += fr;
                per.push((fe / fr.max(1e-12)).sqrt());
                n += 1;
            }
            per.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let rel = (se / sr.max(1e-12)).sqrt();
            let med = per[per.len() / 2];
            worst = worst.max(med);
            println!("{name:>13}: {n} çerçeve, bağıl hata {rel:.4} (ortanca {med:.4}, %90 {:.4})", per[per.len() * 9 / 10]);
        }
        if let Ok(p) = std::env::var("MOKOKO_BT_WAV") {
            let mut f = Vec::new();
            let pcm: Vec<i16> = out.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
            let n = (pcm.len() * 2) as u32;
            f.extend_from_slice(b"RIFF");
            f.extend_from_slice(&(36 + n).to_le_bytes());
            f.extend_from_slice(b"WAVEfmt ");
            f.extend_from_slice(&16u32.to_le_bytes());
            f.extend_from_slice(&1u16.to_le_bytes());
            f.extend_from_slice(&1u16.to_le_bytes());
            f.extend_from_slice(&24000u32.to_le_bytes());
            f.extend_from_slice(&48000u32.to_le_bytes());
            f.extend_from_slice(&2u16.to_le_bytes());
            f.extend_from_slice(&16u16.to_le_bytes());
            f.extend_from_slice(b"data");
            f.extend_from_slice(&n.to_le_bytes());
            for s in pcm {
                f.extend_from_slice(&s.to_le_bytes());
            }
            std::fs::write(p, f).unwrap();
        }
        assert!(worst < 0.1, "en kötü bağıl hata {worst}");
    }

    /// Bileşen süreleri: MOKOKO_BT_MODEL=model_klasoru cargo test --release --lib bt_hiz -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bt_hiz() {
        let ws = Weights::load(Path::new(&std::env::var("MOKOKO_BT_MODEL").unwrap())).unwrap();
        let mut c = Converter::new(&ws, Voice { spk: 0, perde: 200.0, ifade: 1.0, kaydirma: 0.0, formant: 0.0 }).unwrap();
        let n = 500;
        let x: Vec<f32> = (0..560).map(|i| ((i * 7919) % 1000) as f32 / 5000.0 - 0.1).collect();
        let t = |f: &mut dyn FnMut()| {
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                f();
            }
            t0.elapsed().as_secs_f64() * 1e3 / n as f64
        };
        let mut ph = vec![0.0; 128];
        let a = t(&mut || c.pe.step(&x[320..560], &mut ph));
        let (mut inst, mut corr) = (vec![0.0; 192], vec![0.0; 256]);
        let b = t(&mut || {
            c.pf.compute(&x, &mut inst, &mut corr);
        });
        let mut lg = vec![0.0; 448];
        let d = t(&mut || c.pi.step(&inst, &corr, &mut lg));
        let e = t(&mut || c.vq());
        let xx = vec![0.1f32; 256];
        let f = t(&mut || c.voc.prenet(&xx));
        let mut out = Vec::new();
        let g = t(&mut || {
            out.clear();
            c.voc.synth(220.0, &mut out)
        });
        println!("phone {a:.3} ms, perde öznitelik {b:.3}, perde ağı {d:.3}, vq {e:.3}, ön ağ {f:.3}, sentez {g:.3}; toplam {:.3} ms", a + b + d + e + f + g);
    }
}
