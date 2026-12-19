//! X11: ekranlar, pencereler, görüntü yakalama ve genel kısayollar. Her iş parçacığı kendi bağlantısını açar.

use super::gpu::Monitor;
use super::pencere::{program_adi, Pencere};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CStr, CString};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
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

/// Ekranın ya da pencerenin o anki görüntüsünün okunduğu, X sunucusuyla paylaşılan bellek
struct Resim {
    en: u32,
    boy: u32,
    r: *mut xlib::XImage,
    s: Box<xshm::XShmSegmentInfo>,
}

pub struct Yakalama {
    b: Bag,
    /// Yakalanan pencere; tüm ekransa kök pencere
    w: c_ulong,
    /// Pencerenin sahibi (tüm ekransa yok)
    sahip: Option<u32>,
    mon: Monitor,
    r: Option<Resim>,
    /// Son verilen görüntü (BGRx): ekran değişmediyse yeni kare verilmez
    son: Vec<u8>,
    boyut: (u32, u32),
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
        Ok(Yakalama { b, w, sahip: pencere.map(|p| p.1), mon: mon.clone(), r: None, son: Vec::new(), boyut: (0, 0) })
    }

    /// Pencere hâlâ açık ve aynı programa mı ait?
    pub fn acik(&self) -> bool {
        self.sahip.is_none_or(|pid| self.b.yer(self.w).is_some() && self.b.pid(self.w) == pid)
    }

    fn resim(&mut self, en: u32, boy: u32) -> Result<(), String> {
        if self.r.as_ref().is_some_and(|r| (r.en, r.boy) == (en, boy)) {
            return Ok(());
        }
        self.resim_birak();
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
            self.r = Some(Resim { en, boy, r, s });
            if hata != 0 {
                self.resim_birak();
                return Err("Ekran görüntüsü belleği paylaşılamadı".into());
            }
        }
        Ok(())
    }

    fn resim_birak(&mut self) {
        let Some(mut r) = self.r.take() else { return };
        unsafe {
            (self.b.k.shm.XShmDetach)(self.b.d, &mut *r.s);
            self.b.hata();
            (*r.r).data = null_mut(); // belleği biz ayırdık
            (self.b.k.x.XDestroyImage)(r.r);
            libc::shmdt(r.s.shmaddr as *const c_void);
        }
    }

    /// Yeni görüntü varsa alır ve boyutunu döner. Görüntü değişmediyse (ya da pencere o an görünmüyorsa) `None`.
    pub fn al(&mut self) -> Result<Option<(u32, u32)>, String> {
        let m = &self.mon;
        let (x, y, en, boy, ox, oy) = match self.sahip {
            None => (m.x, m.y, m.width, m.height, m.x, m.y),
            Some(_) => match self.b.yer(self.w) {
                Some((ox, oy, en, boy, true)) if en > 0 && boy > 0 => (0, 0, en, boy, ox, oy),
                _ => return Ok(None),
            },
        };
        self.resim(en, boy)?;
        let Some(r) = &self.r else { return Ok(None) };
        let oldu = unsafe { (self.b.k.shm.XShmGetImage)(self.b.d, self.w, r.r, x, y, !0) };
        if self.b.hata() != 0 || oldu == 0 {
            // Pencere tam o sırada küçüldü ya da kapandı; ya da ekran çözünürlüğü değişti.
            if self.sahip.is_none() {
                match self.b.ekranlar().into_iter().find(|e| e.index == self.mon.index) {
                    Some(e) if (e.x, e.y, e.width, e.height) != (x, y, en, boy) => self.mon = e,
                    _ => return Err("Ekran görüntüsü alınamadı".into()),
                }
            }
            return Ok(None);
        }
        let piksel = unsafe { std::slice::from_raw_parts_mut(r.s.shmaddr as *mut u8, en as usize * boy as usize * 4) };
        imlec_ciz(&self.b, piksel, en as i32, boy as i32, ox, oy);
        if self.boyut == (en, boy) && self.son == *piksel {
            return Ok(None);
        }
        self.son.clear();
        self.son.extend_from_slice(piksel);
        self.boyut = (en, boy);
        Ok(Some((en, boy)))
    }

    pub fn piksel(&self) -> &[u8] {
        &self.son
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
        self.resim_birak();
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

/// Fare imlecini görüntüye çizer (yakalanan görüntüde yoktur). `ox`, `oy`: görüntünün ekrandaki yeri.
fn imlec_ciz(b: &Bag, piksel: &mut [u8], en: i32, boy: i32, ox: i32, oy: i32) {
    let Some(f) = &b.k.fixes else { return };
    unsafe {
        let i = (f.XFixesGetCursorImage)(b.d);
        if i.is_null() {
            return;
        }
        let (iw, ih) = ((*i).width as i32, (*i).height as i32);
        let (x0, y0) = ((*i).x as i32 - (*i).xhot as i32 - ox, (*i).y as i32 - (*i).yhot as i32 - oy);
        let p = std::slice::from_raw_parts((*i).pixels, (iw * ih) as usize);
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
        (b.k.x.XFree)(i as *mut _);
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
        let ekran = ekranlar().unwrap();
        println!("{ekran:?}");
        let mut alt = saat("#00ff00", "400x300+100+100");
        let p = pencereler().unwrap();
        println!("{p:?}");
        let p = p.into_iter().find(|p| p.baslik == "#00ff00").unwrap();
        assert!(p.program == "xclock" && p.pid == alt.id() && !p.simge);
        let mut y = Yakalama::yeni(&ekran[0], Some((p.hwnd, p.pid))).unwrap();
        assert_eq!(y.al().unwrap(), Some((400, 300)));
        let bos = renk_orani(y.piksel(), [0, 255, 0]);
        // Üstünü başka bir pencere kaplasın: o pencere görüntüye girmemeli, ekranda ise görünmeli.
        let mut ust = saat("#ff0000", "900x700+50+50");
        y.al().unwrap();
        let mut e = Yakalama::yeni(&ekran[0], None).unwrap();
        assert_eq!(e.al().unwrap(), Some((ekran[0].width, ekran[0].height)));
        let (yesil, kirmizi, ekranda) = (renk_orani(y.piksel(), [0, 255, 0]), renk_orani(y.piksel(), [0, 0, 255]), renk_orani(e.piksel(), [0, 0, 255]));
        println!("pencerede yeşil {bos:.2} → {yesil:.2}, kırmızı {kirmizi:.2}; ekranda kırmızı {ekranda:.2}");
        assert!(bos > 0.5 && yesil > 0.5 && kirmizi == 0.0 && ekranda > 0.2);
        // Ekran değişmediyse kare verilmez; imleç oynayınca verilir.
        let fare = |x: &str| Command::new("xdotool").args(["mousemove", x, "900"]).status().unwrap();
        fare("1200");
        e.al().unwrap();
        assert_eq!(e.al().unwrap(), None);
        fare("1300");
        bekle(50);
        assert!(e.al().unwrap().is_some());
        // Boyut değişimi, simge durumu, kapanma: hiçbiri programı düşürmemeli.
        let w = p.hwnd.to_string();
        let xdo = |a: &[&str]| assert!(Command::new("xdotool").args(a).status().unwrap().success());
        xdo(&["windowsize", &w, "640", "360"]);
        bekle(500);
        assert_eq!(y.al().unwrap(), Some((640, 360)));
        xdo(&["windowminimize", &w]);
        bekle(500);
        assert_eq!(y.al().unwrap(), None);
        assert!(y.acik() && pencereler().unwrap().iter().any(|x| x.hwnd == p.hwnd && x.simge));
        let t = std::time::Instant::now();
        for _ in 0..100 {
            fare("1310");
            e.al().unwrap();
        }
        println!("ekran {}×{}: kare başına {:.1} ms (xdotool dahil)", ekran[0].width, ekran[0].height, t.elapsed().as_secs_f32() * 10.0);
        let t = std::time::Instant::now();
        (0..100).for_each(|_| assert!(e.al().unwrap().is_none()));
        println!("değişmeyen ekranda {:.1} ms", t.elapsed().as_secs_f32() * 10.0);
        alt.kill().unwrap();
        alt.wait().unwrap();
        bekle(300);
        assert!(!y.acik() && y.al().unwrap().is_none());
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
