//! Yayının, ekran görüntüsünün ve ekran kaydının boyutu; son ikisinin ayarları.

/// Ekran görüntüsünün ayarları
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoruntuAyari {
    /// En fazla bu yükseklikte (0: ekranınki)
    pub boy: u32,
    /// JPEG kalitesi (1-100); yoksa PNG (kayıpsız)
    pub jpeg: Option<u8>,
}

impl GoruntuAyari {
    pub fn boyut(&self, en: u32, boy: u32) -> (u32, u32) {
        if self.boy == 0 || boy <= self.boy { (en, boy) } else { target_size(en, boy, self.boy) }
    }
}

/// Ekran kaydının ayarları
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KayitAyari {
    /// En fazla bu yükseklikte (0: ekranınki)
    pub boy: u32,
    pub fps: u32,
    /// 1080p 60 FPS'teki bit hızı (kbps); başka boylarda buna göre azalır, artar
    pub kbps: u32,
    /// Bilgisayarın ya da telefonun sesi de kaydedilsin
    pub ses: bool,
}

impl KayitAyari {
    /// Kaydın boyutu: H.264 kodlayıcıların sınırlarını aşmaz
    pub fn boyut(&self, en: u32, boy: u32) -> (u32, u32) {
        window_size(en, boy, if self.boy == 0 { u32::MAX } else { self.boy })
    }

    /// Kaydın bit hızı (kbps)
    pub fn hiz(&self, (en, boy): (u32, u32), fps: u32) -> u32 {
        let oran = en as f64 * boy as f64 * fps as f64 / (1920.0 * 1080.0 * 60.0);
        // Büyük görüntüde nokta başına daha az veri yeter
        let kat = if oran > 1.0 { oran.powf(0.8) } else { oran.max(0.25) };
        (self.kbps as f64 * kat) as u32
    }
}

/// Kaynak boyutundan, en fazla `max_h` yükseklikte, en-boy oranı korunmuş çift sayılı hedef boyut.
pub fn target_size(src_w: u32, src_h: u32, max_h: u32) -> (u32, u32) {
    let even = |x: f64| ((x / 2.0).round() as u32 * 2).max(2);
    if src_h <= max_h {
        (even(src_w as f64), even(src_h as f64))
    } else {
        let h = max_h as f64;
        (even(src_w as f64 * h / src_h as f64), even(h))
    }
}

/// Pencere için hedef boyut: `target_size` gibi, ama donanım kodlayıcının kabul ettiği sınırlar içinde
/// (çok küçük pencere büyütülür, birkaç ekrana yayılan çok geniş pencere küçültülür).
pub fn window_size(src_w: u32, src_h: u32, max_h: u32) -> (u32, u32) {
    let (w, h) = target_size(src_w, src_h, max_h);
    let (fw, fh) = (w as f64, h as f64);
    let k = (320.0 / fw).max(180.0 / fh).max(1.0).min(4096.0 / fw);
    let even = |x: f64| ((x / 2.0).round() as u32 * 2).clamp(160, 4096);
    (even(fw * k), even(fh * k))
}

pub fn hedef(pencere: bool, w: u32, h: u32, max_h: u32) -> (u32, u32) {
    if pencere { window_size(w, h, max_h) } else { target_size(w, h, max_h) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pencere_boyutu() {
        assert_eq!(window_size(1601, 901, 1080), (1602, 902));
        assert_eq!(window_size(1920, 1080, 720), (1280, 720));
        assert_eq!(window_size(160, 90, 1080), (320, 180));
        assert_eq!(window_size(7680, 1080, 1080), (4096, 576));
        let (w, h) = window_size(3000, 64, 1080);
        assert!(w <= 4096 && h >= 160 && w % 2 == 0 && h % 2 == 0);
    }

    #[test]
    fn goruntu_ve_kayit() {
        let g = |boy| GoruntuAyari { boy, jpeg: None };
        assert_eq!((g(0).boyut(1367, 769), g(1080).boyut(1367, 769), g(720).boyut(1920, 1080)), ((1367, 769), (1367, 769), (1280, 720)));
        let k = |boy| KayitAyari { boy, fps: 60, kbps: 12_000, ses: true };
        assert_eq!((k(0).boyut(3840, 2160), k(1080).boyut(3840, 2160), k(0).boyut(5120, 1440)), ((3840, 2160), (1920, 1080), (4096, 1152)));
        assert_eq!((k(0).hiz((1920, 1080), 60), k(0).hiz((1920, 1080), 30), k(0).hiz((640, 360), 30)), (12_000, 6_000, 3_000));
        assert!((30_000..40_000).contains(&k(0).hiz((3840, 2160), 60)));
    }

    #[test]
    fn hedef_boyut() {
        assert_eq!(target_size(1920, 1080, 720), (1280, 720));
        assert_eq!(target_size(1920, 1080, 2160), (1920, 1080));
        assert_eq!(target_size(3840, 2160, 1440), (2560, 1440));
        assert_eq!(target_size(2560, 1080, 1080), (2560, 1080));
        assert_eq!(target_size(1366, 768, 720), (1280, 720));
    }
}
