//! X11: ekranlar, pencereler, görüntü yakalama ve genel kısayollar. Her iş parçacığı kendi bağlantısını açar.

use super::gpu::Monitor;
use super::gst::Kare;
use super::pencere::{program_adi, Pencere};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr, CString};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use x11_dl::{xfixes::Xlib as Xfixes, xlib, xlib::Xlib, xrandr::Xrandr, xshm};

struct Kitaplik {
    x: Xlib,
    randr: Option<Xrandr>,
    fixes: Option<Xfixes>,
    shm: xshm::Xext,
}

fn kitaplik() -> Option<&'static Kitaplik> {
    static K: OnceLock<Option<Kitaplik>> = OnceLock::new();
    K.get_or_init(|| {
        let x = Xlib::open().ok()?;
        unsafe { (x.XInitThreads)() };
        Some(Kitaplik { x, randr: Xrandr::open().ok(), fixes: Xfixes::open().ok(), shm: xshm::Xext::open().ok()? })
    })
    .as_ref()
}

type HataIsleyici = unsafe extern "C" fn(*mut xlib::Display, *mut xlib::XErrorEvent) -> c_int;
/// Bizim bağlantılarımız ve her birindeki son hata kodu
static BAGLAR: Mutex<Vec<(usize, u8)>> = Mutex::new(Vec::new());
static ESKI: OnceLock<Option<HataIsleyici>> = OnceLock::new();

/// X11 hataları (ör. pencere tam o anda kapandı) varsayılan olarak programı kapatır. Bizim bağlantılarımızdakiler
/// yalnızca not edilir, diğerleri (GTK'nınkiler) önceki işleyiciye gider.
unsafe extern "C" fn hata_isle(d: *mut xlib::Display, e: *mut xlib::XErrorEvent) -> c_int {
    if let Some(b) = BAGLAR.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|b| b.0 == d as usize) {
        b.1 = (*e).error_code;
        return 0;
    }
    match ESKI.get() {
        Some(Some(f)) => f(d, e),
        _ => 0,
    }
}

/// X sunucusuna bağlantı
pub struct Bag {
    k: &'static Kitaplik,
    d: *mut xlib::Display,
    kok: c_ulong,
}

impl Bag {
    pub fn ac() -> Result<Bag, String> {
        let k = kitaplik().ok_or("X11 kitaplıkları bulunamadı")?;
        unsafe {
            let d = (k.x.XOpenDisplay)(null());
            if d.is_null() {
                return Err("Ekrana bağlanılamadı".into());
            }
            BAGLAR.lock().unwrap().push((d as usize, 0));
            ESKI.get_or_init(|| (k.x.XSetErrorHandler)(Some(hata_isle)));
            Ok(Bag { k, d, kok: (k.x.XDefaultRootWindow)(d) })
        }
    }

    /// Son çağrıdan beri olan hata (0: yok)
    fn hata(&self) -> u8 {
        unsafe { (self.k.x.XSync)(self.d, 0) };
        BAGLAR.lock().unwrap().iter_mut().find(|b| b.0 == self.d as usize).map_or(0, |b| std::mem::take(&mut b.1))
    }

    fn atom(&self, ad: &str) -> c_ulong {
        let ad = CString::new(ad).unwrap_or_default();
        unsafe { (self.k.x.XInternAtom)(self.d, ad.as_ptr(), 0) }
    }

    /// Pencere özelliğinin ham içeriği: 32 bitliklerde her öğe bir `long`dur.
    fn ozellik(&self, w: c_ulong, ad: &str) -> Option<(c_int, Vec<u8>)> {
        unsafe {
            let (mut tur, mut bicim, mut n, mut kalan, mut p) = (0, 0, 0, 0, null_mut());
            let r = (self.k.x.XGetWindowProperty)(self.d, w, self.atom(ad), 0, 1 << 16, 0, 0, &mut tur, &mut bicim, &mut n, &mut kalan, &mut p);
            if r != 0 || p.is_null() {
                return None;
            }
            let bayt = n as usize * if bicim == 32 { 8 } else { bicim as usize / 8 };
            let v = std::slice::from_raw_parts(p, bayt).to_vec();
            (self.k.x.XFree)(p as *mut _);
            (bicim > 0).then_some((bicim, v))
        }
    }
    fn sayilar(&self, w: c_ulong, ad: &str) -> Vec<c_ulong> {
        match self.ozellik(w, ad) {
            Some((32, v)) => v.chunks_exact(8).map(|b| c_ulong::from_ne_bytes(b.try_into().unwrap())).collect(),
            _ => Vec::new(),
        }
    }
    fn metin(&self, w: c_ulong, ad: &str) -> Option<String> {
        let (_, v) = self.ozellik(w, ad)?;
        Some(String::from_utf8_lossy(v.split(|b| *b == 0).next()?).trim().to_string()).filter(|s| !s.is_empty())
    }

    /// Pencerenin ekrandaki yeri (x, y, en, boy) ve görünür olup olmadığı; kapanmışsa `None`
    fn yer(&self, w: c_ulong) -> Option<(i32, i32, u32, u32, bool)> {
        unsafe {
            let mut a: xlib::XWindowAttributes = std::mem::zeroed();
            if (self.k.x.XGetWindowAttributes)(self.d, w, &mut a) == 0 {
                self.hata();
                return None;
            }
            let (mut x, mut y, mut c) = (0, 0, 0);
            (self.k.x.XTranslateCoordinates)(self.d, w, self.kok, 0, 0, &mut x, &mut y, &mut c);
            Some((x, y, a.width as u32, a.height as u32, a.map_state == xlib::IsViewable))
        }
    }

    pub fn ekranlar(&self) -> Vec<Monitor> {
        let mut v = Vec::new();
        unsafe {
            if let Some(r) = &self.k.randr {
                let mut n = 0;
                let l = (r.XRRGetMonitors)(self.d, self.kok, 1, &mut n);
                let kay = (r.XRRGetScreenResourcesCurrent)(self.d, self.kok);
                for m in if l.is_null() { &[] } else { std::slice::from_raw_parts(l, n.max(0) as usize) } {
                    let p = (self.k.x.XGetAtomName)(self.d, m.name);
                    let ad = if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
                    if !p.is_null() {
                        (self.k.x.XFree)(p as *mut _);
                    }
                    let hz = if kay.is_null() || m.noutput == 0 { None } else { tazeleme(r, self.d, kay, *m.outputs) };
                    v.push(Monitor {
                        index: 0,
                        name: ad,
                        x: m.x,
                        y: m.y,
                        width: m.width as u32,
                        height: m.height as u32,
                        refresh: hz.unwrap_or(60),
                        primary: m.primary != 0,
                    });
                }
                if !kay.is_null() {
                    (r.XRRFreeScreenResources)(kay);
                }
                if !l.is_null() {
                    (r.XRRFreeMonitors)(l);
                }
            }
            if v.is_empty() {
                let e = (self.k.x.XDefaultScreen)(self.d);
                let (w, h) = ((self.k.x.XDisplayWidth)(self.d, e), (self.k.x.XDisplayHeight)(self.d, e));
                v.push(Monitor { index: 0, name: String::new(), x: 0, y: 0, width: w as u32, height: h as u32, refresh: 60, primary: true });
            }
        }
        self.hata();
        v.sort_by_key(|m| (!m.primary, m.x, m.y));
        for (i, m) in v.iter_mut().enumerate() {
            m.index = i;
            let ad = if m.name.is_empty() { String::new() } else { format!(" ({})", m.name) };
            m.name = format!("Ekran {}{ad} — {}×{}", i + 1, m.width, m.height);
        }
        v
    }

    fn pid(&self, w: c_ulong) -> u32 {
        self.sayilar(w, "_NET_WM_PID").first().map_or(0, |p| *p as u32)
    }

    /// Öndeki pencerenin (yoksa farenin) bulunduğu ekran
    pub fn on_ekran(&self) -> Option<Monitor> {
        let v = self.ekranlar();
        let on = self.sayilar(self.kok, "_NET_ACTIVE_WINDOW").first().copied().filter(|w| *w != 0);
        let orta = on.and_then(|w| self.yer(w)).map(|(x, y, w, h, _)| (x + w as i32 / 2, y + h as i32 / 2));
        let (x, y) = orta.or_else(|| self.fare()).unwrap_or_default();
        v.iter().find(|m| m.icinde(x, y)).or(v.first()).cloned()
    }

    fn fare(&self) -> Option<(i32, i32)> {
        let (mut a, mut b, mut x, mut y, mut i, mut j, mut m) = (0, 0, 0, 0, 0, 0, 0);
        (unsafe { (self.k.x.XQueryPointer)(self.d, self.kok, &mut a, &mut b, &mut x, &mut y, &mut i, &mut j, &mut m) } != 0).then_some((x, y))
    }
}

impl Drop for Bag {
    fn drop(&mut self) {
        unsafe { (self.k.x.XCloseDisplay)(self.d) };
        BAGLAR.lock().unwrap().retain(|b| b.0 != self.d as usize);
    }
}

/// Çıkışın tazeleme hızı
unsafe fn tazeleme(r: &Xrandr, d: *mut xlib::Display, kay: *mut x11_dl::xrandr::XRRScreenResources, cikis: c_ulong) -> Option<u32> {
    let o = (r.XRRGetOutputInfo)(d, kay, cikis);
    if o.is_null() {
        return None;
    }
    let c = (r.XRRGetCrtcInfo)(d, kay, (*o).crtc);
    (r.XRRFreeOutputInfo)(o);
    if c.is_null() {
        return None;
    }
    let kip = (*c).mode;
    (r.XRRFreeCrtcInfo)(c);
    if (*kay).modes.is_null() {
        return None;
    }
    let kipler = std::slice::from_raw_parts((*kay).modes, (*kay).nmode.max(0) as usize);
    let m = kipler.iter().find(|m| m.id == kip)?;
    let toplam = m.hTotal as f64 * m.vTotal as f64;
    (toplam > 0.0 && m.dotClock > 0).then(|| (m.dotClock as f64 / toplam).round() as u32).filter(|h| (10..=500).contains(h))
}

pub fn ekranlar() -> Result<Vec<Monitor>, String> {
    Ok(Bag::ac()?.ekranlar())
}

pub fn pencereler() -> Result<Vec<Pencere>, String> {
    let b = Bag::ac()?;
    let ekranlar = b.ekranlar();
    let mut liste = b.sayilar(b.kok, "_NET_CLIENT_LIST_STACKING");
    if liste.is_empty() {
        liste = b.sayilar(b.kok, "_NET_CLIENT_LIST");
    }
    let gizli = b.atom("_NET_WM_STATE_HIDDEN");
    let degil = ["DESKTOP", "DOCK", "TOOLBAR", "MENU", "SPLASH", "NOTIFICATION"].map(|t| b.atom(&format!("_NET_WM_WINDOW_TYPE_{t}")));
    let mut v = Vec::new();
    for w in liste.into_iter().rev() {
        let pid = b.pid(w);
        if pid == std::process::id() || b.sayilar(w, "_NET_WM_WINDOW_TYPE").iter().any(|t| degil.contains(t)) {
            continue;
        }
        let Some(baslik) = b.metin(w, "_NET_WM_NAME").or_else(|| b.metin(w, "WM_NAME")) else { continue };
        let Some((x, y, en, boy, acik)) = b.yer(w) else { continue };
        let simge = !acik || b.sayilar(w, "_NET_WM_STATE").contains(&gizli);
        if !simge && (en < 64 || boy < 64) {
            continue;
        }
        let orta = (x + en as i32 / 2, y + boy as i32 / 2);
        let Some(monitor) = ekranlar.iter().find(|m| m.icinde(orta.0, orta.1)).or(ekranlar.first()).cloned() else { continue };
        v.push(Pencere { hwnd: w as isize, pid, baslik, program: program_adi(pid).unwrap_or_default(), simge, monitor });
    }
    b.hata();
    Ok(v)
}

pub fn pencere_pid(hwnd: isize) -> Option<u32> {
    Some(Bag::ac().ok()?.pid(hwnd as c_ulong)).filter(|p| *p != 0)
}

pub fn on_ekran() -> Result<Monitor, String> {
    Bag::ac()?.on_ekran().ok_or_else(|| "Ekran bulunamadı".into())
}

// ───────────────────────────── Yakalama ─────────────────────────────

/// Bir şey çizildiği bildirilmese de görüntüye bu aralıkla bakılır.
const YOKLA: Duration = Duration::from_millis(500);
/// Aynı anda bu kadar görüntü tutulur: sonuncusu, çekilmekte olan ve kodlayıcının henüz okumadıkları.
const RESIM_EN_COK: usize = 5;

/// X sunucusuyla paylaşılan bellek; onu kullanan son kare de bırakılınca sisteme döner.
struct Bellek(*mut c_void);

unsafe impl Send for Bellek {}
unsafe impl Sync for Bellek {}

impl Drop for Bellek {
    fn drop(&mut self) {
        unsafe { libc::shmdt(self.0) };
    }
}

/// Ekranın ya da pencerenin o anki görüntüsünün okunduğu yer
struct Resim {
    en: u32,
    boy: u32,
    r: *mut xlib::XImage,
    s: Box<xshm::XShmSegmentInfo>,
    bellek: Arc<Bellek>,
}

pub struct Yakalama {
    b: Bag,
    /// Yakalanan pencere; tüm ekransa kök pencere
    w: c_ulong,
    /// Pencerenin sahibi (tüm ekransa yok)
    sahip: Option<u32>,
    mon: Monitor,
    r: Vec<Resim>,
    son: Option<Kare>,
    /// Son görüntünün ekrandaki yeri, alındığı an ve içindeki imleç
    yer: (i32, i32),
    bakilan: Instant,
    imlec: Option<(i32, i32, c_ulong)>,
    hasar: Option<Hasar>,
}

// Bağlantıyı yalnızca yakalamanın sahibi olan iş parçacığı kullanır.
unsafe impl Send for Yakalama {}

impl Yakalama {
    /// `pencere`: X11 pencere numarası ve sahibi; yoksa `mon` ekranı.
    pub fn yeni(mon: &Monitor, pencere: Option<(isize, u32)>) -> Result<Yakalama, String> {
        let b = Bag::ac()?;
        if unsafe { (b.k.shm.XShmQueryExtension)(b.d) } == 0 {
            return Err("Bu ekrandan görüntü alınamıyor (uzak masaüstü?)".into());
        }
        let w = pencere.map_or(b.kok, |p| p.0 as c_ulong);
        if pencere.is_some() {
            // Pencerenin içeriği ayrı bir yere çizilsin: yoksa üstüne gelen başka pencereler de görüntüye girerdi.
            ayri_ciz(&b, w)?;
        }
        let hasar = Hasar::izle(&b, w);
        Ok(Yakalama { b, w, sahip: pencere.map(|p| p.1), mon: mon.clone(), r: Vec::new(), son: None, yer: (0, 0), bakilan: Instant::now(), imlec: None, hasar })
    }

    /// Pencere hâlâ açık ve aynı programa mı ait?
    pub fn acik(&self) -> bool {
        self.sahip.is_none_or(|pid| self.b.yer(self.w).is_some() && self.b.pid(self.w) == pid)
    }

    /// Bu boyutta, kullanılmayan bir yer (sırası); hepsi kullanılıyorsa `None`
    fn resim(&mut self, en: u32, boy: u32) -> Result<Option<usize>, String> {
        if self.r.iter().any(|r| (r.en, r.boy) != (en, boy)) {
            self.resimleri_birak();
        }
        if let Some(i) = self.r.iter().position(|r| Arc::strong_count(&r.bellek) == 1) {
            return Ok(Some(i));
        }
        if self.r.len() >= RESIM_EN_COK {
            return Ok(None);
        }
        let (k, d) = (self.b.k, self.b.d);
        unsafe {
            let mut a: xlib::XWindowAttributes = std::mem::zeroed();
            if (k.x.XGetWindowAttributes)(d, self.w, &mut a) == 0 {
                return Err("Paylaşılan pencere kapandı".into());
            }
            let mut s = Box::new(xshm::XShmSegmentInfo { shmseg: 0, shmid: -1, shmaddr: null_mut(), readOnly: 0 });
            let r = (k.shm.XShmCreateImage)(d, a.visual, a.depth as c_uint, xlib::ZPixmap, null_mut(), &mut *s, en, boy);
            if r.is_null() {
                return Err("Ekran görüntüsü için bellek ayrılamadı".into());
            }
            if (*r).bits_per_pixel != 32 || (*r).bytes_per_line != en as c_int * 4 || (*r).byte_order != xlib::LSBFirst {
                (k.x.XDestroyImage)(r);
                return Err("Ekranın renk derinliği desteklenmiyor (24 bit gerekir)".into());
            }
            s.shmid = libc::shmget(libc::IPC_PRIVATE, en as usize * 4 * boy as usize, libc::IPC_CREAT | 0o600);
            let adres = if s.shmid < 0 { -1isize as *mut c_void } else { libc::shmat(s.shmid, null(), 0) };
            if adres as isize == -1 {
                if s.shmid >= 0 {
                    libc::shmctl(s.shmid, libc::IPC_RMID, null_mut());
                }
                (k.x.XDestroyImage)(r);
                return Err("Ekran görüntüsü için bellek ayrılamadı".into());
            }
            s.shmaddr = adres as *mut c_char;
            (*r).data = s.shmaddr;
            (k.shm.XShmAttach)(d, &mut *s);
            let hata = self.b.hata();
            // İki taraf da bağlandı: program çökse bile bellek sistemde kalmasın.
            libc::shmctl(s.shmid, libc::IPC_RMID, null_mut());
            self.r.push(Resim { en, boy, r, s, bellek: Arc::new(Bellek(adres)) });
            if hata != 0 {
                self.resimleri_birak();
                return Err("Ekran görüntüsü belleği paylaşılamadı".into());
            }
        }
        Ok(Some(self.r.len() - 1))
    }

    fn resimleri_birak(&mut self) {
        for mut r in std::mem::take(&mut self.r) {
            unsafe {
                (self.b.k.shm.XShmDetach)(self.b.d, &mut *r.s);
                self.b.hata();
                (*r.r).data = null_mut(); // belleği biz ayırdık
                (self.b.k.x.XDestroyImage)(r.r);
            }
        }
    }

    /// Görüntü değiştiyse alır. Değişmediyse (ya da pencere o an görünmüyorsa) `false`.
    pub fn al(&mut self) -> Result<bool, String> {
        let im = Imlec::al(&self.b);
        let cizildi = self.hasar.as_mut().is_none_or(|h| h.var(&self.b));
        if let Some(s) = self.son.as_ref().filter(|_| !cizildi && self.bakilan.elapsed() < YOKLA) {
            if im.as_ref().and_then(|i| i.yeri(self.yer, (s.en, s.boy))) == self.imlec {
                return Ok(false);
            }
        }
        let m = &self.mon;
        let (x, y, en, boy, ox, oy) = match self.sahip {
            None => (m.x, m.y, m.width, m.height, m.x, m.y),
            Some(_) => match self.b.yer(self.w) {
                Some((ox, oy, en, boy, true)) if en > 0 && boy > 0 => (0, 0, en, boy, ox, oy),
                _ => return Ok(false),
            },
        };
        let Some(i) = self.resim(en, boy)? else { return Ok(false) };
        if let Some(h) = &mut self.hasar {
            h.sifirla(&self.b); // görüntü alınırken çizilenler yeniden bildirilsin
        }
        let r = &self.r[i];
        let oldu = unsafe { (self.b.k.shm.XShmGetImage)(self.b.d, self.w, r.r, x, y, !0) };
        if self.b.hata() != 0 || oldu == 0 {
            if let Some(h) = &mut self.hasar {
                h.var = true;
            }
            // Pencere tam o sırada küçüldü ya da kapandı; ya da ekran çözünürlüğü değişti.
            if self.sahip.is_none() {
                match self.b.ekranlar().into_iter().find(|e| e.index == self.mon.index) {
                    Some(e) if (e.x, e.y, e.width, e.height) != (x, y, en, boy) => self.mon = e,
                    _ => return Err("Ekran görüntüsü alınamadı".into()),
                }
            }
            return Ok(false);
        }
        let piksel = unsafe { std::slice::from_raw_parts_mut(r.bellek.0 as *mut u8, en as usize * boy as usize * 4) };
        let imlec = im.as_ref().and_then(|i| i.yeri((ox, oy), (en, boy)));
        if let (Some(i), Some((x, y, _))) = (&im, imlec) {
            i.ciz(piksel, x, y, en as i32, boy as i32);
        }
        let eski = self.son.as_ref().filter(|s| (s.en, s.boy) == (en, boy));
        let (ayni_boy, ayni) = (eski.is_some(), eski.is_some_and(|s| s.piksel() == &*piksel));
        // Çizim bildirilmediği hâlde görüntü değişmiş: bu ekran kartı sürücüsü bildirmiyor demektir, hep bakılsın.
        if ayni_boy && !ayni && !cizildi && imlec == self.imlec {
            if self.hasar.as_mut().is_some_and(|h| !h.var(&self.b) && h.kacti()) {
                self.hasar = None;
            }
        }
        (self.yer, self.imlec, self.bakilan) = ((ox, oy), imlec, Instant::now());
        if ayni {
            return Ok(false);
        }
        let r = &self.r[i];
        self.son = Some(unsafe { Kare::sar(r.bellek.0 as *const u8, piksel.len(), en, boy, Box::new(r.bellek.clone())) }?);
        Ok(true)
    }

    /// Son görüntü
    pub fn kare(&self) -> Option<&Kare> {
        self.son.as_ref()
    }

    /// Ekranın yeri ya da boyutu değiştiyse yenilenir (görüntü alınırken hata oluşmasa da kontrol edilmeli: ekran
    /// büyütülünce eski bölge hâlâ geçerlidir).
    pub fn ekrani_tazele(&mut self) {
        if self.sahip.is_none() {
            if let Some(m) = self.b.ekranlar().into_iter().find(|m| m.index == self.mon.index) {
                self.mon = m;
            }
        }
    }
}

impl Drop for Yakalama {
    fn drop(&mut self) {
        self.resimleri_birak();
    }
}

/// Pencereye (ya da ekrana) bir şey çizilince X sunucusu bildirir: durağan ekranda görüntü boşuna alınmaz. (XDamage)
struct Hasar {
    sifirla: HasarSifirla,
    no: c_ulong,
    olay: c_int,
    /// Son alınan görüntüden sonra çizim oldu
    var: bool,
    /// Bildirilmeyen değişiklik sayısı
    kacan: u32,
}

type HasarSifirla = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_ulong, c_ulong);

impl Hasar {
    fn izle(b: &Bag, w: c_ulong) -> Option<Hasar> {
        type Sor = unsafe extern "C" fn(*mut xlib::Display, *mut c_int, *mut c_int) -> c_int;
        type Kur = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_int) -> c_ulong;
        static K: OnceLock<Option<(libloading::Library, Sor, Kur, HasarSifirla)>> = OnceLock::new();
        let k = K.get_or_init(|| unsafe {
            let l = libloading::Library::new("libXdamage.so.1").ok()?;
            let s = *l.get::<Sor>(b"XDamageQueryExtension\0").ok()?;
            let k = *l.get::<Kur>(b"XDamageCreate\0").ok()?;
            let t = *l.get::<HasarSifirla>(b"XDamageSubtract\0").ok()?;
            Some((l, s, k, t))
        });
        let (_, sor, kur, sifirla) = k.as_ref()?;
        let (mut olay, mut hata) = (0, 0);
        if unsafe { sor(b.d, &mut olay, &mut hata) } == 0 {
            return None;
        }
        // 3: ilk çizimde bir kez bildir, `sifirla`ya kadar sus. Bağlantı kapanınca kendiliğinden silinir.
        let no = unsafe { kur(b.d, w, 3) };
        (b.hata() == 0).then_some(Hasar { sifirla: *sifirla, no, olay, var: true, kacan: 0 })
    }

    fn var(&mut self, b: &Bag) -> bool {
        unsafe {
            while (b.k.x.XPending)(b.d) > 0 {
                let mut e: xlib::XEvent = std::mem::zeroed();
                (b.k.x.XNextEvent)(b.d, &mut e);
                self.var |= e.get_type() == self.olay;
            }
        }
        self.var
    }

    fn sifirla(&mut self, b: &Bag) {
        if std::mem::take(&mut self.var) {
            unsafe { (self.sifirla)(b.d, self.no, 0, 0) };
        }
    }

    /// Bir değişiklik bildirilmedi. Artık güvenilmez mi?
    fn kacti(&mut self) -> bool {
        self.kacan += 1;
        self.kacan > 1
    }
}

/// Pencereyi (bağlantımız sürdükçe) kendi belleğine çizdirir: XComposite.
fn ayri_ciz(b: &Bag, w: c_ulong) -> Result<(), String> {
    type Yonlendir = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_int);
    type Sor = unsafe extern "C" fn(*mut xlib::Display, *mut c_int, *mut c_int) -> c_int;
    static K: OnceLock<Option<(libloading::Library, Sor, Yonlendir)>> = OnceLock::new();
    let k = K.get_or_init(|| unsafe {
        let l = libloading::Library::new("libXcomposite.so.1").ok()?;
        let s = *l.get::<Sor>(b"XCompositeQueryExtension\0").ok()?;
        let y = *l.get::<Yonlendir>(b"XCompositeRedirectWindow\0").ok()?;
        Some((l, s, y))
    });
    let yok = "Tek pencere paylaşılamıyor (XComposite yok); tüm ekranı paylaş";
    let (_, sor, yonlendir) = k.as_ref().ok_or(yok)?;
    unsafe {
        let (mut a, mut c) = (0, 0);
        if sor(b.d, &mut a, &mut c) == 0 {
            return Err(yok.into());
        }
        yonlendir(b.d, w, 0); // 0: otomatik (pencere ekranda da görünmeyi sürdürür)
    }
    if b.hata() != 0 {
        return Err("Pencere bulunamadı; listeyi yenile".into());
    }
    Ok(())
}

/// Fare imleci (yakalanan görüntüde yoktur, çizilir)
struct Imlec {
    k: &'static Kitaplik,
    i: *mut x11_dl::xfixes::XFixesCursorImage,
}

impl Imlec {
    fn al(b: &Bag) -> Option<Imlec> {
        let i = unsafe { (b.k.fixes.as_ref()?.XFixesGetCursorImage)(b.d) };
        (!i.is_null()).then_some(Imlec { k: b.k, i })
    }

    /// `kose`si ekranın orasında olan görüntüdeki yeri (sol üst) ve biçiminin numarası; görüntüye girmiyorsa `None`
    fn yeri(&self, kose: (i32, i32), (en, boy): (u32, u32)) -> Option<(i32, i32, c_ulong)> {
        let i = unsafe { &*self.i };
        let (x, y) = (i.x as i32 - i.xhot as i32 - kose.0, i.y as i32 - i.yhot as i32 - kose.1);
        (x < en as i32 && y < boy as i32 && x + i.width as i32 > 0 && y + i.height as i32 > 0).then_some((x, y, i.cursor_serial))
    }

    fn ciz(&self, piksel: &mut [u8], x0: i32, y0: i32, en: i32, boy: i32) {
        let (iw, ih, p) = unsafe { ((*self.i).width as i32, (*self.i).height as i32, (*self.i).pixels) };
        let p = unsafe { std::slice::from_raw_parts(p, (iw * ih) as usize) };
        for y in y0.max(0)..(y0 + ih).min(boy) {
            for x in x0.max(0)..(x0 + iw).min(en) {
                let s = p[((y - y0) * iw + x - x0) as usize] as u32;
                let a = s >> 24;
                if a == 0 {
                    continue;
                }
                let h = &mut piksel[((y * en + x) * 4) as usize..][..3];
                for (j, k) in h.iter_mut().enumerate() {
                    // İmleç önceden alfa ile çarpılmıştır
                    *k = ((s >> (8 * j) & 0xFF) + *k as u32 * (255 - a) / 255).min(255) as u8;
                }
            }
        }
    }
}

impl Drop for Imlec {
    fn drop(&mut self) {
        unsafe { (self.k.x.XFree)(self.i as *mut _) };
    }
}

// ───────────────────────────── Genel kısayollar ─────────────────────────────

/// Windows sanal tuş kodu (tarayıcının bildirdiği `keyCode` de budur) → X11 tuş simgesi
fn simge(vk: u32) -> Option<c_ulong> {
    Some(match vk {
        0x30..=0x39 => vk as c_ulong,                   // 0-9
        0x41..=0x5A => vk as c_ulong + 0x20,            // a-z
        0x60..=0x69 => 0xFFB0 + (vk - 0x60) as c_ulong, // sayı takımı
        0x70..=0x87 => 0xFFBE + (vk - 0x70) as c_ulong, // F1-F24
        0x6A => 0xFFAA,
        0x6B => 0xFFAB,
        0x6D => 0xFFAD,
        0x6E => 0xFFAE,
        0x6F => 0xFFAF,
        0x13 => 0xFF13, // Pause
        0x20 => 0x20,
        0x21 => 0xFF55, // PgUp
        0x22 => 0xFF56, // PgDn
        0x23 => 0xFF57, // End
        0x24 => 0xFF50, // Home
        0x25 => 0xFF51,
        0x26 => 0xFF52,
        0x27 => 0xFF53,
        0x28 => 0xFF54,
        0x2C => 0xFF61, // PrtSc
        0x2D => 0xFF63, // Insert
        0x2E => 0xFFFF, // Delete
        0x91 => 0xFF14, // ScrLk
        _ => return None,
    })
}

/// Genel kısayollar: tuşlar yalnızca GOS'a gelir (pencere ön planda olmasa da).
pub struct Tuslar {
    b: Bag,
    /// (tuş kodu, X11 değiştiricileri, sıra)
    alinan: Vec<(c_int, c_uint, usize)>,
}

const KILITLER: [c_uint; 4] = [0, xlib::LockMask, xlib::Mod2Mask, xlib::LockMask | xlib::Mod2Mask];

impl Tuslar {
    pub fn yeni() -> Result<Tuslar, String> {
        Ok(Tuslar { b: Bag::ac()?, alinan: Vec::new() })
    }

    /// Önceki tuşları bırakıp verilenleri alır (tuş, değiştiriciler: 1 Alt, 2 Ctrl, 4 Shift, 8 Win). Alınabildi mi?
    pub fn al(&mut self, istenen: &[Option<(u32, u32)>]) -> Vec<bool> {
        let (x, d, kok) = (&self.b.k.x, self.b.d, self.b.kok);
        let birak = |kod: c_int, m: c_uint| {
            for kilit in KILITLER {
                unsafe { (x.XUngrabKey)(d, kod, m | kilit, kok) };
            }
            self.b.hata();
        };
        for (kod, m, _) in std::mem::take(&mut self.alinan) {
            birak(kod, m);
        }
        let mut v = Vec::new();
        for (i, t) in istenen.iter().enumerate() {
            let Some((vk, dg)) = t else {
                v.push(true);
                continue;
            };
            let kod = simge(*vk).map_or(0, |s| unsafe { (x.XKeysymToKeycode)(d, s) }) as c_int;
            if kod == 0 {
                v.push(false);
                continue;
            }
            let m = [(1, xlib::Mod1Mask), (2, xlib::ControlMask), (4, xlib::ShiftMask), (8, xlib::Mod4Mask)]
                .iter()
                .filter(|(b, _)| dg & b != 0)
                .fold(0, |a, (_, m)| a | m);
            // Caps Lock ve Num Lock açıkken de çalışsın
            for kilit in KILITLER {
                unsafe { (x.XGrabKey)(d, kod, m | kilit, kok, 1, xlib::GrabModeAsync, xlib::GrabModeAsync) };
            }
            let oldu = self.b.hata() == 0;
            if oldu {
                self.alinan.push((kod, m, i));
            } else {
                birak(kod, m); // başka bir program kullanıyor
            }
            v.push(oldu);
        }
        v
    }

    /// Basılan kısayolu en çok `ms` süresince bekler.
    pub fn bekle(&mut self, ms: i32) -> Option<usize> {
        let x = &self.b.k.x;
        let son = Instant::now() + Duration::from_millis(ms as u64);
        unsafe {
            loop {
                if (x.XPending)(self.b.d) == 0 {
                    let kalan = son.saturating_duration_since(Instant::now()).as_millis() as c_int;
                    let mut p = libc::pollfd { fd: (x.XConnectionNumber)(self.b.d), events: libc::POLLIN, revents: 0 };
                    if libc::poll(&mut p, 1, kalan) <= 0 {
                        return None;
                    }
                    continue;
                }
                let mut e: xlib::XEvent = std::mem::zeroed();
                (x.XNextEvent)(self.b.d, &mut e);
                if e.get_type() == xlib::KeyPress {
                    let k = e.key;
                    let m = k.state & (xlib::ShiftMask | xlib::ControlMask | xlib::Mod1Mask | xlib::Mod4Mask);
                    if let Some((_, _, i)) = self.alinan.iter().find(|(kod, dg, _)| *kod as c_uint == k.keycode && *dg == m) {
                        return Some(*i);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    fn renk_orani(p: &[u8], bgr: [u8; 3]) -> f32 {
        p.chunks_exact(4).filter(|x| x[..3] == bgr).count() as f32 / (p.len() / 4) as f32
    }

    /// Pencere yöneticili bir X11 ekranı, `xclock` ve `xdotool` ister:
    /// `DISPLAY=:77 cargo test --release x11_ekran -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn x11_ekran() {
        let saat = |renk: &str, yer: &str| -> Child {
            let c = Command::new("xclock").args(["-bg", renk, "-geometry", yer, "-title", renk]).spawn().unwrap();
            std::thread::sleep(Duration::from_millis(700));
            c
        };
        let bekle = |ms| std::thread::sleep(Duration::from_millis(ms));
        let al = |y: &mut Yakalama| y.al().unwrap().then(|| y.kare().map(|k| (k.en, k.boy))).flatten();
        let ekran = ekranlar().unwrap();
        println!("{ekran:?}");
        let mut alt = saat("#00ff00", "400x300+100+100");
        let p = pencereler().unwrap();
        println!("{p:?}");
        let p = p.into_iter().find(|p| p.baslik == "#00ff00").unwrap();
        assert!(p.program == "xclock" && p.pid == alt.id() && !p.simge);
        let mut y = Yakalama::yeni(&ekran[0], Some((p.hwnd, p.pid))).unwrap();
        assert_eq!(al(&mut y), Some((400, 300)));
        let bos = renk_orani(y.kare().unwrap().piksel(), [0, 255, 0]);
        // Üstünü başka bir pencere kaplasın: o pencere görüntüye girmemeli, ekranda ise görünmeli.
        let mut ust = saat("#ff0000", "900x700+50+50");
        y.al().unwrap();
        let mut e = Yakalama::yeni(&ekran[0], None).unwrap();
        assert_eq!(al(&mut e), Some((ekran[0].width, ekran[0].height)));
        let (yesil, kirmizi, ekranda) = (renk_orani(y.kare().unwrap().piksel(), [0, 255, 0]), renk_orani(y.kare().unwrap().piksel(), [0, 0, 255]), renk_orani(e.kare().unwrap().piksel(), [0, 0, 255]));
        println!("pencerede yeşil {bos:.2} → {yesil:.2}, kırmızı {kirmizi:.2}; ekranda kırmızı {ekranda:.2}");
        assert!(bos > 0.5 && yesil > 0.5 && kirmizi == 0.0 && ekranda > 0.2);
        // Ekran değişmediyse kare verilmez; imleç oynayınca verilir.
        let fare = |x: &str| Command::new("xdotool").args(["mousemove", x, "900"]).status().unwrap();
        fare("1200");
        bekle(50);
        while e.al().unwrap() {}
        assert!(!e.al().unwrap() && e.hasar.is_some(), "çizim bildirimi çalışmıyor");
        fare("1300");
        bekle(50);
        assert!(e.al().unwrap() && !e.al().unwrap());
        // Önceki kare hâlâ kullanılıyorken (kodlayıcıda) üstüne yazılmamalı; yer kalmayınca kare alınmaz, sonra sürer.
        let mut tutulan = Vec::new();
        for i in 0..RESIM_EN_COK + 1 {
            fare(&(1400 + i * 40).to_string());
            bekle(50);
            if e.al().unwrap() {
                let r = e.r.iter().find(|r| r.bellek.0 as *const u8 == e.kare().unwrap().piksel().as_ptr()).unwrap();
                tutulan.push((r.bellek.clone(), e.kare().unwrap().piksel().to_vec()));
            }
        }
        assert_eq!((tutulan.len(), e.r.len()), (RESIM_EN_COK, RESIM_EN_COK));
        for (b, eski) in &tutulan {
            assert!(unsafe { std::slice::from_raw_parts(b.0 as *const u8, eski.len()) } == &eski[..], "kullanılan kare değişti");
        }
        drop(tutulan);
        assert!(e.al().unwrap(), "yer açılınca sürmedi");
        // Boyut değişimi, simge durumu, kapanma: hiçbiri programı düşürmemeli.
        let w = p.hwnd.to_string();
        let xdo = |a: &[&str]| assert!(Command::new("xdotool").args(a).status().unwrap().success());
        xdo(&["windowsize", &w, "640", "360"]);
        bekle(500);
        assert_eq!(al(&mut y), Some((640, 360)));
        xdo(&["windowminimize", &w]);
        bekle(500);
        assert!(!y.al().unwrap());
        assert!(y.acik() && pencereler().unwrap().iter().any(|x| x.hwnd == p.hwnd && x.simge));
        let t = std::time::Instant::now();
        for _ in 0..100 {
            fare("1310");
            e.al().unwrap();
        }
        println!("ekran {}×{}: kare başına {:.1} ms (xdotool dahil)", ekran[0].width, ekran[0].height, t.elapsed().as_secs_f32() * 10.0);
        let t = std::time::Instant::now();
        let n = (0..100).filter(|_| e.al().unwrap()).count();
        println!("değişmeyen ekranda {:.2} ms", t.elapsed().as_secs_f32() * 10.0);
        assert_eq!(n, 0);
        // Bildirim gelmeyen ekranda da (sürücü desteklemiyor) değişiklikler kaçmamalı, sonra hep bakılmalı.
        e.hasar = Hasar::izle(&e.b, y.w); // başka bir pencereyi izliyor: ekrandaki değişiklikleri hiç bildirmez
        e.al().unwrap();
        let mut saatler = Vec::new();
        for i in 0..3 {
            saatler.push(saat("#0000ff", &format!("300x200+{}+500", 1000 + i * 320)));
            let son = Instant::now() + Duration::from_secs(2);
            while !e.al().unwrap() {
                assert!(Instant::now() < son, "değişiklik kaçtı");
                bekle(5);
            }
        }
        assert!(e.hasar.is_none(), "bildirmeyen ekrana güvenilmeye devam edildi");
        saatler.iter_mut().for_each(|c| {
            let _ = c.kill();
            let _ = c.wait();
        });
        alt.kill().unwrap();
        alt.wait().unwrap();
        bekle(300);
        assert!(!y.acik() && !y.al().unwrap());
        ust.kill().unwrap();
        ust.wait().unwrap();

        // Kısayollar: F12 ve Ctrl+Shift+S
        let mut t = Tuslar::yeni().unwrap();
        assert_eq!(t.al(&[Some((0x7B, 0)), Some((0x53, 6))]), [true, true]);
        // Tuş koduyla (F12 = 96): xdotool ada göre basınca Alt da ekliyor
        xdo(&["key", "96"]);
        assert_eq!(t.bekle(1000), Some(0));
        xdo(&["key", "ctrl+shift+s"]);
        assert_eq!(t.bekle(1000), Some(1));
        xdo(&["key", "shift+96"]);
        assert_eq!(t.bekle(200), None);
        // Tuşu başkası almışsa söylenmeli; bırakılınca alınabilmeli.
        let mut b = Tuslar::yeni().unwrap();
        assert_eq!(b.al(&[Some((0x7B, 0)), None]), [false, true]);
        t.al(&[None, None]);
        assert_eq!(b.al(&[Some((0x7B, 0)), None]), [true, true]);
    }
}
