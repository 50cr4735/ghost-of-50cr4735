//! Yakalanan BGRx görüntü → kodlayıcıların istediği NV12 (BT.709). GStreamer'ın `videoconvert`i bu çevrim için en yavaş
//! yolunu kullanıyor: 1080p'de kare başına 4,6 ms işlemci (burada ~0,6 ms). Windows'ta aynı işi ekran kartı yapar.

use super::gst::Kare;
use std::sync::{Arc, Mutex};

/// NV12'nin bellekteki düzeni (GStreamer'ınki): satır uzunluğu, parlaklık satırı sayısı, toplam bayt
fn duzen(en: usize, boy: usize) -> (usize, usize, usize) {
    let (adim, satir) = (en.next_multiple_of(4), boy.next_multiple_of(2));
    (adim, satir, adim * satir * 3 / 2)
}

/// Çevirici. Görüntülerin belleği, kullanan bırakınca yeniden kullanılır.
#[derive(Default)]
pub struct Nv12 {
    bos: Arc<Mutex<Vec<Vec<u8>>>>,
}

struct Tampon {
    v: Vec<u8>,
    bos: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Drop for Tampon {
    fn drop(&mut self) {
        self.bos.lock().unwrap().push(std::mem::take(&mut self.v));
    }
}

impl Nv12 {
    /// `en`×`boy` BGRx (satırlar bitişik) → NV12
    pub fn cevir(&self, bgrx: &[u8], en: u32, boy: u32) -> Result<Kare, String> {
        let n = duzen(en as usize, boy as usize).2;
        let mut v = self.bos.lock().unwrap().pop().unwrap_or_default();
        v.resize(n, 0);
        cevir(bgrx, en as usize, boy as usize, &mut v);
        let t = Box::new(Tampon { v, bos: self.bos.clone() });
        unsafe { Kare::sar(t.v.as_ptr(), n, en, boy, t) }
    }
}

// Katsayılar (128'de): parlaklık 16-235, renk 16-240
const Y: [i8; 4] = [8, 79, 23, 0];
const U: [i8; 4] = [56, -43, -13, 0];
const V: [i8; 4] = [-5, -51, 56, 0];

fn cevir(bgrx: &[u8], en: usize, boy: usize, nv12: &mut [u8]) {
    let (adim, satir, _) = duzen(en, boy);
    let (parlak, renk) = nv12.split_at_mut(adim * satir);
    let kaynak = |y: usize| &bgrx[y * en * 4..][..en * 4];
    for ((y, p), uv) in parlak.chunks_exact_mut(adim * 2).enumerate().zip(renk.chunks_exact_mut(adim)) {
        // Yükseklik tek sayıysa son satır iki kez kullanılır.
        let (a, b) = (kaynak(y * 2), kaynak((y * 2 + 1).min(boy - 1)));
        let (p0, p1) = p.split_at_mut(adim);
        #[cfg(target_arch = "x86_64")]
        let n = if is_x86_feature_detected!("ssse3") { unsafe { satirlar_ssse3(a, b, p0, p1, uv, en) } } else { 0 };
        #[cfg(not(target_arch = "x86_64"))]
        let n = 0;
        satirlar(&a[n * 4..], &b[n * 4..], &mut p0[n..], &mut p1[n..], &mut uv[n..], en - n);
    }
}

/// İki görüntü satırı → iki parlaklık, bir renk satırı
fn satirlar(a: &[u8], b: &[u8], p0: &mut [u8], p1: &mut [u8], uv: &mut [u8], en: usize) {
    let carp = |p: &[u8], k: [i8; 4]| (0..3).map(|i| p[i] as i32 * k[i] as i32).sum::<i32>();
    let orta = |a: u8, b: u8| (a as u16 + b as u16).div_ceil(2) as u8;
    for (s, d) in [(a, p0), (b, p1)] {
        for (p, y) in s.chunks_exact(4).zip(d) {
            *y = (((carp(p, Y) + 64) >> 7) + 16) as u8;
        }
    }
    for x in (0..en).step_by(2) {
        let sag = (x + 1).min(en - 1) * 4;
        let r: [u8; 3] = std::array::from_fn(|i| orta(orta(a[x * 4 + i], b[x * 4 + i]), orta(a[sag + i], b[sag + i])));
        uv[x] = (((carp(&r, U) + 64) >> 7) + 128) as u8;
        uv[x + 1] = (((carp(&r, V) + 64) >> 7) + 128) as u8;
    }
}

/// `satirlar`ın 16 piksellik adımlarla çalışan eşi; işlediği piksel sayısını döner.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
unsafe fn satirlar_ssse3(a: &[u8], b: &[u8], p0: &mut [u8], p1: &mut [u8], uv: &mut [u8], en: usize) -> usize {
    use std::arch::x86_64::*;
    let n = en / 16 * 16;
    assert!(a.len() >= n * 4 && b.len() >= n * 4 && p0.len() >= n && p1.len() >= n && uv.len() >= n);
    let kat = |k: [i8; 4]| _mm_set1_epi32(i32::from_le_bytes(k.map(|x| x as u8)));
    let (ky, ku, kv, yari) = (kat(Y), kat(U), kat(V), _mm_set1_epi16(64));
    // U0 U1 U2 U3 V0 V1 V2 V3 … → U0 V0 U1 V1 …
    let sirala = _mm_setr_epi8(0, 4, 1, 5, 2, 6, 3, 7, 8, 12, 9, 13, 10, 14, 11, 15);
    for x in (0..n).step_by(16) {
        let oku = |s: &[u8]| -> [__m128i; 4] { std::array::from_fn(|i| unsafe { _mm_loadu_si128(s.as_ptr().add(x * 4 + i * 16).cast()) }) };
        let (a, b) = (oku(a), oku(b));
        let parlak = |s: &[__m128i; 4], hedef: *mut u8| {
            let iki = |i: usize| _mm_srli_epi16(_mm_add_epi16(_mm_hadd_epi16(_mm_maddubs_epi16(s[i], ky), _mm_maddubs_epi16(s[i + 1], ky)), yari), 7);
            unsafe { _mm_storeu_si128(hedef.cast(), _mm_add_epi8(_mm_packus_epi16(iki(0), iki(2)), _mm_set1_epi8(16))) };
        };
        parlak(&a, p0.as_mut_ptr().add(x));
        parlak(&b, p1.as_mut_ptr().add(x));
        // 2×2 pikselin ortalaması, sonra U ve V
        let renk = |i: usize| {
            let (s, t) = (_mm_castsi128_ps(_mm_avg_epu8(a[i], b[i])), _mm_castsi128_ps(_mm_avg_epu8(a[i + 1], b[i + 1])));
            let o = _mm_avg_epu8(_mm_castps_si128(_mm_shuffle_ps(s, t, 0x88)), _mm_castps_si128(_mm_shuffle_ps(s, t, 0xDD)));
            _mm_srai_epi16(_mm_add_epi16(_mm_hadd_epi16(_mm_maddubs_epi16(o, ku), _mm_maddubs_epi16(o, kv)), yari), 7)
        };
        let r = _mm_add_epi8(_mm_packs_epi16(renk(0), renk(2)), _mm_set1_epi8(-128));
        _mm_storeu_si128(uv.as_mut_ptr().add(x).cast(), _mm_shuffle_epi8(r, sirala));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renkler_dogru() {
        // Tek renk: BT.709'un bilinen değerleri (en çok 1 fark)
        for (bgr, yuv) in [([0, 0, 0], [16, 128, 128]), ([255, 255, 255], [235, 128, 128]), ([0, 0, 255], [63, 102, 240]), ([0, 255, 0], [173, 42, 26]), ([255, 0, 0], [32, 240, 118]), ([128, 128, 128], [126, 128, 128])] {
            let (en, boy) = (37usize, 5usize);
            let k: Vec<u8> = (0..en * boy).flat_map(|_| [bgr[0] as u8, bgr[1] as u8, bgr[2] as u8, 99]).collect();
            let (adim, satir, n) = duzen(en, boy);
            let mut v = vec![0u8; n];
            cevir(&k, en, boy, &mut v);
            let yakin = |a: u8, b: i32| (a as i32 - b).abs() <= 1;
            assert!((0..boy).all(|y| v[y * adim..][..en].iter().all(|p| yakin(*p, yuv[0]))), "{bgr:?} Y {}", v[0]);
            assert!(v[adim * satir..].chunks_exact(adim).all(|s| s[..en.next_multiple_of(2)].chunks_exact(2).all(|p| yakin(p[0], yuv[1]) && yakin(p[1], yuv[2]))), "{bgr:?} UV {:?}", &v[adim * satir..][..2]);
        }
    }

    /// Hızlı yol, yalın yolla aynı sonucu vermeli.
    #[test]
    fn hizli_yol_ayni() {
        let mut s = 1u32;
        for (en, boy) in [(64usize, 4usize), (50, 7), (3, 2), (16, 1)] {
            let k: Vec<u8> = (0..en * boy * 4)
                .map(|_| {
                    s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                    (s >> 24) as u8
                })
                .collect();
            let (adim, satir, n) = duzen(en, boy);
            let (mut v, mut y) = (vec![0u8; n], vec![0u8; n]);
            cevir(&k, en, boy, &mut v);
            let (p, r) = y.split_at_mut(adim * satir);
            for ((i, p), uv) in p.chunks_exact_mut(adim * 2).enumerate().zip(r.chunks_exact_mut(adim)) {
                let (p0, p1) = p.split_at_mut(adim);
                satirlar(&k[i * 2 * en * 4..][..en * 4], &k[(i * 2 + 1).min(boy - 1) * en * 4..][..en * 4], p0, p1, uv, en);
            }
            assert!(v == y, "{en}x{boy}");
        }
    }

    /// `cargo test --release renk_hizi -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn renk_hizi() {
        let (en, boy) = (1920usize, 1080usize);
        let k: Vec<u8> = (0..en * boy * 4).map(|i| (i * 7 + i / 5000) as u8).collect();
        let mut v = vec![0u8; duzen(en, boy).2];
        let t = std::time::Instant::now();
        (0..300).for_each(|_| cevir(&k, en, boy, &mut v));
        println!("{:.2} ms/kare", t.elapsed().as_secs_f64() * 1000.0 / 300.0);
    }
}
