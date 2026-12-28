//! Linux'ta kamera: V4L2 aygıtını GStreamer açar, kareler I420 olarak alınır; kodlayıcı ekran paylaşımınınkidir.

use super::encoder::HwEncoder;
use super::gst::{self, Boru};
use super::kamera::{KameraBilgi, Olcu};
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
    olcu: Olcu,
}

/// Denenecek biçimler ve kare hızları, tercih sırasıyla: önce boy, sonra hız. Çoğu USB kamera büyük boyları
/// sıkıştırılmamış olarak yalnızca 5-10 karede verir. Sonuncusu ne varsa onu alır.
fn bicimler(hedef: Olcu) -> Vec<(String, u32)> {
    let mut v = Vec::new();
    for (en, boy) in [(1920, 1080), (1280, 720), (640, 480)] {
        for (fps, aralik) in [(60, "[50/1,60/1]"), (30, "[24/1,49/1]")] {
            if boy > hedef.kisa.max(480) || fps > hedef.fps.max(30) || fps > 30 && boy < 720 {
                continue;
            }
            for (tur, coz) in [("video/x-raw", ""), ("image/jpeg", " ! jpegdec")] {
                v.push((format!("{tur},width={en},height={boy},framerate={aralik}{coz}"), fps));
            }
        }
    }
    v.push(("video/x-raw,width=[320,1920],framerate=[10/1,60/1]".into(), 30));
    v.push(("decodebin".into(), 30));
    v
}
/// İlk kare bu kadar süre beklenir (kimi kamera yavaş açılır), bütün biçimler için toplam en çok iki katı.
const ILK_KARE: Duration = Duration::from_secs(5);

impl Kaynak {
    /// `hedef`: kameranın biçimlerinden buna en yakını seçilir. Deneme: "desen:2:1080p60": renkler ve ölçü (yoksa 720p30)
    pub fn ac(id: Option<&str>, deneme: Option<&str>, hedef: Olcu) -> Result<Kaynak, String> {
        if let Some(d) = deneme {
            let mut ayar = d.split(':').skip(1);
            let renk = ayar.next().and_then(|n| n.parse::<i64>().ok()).unwrap_or(0) * 45 % 180;
            let Olcu { kisa, fps } = ayar.next().and_then(Olcu::oku).unwrap_or(Olcu::ORTA);
            let hue = gst::ayarlar("videobalance", &[("hue", format!("{:.2}", renk as f64 / 180.0))]);
            let tarif = format!("videotestsrc is-live=true pattern=smpte horizontal-speed=4 ! video/x-raw,width={},height={kisa},framerate={fps}/1 ! videobalance{hue}", kisa * 16 / 9);
            return Kaynak::kur(&tarif, fps, None);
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
        for (b, fps) in bicimler(hedef) {
            match Kaynak::kur(&format!("v4l2src device=\"{}\" ! {b}", k.id), fps, Some(aygit.clone())) {
                Ok(k) => return Ok(k),
                Err(e) if e == BASKASINDA || bas.elapsed() > ILK_KARE * 2 => return Err(e),
                Err(e) => hata = e,
            }
        }
        Err(hata)
    }

    /// Boru hattını başlatıp ilk kareyi bekler.
    fn kur(tarif: &str, fps: u32, aygit: Option<PathBuf>) -> Result<Kaynak, String> {
        // Genişlik 16'nın katı: satır sonlarında dolgu olmaz. Kamera beklemeden sürsün diye eski kare atılır.
        let tarif = format!(
            "{tarif} ! queue max-size-buffers=2 leaky=downstream ! videoconvert ! videoscale \
             ! video/x-raw,format=I420,width=(int)[16,1920,16],height=(int)[16,1088,2],pixel-aspect-ratio=1/1,colorimetry={{bt709,1:4:0:0}} \
             ! appsink name=cikis sync=false max-buffers=1 drop=true"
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
        let mut k = Kaynak { boru, yuva, aygit, olcu: Olcu { kisa: 0, fps } };
        k.boru.oynat().map_err(|e| acilamadi(&e))?;
        let bas = Instant::now();
        loop {
            if let Some(e) = k.boru.hata() {
                return Err(acilamadi(&e));
            }
            if bas.elapsed() > ILK_KARE {
                return Err("Kameradan görüntü gelmiyor".into());
            }
            let g = k.yuva.kare.lock().unwrap();
            let g = k.yuva.geldi.wait_timeout_while(g, Duration::from_millis(50), |k| k.is_none()).unwrap().0;
            if let Some(kisa) = g.as_ref().map(|k| k.en.min(k.boy)) {
                drop(g);
                k.olcu.kisa = kisa;
                return Ok(k);
            }
        }
    }

    /// Kameranın verdiği görüntü
    pub fn olcu(&self) -> Olcu {
        self.olcu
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

    pub fn iste(&self, _fps: u32) {}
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
    islemci: bool,
}

impl Kodlayici {
    /// Alınan ve verilen görüntünün boyu, kare hızı
    pub fn bicim(&self) -> Option<((u32, u32), (u32, u32), u32)> {
        self.enc.as_ref().map(|e| (e.giris, (e.width, e.height), e.fps))
    }

    /// Ekran kartı kodlayamıyor
    pub fn islemcide(&self) -> bool {
        self.islemci
    }

    pub fn birak(&mut self) {
        self.enc = None;
    }

    pub fn kur(&mut self, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<(), String> {
        self.enc = None;
        let e = HwEncoder::kamera(giris, cikis, fps, kbps)?;
        self.islemci = e.islemcide();
        self.enc = Some(e);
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
        nv12_yap(kare, &mut self.nv12);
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

/// Kameranın karesi → kodlayıcının istediği NV12 (BT.709)
fn nv12_yap(kare: &Kare, cikti: &mut Vec<u8>) {
    if kare.jpeg {
        jpeg_nv12(kare.piksel(), kare.en as usize, cikti);
    } else {
        i420_nv12(kare.piksel(), kare.en as usize * kare.boy as usize, cikti);
    }
}

/// JPEG'in renkleri (BT.601, 0-255) → NV12 (BT.709, 16-235). `videoconvert` bunu 1080p karede 2,5-3,5 ms'de yapıyor.
fn jpeg_nv12(p: &[u8], en: usize, cikti: &mut Vec<u8>) {
    let n = p.len() / 3 * 2;
    let (parlak, renk) = p.split_at(n);
    let (u, v) = renk.split_at(renk.len() / 2);
    cikti.resize(n * 3 / 2, 0);
    let (parlak2, renk2) = cikti.split_at_mut(n);
    let satirlar = parlak.chunks_exact(en * 2).zip(parlak2.chunks_exact_mut(en * 2));
    let renkler = u.chunks_exact(en / 2).zip(v.chunks_exact(en / 2)).zip(renk2.chunks_exact_mut(en));
    let mut fark = vec![0i16; en]; // rengin parlaklığa etkisi (128'de)
    for ((y, y2), ((u, v), uv)) in satirlar.zip(renkler) {
        for (((u, v), uv), f) in u.iter().zip(v).zip(uv.chunks_exact_mut(2)).zip(fark.chunks_exact_mut(2)) {
            let (u, v) = (*u as i16 - 128, *v as i16 - 128);
            f.fill(64 - 13 * u - 23 * v);
            uv[0] = (((229 * u + 26 * v + 128) >> 8) + 128) as u8;
            uv[1] = (((17 * u + 231 * v + 128) >> 8) + 128) as u8;
        }
        for (y, y2) in y.chunks_exact(en).zip(y2.chunks_exact_mut(en)) {
            for ((y, y2), f) in y.iter().zip(y2).zip(&fark) {
                *y2 = (((110 * *y as i16 + f) >> 7) + 16).clamp(0, 255) as u8;
            }
        }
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

    /// JPEG veren kameranın renkleri BT.709'a çevrilir; BT.709 verenin kareleri olduğu gibi kalır.
    #[test]
    fn kameranin_renkleri() {
        for (desen, bgr709) in [("red", [63, 102, 240]), ("green", [173, 42, 26]), ("blue", [32, 240, 118]), ("white", [235, 128, 128]), ("black", [16, 128, 128])] {
            for (kaynak, jpeg) in [("colorimetry=1:4:0:0 ! jpegenc quality=100 ! jpegdec", true), ("colorimetry=bt709", false), ("colorimetry=bt601", false)] {
                let ham = format!("videotestsrc pattern={desen} ! video/x-raw,format=BGRx,width=640,height=480,framerate=30/1 ! videoconvert");
                let mut k = Kaynak::kur(&format!("{ham} ! video/x-raw,format=I420,{kaynak}"), 30, None).unwrap();
                let kare = k.al(Duration::from_secs(5)).unwrap().unwrap();
                assert_eq!((kare.en, kare.boy, kare.jpeg), (640, 480, jpeg), "{desen}, {kaynak}");
                let mut c = Vec::new();
                nv12_yap(&kare, &mut c);
                assert_eq!(c.len(), 640 * 480 * 3 / 2);
                let ilk = [c[0], c[640 * 480], c[640 * 480 + 1]];
                assert!(ilk.iter().zip(bgr709).all(|(a, b)| a.abs_diff(b) <= 3), "{desen}, {kaynak}: {ilk:?}, beklenen {bgr709:?}");
                assert!(c[..640 * 480].iter().all(|p| p.abs_diff(c[0]) <= 2));
            }
        }
    }

    /// `cargo test --release jpeg_hizi -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn jpeg_hizi() {
        let k: Vec<u8> = (0..1920 * 1088 * 3 / 2).map(|i| (i * 7 + i / 5000) as u8).collect();
        let mut c = Vec::new();
        let t = Instant::now();
        (0..300).for_each(|_| jpeg_nv12(&k, 1920, &mut c));
        let cevrim = t.elapsed();
        (0..300).for_each(|_| i420_nv12(&k, 1920 * 1088, &mut c));
        println!("renkler çevrilince {:.2} ms/kare, yalnızca kopya {:.2}", cevrim.as_secs_f64() * 1000.0 / 300.0, (t.elapsed() - cevrim).as_secs_f64() * 1000.0 / 300.0);
    }

    #[test]
    fn bicim_sirasi() {
        let sira = |h: Olcu| bicimler(h).iter().filter(|b| b.0.starts_with("image")).map(|b| (b.0.split(['=', ',']).nth(4).unwrap().parse::<u32>().unwrap(), b.1)).collect::<Vec<_>>();
        assert_eq!(sira(Olcu::EN_BUYUK), [(1080, 60), (1080, 30), (720, 60), (720, 30), (480, 30)]);
        assert_eq!(sira(Olcu { kisa: 1080, fps: 30 }), [(1080, 30), (720, 30), (480, 30)]);
        assert_eq!(sira(Olcu::ORTA), [(720, 30), (480, 30)]);
        assert_eq!(sira(Olcu { kisa: 360, fps: 30 }), [(480, 30)]);
        assert_eq!(bicimler(Olcu::EN_BUYUK).last().unwrap().0, "decodebin");
    }

    /// Deneme görüntüsü boyutu ve renkleriyle gelir, kodlanıp beklemeden çıkar.
    /// `cargo test --release desen_kodlanir -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn desen_kodlanir() {
        println!("kameralar: {:?}", kameralar());
        let mut k = Kaynak::ac(None, Some("desen"), Olcu::ORTA).unwrap();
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
