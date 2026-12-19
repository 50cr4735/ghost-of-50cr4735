//! `anlik.rs`in Linux'a özgü bölümü: genel kısayollar, pencerenin yeri, klasörler.
//!
//! X11'de tuşlar doğrudan alınır (yalnızca GOS'a gelir). Wayland'da masaüstünün portalından istenir (KDE Plasma,
//! GNOME 48+, Hyprland); desteklemeyen masaüstünde kısayol yalnızca GOS'un bir penceresi öndeyken çalışır.

use super::{basildi, bilgi, durum, Tur, Tus, ISARET, KENAR, PENCERE};
use mokoko::video::gpu::Monitor;
use mokoko::video::{portal, x11};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;
use tauri::WebviewWindow;

type Istek = ([Option<Tus>; 2], mpsc::Sender<[bool; 2]>);

static ISTEK: OnceLock<Mutex<mpsc::Sender<Istek>>> = OnceLock::new();
/// Genel olarak alınamayan tuşlar (Wayland): GOS'un pencereleri bildirir
static PENCEREDEN: Mutex<[Option<Tus>; 2]> = Mutex::new([None, None]);
/// Wayland'da masaüstü genel kısayolları veriyor mu? (İlk görüşmede belli olur.)
static PORTAL_VAR: AtomicBool = AtomicBool::new(true);

pub fn baslat() -> bool {
    let (tx, rx) = mpsc::channel::<Istek>();
    let t = std::thread::Builder::new().name("gos-kisayol".into()).spawn(move || if portal::wayland() { wayland(rx) } else { x11(rx) });
    t.is_ok() && ISTEK.set(Mutex::new(tx)).is_ok()
}

/// Verilen tuşları alır (görüşme dışında hepsi `None`); hangileri alınabildi?
pub fn kaydet(tuslar: [Option<Tus>; 2]) -> [bool; 2] {
    let Some(i) = ISTEK.get() else { return [false; 2] };
    let (tx, rx) = mpsc::channel();
    if i.lock().unwrap().send((tuslar, tx)).is_err() {
        return [false; 2];
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or([false; 2])
}

fn x11(rx: mpsc::Receiver<Istek>) {
    let mut t = x11::Tuslar::yeni().ok();
    let mut acik = false;
    loop {
        // Alınmış tuş yokken (görüşme dışında) iş parçacığı uyur.
        let istek = if acik { rx.try_recv() } else { rx.recv().map_err(|_| mpsc::TryRecvError::Disconnected) };
        match istek {
            Ok((tuslar, yanit)) => {
                let v = match &mut t {
                    Some(t) => t.al(&tuslar.map(|t| t.map(|t| (t.vk, t.degistirici)))),
                    None => vec![false; 2],
                };
                acik = tuslar.iter().zip(&v).any(|(t, v)| t.is_some() && *v);
                let _ = yanit.send([v[0], v[1]]);
            }
            Err(mpsc::TryRecvError::Disconnected) => return,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if let (true, Some(t)) = (acik, &mut t) {
            if let Some(i) = t.bekle(150) {
                basildi(i + 1);
            }
        }
    }
}

const KIMLIK: [&str; 2] = ["goruntu", "kayit"];

fn wayland(rx: mpsc::Receiver<Istek>) {
    let mut t: Option<portal::Tuslar> = None;
    let mut son: Option<[Option<Tus>; 2]> = None;
    loop {
        let istek = if t.is_some() { rx.try_recv() } else { rx.recv().map_err(|_| mpsc::TryRecvError::Disconnected) };
        match istek {
            Ok((tuslar, yanit)) => {
                let _ = yanit.send([true; 2]); // masaüstü soru sorabilir: arayüz beklemesin
                if son != Some(tuslar) {
                    t = None; // önceki oturum kapanır
                    let istenen: Vec<_> = (0..2)
                        .filter_map(|i| Some((KIMLIK[i], super::ad(if i == 0 { Tur::Goruntu } else { Tur::Video }).to_string(), tetik(tuslar[i]?)?)))
                        .collect();
                    if !istenen.is_empty() {
                        if let Some(d) = durum() {
                            let kimlik = &d.app.config().identifier;
                            let _ = crate::otobaslat::kimlik_dosyasi(kimlik);
                            t = portal::Tuslar::yeni(kimlik, &istenen).ok();
                        }
                        if PORTAL_VAR.swap(t.is_some(), Ordering::Relaxed) && t.is_none() {
                            if let Some(d) = durum() {
                                bilgi(d, "Masaüstün genel kısayolları desteklemiyor: kısayollar yalnızca GOS'un bir penceresi öndeyken çalışır.".into());
                            }
                        }
                    }
                    *PENCEREDEN.lock().unwrap() = if t.is_some() { [None; 2] } else { tuslar };
                    son = Some(tuslar);
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => return,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if let Some(i) = t.as_ref().and_then(|t| t.bekle(Duration::from_millis(150))).and_then(|k| KIMLIK.iter().position(|x| *x == k)) {
            basildi(i + 1);
        }
    }
}

/// Portalın tuş yazımı: "CTRL+SHIFT+s", "F12"
fn tetik(t: Tus) -> Option<String> {
    let tus = match t.vk {
        0x30..=0x39 => (t.vk as u8 as char).to_string(),
        0x41..=0x5A => ((t.vk as u8 + 0x20) as char).to_string(),
        0x60..=0x69 => format!("KP_{}", t.vk - 0x60),
        0x70..=0x87 => format!("F{}", t.vk - 0x6F),
        0x13 => "Pause".into(),
        0x21 => "Page_Up".into(),
        0x22 => "Page_Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x2C => "Print".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x91 => "Scroll_Lock".into(),
        _ => return None,
    };
    let mut s = String::new();
    for (b, ad) in [(2, "CTRL+"), (1, "ALT+"), (4, "SHIFT+"), (8, "LOGO+")] {
        if t.degistirici & b != 0 {
            s += ad;
        }
    }
    Some(s + &tus)
}

/// GOS'un penceresinin bildirmesi gereken kısayollar
pub fn pencereden() -> [Option<Tus>; 2] {
    *PENCEREDEN.lock().unwrap()
}

/// Kısayollar GOS arka plandayken de çalışıyor mu?
pub fn genel() -> bool {
    !portal::wayland() || PORTAL_VAR.load(Ordering::Relaxed)
}

pub fn yerel_saat() -> [u32; 6] {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut y: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut y);
        [y.tm_year + 1900, y.tm_mon + 1, y.tm_mday, y.tm_hour, y.tm_min, y.tm_sec].map(|x| x as u32)
    }
}

/// Resimler ya da Videolar (masaüstünün dilindeki adıyla: `user-dirs.dirs`)
pub fn kullanici_klasoru(tur: Tur) -> Result<PathBuf, String> {
    let ev = PathBuf::from(std::env::var_os("HOME").ok_or("Ev klasörü bulunamadı")?);
    let (ad, yedek) = if tur == Tur::Video { ("XDG_VIDEOS_DIR", "Videos") } else { ("XDG_PICTURES_DIR", "Pictures") };
    let ayar = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| ev.join(".config"), PathBuf::from).join("user-dirs.dirs");
    let yol = std::fs::read_to_string(ayar).ok().and_then(|s| {
        let v = s.lines().find_map(|l| l.trim().strip_prefix(ad)?.strip_prefix('=').map(|v| v.trim_matches('"').to_string()))?;
        Some(v.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(&v), |a| ev.join(a)))
    });
    Ok(yol.filter(|y| y.is_absolute()).unwrap_or_else(|| ev.join(yedek)))
}

/// Ekranın kimliği: pencerenin hangi ekranda açılacağı
pub type Ekran = Option<Monitor>;

pub fn on_ekran() -> Ekran {
    if portal::wayland() { None } else { x11::on_ekran().ok() }
}

/// Kayıt işareti ekranda dururken kayda da girerdi (Linux'ta pencere görüntüden gizlenemez): kaydedilmeyen başka bir
/// ekran varsa oraya konur, yoksa işaret yerine GOS'ta bildirim gösterilir.
pub fn isaret_yeri(kaydedilen: &Monitor) -> Ekran {
    if portal::wayland() {
        return None;
    }
    x11::ekranlar().ok()?.into_iter().find(|m| m.index != kaydedilen.index)
}

/// Pencereyi ekranın köşesine koyup gösterir. Wayland'da yerini masaüstü seçer.
pub fn yerlestir_goster(w: &WebviewWindow, ekran: &Ekran, sag_alt: bool) {
    if let Some(m) = ekran {
        let t = w.available_monitors().ok().and_then(|v| v.into_iter().find(|t| (t.position().x, t.position().y) == (m.x, m.y)));
        // GTK, gösterilmemiş pencerenin boyutunu bilmez: istenen boyuttan hesaplanır.
        let olcek = t.as_ref().map_or(1.0, |t| t.scale_factor());
        let boyut = if sag_alt { PENCERE } else { ISARET };
        let (ben, bboy) = ((boyut.0 * olcek).ceil() as i32, (boyut.1 * olcek).ceil() as i32);
        // Çalışma alanı: masaüstünün panelini kapatmasın
        let alan = t.map(|t| *t.work_area()).filter(|a| a.size.width > 0 && a.size.height > 0);
        let (x, y, en, boy) = alan.map_or((m.x, m.y, m.width as i32, m.height as i32), |a| (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32));
        let yer = tauri::PhysicalPosition::new(x + en - ben - KENAR, if sag_alt { y + boy - bboy - KENAR } else { y + KENAR });
        let _ = w.set_position(yer);
        let _ = w.show();
        // Kimi pencere yöneticisi yeri gösterirken kendi seçer.
        let _ = w.set_position(yer);
    } else {
        let _ = w.show();
    }
}
