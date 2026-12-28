//! Anlık ekran görüntüsü: o an öndeki pencerenin bulunduğu ekran → JPEG, PNG. Kayıt da önizlemesini buradan yazar.

use super::boyut::GoruntuAyari;
use super::capture::Capture;
use super::gpu::{monitors, Monitor};
use super::gst::{Boru, Kare, JPEG_YAZ};
use super::{portal, x11};
use std::path::Path;
use std::time::Duration;

/// O an öndeki pencerenin bulunduğu ekran; bulunamazsa ana ekran.
pub fn on_ekran() -> Result<Monitor, String> {
    if portal::wayland() {
        return monitors()?.into_iter().next().ok_or_else(|| "Ekran bulunamadı".into());
    }
    x11::on_ekran()
}

/// Öndeki pencerenin ekranının görüntüsünü `yol`'a yazar; yazılanın boyutunu döner.
pub fn ekran_goruntusu(yol: &Path, ayar: GoruntuAyari) -> Result<(u32, u32), String> {
    let mut cap = Capture::new(&on_ekran()?, None, true)?;
    let (en, boy) = cap.ilk()?;
    cap.kare().map_or(Ok(()), |k| resim_yaz(yol, k, ayar))?;
    Ok(ayar.boyut(en, boy))
}

/// Görüntüyü JPEG ya da PNG dosyasına yazar.
pub(super) fn resim_yaz(yol: &Path, kare: &Kare, ayar: GoruntuAyari) -> Result<(), String> {
    let (w, h) = (kare.en, kare.boy);
    let (en, boy) = ayar.boyut(w, h);
    let kod = ayar.jpeg.map_or("videoconvert ! pngenc".into(), |k| format!("{JPEG_YAZ} quality={k}"));
    let b = Boru::kur(
        &format!(
            "appsrc name=giris format=time caps=video/x-raw,format=BGRx,width={w},height={h},framerate=1/1 \
             ! videoscale method=lanczos ! video/x-raw,width={en},height={boy} ! {kod} ! appsink name=cikis sync=false"
        ),
        &["giris", "cikis"],
    )?;
    b.oynat()?;
    b.ver_kare("giris", kare, 0, 1_000_000_000)?;
    b.bitti("giris");
    let p = b.al("cikis", Duration::from_secs(5)).ok_or_else(|| b.hata().unwrap_or_else(|| "Resim kodlanamadı".into()))?;
    std::fs::write(yol, p.veri).map_err(|e| format!("Resim yazılamadı: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ayarlara uyulur: PNG kayıpsızdır, boy küçülür, düşük kalite daha az yer tutar. JPEG'in renkleri Y, Cb, Cr olarak saklanır.
    #[test]
    fn resim_ayarlari() {
        let (w, h) = (640u32, 360u32);
        let v: Vec<u8> = (0..w * h).flat_map(|i| [(i % w / 3) as u8, (i / w) as u8, ((i % w + i / w) / 4) as u8, 0]).collect();
        let kare = unsafe { Kare::sar(v.as_ptr(), v.len(), w, h, Box::new(v)) }.unwrap();
        let yol = std::env::temp_dir().join(format!("gos-resim-{}.bin", std::process::id()));
        let yaz = |boy, jpeg| {
            resim_yaz(&yol, &kare, GoruntuAyari { boy, jpeg }).unwrap();
            std::fs::read(&yol).unwrap()
        };
        let png = yaz(0, None);
        assert!(png.starts_with(b"\x89PNG") && png[16..24] == [0, 0, 2, 128, 0, 0, 1, 104]);
        assert_eq!(yaz(180, None)[16..24], [0, 0, 1, 64, 0, 0, 0, 180]);
        let (iyi, kucuk) = (yaz(0, Some(92)), yaz(0, Some(75)));
        assert!(iyi.starts_with(&[0xFF, 0xD8, 0xFF]) && kucuk.len() < iyi.len());
        let k = super::super::gst::jpeg_oku(&iyi);
        for (x, y) in [(40, 40), (320, 180), (600, 330)] {
            let i = (y * w + x) as usize * 4;
            let (a, b) = (&k.piksel()[i..i + 3], &kare.piksel()[i..i + 3]);
            assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) < 12), "{x},{y}: {a:?}, beklenen {b:?}");
        }
        // SOF0'da boy, en, renk sayısı; sonra renklerin numaraları
        let s = iyi.windows(2).position(|b| b == [0xFF, 0xC0]).unwrap();
        assert_eq!((&iyi[s + 5..s + 10], [iyi[s + 10], iyi[s + 13], iyi[s + 16]]), (&[1, 104, 2, 128, 3][..], [1, 2, 3]));
        let _ = std::fs::remove_file(&yol);
    }
}
