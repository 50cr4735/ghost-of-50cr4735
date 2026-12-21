//! Wayland: ekran görüntüsü masaüstünün portalından (xdg-desktop-portal, D-Bus) istenir. Neyin paylaşılacağını
//! masaüstünün kendi penceresi sorar; görüntü PipeWire ile gelir. Genel kısayollar da aynı yoldan istenir.

use super::gst::{self, Boru, Kare};
use gio::glib::{self, variant::ObjectPath, MainContext, Variant, VariantDict};
use gio::{prelude::*, BusType, Cancellable, DBusCallFlags, DBusConnection, DBusConnectionFlags, DBusSignalFlags};
use std::cell::RefCell;
use std::os::fd::{AsRawFd, OwnedFd};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const AD: &str = "org.freedesktop.portal.Desktop";
const YOL: &str = "/org/freedesktop/portal/desktop";
const EKRAN: &str = "org.freedesktop.portal.ScreenCast";
/// Kullanıcının seçim yapması için süre
const SECIM: Duration = Duration::from_secs(180);

/// Oturum Wayland mı? (X11'de ekran doğrudan yakalanır.)
pub fn wayland() -> bool {
    match std::env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("wayland") => true,
        Ok("x11") => false,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
    }
}

fn anahtar() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!("gos{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

fn yol(s: &str) -> Result<ObjectPath, String> {
    ObjectPath::try_from(s.to_string()).map_err(|e| e.to_string())
}

fn baglanamadi(e: glib::Error) -> String {
    format!("Masaüstüne bağlanılamadı: {e}")
}

/// D-Bus parametreleri. (Rust demetinin `to_variant`ı içindeki `Variant`ları "v" türüyle sarardı.)
fn demet<const N: usize>(v: [Variant; N]) -> Variant {
    Variant::tuple_from_iter(v)
}

/// Portalla bir oturum
struct Oturum {
    bag: DBusConnection,
    oturum: String,
}

impl Oturum {
    /// `arayuz`de oturum açar.
    fn ac(arayuz: &str) -> Result<Oturum, String> {
        Self::baglantida(gio::bus_get_sync(BusType::Session, Cancellable::NONE).map_err(baglanamadi)?, arayuz)
    }

    /// Kendini tanıtmak isteyen arayüzler için (genel kısayollar): kimlik, bağlantının ilk çağrısında bildirilmelidir.
    /// Ortak bağlantıyı GTK da kullandığından ayrı bağlantı açılır. Eski portallarda bu çağrı yoktur, gerekmez de.
    fn ac_kimlikle(arayuz: &str, kimlik: &str) -> Result<Oturum, String> {
        let adres = gio::dbus_address_get_for_bus_sync(BusType::Session, Cancellable::NONE).map_err(baglanamadi)?;
        let tur = DBusConnectionFlags::AUTHENTICATION_CLIENT | DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
        let bag = DBusConnection::for_address_sync(&adres, tur, None, Cancellable::NONE).map_err(baglanamadi)?;
        let v = demet([kimlik.to_variant(), VariantDict::new(None).end()]);
        let _ = bag.call_sync(Some(AD), YOL, "org.freedesktop.host.portal.Registry", "Register", Some(&v), None, DBusCallFlags::NONE, 3000, Cancellable::NONE);
        Self::baglantida(bag, arayuz)
    }

    fn baglantida(bag: DBusConnection, arayuz: &str) -> Result<Oturum, String> {
        let mut o = Oturum { bag, oturum: String::new() };
        let y = o.istek(arayuz, "CreateSession", Duration::from_secs(10), |s| {
            s.insert("session_handle_token", anahtar());
            Ok(demet([s.end()]))
        })?;
        o.oturum = y.lookup::<String>("session_handle").ok().flatten().ok_or("Masaüstü oturum açmadı")?;
        Ok(o)
    }

    fn cagir(&self, arayuz: &str, yontem: &str, v: &Variant) -> Result<Variant, String> {
        self.bag
            .call_sync(Some(AD), YOL, arayuz, yontem, Some(v), None, DBusCallFlags::NONE, 10_000, Cancellable::NONE)
            .map_err(|e| format!("Masaüstünün ekran paylaşım hizmeti (xdg-desktop-portal) yanıt vermedi: {e}"))
    }

    /// Portalın bir özelliği (desteklenen türler gibi)
    fn ozellik(&self, arayuz: &str, ad: &str) -> u32 {
        let v = (arayuz, ad).to_variant();
        let y = self.bag.call_sync(Some(AD), YOL, "org.freedesktop.DBus.Properties", "Get", Some(&v), None, DBusCallFlags::NONE, 3000, Cancellable::NONE);
        y.ok().and_then(|v| v.child_value(0).as_variant()).and_then(|v| v.get::<u32>()).unwrap_or(0)
    }

    /// Yanıtı sonradan gelen bir istek yapar ve yanıtı bekler. `arg`, seçeneklere eklenecekleri yazıp parametreleri kurar.
    fn istek(&self, arayuz: &str, yontem: &str, bekle: Duration, arg: impl FnOnce(VariantDict) -> Result<Variant, String>) -> Result<VariantDict, String> {
        let ben = self.bag.unique_name().ok_or("Masaüstüne bağlanılamadı")?.trim_start_matches(':').replace('.', "_");
        let token = anahtar();
        let istek_yolu = format!("{YOL}/request/{ben}/{token}");
        let secenek = VariantDict::new(None);
        secenek.insert("handle_token", &token);
        let arg = arg(secenek)?;
        let dongu = MainContext::new();
        dongu
            .with_thread_default(|| {
                let yanit: Rc<RefCell<Option<Variant>>> = Rc::default();
                let y = yanit.clone();
                let _abone = self.bag.subscribe_to_signal(
                    Some(AD),
                    Some("org.freedesktop.portal.Request"),
                    Some("Response"),
                    Some(&istek_yolu),
                    None,
                    DBusSignalFlags::NONE,
                    move |s| *y.borrow_mut() = Some(s.parameters.clone()),
                );
                self.cagir(arayuz, yontem, &arg)?;
                let son = Instant::now() + bekle;
                while yanit.borrow().is_none() && Instant::now() < son {
                    if !dongu.iteration(false) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                let v = yanit.borrow_mut().take().ok_or("Masaüstü yanıt vermedi")?;
                match v.child_value(0).get::<u32>() {
                    Some(0) => Ok(VariantDict::new(Some(&v.child_value(1)))),
                    Some(1) => Err("Paylaşımdan vazgeçildi".to_string()),
                    _ => Err("Masaüstü ekran paylaşımına izin vermedi".to_string()),
                }
            })
            .map_err(|e| e.to_string())?
    }
}

impl Drop for Oturum {
    fn drop(&mut self) {
        if !self.oturum.is_empty() {
            let _ = self.bag.call_sync(
                Some(AD),
                &self.oturum,
                "org.freedesktop.portal.Session",
                "Close",
                None,
                None,
                DBusCallFlags::NONE,
                2000,
                Cancellable::NONE,
            );
        }
    }
}

// ───────────────────────────── Yakalama ─────────────────────────────

/// Kayıtta ve ekran görüntüsünde masaüstü her seferinde sormasın: izin, uygulama açık kaldıkça geçerlidir.
static IZIN: Mutex<Option<String>> = Mutex::new(None);

/// Eksik görünen kare, bu süre içinde daha iyisi gelmezse kullanılır (durağan ekranda başka kare gelmez).
const DUZELME: Duration = Duration::from_millis(600);

pub struct Yakalama {
    /// Masaüstünün akışına bağlantı ve kurulduğu an (izleyici yokken kapalı)
    hat: Option<(Boru, OwnedFd, Instant)>,
    dugum: u32,
    son: Option<Kare>,
    /// Eksik görünen kare ve beklemenin başladığı an
    yarim: Option<(Kare, Instant)>,
    oturum: Oturum,
}

impl Yakalama {
    /// Neyin yakalanacağını masaüstü sorar. `hatirla`: yalnızca ekran seçilir ve izin bir dahaki sefere hatırlanır.
    pub fn yeni(hatirla: bool) -> Result<Yakalama, String> {
        if !gst::var("pipewiresrc") {
            return Err("Wayland'da ekran paylaşımı için PipeWire'ın GStreamer eklentisi gerekir (paket adı: gstreamer1.0-pipewire)".into());
        }
        let o = Oturum::ac(EKRAN)?;
        let turler = o.ozellik(EKRAN, "AvailableSourceTypes");
        let imlecler = o.ozellik(EKRAN, "AvailableCursorModes");
        let surum = o.ozellik(EKRAN, "version");
        o.istek(EKRAN, "SelectSources", Duration::from_secs(10), |s| {
            // 1: ekran, 2: pencere
            s.insert("types", if hatirla { 1 } else { (turler & 3).max(1) });
            s.insert("multiple", false);
            if imlecler & 2 != 0 {
                s.insert("cursor_mode", 2u32); // imleç görüntünün içinde
            }
            if hatirla && surum >= 4 {
                s.insert("persist_mode", 1u32);
                if let Some(i) = IZIN.lock().unwrap().as_ref() {
                    s.insert("restore_token", i);
                }
            }
            Ok(demet([yol(&o.oturum)?.to_variant(), s.end()]))
        })?;
        let y = o.istek(EKRAN, "Start", SECIM, |s| Ok(demet([yol(&o.oturum)?.to_variant(), "".to_variant(), s.end()])))?;
        if hatirla {
            *IZIN.lock().unwrap() = y.lookup::<String>("restore_token").ok().flatten();
        }
        let akislar = y.lookup_value("streams", None).filter(|v| v.n_children() > 0).ok_or("Masaüstü görüntü akışı vermedi")?;
        let dugum = akislar.child_value(0).child_value(0).get::<u32>().ok_or("Masaüstü görüntü akışı vermedi")?;
        let mut y = Yakalama { hat: None, dugum, son: None, yarim: None, oturum: o };
        y.baglan()?;
        let basla = Instant::now();
        while !y.al()? {
            if basla.elapsed() > Duration::from_secs(8) {
                return Err("Masaüstünden görüntü gelmedi".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(y)
    }

    /// Masaüstünün akışına yeni bir bağlantı açar (izin yeniden sorulmaz).
    fn baglan(&mut self) -> Result<(), String> {
        let (v, liste) = self
            .oturum
            .bag
            .call_with_unix_fd_list_sync(
                Some(AD),
                YOL,
                EKRAN,
                "OpenPipeWireRemote",
                Some(&demet([yol(&self.oturum.oturum)?.to_variant(), VariantDict::new(None).end()])),
                None,
                DBusCallFlags::NONE,
                10_000,
                gio::UnixFDList::NONE,
                Cancellable::NONE,
            )
            .map_err(|e| format!("PipeWire bağlantısı alınamadı: {e}"))?;
        let sira = v.child_value(0).get::<glib::variant::Handle>().map_or(0, |h| h.0);
        let fd = liste.ok_or("PipeWire bağlantısı alınamadı")?.get(sira).map_err(|e| format!("PipeWire bağlantısı alınamadı: {e}"))?;
        let ayar = gst::ayarlar("pipewiresrc", &[("keepalive-time", "500".into()), ("always-copy", "true".into())]);
        let boru = Boru::kur(
            &format!(
                "pipewiresrc fd={} path={}{ayar} ! queue max-size-buffers=2 max-size-bytes=0 max-size-time=0 leaky=downstream \
                 ! videoconvert ! video/x-raw,format=BGRx ! appsink name=cikis max-buffers=1 drop=true sync=false",
                fd.as_raw_fd(),
                self.dugum
            ),
            &["cikis"],
        )?;
        // Masaüstünün kare zamanları pipewiresrc'ün saatiyle uyuşmayabiliyor: kaynak zamanı gelsin diye dakikalarca
        // bekliyor, görüntü ilk karede donuyordu.
        boru.saatsiz();
        boru.oynat()?;
        (self.hat, self.yarim) = (Some((boru, fd, Instant::now())), None);
        Ok(())
    }

    /// Yeni görüntü varsa alır. Görüntü değişmediyse `false`.
    pub fn al(&mut self) -> Result<bool, String> {
        let Some((boru, _, kuruldu)) = &self.hat else { return Ok(false) };
        let siyah = |k: &Kare| k.piksel().chunks_exact(4).all(|p| p[..3] == [0; 3]);
        let k = match boru.al_kare("cikis") {
            // wlroots'un portalı bağlanınca ilk kareyi bozuk işaretliyor (içeriği çoğunlukla doğru), ardından bazen
            // simsiyah bir kare gönderiyor.
            Some((k, bozuk)) if bozuk || (kuruldu.elapsed() < DUZELME && siyah(&k)) => {
                let basla = self.yarim.as_ref().map_or_else(Instant::now, |y| y.1);
                if self.yarim.is_none() || !siyah(&k) {
                    self.yarim = Some((k, basla));
                }
                return Ok(false);
            }
            Some((k, _)) => k,
            None => {
                if let Some(e) = boru.hata() {
                    return Err(format!("Masaüstü ekran paylaşımını kesti: {e}"));
                }
                match self.yarim.take_if(|y| y.1.elapsed() > DUZELME) {
                    Some((k, _)) => k,
                    None => return Ok(false),
                }
            }
        };
        self.yarim = None;
        if self.son.as_ref().is_some_and(|s| (s.en, s.boy) == (k.en, k.boy) && s.piksel() == k.piksel()) {
            return Ok(false);
        }
        self.son = Some(k);
        Ok(true)
    }

    /// Son görüntü
    pub fn kare(&self) -> Option<&Kare> {
        self.son.as_ref()
    }

    /// İzleyici yokken masaüstü boşuna kare üretmesin. Oturum açık kaldığından sürdürünce izin yeniden sorulmaz.
    /// (Akışı duraklatıp sürdürmek PipeWire 1.6'da görüntüyü geri getirmiyordu: bağlantı yeniden kurulur.)
    pub fn duraklat(&mut self, dur: bool) -> Result<(), String> {
        if dur {
            self.hat = None;
        } else if self.hat.is_none() {
            self.baglan()?;
        }
        Ok(())
    }
}

// ───────────────────────────── Genel kısayollar ─────────────────────────────

const KISAYOL: &str = "org.freedesktop.portal.GlobalShortcuts";

/// Wayland'da genel kısayolları dinler (KDE Plasma, GNOME 48+ ve Hyprland destekler). Asıl tuşu kullanıcı masaüstünün
/// ayarlarından değiştirebilir; bizimki yalnızca öneridir. `uygulama`: `<uygulama>.desktop` dosyası olan kimlik. `istenen`: (kimlik, açıklama, önerilen tuş).
pub struct Tuslar {
    oturum: Oturum,
    dongu: MainContext,
    basilan: Rc<RefCell<Vec<String>>>,
    _abone: gio::SignalSubscription,
}

impl Tuslar {
    pub fn yeni(uygulama: &str, istenen: &[(&str, String, String)]) -> Result<Tuslar, String> {
        let oturum = Oturum::ac_kimlikle(KISAYOL, uygulama)?;
        let liste: Vec<(String, VariantDict)> = istenen
            .iter()
            .map(|(kimlik, aciklama, tus)| {
                let d = VariantDict::new(None);
                d.insert("description", aciklama);
                d.insert("preferred_trigger", tus);
                (kimlik.to_string(), d)
            })
            .collect();
        oturum.istek(KISAYOL, "BindShortcuts", SECIM, |s| Ok(demet([yol(&oturum.oturum)?.to_variant(), liste.to_variant(), "".to_variant(), s.end()])))?;
        let dongu = MainContext::new();
        let basilan: Rc<RefCell<Vec<String>>> = Rc::default();
        let b = basilan.clone();
        let ben = oturum.oturum.clone();
        let abone = dongu
            .with_thread_default(|| {
                oturum.bag.subscribe_to_signal(Some(AD), Some(KISAYOL), Some("Activated"), Some(YOL), None, DBusSignalFlags::NONE, move |s| {
                    if s.parameters.child_value(0).str() == Some(&ben) {
                        if let Some(k) = s.parameters.child_value(1).str() {
                            b.borrow_mut().push(k.to_string());
                        }
                    }
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(Tuslar { oturum, dongu, basilan, _abone: abone })
    }

    /// Basılan kısayolun kimliği (en çok `bekle` süresince bekler)
    pub fn bekle(&self, bekle: Duration) -> Option<String> {
        let son = Instant::now() + bekle;
        loop {
            while self.dongu.iteration(false) {}
            if !self.basilan.borrow().is_empty() {
                return Some(self.basilan.borrow_mut().remove(0));
            }
            if Instant::now() >= son || self.oturum.bag.is_closed() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ekran paylaşım portalı ister (Wayland). İlk kare siyah olmamalı; izleyici yokken durdurulan yakalama sürdürülünce
    /// görüntü yeniden akmalı: `cargo test --release portal_yakalama -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn portal_yakalama() {
        fn ortalama(y: &Yakalama) -> usize {
            y.kare().map_or(0, |k| k.piksel().iter().step_by(4001).map(|&b| b as usize).sum::<usize>() / (k.piksel().len() / 4001).max(1))
        }
        fn say(y: &mut Yakalama, ad: &str, sn: f32) -> u32 {
            let (mut n, t) = (0, Instant::now());
            while t.elapsed().as_secs_f32() < sn {
                if y.al().unwrap() {
                    n += 1;
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            println!("{ad}: {sn} sn'de {n} yeni kare, son karenin ortalaması {}", ortalama(y));
            n
        }
        for i in 0..8 {
            let t = Instant::now();
            let y = Yakalama::yeni(true).unwrap();
            println!("{i}. açılış: {} ms, ilk karenin ortalaması {}", t.elapsed().as_millis(), ortalama(&y));
            assert!(ortalama(&y) > 0, "ilk kare siyah");
        }
        let mut y = Yakalama::yeni(true).unwrap();
        for tur in ["başta", "sürdürünce", "yeniden sürdürünce"] {
            if tur != "başta" {
                y.duraklat(true).unwrap();
                std::thread::sleep(Duration::from_millis(700));
                y.duraklat(false).unwrap();
            }
            // Deneme ekranı sürekli değişmeli
            assert!(say(&mut y, tur, 2.0) >= 15, "{tur} görüntü akmıyor");
        }
    }

    /// Genel kısayolları destekleyen bir portal ister; 10 sn içinde basılanları yazar:
    /// `cargo test --release portal_kisayol -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn portal_kisayol() {
        let t = Tuslar::yeni("com.mokoko.app", &[("goruntu", "Ekran görüntüsü".into(), "F12".into()), ("kayit", "Ekran kaydı".into(), "CTRL+F10".into())]).unwrap();
        let b = [t.bekle(Duration::from_secs(10)), t.bekle(Duration::from_secs(10))];
        println!("{b:?}");
        assert_eq!(b, [Some("goruntu".to_string()), Some("kayit".to_string())]);
    }
}
