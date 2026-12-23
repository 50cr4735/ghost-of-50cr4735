//! DeepFilterNet3'ün (düşük gecikmeli "LL" sürümü) çıkarımı; bu iş için sıfırdan yazılmıştır.
//!
//! Ağın yükünün neredeyse tamamı altı büyük yinelemeli katmandadır (GRU, 512 birim): 10 ms'lik her adımda 9,4 milyon
//! ağırlık baştan sona okunur. 32 bitlik ağırlıklarla bu 38 MB bellek ve saniyede ~4 GB bellek trafiğiydi. Burada
//! 8 bittirler (satır başına ölçekli), programın içinden olduğu gibi okunurlar ve art arda gelen adımlar katman katman
//! birlikte işlenir: her tablo bellekten bir kez geçer. Beş gürültü türünde ölçüldü: 32 bitlik asıl uygulamayla konuşma
//! netliği ve sessizlikteki kalıntı ±0,2 dB içinde aynı, işlemci yükü dörtte biri.
//!
//! Ağ ve sinyal yolu: Schröter vd., DeepFilterNet3 (MIT/Apache-2.0), https://github.com/Rikorose/DeepFilterNet

use crate::beatrice::f16_to_f32;
use realfft::num_complex::Complex32;

/// Adım boyu (48 kHz'de 10 ms)
pub const HOP: usize = 480;
const N: usize = 2 * HOP;
const K: usize = HOP + 1;
/// Kazanç bandı sayısı
const ERB: usize = 32;
/// Derin süzgecin çalıştığı frekans sayısı (50 Hz aralıklı: 0–4,75 kHz) ve baktığı adım sayısı
const DF: usize = 96;
const KAT: usize = 5;
/// Evrişim kanalı ve yinelemeli katman genişliği
const C: usize = 64;
const H: usize = 512;
/// Öznitelik ortalamalarının sönümü (1 sn)
const ALFA: f32 = 0.99;
const PF_BETA: f32 = 0.02;

type Cx = Complex32;

// ---------------------------------------------------------------- hesap çekirdekleri

/// Bütün küçük döngüler iki kez derlenir: AVX2+FMA'lı işlemciler ve ötekiler için (`F`).
#[inline(always)]
fn ca<const F: bool>(a: f32, b: f32, c: f32) -> f32 {
    if F { a.mul_add(b, c) } else { a * b + c }
}

/// y += a·x
#[inline(always)]
fn ekle<const F: bool>(y: &mut [f32], a: f32, x: &[f32]) {
    for (y, x) in y.iter_mut().zip(x) {
        *y = ca::<F>(a, *x, *y);
    }
}

/// y += a₀·x₀ + a₁·x₁ + a₂·x₂ + a₃·x₃ (`x` art arda dört dizi). Dört ayrı `ekle`yle aynı sonuç; `y` bellekten dört kez
/// yerine bir kez okunup yazılır.
#[inline(always)]
fn ekle4<const F: bool>(y: &mut [f32; C], a: &[f32; 4], x: &[f32]) {
    let x: &[f32; 4 * C] = x.try_into().unwrap();
    for i in 0..C {
        let t = ca::<F>(a[0], x[i], y[i]);
        let t = ca::<F>(a[1], x[C + i], t);
        let t = ca::<F>(a[2], x[2 * C + i], t);
        y[i] = ca::<F>(a[3], x[3 * C + i], t);
    }
}

/// y += w·x (eleman eleman)
#[inline(always)]
fn ekle_w<const F: bool>(y: &mut [f32], w: &[f32], x: &[f32]) {
    for ((y, w), x) in y.iter_mut().zip(w).zip(x) {
        *y = ca::<F>(*w, *x, *y);
    }
}

#[inline(always)]
fn relu(x: &mut [f32]) {
    x.iter_mut().for_each(|v| *v = v.max(0.0));
}

/// eˣ (|x| ≤ 87; göreli hata ~2·10⁻⁷). Dallanma ve tablo yok: döngüler vektörleşir.
#[inline(always)]
fn us<const F: bool>(x: f32) -> f32 {
    const M: f32 = 12_582_912.0; // 1,5·2²³: toplayınca tamsayıya yuvarlar
    let x = x.clamp(-87.0, 87.0);
    let t = ca::<F>(x, std::f32::consts::LOG2_E, M);
    let n = t - M;
    let r = ca::<F>(n, -0.693_359_4, x);
    let r = ca::<F>(n, 2.121_944_4e-4, r);
    let p = ca::<F>(1.987_569_1e-4, r, 1.398_199_9e-3);
    let p = ca::<F>(p, r, 8.333_452e-3);
    let p = ca::<F>(p, r, 4.166_579_6e-2);
    let p = ca::<F>(p, r, 1.666_666_5e-1);
    let p = ca::<F>(p, r, 0.5);
    let p = ca::<F>(p, r * r, r) + 1.0;
    p * f32::from_bits((t.to_bits().wrapping_sub(M.to_bits()).wrapping_add(127)) << 23)
}

#[inline(always)]
fn sigmoid<const F: bool>(x: f32) -> f32 {
    1.0 / (1.0 + us::<F>(-x))
}

#[inline(always)]
fn tanh<const F: bool>(x: f32) -> f32 {
    1.0 - 2.0 / (1.0 + us::<F>(2.0 * x))
}

// ---------------------------------------------------------------- büyük ağırlık tabloları

/// `araclar/gurultu_modeli.py` çıktısı
static MODEL: &[u8] = include_bytes!("dfn3ll.bin");

/// 8 bitlik `satir`×H tablo: dört satır 16'şar sütunluk dilimler hâlinde iç içedir, okuma bellekte hep ileri doğrudur.
struct Tablo {
    w: &'static [u8],
    olcek: Vec<f32>,
}

/// Girdinin 16 bite çevrilmiş en büyük değeri (0x7F7F). 512 × 127 × 32639 < 2³¹: toplam taşmaz; iki bayta ayrılınca üst
/// bayt da işaretli 8 bite sığar (`ayir`).
const EN_BUYUK: f32 = 32_639.0;

impl Tablo {
    /// y[a] = tablo · x[a] (`x` ve `y` adım adım dizili; hepsi tek geçişte)
    fn carp(&self, x: &[f32], y: &mut [f32], q: &mut Vec<i16>) {
        // Girdi her adımda kendi en büyüğüne göre 16 bite çevrilir.
        q.clear();
        let mut carpan = [0f32; EN_COK];
        for (x, c) in x.chunks_exact(H).zip(&mut carpan) {
            let m = x.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
            let k = EN_BUYUK / m;
            q.extend(x.iter().map(|v| (v * k).round_ties_even() as i16));
            *c = m / EN_BUYUK;
        }
        #[cfg(target_arch = "aarch64")]
        if dotprod() {
            ayir(q);
        }
        let satir = self.olcek.len();
        let mut ara = [[0i32; 4]; EN_COK];
        let ara = &mut ara[..x.len() / H];
        for (blok, (w, olcek)) in self.w.chunks_exact(4 * H).zip(self.olcek.chunks_exact(4)).enumerate() {
            carp4(w, q, ara);
            for ((y, ara), c) in y.chunks_exact_mut(satir).zip(&*ara).zip(&carpan) {
                for ((y, a), o) in y[blok * 4..][..4].iter_mut().zip(ara).zip(olcek) {
                    *y = *a as f32 * c * o;
                }
            }
        }
    }
}

/// Bir seferde birlikte işlenen en çok adım
pub const EN_COK: usize = 8;

#[cfg(target_arch = "x86_64")]
fn avx2() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma"))
}

/// 8 bitlik çarpıp toplama komutu (`SDOT`): 2018'den beri çıkan telefonların neredeyse hepsinde var.
#[cfg(target_arch = "aarch64")]
fn dotprod() -> bool {
    std::arch::is_aarch64_feature_detected!("dotprod")
}

/// 16 bitlik her sayıyı `üst·256 + alt` olarak iki işaretli bayta ayırır; 16 sayının önce alt, sonra üst baytları dizilir.
/// `SDOT` böylece 16 bitlik girdiyle de tam sonuç verir.
#[cfg(target_arch = "aarch64")]
fn ayir(q: &mut [i16]) {
    use std::arch::aarch64::*;
    for q in q.chunks_exact_mut(16) {
        let p = q.as_mut_ptr() as *mut i8;
        // SAFETY: `q` 32 bayttır; NEON her 64 bit ARM'da vardır.
        unsafe {
            let (a, b) = (vld1q_s8(p), vld1q_s8(p.add(16)));
            let (alt, ust) = (vuzp1q_s8(a, b), vuzp2q_s8(a, b));
            vst1q_s8(p, alt);
            vst1q_s8(p.add(16), vsubq_s8(ust, vshrq_n_s8::<7>(alt)));
        }
    }
}

/// Dört satırın (iç içe) her adımın girdisiyle çarpımı (`SDOT` varsa girdi `ayir`dan geçmiş olmalı)
fn carp4(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    assert!(w.len() == 4 * H && q.len() == y.len() * H);
    #[cfg(target_arch = "x86_64")]
    // SAFETY: boylar yukarıda denetlendi; AVX2'li olan yalnızca işlemci biliyorsa çağrılır, SSE2 her x86-64'te vardır.
    unsafe {
        if avx2() { carp4_avx2(w, q, y) } else { carp4_sse2(w, q, y) }
    }
    #[cfg(target_arch = "aarch64")]
    for (q, y) in q.chunks(2 * H).zip(y.chunks_mut(2)) {
        // SAFETY: boylar yukarıda denetlendi; SDOT yalnızca işlemci biliyorsa kullanılır, NEON her 64 bit ARM'da vardır.
        unsafe {
            match (dotprod(), y.len()) {
                (true, 2) => carp4_dot::<2>(w, q, y),
                (true, _) => carp4_dot::<1>(w, q, y),
                (false, 2) => carp4_neon::<2>(w, q, y),
                (false, _) => carp4_neon::<1>(w, q, y),
            }
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    carp4_duz(w, q, y)
}

/// `A` adım birlikte: ağırlıklar bir kez okunur.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,dotprod")]
unsafe fn carp4_dot<const A: usize>(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    use std::arch::aarch64::*;
    let (w, q) = (w.as_ptr() as *const i8, q.as_ptr() as *const i8);
    let (mut alt, mut ust) = ([[vdupq_n_s32(0); 4]; A], [[vdupq_n_s32(0); 4]; A]);
    for i in 0..H / 16 {
        let mut x = [[vdupq_n_s8(0); 2]; A];
        for (a, x) in x.iter_mut().enumerate() {
            let q = q.add((a * H + i * 16) * 2);
            *x = [vld1q_s8(q), vld1q_s8(q.add(16))];
        }
        for j in 0..4 {
            let v = vld1q_s8(w.add(i * 64 + j * 16));
            for a in 0..A {
                alt[a][j] = vdotq_s32(alt[a][j], v, x[a][0]);
                ust[a][j] = vdotq_s32(ust[a][j], v, x[a][1]);
            }
        }
    }
    for a in 0..A {
        for j in 0..4 {
            y[a][j] = vaddvq_s32(vaddq_s32(alt[a][j], vshlq_n_s32::<8>(ust[a][j])));
        }
    }
}

/// `SDOT` bilmeyen işlemciler için; `A` adım birlikte: ağırlıklar bir kez okunup genişletilir.
#[cfg(target_arch = "aarch64")]
unsafe fn carp4_neon<const A: usize>(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    use std::arch::aarch64::*;
    let mut s = [[vdupq_n_s32(0); 4]; A];
    for i in 0..H / 16 {
        let mut x = [[vdupq_n_s16(0); 2]; A];
        for (a, x) in x.iter_mut().enumerate() {
            let q = q.as_ptr().add(a * H + i * 16);
            *x = [vld1q_s16(q), vld1q_s16(q.add(8))];
        }
        for j in 0..4 {
            let v = vld1q_s8(w.as_ptr().add(i * 64 + j * 16) as *const i8);
            let v = [vmovl_s8(vget_low_s8(v)), vmovl_high_s8(v)];
            for a in 0..A {
                for (v, x) in v.into_iter().zip(x[a]) {
                    s[a][j] = vmlal_s16(s[a][j], vget_low_s16(v), vget_low_s16(x));
                    s[a][j] = vmlal_high_s16(s[a][j], v, x);
                }
            }
        }
    }
    for a in 0..A {
        for j in 0..4 {
            y[a][j] = vaddvq_s32(s[a][j]);
        }
    }
}

#[cfg(any(test, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
fn carp4_duz(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    for (q, y) in q.chunks_exact(H).zip(y) {
        *y = [0; 4];
        for (w, q) in w.chunks_exact(64).zip(q.chunks_exact(16)) {
            for (w, y) in w.chunks_exact(16).zip(y.iter_mut()) {
                *y += w.iter().zip(q).map(|(w, q)| *w as i8 as i32 * *q as i32).sum::<i32>();
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn carp4_sse2(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    use std::arch::x86_64::*;
    for (a, y) in y.iter_mut().enumerate() {
        let mut s = [_mm_setzero_si128(); 4];
        for i in 0..H / 16 {
            let x = _mm_loadu_si128(q.as_ptr().add(a * H + i * 16) as *const __m128i);
            let z = _mm_loadu_si128(q.as_ptr().add(a * H + i * 16 + 8) as *const __m128i);
            for (j, s) in s.iter_mut().enumerate() {
                let v = _mm_loadu_si128(w.as_ptr().add(i * 64 + j * 16) as *const __m128i);
                let isaret = _mm_cmpgt_epi8(_mm_setzero_si128(), v);
                let alt = _mm_madd_epi16(_mm_unpacklo_epi8(v, isaret), x);
                let ust = _mm_madd_epi16(_mm_unpackhi_epi8(v, isaret), z);
                *s = _mm_add_epi32(*s, _mm_add_epi32(alt, ust));
            }
        }
        for (y, s) in y.iter_mut().zip(s) {
            let s = _mm_add_epi32(s, _mm_shuffle_epi32(s, 0b1110));
            *y = _mm_cvtsi128_si32(_mm_add_epi32(s, _mm_shuffle_epi32(s, 1)));
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn carp4_avx2(w: &[u8], q: &[i16], y: &mut [[i32; 4]]) {
    use std::arch::x86_64::*;
    #[inline(always)]
    unsafe fn topla(a: [__m256i; 4]) -> [i32; 4] {
        let b = _mm256_hadd_epi32(_mm256_hadd_epi32(a[0], a[1]), _mm256_hadd_epi32(a[2], a[3]));
        let mut o = [0i32; 4];
        _mm_storeu_si128(o.as_mut_ptr() as *mut __m128i, _mm_add_epi32(_mm256_castsi256_si128(b), _mm256_extracti128_si256(b, 1)));
        o
    }
    let mut a = 0;
    // İkişer adım: ağırlıklar bir kez açılır, iki girdiyle çarpılır.
    while a + 2 <= y.len() {
        let (mut s, mut u) = ([_mm256_setzero_si256(); 4], [_mm256_setzero_si256(); 4]);
        for i in 0..H / 16 {
            let x = _mm256_loadu_si256(q.as_ptr().add(a * H + i * 16) as *const __m256i);
            let z = _mm256_loadu_si256(q.as_ptr().add((a + 1) * H + i * 16) as *const __m256i);
            for j in 0..4 {
                let v = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.as_ptr().add(i * 64 + j * 16) as *const __m128i));
                s[j] = _mm256_add_epi32(s[j], _mm256_madd_epi16(v, x));
                u[j] = _mm256_add_epi32(u[j], _mm256_madd_epi16(v, z));
            }
        }
        y[a] = topla(s);
        y[a + 1] = topla(u);
        a += 2;
    }
    if a < y.len() {
        let mut s = [_mm256_setzero_si256(); 4];
        for i in 0..H / 16 {
            let x = _mm256_loadu_si256(q.as_ptr().add(a * H + i * 16) as *const __m256i);
            for j in 0..4 {
                let v = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.as_ptr().add(i * 64 + j * 16) as *const __m128i));
                s[j] = _mm256_add_epi32(s[j], _mm256_madd_epi16(v, x));
            }
        }
        y[a] = topla(s);
    }
}

// ---------------------------------------------------------------- katmanlar

/// Ağırlık dosyasını baştan sona okur.
struct Okur(&'static [u8]);

impl Okur {
    fn bayt(&mut self, n: usize) -> &'static [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    /// 16 bitlik kayan noktalı tablo
    fn al(&mut self, n: usize) -> Vec<f32> {
        self.bayt(n * 2).chunks_exact(2).map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]]))).collect()
    }
    fn tablo(&mut self) -> Tablo {
        let olcek = self.bayt(3 * H * 4).chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Tablo { w: self.bayt(3 * H * H), olcek }
    }
}

/// Kanal başına evrişim (zamanda nedensel, frekansta 3 geniş) + kanalları karıştıran katman + ReLU.
/// Veri düzeni [frekans][kanal].
struct Evrisim {
    /// Zamandaki genişlik, frekans adımı, girişin frekans sayısı
    kt: usize,
    adim: usize,
    f: usize,
    w: Vec<f32>,
    /// [giriş kanalı][çıkış kanalı]; yoksa kanallar karışmaz
    p: Vec<f32>,
    b: Vec<f32>,
    /// Önceki `kt - 1` girişi izleyen halka
    gec: Vec<f32>,
    bas: usize,
}

impl Evrisim {
    fn oku(o: &mut Okur, kt: usize, adim: usize, f: usize, karisik: bool) -> Evrisim {
        // [kanal][zaman][3] → [zaman][3][kanal]
        let h = o.al(C * kt * 3);
        let mut w = vec![0.0; C * kt * 3];
        for c in 0..C {
            for i in 0..kt * 3 {
                w[i * C + c] = h[c * kt * 3 + i];
            }
        }
        let p = if karisik { devrik(&o.al(C * C), C, C) } else { vec![] };
        Evrisim { kt, adim, f, w, p, b: o.al(C), gec: vec![0.0; kt * f * C], bas: 0 }
    }

    #[inline(always)]
    fn isle<const F: bool>(&mut self, x: &[f32], y: &mut [f32]) {
        let boy = self.f * C;
        self.bas = (self.bas + 1) % self.kt;
        self.gec[self.bas * boy..][..boy].copy_from_slice(x);
        for (i, y) in y.chunks_exact_mut(C).enumerate() {
            let mut a = [0f32; C];
            for t in 0..self.kt {
                let x = &self.gec[(self.bas + 1 + t) % self.kt * boy..][..boy];
                for k in 0..3 {
                    let f = i * self.adim + k;
                    if f >= 1 && f <= self.f {
                        ekle_w::<F>(&mut a, &self.w[(t * 3 + k) * C..][..C], &x[(f - 1) * C..][..C]);
                    }
                }
            }
            karistir::<F>(&self.p, &self.b, &a, y);
        }
    }
}

fn devrik(w: &[f32], satir: usize, sutun: usize) -> Vec<f32> {
    (0..satir * sutun).map(|i| w[i % satir * sutun + i / satir]).collect()
}

/// y = ReLU(b + pᵀ·a); `p` boşsa y = ReLU(b + a)
#[inline(always)]
fn karistir<const F: bool>(p: &[f32], b: &[f32], a: &[f32; C], y: &mut [f32]) {
    let mut s: [f32; C] = b.try_into().unwrap();
    if p.is_empty() {
        s.iter_mut().zip(a).for_each(|(s, a)| *s += a);
    } else {
        for (a, p) in a.chunks_exact(4).zip(p.chunks_exact(4 * C)) {
            ekle4::<F>(&mut s, a.try_into().unwrap(), p);
        }
    }
    relu(&mut s);
    y.copy_from_slice(&s);
}

/// Ters evrişim (frekans sayısını ikiye katlar) + karıştırma + ReLU
struct Katla {
    w: Vec<f32>,
    p: Vec<f32>,
    b: Vec<f32>,
}

impl Katla {
    fn oku(o: &mut Okur) -> Katla {
        Katla { w: devrik(&o.al(C * 3), C, 3), p: devrik(&o.al(C * C), C, C), b: o.al(C) }
    }
    #[inline(always)]
    fn isle<const F: bool>(&self, x: &[f32], y: &mut [f32]) {
        for (i, y) in y.chunks_exact_mut(C).enumerate() {
            let mut a = [0f32; C];
            if i % 2 == 0 {
                ekle_w::<F>(&mut a, &self.w[C..2 * C], &x[i / 2 * C..][..C]);
            } else {
                ekle_w::<F>(&mut a, &self.w[2 * C..], &x[i / 2 * C..][..C]);
                if let Some(s) = x.get((i / 2 + 1) * C..(i / 2 + 2) * C) {
                    ekle_w::<F>(&mut a, &self.w[..C], s);
                }
            }
            karistir::<F>(&self.p, &self.b, &a, y);
        }
    }
}

/// Gruplara bölünmüş doğrusal katman: ağırlık [grup][giriş][çıkış]
struct Gruplu {
    w: Vec<f32>,
    gir: usize,
    cik: usize,
}

impl Gruplu {
    fn oku(o: &mut Okur, grup: usize, gir: usize, cik: usize) -> Gruplu {
        Gruplu { w: o.al(grup * gir * cik), gir, cik }
    }
    #[inline(always)]
    fn isle<const F: bool>(&self, x: &[f32], y: &mut [f32]) {
        y.fill(0.0);
        for ((x, y), w) in x.chunks_exact(self.gir).zip(y.chunks_exact_mut(self.cik)).zip(self.w.chunks_exact(self.gir * self.cik)) {
            for (x, w) in x.iter().zip(w.chunks_exact(self.cik)) {
                if *x != 0.0 {
                    ekle::<F>(y, *x, w);
                }
            }
        }
    }
}

struct Gru {
    w: Tablo,
    r: Tablo,
    /// Sapmalar: [z, r, h] girdi ve durum tarafı (z ve r'de toplanmış)
    bw: Vec<f32>,
    br: Vec<f32>,
    h: Vec<f32>,
}

impl Gru {
    fn oku(o: &mut Okur) -> Gru {
        let (w, r) = (o.tablo(), o.tablo());
        let b = o.al(6 * H);
        Gru { w, r, bw: b[..3 * H].to_vec(), br: b[3 * H..].to_vec(), h: vec![0.0; H] }
    }
    /// `x` [adım][H]: yerinde. (PyTorch'un GRU'su: sıfırlama kapısı çarpımdan sonra uygulanır.)
    #[inline(always)]
    fn isle<const F: bool>(&mut self, x: &mut [f32], g: &mut Gecici) {
        g.a.resize(x.len() * 3, 0.0);
        g.b.resize(3 * H, 0.0);
        self.w.carp(x, &mut g.a, &mut g.q);
        for (x, a) in x.chunks_exact_mut(H).zip(g.a.chunks_exact(3 * H)) {
            self.r.carp(&self.h, &mut g.b, &mut g.q);
            let ((az, a), (rz, b)) = (a.split_at(H), g.b.split_at(H));
            let ((ar, ah), (rr, rh)) = (a.split_at(H), b.split_at(H));
            let (bz, br, bh) = (&self.bw[..H], &self.bw[H..2 * H], &self.bw[2 * H..]);
            let (cz, cr, ch) = (&self.br[..H], &self.br[H..2 * H], &self.br[2 * H..]);
            for i in 0..H {
                let z = sigmoid::<F>(az[i] + rz[i] + bz[i] + cz[i]);
                let r = sigmoid::<F>(ar[i] + rr[i] + br[i] + cr[i]);
                let y = tanh::<F>(ah[i] + r * (rh[i] + ch[i]) + bh[i]);
                self.h[i] = y + z * (self.h[i] - y);
            }
            x.copy_from_slice(&self.h);
        }
    }
}

/// Katmanların ortak ara bellekleri
#[derive(Default)]
struct Gecici {
    a: Vec<f32>,
    b: Vec<f32>,
    q: Vec<i16>,
}

// ---------------------------------------------------------------- ağ

/// Bir adımın kodlayıcı çıktıları ve sonuçları
struct Adim {
    e0: Vec<f32>,
    e1: Vec<f32>,
    e2: Vec<f32>,
    e3: Vec<f32>,
    c0: Vec<f32>,
    /// Konuşma/gürültü oranı tahmini (dB)
    lsnr: f32,
    kazanc: [f32; ERB],
    /// Derin süzgeç katsayıları [frekans][adım]
    kat: Vec<Cx>,
    spek: Vec<Cx>,
}

struct Ag {
    // kodlayıcı
    erb: [Evrisim; 4],
    df0: Evrisim,
    df1: Evrisim,
    df_emb: Gruplu,
    emb_in: Gruplu,
    emb_gru: Gru,
    emb_out: Gruplu,
    lsnr_w: Vec<f32>,
    lsnr_b: f32,
    // kazanç çözücüsü
    d_in: Gruplu,
    d_gru: [Gru; 2],
    d_out: Gruplu,
    /// Atlama yolları (e3, e2, e1, e0): ağırlık ve sapma
    yol: [(Vec<f32>, Vec<f32>); 4],
    t3: Evrisim,
    t2: Katla,
    t1: Katla,
    son_w: Vec<f32>,
    son_b: f32,
    son_gec: Vec<f32>,
    // derin süzgeç çözücüsü
    f_in: Gruplu,
    f_gru: [Gru; 3],
    f_atla: Gruplu,
    f_w: Vec<f32>,
    f_p: Vec<f32>,
    f_b: Vec<f32>,
    f_gec: Vec<f32>,
    f_bas: usize,
    f_out: Gruplu,
    g: Gecici,
}

impl Ag {
    fn oku() -> Ag {
        let o = &mut Okur(MODEL);
        let erb = [
            Evrisim::oku(o, 3, 1, ERB, false),
            Evrisim::oku(o, 2, 2, ERB, true),
            Evrisim::oku(o, 2, 2, ERB / 2, true),
            Evrisim::oku(o, 2, 1, ERB / 4, true),
        ];
        let (df0, df1) = (Evrisim::oku(o, 3, 1, DF, true), Evrisim::oku(o, 2, 2, DF, true));
        let df_emb = Gruplu::oku(o, 16, 192, 32);
        let emb_in = Gruplu::oku(o, 16, 32, 32);
        let emb_gru = Gru::oku(o);
        let emb_out = Gruplu::oku(o, 16, 32, 32);
        let (lsnr_w, lsnr_b) = (o.al(H), o.al(1)[0]);
        let d_in = Gruplu::oku(o, 16, 32, 32);
        let d_gru = [Gru::oku(o), Gru::oku(o)];
        let d_out = Gruplu::oku(o, 16, 32, 32);
        let y3 = (o.al(C), o.al(C));
        let t3 = Evrisim::oku(o, 2, 1, ERB / 4, true);
        let y2 = (o.al(C), o.al(C));
        let t2 = Katla::oku(o);
        let y1 = (o.al(C), o.al(C));
        let t1 = Katla::oku(o);
        let y0 = (o.al(C), o.al(C));
        let (son_w, son_b) = (devrik(&o.al(C * 6), C, 6), o.al(1)[0]);
        let f_in = Gruplu::oku(o, 8, 64, 64);
        let f_gru = [Gru::oku(o), Gru::oku(o), Gru::oku(o)];
        let f_atla = Gruplu::oku(o, 16, 32, 32);
        // [çıkış][giriş (32)][zaman] → [zaman][çıkış][giriş]
        let h = o.al(10 * 32 * KAT);
        let f_w = (0..10 * 32 * KAT).map(|i| h[i % 320 * KAT + i / 320]).collect();
        let (f_p, f_b) = (devrik(&o.al(100), 10, 10), o.al(10));
        let f_out = Gruplu::oku(o, 16, 32, 60);
        assert!(o.0.is_empty());
        Ag {
            erb,
            df0,
            df1,
            df_emb,
            emb_in,
            emb_gru,
            emb_out,
            lsnr_w,
            lsnr_b,
            d_in,
            d_gru,
            d_out,
            yol: [y3, y2, y1, y0],
            t3,
            t2,
            t1,
            son_w,
            son_b,
            son_gec: vec![0.0; ERB * C],
            f_in,
            f_gru,
            f_atla,
            f_w,
            f_p,
            f_b,
            f_gec: vec![0.0; KAT * DF * C],
            f_bas: 0,
            f_out,
            g: Gecici::default(),
        }
    }

    /// Kodlayıcı: öznitelikler → gömme [adım][H] ve adımların konuşma/gürültü oranı
    #[inline(always)]
    fn kodla<const F: bool>(&mut self, oz: &[([f32; ERB], [Cx; DF])], a: &mut [Adim], emb: &mut Vec<f32>) {
        emb.clear();
        let mut gx = [0f32; DF * C];
        let mut c1 = [0f32; DF / 2 * C];
        for ((erb, spek), a) in oz.iter().zip(a.iter_mut()) {
            for (g, v) in gx.chunks_exact_mut(C).zip(erb) {
                g.fill(*v);
            }
            self.erb[0].isle::<F>(&gx[..ERB * C], &mut a.e0);
            self.erb[1].isle::<F>(&a.e0, &mut a.e1);
            self.erb[2].isle::<F>(&a.e1, &mut a.e2);
            self.erb[3].isle::<F>(&a.e2, &mut a.e3);
            for (g, v) in gx.chunks_exact_mut(C).zip(spek) {
                g[..C / 2].fill(v.re);
                g[C / 2..].fill(v.im);
            }
            self.df0.isle::<F>(&gx, &mut a.c0);
            self.df1.isle::<F>(&a.c0, &mut c1);
            let mut e = [0f32; H];
            self.df_emb.isle::<F>(&c1, &mut e);
            relu(&mut e);
            e.iter_mut().zip(&a.e3).for_each(|(e, x)| *e += x);
            let mut y = [0f32; H];
            self.emb_in.isle::<F>(&e, &mut y);
            relu(&mut y);
            emb.extend_from_slice(&y);
        }
        self.emb_gru.isle::<F>(emb, &mut self.g);
        for (e, a) in emb.chunks_exact_mut(H).zip(a) {
            let mut y = [0f32; H];
            self.emb_out.isle::<F>(e, &mut y);
            relu(&mut y);
            e.copy_from_slice(&y);
            let s: f32 = y.iter().zip(&self.lsnr_w).map(|(a, b)| a * b).sum();
            a.lsnr = sigmoid::<F>(s + self.lsnr_b) * 50.0 - 15.0;
        }
    }

    /// Band kazançları. `emb` [adım][H]: yerinde kullanılır.
    #[inline(always)]
    fn kazanclar<const F: bool>(&mut self, emb: &mut [f32], a: &mut [&mut Adim]) {
        for e in emb.chunks_exact_mut(H) {
            let mut y = [0f32; H];
            self.d_in.isle::<F>(e, &mut y);
            relu(&mut y);
            e.copy_from_slice(&y);
        }
        for g in &mut self.d_gru {
            g.isle::<F>(emb, &mut self.g);
        }
        let yol = |(w, b): &(Vec<f32>, Vec<f32>), e: &[f32], y: &mut [f32]| {
            for (e, y) in e.chunks_exact(C).zip(y.chunks_exact_mut(C)) {
                for c in 0..C {
                    y[c] += ca::<F>(e[c], w[c], b[c]).max(0.0);
                }
            }
        };
        for (e, a) in emb.chunks_exact(H).zip(a) {
            let mut x = [0f32; H];
            self.d_out.isle::<F>(e, &mut x);
            relu(&mut x);
            yol(&self.yol[0], &a.e3, &mut x);
            let mut y = [0f32; ERB / 4 * C];
            self.t3.isle::<F>(&x, &mut y);
            yol(&self.yol[1], &a.e2, &mut y);
            let mut x = [0f32; ERB / 2 * C];
            self.t2.isle::<F>(&y, &mut x);
            yol(&self.yol[2], &a.e1, &mut x);
            let mut y = [0f32; ERB * C];
            self.t1.isle::<F>(&x, &mut y);
            yol(&self.yol[3], &a.e0, &mut y);
            for (f, k) in a.kazanc.iter_mut().enumerate() {
                let mut s = [0f32; C];
                for (t, x) in [&self.son_gec[..], &y[..]].into_iter().enumerate() {
                    for j in 0..3 {
                        if f + j >= 1 && f + j <= ERB {
                            ekle_w::<F>(&mut s, &self.son_w[(t * 3 + j) * C..][..C], &x[(f + j - 1) * C..][..C]);
                        }
                    }
                }
                *k = sigmoid::<F>(s.iter().sum::<f32>() + self.son_b);
            }
            self.son_gec.copy_from_slice(&y);
        }
    }

    /// Derin süzgeç katsayıları. `emb` [adım][H].
    #[inline(always)]
    fn katsayilar<const F: bool>(&mut self, emb: &[f32], a: &mut [&mut Adim], gx: &mut Vec<f32>) {
        gx.resize(emb.len(), 0.0);
        for (e, y) in emb.chunks_exact(H).zip(gx.chunks_exact_mut(H)) {
            self.f_in.isle::<F>(e, y);
            relu(y);
        }
        for g in &mut self.f_gru {
            g.isle::<F>(gx, &mut self.g);
        }
        for ((e, x), a) in emb.chunks_exact(H).zip(gx.chunks_exact_mut(H)).zip(a) {
            let mut s = [0f32; H];
            self.f_atla.isle::<F>(e, &mut s);
            x.iter_mut().zip(&s).for_each(|(x, s)| *x += s);
            let mut k = [0f32; DF * 10];
            self.f_out.isle::<F>(x, &mut k);
            k.iter_mut().for_each(|v| *v = tanh::<F>(*v));
            // Evrişim yolu: son beş adımın `c0`'ı
            self.f_bas = (self.f_bas + 1) % KAT;
            self.f_gec[self.f_bas * DF * C..][..DF * C].copy_from_slice(&a.c0);
            for (f, (k, cik)) in k.chunks_exact(10).zip(a.kat.chunks_exact_mut(KAT)).enumerate() {
                let mut s = [0f32; 10];
                for t in 0..KAT {
                    let x = &self.f_gec[((self.f_bas + 1 + t) % KAT * DF + f) * C..][..C];
                    let w = &self.f_w[t * 320..][..320];
                    for (o, s) in s.iter_mut().enumerate() {
                        let (x, w) = (&x[o / 5 * 32..][..32], &w[o * 32..][..32]);
                        let mut p = [0f32; 8];
                        for (x, w) in x.chunks_exact(8).zip(w.chunks_exact(8)) {
                            ekle_w::<F>(&mut p, w, x);
                        }
                        *s += p.iter().sum::<f32>();
                    }
                }
                let mut y: [f32; 10] = self.f_b[..].try_into().unwrap();
                for (s, p) in s.iter().zip(self.f_p.chunks_exact(10)) {
                    ekle::<F>(&mut y, *s, p);
                }
                for (n, c) in cik.iter_mut().enumerate() {
                    *c = Cx::new(k[2 * n] + y[2 * n].max(0.0), k[2 * n + 1] + y[2 * n + 1].max(0.0));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- ses → ağ → ses

/// Kulağın frekans çözünürlüğüne göre bandların genişlikleri (en az 2 frekans)
fn bandlar() -> Vec<usize> {
    let erb = |hz: f32| 9.265 * (hz / (24.7 * 9.265)).ln_1p();
    let hz = |e: f32| 24.7 * 9.265 * ((e / 9.265).exp() - 1.0);
    let adim = (erb(24_000.0) - erb(0.0)) / ERB as f32;
    let (mut once, mut fazla) = (0i32, 0i32);
    let mut v: Vec<usize> = (1..=ERB)
        .map(|i| {
            let f = (hz(erb(0.0) + i as f32 * adim) / 50.0).round() as i32;
            let n = f - once - fazla;
            fazla = (2 - n).max(0);
            once = f;
            n.max(2) as usize
        })
        .collect();
    v[ERB - 1] += 1;
    let toplam: usize = v.iter().sum();
    v[ERB - 1] -= toplam - K;
    v
}

pub struct Dfn {
    ag: Ag,
    fft: crate::yanki::Fft,
    pencere: Vec<f32>,
    band: Vec<usize>,
    /// Gürültünün en çok kısılacağı oran (asıl sesten bu kadarı geri karıştırılır)
    sinir: f32,
    ana_gec: Vec<f32>,
    sen_gec: Vec<f32>,
    erb_ort: [f32; ERB],
    spek_ort: [f32; DF],
    /// Son KAT adımın (işlenmemiş) pes yarısı; halka
    gec: Vec<Cx>,
    bas: usize,
    adim: Vec<Adim>,
    oz: Vec<([f32; ERB], [Cx; DF])>,
    emb: Vec<f32>,
    ara: Vec<f32>,
    t: Vec<f32>,
    lsnr: Vec<f32>,
}

impl Dfn {
    /// `kisma_db`: gürültü en çok bu kadar kısılır.
    pub fn new(kisma_db: f32) -> Dfn {
        let pi = std::f64::consts::PI;
        Dfn {
            ag: Ag::oku(),
            fft: crate::yanki::Fft::new(N),
            pencere: (0..N)
                .map(|i| {
                    let s = (0.5 * pi * (i as f64 + 0.5) / HOP as f64).sin();
                    (0.5 * pi * s * s).sin() as f32
                })
                .collect(),
            band: bandlar(),
            sinir: 10f32.powf(-kisma_db / 20.0),
            ana_gec: vec![0.0; HOP],
            sen_gec: vec![0.0; HOP],
            erb_ort: std::array::from_fn(|i| -60.0 - 30.0 * i as f32 / (ERB - 1) as f32),
            spek_ort: std::array::from_fn(|i| 0.001 - 0.0009 * i as f32 / (DF - 1) as f32),
            gec: vec![Cx::default(); KAT * DF],
            bas: 0,
            adim: vec![],
            oz: vec![],
            emb: vec![],
            ara: vec![],
            t: vec![0.0; N],
            lsnr: vec![],
        }
    }

    /// Yerinde işler; çıkış 10 ms gecikir. `x` uzunluğu HOP'un katı, en çok `EN_COK` adım. Adımları birlikte vermek
    /// sonucu değiştirmez, yalnızca işi azaltır. Dönen: adımların konuşma/gürültü oranı tahminleri (dB, −15…35).
    pub fn isle(&mut self, x: &mut [f32]) -> &[f32] {
        assert!(x.len() % HOP == 0 && x.len() <= EN_COK * HOP);
        self.lsnr.clear();
        #[cfg(target_arch = "x86_64")]
        if avx2() {
            // SAFETY: işlemci AVX2 ve FMA biliyor
            unsafe { self.isle_avx2(x) };
            return &self.lsnr;
        }
        // Her 64 bit ARM çarpıp toplamayı (FMA) tek işlemde yapar.
        self.isle_f::<{ cfg!(target_arch = "aarch64") }>(x);
        &self.lsnr
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn isle_avx2(&mut self, x: &mut [f32]) {
        self.isle_f::<true>(x)
    }

    #[inline(always)]
    fn isle_f<const F: bool>(&mut self, x: &mut [f32]) {
        let n = x.len() / HOP;
        while self.adim.len() < n {
            self.adim.push(Adim {
                e0: vec![0.0; ERB * C],
                e1: vec![0.0; ERB / 2 * C],
                e2: vec![0.0; ERB / 4 * C],
                e3: vec![0.0; ERB / 4 * C],
                c0: vec![0.0; DF * C],
                lsnr: 0.0,
                kazanc: [0.0; ERB],
                kat: vec![Cx::default(); DF * KAT],
                spek: vec![Cx::default(); K],
            });
        }
        // 1. Frekanslara ayır, öznitelikleri çıkar. Sayısal sessizlik (ve bozuk değerler) ağa hiç girmez.
        self.oz.clear();
        let mut dolu = 0;
        let mut sira = [usize::MAX; EN_COK];
        for (i, h) in x.chunks_exact(HOP).enumerate() {
            let a = &mut self.adim[dolu];
            if !(1e-7..1e6).contains(&(h.iter().map(|v| v * v).sum::<f32>() / HOP as f32)) {
                continue;
            }
            sira[i] = dolu;
            dolu += 1;
            for j in 0..HOP {
                self.t[j] = self.ana_gec[j] * self.pencere[j];
                self.t[HOP + j] = h[j] * self.pencere[HOP + j];
            }
            self.ana_gec.copy_from_slice(h);
            self.fft.ileri(&mut self.t, &mut a.spek);
            a.spek.iter_mut().for_each(|v| *v *= 1.0 / N as f32);
            let mut erb = [0f32; ERB];
            let mut f = 0;
            for ((e, ort), b) in erb.iter_mut().zip(&mut self.erb_ort).zip(&self.band) {
                let g = a.spek[f..f + b].iter().map(|v| v.norm_sqr()).sum::<f32>() / *b as f32;
                f += b;
                let db = (g + 1e-10).log10() * 10.0;
                *ort = db * (1.0 - ALFA) + *ort * ALFA;
                *e = (db - *ort) / 40.0;
            }
            let mut sp = [Cx::default(); DF];
            for ((s, v), ort) in sp.iter_mut().zip(&a.spek).zip(&mut self.spek_ort) {
                *ort = v.norm() * (1.0 - ALFA) + *ort * ALFA;
                *s = v / ort.sqrt();
            }
            self.oz.push((erb, sp));
        }
        // 2. Ağ. Konuşma/gürültü oranına göre gereksiz bölümler atlanır (asıl uygulamadaki eşikler).
        self.ag.kodla::<F>(&self.oz, &mut self.adim[..dolu], &mut self.emb);
        let mut e = std::mem::take(&mut self.ara);
        let mut v = secilen(&mut self.adim[..dolu], &self.emb, kazanc_gerek, &mut e);
        if !v.is_empty() {
            self.ag.kazanclar::<F>(&mut e, &mut v);
        }
        let mut v = secilen(&mut self.adim[..dolu], &self.emb, suzgec_gerek, &mut e);
        if !v.is_empty() {
            self.ag.katsayilar::<F>(&e, &mut v, &mut self.emb);
        }
        self.ara = e;
        // 3. Sonucu uygula, sese dön.
        for (i, h) in x.chunks_exact_mut(HOP).enumerate() {
            if sira[i] == usize::MAX {
                h.fill(0.0);
                self.lsnr.push(-15.0);
                continue;
            }
            let a = &mut self.adim[sira[i]];
            self.lsnr.push(a.lsnr);
            self.bas = (self.bas + 1) % KAT;
            self.gec[self.bas * DF..][..DF].copy_from_slice(&a.spek[..DF]);
            let mut y = [Cx::default(); K];
            y.copy_from_slice(&a.spek);
            if kazanc_gerek(a.lsnr) {
                let mut f = 0;
                for (g, b) in a.kazanc.iter().zip(&self.band) {
                    y[f..f + b].iter_mut().for_each(|v| *v *= *g);
                    f += b;
                }
            } else if a.lsnr < -10.0 {
                y.fill(Cx::default());
            }
            if suzgec_gerek(a.lsnr) {
                for (f, (y, k)) in y.iter_mut().zip(a.kat.chunks_exact(KAT)).enumerate() {
                    *y = (0..KAT).map(|t| self.gec[(self.bas + 1 + t) % KAT * DF + f] * k[t]).sum();
                }
            }
            if kazanc_gerek(a.lsnr) {
                son_suzgec::<F>(&a.spek, &mut y);
            }
            for (y, x) in y.iter_mut().zip(&a.spek) {
                *y = *y * (1.0 - self.sinir) + x * self.sinir;
            }
            self.fft.geri_ham(&mut y, &mut self.t);
            for j in 0..HOP {
                h[j] = self.t[j] * self.pencere[j] + self.sen_gec[j];
                self.sen_gec[j] = self.t[HOP + j] * self.pencere[HOP + j];
            }
        }
    }
}

/// Çok gürültülü adımda (konuşma yok) kazançlar hesaplanmaz, sıfır sayılır; tertemiz olanda sese hiç dokunulmaz.
fn kazanc_gerek(lsnr: f32) -> bool {
    (-10.0..=30.0).contains(&lsnr)
}

/// Az gürültülü adımda kazançlar yeter, derin süzgeç çalışmaz.
fn suzgec_gerek(lsnr: f32) -> bool {
    (-10.0..=20.0).contains(&lsnr)
}

/// Ağın bir bölümünü gereksinen adımlar ve gömmeleri
fn secilen<'a>(adim: &'a mut [Adim], emb: &[f32], gerek: fn(f32) -> bool, e: &mut Vec<f32>) -> Vec<&'a mut Adim> {
    e.clear();
    let secili = adim.iter_mut().zip(emb.chunks_exact(H)).filter(|(a, _)| gerek(a.lsnr));
    secili
        .map(|(a, g)| {
            e.extend_from_slice(g);
            a
        })
        .collect()
}

/// Kazancı orta değerlerde biraz daha kısan son süzgeç (Valin vd.; β = 0,02)
#[inline(always)]
fn son_suzgec<const F: bool>(x: &[Cx], y: &mut [Cx]) {
    for (x, y) in x[..K - 1].iter().zip(y) {
        let g = (y.norm() / (x.norm() + 1e-12)).clamp(1e-12, 1.0);
        let s = g * (g * std::f32::consts::FRAC_PI_2).sin();
        let o = g / s;
        *y *= (PF_BETA + 1.0) / ca::<F>(PF_BETA, o * o, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_genislikleri() {
        let b = bandlar();
        assert_eq!(b.iter().sum::<usize>(), K);
        assert_eq!(&b[..6], &[2; 6]);
        assert!(b.windows(2).all(|p| p[0] <= p[1] + 1));
    }

    /// Bütün çekirdekler aynı tamsayıları vermeli (en uç değerlerde de taşmadan).
    #[test]
    fn cekirdekler_ayni() {
        let mut s = 7u32;
        let mut r = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };
        for adim in 1..=3 {
            for uc in [false, true] {
                let w: Vec<u8> = (0..4 * H).map(|_| if uc { 127 } else { (r() % 255) as i32 as u8 ^ 0x80 }).collect();
                #[cfg_attr(not(target_arch = "aarch64"), allow(unused_mut))]
                let mut q: Vec<i16> = (0..adim * H)
                    .map(|i| if uc { [EN_BUYUK as i16, -EN_BUYUK as i16, 0x7F00, 0x7E80][i % 4 * (adim - 1).min(1)] } else { (r() as i16).clamp(-EN_BUYUK as i16, EN_BUYUK as i16) })
                    .collect();
                let mut dogru = vec![[0; 4]; adim];
                carp4_duz(&w, &q, &mut dogru);
                let mut y = vec![[9; 4]; adim];
                #[cfg(target_arch = "aarch64")]
                {
                    unsafe { carp4_neon::<1>(&w, &q, &mut y[..1]) };
                    assert_eq!(y[0], dogru[0]);
                    println!("dotprod: {}", dotprod());
                    if dotprod() {
                        ayir(&mut q);
                    }
                }
                carp4(&w, &q, &mut y);
                assert_eq!(y, dogru);
                #[cfg(target_arch = "x86_64")]
                {
                    unsafe { carp4_sse2(&w, &q, &mut y) };
                    assert_eq!(y, dogru);
                }
            }
        }
    }

    /// Konuşma benzeri 4 sn: perdesi gezinen darbeler, üç rezonans (değişen ünlüler), heceler; üstüne fan ve tıkırtı.
    fn ornek() -> Vec<f32> {
        let mut s = 9u32;
        let mut r = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        let (mut faz, mut fan, mut tik) = (0f32, 0f32, 0f32);
        let mut z = [[0f32; 2]; 3];
        (0..48_000 * 4)
            .map(|i| {
                let t = i as f32 / 48_000.0;
                let tur = std::f32::consts::TAU;
                faz += (130.0 + 40.0 * (t * 2.3).sin()) / 48_000.0;
                let mut v = if faz >= 1.0 { 1.0 } else { 0.0 };
                faz %= 1.0;
                let gez = (t * 1.1 * tur).sin();
                for (z, (f, b)) in z.iter_mut().zip([(550.0 + 200.0 * gez, 80.0), (1500.0 - 500.0 * gez, 100.0), (2600.0, 150.0)]) {
                    let k = (-std::f32::consts::PI * b / 48_000.0).exp();
                    let y = v * (1.0 - k) * 4.0 + 2.0 * k * (tur * f / 48_000.0).cos() * z[0] - k * k * z[1];
                    *z = [y, z[0]];
                    v = y;
                }
                let hece = ((t * 3.5 * tur).sin() * 2.0).clamp(0.0, 1.0) * if t % 2.0 < 1.4 { 1.0 } else { 0.0 };
                let g = r();
                fan += 0.1 * (g - fan);
                tik = if i % 13_000 == 0 { 0.3 } else { tik * 0.97 };
                v * hece * 0.6 + fan * 0.05 + g * 0.002 + g * tik
            })
            .collect()
    }

    /// Asıl uygulamanın (deep_filter 0.5.6, 32 bitlik ağırlıklar) aynı sese verdiği: her 100 ms'nin düzeyi (dBFS) ve
    /// konuşma/gürültü oranı tahmininin ortalaması (dB).
    const ASIL: [[f32; 2]; 40] = [
        [-35.7, 0.6], [-34.4, -4.6], [-54.7, -11.9], [-28.9, 11.7], [-37.4, -5.7], [-52.5, -8.6], [-36.0, 7.0], [-44.6, -10.0],
        [-42.2, -5.5], [-32.7, 9.9], [-48.3, -10.4], [-27.8, 3.4], [-26.3, 11.7], [-67.1, -11.6], [-103.0, -14.3], [-102.6, -15.0],
        [-97.3, -14.9], [-103.2, -15.0], [-102.7, -15.0], [-98.5, -15.0], [-26.7, 10.9], [-31.4, -0.2], [-102.5, -13.8], [-38.8, 5.9],
        [-44.2, -7.1], [-51.6, -11.7], [-37.5, 6.5], [-44.0, -6.4], [-32.4, -4.3], [-22.7, 15.4], [-42.7, -10.4], [-39.7, -2.3],
        [-35.6, 5.0], [-70.8, -13.0], [-102.6, -14.2], [-97.1, -14.9], [-102.7, -15.0], [-103.0, -15.0], [-97.6, -15.0], [-102.7, -15.0],
    ];

    /// Adımlar tek tek de, birkaçı birden de verilse sonuç asıl uygulamanınki olmalı.
    #[test]
    fn asil_uygulamayla_ayni() {
        let x = ornek();
        for adim in [1, 2, 7] {
            let (mut d, mut y, mut oran) = (Dfn::new(60.0), x.clone(), vec![]);
            for c in y.chunks_mut(adim * HOP) {
                oran.extend_from_slice(d.isle(c));
            }
            for (i, ((y, oran), asil)) in y.chunks(10 * HOP).zip(oran.chunks(10)).zip(ASIL).enumerate() {
                let duzey = 10.0 * (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32 + 1e-12).log10();
                // Duyulmayacak kadar kısılmış yerde birkaç dB'nin önemi yok.
                let pay = if asil[0] > -60.0 { 0.5 } else { 4.0 };
                assert!((duzey - asil[0]).abs() < pay, "{adim} adım, {i}: {duzey} dB, aslı {} dB", asil[0]);
                let oran = oran.iter().sum::<f32>() / 10.0;
                assert!((oran - asil[1]).abs() < 0.5, "{adim} adım, {i}: oran {oran} dB, aslı {} dB", asil[1]);
            }
        }
    }

    #[test]
    fn us_dogru() {
        for i in -8600..8600 {
            let x = i as f32 * 0.01;
            let (a, b) = (us::<false>(x) as f64, (x as f64).exp());
            assert!((a / b - 1.0).abs() < 4e-7, "{x}: {a} {b}");
        }
        for i in -2000..2000 {
            let x = i as f32 * 0.01;
            assert!((tanh::<false>(x) - x.tanh()).abs() < 3e-7);
        }
    }
}
