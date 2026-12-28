//! Linux'ta kamera: V4L2 aygıtını GStreamer açar, kareler I420 olarak alınır; kodlayıcı ekran paylaşımınınkidir.

use super::encoder::HwEncoder;
use super::gst::{self, Boru};
use super::kamera::KameraBilgi;
use super::transport::EncodedFrame;
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub(super) use gst::Kare;

pub(super) fn basla() {}

// ───────────────────────────── Kamera ─────────────────────────────

/// Kameranın iş parçacığı en yeni kareyi buraya koyar; alınmadıysa üstüne yazar.
#[derive(Default)]
struct Yuva {
    kare: Mutex<Option<Kare>>,
    geldi: Condvar,
}

pub(super) struct Kaynak {
    boru: Boru,
    yuva: Arc<Yuva>,
    /// Kameranın aygıtı (denemede yok)
    aygit: Option<PathBuf>,
}

/// Tercih sırasıyla: çoğu USB kamera 720p'yi sıkıştırılmamış olarak yalnızca 10 karede verir. Sonuncusu ne varsa onu alır.
const BICIMLER: [&str; 6] = [
    "video/x-raw,width=1280,height=720,framerate=[24/1,60/1]",
    "image/jpeg,width=1280,height=720,framerate=[24/1,60/1] ! jpegdec",
    "video/x-raw,width=640,height=480,framerate=[24/1,60/1]",
    "image/jpeg,width=640,height=480,framerate=[24/1,60/1] ! jpegdec",
    "video/x-raw,width=[320,1920],framerate=[10/1,60/1]",
    "decodebin",
];
/// İlk kare bu kadar süre beklenir (kimi kamera yavaş açılır), bütün biçimler için toplam en çok iki katı.
const ILK_KARE: Duration = Duration::from_secs(5);

impl Kaynak {
    pub fn ac(id: Option<&str>, deneme: Option<&str>) -> Result<Kaynak, String> {
        if let Some(d) = deneme {
            let renk = d.split_once(':').and_then(|(_, n)| n.parse::<i64>().ok()).unwrap_or(0) * 45 % 180;
            let hue = gst::ayarlar("videobalance", &[("hue", format!("{:.2}", renk as f64 / 180.0))]);
            let tarif = format!("videotestsrc is-live=true pattern=smpte horizontal-speed=4 ! video/x-raw,width=1280,height=720,framerate=30/1 ! videobalance{hue}");
            return Kaynak::kur(&tarif, None);
        }
        let liste = kameralar();
        let k = liste.iter().find(|k| id == Some(k.id.as_str())).or(liste.first()).ok_or("Kamera bulunamadı")?;
        let aygit = PathBuf::from(&k.id);
        if let Err(e) = std::fs::File::open(&aygit) {
            return Err(match e.kind() {
                ErrorKind::PermissionDenied => "Kameraya erişim izni yok. Kullanıcını \"video\" grubuna ekleyip oturumu yeniden aç.".into(),
                _ => acilamadi(&e.to_string()),
            });
        }
        let mut hata = String::new();
        let bas = Instant::now();
        for b in BICIMLER {
            match Kaynak::kur(&format!("v4l2src device=\"{}\" ! {b}", k.id), Some(aygit.clone())) {
                Ok(k) => return Ok(k),
                Err(e) if e == BASKASINDA || bas.elapsed() > ILK_KARE * 2 => return Err(e),
                Err(e) => hata = e,
            }
        }
        Err(hata)
    }

    /// Boru hattını başlatıp ilk kareyi bekler.
    fn kur(tarif: &str, aygit: Option<PathBuf>) -> Result<Kaynak, String> {
        // Genişlik 16'nın katı: satır sonlarında dolgu olmaz. Kamera beklemeden sürsün diye eski kare atılır.
        let tarif = format!(
            "{tarif} ! queue max-size-buffers=2 leaky=downstream ! videoconvert ! videoscale \
             ! video/x-raw,format=I420,width=(int)[16,1920,16],height=(int)[16,1088,2],pixel-aspect-ratio=1/1 ! appsink name=cikis sync=false max-buffers=1 drop=true"
        );
        let boru = Boru::kur(&tarif, &["cikis"]).map_err(|e| acilamadi(&e))?;
        let yuva = Arc::new(Yuva::default());
        let y = yuva.clone();
        boru.dinle(
            "cikis",
            Box::new(move |kare, _| {
                *y.kare.lock().unwrap() = Some(kare);
                y.geldi.notify_one();
            }),
        );
        let k = Kaynak { boru, yuva, aygit };
        k.boru.oynat().map_err(|e| acilamadi(&e))?;
        let bas = Instant::now();
        while k.yuva.kare.lock().unwrap().is_none() {
            if let Some(e) = k.boru.hata() {
                return Err(acilamadi(&e));
            }
            if bas.elapsed() > ILK_KARE {
                return Err("Kameradan görüntü gelmiyor".into());
            }
            let g = k.yuva.kare.lock().unwrap();
            let _ = k.yuva.geldi.wait_timeout_while(g, Duration::from_millis(50), |k| k.is_none());
        }
        Ok(k)
    }

    /// En yeni kare; yoksa en çok `sure` beklenir.
    pub fn al(&mut self, sure: Duration) -> Result<Option<Kare>, String> {
        let g = self.yuva.kare.lock().unwrap();
        if let Some(k) = self.yuva.geldi.wait_timeout_while(g, sure, |k| k.is_none()).unwrap().0.take() {
            return Ok(Some(k));
        }
        match self.boru.hata() {
            Some(_) if self.aygit.as_ref().is_some_and(|a| !a.exists()) => Err("Kameranın bağlantısı kesildi".into()),
            Some(e) => Err(acilamadi(&e)),
            None => Ok(None),
        }
    }

    pub fn geri(&mut self, _kare: Kare) {}
}

const BASKASINDA: &str = "Kamera şu an başka bir programda açık. Onu kapatıp yeniden dene.";

fn acilamadi(e: &str) -> String {
    let k = e.to_lowercase();
    if k.contains("busy") || k.contains("meşgul") {
        return BASKASINDA.into();
    }
    format!("Kamera açılamadı: {e}")
}

/// Takılı kameralar (hiçbiri görüntü vermeye başlatılmaz)
pub(super) fn kameralar() -> Vec<KameraBilgi> {
    let oku = |yol: PathBuf| std::fs::read_to_string(yol).map(|s| s.trim().to_string()).unwrap_or_default();
    // Aygıt numarası her açılışta değişebilir, bu kısayollar değişmez.
    let kisayol: Vec<(PathBuf, PathBuf)> = std::fs::read_dir("/dev/v4l/by-id").into_iter().flatten().flatten().filter_map(|d| Some((d.path().canonicalize().ok()?, d.path()))).collect();
    let mut v: Vec<(u32, KameraBilgi)> = std::fs::read_dir("/sys/class/video4linux")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| {
            let no: u32 = d.file_name().to_str()?.strip_prefix("video")?.parse().ok()?;
            let aygit = PathBuf::from(format!("/dev/video{no}"));
            // Bir kameranın birden çok aygıtı olabilir (ötekiler görüntünün ek bilgisini verir): ilki
            if oku(d.path().join("index")) != "0" || !goruntu_verir(&aygit) {
                return None;
            }
            let ad = oku(d.path().join("name"));
            // "Integrated Camera: Integrated C" gibi yinelenen adlar
            let ad = ad.split_once(": ").map(|(a, _)| a.to_string()).unwrap_or(ad);
            let id = kisayol.iter().find(|k| k.0 == aygit).map_or(aygit, |k| k.1.clone());
            Some((no, KameraBilgi { id: id.to_str()?.into(), ad: if ad.is_empty() { format!("video{no}") } else { ad } }))
        })
        .collect();
    v.sort_by_key(|k| k.0);
    v.into_iter().map(|k| k.1).collect()
}

/// Aygıt bir kamera mı? (Görüntü çözen, kodlayan ya da gösteren aygıtlar da aynı klasördedir. Sorulamıyorsa evet sayılır.)
fn goruntu_verir(aygit: &Path) -> bool {
    /// `struct v4l2_capability`
    #[repr(C)]
    struct Yetenek {
        _ad: [u8; 80],
        _surum: u32,
        _tum: u32,
        bu_aygit: u32,
        _ayrilmis: [u32; 3],
    }
    const VIDIOC_QUERYCAP: u32 = 0x8068_5600;
    /// V4L2_CAP_VIDEO_CAPTURE ve çok düzlemlisi
    const YAKALAR: u32 = 0x1 | 0x1000;
    let Ok(f) = std::fs::File::open(aygit) else { return true };
    let mut y: Yetenek = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::ioctl(f.as_raw_fd(), VIDIOC_QUERYCAP as _, &mut y) };
    r != 0 || y.bu_aygit & YAKALAR != 0
}

// ───────────────────────────── Kodlayıcı ─────────────────────────────

#[derive(Default)]
pub(super) struct Kodlayici {
    enc: Option<HwEncoder>,
    nv12: Vec<u8>,
}

impl Kodlayici {
    pub fn bicim(&self) -> Option<((u32, u32), (u32, u32))> {
        self.enc.as_ref().map(|e| (e.giris, (e.width, e.height)))
    }

    pub fn birak(&mut self) {
        self.enc = None;
    }

    pub fn kur(&mut self, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<(), String> {
        self.enc = None;
        self.enc = Some(HwEncoder::kamera(giris, cikis, fps, kbps)?);
        Ok(())
    }

    pub fn kbps(&self) -> u32 {
        self.enc.as_ref().map_or(0, |e| e.bitrate())
    }

    pub fn hiz(&mut self, kbps: u32) -> Result<(), String> {
        if let Some(e) = &mut self.enc {
            e.set_bitrate(kbps);
        }
        Ok(())
    }

    /// Yeni kare alabilir mi?
    pub fn ister(&self) -> bool {
        self.enc.as_ref().is_some_and(|e| e.wants_input())
    }

    pub fn bekleyen(&self) -> bool {
        self.enc.as_ref().is_some_and(|e| e.bekleyen_var())
    }

    pub fn ver(&mut self, kare: &Kare, ts_ms: u64, anahtar: bool) -> Result<(), String> {
        let Some(e) = &mut self.enc else { return Ok(()) };
        i420_nv12(kare.piksel(), kare.en as usize * kare.boy as usize, &mut self.nv12);
        e.nv12(&self.nv12, ts_ms, anahtar)
    }

    /// Kodlanmış kareler
    pub fn al(&mut self) -> Result<Vec<EncodedFrame>, String> {
        let Some(e) = &mut self.enc else { return Ok(Vec::new()) };
        if e.takildi() {
            return Err("Kodlayıcı görüntü üretmiyor".into());
        }
        e.poll(Duration::ZERO)
    }
}

/// `n` noktalık görüntünün ayrı duran renk düzlemlerini iç içe geçirir.
fn i420_nv12(p: &[u8], n: usize, cikti: &mut Vec<u8>) {
    let (y, renk) = p.split_at(n.min(p.len()));
    let (u, v) = renk.split_at(renk.len() / 2);
    cikti.clear();
    cikti.extend_from_slice(y);
    cikti.resize(n * 3 / 2, 128);
    for ((h, u), v) in cikti[n..].chunks_exact_mut(2).zip(u).zip(v) {
        (h[0], h[1]) = (*u, *v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duzlemler() {
        let mut c = Vec::new();
        i420_nv12(&[1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 30, 31], 8, &mut c);
        assert_eq!(c, [1, 2, 3, 4, 5, 6, 7, 8, 20, 30, 21, 31]);
    }

    /// Deneme görüntüsü boyutu ve renkleriyle gelir, kodlanıp beklemeden çıkar.
    /// `cargo test --release desen_kodlanir -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn desen_kodlanir() {
        println!("kameralar: {:?}", kameralar());
        let mut k = Kaynak::ac(None, Some("desen")).unwrap();
        let mut kod = Kodlayici::default();
        kod.kur((1280, 720), (848, 480), 30, 700).unwrap();
        println!("kodlayıcı: {}", kod.enc.as_ref().unwrap().name);
        let (mut cikan, mut verilen) = (Vec::new(), 0);
        let bas = Instant::now();
        while verilen < 90 {
            let Some(kare) = k.al(Duration::from_millis(5)).unwrap() else {
                cikan.extend(kod.al().unwrap());
                continue;
            };
            assert_eq!((kare.en, kare.boy, kare.piksel().len()), (1280, 720, 1280 * 720 * 3 / 2));
            if kod.ister() {
                kod.ver(&kare, verilen * 33, verilen == 60).unwrap();
                verilen += 1;
            }
            cikan.extend(kod.al().unwrap());
        }
        println!("{} kare, {:?}", cikan.len(), bas.elapsed());
        assert!(cikan.len() >= 86 && cikan.iter().skip(1).any(|f| f.key), "{} kare", cikan.len());
        if let Some(yol) = std::env::var_os("GOS_CIKIS") {
            std::fs::write(yol, cikan.iter().flat_map(|f| f.data.iter().copied()).collect::<Vec<u8>>()).unwrap();
        }
    }
}
