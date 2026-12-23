//! Android: telefonun ekranı. Yakalama ve kodlama Kotlin'dedir (`gui/android/…/Ekran.kt`: MediaProjection + MediaCodec);
//! burası onu diğer sistemlerin yayın hattıyla aynı arayüze bağlar. Kodlanmış kareler ve ses `kare` ve `ses` ile gelir;
//! Kotlin hızı, anahtar kare isteğini ve izleyen olup olmadığını `istek` ile sorar.

use super::transport::{ayar_ekle, ENCODE_HOLD_MS};
use super::{Bicim, EncodedFrame, StreamOut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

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
    sayilan: (u32, Instant),
    /// Kodlayıcının ayar bilgisi (SPS, PPS…): anahtar karelerin başına eklenir
    ayar: Vec<u8>,
}

/// Kotlin'i beklerken kilitli tutulmaz: kareler ve `istek` de bu kilidi alır.
static YAYIN: Mutex<Option<Suren>> = Mutex::new(None);

/// Yayının kodlayıcıdan istedikleri: kbps | izleniyor << 32 | anahtar kare << 33 | hatta yer var << 34. Yayın yoksa -1.
pub fn istek() -> i64 {
    let mut y = YAYIN.lock().unwrap();
    let Some(y) = y.as_mut() else { return -1 };
    let o = &y.out;
    let izleniyor = o.izleniyor();
    if !izleniyor {
        y.fps_now.store(0, Ordering::Relaxed);
        y.sayilan = (0, Instant::now());
    }
    o.target_kbps() as i64 | (izleniyor as i64) << 32 | (o.take_key_request() as i64) << 33 | ((o.queue_ms() < ENCODE_HOLD_MS) as i64) << 34
}

/// Kodlanmış kare (`ayar`: kare değil, kodlayıcının ayar bilgisi)
pub fn kare(veri: &[u8], anahtar: bool, ayar: bool, ts_ms: u32) {
    let mut g = YAYIN.lock().unwrap();
    let Some(y) = g.as_mut() else { return };
    if ayar {
        y.ayar = veri.to_vec();
        return;
    }
    let data = if anahtar { ayar_ekle(&y.ayar, veri) } else { veri.to_vec() };
    y.sayilan.0 += 1;
    let gecen = y.sayilan.1.elapsed();
    if gecen.as_millis() >= 1000 {
        y.fps_now.store((y.sayilan.0 as f64 / gecen.as_secs_f64()).round() as u32, Ordering::Relaxed);
        y.sayilan = (0, Instant::now());
    }
    let o = y.out.clone();
    drop(g);
    o.push(EncodedFrame { data, key: anahtar, ts_ms });
}

/// Görüntünün boyutu belli oldu ya da değişti (telefon döndü)
pub fn boyut(en: u32, boy: u32, fps: u32) {
    if let Some(y) = YAYIN.lock().unwrap().as_mut() {
        y.ayar.clear();
        y.out.set_format(en as u16, boy as u16, fps as u8);
    }
}

/// Android yakalamayı bitirdi ya da kodlayıcı arızalandı.
pub fn durdu(neden: String) {
    let y = YAYIN.lock().unwrap().take();
    if let Some(y) = y {
        *y.hata.lock().unwrap() = Some(neden);
        y.out.stop();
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
            let (error, fps_now) = (Arc::new(Mutex::new(None)), Arc::new(AtomicU32::new(0)));
            let yeni = Suren { out: out.clone(), hata: error.clone(), fps_now: fps_now.clone(), sayilan: (0, Instant::now()), ayar: vec![] };
            *YAYIN.lock().unwrap() = Some(yeni);
            out.set_bicim(bicim);
            let r = telefon().and_then(|t| {
                let hz = t.ekran()?.2;
                t.yayin_baslat(max_h, fps.min(hz.max(30)).max(1), (kbps as f64 * bicim.oran()) as u32, bicim)
            });
            let p = |info: PipeInfo| Pipeline { kodlayici: Arc::new(Mutex::new((info.encoder.clone(), bicim))), info, error, fps_now, out: out.clone() };
            match r {
                Ok(info) => Ok(p(info)),
                Err(e) => {
                    birak(&out);
                    Err(e)
                }
            }
        }

        pub fn stop(&self) {
            if birak(&self.out) {
                if let Ok(t) = telefon() {
                    t.yayin_durdur();
                }
            }
        }
    }

    /// Süren yayın `out`'unkiyse unutulur.
    fn birak(out: &Arc<StreamOut>) -> bool {
        let mut y = YAYIN.lock().unwrap();
        let bizim = y.as_ref().is_some_and(|y| Arc::ptr_eq(&y.out, out));
        if bizim {
            *y = None;
        }
        bizim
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
