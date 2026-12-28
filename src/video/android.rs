//! Android: telefonun ekranı ve kamerası. Yakalama ve kodlama Kotlin'dedir (`gui/android/…/Ekran.kt`, `Kamera.kt`:
//! MediaProjection, Camera2, MediaCodec); burası onları diğer sistemlerin yayın hattıyla aynı arayüze bağlar. Kodlanmış
//! kareler ve ses `kare` ve `ses` ile gelir; Kotlin hızı, anahtar kare isteğini ve izleyen olup olmadığını `istek` ile sorar.

use super::kamera::{Basamak, KameraBilgi, Olcu};
use super::transport::{ayar_ekle, ENCODE_HOLD_MS};
use super::{Bicim, EncodedFrame, StreamOut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Kotlin'den istenenler (gui/src/android.rs). İşler Kotlin'i bekler.
pub trait Telefon: Send + Sync {
    /// Kısa kenar, uzun kenar, yenileme hızı
    fn ekran(&self) -> Result<(u32, u32, u32), String>;
    /// Telefonun kodlayabildikleri ve kodlayıcının adı
    fn kodlayicilar(&self) -> Result<Vec<(Bicim, String)>, String>;
    /// Gerekirse Android'in izin sorusunu açar. `kisa`: görüntünün kısa kenarı en fazla bu kadar olur.
    fn yayin_baslat(&self, kisa: u32, fps: u32, kbps: u32, bicim: Bicim) -> Result<pipeline::PipeInfo, String>;
    fn yayin_durdur(&self);
    fn yayin_sesi(&self, acik: bool) -> Result<(), String>;
    /// İlki öntanımlıdır (ön kamera)
    fn kameralar(&self) -> Result<Vec<KameraBilgi>, String>;
    /// Gerekirse Android'in izin sorusunu açar. `id` verilmezse ilk kamera açılır. Kameranın biçimlerinden `ust`e en
    /// yakını seçilir (döner), görüntü `ilk` ölçüsüyle başlar.
    fn kamera_ac(&self, id: Option<&str>, ust: Olcu, ilk: Olcu, kbps: u32) -> Result<Olcu, String>;
    fn kamera_kapat(&self);
}

static TELEFON: OnceLock<Box<dyn Telefon>> = OnceLock::new();

/// Uygulama başlarken bir kez
pub fn bagla(t: Box<dyn Telefon>) {
    let _ = TELEFON.set(t);
}

fn telefon() -> Result<&'static dyn Telefon, String> {
    TELEFON.get().map(|t| t.as_ref()).ok_or_else(|| "Android köprüsü yok".into())
}

/// Süren yayın
struct Suren {
    out: Arc<StreamOut>,
    hata: Arc<Mutex<Option<String>>>,
    fps_now: Arc<AtomicU32>,
    /// Son saniyede: kare, bayt, başladığı an
    sayilan: (u32, usize, Instant),
    /// Kodlayıcının ayar bilgisi (SPS, PPS…): anahtar karelerin başına eklenir
    ayar: Vec<u8>,
    kamera: Option<KameraHali>,
}

/// Kameranın görüntüsü ağa ve izleyen sayısına göre büyür, küçülür (bkz. `kamera`).
struct KameraHali {
    /// Seçilen kalite ve kameranın verebildiği
    ust: Olcu,
    basamak: Basamak,
    /// En yüksek hızın son ayarlandığı an
    sinir: Option<Instant>,
}

impl Suren {
    fn yeni(out: Arc<StreamOut>, kamera: Option<KameraHali>) -> Suren {
        Suren { out, hata: Arc::default(), fps_now: Arc::default(), sayilan: (0, 0, Instant::now()), ayar: vec![], kamera }
    }
}

/// Kotlin'deki yayınların numaraları (`Yayin`, Ekran.kt)
const EKRAN: usize = 0;
const KAMERA: usize = 1;

/// Kotlin'i beklerken kilitli tutulmaz: kareler ve `istek` de bu kilidi alır.
static SUREN: [Mutex<Option<Suren>>; 2] = [const { Mutex::new(None) }; 2];

/// Süren yayın `out`'unkiyse unutulur.
fn birak(kanal: usize, out: &Arc<StreamOut>) -> bool {
    let mut y = SUREN[kanal].lock().unwrap();
    let bizim = y.as_ref().is_some_and(|y| Arc::ptr_eq(&y.out, out));
    if bizim {
        *y = None;
    }
    bizim
}

/// Yayının kodlayıcıdan istedikleri: kbps | izleniyor << 32 | anahtar kare << 33 | hatta yer var << 34 | görüntünün kısa
/// kenarı << 40 | kare hızı << 52 (0: baştaki). Yayın yoksa -1.
pub fn istek(kanal: usize) -> i64 {
    let mut y = SUREN[kanal].lock().unwrap();
    let Some(y) = y.as_mut() else { return -1 };
    let o = &y.out;
    let izleniyor = o.izleniyor();
    if !izleniyor {
        y.fps_now.store(0, Ordering::Relaxed);
        y.sayilan = (0, 0, Instant::now());
    }
    let mut olcu = Olcu { kisa: 0, fps: 0 };
    if let Some(k) = &mut y.kamera {
        let simdi = Instant::now();
        if k.sinir.is_none_or(|t| simdi - t > Duration::from_millis(500)) {
            k.sinir = Some(simdi);
            k.basamak.sinirla(k.ust.ortak(o.istenen()), simdi);
            o.set_en_cok(k.basamak.en_cok(o.watchers()));
        }
        olcu = k.basamak.olcu();
    }
    o.target_kbps() as i64 | (izleniyor as i64) << 32 | (o.take_key_request() as i64) << 33 | ((o.queue_ms() < ENCODE_HOLD_MS) as i64) << 34 | (olcu.kisa as i64) << 40 | (olcu.fps as i64) << 52
}

/// Kodlanmış kare (`ayar`: kare değil, kodlayıcının ayar bilgisi)
pub fn kare(kanal: usize, veri: &[u8], anahtar: bool, ayar: bool, ts_ms: u32) {
    let mut g = SUREN[kanal].lock().unwrap();
    let Some(y) = g.as_mut() else { return };
    if ayar {
        y.ayar = veri.to_vec();
        return;
    }
    let data = if anahtar { ayar_ekle(&y.ayar, veri) } else { veri.to_vec() };
    y.sayilan.0 += 1;
    y.sayilan.1 += data.len();
    let gecen = y.sayilan.2.elapsed();
    if gecen.as_millis() >= 1000 {
        y.fps_now.store((y.sayilan.0 as f64 / gecen.as_secs_f64()).round() as u32, Ordering::Relaxed);
        if let Some(k) = &mut y.kamera {
            k.basamak.guncelle(y.out.target_kbps(), (y.sayilan.1 as u128 * 8 / gecen.as_millis()) as u32, Instant::now());
        }
        y.sayilan = (0, 0, Instant::now());
    }
    let o = y.out.clone();
    drop(g);
    o.push(EncodedFrame { data, key: anahtar, ts_ms });
}

/// Görüntünün boyutu belli oldu ya da değişti (telefon döndü)
pub fn boyut(kanal: usize, en: u32, boy: u32, fps: u32) {
    if let Some(y) = SUREN[kanal].lock().unwrap().as_mut() {
        y.ayar.clear();
        y.out.set_format(en as u16, boy as u16, fps as u8);
    }
}

/// Android yakalamayı bitirdi ya da kodlayıcı arızalandı.
pub fn durdu(kanal: usize, neden: String) {
    let y = SUREN[kanal].lock().unwrap().take();
    if let Some(y) = y {
        *y.hata.lock().unwrap() = Some(neden);
        y.out.stop();
    }
}

/// Görüntülü görüşmenin kamerası (Kamera.kt); masaüstündekiyle aynı arayüz
pub mod kamera {
    use super::*;

    pub fn kameralar() -> Vec<KameraBilgi> {
        telefon().and_then(|t| t.kameralar()).unwrap_or_default()
    }

    pub struct Kamera {
        pub hata: Arc<Mutex<Option<String>>>,
        pub fps: Arc<AtomicU32>,
        out: Arc<StreamOut>,
    }

    impl Kamera {
        pub fn ac(out: Arc<StreamOut>, id: Option<String>, ust: Olcu, ghost: bool) -> Result<Kamera, String> {
            let kbps = out.target_kbps();
            let basamak = Basamak::yeni(kbps, ust, ghost, Instant::now());
            let ilk = basamak.olcu();
            let yeni = Suren::yeni(out.clone(), Some(KameraHali { ust, basamak, sinir: None }));
            let k = Kamera { hata: yeni.hata.clone(), fps: yeni.fps_now.clone(), out };
            *SUREN[KAMERA].lock().unwrap() = Some(yeni);
            let verebilen = telefon().and_then(|t| t.kamera_ac(id.as_deref(), if ghost { Olcu::ORTA } else { ust }, ilk, kbps))?; // olmazsa `k` bırakılırken kapanır
            if let Some(h) = SUREN[KAMERA].lock().unwrap().as_mut().filter(|y| Arc::ptr_eq(&y.out, &k.out)).and_then(|y| y.kamera.as_mut()) {
                h.ust = ust.ortak(verebilen);
            }
            Ok(k)
        }

        pub fn kapat(&self) {
            if birak(KAMERA, &self.out) {
                if let Ok(t) = telefon() {
                    t.kamera_kapat();
                }
            }
        }
    }

    impl Drop for Kamera {
        fn drop(&mut self) {
            self.kapat();
        }
    }
}

pub mod gpu {
    #[derive(Clone, Debug)]
    pub struct Monitor {
        pub index: usize,
        pub name: String,
        pub width: u32,
        pub height: u32,
        pub refresh: u32,
    }

    /// Telefonun ekranı. Yatay gibi bildirilir (yükseklik: kısa kenar): "1080p" telefonda da 1080 noktalık kenardır.
    pub fn monitors() -> Result<Vec<Monitor>, String> {
        let (kisa, uzun, hz) = super::telefon()?.ekran()?;
        Ok(vec![Monitor { index: 0, name: String::new(), width: uzun, height: kisa, refresh: hz }])
    }
}

pub mod pencere {
    use super::gpu::Monitor;

    #[derive(Clone, Debug)]
    pub struct Pencere {
        pub hwnd: isize,
        pub pid: u32,
        pub baslik: String,
        pub program: String,
        pub simge: bool,
        pub monitor: Monitor,
    }

    /// Ne yayınlanacak. Tek uygulama paylaşmayı Android'in kendi sorusu sunar (Android 14 ve üstü).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kaynak {
        Ekran(usize),
        Pencere { hwnd: isize, pid: u32 },
    }

    pub fn pencereler() -> Result<Vec<Pencere>, String> {
        Ok(vec![])
    }

    pub fn ses_pid(_: isize) -> Result<u32, String> {
        Err("Pencere bulunamadı; listeyi yenile".into())
    }
}

pub mod encoder {
    use super::{telefon, Bicim};

    fn hepsi() -> Vec<(Bicim, String)> {
        telefon().and_then(|t| t.kodlayicilar()).unwrap_or_default()
    }

    /// H.264 kodlayıcıları (ad, kart)
    pub fn list_encoders() -> Vec<(String, String)> {
        hepsi().into_iter().filter(|k| k.0 == Bicim::H264).map(|k| (k.1, String::new())).collect()
    }

    pub fn kodlanabilen() -> Vec<Bicim> {
        hepsi().into_iter().map(|k| k.0).collect()
    }
}

pub mod pipeline {
    use super::pencere::Kaynak;
    use super::*;

    #[derive(Clone, Debug)]
    pub struct PipeInfo {
        pub width: u32,
        pub height: u32,
        pub fps: u32,
        pub encoder: String,
        pub adapter: String,
    }

    pub struct Pipeline {
        pub info: PipeInfo,
        pub kodlayici: Arc<Mutex<(String, Bicim)>>,
        pub error: Arc<Mutex<Option<String>>>,
        pub fps_now: Arc<AtomicU32>,
        out: Arc<StreamOut>,
    }

    impl Pipeline {
        /// `max_h`: görüntünün kısa kenarının üst sınırı
        pub fn start(out: Arc<StreamOut>, _: Kaynak, max_h: u32, fps: u32, kbps: u32, bicim: Bicim) -> Result<Pipeline, String> {
            let yeni = Suren::yeni(out.clone(), None);
            let (error, fps_now) = (yeni.hata.clone(), yeni.fps_now.clone());
            *SUREN[EKRAN].lock().unwrap() = Some(yeni);
            out.set_bicim(bicim);
            let r = telefon().and_then(|t| {
                let hz = t.ekran()?.2;
                t.yayin_baslat(max_h, fps.min(hz.max(30)).max(1), (kbps as f64 * bicim.oran()) as u32, bicim)
            });
            let p = |info: PipeInfo| Pipeline { kodlayici: Arc::new(Mutex::new((info.encoder.clone(), bicim))), info, error, fps_now, out: out.clone() };
            match r {
                Ok(info) => Ok(p(info)),
                Err(e) => {
                    birak(EKRAN, &out);
                    Err(e)
                }
            }
        }

        pub fn stop(&self) {
            if birak(EKRAN, &self.out) {
                if let Ok(t) = telefon() {
                    t.yayin_durdur();
                }
            }
        }
    }

    impl Drop for Pipeline {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

/// Telefonda çalan ses (GOS'un kendisi hariç; EkranSes.kt)
pub mod ses {
    use super::*;
    use crate::video::loopback::PcmFn;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    static ALICI: Mutex<Option<SyncSender<Vec<f32>>>> = Mutex::new(None);

    /// Kotlin'den 20 ms'lik parça: 48 kHz, 16 bit stereo
    pub fn ver(pcm: &[i16]) {
        if let Some(a) = ALICI.lock().unwrap().as_ref() {
            let _ = a.try_send(pcm.iter().map(|x| *x as f32 / 32768.0).collect());
        }
    }

    pub fn yakala(ad: &str, _: Option<u32>, mut f: PcmFn) -> Result<(Arc<AtomicBool>, JoinHandle<()>), String> {
        let (tx, rx) = sync_channel(25);
        *ALICI.lock().unwrap() = Some(tx);
        if let Err(e) = telefon().and_then(|t| t.yayin_sesi(true)) {
            *ALICI.lock().unwrap() = None;
            return Err(e);
        }
        let running = Arc::new(AtomicBool::new(true));
        let r = running.clone();
        let t = thread::Builder::new().name(ad.into()).spawn(move || {
            while r.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(p) => f(&p),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            *ALICI.lock().unwrap() = None;
            if let Ok(t) = telefon() {
                let _ = t.yayin_sesi(false);
            }
        });
        Ok((running, t.map_err(|e| e.to_string())?))
    }
}
