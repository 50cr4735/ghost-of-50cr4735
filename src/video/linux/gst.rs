//! GStreamer: çalışma anında yüklenir (WebKitGTK zaten kullandığı için her masaüstünde vardır). Yalnızca metinle
//! tarif edilen boru hatları kurulur; kareler `appsrc` ile verilir, `appsink` ile alınır.

use gio::glib::{ffi as glib, gobject_ffi as gobject};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::time::Duration;

type P = *mut c_void;

/// `GstMapInfo`
#[repr(C)]
struct Esleme {
    bellek: P,
    bayrak: c_int,
    veri: *mut u8,
    boyut: usize,
    en_buyuk: usize,
    _ayrilmis: [P; 8],
}

macro_rules! kitaplik {
    ($($lib:literal { $($ad:ident: fn($($t:ty),*) $(-> $r:ty)?;)* })*) => {
        struct Kitaplik { $($($ad: unsafe extern "C" fn($($t),*) $(-> $r)?,)*)* _k: Vec<libloading::Library> }
        impl Kitaplik {
            fn yukle() -> Result<Self, String> {
                let yok = |e: libloading::Error| format!("GStreamer yüklenemedi: {e}");
                unsafe {
                    let mut k = Vec::new();
                    $($(let $ad;)*)*
                    $({
                        let l = libloading::Library::new($lib).map_err(yok)?;
                        $($ad = *l.get(concat!("gst_", stringify!($ad), "\0").as_bytes()).map_err(yok)?;)*
                        k.push(l);
                    })*
                    Ok(Kitaplik { $($($ad,)*)* _k: k })
                }
            }
        }
    };
}

kitaplik! {
    "libgstreamer-1.0.so.0" {
        init_check: fn(*mut c_int, *mut *mut *mut c_char, *mut *mut glib::GError) -> c_int;
        parse_launch: fn(*const c_char, *mut *mut glib::GError) -> P;
        element_factory_find: fn(*const c_char) -> P;
        element_factory_create: fn(P, *const c_char) -> P;
        plugin_feature_get_rank: fn(P) -> u32;
        element_set_state: fn(P, c_int) -> c_int;
        element_get_bus: fn(P) -> P;
        element_send_event: fn(P, P) -> c_int;
        bin_get_by_name: fn(P, *const c_char) -> P;
        bus_timed_pop_filtered: fn(P, u64, c_int) -> P;
        message_parse_error: fn(P, *mut *mut glib::GError, *mut *mut c_char);
        object_ref_sink: fn(P) -> P;
        object_unref: fn(P);
        mini_object_unref: fn(P);
        util_set_object_arg: fn(P, *const c_char, *const c_char);
        buffer_new_allocate: fn(P, usize, P) -> P;
        buffer_map: fn(P, *mut Esleme, c_int) -> c_int;
        buffer_unmap: fn(P, *mut Esleme);
        buffer_fill: fn(P, usize, *const c_void, usize) -> usize;
        buffer_get_flags: fn(P) -> u32;
        sample_get_buffer: fn(P) -> P;
        sample_get_caps: fn(P) -> P;
        caps_get_structure: fn(P, u32) -> P;
        structure_get_int: fn(P, *const c_char, *mut c_int) -> c_int;
    }
    "libgstapp-1.0.so.0" {
        app_src_push_buffer: fn(P, P) -> c_int;
        app_src_end_of_stream: fn(P) -> c_int;
        app_sink_try_pull_sample: fn(P, u64) -> P;
    }
    "libgstvideo-1.0.so.0" {
        video_event_new_upstream_force_key_unit: fn(u64, c_int, u32) -> P;
    }
}

/// `GstBuffer` içinde `pts`, `dts` ve `duration` (ns): sırayla, sürüm 1 boyunca sabit yerde
const ZAMAN: usize = 72;
/// `GST_BUFFER_FLAG_DELTA_UNIT`: önceki karelere bağlı (anahtar değil)
const FARK_KARE: u32 = 1 << 13;
const MESAJ_BITTI: c_int = 1;
const MESAJ_HATA: c_int = 1 << 1;
const DUR: c_int = 1;
const DURAKLAT: c_int = 3;
const OYNAT: c_int = 4;

fn k() -> Result<&'static Kitaplik, String> {
    static K: OnceLock<Result<Kitaplik, String>> = OnceLock::new();
    K.get_or_init(|| {
        let k = Kitaplik::yukle()?;
        let mut e = null_mut();
        if unsafe { (k.init_check)(null_mut(), null_mut(), &mut e) } == 0 {
            return Err(format!("GStreamer başlatılamadı: {}", unsafe { hata_metni(e) }));
        }
        Ok(k)
    })
    .as_ref()
    .map_err(Clone::clone)
}

unsafe fn hata_metni(e: *mut glib::GError) -> String {
    if e.is_null() {
        return "bilinmeyen hata".into();
    }
    let s = CStr::from_ptr((*e).message).to_string_lossy().into_owned();
    glib::g_error_free(e);
    s
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Bu öğe kurulu mu?
pub fn var(oge: &str) -> bool {
    let Ok(k) = k() else { return false };
    unsafe {
        let f = (k.element_factory_find)(c(oge).as_ptr());
        if !f.is_null() {
            (k.object_unref)(f);
        }
        !f.is_null()
    }
}

/// Öğenin kendiliğinden seçilmedeki sırası (0: yok ya da hiç seçilmez)
pub fn sirasi(oge: &str) -> u32 {
    let Ok(k) = k() else { return 0 };
    unsafe {
        let f = (k.element_factory_find)(c(oge).as_ptr());
        if f.is_null() {
            return 0;
        }
        let r = (k.plugin_feature_get_rank)(f);
        (k.object_unref)(f);
        r
    }
}

/// Öğenin ayarlarından kurulu sürümde bulunanları ` ad=değer` olarak dizer (bilinmeyen ayar boru hattını bozar).
pub fn ayarlar(oge: &str, istenen: &[(&str, String)]) -> String {
    let Ok(k) = k() else { return String::new() };
    unsafe {
        let f = (k.element_factory_find)(c(oge).as_ptr());
        if f.is_null() {
            return String::new();
        }
        let o = (k.element_factory_create)(f, null());
        (k.object_unref)(f);
        if o.is_null() {
            return String::new();
        }
        let o = (k.object_ref_sink)(o);
        let sinif = *(o as *const *mut gobject::GObjectClass);
        let s = istenen
            .iter()
            .filter(|(ad, _)| !gobject::g_object_class_find_property(sinif, c(ad).as_ptr()).is_null())
            .map(|(ad, d)| format!(" {ad}={d}"))
            .collect();
        (k.object_unref)(o);
        s
    }
}

/// `appsink`ten alınan bir parça
#[derive(Default)]
pub struct Parca {
    pub veri: Vec<u8>,
    pub anahtar: bool,
    /// Zaman damgası (ns)
    pub zaman: Option<u64>,
    /// Görüntüyse boyutu
    pub en: u32,
    pub boy: u32,
}

/// Çalışan boru hattı
pub struct Boru {
    k: &'static Kitaplik,
    boru: P,
    ogeler: HashMap<String, P>,
}

// GStreamer nesneleri iş parçacıkları arasında kullanılabilir.
unsafe impl Send for Boru {}

impl Boru {
    /// Boru hattını kurar (başlatmaz). `adlar`: sonradan erişilecek öğelerin `name` değerleri.
    pub fn kur(tarif: &str, adlar: &[&str]) -> Result<Boru, String> {
        let k = k()?;
        unsafe {
            let mut e = null_mut();
            let p = (k.parse_launch)(c(tarif).as_ptr(), &mut e);
            if p.is_null() || !e.is_null() {
                if !p.is_null() {
                    (k.object_unref)((k.object_ref_sink)(p));
                }
                return Err(hata_metni(e));
            }
            let mut b = Boru { k, boru: (k.object_ref_sink)(p), ogeler: HashMap::new() };
            for ad in adlar {
                let o = (k.bin_get_by_name)(b.boru, c(ad).as_ptr());
                if o.is_null() {
                    return Err(format!("{ad} öğesi yok"));
                }
                b.ogeler.insert(ad.to_string(), o);
            }
            Ok(b)
        }
    }

    fn durum(&self, d: c_int) -> Result<(), String> {
        if unsafe { (self.k.element_set_state)(self.boru, d) } == 0 {
            return Err(self.hata().unwrap_or_else(|| "Görüntü hattı başlatılamadı".into()));
        }
        Ok(())
    }
    pub fn oynat(&self) -> Result<(), String> {
        self.durum(OYNAT)
    }
    pub fn duraklat(&self) -> Result<(), String> {
        self.durum(DURAKLAT)
    }

    fn oge(&self, ad: &str) -> P {
        self.ogeler[ad]
    }

    pub fn ayarla(&self, oge: &str, ozellik: &str, deger: &str) {
        unsafe { (self.k.util_set_object_arg)(self.oge(oge), c(ozellik).as_ptr(), c(deger).as_ptr()) }
    }

    /// `appsrc`ye veri verir. Zamanlar ns.
    pub fn ver(&self, kaynak: &str, veri: &[u8], zaman: u64, sure: u64) -> Result<(), String> {
        unsafe {
            let b = (self.k.buffer_new_allocate)(null_mut(), veri.len(), null_mut());
            if b.is_null() {
                return Err("Bellek yetmedi".into());
            }
            (self.k.buffer_fill)(b, 0, veri.as_ptr() as *const c_void, veri.len());
            let z = (b as *mut u8).add(ZAMAN) as *mut u64;
            *z = zaman;
            *z.add(2) = sure;
            match (self.k.app_src_push_buffer)(self.oge(kaynak), b) {
                0 => Ok(()),
                _ => Err(self.hata().unwrap_or_else(|| "Görüntü hattı durdu".into())),
            }
        }
    }

    /// `appsrc`de veri bitti
    pub fn bitti(&self, kaynak: &str) {
        unsafe { (self.k.app_src_end_of_stream)(self.oge(kaynak)) };
    }

    /// `appsink`teki sıradaki parçayı en çok `bekle` süresince bekleyip alır.
    pub fn al(&self, hedef: &str, bekle: Duration) -> Option<Parca> {
        let k = self.k;
        unsafe {
            let s = (k.app_sink_try_pull_sample)(self.oge(hedef), bekle.as_nanos() as u64);
            if s.is_null() {
                return None;
            }
            let mut p = Parca::default();
            let caps = (k.sample_get_caps)(s);
            if !caps.is_null() {
                let y = (k.caps_get_structure)(caps, 0);
                let (mut en, mut boy) = (0, 0);
                if (k.structure_get_int)(y, c"width".as_ptr(), &mut en) != 0 && (k.structure_get_int)(y, c"height".as_ptr(), &mut boy) != 0 {
                    (p.en, p.boy) = (en as u32, boy as u32);
                }
            }
            let b = (k.sample_get_buffer)(s);
            let mut m: Esleme = std::mem::zeroed();
            if !b.is_null() && (k.buffer_map)(b, &mut m, 1) != 0 {
                if m.boyut > 0 {
                    p.veri = std::slice::from_raw_parts(m.veri, m.boyut).to_vec();
                }
                (k.buffer_unmap)(b, &mut m);
                p.anahtar = (k.buffer_get_flags)(b) & FARK_KARE == 0;
                p.zaman = Some(*((b as *const u8).add(ZAMAN) as *const u64)).filter(|z| *z != u64::MAX);
            }
            (k.mini_object_unref)(s);
            Some(p)
        }
    }

    /// `hedef`i besleyen kodlayıcıdan anahtar kare ister.
    pub fn anahtar_iste(&self, hedef: &str) {
        unsafe {
            let e = (self.k.video_event_new_upstream_force_key_unit)(u64::MAX, 1, 0);
            (self.k.element_send_event)(self.oge(hedef), e);
        }
    }

    fn mesaj(&self, tur: c_int, bekle: Duration) -> Option<Result<(), String>> {
        let k = self.k;
        unsafe {
            let yol = (k.element_get_bus)(self.boru);
            let m = (k.bus_timed_pop_filtered)(yol, bekle.as_nanos() as u64, tur);
            (k.object_unref)(yol);
            if m.is_null() {
                return None;
            }
            // `GstMessage.type`, `GstMiniObject`in (64 bayt) hemen ardındadır.
            let r = if *((m as *const u8).add(64) as *const c_int) == MESAJ_HATA {
                let (mut e, mut ayrinti) = (null_mut(), null_mut());
                (k.message_parse_error)(m, &mut e, &mut ayrinti);
                if std::env::var_os("GOS_GST").is_some() && !ayrinti.is_null() {
                    eprintln!("GStreamer: {}", CStr::from_ptr(ayrinti).to_string_lossy());
                }
                glib::g_free(ayrinti as *mut _);
                Err(hata_metni(e))
            } else {
                Ok(())
            };
            (k.mini_object_unref)(m);
            Some(r)
        }
    }

    /// Hat bu arada hata verdiyse nedeni
    pub fn hata(&self) -> Option<String> {
        self.mesaj(MESAJ_HATA, Duration::ZERO).and_then(Result::err)
    }

    /// Verilen her şey işlenene kadar bekler (`bitti`den sonra).
    pub fn sonu_bekle(&self, en_cok: Duration) -> Result<(), String> {
        self.mesaj(MESAJ_HATA | MESAJ_BITTI, en_cok).unwrap_or_else(|| Err("Dosya zamanında tamamlanamadı".into()))
    }
}

impl Drop for Boru {
    fn drop(&mut self) {
        unsafe {
            (self.k.element_set_state)(self.boru, DUR);
            for o in self.ogeler.values() {
                (self.k.object_unref)(*o);
            }
            (self.k.object_unref)(self.boru);
        }
    }
}
