//! Görüntülü aramanın kamerası: kamera → küçültme → H.264 → `transport` (KAMERA kanalı).
//!
//! Görüntünün hızı izleyen sayısına ve ağa, boyu ve kare hızı da ona göre basamak basamak değişir (en çok 1080p 60 FPS).
//! Bu dosyadaki kurallar her sistemde aynıdır; kamerayı açan ve kareleri kodlayan bölümler Windows'ta `kamera_win`,
//! Linux'ta `linux/kamera`, Android'de `Kamera.kt` içindedir.

use std::time::{Duration, Instant};

/// Bir kamera
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct KameraBilgi {
    pub id: String,
    pub ad: String,
}

/// Kamera görüntüsünün kısa kenarı (nokta) ve saniyedeki kare sayısı
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Olcu {
    pub kisa: u32,
    pub fps: u32,
}

impl Olcu {
    pub const EN_BUYUK: Olcu = Olcu { kisa: 1080, fps: 60 };
    /// Ekran kartı kodlayamıyorsa ve karşı taraf daha büyüğünü beklemeyen eski bir sürümse
    pub const ORTA: Olcu = Olcu { kisa: 720, fps: 30 };
    /// Tor'un dar hattında her boy değişimi (tam kare) görüntüyü bekletir.
    const GHOST: Olcu = Olcu { kisa: 360, fps: 15 };

    /// Ayarlardaki seçim: "1080p60", "720p30"…
    pub fn oku(s: &str) -> Option<Olcu> {
        let (kisa, fps) = s.split_once('p')?;
        Some(Olcu { kisa: kisa.parse().ok()?, fps: fps.parse().ok()? })
    }

    /// İki sınırın ortağı
    pub fn ortak(self, o: Olcu) -> Olcu {
        Olcu { kisa: self.kisa.min(o.kisa), fps: self.fps.min(o.fps) }
    }
}

struct Duzey {
    kisa: u32,
    fps: u32,
    /// Bu görüntüye yeten en düşük ve bundan fazlası boşa giden hız (kbps)
    az: u32,
    cok: u32,
}

const fn duzey(kisa: u32, fps: u32, az: u32, cok: u32) -> Duzey {
    Duzey { kisa, fps, az, cok }
}

const DUZEYLER: [Duzey; 7] = [
    duzey(1080, 60, 3800, 6000),
    duzey(1080, 30, 2000, 4000),
    duzey(720, 60, 1800, 3500),
    duzey(720, 30, 900, 1800),
    duzey(480, 30, 420, 1000),
    duzey(360, 30, 200, 600),
    duzey(240, 30, 0, 300),
];

/// Yükleme hattına binen toplam hız (kbps) bunu aşmaz.
pub const EN_COK: u32 = 6000;

/// En yüksek hız (kbps). Her izleyene ayrı kopya gider: kalabalıkta kopya başına hız düşer. Tor'un hattı dardır.
fn kopya_basina(izleyen: usize, ghost: bool) -> u32 {
    match izleyen {
        0 | 1 if ghost => 400,
        _ if ghost => 250,
        0 | 1 => EN_COK,
        2 => 3000,
        3 => 1800,
        4 | 5 => 1000,
        _ => 700,
    }
}

/// Görüntünün boyu ve hızı: ağın hızı birkaç saniye yetmezse küçülür, yetince yeniden büyür. Büyür büyümez küçülmek
/// zorunda kalıyorsa bir sonraki denemeyi gittikçe daha uzun bekler: dar hatta boy gidip gelmesin.
/// Durgun bir görüntü hedefin çok altında yer tutar (o zaman hedef de artmaz): bir üst düzeye yetiyorsa hedef
/// beklenmeden büyür.
pub struct Basamak {
    no: usize,
    /// Şu anki üst sınır (seçilen kalite, kameranın verebildiği, izleyenlerin istediği)
    ust: Olcu,
    ghost: bool,
    degisti: Instant,
    /// Hız bu andan beri görüntüye yetmiyor
    dar: Option<Instant>,
    /// Son büyüme ve bir sonrakinden önce beklenecek süre
    buyudu: Option<Instant>,
    bekle: Duration,
}

/// Kamera açılınca görüntü çabuk güzelleşsin; bir kez küçüldüyse hattın toparlandığından emin olunur.
const BUYU_ILK: Duration = Duration::from_millis(2500);
const BUYU: Duration = Duration::from_secs(5);
const BUYU_EN_COK: Duration = Duration::from_secs(60);

impl Basamak {
    pub fn yeni(kbps: u32, ust: Olcu, ghost: bool, simdi: Instant) -> Basamak {
        let mut b = Basamak { no: 0, ust, ghost, degisti: simdi, dar: None, buyudu: None, bekle: BUYU_ILK };
        b.no = (b.en_ust()..DUZEYLER.len()).find(|n| b.olur(*n) && kbps >= DUZEYLER[*n].az).unwrap_or(DUZEYLER.len() - 1);
        b
    }

    fn sinir(&self) -> Olcu {
        if self.ghost { self.ust.ortak(Olcu::GHOST) } else { self.ust }
    }

    /// 60 kare yalnızca izin verilen en büyük boyda: büyürken kare hızı bir artıp bir azalmasın.
    fn olur(&self, no: usize) -> bool {
        let (d, u) = (&DUZEYLER[no], self.sinir());
        // Kameranın boyu düzeylerden birine uymayabilir (ör. 600): onu geçen ilk düzey en büyüğüdür
        let en_buyuk = DUZEYLER.iter().rev().map(|d| d.kisa).find(|k| *k >= u.kisa).unwrap_or(1080);
        d.kisa <= en_buyuk && (d.fps <= 30 || u.fps > 30 && d.kisa == en_buyuk)
    }

    fn en_ust(&self) -> usize {
        (0..DUZEYLER.len()).find(|n| self.olur(*n)).unwrap_or(DUZEYLER.len() - 1)
    }

    pub fn olcu(&self) -> Olcu {
        let d = &DUZEYLER[self.no];
        Olcu { kisa: d.kisa, fps: d.fps }.ortak(Olcu { kisa: d.kisa, fps: self.sinir().fps })
    }

    /// Bu kadar izleyene gönderirken en yüksek hız (kbps)
    pub fn en_cok(&self, izleyen: usize) -> u32 {
        kopya_basina(izleyen, self.ghost).min(DUZEYLER[self.en_ust()].cok)
    }

    /// Üst sınır değişti: görüntü ondan büyükse hemen küçülür, büyümesi `guncelle`ye kalır.
    pub fn sinirla(&mut self, ust: Olcu, simdi: Instant) {
        if ust == self.ust {
            return;
        }
        self.ust = ust;
        if !self.olur(self.no) {
            self.no = (self.no..DUZEYLER.len()).find(|n| self.olur(*n)).unwrap_or(DUZEYLER.len() - 1);
            (self.degisti, self.dar) = (simdi, None);
        }
    }

    /// Hedef hıza ve kodlayıcının gerçekte ürettiğine (kbps) göre düzeyi günceller (saniyede bir); değiştiyse `true`.
    pub fn guncelle(&mut self, hedef: u32, uretilen: u32, simdi: Instant) -> bool {
        let gecen = |t: Instant| simdi.saturating_duration_since(t);
        let (hedef, uretilen) = (hedef as f32, uretilen as f32);
        let d = &DUZEYLER[self.no];
        if hedef < d.az as f32 && uretilen > hedef * 0.9 {
            // Durgun görüntü canlanınca hedef geriden gelir; hat boşsa bu sürede yetişir.
            let sabir = Duration::from_millis(if hedef < d.az as f32 * 0.5 { 900 } else { 2900 });
            if gecen(*self.dar.get_or_insert(simdi)) < sabir {
                return false;
            }
            let Some(n) = (self.no + 1..DUZEYLER.len()).find(|n| self.olur(*n)) else { return false };
            let bosuna = self.buyudu.is_some_and(|t| gecen(t) < Duration::from_secs(15));
            self.bekle = if bosuna { (self.bekle * 2).clamp(BUYU * 2, BUYU_EN_COK) } else { BUYU };
            (self.no, self.degisti, self.dar) = (n, simdi, None);
            return true;
        }
        self.dar = None;
        if gecen(self.degisti) < self.bekle {
            return false;
        }
        let bol = |n: usize| hedef >= DUZEYLER[n].az as f32 * 1.1;
        // Bir üst düzeyde kodlayıcı ne kadar üretir: küçük görüntüde nokta başına daha çok veri gider, kare hızı iki
        // katına çıkınca da ardışık kareler daha çok benzer. İkisinde de veri iki katından az artar: üretilen hedefin
        // yarısından azsa büyür, çoksa hedef artar (`transport::Hiz`); arada takılıp kalmaz.
        let sigar = |n: usize| {
            let u = &DUZEYLER[n];
            let kat = (u.kisa as f32 / d.kisa as f32).powf(1.5) * (u.fps as f32 / d.fps as f32).powf(0.6);
            uretilen * kat * 1.08 <= hedef
        };
        let yeni = (0..self.no).find(|n| self.olur(*n) && bol(*n)).or_else(|| (0..self.no).rev().find(|n| self.olur(*n)).filter(|n| sigar(*n)));
        let Some(yeni) = yeni else { return false };
        (self.no, self.degisti, self.buyudu) = (yeni, simdi, Some(simdi));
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
        /// `id` kamerasını (yoksa ilkini) açar; görüntüsü `out` ile, en çok `ust` ölçüsünde gider.
        pub fn ac(out: Arc<StreamOut>, id: Option<String>, ust: Olcu, ghost: bool) -> Result<Kamera, String> {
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
                    let mut kaynak = match sistem::Kaynak::ac(id.as_deref(), deneme().as_deref(), if ghost { Olcu::ORTA } else { ust }) {
                        Ok(k) => k,
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            return;
                        }
                    };
                    let _ = tx.send(Ok(()));
                    if let Err(e) = calis(&mut kaynak, &out, &c, ust, ghost, &f) {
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

    fn calis(kaynak: &mut sistem::Kaynak, out: &StreamOut, calisiyor: &AtomicBool, ust: Olcu, ghost: bool, fps_simdi: &AtomicU32) -> Result<(), String> {
        let bas = Instant::now();
        let mut kod = sistem::Kodlayici::default();
        let ust = ust.ortak(kaynak.olcu());
        let mut basamak = Basamak::yeni(out.target_kbps(), ust, ghost, bas);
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
                let isteyen = if kod.islemcide() { out.istenen().ortak(Olcu::ORTA) } else { out.istenen() };
                basamak.sinirla(ust.ortak(isteyen), simdi);
                out.set_en_cok(basamak.en_cok(out.watchers()));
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
            // Gerekmeyen kareyi kamera tarafı hiç çözmesin.
            kaynak.iste(if out.izleniyor() { basamak.olcu().fps } else { 0 });
            // Kodlayıcıda kare varsa çıkar çıkmaz gitsin diye sık bakılır.
            let bekle = if kod.bekleyen() && son.elapsed() < Duration::from_millis(50) { 2 } else { 60 };
            let sonuc = match (sonuc, kaynak.al(Duration::from_millis(bekle))?) {
                (Err(e), _) => Err(e),
                (_, None) if gelen.elapsed() > KARE_BEKLE => return Err("Kameradan görüntü gelmiyor".into()),
                (_, None) => Ok(()),
                (_, Some(kare)) => {
                    gelen = simdi;
                    let giris = (kare.en, kare.boy);
                    let Olcu { kisa, fps } = basamak.olcu();
                    let aralik = Duration::from_secs(1) / fps;
                    let cikis = boyut(giris, kisa);
                    if duyurulan != Some((cikis, fps)) {
                        duyurulan = Some((cikis, fps));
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
                        if kod.bicim() != Some((giris, cikis, fps)) {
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

    /// Hız yetmeyince görüntü küçülür, dalgalanan hızda gidip gelmez, hız bolsa büyür.
    #[test]
    fn basamak_gecisleri() {
        let t = Instant::now();
        let sn = |s: f32| t + Duration::from_secs_f32(s);
        let olcu = |b: &Basamak| (b.olcu().kisa, b.olcu().fps);
        let mut b = Basamak::yeni(700, Olcu::EN_BUYUK, false, t);
        assert_eq!(olcu(&b), (480, 30));
        assert!(!b.guncelle(1800, 1800, sn(2.0)));
        assert!(b.guncelle(1800, 1800, sn(3.0)) && olcu(&b) == (720, 30));
        // Kısa bir düşüş küçültmez, süren küçültür; hızı çok azsa daha çabuk
        assert!(!b.guncelle(700, 700, sn(20.0)) && !b.guncelle(700, 700, sn(21.0)) && !b.guncelle(1800, 1700, sn(22.0)));
        assert!((23..26).all(|i| !b.guncelle(700, 700, sn(i as f32))));
        assert!(b.guncelle(700, 700, sn(26.0)) && olcu(&b) == (480, 30));
        // Sınırda dalgalanma: 900'ün biraz üstü büyütmeye yetmez
        assert!((30..60).all(|i| { let k = if i % 2 == 0 { 880 } else { 950 }; !b.guncelle(k, k, sn(i as f32)) }));
        for (kbps, kisa, s) in [(150, 480, 70.0), (150, 360, 71.0), (150, 360, 72.0), (150, 360, 73.0), (150, 360, 74.0), (150, 240, 75.0), (10, 240, 90.0), (300, 360, 100.0)] {
            b.guncelle(kbps, kbps, sn(s));
            assert_eq!(b.olcu().kisa, kisa, "{kbps} kbps, {s}. sn");
        }
        // Bol hatta doğrudan hızın yettiği boya çıkar
        assert!(b.guncelle(2300, 2000, sn(110.0)) && olcu(&b) == (1080, 30));
        assert!(b.guncelle(6000, 6000, sn(116.0)) && olcu(&b) == (1080, 60));
        assert!(!b.guncelle(6000, 6000, sn(140.0)));
        // Durgun görüntü: hedef artmasa da büyür, büyüyünce hedefi doldurmadıkça küçülmez
        let mut b = Basamak::yeni(770, Olcu::ORTA, false, t);
        assert!(b.guncelle(770, 350, sn(5.5)) && olcu(&b) == (720, 30));
        assert!(!b.guncelle(770, 560, sn(20.0)));
        assert!((22..60).all(|i| !b.guncelle(770, 700, sn(i as f32)) || olcu(&b) == (480, 30)));
        // Hedef hep iki katı üretilenin altındaysa da takılı kalmaz: ya hedef artar (üretilen yarısından çoksa) ya boy büyür
        for uretilen in [385, 420, 700] {
            let mut b = Basamak::yeni(847, Olcu::EN_BUYUK, false, t);
            assert_eq!(b.guncelle(847, uretilen, sn(5.0)), uretilen * 2 < 847, "{uretilen}");
        }
        // Dar hat: her denemesi boşa çıkan büyüme gittikçe seyrekleşir
        let mut b = Basamak::yeni(700, Olcu::ORTA, false, t);
        let mut buyume = Vec::new();
        for i in 1..600 {
            let kucuk = b.olcu().kisa == 480;
            if b.guncelle(800, if kucuk { 380 } else { 790 }, sn(i as f32)) && kucuk {
                buyume.push(i);
            }
        }
        let ara: Vec<i32> = buyume.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(ara.windows(2).all(|w| w[1] >= w[0]) && *ara.last().unwrap() >= 60, "{buyume:?}");
        // Ghost: durgun görüntüde de 360'ı aşmaz, hız düşerse küçülür
        let mut b = Basamak::yeni(700, Olcu::EN_BUYUK, true, t);
        assert!(olcu(&b) == (360, 15) && !b.guncelle(400, 40, sn(5.5)));
        assert!((6..9).all(|i| !b.guncelle(150, 150, sn(i as f32))) && b.guncelle(150, 150, sn(9.0)) && b.olcu().kisa == 240);
        assert!(b.guncelle(250, 100, sn(15.0)) && olcu(&b) == (360, 15));
    }

    /// Seçilen kalite, kameranın verebildiği ve izleyenin istediği aşılmaz; sınır küçülünce hemen uyulur.
    #[test]
    fn ust_sinir() {
        let t = Instant::now();
        let sn = |s: u64| t + Duration::from_secs(s);
        let tepe = |ust: Olcu| {
            let mut b = Basamak::yeni(700, ust, false, t);
            for i in 1..20 {
                b.guncelle(6000, 100, sn(i * 6));
            }
            (b.olcu().kisa, b.olcu().fps, b.en_cok(1))
        };
        assert_eq!(tepe(Olcu::EN_BUYUK), (1080, 60, 6000));
        assert_eq!(tepe(Olcu { kisa: 1080, fps: 30 }), (1080, 30, 4000));
        assert_eq!(tepe(Olcu { kisa: 720, fps: 60 }), (720, 60, 3500));
        assert_eq!(tepe(Olcu::ORTA), (720, 30, 1800));
        assert_eq!(tepe(Olcu { kisa: 600, fps: 30 }), (720, 30, 1800)); // `boyut` 600'de tutar
        assert_eq!(tepe(Olcu { kisa: 480, fps: 30 }), (480, 30, 1000));
        let mut b = Basamak::yeni(6000, Olcu::EN_BUYUK, false, t);
        assert_eq!(b.olcu(), Olcu::EN_BUYUK);
        b.sinirla(Olcu { kisa: 720, fps: 60 }, sn(1));
        assert_eq!(b.olcu(), Olcu { kisa: 720, fps: 60 });
        b.sinirla(Olcu::ORTA, sn(2));
        assert_eq!(b.olcu(), Olcu::ORTA);
        b.sinirla(Olcu::EN_BUYUK, sn(3));
        assert_eq!(b.olcu(), Olcu::ORTA, "büyümek için beklenir");
        assert!(b.guncelle(6000, 1800, sn(8)) && b.olcu() == Olcu::EN_BUYUK);
        assert_eq!((Olcu::oku("1080p60"), Olcu::oku("480p30"), Olcu::oku("x")), (Some(Olcu::EN_BUYUK), Some(Olcu { kisa: 480, fps: 30 }), None));
    }

    #[test]
    fn hizlar() {
        // Yükleme hattına binen toplam hız kalabalıkta da ölçülü kalır
        for n in 1..=7 {
            assert!(kopya_basina(n, false) * n as u32 <= EN_COK && kopya_basina(n, true) <= 400);
        }
    }
}
