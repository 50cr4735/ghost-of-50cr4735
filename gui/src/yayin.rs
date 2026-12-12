//! Ekran paylaşımı (yayın) komutları.
//!
//! Yayıncı: ekran → donanım H.264 ya da (izleyenlerin hepsi çözebiliyorsa) HEVC → yalnızca izleyenlere. İzleyici: her yayın ayrı bir pencerede
//! (`yayin-<kimlik>`) açılır; o pencere ekran kartı açık ayrı bir WebView2 ortamında çalışır ve
//! kareleri WebCodecs ile donanımda çözer. Kareler `yayin_kare` ile toplu çekilir.

use crate::{blocking, AppState};
use mokoko::engine::Engine;
use mokoko::video::loopback::{self, Loopback};
use mokoko::video::pencere::{self, Kaynak};
use mokoko::video::pipeline::Pipeline;
use mokoko::video::{gpu, EncodedFrame, StreamIn, StreamInfo, StreamOut, VideoHub, QUALITIES};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Kendi yayınımız
pub struct Yayin {
    out: Arc<StreamOut>,
    pipe: Pipeline,
    ses: Option<Loopback>,
    pencere: bool,
}

impl Yayin {
    pub fn stop(self, hub: Option<&VideoHub>) {
        if let Some(s) = &self.ses {
            s.stop();
        }
        self.pipe.stop();
        match hub {
            Some(h) => h.set_out(None),
            None => self.out.stop(),
        }
    }
}

/// İzlediğimiz bir yayının, izleme penceresinin henüz almadığı kareleri.
pub struct Kuyruk {
    q: Mutex<KuyrukIc>,
    cv: Condvar,
}

#[derive(Default)]
struct KuyrukIc {
    frames: VecDeque<EncodedFrame>,
    bytes: usize,
    /// Pencere geride kaldı, kareler atıldı: anahtar kareye kadar teslim yok
    need_key: bool,
    /// Yayıncıdan anahtar kare istenmeli
    key_req: bool,
}

const KUYRUK_EN_FAZLA: usize = 24 << 20;

pub struct Izleme {
    rx: Arc<StreamIn>,
    kuyruk: Arc<Kuyruk>,
}

#[derive(Default)]
pub struct YayinDurumu {
    pub hub: Option<Arc<VideoHub>>,
    pub benim: Option<Yayin>,
    pub izlemeler: HashMap<u64, Izleme>,
}

impl YayinDurumu {
    /// Görüşme başlarken
    pub fn baslat(&mut self, eng: &Engine) {
        self.bitir();
        self.hub = Some(VideoHub::start(eng.net()));
    }

    /// Görüşme biterken: kendi yayınımızı durdur, izlemeleri bırak.
    pub fn bitir(&mut self) {
        let hub = self.hub.take();
        if let Some(y) = self.benim.take() {
            y.stop(hub.as_deref());
        }
        for (_, i) in self.izlemeler.drain() {
            i.rx.stop();
        }
        if let Some(h) = hub {
            h.stop();
        }
    }
}

pub fn yayin_pencereleri_kapat(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("yayin-") {
            let _ = w.destroy();
        }
    }
}

#[derive(Serialize)]
pub struct Ekran {
    no: usize,
    ad: String,
    genislik: u32,
    yukseklik: u32,
    hz: u32,
}

#[derive(Serialize)]
pub struct Pencere {
    /// "pencere:işlem" (yayin_baslat'a aynen geri verilir)
    no: String,
    ad: String,
    program: String,
    /// Simge durumunda: paylaşılamaz
    simge: bool,
    /// Üzerinde durduğu ekranın özellikleri (kalite seçenekleri için)
    genislik: u32,
    yukseklik: u32,
    hz: u32,
}

#[derive(Serialize)]
pub struct Kalite {
    id: &'static str,
    ad: &'static str,
    yukseklik: u16,
    fps: u8,
    kbps: u32,
}

#[derive(Serialize)]
pub struct Ekranlar {
    ekranlar: Vec<Ekran>,
    pencereler: Vec<Pencere>,
    kaliteler: Vec<Kalite>,
    kodlayicilar: Vec<String>,
}

#[tauri::command]
pub async fn ekranlar() -> Result<Ekranlar, String> {
    blocking(|| {
        let ekranlar = gpu::monitors()?
            .into_iter()
            .map(|m| Ekran { no: m.index, ad: m.name, genislik: m.width, yukseklik: m.height, hz: m.refresh })
            .collect();
        let pencereler = pencere::pencereler()
            .unwrap_or_default()
            .into_iter()
            .map(|p| Pencere {
                no: format!("{}:{}", p.hwnd, p.pid),
                ad: p.baslik,
                program: p.program,
                simge: p.simge,
                genislik: p.monitor.width,
                yukseklik: p.monitor.height,
                hz: p.monitor.refresh,
            })
            .collect();
        let kaliteler = QUALITIES.iter().map(|q| Kalite { id: q.0, ad: q.1, yukseklik: q.2, fps: q.3, kbps: q.4 }).collect();
        let kodlayicilar = mokoko::video::encoder::list_encoders().into_iter().map(|e| e.0).collect();
        Ok(Ekranlar { ekranlar, pencereler, kaliteler, kodlayicilar })
    })
    .await
}

#[derive(Serialize)]
pub struct YayinBilgi {
    genislik: u32,
    yukseklik: u32,
    fps: u32,
    kodlayici: String,
    kart: String,
    /// Bilgisayar sesi istendi ama açılamadıysa nedeni
    ses_hatasi: Option<String>,
}

/// `pencere` verilirse ("pencere:işlem") yalnızca o pencere ve o programın sesi, yoksa tüm ekran paylaşılır.
#[tauri::command]
pub async fn yayin_baslat(app: AppHandle, ekran: usize, pencere: Option<String>, kalite: String, ses: bool) -> Result<YayinBilgi, String> {
    blocking(move || {
        let kaynak = match &pencere {
            None => Kaynak::Ekran(ekran),
            Some(p) => p
                .split_once(':')
                .and_then(|(h, i)| Some(Kaynak::Pencere { hwnd: h.parse().ok()?, pid: i.parse().ok()? }))
                .ok_or("Pencere bulunamadı; listeyi yenile")?,
        };
        let st = app.state::<AppState>();
        let (hub, eng, tor) = {
            let g = st.inner.lock().unwrap();
            let tor = g.tor.is_some();
            let y = st.yayin.lock().unwrap();
            if y.benim.is_some() {
                return Err("Zaten ekranını paylaşıyorsun".into());
            }
            match (y.hub.clone(), g.engine.clone()) {
                (Some(h), Some(e)) => (h, e, tor),
                _ => return Err("Görüşme yok".into()),
            }
        };
        let q = QUALITIES.iter().find(|q| q.0 == kalite).ok_or("Bilinmeyen kalite")?;
        let id = {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            (t.subsec_nanos() ^ (t.as_secs() as u32).rotate_left(16) ^ std::process::id()).max(1)
        };
        // Ghost odası (Tor): yol saniyede ~0,5–1,5 megabit taşır; görüntü 720p / 30 FPS / 1,5 Mbps ile sınırlı.
        let (yuk, fps, kbps) = if tor { (q.2.min(720), q.3.min(30), q.4.min(1500)) } else { (q.2, q.3, q.4) };
        let out = Arc::new(StreamOut::start(
            eng.net(),
            StreamInfo { id, width: 0, height: 0, fps, kbps, audio: false, ended: false },
        ));
        let pipe = match Pipeline::start(out.clone(), kaynak, yuk as u32, fps as u32, kbps) {
            Ok(p) => p,
            Err(e) => {
                out.stop();
                return Err(e);
            }
        };
        let mut ses_hatasi = None;
        let lb = if ses {
            let pid = match kaynak {
                Kaynak::Pencere { hwnd, .. } => pencere::ses_pid(hwnd).map(Some),
                Kaynak::Ekran(_) => Ok(None),
            };
            match pid.and_then(|p| Loopback::start(eng.net(), out.clone(), p, if tor { loopback::KBPS_TOR } else { loopback::KBPS })) {
                Ok(l) => {
                    out.set_audio(true);
                    Some(l)
                }
                Err(e) => {
                    ses_hatasi = Some(e);
                    None
                }
            }
        } else {
            None
        };
        let i = pipe.info.clone();
        let bilgi = YayinBilgi {
            genislik: i.width,
            yukseklik: i.height,
            fps: i.fps,
            kodlayici: i.encoder.clone(),
            kart: i.adapter.clone(),
            ses_hatasi,
        };
        let mut y = st.yayin.lock().unwrap();
        if y.hub.as_ref().is_none_or(|h| !Arc::ptr_eq(h, &hub)) {
            // Bu arada görüşme bitti.
            drop(y);
            Yayin { out, pipe, ses: lb, pencere: pencere.is_some() }.stop(None);
            return Err("Görüşme bitti".into());
        }
        hub.set_out(Some(out.clone()));
        y.benim = Some(Yayin { out, pipe, ses: lb, pencere: pencere.is_some() });
        Ok(bilgi)
    })
    .await
}

#[tauri::command]
pub async fn yayin_durdur(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let (y, hub) = {
            let mut g = st.yayin.lock().unwrap();
            (g.benim.take(), g.hub.clone())
        };
        if let Some(y) = y {
            y.stop(hub.as_deref());
        }
        Ok(())
    })
    .await
}

/// `durum` içinde: kendi yayınımız
#[derive(Serialize)]
pub struct Yayinim {
    genislik: u32,
    yukseklik: u32,
    fps: u32,
    fps_anlik: u32,
    kbps: u32,
    izleyici: usize,
    kodlayici: String,
    /// "H.264" ya da "HEVC"
    bicim: &'static str,
    ses: bool,
    ses_duzey: f32,
    /// Tüm ekran değil, tek pencere paylaşılıyor
    pencere: bool,
    hata: Option<String>,
}

/// `durum` içinde: başkasının yayını
#[derive(Serialize)]
pub struct BaskaYayin {
    id: String,
    ad: String,
    genislik: u16,
    yukseklik: u16,
    fps: u8,
    ses: bool,
    izliyorum: bool,
    /// Yayıncıyla doğrudan bağlı mıyız (değilsek görüntü gelmez)
    dogrudan: bool,
}

pub fn durum(st: &AppState) -> (Option<Yayinim>, Vec<BaskaYayin>) {
    let y = st.yayin.lock().unwrap();
    let benim = y.benim.as_ref().map(|b| {
        let info = b.out.info();
        let (kodlayici, bicim) = b.pipe.kodlayici.lock().unwrap().clone();
        Yayinim {
            genislik: info.width as u32,
            yukseklik: info.height as u32,
            fps: info.fps as u32,
            fps_anlik: b.pipe.fps_now.load(Ordering::Relaxed),
            kbps: b.out.target_kbps(),
            izleyici: b.out.watchers(),
            kodlayici,
            bicim: bicim.ad(),
            ses: b.ses.is_some(),
            ses_duzey: b.ses.as_ref().map_or(0.0, |s| f32::from_bits(s.level.load(Ordering::Relaxed))),
            pencere: b.pencere,
            hata: b.pipe.error.lock().unwrap().clone(),
        }
    });
    let digerleri = y
        .hub
        .as_ref()
        .map(|h| {
            let net = h.net();
            let mut v: Vec<BaskaYayin> = h
                .streams()
                .into_iter()
                .filter(|(_, i)| i.width > 0)
                .map(|(from, i)| BaskaYayin {
                    id: format!("{from:016x}"),
                    ad: net.peer_name(from).unwrap_or_else(|| crate::metin(["Biri", "Someone", "Jemand", "Кто-то"]).into()),
                    genislik: i.width,
                    yukseklik: i.height,
                    fps: i.fps,
                    ses: i.audio,
                    izliyorum: y.izlemeler.contains_key(&from),
                    dogrudan: net.is_direct(from),
                })
                .collect();
            v.sort_by(|a, b| a.ad.cmp(&b.ad));
            v
        })
        .unwrap_or_default();
    (benim, digerleri)
}

/// Arayüzde hemen görünmesi gereken yayın değişiklikleri (bkz. `durum_imzasi`)
pub fn imza(benim: &Option<Yayinim>, digerleri: &[BaskaYayin], h: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    if let Some(b) = benim {
        (b.genislik, b.yukseklik, b.izleyici, b.bicim, &b.hata, (b.ses_duzey * 12.0) as u8).hash(h);
    }
    for y in digerleri {
        (&y.id, &y.ad, y.genislik, y.yukseklik, y.fps, y.ses, y.izliyorum, y.dogrudan).hash(h);
    }
}

/// İzleme penceresini açar (açıksa öne getirir).
#[tauri::command]
pub async fn yayin_ac(app: AppHandle, id: String) -> Result<(), String> {
    let from = crate::parse_id(&id)?;
    let label = format!("yayin-{from:016x}");
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    let ad = {
        let st = app.state::<AppState>();
        let y = st.yayin.lock().unwrap();
        y.hub.as_ref().and_then(|h| h.net().peer_name(from)).unwrap_or_else(|| crate::metin(["Yayın", "Stream", "Übertragung", "Трансляция"]).into())
    };
    // Ana pencere ekran kartını kullanmaz (bellek/işlemci tasarrufu). İzleme penceresi ise donanım
    // çözücüsü için ekran kartı ister; farklı tarayıcı ayarları ayrı bir WebView2 veri klasörü gerektirir.
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("izleyici");
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("izle.html".into()))
        .title(format!(
            "{ad} — {} · Ghost of 50cr4735",
            crate::metin(["ekran paylaşımı", "screen share", "Bildschirmfreigabe", "показ экрана"])
        ))
        .inner_size(1280.0, 760.0)
        .min_inner_size(480.0, 300.0)
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .theme(Some(tauri::Theme::Dark))
        .data_directory(dir)
        .additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationHints,MediaRouter,AutofillServerCommunication \
             --disable-background-networking --disable-component-update --disable-sync --disable-extensions --no-pings \
             --disable-background-timer-throttling --disable-renderer-backgrounding",
        )
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize)]
pub struct IzlemeBilgi {
    ad: String,
    genislik: u16,
    yukseklik: u16,
    fps: u8,
    ses: bool,
}

fn from_label(app: &AppHandle, label: &str) -> Result<u64, String> {
    let _ = app;
    label.strip_prefix("yayin-").ok_or("Bu pencere bir yayın penceresi değil").and_then(|s| u64::from_str_radix(s, 16).map_err(|_| "Geçersiz kimlik"))
        .map_err(|e| e.to_string())
}

/// İzleme penceresi açılınca çağırır: yayını almaya başlar. `hevc`: bu pencere HEVC çözebiliyor.
#[tauri::command]
pub async fn yayin_izle(app: AppHandle, window: tauri::WebviewWindow, hevc: bool) -> Result<IzlemeBilgi, String> {
    let from = from_label(&app, window.label())?;
    blocking(move || {
        let st = app.state::<AppState>();
        let mut y = st.yayin.lock().unwrap();
        let hub = y.hub.clone().ok_or("Görüşme yok")?;
        if let Some(old) = y.izlemeler.remove(&from) {
            old.rx.stop();
        }
        let kuyruk = Arc::new(Kuyruk { q: Mutex::new(KuyrukIc { need_key: true, ..Default::default() }), cv: Condvar::new() });
        let k = kuyruk.clone();
        let rx = hub.watch(
            from,
            hevc,
            Box::new(move |f: EncodedFrame| {
                let mut q = k.q.lock().unwrap();
                if q.need_key {
                    if !f.key {
                        return;
                    }
                    q.need_key = false;
                }
                if q.bytes + f.data.len() > KUYRUK_EN_FAZLA {
                    // Pencere kareleri almıyor (donmuş/gizli): biriktirme, sonra anahtar kareden devam.
                    q.frames.clear();
                    q.bytes = 0;
                    q.need_key = true;
                    q.key_req = true;
                    return;
                }
                q.bytes += f.data.len();
                q.frames.push_back(f);
                drop(q);
                k.cv.notify_all();
            }),
        );
        y.izlemeler.insert(from, Izleme { rx, kuyruk });
        let info = hub.stream_of(from);
        Ok(IzlemeBilgi {
            ad: hub.net().peer_name(from).unwrap_or_else(|| crate::metin(["Yayın", "Stream", "Übertragung", "Трансляция"]).into()),
            genislik: info.as_ref().map_or(0, |i| i.width),
            yukseklik: info.as_ref().map_or(0, |i| i.height),
            fps: info.as_ref().map_or(0, |i| i.fps),
            ses: info.as_ref().is_some_and(|i| i.audio),
        })
    })
    .await
}

/// Bekleyen kareleri döner (yoksa 250 ms'ye kadar bekler).
/// Biçim: [durum u8: 0 yayında, 1 yayın yok/bitti, 2 görüşme bitti] sonra her kare için
/// [uzunluk u32][anahtar u8][zaman ms u32][veri].
#[tauri::command]
pub async fn yayin_kare(app: AppHandle, window: tauri::WebviewWindow) -> Result<tauri::ipc::Response, String> {
    let from = from_label(&app, window.label())?;
    blocking(move || {
        let st = app.state::<AppState>();
        let (kuyruk, rx, hub) = {
            let y = st.yayin.lock().unwrap();
            match (y.izlemeler.get(&from), &y.hub) {
                (Some(i), Some(h)) => (i.kuyruk.clone(), i.rx.clone(), h.clone()),
                _ => return Ok(tauri::ipc::Response::new(vec![2])),
            }
        };
        let (frames, key_req) = {
            let mut q = kuyruk.q.lock().unwrap();
            if q.frames.is_empty() {
                q = kuyruk.cv.wait_timeout(q, Duration::from_millis(250)).unwrap().0;
            }
            q.bytes = 0;
            let kr = std::mem::take(&mut q.key_req);
            (std::mem::take(&mut q.frames), kr)
        };
        if key_req {
            rx.request_key();
        }
        let live = hub.stream_of(from).is_some();
        let mut out = Vec::with_capacity(1 + frames.iter().map(|f| 9 + f.data.len()).sum::<usize>());
        // 3: yayın var ama yayıncıyla doğrudan bağlantı yok (görüntü başka üye üzerinden aktarılmaz)
        let durum = if !frames.is_empty() {
            0
        } else if !live {
            1
        } else if !hub.net().is_direct(from) {
            3
        } else {
            0
        };
        out.push(durum);
        for f in frames {
            out.extend_from_slice(&(f.data.len() as u32).to_be_bytes());
            out.push(f.key as u8);
            out.extend_from_slice(&f.ts_ms.to_be_bytes());
            out.extend_from_slice(&f.data);
        }
        Ok(tauri::ipc::Response::new(out))
    })
    .await
}

/// Çözücü hata verdi ya da geride kaldı: anahtar kareden yeniden başla.
#[tauri::command]
pub async fn yayin_anahtar(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    let from = from_label(&app, window.label())?;
    let st = app.state::<AppState>();
    let y = st.yayin.lock().unwrap();
    if let Some(i) = y.izlemeler.get(&from) {
        {
            let mut q = i.kuyruk.q.lock().unwrap();
            q.frames.clear();
            q.bytes = 0;
            q.need_key = true;
        }
        i.rx.request_key();
    }
    Ok(())
}

/// Bu bilgisayar HEVC'yi çözemedi (`var` = false: yayıncı H.264'e dönsün) ya da yeniden deneyebilir (true).
#[tauri::command]
pub async fn yayin_hevc(app: AppHandle, window: tauri::WebviewWindow, var: bool) -> Result<(), String> {
    let from = from_label(&app, window.label())?;
    let st = app.state::<AppState>();
    let rx = st.yayin.lock().unwrap().izlemeler.get(&from).map(|i| i.rx.clone());
    if let Some(r) = rx {
        r.set_hevc(var);
    }
    Ok(())
}

/// Yayının bilgisayar sesinin düzeyi (0..2).
#[tauri::command]
pub async fn yayin_ses(app: AppHandle, window: tauri::WebviewWindow, deger: f32) -> Result<(), String> {
    let from = from_label(&app, window.label())?;
    let st = app.state::<AppState>();
    let eng = st.inner.lock().unwrap().engine.clone();
    if let Some(e) = eng {
        e.set_stream_volume(from, deger.clamp(0.0, 2.0));
    }
    Ok(())
}

/// İzleme penceresi kapanınca: yayını almayı bırak.
pub fn birak(app: &AppHandle, label: &str) {
    let Ok(from) = from_label(app, label) else { return };
    let st = app.state::<AppState>();
    let i = st.yayin.lock().unwrap().izlemeler.remove(&from);
    if let Some(i) = i {
        // Durdurma ağ iş parçacığını bekler; arayüz iş parçacığını bekletme.
        std::thread::spawn(move || i.rx.stop());
    }
}
