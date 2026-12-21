//! İzlenen yayının çözücüsü (GStreamer): H.264 / HEVC / AV1 kareler → izleme penceresinin boyutunda BGRx görüntü.

use super::gst::{self, Boru, Kare};
use super::transport::Bicim;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Deneme sırasıyla: ekran kartı, işlemci, sonra kareleri biriktiren (NVIDIA, eski VA-API) ve yavaş olanlar.
/// `true`: ekran kartında çözer.
const H264: &[(&str, bool)] = &[
    ("vah264dec", true),
    ("v4l2slh264dec", true),
    ("avdec_h264", false),
    ("openh264dec", false),
    ("nvh264dec", true),
    ("nvh264sldec", true),
    ("vaapih264dec", true),
];
const HEVC: &[(&str, bool)] =
    &[("vah265dec", true), ("v4l2slh265dec", true), ("avdec_h265", false), ("nvh265dec", true), ("nvh265sldec", true), ("vaapih265dec", true)];
const AV1: &[(&str, bool)] = &[("vaav1dec", true), ("dav1ddec", false), ("nvav1dec", true), ("av1dec", false)];

/// Bu bilgisayarda çalışmadığı görülen çözücüler
static BOZUK: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);

fn adaylar(b: Bicim) -> impl Iterator<Item = (&'static str, bool)> {
    let bozuk = BOZUK.lock().unwrap().clone().unwrap_or_default();
    let l = match b {
        Bicim::H264 => H264,
        Bicim::Hevc => HEVC,
        Bicim::Av1 => AV1,
    };
    l.iter().copied().filter(move |(o, _)| !bozuk.contains(o) && gst::sirasi(o) > 0)
}

/// Bu biçimi çözebilecek bir çözücü var mı?
pub fn cozulebilir(b: Bicim) -> bool {
    adaylar(b).next().is_some()
}

pub struct Cozucu {
    boru: Boru,
    oge: &'static str,
    pub bicim: Bicim,
    /// Ekran kartında mı çözülüyor?
    pub kart: bool,
    /// Çıkan görüntünün boyutu
    boyut: (u32, u32),
    t0: Instant,
    /// Verilip henüz çıkmamış karelerin zamanları (ns, `t0`dan beri)
    yolda: VecDeque<u64>,
    /// Son çıkan karenin zamanı (0: henüz çıkmadı)
    cikan: Arc<AtomicU64>,
}

fn boyut_tarifi((en, boy): (u32, u32)) -> String {
    format!("video/x-raw,format=I420,width={},height={},pixel-aspect-ratio=1/1", en.max(16), boy.max(16))
}

impl Cozucu {
    /// Çalışan ilk çözücüyle kurar; çözücü yoksa `None`. Görüntü, oranı korunarak `boyut`a sığdırılır (boş kalan yer
    /// siyahtır) ve `goster`e verilir. `parcacik`: işlemciyle çözerken kullanılacak iş parçacığı; 1'den çoğunda her biri
    /// bir kare gecikme ekler.
    pub fn yeni(bicim: Bicim, boyut: (u32, u32), parcacik: usize, goster: Arc<dyn Fn(Kare) + Send + Sync>) -> Option<Cozucu> {
        adaylar(bicim).find_map(|(oge, kart)| {
            Cozucu::dene(bicim, oge, kart, boyut, parcacik, goster.clone())
                .inspect_err(|e| {
                    if std::env::var_os("GOS_GST").is_some() {
                        eprintln!("{oge}: {e}");
                    }
                    BOZUK.lock().unwrap().get_or_insert_default().insert(oge);
                })
                .ok()
        })
    }

    fn dene(bicim: Bicim, oge: &'static str, kart: bool, boyut: (u32, u32), parcacik: usize, goster: Arc<dyn Fn(Kare) + Send + Sync>) -> Result<Cozucu, String> {
        let (tur, coz) = match bicim {
            Bicim::H264 => ("video/x-h264,stream-format=byte-stream,alignment=au", "h264parse"),
            Bicim::Hevc => ("video/x-h265,stream-format=byte-stream,alignment=au", "h265parse"),
            Bicim::Av1 => ("video/x-av1,stream-format=obu-stream,alignment=tu", "av1parse"),
        };
        // Yayınlarımızda B karesi yoktur: kareler sıralanmak üzere bekletilmesin.
        let ayar = gst::ayarlar(
            oge,
            &[
                ("compliance", "flexible".into()),
                ("low-latency", "true".into()),
                ("max-frame-delay", "1".into()),
                ("max-threads", parcacik.to_string()),
                ("thread-type", if parcacik > 1 { "frame" } else { "slice" }.into()),
            ],
        );
        // Ayrıştırıcı akışın profilini de bildirir: kimi çözücü onu ister. NV12'den BGRx'e doğrudan çevrimin hızlı yolu
        // yok: önce I420 yapılır.
        let tarif = format!(
            "appsrc name=giris is-live=true format=time caps={tur} ! {}{oge}{ayar} ! videoconvert ! video/x-raw,format=I420 ! videoscale add-borders=true \
             ! capsfilter name=boyut caps-change-mode=delayed caps={} ! videoconvert ! video/x-raw,format=BGRx \
             ! appsink name=cikis sync=false max-buffers=1 drop=true",
            if gst::var(coz) { format!("{coz} ! ") } else { String::new() },
            boyut_tarifi(boyut)
        );
        let boru = Boru::kur(&tarif, &["giris", "boyut", "cikis"])?;
        let cikan = Arc::new(AtomicU64::new(0));
        let c = cikan.clone();
        boru.dinle(
            "cikis",
            Box::new(move |kare, zaman| {
                c.store(zaman, Relaxed);
                goster(kare);
            }),
        );
        boru.oynat()?;
        Ok(Cozucu { boru, oge, bicim, kart, boyut, t0: Instant::now(), yolda: VecDeque::new(), cikan })
    }

    /// Sıradaki kareyi verir (ilki anahtar kare olmalı).
    pub fn ver(&mut self, veri: &[u8]) -> Result<(), String> {
        let z = self.t0.elapsed().as_nanos() as u64;
        self.yolda.push_back(z);
        self.boru.ver("giris", veri, z, u64::MAX)
    }

    /// Bundan sonraki kareler bu boyutta çıkar.
    pub fn boyutla(&mut self, boyut: (u32, u32)) {
        if boyut != self.boyut {
            self.boyut = boyut;
            self.boru.ayarla("boyut", "caps", &boyut_tarifi(boyut));
        }
    }

    /// Çözücüde bekleyen kare sayısı ve en eskisinin bekleme süresi
    pub fn bekleyen(&mut self) -> (usize, Duration) {
        let c = self.cikan.load(Relaxed);
        while self.yolda.front().is_some_and(|z| *z <= c) {
            self.yolda.pop_front();
        }
        (self.yolda.len(), self.yolda.front().map_or(Duration::ZERO, |z| self.t0.elapsed().saturating_sub(Duration::from_nanos(*z))))
    }

    /// Hiç görüntü çıktı mı?
    pub fn cikti(&self) -> bool {
        self.cikan.load(Relaxed) > 0
    }

    pub fn hata(&self) -> Option<String> {
        self.boru.hata()
    }

    /// Bu çözücü bir daha kullanılmasın.
    pub fn bozuk(self) {
        BOZUK.lock().unwrap().get_or_insert_default().insert(self.oge);
    }
}

#[cfg(test)]
mod tests {
    use super::super::encoder::{kodlanabilen, HwEncoder};
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn bicim_taninir() {
        for (d, b) in [
            (&[0, 0, 0, 1, 0x67, 1][..], Bicim::H264),
            (&[0, 0, 1, 0x09, 0x10, 0, 0, 1, 0x67], Bicim::H264),
            (&[0, 0, 0, 1, 0x40, 1], Bicim::Hevc),
            (&[0, 0, 1, 0x46, 1], Bicim::Hevc),
            (&[0x12, 0, 0x0a, 11], Bicim::Av1),
            (&[0x0a, 11, 0], Bicim::Av1),
        ] {
            assert_eq!(Bicim::kareden(d), b, "{d:?}");
        }
    }

    /// Kodlanan görüntü, kurulu her çözücüden aynı renklerle, oranı korunarak ve bekletilmeden çıkmalı.
    /// `cargo test --release cozuculer_dogru -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn cozuculer_dogru() {
        let (en, boy) = (1280u32, 720u32);
        // Dört renkli bölge ve üst köşede hareketli küçük bir kare
        let renkler = [[40u8, 60, 200], [200, 90, 30], [60, 180, 70], [230, 230, 230]];
        let resim = |i: usize| -> Vec<u8> {
            (0..boy as usize)
                .flat_map(|y| (0..en as usize).map(move |x| (x, y)))
                .flat_map(|(x, y)| {
                    let r = if y < 16 && (x / 16 + i) % 5 == 0 { [0; 3] } else { renkler[x * 2 / en as usize + y * 2 / boy as usize * 2] };
                    [r[0], r[1], r[2], 0]
                })
                .collect()
        };
        let mut calisan = 0;
        for b in kodlanabilen() {
            let mut kod = HwEncoder::yeni(b, (en, boy), (en, boy), 60, 8000).unwrap();
            let mut akis = Vec::new();
            for i in 0..120 {
                kod.ham(&resim(i), i as u64 * 16, i == 0 || i == 60).unwrap();
                akis.extend(kod.poll(Duration::from_millis(200)).unwrap());
            }
            assert!(akis.len() > 110 && Bicim::kareden(&akis[0].data) == b);
            for (oge, kart) in adaylar(b) {
                let (tx, rx) = mpsc::channel();
                let tx = Mutex::new(tx);
                let goster: Arc<dyn Fn(Kare) + Send + Sync> = Arc::new(move |k| drop(tx.lock().unwrap().send((k, Instant::now()))));
                let calis = || -> Result<_, String> {
                    let mut c = Cozucu::dene(b, oge, kart, (900, 600), 1, goster)?;
                    let (mut sure, mut en_cok, mut son) = (Vec::new(), 0, None);
                    for (i, f) in akis.iter().enumerate() {
                        if i == 90 {
                            c.boyutla((640, 400));
                        }
                        let t = Instant::now();
                        c.ver(&f.data)?;
                        while let Ok((k, z)) = rx.recv_timeout(Duration::from_millis(if i == 0 { 2000 } else { 16 }).saturating_sub(t.elapsed())) {
                            sure.push(z - t);
                            son = Some(k);
                        }
                        en_cok = en_cok.max(c.bekleyen().0);
                        if let Some(e) = c.hata() {
                            return Err(e);
                        }
                    }
                    Ok((sure, en_cok, son.ok_or("görüntü çıkmadı")?))
                };
                let (mut sure, en_cok, k) = match calis() {
                    Ok(x) => x,
                    Err(e) => {
                        println!("{oge}: {e}");
                        continue;
                    }
                };
                sure.sort();
                calisan += 1;
                println!("{oge}: {} kare, ortanca {:?}, en çok bekleyen {en_cok}, son {}×{}", sure.len(), sure[sure.len() / 2], k.en, k.boy);
                // 1280×720, 640×400'e 640×360 olarak sığar: üstte ve altta 20 satır siyah
                assert_eq!((k.en, k.boy), (640, 400), "{oge}");
                let piksel = |x: usize, y: usize| <[u8; 3]>::try_from(&k.piksel()[(y * 640 + x) * 4..][..3]).unwrap();
                let yakin = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 6);
                for (i, r) in renkler.iter().enumerate() {
                    let (x, y) = (160 + i % 2 * 320, 120 + i / 2 * 160);
                    assert!(yakin(piksel(x, y), *r), "{oge}: {:?} yerine {:?}", r, piksel(x, y));
                }
                assert!([5, 394].iter().all(|y| yakin(piksel(320, *y), [0; 3])), "{oge}: kenarlar siyah değil");
                assert!(sure.len() >= akis.len() - 5 && en_cok <= 2, "{oge} kareleri bekletiyor");
            }
        }
        assert!(calisan > 0);
    }
}
