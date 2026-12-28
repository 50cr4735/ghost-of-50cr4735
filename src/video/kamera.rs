//! Görüntülü aramanın kamerası: kamera → küçültme → H.264 → `transport` (KAMERA kanalı).
//!
//! Görüntünün hızı izleyen sayısına ve ağa, boyu da hıza göre basamak basamak değişir. Bu dosyadaki kurallar her
//! sistemde aynıdır; kamerayı açan ve kareleri kodlayan bölümler Windows'ta `kamera_win`, Linux'ta `linux/kamera`,
//! Android'de `Kamera.kt` içindedir.

use std::time::{Duration, Instant};

/// Bir kamera
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct KameraBilgi {
    pub id: String,
    pub ad: String,
}

/// Saniyedeki kare sayısı
pub fn kare_hizi(ghost: bool) -> u32 {
    if ghost {
        15
    } else {
        30
    }
}

/// En yüksek hız (kbps). Her izleyene ayrı kopya gider: kalabalıkta kopya başına hız düşer. Tor'un hattı dardır.
pub fn en_cok(izleyen: usize, ghost: bool) -> u32 {
    match izleyen {
        0 | 1 if ghost => 400,
        _ if ghost => 250,
        0 | 1 => 1800,
        2 | 3 => 1000,
        4 | 5 => 600,
        _ => 400,
    }
}

/// Görüntünün kısa kenarı ve ona yeten en düşük hız (kbps)
const BASAMAKLAR: [(u32, u32); 4] = [(720, 900), (480, 420), (360, 200), (240, 0)];

/// Görüntünün boyu: hız yetmeyince hemen küçülür, yeniden büyümek için hızın bir süre bol olması beklenir. Durgun bir
/// görüntü hedefin çok altında yer tutar (o zaman hedef de artmaz): bir üst boya yetiyorsa hedef beklenmeden büyür.
pub struct Basamak {
    no: usize,
    /// En büyük boyun sırası
    ust: usize,
    degisti: Instant,
}

impl Basamak {
    /// Ghost'ta en çok 360: Tor'un dar hattında her boy değişimi (tam kare) görüntüyü bekletir.
    pub fn yeni(kbps: u32, ghost: bool, simdi: Instant) -> Basamak {
        let ust = if ghost { 2 } else { 0 };
        Basamak { no: BASAMAKLAR.iter().position(|b| kbps >= b.1).unwrap_or(3).max(ust), ust, degisti: simdi }
    }

    /// Kısa kenar (nokta)
    pub fn kisa(&self) -> u32 {
        BASAMAKLAR[self.no].0
    }

    /// Hedef hıza ve kodlayıcının gerçekte ürettiğine (kbps) göre basamağı günceller; değiştiyse `true`.
    pub fn guncelle(&mut self, hedef: u32, uretilen: u32, simdi: Instant) -> bool {
        let gecen = simdi.saturating_duration_since(self.degisti);
        let (hedef, uretilen) = (hedef as f32, uretilen as f32);
        let en_az = |no: usize| BASAMAKLAR[no].1 as f32;
        let yeni = if hedef < en_az(self.no) && uretilen > hedef * 0.9 && gecen > Duration::from_secs(2) {
            self.no + 1
        } else if self.no > self.ust && gecen > Duration::from_secs(5) {
            let alan = (BASAMAKLAR[self.no - 1].0 as f32 / self.kisa() as f32).powi(2);
            if hedef < en_az(self.no - 1) * 1.1 && uretilen * alan * 1.25 > hedef {
                return false;
            }
            self.no - 1
        } else {
            return false;
        };
        (self.no, self.degisti) = (yeni, simdi);
        true
    }
}

/// En-boy oranı korunarak kısa kenarı en çok `kisa` olan boyut (kodlayıcılar için uzun kenar 16'nın katı).
pub fn boyut((en, boy): (u32, u32), kisa: u32) -> (u32, u32) {
    let k = en.min(boy).max(2);
    let hedef = kisa.min(k) & !1;
    let uzun = ((en.max(boy) as f64 * hedef as f64 / k as f64 / 16.0).round() as u32 * 16).max(16);
    if en >= boy {
        (uzun, hedef)
    } else {
        (hedef, uzun)
    }
}

#[cfg(target_os = "android")]
pub use super::android::kamera::{kameralar, Kamera};
#[cfg(any(windows, target_os = "linux"))]
pub use masaustu::{kameralar, Kamera};

#[cfg(any(windows, target_os = "linux"))]
mod masaustu {
    use super::*;
    #[cfg(target_os = "linux")]
    use crate::video::kamera_linux as sistem;
    #[cfg(windows)]
    use crate::video::kamera_win as sistem;
    use crate::video::transport::{StreamOut, ENCODE_HOLD_MS};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{mpsc, Arc, Mutex, MutexGuard, TryLockError};
    use std::thread::{self, JoinHandle};

    /// Takılı kameralar. Denemede gerçek kamera açılmasın diye `GOS_KAMERA` ortam değişkeni onların yerine geçer:
    /// "desen" ya da (Windows) bir video dosyası.
    pub fn kameralar() -> Vec<KameraBilgi> {
        match deneme() {
            Some(_) => vec![KameraBilgi { id: "deneme".into(), ad: "Deneme kamerası".into() }],
            None => sistem::kameralar(),
        }
    }

    pub(super) fn deneme() -> Option<String> {
        std::env::var("GOS_KAMERA").ok().filter(|s| !s.is_empty())
    }

    /// Açık kamera; bırakılınca kapanır.
    pub struct Kamera {
        calisiyor: Arc<AtomicBool>,
        is: Mutex<Option<JoinHandle<()>>>,
        /// Çalışırken oluşan hata (kamera çıkarıldıysa vb.); görüntü o an biter
        pub hata: Arc<Mutex<Option<String>>>,
        /// Son saniyede kodlanan kare sayısı
        pub fps: Arc<AtomicU32>,
    }

    /// Hız en sık bu aralıkla artırılır (kimi kodlayıcı her değişimde tam kare üretir).
    const HIZ_ARTIR: Duration = Duration::from_secs(2);
    /// Kodlayıcı hata verirse yeniden kurulur; bir dakikada bu kadar olursa kamera kapanır.
    const ONARIM_EN_COK: usize = 3;
    /// Bu kadar süre kare gelmezse kamera kopmuş sayılır.
    const KARE_BEKLE: Duration = Duration::from_secs(8);

    /// Kapanmakta olan kamera bitmeden yenisi açılmaz: aygıt hâlâ meşgul görünürdü. Donmuş bir kamera sonsuza dek beklenmez.
    fn sira_bekle() -> Option<MutexGuard<'static, ()>> {
        static ACIK: Mutex<()> = Mutex::new(());
        let son = Instant::now() + Duration::from_secs(5);
        loop {
            match ACIK.try_lock() {
                Ok(g) => return Some(g),
                Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() > son => return None,
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    impl Kamera {
        /// `id` kamerasını (yoksa ilkini) açar; görüntüsü `out` ile gider.
        pub fn ac(out: Arc<StreamOut>, id: Option<String>, ghost: bool) -> Result<Kamera, String> {
            let calisiyor = Arc::new(AtomicBool::new(true));
            let hata = Arc::new(Mutex::new(None));
            let fps = Arc::new(AtomicU32::new(0));
            let (tx, rx) = mpsc::channel();
            let (c, h, f) = (calisiyor.clone(), hata.clone(), fps.clone());
            let is = thread::Builder::new()
                .name("mokoko-kamera".into())
                .spawn(move || {
                    let _sira = sira_bekle();
                    let _oncelik = crate::oncelik::yayin();
                    sistem::basla();
                    let mut kaynak = match sistem::Kaynak::ac(id.as_deref(), deneme().as_deref()) {
                        Ok(k) => k,
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            return;
                        }
                    };
                    let _ = tx.send(Ok(()));
                    if let Err(e) = calis(&mut kaynak, &out, &c, ghost, &f) {
                        *h.lock().unwrap() = Some(e);
                        out.stop(); // karşı taraf beklemesin
                    }
                })
                .map_err(|e| e.to_string())?;
            match rx.recv() {
                Ok(Ok(())) => Ok(Kamera { calisiyor, is: Mutex::new(Some(is)), hata, fps }),
                Ok(Err(e)) => {
                    let _ = is.join();
                    Err(e)
                }
                Err(_) => Err("Kamera açılamadı".into()),
            }
        }

        pub fn kapat(&self) {
            self.calisiyor.store(false, Ordering::Relaxed);
            if let Some(t) = self.is.lock().unwrap().take() {
                let _ = t.join();
            }
        }
    }

    impl Drop for Kamera {
        fn drop(&mut self) {
            self.kapat();
        }
    }

    fn calis(kaynak: &mut sistem::Kaynak, out: &StreamOut, calisiyor: &AtomicBool, ghost: bool, fps_simdi: &AtomicU32) -> Result<(), String> {
        let fps = kare_hizi(ghost);
        let aralik = Duration::from_secs(1) / fps;
        let bas = Instant::now();
        let mut kod = sistem::Kodlayici::default();
        let mut basamak = Basamak::yeni(out.target_kbps(), ghost, bas);
        let mut anahtar = true;
        // Sıradaki karenin zamanı (kamera daha hızlı verebilir), son gelen kare, son verilen kare
        let (mut sira, mut gelen, mut son) = (bas, bas, bas);
        let mut hiz_degisti = bas;
        let mut sinir = bas - Duration::from_secs(1);
        let (mut say, mut say_bas) = (0, bas);
        // Son saniyede üretilen (bayt) ve duyurulan boyut
        let mut bayt = 0;
        let mut duyurulan = None;
        let mut onarim: Vec<Instant> = Vec::new();
        while calisiyor.load(Ordering::Relaxed) {
            let simdi = Instant::now();
            let sonuc = kod.al().map(|v| {
                for f in v {
                    bayt += f.data.len() as u32;
                    out.push(f);
                }
            });
            if simdi - sinir > Duration::from_millis(500) {
                sinir = simdi;
                out.set_en_cok(en_cok(out.watchers(), ghost));
            }
            let hedef = out.target_kbps();
            anahtar |= out.take_key_request();
            if simdi - say_bas >= Duration::from_secs(1) {
                fps_simdi.store(say, Ordering::Relaxed);
                if say > 0 {
                    basamak.guncelle(hedef, (bayt as u64 * 8 / (simdi - say_bas).as_millis() as u64) as u32, simdi);
                }
                (say, bayt, say_bas) = (0, 0, simdi);
            }
            // Kodlayıcıda kare varsa çıkar çıkmaz gitsin diye sık bakılır.
            let bekle = if kod.bekleyen() && son.elapsed() < Duration::from_millis(50) { 2 } else { 60 };
            let sonuc = match (sonuc, kaynak.al(Duration::from_millis(bekle))?) {
                (Err(e), _) => Err(e),
                (_, None) if gelen.elapsed() > KARE_BEKLE => return Err("Kameradan görüntü gelmiyor".into()),
                (_, None) => Ok(()),
                (_, Some(kare)) => {
                    gelen = simdi;
                    let giris = (kare.en, kare.boy);
                    let cikis = boyut(giris, basamak.kisa());
                    if duyurulan != Some(cikis) {
                        duyurulan = Some(cikis);
                        out.set_format(cikis.0 as u16, cikis.1 as u16, fps as u8);
                    }
                    let r = if !out.izleniyor() {
                        // Ne karşıda izleyen ne kendi önizlememiz var: kodlanmaz.
                        anahtar = true;
                        Ok(())
                    } else if simdi + aralik / 4 < sira || out.queue_ms() >= ENCODE_HOLD_MS {
                        Ok(())
                    } else {
                        sira = (sira + aralik).max(simdi);
                        let mut r = Ok(());
                        if kod.bicim() != Some((giris, cikis)) {
                            r = kod.kur(giris, cikis, fps, hedef);
                            anahtar = true;
                        } else if hedef < kod.kbps() || hedef > kod.kbps() && hiz_degisti.elapsed() > HIZ_ARTIR {
                            r = kod.hiz(hedef);
                            hiz_degisti = simdi;
                        }
                        if r.is_ok() && kod.ister() {
                            r = kod.ver(&kare, (simdi - bas).as_millis() as u64 + 10, anahtar);
                            anahtar = false;
                            son = simdi;
                            say += 1;
                        }
                        r
                    };
                    kaynak.geri(kare);
                    r
                }
            };
            if let Err(e) = sonuc {
                onarim.retain(|t| t.elapsed() < Duration::from_secs(60));
                if onarim.len() >= ONARIM_EN_COK {
                    return Err(e);
                }
                onarim.push(simdi);
                kod.birak();
                anahtar = true;
            }
        }
        Ok(())
    }

    #[test]
    fn sirayla_acilir() {
        let ilk = sira_bekle();
        let ikinci = thread::spawn(|| {
            let bas = Instant::now();
            assert!(sira_bekle().is_some());
            bas.elapsed()
        });
        thread::sleep(Duration::from_millis(200));
        drop(ilk);
        assert!((150..2000).contains(&ikinci.join().unwrap().as_millis()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boyutlar() {
        assert_eq!(boyut((1280, 720), 720), (1280, 720));
        assert_eq!(boyut((1920, 1080), 720), (1280, 720));
        assert_eq!(boyut((1280, 720), 480), (848, 480));
        assert_eq!(boyut((1280, 720), 360), (640, 360));
        assert_eq!(boyut((640, 480), 720), (640, 480));
        assert_eq!(boyut((640, 480), 240), (320, 240));
        assert_eq!(boyut((720, 1280), 360), (360, 640)); // dik tutulan telefon
    }

    /// Hız düşünce görüntü küçülür, dalgalanan hızda gidip gelmez, hız uzun süre bolsa yeniden büyür.
    #[test]
    fn basamak_gecisleri() {
        let t = Instant::now();
        let sn = |s: f32| t + Duration::from_secs_f32(s);
        let mut b = Basamak::yeni(700, false, t);
        assert_eq!(b.kisa(), 480);
        assert!(!b.guncelle(1800, 1800, sn(1.0)));
        assert!(b.guncelle(1800, 1800, sn(5.5)) && b.kisa() == 720);
        assert!(!b.guncelle(500, 500, sn(6.0)), "hemen geri dönmez");
        assert!(b.guncelle(500, 500, sn(8.0)) && b.kisa() == 480);
        // Sınırda dalgalanma: 900'ün biraz üstü büyütmeye yetmez
        assert!((20..60).all(|i| { let k = if i % 2 == 0 { 880 } else { 950 }; !b.guncelle(k, k, sn(i as f32)) }));
        for (kbps, kisa, s) in [(150, 360, 70.0), (150, 240, 73.0), (10, 240, 90.0), (300, 360, 100.0)] {
            b.guncelle(kbps, kbps, sn(s));
            assert_eq!(b.kisa(), kisa, "{kbps} kbps");
        }
        // Durgun görüntü: hedef artmasa da büyür, büyüyünce hedefi doldurmadıkça küçülmez
        let mut b = Basamak::yeni(770, false, t);
        assert!(b.guncelle(770, 250, sn(5.5)) && b.kisa() == 720);
        assert!(!b.guncelle(770, 560, sn(20.0)));
        assert!(b.guncelle(770, 760, sn(21.0)) && b.kisa() == 480);
        assert!((22..60).all(|i| !b.guncelle(770, 330, sn(i as f32))), "yetmeyecekse büyümez");
        // Ghost: durgun görüntüde de 360'ı aşmaz, hız düşerse küçülür
        let mut b = Basamak::yeni(700, true, t);
        assert!(b.kisa() == 360 && !b.guncelle(400, 40, sn(5.5)));
        assert!(b.guncelle(150, 150, sn(6.0)) && b.kisa() == 240);
        assert!(b.guncelle(250, 100, sn(12.0)) && b.kisa() == 360);
    }

    #[test]
    fn hizlar() {
        // Yükleme hattına binen toplam hız kalabalıkta da ölçülü kalır
        for n in 1..=7 {
            assert!(en_cok(n, false) * n as u32 <= 3000 && en_cok(n, true) <= 400);
        }
    }
}
