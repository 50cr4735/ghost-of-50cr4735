//! Anlık ekran görüntüsü: o an öndeki pencerenin bulunduğu ekran → JPEG. Kayıt da önizlemesini buradan yazar.

use super::capture::Capture;
use super::gpu::{monitors, Monitor};
use super::gst::{Boru, Kare};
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

/// Öndeki pencerenin ekranının görüntüsünü `yol`'a JPEG olarak yazar; görüntünün boyutunu döner.
pub fn ekran_goruntusu(yol: &Path) -> Result<(u32, u32), String> {
    let mut cap = Capture::new(&on_ekran()?, None, true)?;
    let boyut = cap.ilk()?;
    cap.kare().map_or(Ok(()), |k| jpeg_yaz(yol, k))?;
    Ok(boyut)
}

/// Görüntüyü JPEG dosyasına yazar.
pub(super) fn jpeg_yaz(yol: &Path, kare: &Kare) -> Result<(), String> {
    let (w, h) = (kare.en, kare.boy);
    let b = Boru::kur(
        &format!(
            "appsrc name=giris format=time caps=video/x-raw,format=BGRx,width={w},height={h},framerate=1/1 \
             ! videoconvert ! jpegenc quality=92 ! appsink name=cikis sync=false"
        ),
        &["giris", "cikis"],
    )?;
    b.oynat()?;
    b.ver_kare("giris", kare, 0, 1_000_000_000)?;
    b.bitti("giris");
    let p = b.al("cikis", Duration::from_secs(5)).ok_or_else(|| b.hata().unwrap_or_else(|| "Resim kodlanamadı".into()))?;
    std::fs::write(yol, p.veri).map_err(|e| format!("Resim yazılamadı: {e}"))
}
