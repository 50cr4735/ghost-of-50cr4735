//! Linux: izleme penceresinin görüntüsü. Kareler burada çözülür (`mokoko::video::cozucu`) ve GTK'nın çizim olayında
//! sayfanın altına doğrudan çizilir; saydam sayfa yalnızca denetimleri ve durum yazısını gösterir, o da yalnızca
//! görünürken çizilir. Kareleri WebKitGTK'nın WebCodecs'ine çözdürüp tuvale çizdirmek iki katından fazla işlemci
//! harcıyor, 1080p60'ta kare de atlıyordu (ölçüldü).

use crate::yayin::{Alici, Kuyruk};
use gtk::gio::{self, BusType, Cancellable, DBusCallFlags, DBusConnection};
use gtk::prelude::*;
use gtk::{cairo, glib};
use mokoko::video::cozucu::{cozulebilir, Cozucu};
use mokoko::video::gst::Kare;
use mokoko::video::{Bicim, Cozebilen, StreamInfo};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use tauri::WebviewWindow;
use webkit2gtk::{WebView, WebViewExt};

/// `ust`: sayfanın tamamı görüntünün üstünde çizilir.
pub const TAM: i32 = -1;
/// Pencere boyutu bu kadar süre değişmeyince kareler yeni boyutta çözülür; o zamana dek eski kare ölçeklenir.
const DURULMA: Duration = Duration::from_millis(120);
const SAHNE: &str = "gos-sahne";
/// Bu kadar süre kare gelmezse (yayın bitti, pencere gizli) ekranın kararmasına karışılmaz.
const KARARMA: Duration = Duration::from_secs(5);

pub struct Sahne {
    pencere: WebviewWindow,
    gorunum: glib::SendWeakRef<WebView>,
    /// Son görüntü
    son: Mutex<Option<Kare>>,
    /// Çizim istendi, henüz yapılmadı
    istendi: AtomicBool,
    /// Görüntünün alanı (ekran pikseli) ve son değiştiği an
    alan: Mutex<((u32, u32), Instant)>,
    /// Sayfanın görüntünün üstünde çizilecek bölümü: yukarıdan bu kadar nokta ya da `TAM`
    ust: AtomicI32,
    /// Sayfa durum yazısını gösteriyor: ilk kare gelince haber verilir
    bekliyor: AtomicBool,
    /// Son sorulduğundan beri gösterilen kare ve gelen bayt
    kare: AtomicU32,
    bayt: AtomicU64,
    cozum: Mutex<Cozum>,
}

/// Sayfanın saniyede bir sorduğu ölçümler (`yayin_bilgi`)
#[derive(Clone, Default, Serialize)]
pub struct Cozum {
    pub kare: u32,
    pub bayt: u64,
    /// "H.264", "HEVC" ya da "AV1" (henüz görüntü gelmediyse boş)
    pub bicim: &'static str,
    /// Ekran kartında çözülüyor
    pub kart: bool,
    /// Bu biçimi çözebilen çözücü yok: "h264", "hevc" ya da "av1"
    pub yok: Option<&'static str>,
}

impl Sahne {
    /// Pencerenin görüntüsünü çizmeye başlar (ana iş parçacığını bekler). Sayfa yeniden yüklenirse aynısı döner.
    pub fn kur(pencere: &WebviewWindow) -> Result<Arc<Sahne>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let p = pencere.clone();
        pencere
            .with_webview(move |w| {
                let g = w.inner();
                if let Some(s) = unsafe { g.data::<Arc<Sahne>>(SAHNE) } {
                    let s = unsafe { s.as_ref() }.clone();
                    s.ust.store(TAM, Relaxed);
                    s.bekliyor.store(true, Relaxed);
                    let _ = tx.send(s);
                    return;
                }
                g.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
                let s = Arc::new(Sahne {
                    pencere: p,
                    gorunum: g.downgrade().into(),
                    son: Mutex::new(None),
                    istendi: AtomicBool::new(false),
                    alan: Mutex::new(((0, 0), Instant::now())),
                    ust: AtomicI32::new(TAM),
                    bekliyor: AtomicBool::new(true),
                    kare: AtomicU32::new(0),
                    bayt: AtomicU64::new(0),
                    cozum: Mutex::new(Cozum::default()),
                });
                let c = s.clone();
                g.connect_draw(move |g, cr| {
                    c.ciz(g, cr);
                    glib::Propagation::Stop
                });
                unsafe { g.set_data(SAHNE, s.clone()) };
                g.queue_draw();
                let _ = tx.send(s);
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "İzleme penceresi hazırlanamadı".to_string())
    }

    /// Sayfanın görüntünün üstünde çizilecek bölümü değişti (bkz. `ust`).
    pub fn ust(self: &Arc<Self>, boy: i32) {
        if self.ust.swap(boy, Relaxed) != boy {
            self.bekliyor.store(boy == TAM, Relaxed);
            self.cizdir();
        }
    }

    pub fn olcum(&self) -> Cozum {
        let mut c = self.cozum.lock().unwrap().clone();
        c.kare = self.kare.swap(0, Relaxed);
        c.bayt = self.bayt.swap(0, Relaxed);
        c
    }

    /// Yeni görüntü (çözücünün iş parçacığından)
    fn goster(self: &Arc<Self>, k: Kare) {
        let eski = self.son.lock().unwrap().replace(k);
        drop(eski);
        self.kare.fetch_add(1, Relaxed);
        if self.bekliyor.swap(false, Relaxed) {
            let _ = self.pencere.eval("goruntuGeldi()");
        }
        self.cizdir();
    }

    fn cizdir(self: &Arc<Self>) {
        if !self.istendi.swap(true, Relaxed) {
            let s = self.clone();
            glib::idle_add_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(g) = s.gorunum.upgrade() {
                    g.queue_draw();
                }
                glib::ControlFlow::Break
            });
        }
    }

    fn ciz(&self, g: &WebView, cr: &cairo::Context) {
        self.istendi.store(false, Relaxed);
        let o = g.scale_factor().max(1) as f64;
        let (en, boy) = (g.allocated_width() as f64, g.allocated_height() as f64);
        let alan = ((en * o) as u32, (boy * o) as u32);
        {
            let mut a = self.alan.lock().unwrap();
            if a.0 != alan {
                *a = (alan, Instant::now());
            }
        }
        let _ = cr.save();
        cr.scale(1.0 / o, 1.0 / o);
        cr.set_operator(cairo::Operator::Source);
        cr.set_source_rgb(0.0, 0.0, 0.0);
        let (aen, aboy) = (alan.0 as f64, alan.1 as f64);
        match &*self.son.lock().unwrap() {
            Some(k) if k.piksel().len() >= k.en as usize * k.boy as usize * 4 => {
                // Kareler pencerenin boyutunda çözülür; pencere boyutlanırken eski boydaki kare ölçeklenir.
                let (ken, kboy) = (k.en as f64, k.boy as f64);
                let oran = (aen / ken).min(aboy / kboy);
                let oran = if (oran - 1.0).abs() < 0.01 { 1.0 } else { oran };
                let (x, y) = (((aen - ken * oran) / 2.0).round(), ((aboy - kboy * oran) / 2.0).round());
                // Kenarlarda boş kalan yer
                cr.set_fill_rule(cairo::FillRule::EvenOdd);
                cr.rectangle(0.0, 0.0, aen, aboy);
                cr.rectangle(x, y, ken * oran, kboy * oran);
                let _ = cr.fill();
                let yuzey = unsafe {
                    cairo::ImageSurface::create_for_data_unsafe(k.piksel().as_ptr() as *mut u8, cairo::Format::Rgb24, k.en as i32, k.boy as i32, k.en as i32 * 4)
                };
                if let Ok(yuzey) = yuzey {
                    cr.translate(x, y);
                    cr.scale(oran, oran);
                    if cr.set_source_surface(&yuzey, 0.0, 0.0).is_ok() {
                        cr.source().set_filter(cairo::Filter::Fast);
                        cr.rectangle(0.0, 0.0, ken, kboy);
                        let _ = cr.fill();
                    }
                    // Yüzey karenin belleğini gösteriyor: kare bırakılmadan önce bitmeli.
                    cr.set_source_rgb(0.0, 0.0, 0.0);
                    yuzey.finish();
                }
            }
            _ => {
                let _ = cr.paint();
            }
        }
        let _ = cr.restore();
        let ust = self.ust.load(Relaxed);
        if ust != 0 {
            let _ = cr.save();
            if ust > 0 {
                cr.rectangle(0.0, 0.0, en, ust as f64);
                cr.clip();
            }
            if cr.clip_extents().is_ok_and(|(x1, y1, x2, y2)| x2 > x1 && y2 > y1) {
                // Sayfa ayrı bir katmana çizilip görüntünün üstüne konur.
                cr.push_group();
                sayfayi_ciz(g, cr);
                if cr.pop_group_to_source().is_ok() {
                    cr.set_operator(cairo::Operator::Over);
                    let _ = cr.paint();
                }
            }
            let _ = cr.restore();
        }
    }
}

/// Sayfayı WebKitGTK'nın kendi çizim işleviyle çizer.
fn sayfayi_ciz(g: &WebView, cr: &cairo::Context) {
    use glib::translate::ToGlibPtr;
    unsafe {
        let w: *mut gtk::ffi::GtkWidget = g.upcast_ref::<gtk::Widget>().to_glib_none().0;
        let sinif = (*(w as *mut glib::gobject_ffi::GTypeInstance)).g_class as *mut gtk::ffi::GtkWidgetClass;
        if let Some(ciz) = (*sinif).draw {
            ciz(w, cr.to_raw_none());
        }
    }
}

/// Yayın izlenirken ekranın kararmasını önler (Windows'ta bunu video oynatan WebView2 yapar). Bırakılınca biter;
/// masaüstü bunu desteklemiyorsa bir şey yapmaz.
struct Uyanik(DBusConnection, u32);

impl Uyanik {
    fn cagir(bag: &DBusConnection, yontem: &str, v: glib::Variant) -> Option<glib::Variant> {
        const AD: &str = "org.freedesktop.ScreenSaver";
        bag.call_sync(Some(AD), "/org/freedesktop/ScreenSaver", AD, yontem, Some(&v), None, DBusCallFlags::NO_AUTO_START, 1000, Cancellable::NONE).ok()
    }
    fn al() -> Option<Uyanik> {
        let bag = gio::bus_get_sync(BusType::Session, Cancellable::NONE).ok()?;
        let neden = crate::metin(["Ekran paylaşımı izleniyor", "Watching a screen share", "Bildschirmfreigabe wird angesehen", "Просмотр показа экрана", "正在观看屏幕共享"]);
        let y = Self::cagir(&bag, "Inhibit", ("Ghost of 50cr4735", neden).to_variant())?;
        let no = y.try_child_value(0)?.get()?;
        Some(Uyanik(bag, no))
    }
}

impl Drop for Uyanik {
    fn drop(&mut self) {
        Self::cagir(&self.0, "UnInhibit", (self.1,).to_variant());
    }
}

/// Yayının karelerini çözüp `sahne`ye çizdirir; izleme bitince (kuyruk bırakılınca) kendiliğinden biter.
pub fn baslat(sahne: Arc<Sahne>, kuyruk: Weak<Kuyruk>, alici: Alici, bilgi: Option<StreamInfo>) {
    let _ = std::thread::Builder::new().name("gos-izleme".into()).spawn(move || calis(&sahne, &kuyruk, &alici, bilgi));
}

fn calis(sahne: &Arc<Sahne>, kuyruk: &Weak<Kuyruk>, alici: &Alici, bilgi: Option<StreamInfo>) {
    let s = sahne.clone();
    let goster: Arc<dyn Fn(Kare) + Send + Sync> = Arc::new(move |k| s.goster(k));
    let cekirdek = std::thread::available_parallelism().map_or(2, |n| n.get());
    // İşlemciyle çözerken: 1080p60'a kadar tek iş parçacığı (bekletmez), büyük yayında daha çok (her biri bir kare bekletir).
    let mut parcacik = bilgi.map_or(1, |i| {
        let oran = i.width as f64 * i.height as f64 * i.fps.max(30) as f64 / (1920.0 * 1080.0 * 60.0);
        if oran > 2.5 { 4 } else if oran > 1.2 { 2 } else { 1 }
    });
    let mut c: Option<Cozucu> = None;
    let mut hatalar: Vec<Instant> = Vec::new();
    let mut atlama: Option<Instant> = None;
    let mut son_kare: Option<Instant> = None;
    let mut _uyanik: Option<Uyanik> = None;
    while let Some(q) = kuyruk.upgrade() {
        let (kareler, anahtar) = q.al();
        if !kareler.is_empty() {
            if son_kare.replace(Instant::now()).is_none() {
                _uyanik = Uyanik::al();
            }
        } else if son_kare.is_some_and(|t| t.elapsed() > KARARMA) {
            (son_kare, _uyanik) = (None, None);
        }
        if anahtar {
            alici.anahtar();
        }
        let mut sorun = None;
        for f in kareler {
            sahne.bayt.fetch_add(f.data.len() as u64, Relaxed);
            if f.key {
                let b = Bicim::kareden(&f.data);
                if c.as_ref().is_none_or(|c| c.bicim != b) {
                    c = Cozucu::yeni(b, sahne.alan.lock().unwrap().0, parcacik.min(cekirdek), goster.clone());
                    let mut d = sahne.cozum.lock().unwrap();
                    (d.bicim, d.kart, d.yok) = match &c {
                        Some(c) => (b.ad(), c.kart, None),
                        None => ("", false, Some(b.kimlik())),
                    };
                    if c.is_none() {
                        // Yayıncı çözemediğimizi bilsin.
                        if let Alici::Ag(r) = alici {
                            r.set_cozer(Cozebilen { hevc: cozulebilir(Bicim::Hevc), av1: cozulebilir(Bicim::Av1) });
                        }
                    }
                }
            }
            let Some(d) = &mut c else { continue };
            if let Err(e) = d.ver(&f.data) {
                sorun = Some(e);
                break;
            }
        }
        let Some(d) = &mut c else { continue };
        let (alan, degisti) = *sahne.alan.lock().unwrap();
        if alan.0 > 0 && degisti.elapsed() >= DURULMA {
            d.boyutla(alan);
        }
        let (bekleyen, sure) = d.bekleyen();
        if let Some(neden) = sorun.or_else(|| d.hata()).or_else(|| (!d.cikti() && bekleyen >= 10 && sure > Duration::from_secs(2)).then(|| "görüntü çıkmıyor".into())) {
            if std::env::var_os("GOS_GST").is_some() {
                eprintln!("çözücü: {neden}");
            }
            // Hiç görüntü vermediyse ya da sık hata veriyorsa sıradaki çözücü denenir.
            hatalar.retain(|t| t.elapsed() < Duration::from_secs(30));
            hatalar.push(Instant::now());
            let d = c.take().unwrap();
            if !d.cikti() || hatalar.len() >= 3 {
                hatalar.clear();
                d.bozuk();
            }
            q.anahtar_bekle();
            alici.anahtar();
        } else if bekleyen >= 30 && sure > Duration::from_secs(1) && atlama.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            // Yetişemiyor: bekleyenler çözülürken yayıncıdan anahtar kare istenir, ona atlanır. İşlemciyle çözülüyorsa
            // iş parçacığı artırılır (çözücü anahtar karede yeniden kurulur).
            atlama = Some(Instant::now());
            q.anahtar_bekle();
            alici.anahtar();
            if !d.kart && parcacik < cekirdek.min(8) {
                parcacik *= 2;
                c = None;
            }
        }
    }
}
