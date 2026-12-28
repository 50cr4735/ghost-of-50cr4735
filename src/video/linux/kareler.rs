//! Bir videonun kısa parçasının kareleri (çıkartma yaparken). WebKitGTK'nın `<video>`su istenen ana gidince bozuk kare
//! verebiliyor ya da videoyu hiç açmıyor; kareleri bu yüzden GStreamer çıkarır. Video yalnızca bellekte tutulur.

use super::gst::{ayarlar, Boru, JPEG_YAZ};
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};
use std::time::{Duration, Instant};

pub struct Video {
    dosya: File,
    /// Yalnızca işlemcideki çözücülerle mi açıldı?
    islemci: bool,
    /// Saniye
    pub sure: f64,
    /// Görünen boyutu: yan çekilmiş telefon videosu dönmüş, pikselleri kare
    pub en: u32,
    pub boy: u32,
}

/// Veriyi adı olmayan, bellekteki bir dosyaya koyar.
pub fn bellek_dosyasi(veri: &[u8]) -> std::io::Result<File> {
    let f = unsafe { libc::memfd_create(c"video".as_ptr(), libc::MFD_CLOEXEC) };
    if f < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut dosya = unsafe { File::from_raw_fd(f) };
    dosya.write_all(veri)?;
    Ok(dosya)
}

/// `fps`: önce kareler seyreltilir, kalan işlemler yalnızca gerekenlere uygulanır.
fn hat(dosya: &File, islemci: bool, fps: u32, devami: &str) -> Result<Boru, String> {
    let ayar = if islemci { ayarlar("decodebin", &[("force-sw-decoders", "true".into())]) } else { String::new() };
    Boru::kur(
        &format!(
            "filesrc location=/proc/self/fd/{} ! decodebin{ayar} ! videorate ! video/x-raw,framerate={fps}/1 ! videoconvert \
             ! videoflip video-direction=auto ! videoscale method=lanczos ! {devami} ! appsink name=cikis sync=false max-buffers=4",
            dosya.as_raw_fd()
        ),
        &["cikis"],
    )
}

const ACILMA: Duration = Duration::from_secs(12);

impl Video {
    pub fn ac(dosya: File) -> Result<Video, String> {
        let bak = |islemci| {
            let b = hat(&dosya, islemci, 12, "video/x-raw,pixel-aspect-ratio=1/1 ! videoconvert ! video/x-raw,format=BGRx")?;
            b.hazirla(ACILMA)?;
            let sure = b.uzunluk().ok_or("Videonun uzunluğu bilinmiyor")?;
            b.oynat()?;
            let k = b.kare_bekle("cikis", ACILMA).ok_or_else(|| b.hata().unwrap_or_else(|| "Videoda görüntü yok".into()))?;
            Ok::<_, String>((sure.as_secs_f64(), k.en, k.boy))
        };
        // İşlemcideki çözücüler her kartta aynı sonucu verir; bu biçim için yoksa ekran kartınınkiler denenir.
        let (islemci, (sure, en, boy)) = match bak(true) {
            Ok(v) => (true, v),
            Err(_) => (false, bak(false)?),
        };
        Ok(Video { dosya, islemci, sure, en, boy })
    }

    /// `bas`. saniyeden başlayarak en çok `uzun` saniyenin kareleri (JPEG); kısa kenarları `kenar`ı aşmaz.
    pub fn kareler(&self, bas: f64, uzun: f64, fps: u32, kenar: u32) -> Result<Vec<Vec<u8>>, String> {
        let k = (kenar as f64 / self.en.min(self.boy) as f64).min(1.0);
        let olc = |v: u32| ((v as f64 * k / 2.0).round() as u32 * 2).max(2);
        let b = hat(
            &self.dosya,
            self.islemci,
            fps,
            &format!(
                "video/x-raw,width={},height={},pixel-aspect-ratio=1/1 ! videoconvert ! video/x-raw,format=BGRx ! {JPEG_YAZ} quality=92",
                olc(self.en),
                olc(self.boy)
            ),
        )?;
        b.hazirla(ACILMA)?;
        let bas = bas.clamp(0.0, (self.sure - 0.05).max(0.0));
        if bas > 0.0 {
            b.git(Duration::from_secs_f64(bas))?;
        }
        b.oynat()?;
        let (n, son) = (((uzun * fps as f64).round() as usize).max(1), Instant::now() + Duration::from_secs(60));
        let mut l = Vec::new();
        while l.len() < n && Instant::now() < son {
            match b.al("cikis", ACILMA) {
                Some(p) => l.push(p.veri),
                None => break, // video bitti
            }
        }
        if l.is_empty() {
            return Err(b.hata().unwrap_or_else(|| "Videodan kare alınamadı".into()));
        }
        Ok(l)
    }
}

#[cfg(test)]
mod tests {
    use super::super::gst::jpeg_oku;
    use super::*;

    const RENKLER: [[u8; 3]; 3] = [[200, 60, 40], [40, 170, 60], [50, 70, 210]]; // her saniye başka renk (RGB)

    fn ornek() -> Vec<u8> {
        let yol = std::env::temp_dir().join(format!("gos-kareler-{}.webm", std::process::id()));
        let b = Boru::kur(
            &format!(
                "appsrc name=giris format=time caps=video/x-raw,format=BGRx,width=640,height=360,framerate=30/1 ! videoconvert \
                 ! vp8enc deadline=1 keyframe-max-dist=1000 ! webmmux ! filesink location={}",
                yol.display()
            ),
            &["giris"],
        )
        .unwrap();
        b.oynat().unwrap();
        for i in 0..90u64 {
            let [r, g, m] = RENKLER[i as usize / 30];
            b.ver("giris", &[m, g, r, 0].repeat(640 * 360), i * 1_000_000_000 / 30, 1_000_000_000 / 30).unwrap();
        }
        b.bitti("giris");
        b.sonu_bekle(Duration::from_secs(30)).unwrap();
        drop(b);
        let v = std::fs::read(&yol).unwrap();
        let _ = std::fs::remove_file(yol);
        v
    }

    /// JPEG'in boyutu ve ortasındaki renk (RGB)
    fn renk(jpeg: &[u8]) -> (u32, u32, [u8; 3]) {
        let k = jpeg_oku(jpeg);
        let p = &k.piksel()[((k.boy / 2 * k.en + k.en / 2) * 4) as usize..];
        (k.en, k.boy, [p[2], p[1], p[0]])
    }

    /// Tek anahtar kareli videoda istenen andan başlar, renkler solmaz.
    #[test]
    fn istenen_parca_cikar() {
        let v = Video::ac(bellek_dosyasi(&ornek()).unwrap()).unwrap();
        assert!((v.sure - 3.0).abs() < 0.1, "{}", v.sure);
        assert_eq!((v.en, v.boy), (640, 360));
        let l = v.kareler(1.25, 1.0, 12, 180).unwrap();
        assert_eq!(l.len(), 12);
        for (i, beklenen) in [(0, RENKLER[1]), (8, RENKLER[1]), (10, RENKLER[2]), (11, RENKLER[2])] {
            let (en, boy, r) = renk(&l[i]);
            assert_eq!((en, boy), (320, 180));
            assert!(r.iter().zip(beklenen).all(|(a, b)| a.abs_diff(b) < 10), "{i}. kare: {r:?}, beklenen {beklenen:?}");
        }
        // Sona yakın: kalan kadarı gelir
        let n = v.kareler(2.5, 6.0, 12, 180).unwrap().len();
        assert!((5..=8).contains(&n), "{n}");
        assert!(Video::ac(bellek_dosyasi(b"bu bir video degil").unwrap()).is_err());
    }

    /// Elle: GOS_VIDEO=<dosya> GOS_CIKIS=<klasör>
    #[test]
    #[ignore]
    fn dosyadan() {
        let t = Instant::now();
        let v = Video::ac(bellek_dosyasi(&std::fs::read(std::env::var("GOS_VIDEO").unwrap()).unwrap()).unwrap()).unwrap();
        println!("açıldı: {:.2} sn, {}×{}, {:?}", v.sure, v.en, v.boy, t.elapsed());
        let klasor = std::path::PathBuf::from(std::env::var("GOS_CIKIS").unwrap());
        for bas in [0.0, v.sure / 2.0, v.sure - 0.6] {
            let t = Instant::now();
            let l = v.kareler(bas, 6.0, 12, 512).unwrap();
            println!("{bas:.2}. sn: {} kare, {} KB, {:?}, {:?}", l.len(), l.iter().map(Vec::len).sum::<usize>() / 1024, renk(&l[0]), t.elapsed());
            std::fs::write(klasor.join(format!("kare-{bas:.1}.jpg")), &l[0]).unwrap();
        }
    }
}
