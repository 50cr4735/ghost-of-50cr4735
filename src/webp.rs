//! Linux: tuvalden WebP üretme. WebKitGTK'nın tuvali yalnızca PNG verir; resim göstermek için kullandığı `libwebp` ise
//! hep yanındadır, çalışma anında yüklenir.

use std::ffi::{c_float, c_int, c_void};
use std::sync::OnceLock;

type Kodla = unsafe extern "C" fn(*const u8, c_int, c_int, c_int, c_float, *mut *mut u8) -> usize;
type Birak = unsafe extern "C" fn(*mut c_void);

/// Düz RGBA piksellerden kayıplı WebP. `kalite`: 0–100. Saydamlık korunur.
pub fn kodla(rgba: &[u8], en: u32, boy: u32, kalite: f32) -> Option<Vec<u8>> {
    static K: OnceLock<Option<(Kodla, Birak, libloading::Library)>> = OnceLock::new();
    let (kodla, birak, _) = K
        .get_or_init(|| unsafe {
            let l = libloading::Library::new("libwebp.so.7").ok()?;
            Some((*l.get(b"WebPEncodeRGBA\0").ok()?, *l.get(b"WebPFree\0").ok()?, l))
        })
        .as_ref()?;
    if !(1..=4096).contains(&en) || !(1..=4096).contains(&boy) || rgba.len() != (en * boy * 4) as usize {
        return None;
    }
    let mut p = std::ptr::null_mut();
    unsafe {
        let n = kodla(rgba.as_ptr(), en as c_int, boy as c_int, en as c_int * 4, kalite.clamp(0.0, 100.0), &mut p);
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, n).to_vec();
        birak(p.cast());
        (n > 0).then_some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Üretilen WebP çıkartmaya girebilir; saydamlığı da taşır.
    #[test]
    fn webp_uretilir() {
        let resim = |saydam: bool| -> Vec<u8> { (0..64 * 48u32).flat_map(|i| [(i * 7) as u8, (i / 64) as u8, 90, if saydam && i % 64 < 20 { 0 } else { 255 }]).collect() };
        let a = kodla(&resim(false), 64, 48, 80.0).expect("libwebp yok");
        assert_eq!(crate::portre::webp_boyut(&a), Some((64, 48)));
        let b = kodla(&resim(true), 64, 48, 80.0).unwrap();
        assert!(b.windows(4).any(|w| w == b"ALPH") && !a.windows(4).any(|w| w == b"ALPH"));
        let c = crate::cikartma::birlestir(&[(&a, 80), (&b, 80)], None).unwrap();
        assert!(crate::cikartma::bilgi(&c).is_some_and(|x| (x.en, x.boy) == (64, 48)));
        assert!(kodla(&a, 64, 48, 80.0).is_none() && kodla(&[], 0, 0, 80.0).is_none());
    }
}
