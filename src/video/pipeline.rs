//! Ekran yayını hattı: yakala → (ekran kartında) NV12'ye dönüştür/ölçekle → donanım H.264 / HEVC → `StreamOut`.
//! Kendi iş parçacığında çalışır. İzleyici yokken ekran yakalanmaz ve kodlama yapılmaz (ekran kartı boşta kalır).

use super::capture::{init_thread, Capture, Frame};
use super::encoder::HwEncoder;
use super::gpu::{monitors, target_size, window_size, Converter, Gpu, Monitor};
use super::pencere::{self, Kaynak};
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
    /// Şu anki kodlayıcı (izleyicilere göre H.264 ↔ HEVC değişebilir)
    pub kodlayici: Arc<Mutex<(String, Bicim)>>,
    /// Çalışırken oluşan hata (yayın durduysa)
    pub error: Arc<Mutex<Option<String>>>,
    /// Son saniyede kodlanan kare sayısı
    pub fps_now: Arc<AtomicU32>,
}

/// Yeniden boyutlandırılan pencerenin boyutu bu kadar süre sabit kalınca kodlayıcı yeni boyuta geçer.
/// (Kenarından sürüklenirken her karede kodlayıcı kurulmasın.)
const PENCERE_DURULMA: Duration = Duration::from_millis(250);

/// Kodlayıcının bit hızı en sık bu aralıkla artırılır.
const HIZ_ARTIR: Duration = Duration::from_secs(2);

/// İzleyici bu kadar süre yoksa yakalama kapatılır; gelince yeniden açılır (ilk kare hemen gelir).
const BOSTA_KAPAT: Duration = Duration::from_secs(2);
/// İzleyici yokken döngü aralığı (yeni izleyici en çok bu kadar bekler)
const BOSTA_UYKU: Duration = Duration::from_millis(20);
/// Kodlayıcıya kare verildikten sonra çıktısı bu süre boyunca her 1 ms'de yoklanır (gecikme eklenmesin).
/// Bazı kodlayıcılar son kareyi yenisi gelene dek tutar: sınır, onlarda döngünün sık yoklamada kalmamasını sağlar.
const CIKTI_BEKLE: Duration = Duration::from_millis(25);
/// Çıktı beklenmezken döngü sıradaki kare zamanına kadar en çok bu kadarlık adımlarla uyur. Yakalanan kareler
/// havuzda bekler (3 tampon, en yenisi alınır): 240 Hz ekranda bile adım başına en çok bir kare gelir, taşmaz.
const ADIM: Duration = Duration::from_millis(4);

struct Parts {
    /// Paylaşılan pencere (yoksa tüm ekran)
    win: Option<(isize, u32)>,
    mon: Monitor,
    /// Seçilen ekran kartı (None: kodlayıcısı olan ilk kart)
    luid: Option<(u32, i32)>,
    gpu: Gpu,
    /// İzleyici yokken kapalı
    cap: Option<Capture>,
    conv: Converter,
    enc: HwEncoder,
}

fn hedef(win: bool, w: u32, h: u32, max_h: u32) -> (u32, u32) {
    if win { window_size(w, h, max_h) } else { target_size(w, h, max_h) }
}

fn build(mon: &Monitor, win: Option<(isize, u32)>, luid: Option<(u32, i32)>, max_h: u32, fps: u32, kbps: u32) -> Result<Parts, String> {
    let gpu = Gpu::new(luid)?;
    let cap = Capture::new(&gpu, mon, win.map(|w| w.0))?;
    let (sw, sh) = cap.size();
    let (w, h) = hedef(win.is_some(), sw, sh, max_h);
    let conv = Converter::new(&gpu, sw, sh, w, h, fps, 6)?;
    // 120 FPS'yi (özellikle 4K'da) her kodlayıcı desteklemez: olmazsa 60 FPS ile başla.
    let enc = match HwEncoder::new(&gpu, Bicim::H264, w, h, fps, kbps) {
        Ok(e) => e,
        Err(e) if fps > 60 => HwEncoder::new(&gpu, Bicim::H264, w, h, 60, kbps).map_err(|_| e)?,
        Err(e) => return Err(e),
    };
    Ok(Parts { win, mon: mon.clone(), luid, gpu, cap: Some(cap), conv, enc })
}

const INTEL: u32 = 0x8086;

/// Kodlayıcıyı başka biçim, boyut ya da hızla yeniden kurar. Intel'de HEVC'ye geçerken ve HEVC'den ayrılırken ekran
/// kartı aygıtı da yenilenir: kodlayıcısı kapanınca oturumunu geri vermiyor, aynı aygıtta 8. açılış başarısız oluyor
/// (ölçüldü). Aygıt değişince yakalama da yeniden açılmalı (`cap` boşaltılır). Başarısız olursa `p` değişmez.
fn kodlayici_yenile(p: &mut Parts, bicim: Bicim, w: u32, h: u32, kbps: u32) -> Result<(), String> {
    let fps = p.enc.fps;
    if p.gpu.vendor != INTEL || bicim == Bicim::H264 && p.enc.bicim == Bicim::H264 {
        p.enc = HwEncoder::new(&p.gpu, bicim, w, h, fps, kbps)?;
        return Ok(());
    }
    let gpu = Gpu::new(p.luid)?;
    let conv = Converter::new(&gpu, p.conv.in_w, p.conv.in_h, w, h, fps, 6)?;
    let enc = HwEncoder::new(&gpu, bicim, w, h, fps, kbps)?;
    p.cap = None;
    p.enc = enc;
    p.conv = conv;
    p.gpu = gpu;
    Ok(())
}

/// HEVC kodlayıcı hata verirse: H.264'e dönülür ama HEVC bir süre sonra yeniden denenir (tek bir aksama yayının geri
/// kalanını H.264'te bırakmasın). Art arda hatalarda ara uzar.
struct HevcDurum {
    hata: u32,
    sonra: Option<Instant>,
    kapali: bool,
}

impl HevcDurum {
    fn olur(&self) -> bool {
        !self.kapali && self.sonra.is_none_or(|t| Instant::now() >= t)
    }
    fn bozuldu(&mut self) {
        self.hata += 1;
        self.kapali |= self.hata >= 6;
        self.sonra = Some(Instant::now() + Duration::from_secs(5 * 3u64.pow(self.hata.min(5) - 1)));
    }
}

/// Kodlayıcıya kare verildiği halde çıkmıyor mu? Bazı kodlayıcılar son kareyi yenisi gelene kadar içinde tutar;
/// yeni kare verilmiyorsa (ekran durağan, kuyruk dolu) bu bir arıza değildir.
#[derive(Default)]
struct Cikmayan {
    ilk: Option<Instant>,
    verilen: u32,
}

impl Cikmayan {
    fn takildi(&self, girdi_istiyor: bool) -> bool {
        self.ilk.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) && (self.verilen >= 10 || !girdi_istiyor)
    }
}

/// İzleyici geldi: yakalamayı yeniden aç.
fn yeniden_yakala(p: &mut Parts) -> Result<Capture, String> {
    let win = p.win.map(|w| w.0);
    Capture::new(&p.gpu, &p.mon, win).or_else(|e| {
        // Arada ekran ayarları değiştiyse ekranın kimliği yenilenmiştir.
        p.mon = monitors()?.into_iter().nth(p.mon.index).ok_or(e)?;
        Capture::new(&p.gpu, &p.mon, win)
    })
}

impl Pipeline {
    /// `kaynak` ekranını ya da penceresini en fazla `max_h` yükseklik ve `fps` kare hızında yayınlamaya başlar.
    pub fn start(out: Arc<StreamOut>, kaynak: Kaynak, max_h: u32, fps: u32, kbps: u32) -> Result<Pipeline, String> {
        let running = Arc::new(AtomicBool::new(true));
        let error = Arc::new(Mutex::new(None));
        let fps_now = Arc::new(AtomicU32::new(0));
        let (tx, rx) = mpsc::channel::<Result<PipeInfo, String>>();
        let kodlayici = Arc::new(Mutex::new((String::new(), Bicim::H264)));
        let (r, e, f, kd) = (running.clone(), error.clone(), fps_now.clone(), kodlayici.clone());
        let t = thread::Builder::new()
            .name("mokoko-ekran".into())
            .spawn(move || {
                init_thread();
                crate::oncelik::yayin();
                let bul = || match kaynak {
                    Kaynak::Ekran(n) => {
                        let m = monitors()?.into_iter().nth(n).ok_or("Ekran bulunamadı")?;
                        Ok((m, None))
                    }
                    // Listede olmayan (kapanmış, sahibi değişmiş, bizim olan) pencere paylaşılmaz.
                    Kaynak::Pencere { hwnd, pid } => {
                        let p = pencere::pencereler()?.into_iter().find(|p| p.hwnd == hwnd && p.pid == pid).ok_or("Pencere bulunamadı; listeyi yenile")?;
                        if p.simge {
                            return Err("Pencere simge durumunda; önce onu aç".to_string());
                        }
                        Ok((p.monitor, Some((hwnd, pid))))
                    }
                };
                let (mon, win) = match bul() {
                    Ok(m) => m,
                    Err(x) => {
                        let _ = tx.send(Err(x));
                        return;
                    }
                };
                let fps = fps.min(mon.refresh.max(30)).max(1);
                // Önce ekranın bağlı olduğu ekran kartı (kopyalama yok); kodlayıcısı yoksa diğer kartlar.
                let mut parts = build(&mon, win, Some(mon.adapter_luid), max_h, fps, kbps);
                if parts.is_err() {
                    let first_err = parts.as_ref().err().cloned().unwrap_or_default();
                    parts = build(&mon, win, None, max_h, fps, kbps).map_err(|_| first_err);
                }
                let mut p = match parts {
                    Ok(p) => p,
                    Err(x) => {
                        let _ = tx.send(Err(x));
                        return;
                    }
                };
                let info = PipeInfo {
                    width: p.enc.width,
                    height: p.enc.height,
                    fps: p.enc.fps,
                    encoder: p.enc.name.clone(),
                    adapter: p.gpu.adapter_name.clone(),
                };
                out.set_format(info.width as u16, info.height as u16, info.fps as u8);
                *kd.lock().unwrap() = (info.encoder.clone(), Bicim::H264);
                let _ = tx.send(Ok(info));
                if let Err(x) = run(&mut p, &out, &r, &f, &kd, max_h) {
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

fn run(p: &mut Parts, out: &StreamOut, running: &AtomicBool, fps_now: &AtomicU32, kodlayici: &Mutex<(String, Bicim)>, max_h: u32) -> Result<(), String> {
    let interval = Duration::from_micros(1_000_000 / p.enc.fps as u64);
    // Test: ekran durağan olsa da her kareyi kodla (kodlayıcının gerçek hızını ölçmek için).
    let force = cfg!(test) && std::env::var("MOKOKO_ZORLA").is_ok();
    let start = Instant::now();
    let mut next_due = start;
    let mut have_frame = false;
    let mut fresh = false;
    let mut pending_key = true;
    let mut last_encode = start;
    let mut count = 0u32;
    let mut count_at = start;
    let mut last_rebuild = start;
    // Boyutu değişen pencerenin son karesi ve bu boyutun ilk görüldüğü an
    let mut bekleyen: Option<(Frame, Instant)> = None;
    let mut pencere_bak = start;
    let mut son_izleyici = start;
    let mut hevc = HevcDurum { hata: 0, sonra: None, kapali: std::env::var("MOKOKO_HEVC").is_ok_and(|v| v == "0") };
    let mut cikmayan = Cikmayan::default();
    let mut cikti_bekleniyor = false;
    let mut hiz_degisti = start;
    while running.load(Ordering::Relaxed) {
        let mut hata = None;
        match p.enc.poll() {
            Ok(v) => {
                for f in v {
                    cikmayan = Cikmayan::default();
                    cikti_bekleniyor = false;
                    out.push(f);
                }
            }
            Err(e) => hata = Some(e),
        }
        let want = out.target_kbps();

        // Biçim: 1080p ve altı H.264, üstü HEVC (izleyenlerin hepsi çözebiliyorsa). HEVC kodlayıcı hata verir ya da kare çıkarmazsa H.264'e dön.
        let takildi = cikmayan.takildi(p.enc.wants_input());
        let hevc_hata = p.enc.bicim == Bicim::Hevc && (hata.is_some() || takildi);
        if hevc_hata {
            hevc.bozuldu();
        } else if let Some(e) = hata {
            return Err(e);
        } else if takildi {
            let (w, h) = (p.enc.width, p.enc.height);
            kodlayici_yenile(p, Bicim::H264, w, h, want)?;
            cikmayan = Cikmayan::default();
            have_frame &= p.cap.is_some();
            pending_key = true;
        }
        if out.izleniyor() || hevc_hata {
            let istenen = if hevc.olur() { out.bicim() } else { Bicim::H264 };
            if istenen != p.enc.bicim {
                let (w, h) = (p.enc.width, p.enc.height);
                match kodlayici_yenile(p, istenen, w, h, want) {
                    Ok(()) => {
                        *kodlayici.lock().unwrap() = (p.enc.name.clone(), istenen);
                        out.set_bicim(istenen);
                        pending_key = true;
                        cikmayan = Cikmayan::default();
                        if p.cap.is_none() {
                            have_frame = false;
                            bekleyen = None;
                        }
                    }
                    Err(_) if istenen == Bicim::Hevc => hevc.bozuldu(), // bu kart (şu an) HEVC kodlayamıyor
                    Err(e) => return Err(e),
                }
            }
        }
        if p.enc.fixed_rate {
            // Bit hızı ancak kodlayıcıyı yeniden kurarak değişiyor: büyük farkta ve en fazla 3 sn'de bir.
            let have = p.enc.bitrate();
            let far = want * 10 < have * 8 || want * 10 > have * 13;
            if far && last_rebuild.elapsed() > Duration::from_secs(3) {
                let (b, w, h) = (p.enc.bicim, p.enc.width, p.enc.height);
                match kodlayici_yenile(p, b, w, h, want) {
                    Ok(()) => {
                        have_frame &= p.cap.is_some();
                        pending_key = true;
                        cikmayan = Cikmayan::default();
                    }
                    Err(e) if b == Bicim::H264 => return Err(e),
                    Err(_) => {} // eski kodlayıcı eski hızla sürüyor
                }
                last_rebuild = Instant::now();
            }
        } else if want < p.enc.bitrate() || hiz_degisti.elapsed() > HIZ_ARTIR {
            // Kodlayıcı (Intel'de ölçüldü) her hız değişiminde tam kare üretiyor: düşüş hemen, artışlar seyrek.
            let once = p.enc.bitrate();
            p.enc.set_bitrate(want);
            if p.enc.bitrate() != once {
                hiz_degisti = Instant::now();
            }
        }
        if out.take_key_request() {
            pending_key = true;
        }

        if let Some((hwnd, pid)) = p.win {
            if pencere_bak.elapsed() > Duration::from_millis(250) {
                pencere_bak = Instant::now();
                if !pencere::acik(hwnd, pid) {
                    return Err("Paylaşılan pencere kapandı".into());
                }
            }
        }

        // İzleyici yoksa ekranı boşuna yakalama.
        if out.izleniyor() || force {
            son_izleyici = Instant::now();
            if p.cap.is_none() {
                match yeniden_yakala(p) {
                    Ok(c) => p.cap = Some(c),
                    // Pencere duruyor ama şu an yakalanamıyor (ör. simge durumunda): yayını bitirme, sonra dene.
                    Err(_) if p.win.is_some_and(|(h, pid)| pencere::acik(h, pid)) => {
                        thread::sleep(Duration::from_millis(300));
                        continue;
                    }
                    Err(e) => return Err(e),
                }
                have_frame = false; // eski görüntü gönderilmesin
                pending_key = true;
            }
        } else if p.cap.is_some() && son_izleyici.elapsed() > BOSTA_KAPAT {
            p.cap = None;
            bekleyen = None;
        }
        let Some(cap) = p.cap.as_mut() else {
            fps_now.store(0, Ordering::Relaxed);
            count = 0;
            thread::sleep(BOSTA_UYKU);
            continue;
        };

        // En yeni ekran karesini al (yalnızca ekran değiştiyse gelir).
        let mut kare = cap.latest();
        if p.win.is_some() {
            if let Some(f) = kare.take() {
                if (f.width, f.height) == (p.conv.in_w, p.conv.in_h) {
                    bekleyen = None;
                    kare = Some(f);
                } else {
                    let t = match &bekleyen {
                        Some((b, t)) if (b.width, b.height) == (f.width, f.height) => *t,
                        _ => Instant::now(),
                    };
                    bekleyen = Some((f, t));
                }
            }
            if bekleyen.as_ref().is_some_and(|(_, t)| t.elapsed() >= PENCERE_DURULMA) {
                kare = bekleyen.take().map(|(f, _)| f);
            }
        }
        if let Some(f) = kare {
            if f.width != p.conv.in_w || f.height != p.conv.in_h {
                // Ekran çözünürlüğü ya da pencere boyutu değişti: dönüştürücüyü (gerekirse kodlayıcıyı da) yeniden kur.
                let (w, h) = hedef(p.win.is_some(), f.width, f.height, max_h);
                p.conv = Converter::new(&p.gpu, f.width, f.height, w, h, p.enc.fps, 6)?;
                pending_key = true;
                if (w, h) != (p.enc.width, p.enc.height) {
                    let (b, kbps) = (p.enc.bicim, p.enc.bitrate());
                    if let Err(e) = kodlayici_yenile(p, b, w, h, kbps) {
                        if b == Bicim::H264 {
                            return Err(e);
                        }
                        hevc.bozuldu();
                        kodlayici_yenile(p, Bicim::H264, w, h, kbps)?;
                        *kodlayici.lock().unwrap() = (p.enc.name.clone(), Bicim::H264);
                        out.set_bicim(Bicim::H264);
                    }
                    cikmayan = Cikmayan::default();
                    out.set_format(w as u16, h as u16, p.enc.fps as u8);
                    if p.cap.is_none() {
                        have_frame = false; // aygıt yenilendi: kare yeni yakalamadan gelecek
                        continue;
                    }
                }
            }
            p.conv.load(&f.texture);
            have_frame = true;
            fresh = true;
        }

        let now = Instant::now();
        if now >= next_due {
            let watchers = out.izleniyor();
            // Ekran durağansa saniyede bir tazele (yeni izleyici, kayıp kurtarma için anahtar kare de olabilir).
            let refresh = now - last_encode > Duration::from_secs(1);
            // Gönderme kuyruğu doluysa bu kareyi atla (kodlanmış veriyi atmaktan iyidir: zincir kırılmaz).
            let room = out.queue_ms() < ENCODE_HOLD_MS;
            if watchers && have_frame && room && p.enc.wants_input() && (fresh || pending_key || refresh || force) {
                let tex = p.conv.convert()?;
                if let Err(e) = p.enc.encode(&tex, (now - start).as_millis() as u64, pending_key) {
                    if p.enc.bicim == Bicim::H264 {
                        return Err(e);
                    }
                    hevc.bozuldu(); // sıradaki turda H.264'e geçilir
                    continue;
                }
                cikmayan.ilk.get_or_insert(now);
                cikmayan.verilen += 1;
                cikti_bekleniyor = true;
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
        // Her 1 ms'de uyanmak (saniyede 1000 kez) durağan ekranda bile işlemciyi meşgul ederdi: kodlanan karenin
        // çıktısı beklenirken sık, yoksa sıradaki kare zamanına kadar kısa adımlarla uyunur (son adım tam o ana denk gelir).
        let uyku = if cikti_bekleniyor && now - last_encode < CIKTI_BEKLE {
            Duration::from_millis(1)
        } else {
            next_due.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), ADIM)
        };
        thread::sleep(uyku);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, Config, Engine, Security, Session, VirtualIo};
    use crate::video::{EncodedFrame, StreamInfo, VideoHub};
    use std::net::SocketAddr;

    /// Gerçek bir pencereyi (bu testin açtığı renkli pencere) yayınlar: boyutu değişir, kapanır.
    /// Boyut değişince yeni biçim duyurulmalı, kapanınca yayın hatayla bitmeli.
    #[test]
    #[ignore]
    fn gercek_pencere() {
        gercek_pencere_dene(false);
        gercek_pencere_dene(true);
    }

    fn gercek_pencere_dene(hevc: bool) {
        let mk = |targets: Vec<SocketAddr>| {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
                ..Config::default()
            };
            (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
        };
        let (a, pa) = mk(vec![]);
        let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
        let (ha, hb) = (VideoHub::start(a.net()), VideoHub::start(b.net()));
        // 3 sn sonra büyür, 6 sn sonra küçülür, 9 sn sonra kapanır. Boyut değişiminden sonra içerik DEĞİŞMEZ
        // (durağan pencerede de yeni boyut gitmeli).
        let kod = r"Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = 'mokoko-pencere-testi'; $f.TopMost = $true;
            $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Location = '40,40'; $f.Size = '640,360'; $f.BackColor = 'Red'; $script:n = 0;
            $t = New-Object Windows.Forms.Timer; $t.Interval = 3000; $t.Add_Tick({ $script:n++; if ($script:n -eq 1) { $f.Size = '1000,700' } elseif ($script:n -eq 2) { $f.Size = '400,300' } else { $f.Close() } });
            $f.Add_Shown({ $t.Start() }); [Windows.Forms.Application]::Run($f)";
        let mut c = std::process::Command::new("powershell").args(["-NoProfile", "-Command", kod]).spawn().unwrap();
        let t = Instant::now();
        let p = loop {
            assert!(t.elapsed() < Duration::from_secs(15), "pencere açılmadı");
            if let Some(p) = pencere::pencereler().unwrap().into_iter().find(|p| p.baslik == "mokoko-pencere-testi") {
                break p;
            }
            thread::sleep(Duration::from_millis(50));
        };
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 6, width: 0, height: 0, fps: 60, kbps: 9000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        assert!(Pipeline::start(out.clone(), Kaynak::Pencere { hwnd: p.hwnd, pid: p.pid + 1 }, 1080, 60, 9000).is_err(), "sahibi farklı pencere paylaşıldı");
        let pipe = Pipeline::start(out.clone(), Kaynak::Pencere { hwnd: p.hwnd, pid: p.pid }, 1080, 60, 9000).unwrap();
        println!("{:?}", pipe.info);
        let n = Arc::new(AtomicU32::new(0));
        let k = n.clone();
        let _rx = hb.watch(a.my_id(), hevc, Box::new(move |_| {
            k.fetch_add(1, Ordering::Relaxed);
        }));
        let mut boyutlar = vec![];
        let t = Instant::now();
        while pipe.error.lock().unwrap().is_none() && t.elapsed() < Duration::from_secs(14) {
            let i = out.info();
            if boyutlar.last() != Some(&(i.width, i.height)) {
                println!("{:?}: {}x{}, {} kare", t.elapsed(), i.width, i.height, n.load(Ordering::Relaxed));
                boyutlar.push((i.width, i.height));
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = c.wait();
        println!("{:?}", pipe.kodlayici.lock().unwrap());
        // 1080p altı: izleyici HEVC çözse de H.264
        assert_eq!(pipe.kodlayici.lock().unwrap().1, Bicim::H264);
        println!("bitti {:?}: {:?}, {} kare", t.elapsed(), pipe.error.lock().unwrap(), n.load(Ordering::Relaxed));
        assert_eq!(boyutlar, [(640, 360), (1000, 700), (400, 300)]);
        assert_eq!(pipe.error.lock().unwrap().as_deref(), Some("Paylaşılan pencere kapandı"));
        assert!(n.load(Ordering::Relaxed) >= 3);
        thread::sleep(Duration::from_millis(300));
        assert!(hb.streams().iter().all(|(_, i)| i.width == 0 || i.ended), "izleyici yayının bittiğini öğrenmedi");
        hb.stop();
        ha.stop();
    }

    /// 1080p'den büyük yayında biçim izleyicilere göre: HEVC çözen tek izleyiciye HEVC; çözemeyen biri (ör. eski sürüm) gelince herkese
    /// H.264; o gidince yeniden HEVC; izleyici "çözemedim" derse H.264, "yine denerim" derse HEVC. Her geçiş anahtar kareyle başlamalı.
    #[test]
    #[ignore]
    fn hevc_izleyicilere_gore() {
        let mk = |targets: Vec<SocketAddr>| {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
                ..Config::default()
            };
            (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
        };
        let (a, pa) = mk(vec![]);
        let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
        let (c, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
        let (ha, hb, hc) = (VideoHub::start(a.net()), VideoHub::start(b.net()), VideoHub::start(c.net()));
        // Windows pencereyi ekran boyutuyla sınırlar; test 1080p ekranda da 2K pencere açabilsin diye sınır kaldırılır.
        let kod = r#"Add-Type -AssemblyName System.Windows.Forms; Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Buyuk : Form { [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  protected override void WndProc(ref Message m) { base.WndProc(ref m); if (m.Msg == 0x24) { Marshal.WriteInt32(m.LParam, 32, 4000); Marshal.WriteInt32(m.LParam, 36, 3000); } } }
'@
            $f = New-Object Buyuk; $f.Text = 'mokoko-hevc-testi'; $script:n = 0;
            $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Location = '40,40'; $f.Size = '800,600';
            $f.Add_Shown({ [void][Buyuk]::SetWindowPos($f.Handle, [IntPtr]::Zero, 0, 0, 2560, 1440, 0x14) });
            $t = New-Object Windows.Forms.Timer; $t.Interval = 50; $t.Add_Tick({ $script:n++; $f.BackColor = [Drawing.Color]::FromArgb($script:n * 5 % 255, 90, 60); if ($script:n -gt 600) { $f.Close() } });
            $f.Add_Shown({ $t.Start() }); [Windows.Forms.Application]::Run($f)"#;
        let betik = std::env::temp_dir().join("mokoko-hevc-testi.ps1"); // satırlı C# -Command ile bozulur
        std::fs::write(&betik, kod).unwrap();
        let mut ps = std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&betik).spawn().unwrap();
        let t = Instant::now();
        let p = loop {
            assert!(t.elapsed() < Duration::from_secs(15), "pencere açılmadı");
            if let Some(p) = pencere::pencereler().unwrap().into_iter().find(|p| p.baslik == "mokoko-hevc-testi") {
                break p;
            }
            thread::sleep(Duration::from_millis(50));
        };
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 7, width: 0, height: 0, fps: 30, kbps: 10000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        let pipe = Pipeline::start(out.clone(), Kaynak::Pencere { hwnd: p.hwnd, pid: p.pid }, 1440, 30, 10000).unwrap();
        // Gelen kareler: (an, HEVC mi, anahtar mı). HEVC karesi VPS (0x40) ile, H.264 karesi SPS (0x67/0x27) ile başlar.
        let izle = |h: &Arc<VideoHub>, hevc: bool| {
            let v = Arc::new(Mutex::new(Vec::<(Instant, bool, bool)>::new()));
            let k = v.clone();
            let mut son = false;
            let rx = h.watch(a.my_id(), hevc, Box::new(move |f: EncodedFrame| {
                if f.key {
                    let i = f.data.windows(3).position(|w| w == [0, 0, 1]).unwrap();
                    son = matches!(f.data[i + 3], 0x40 | 0x42 | 0x46);
                }
                k.lock().unwrap().push((Instant::now(), son, f.key));
            }));
            (rx, v)
        };
        let bekle = |ad: &str, hevc: bool, en_cok: f64| {
            let t = Instant::now();
            while (pipe.kodlayici.lock().unwrap().1 == Bicim::Hevc) != hevc {
                assert!(t.elapsed().as_secs_f64() < en_cok, "{ad}: biçim değişmedi");
                thread::sleep(Duration::from_millis(10));
            }
            println!("{ad}: {:?} sonra {:?}", t.elapsed(), pipe.kodlayici.lock().unwrap());
        };
        let (rb, vb) = izle(&hb, true);
        bekle("HEVC izleyici", true, 3.0);
        println!("boyut {}x{}", out.info().width, out.info().height);
        thread::sleep(Duration::from_secs(3));
        let (rc, vc) = izle(&hc, false);
        bekle("eski izleyici geldi", false, 2.0);
        thread::sleep(Duration::from_secs(3));
        rc.stop();
        bekle("eski izleyici gitti", true, 10.0);
        thread::sleep(Duration::from_secs(2));
        rb.set_hevc(false);
        bekle("çözemedim", false, 2.0);
        thread::sleep(Duration::from_secs(2));
        rb.set_hevc(true);
        bekle("yine denerim", true, 10.0);
        thread::sleep(Duration::from_secs(2));
        let vb = vb.lock().unwrap();
        let en_uzun = vb.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
        println!("{} kare, en uzun ara {en_uzun:?}, hata {:?}", vb.len(), pipe.error.lock().unwrap());
        assert!(vb.windows(2).all(|w| w[0].1 == w[1].1 || w[1].2), "biçim anahtar kare olmadan değişti");
        assert!(en_uzun < Duration::from_millis(1200) && vb.len() > 150);
        assert!(vc.lock().unwrap().iter().all(|x| !x.1), "eski izleyiciye HEVC gitti");
        pipe.stop();
        let _ = ps.kill();
        let _ = std::fs::remove_file(&betik);
        for h in [hc, hb, ha] {
            h.stop();
        }
    }

    /// İzleyici yokken yakalama kapanır; izleyici gelince durağan pencerenin güncel (arada değişmiş) görüntüsü
    /// hemen gitmeli. İzleyici gidip dönünce de aynısı olmalı.
    #[test]
    #[ignore]
    fn izleyici_gelince_baslar() {
        let mk = |targets: Vec<SocketAddr>| {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
                ..Config::default()
            };
            (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
        };
        let (a, pa) = mk(vec![]);
        let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
        let (ha, hb) = (VideoHub::start(a.net()), VideoHub::start(b.net()));
        // 5 sn sonra (kimse izlemezken) büyür, sonra hiç değişmez, 25 sn sonra kapanır.
        let kod = r"Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = 'mokoko-bosta-testi'; $f.TopMost = $true;
            $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.Location = '40,40'; $f.Size = '640,360'; $f.BackColor = 'Red'; $script:n = 0;
            $t = New-Object Windows.Forms.Timer; $t.Interval = 5000; $t.Add_Tick({ $script:n++; if ($script:n -eq 1) { $f.Size = '1000,700' } elseif ($script:n -eq 5) { $f.Close() } });
            $f.Add_Shown({ $t.Start() }); [Windows.Forms.Application]::Run($f)";
        let mut c = std::process::Command::new("powershell").args(["-NoProfile", "-Command", kod]).spawn().unwrap();
        let t = Instant::now();
        let p = loop {
            assert!(t.elapsed() < Duration::from_secs(15), "pencere açılmadı");
            if let Some(p) = pencere::pencereler().unwrap().into_iter().find(|p| p.baslik == "mokoko-bosta-testi") {
                break p;
            }
            thread::sleep(Duration::from_millis(50));
        };
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 9, width: 0, height: 0, fps: 60, kbps: 9000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        let pipe = Pipeline::start(out.clone(), Kaynak::Pencere { hwnd: p.hwnd, pid: p.pid }, 1080, 60, 9000).unwrap();
        thread::sleep(Duration::from_secs(7));
        for tur in 1..=2 {
            let ilk = Arc::new(Mutex::new(None));
            let (k, t) = (ilk.clone(), Instant::now());
            let rx = hb.watch(a.my_id(), false, Box::new(move |f: EncodedFrame| {
                k.lock().unwrap().get_or_insert((t.elapsed(), f.key));
            }));
            thread::sleep(Duration::from_millis(1500));
            let i = out.info();
            println!("{tur}. izleme: ilk kare {:?}, boyut {}x{}, hata {:?}", ilk.lock().unwrap(), i.width, i.height, pipe.error.lock().unwrap());
            let (s, key) = ilk.lock().unwrap().expect("görüntü gelmedi");
            assert!(key && s < Duration::from_millis(1400));
            assert_eq!((i.width, i.height), (1000, 700));
            rx.stop();
            thread::sleep(Duration::from_secs(4));
            assert_eq!(out.watchers(), 0);
        }
        let _ = c.kill();
        let _ = c.wait();
        pipe.stop();
        hb.stop();
        ha.stop();
    }

    /// Gerçek ekranı gerçek donanım kodlayıcıyla 3 saniye yayınlar, ikinci bir motor izler.
    /// Çıktı `%TEMP%\mokoko-yayin.h264` dosyasına yazılır. Ekran ve ekran kartı gerekir.
    #[test]
    #[ignore]
    fn gercek_ekran() {
        let mk = |targets: Vec<SocketAddr>| {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
                ..Config::default()
            };
            let e = Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets }, cfg, Arc::new(|_| {})).unwrap();
            (e, port)
        };
        let (a, pa) = mk(vec![]);
        let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
        let ha = VideoHub::start(a.net());
        let hb = VideoHub::start(b.net());
        thread::sleep(Duration::from_millis(800));
        println!("kodlayıcılar: {:?}", crate::video::encoder::list_encoders());
        let fps: u32 = std::env::var("MOKOKO_FPS").ok().and_then(|x| x.parse().ok()).unwrap_or(60);
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 5, width: 0, height: 0, fps: fps as u8, kbps: 14000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        let t = Instant::now();
        let pipe = Pipeline::start(out.clone(), Kaynak::Ekran(0), 1080, fps, 14000).unwrap();
        println!("başladı {:?}: {:?}", t.elapsed(), pipe.info);
        thread::sleep(Duration::from_millis(1200));
        let frames: Arc<Mutex<Vec<EncodedFrame>>> = Arc::new(Mutex::new(Vec::new()));
        let times: Arc<Mutex<Vec<Instant>>> = Arc::new(Mutex::new(Vec::new()));
        let (fr, tm) = (frames.clone(), times.clone());
        let w0 = Instant::now();
        let rx = hb.watch(a.my_id(), false, Box::new(move |f| {
            fr.lock().unwrap().push(f);
            tm.lock().unwrap().push(Instant::now());
        }));
        thread::sleep(Duration::from_secs(3));
        {
            let t = times.lock().unwrap();
            let first = t.first().map(|x| (*x - w0).as_millis());
            let last_sec = t.iter().filter(|x| w0.elapsed() - (**x - w0) < Duration::from_secs(1)).count();
            println!("ilk kare izlemeden {first:?} ms sonra; son 1 sn: {last_sec} kare; atlanan {}, hedef {} kbps; kodlayıcıdan çıkan toplam {}", rx.stats().dropped, out.target_kbps(), out.inner.st.lock().unwrap().next_frame);
        }
        println!("kodlanan fps (son sn): {}, hata: {:?}", pipe.fps_now.load(Ordering::Relaxed), pipe.error.lock().unwrap());
        println!("öncelik: {:?}", crate::oncelik::rapor());
        pipe.stop();
        let v = frames.lock().unwrap();
        let bytes: usize = v.iter().map(|f| f.data.len()).sum();
        println!(
            "alınan kare: {}, anahtar: {}, toplam {:.2} MB, ilk kare {} bayt",
            v.len(),
            v.iter().filter(|f| f.key).count(),
            bytes as f64 / 1e6,
            v.first().map_or(0, |f| f.data.len())
        );
        // İstenirse (MOKOKO_YAZ=1) tarayıcıdaki çözücü testi için kareleri yaz: [uzunluk u32][anahtar u8][zaman u32][veri]
        if std::env::var("MOKOKO_YAZ").is_ok() {
            let mut all = Vec::new();
            for f in v.iter() {
                all.extend_from_slice(&(f.data.len() as u32).to_be_bytes());
                all.push(f.key as u8);
                all.extend_from_slice(&f.ts_ms.to_be_bytes());
                all.extend_from_slice(&f.data);
            }
            let path = std::env::temp_dir().join("mokoko-yayin.bin");
            std::fs::write(&path, &all).unwrap();
            println!("yazıldı: {}", path.display());
        }
        assert!(!v.is_empty() && v[0].key);
        hb.stop();
        ha.stop();
    }
}
