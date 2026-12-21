//! Ekran yayını hattı: yakala → ölçekle ve kodla (GStreamer) → `StreamOut`. Kendi iş parçacığında çalışır.
//! İzleyici yokken ekran yakalanmaz ve kodlama yapılmaz.

use super::boyut::hedef;
use super::capture::Capture;
use super::encoder::{kodlanabilen, HwEncoder};
use super::gpu::{monitors, Monitor};
use super::pencere::{self, Kaynak};
use super::portal;
use super::transport::{Bicim, StreamOut, ENCODE_HOLD_MS};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Yayının gerçek özellikleri.
#[derive(Clone, Debug)]
pub struct PipeInfo {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub encoder: String,
    pub adapter: String,
}

pub struct Pipeline {
    running: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    pub info: PipeInfo,
    pub kodlayici: Arc<Mutex<(String, Bicim)>>,
    /// Çalışırken oluşan hata (yayın durduysa)
    pub error: Arc<Mutex<Option<String>>>,
    /// Son saniyede kodlanan kare sayısı
    pub fps_now: Arc<AtomicU32>,
}

/// Yeniden boyutlandırılan pencerenin boyutu bu kadar süre sabit kalınca kodlayıcı yeni boyuta geçer.
const PENCERE_DURULMA: Duration = Duration::from_millis(250);
/// Kodlayıcının bit hızı en sık bu aralıkla artırılır.
const HIZ_ARTIR: Duration = Duration::from_secs(2);
/// İzleyici bu kadar süre yoksa yakalama durur; gelince yeniden başlar.
const BOSTA_KAPAT: Duration = Duration::from_secs(2);
const BOSTA_UYKU: Duration = Duration::from_millis(20);
/// Kodlayıcı hata verirse yeniden kurulur; bir dakikada bu kadar olursa yayın biter.
const ONARIM_EN_COK: usize = 3;

/// Paylaşılan kaynak
struct Kaynagim {
    mon: Monitor,
    pencere: Option<(isize, u32)>,
}

impl Kaynagim {
    fn bul(k: Kaynak) -> Result<Kaynagim, String> {
        match k {
            Kaynak::Ekran(n) => Ok(Kaynagim { mon: monitors()?.into_iter().nth(n).ok_or("Ekran bulunamadı")?, pencere: None }),
            // Listede olmayan (kapanmış, sahibi değişmiş, bizim olan) pencere paylaşılmaz.
            Kaynak::Pencere { hwnd, pid } => {
                let p = pencere::pencereler()?.into_iter().find(|p| p.hwnd == hwnd && p.pid == pid).ok_or("Pencere bulunamadı; listeyi yenile")?;
                if p.simge {
                    return Err("Pencere simge durumunda; önce onu aç".into());
                }
                Ok(Kaynagim { mon: p.monitor, pencere: Some((hwnd, pid)) })
            }
        }
    }
    /// Boyutu herhangi bir şey olabilir (Wayland'da pencere mi ekran mı seçildiği bilinmez)
    fn serbest_boyut(&self) -> bool {
        self.pencere.is_some() || portal::wayland()
    }
}

fn kur(bicim: Bicim, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<HwEncoder, String> {
    HwEncoder::yeni(bicim, giris, cikis, fps, kbps).or_else(|e| if fps > 60 { HwEncoder::yeni(bicim, giris, cikis, 60, kbps) } else { Err(e) })
}

impl Pipeline {
    /// `kaynak` ekranını ya da penceresini en fazla `max_h` yükseklik ve `fps` kare hızında, `bicim` ile sıkıştırıp
    /// yayınlamaya başlar.
    pub fn start(out: Arc<StreamOut>, kaynak: Kaynak, max_h: u32, fps: u32, kbps: u32, bicim: Bicim) -> Result<Pipeline, String> {
        let running = Arc::new(AtomicBool::new(true));
        let error = Arc::new(Mutex::new(None));
        let fps_now = Arc::new(AtomicU32::new(0));
        let (tx, rx) = mpsc::channel::<Result<PipeInfo, String>>();
        let kodlayici = Arc::new(Mutex::new((String::new(), bicim)));
        let (r, e, f, kd) = (running.clone(), error.clone(), fps_now.clone(), kodlayici.clone());
        let t = thread::Builder::new()
            .name("mokoko-ekran".into())
            .spawn(move || {
                let _oncelik = crate::oncelik::yayin();
                let hazirla = || -> Result<(Kaynagim, Capture, HwEncoder), String> {
                    // Seçilen biçim kodlanamıyorsa başka biçime dönülmez: kullanıcı ne seçtiyse o gider ya da hiç gitmez.
                    if bicim != Bicim::H264 && !kodlanabilen().contains(&bicim) {
                        return Err(match bicim {
                            Bicim::Av1 => "Ekran kartın AV1 kodlayamıyor (AV1'i NVIDIA RTX 40, AMD RX 7000, Intel Arc ve Core Ultra gibi yeni kartlar kodlar). Sıkıştırmayı H.264 ya da HEVC yap.",
                            _ => "Ekran kartın HEVC kodlayamıyor. Sıkıştırmayı H.264 yap.",
                        }
                        .into());
                    }
                    let k = Kaynagim::bul(kaynak)?;
                    let fps = fps.min(k.mon.refresh.max(30)).max(1);
                    let mut cap = Capture::new(&k.mon, k.pencere, false)?;
                    let (sw, sh) = cap.ilk()?;
                    let enc = kur(bicim, (sw, sh), hedef(k.serbest_boyut(), sw, sh, max_h), fps, kbps)?;
                    Ok((k, cap, enc))
                };
                let (k, cap, mut enc) = match hazirla() {
                    Ok(x) => x,
                    Err(x) => {
                        let _ = tx.send(Err(x));
                        return;
                    }
                };
                let info = PipeInfo { width: enc.width, height: enc.height, fps: enc.fps, encoder: enc.name.clone(), adapter: String::new() };
                out.set_format(info.width as u16, info.height as u16, info.fps as u8);
                out.set_bicim(bicim);
                *kd.lock().unwrap() = (info.encoder.clone(), bicim);
                let _ = tx.send(Ok(info));
                if let Err(x) = run(&k, cap, &mut enc, &out, &r, &f, &kd, max_h) {
                    *e.lock().unwrap() = Some(x);
                    // Arayüz tepsideyken hatayı göremez: izleyicilere bittiğini buradan bildir.
                    out.stop();
                }
            })
            .map_err(|e| e.to_string())?;
        let info = match rx.recv() {
            Ok(Ok(i)) => i,
            Ok(Err(e)) => {
                let _ = t.join();
                return Err(e);
            }
            Err(_) => return Err("Ekran yayını başlatılamadı".into()),
        };
        Ok(Pipeline { running, thread: Mutex::new(Some(t)), info, kodlayici, error, fps_now })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.stop();
    }
}

#[allow(clippy::too_many_arguments)]
fn run(
    k: &Kaynagim,
    mut cap: Capture,
    enc: &mut HwEncoder,
    out: &StreamOut,
    running: &AtomicBool,
    fps_now: &AtomicU32,
    kodlayici: &Mutex<(String, Bicim)>,
    max_h: u32,
) -> Result<(), String> {
    let interval = Duration::from_micros(1_000_000 / enc.fps as u64);
    let start = Instant::now();
    let mut next_due = start;
    let mut boyut = enc.giris;
    let mut fresh = true; // ilk kare yakalamada hazır
    let mut pending_key = true;
    let mut last_encode = start;
    let (mut count, mut count_at) = (0u32, start);
    let mut bosta = false;
    let mut son_izleyici = start;
    let mut boyut_degisti = start;
    let mut onarim: Vec<Instant> = Vec::new();
    let mut hiz_degisti = start;
    let mut uyku = Duration::ZERO;
    while running.load(Ordering::Relaxed) {
        // Kodlayıcıda kare varken uyunmaz, onun çıkması beklenir: kare hazır olur olmaz gider.
        if !enc.bekleyen_var() {
            thread::sleep(uyku);
        }
        let hata = match enc.poll(uyku) {
            Ok(v) => {
                v.into_iter().for_each(|f| out.push(f));
                enc.takildi().then(|| "Kodlayıcı görüntü üretmiyor".to_string())
            }
            Err(e) => Some(e),
        };
        let want = out.target_kbps();
        if let Some(neden) = hata {
            onarim.retain(|t| t.elapsed() < Duration::from_secs(60));
            if onarim.len() >= ONARIM_EN_COK {
                return Err(neden);
            }
            onarim.push(Instant::now());
            *enc = kur(enc.bicim, enc.giris, (enc.width, enc.height), enc.fps, want).map_err(|_| neden)?;
            *kodlayici.lock().unwrap() = (enc.name.clone(), enc.bicim);
            pending_key = true;
        }
        // Kimi kodlayıcı her hız değişiminde tam kare üretir: düşüş hemen, artışlar seyrek.
        if want < enc.bitrate() || (want > enc.bitrate() && hiz_degisti.elapsed() > HIZ_ARTIR) {
            enc.set_bitrate(want);
            hiz_degisti = Instant::now();
        }
        if out.take_key_request() {
            pending_key = true;
        }

        // İzleyici yoksa ekranı boşuna yakalama.
        if out.izleniyor() {
            son_izleyici = Instant::now();
            if bosta {
                cap.duraklat(false)?;
                bosta = false;
                pending_key = true;
            }
        } else if !bosta && son_izleyici.elapsed() > BOSTA_KAPAT {
            cap.duraklat(true)?;
            bosta = true;
        }
        if bosta {
            fps_now.store(0, Ordering::Relaxed);
            count = 0;
            uyku = BOSTA_UYKU;
            continue;
        }

        let now = Instant::now();
        if now >= next_due {
            fresh |= cap.latest()?;
            let kare = cap.kare().ok_or("Ekran görüntüsü alınamadı")?;
            if (kare.en, kare.boy) != boyut {
                boyut = (kare.en, kare.boy);
                boyut_degisti = now;
            }
            if boyut != enc.giris && boyut_degisti.elapsed() >= PENCERE_DURULMA {
                let (w, h) = hedef(k.serbest_boyut(), boyut.0, boyut.1, max_h);
                *enc = kur(enc.bicim, boyut, (w, h), enc.fps, want)?;
                out.set_format(w as u16, h as u16, enc.fps as u8);
                pending_key = true;
            }
            // Ekran durağansa saniyede bir tazele (yeni izleyici, kayıp kurtarma için anahtar kare de olabilir).
            let refresh = now - last_encode > Duration::from_secs(1);
            // Gönderme kuyruğu doluysa bu kareyi atla (kodlanmış veriyi atmaktan iyidir: zincir kırılmaz).
            let room = out.queue_ms() < ENCODE_HOLD_MS;
            if out.izleniyor() && boyut == enc.giris && room && enc.wants_input() && (fresh || pending_key || refresh) {
                // Deneme kareleri 0-3 ms damgalıdır: zaman geriye gitmesin.
                enc.encode(kare, (now - start).as_millis() as u64 + 10, pending_key)?;
                pending_key = false;
                fresh = false;
                last_encode = now;
                count += 1;
            }
            next_due += interval;
            if next_due < now {
                next_due = now + interval / 2; // geride kaldıysak yakala, birikme yapma
            }
        }
        if now - count_at >= Duration::from_secs(1) {
            fps_now.store(count, Ordering::Relaxed);
            count = 0;
            count_at = now;
        }
        uyku = next_due.saturating_duration_since(Instant::now()).clamp(Duration::from_micros(200), Duration::from_millis(20));
    }
    Ok(())
}
