//! Yayının ve kaydın görüntü boyutu.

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
    fn hedef_boyut() {
        assert_eq!(target_size(1920, 1080, 720), (1280, 720));
        assert_eq!(target_size(1920, 1080, 2160), (1920, 1080));
        assert_eq!(target_size(3840, 2160, 1440), (2560, 1440));
        assert_eq!(target_size(2560, 1080, 1080), (2560, 1080));
        assert_eq!(target_size(1366, 768, 720), (1280, 720));
    }
}
