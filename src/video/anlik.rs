//! Anlık ekran görüntüsü: o an öndeki pencerenin bulunduğu ekran (Windows Graphics Capture, fare imleci dahil) → JPEG.
//! Kayıt (`kayit.rs`) da önizleme resmini buradaki işlevlerle yazar.

use super::capture::{init_thread, Capture};
use super::gpu::{err, monitors, Gpu, Monitor};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// JPEG kalitesi (0..1): ekran yazıları bozulmasın, dosya da küçük kalsın.
const KALITE: f32 = 0.92;

/// O an öndeki pencerenin bulunduğu ekran (oyun oynanıyorsa oyunun ekranı); bulunamazsa ana ekran.
pub fn on_ekran() -> Result<Monitor, String> {
    let liste = monitors()?;
    let hm = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
    let i = liste.iter().position(|m| m.hmonitor == hm.0 as isize).unwrap_or(0);
    liste.into_iter().nth(i).ok_or_else(|| "Ekran bulunamadı".to_string())
}

/// Öndeki pencerenin ekranının görüntüsünü `yol`'a JPEG olarak yazar; görüntünün boyutunu döner.
/// Kendi iş parçacığında çalışır (COM ve Media Foundation orada başlatılır).
pub fn ekran_goruntusu(yol: &Path) -> Result<(u32, u32), String> {
    let yol = yol.to_path_buf();
    std::thread::Builder::new()
        .name("mokoko-anlik".into())
        .spawn(move || {
            init_thread();
            let mon = on_ekran()?;
            let gpu = Gpu::new(Some(mon.adapter_luid)).or_else(|_| Gpu::new(None))?;
            let mut cap = Capture::new(&gpu, &mon, None)?;
            let t = Instant::now();
            let kare = loop {
                if let Some(k) = cap.latest() {
                    break k;
                }
                if t.elapsed() > Duration::from_millis(1500) {
                    return Err("Ekran görüntüsü alınamadı".to_string());
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            dokuyu_yaz(&gpu, &kare.texture, kare.width, kare.height, &yol)?;
            Ok((kare.width, kare.height))
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Ekran görüntüsü alınamadı".to_string())?
}

/// BGRA dokunun sol üstteki `w`×`h` bölümünü JPEG olarak yazar.
pub(crate) fn dokuyu_yaz(gpu: &Gpu, tex: &ID3D11Texture2D, w: u32, h: u32, yol: &Path) -> Result<(), String> {
    let bgr = unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut d);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: d.Format,
            SampleDesc: d.SampleDesc,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut st = None;
        gpu.device.CreateTexture2D(&desc, None, Some(&mut st)).map_err(|e| err("Görüntü kopyası", e))?;
        let st = st.ok_or("Görüntü kopyası")?;
        let kutu = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
        gpu.context.CopySubresourceRegion(&st, 0, 0, 0, 0, tex, 0, Some(&kutu));
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(|e| err("Görüntü okunamadı", e))?;
        let mut bgr = vec![0u8; (w * h * 3) as usize];
        for y in 0..h as usize {
            let satir = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4);
            for (x, p) in satir.chunks_exact(4).enumerate() {
                bgr[(y * w as usize + x) * 3..][..3].copy_from_slice(&p[..3]);
            }
        }
        gpu.context.Unmap(&st, 0);
        bgr
    };
    jpeg_yaz(yol, &bgr, w, h)
}

/// 24 bit BGR pikselleri JPEG dosyasına yazar (Windows Imaging Component).
pub(crate) fn jpeg_yaz(yol: &Path, bgr: &[u8], w: u32, h: u32) -> Result<(), String> {
    let e = |ad: &'static str| move |x: windows::core::Error| err(ad, x);
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(e("Resim kodlayıcı"))?;
        let akis = f.CreateStream().map_err(e("Resim dosyası"))?;
        akis.InitializeFromFilename(&HSTRING::from(yol.as_os_str()), GENERIC_WRITE.0).map_err(e("Resim dosyası"))?;
        let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).map_err(e("Resim kodlayıcı"))?;
        enc.Initialize(&akis, WICBitmapEncoderNoCache).map_err(e("Resim kodlayıcı"))?;
        let mut kare = None;
        let mut ozellik: Option<IPropertyBag2> = None;
        enc.CreateNewFrame(&mut kare, &mut ozellik).map_err(e("Resim kodlayıcı"))?;
        let kare = kare.ok_or("Resim kodlayıcı")?;
        if let Some(o) = &ozellik {
            let mut ad: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
            let pb = PROPBAG2 { pstrName: PWSTR(ad.as_mut_ptr()), ..Default::default() };
            let _ = o.Write(1, &pb, &windows::Win32::System::Variant::VARIANT::from(KALITE));
        }
        kare.Initialize(ozellik.as_ref()).map_err(e("Resim kodlayıcı"))?;
        kare.SetSize(w, h).map_err(e("Resim kodlayıcı"))?;
        let mut bicim = GUID_WICPixelFormat24bppBGR;
        kare.SetPixelFormat(&mut bicim).map_err(e("Resim kodlayıcı"))?;
        if bicim != GUID_WICPixelFormat24bppBGR {
            return Err("Resim kodlayıcı bu piksel biçimini kabul etmedi".into());
        }
        kare.WritePixels(h, w * 3, bgr).map_err(e("Resim yazılamadı"))?;
        kare.Commit().map_err(e("Resim yazılamadı"))?;
        enc.Commit().map_err(e("Resim yazılamadı"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ekranın görüntüsü alınmalı: geçerli bir JPEG, ekranın boyutunda.
    #[test]
    #[ignore]
    fn ekran_goruntusu_alinir() {
        let yol = std::env::temp_dir().join("mokoko-anlik-testi.jpg");
        let t = Instant::now();
        let (w, h) = ekran_goruntusu(&yol).unwrap();
        let b = std::fs::read(&yol).unwrap();
        println!("{w}×{h}, {} KB, {:?}", b.len() / 1024, t.elapsed());
        assert!(w >= 640 && h >= 480);
        assert_eq!(&b[..3], &[0xFF, 0xD8, 0xFF], "JPEG değil");
        let _ = std::fs::remove_file(&yol);
    }
}
