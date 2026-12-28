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

/// `GstAppSinkCallbacks`
#[repr(C)]
struct Bildirimler {
    bitti: P,
    on_kare: P,
    kare: Option<unsafe extern "C" fn(P, P) -> c_int>,
    _ayrilmis: [P; 4],
}

/// Gelen görüntü ve zamanı (ns)
pub type Dinleyen = Box<dyn Fn(Kare, u64) + Send + Sync>;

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
        pipeline_use_clock: fn(P, P);
        element_get_bus: fn(P) -> P;
        element_send_event: fn(P, P) -> c_int;
        element_query_duration: fn(P, c_int, *mut i64) -> c_int;
        element_seek_simple: fn(P, c_int, c_int, i64) -> c_int;
        bin_get_by_name: fn(P, *const c_char) -> P;
        bus_timed_pop_filtered: fn(P, u64, c_int) -> P;
        message_parse_error: fn(P, *mut *mut glib::GError, *mut *mut c_char);
        object_ref_sink: fn(P) -> P;
        object_unref: fn(P);
        mini_object_ref: fn(P) -> P;
        mini_object_unref: fn(P);
        util_set_object_arg: fn(P, *const c_char, *const c_char);
        buffer_new_allocate: fn(P, usize, P) -> P;
        buffer_new_wrapped_full: fn(c_int, *const c_void, usize, usize, usize, P, Option<unsafe extern "C" fn(P)>) -> P;
        buffer_copy_region: fn(P, c_int, usize, usize) -> P;
        buffer_map: fn(P, *mut Esleme, c_int) -> c_int;
        buffer_unmap: fn(P, *mut Esleme);
        buffer_fill: fn(P, usize, *const c_void, usize) -> usize;
        buffer_get_flags: fn(P) -> u32;
        sample_get_buffer: fn(P) -> P;
        sample_get_caps: fn(P) -> P;
        caps_get_structure: fn(P, u32) -> P;
        structure_get_int: fn(P, *const c_char, *mut c_int) -> c_int;
        structure_get_string: fn(P, *const c_char) -> *const c_char;
    }
    "libgstapp-1.0.so.0" {
        app_src_push_buffer: fn(P, P) -> c_int;
        app_src_end_of_stream: fn(P) -> c_int;
        app_sink_try_pull_sample: fn(P, u64) -> P;
        app_sink_set_callbacks: fn(P, *mut Bildirimler, P, Option<unsafe extern "C" fn(P)>);
    }
    "libgstvideo-1.0.so.0" {
        video_event_new_upstream_force_key_unit: fn(u64, c_int, u32) -> P;
    }
}

/// `GstBuffer` içinde `pts`, `dts` ve `duration` (ns): sırayla, sürüm 1 boyunca sabit yerde
const ZAMAN: usize = 72;
/// `GstMiniObject.flags` ve içindeki `GST_BUFFER_FLAG_CORRUPTED`
const BAYRAK: usize = 16;
const BOZUK: u32 = 1 << 8;
/// `GST_MEMORY_FLAG_READONLY`
const SALT_OKUNUR: c_int = 1 << 1;
/// `GST_BUFFER_COPY_MEMORY`: veri kopyalanmaz, yeni tampon aynı belleği gösterir
const AYNI_BELLEK: c_int = 1 << 3;
/// `GST_BUFFER_FLAG_DELTA_UNIT`: önceki karelere bağlı (anahtar değil)
const FARK_KARE: u32 = 1 << 13;
const MESAJ_BITTI: c_int = 1;
const MESAJ_HATA: c_int = 1 << 1;
/// `GST_MESSAGE_ASYNC_DONE`: duraklatılan hat ilk karesini çözdü
const MESAJ_HAZIR: c_int = 1 << 21;
const DUR: c_int = 1;
const DURAKLAT: c_int = 3;
const OYNAT: c_int = 4;
/// `GST_FORMAT_TIME`
const ZAMANLA: c_int = 3;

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

/// JPEG'in renkleri: BT.601, 0-255
const JPEG_RENGI: &CStr = c"1:4:0:0";
/// BGRx görüntüyü JPEG yapan öğeler (renkler çevrilmezse dosya iki kat büyür). Videonun karesi doğrudan verilmez:
/// `videoconvert`, matrisi aynı olan görüntüde renk aralığını çevirmeden geçirir ve renkler soluk çıkar.
pub const JPEG_YAZ: &str = "videoconvert ! video/x-raw,format=Y444,colorimetry=1:4:0:0 ! jpegenc";

/// `appsink`ten alınan bir parça
#[derive(Default)]
pub struct Parca {
    pub veri: Vec<u8>,
    pub anahtar: bool,
    /// Zaman damgası (ns)
    pub zaman: Option<u64>,
}

/// Görüntü (yakalanan: BGRx, kameranın: I420). Boru hattına kopyalanmadan verilir: belleği, onu kullanan son tampon da bırakılınca
/// serbest kalır.
pub struct Kare {
    k: &'static Kitaplik,
    b: P,
    m: Esleme,
    pub en: u32,
    pub boy: u32,
    /// Renkleri `JPEG_RENGI`
    pub jpeg: bool,
}

// İçeriği değişmez, sayacı GStreamer tutar.
unsafe impl Send for Kare {}

impl Kare {
    /// `veri`deki `n` baytlık `en`×`boy` görüntü. `veri`, `sahip` bırakılana dek geçerli kalmalı ve değişmemelidir.
    pub unsafe fn sar(veri: *const u8, n: usize, en: u32, boy: u32, sahip: Box<dyn Send>) -> Result<Kare, String> {
        unsafe extern "C" fn birak(p: P) {
            drop(Box::from_raw(p as *mut Box<dyn Send>));
        }
        let k = k()?;
        let b = (k.buffer_new_wrapped_full)(SALT_OKUNUR, veri as *const c_void, n, 0, n, Box::into_raw(Box::new(sahip)) as P, Some(birak));
        Kare::oku(k, b, en, boy).ok_or_else(|| "Bellek yetmedi".into())
    }

    fn kopyala(veri: Vec<u8>, en: u32, boy: u32) -> Result<Kare, String> {
        unsafe { Kare::sar(veri.as_ptr(), veri.len(), en, boy, Box::new(veri)) }
    }

    /// Tamponun (bize ait olan başvurusunun) içeriğini okumaya açar.
    unsafe fn oku(k: &'static Kitaplik, b: P, en: u32, boy: u32) -> Option<Kare> {
        let mut m: Esleme = std::mem::zeroed();
        if b.is_null() {
            return None;
        }
        if (k.buffer_map)(b, &mut m, 1) == 0 {
            (k.mini_object_unref)(b);
            return None;
        }
        Some(Kare { k, b, m, en, boy, jpeg: false })
    }

    pub fn piksel(&self) -> &[u8] {
        if self.m.boyut == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.m.veri, self.m.boyut) }
    }
}

impl Drop for Kare {
    fn drop(&mut self) {
        unsafe {
            (self.k.buffer_unmap)(self.b, &mut self.m);
            (self.k.mini_object_unref)(self.b);
        }
    }
}

/// `appsink`teki görüntü ve zamanı (en çok `bekle` ns beklenir, kopyalanmaz): BGRx ya da (genişliği 16'nın katı, dolgusuz) I420
unsafe fn kare_al(k: &'static Kitaplik, oge: P, bekle: u64) -> Option<(Kare, u64, bool)> {
    let s = (k.app_sink_try_pull_sample)(oge, bekle);
    if s.is_null() {
        return None;
    }
    let (caps, b) = ((k.sample_get_caps)(s), (k.sample_get_buffer)(s));
    let (mut en, mut boy, mut jpeg) = (0, 0, false);
    let boyutlu = !caps.is_null() && {
        let y = (k.caps_get_structure)(caps, 0);
        let renk = (k.structure_get_string)(y, c"colorimetry".as_ptr());
        jpeg = !renk.is_null() && CStr::from_ptr(renk) == JPEG_RENGI;
        (k.structure_get_int)(y, c"width".as_ptr(), &mut en) != 0 && (k.structure_get_int)(y, c"height".as_ptr(), &mut boy) != 0
    };
    let kare = (boyutlu && !b.is_null() && en > 0 && boy > 0).then(|| {
        let zaman = *((b as *const u8).add(ZAMAN) as *const u64);
        let bozuk = *((b as *const u8).add(BAYRAK) as *const u32) & BOZUK != 0;
        let mut kare = Kare::oku(k, (k.mini_object_ref)(b), en as u32, boy as u32)?;
        kare.jpeg = jpeg;
        Some((kare, zaman, bozuk))
    });
    (k.mini_object_unref)(s);
    let (kare, zaman, bozuk) = kare.flatten()?;
    let (satir, p) = (en as usize * 4, kare.piksel());
    let (n, adim) = (satir * boy as usize, p.len() / boy as usize);
    if p.len() == n || p.len() * 8 == n * 3 {
        return Some((kare, zaman, bozuk));
    }
    // Satır sonlarında dolgu var: sıkıştır
    let dolgulu = adim > satir && p.len() % boy as usize == 0;
    let sik = dolgulu.then(|| Kare::kopyala(p.chunks_exact(adim).flat_map(|s| &s[..satir]).copied().collect(), en as u32, boy as u32).ok())??;
    Some((sik, zaman, bozuk))
}

/// Sınamalar için: JPEG → BGRx. (1.20'deki `jpegdec` kendisi BGRx verirken bozuluyor.)
#[cfg(test)]
pub fn jpeg_oku(jpeg: &[u8]) -> Kare {
    let b = Boru::kur(
        "appsrc name=giris format=time caps=image/jpeg ! jpegdec ! video/x-raw,format={I420,Y42B,Y444} ! videoconvert ! video/x-raw,format=BGRx ! appsink name=cikis sync=false",
        &["giris", "cikis"],
    )
    .unwrap();
    b.oynat().unwrap();
    b.ver("giris", jpeg, 0, 1_000_000_000).unwrap();
    b.bitti("giris");
    b.kare_bekle("cikis", Duration::from_secs(10)).unwrap()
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

    /// Dosyadan okuyan hattı, ilk karesi hazır olunca duracak biçimde başlatır.
    pub fn hazirla(&self, en_cok: Duration) -> Result<(), String> {
        self.durum(DURAKLAT)?;
        self.mesaj(MESAJ_HATA | MESAJ_BITTI | MESAJ_HAZIR, en_cok).unwrap_or_else(|| Err("Dosya zamanında açılamadı".into()))
    }

    /// Kaynağın uzunluğu (`hazirla`dan sonra)
    pub fn uzunluk(&self) -> Option<Duration> {
        let mut ns = 0;
        let oldu = unsafe { (self.k.element_query_duration)(self.boru, ZAMANLA, &mut ns) } != 0;
        (oldu && ns > 0).then(|| Duration::from_nanos(ns as u64))
    }

    /// Dosyanın tam o anına gider; çözülmüş kareler atılır (`hazirla`dan sonra).
    pub fn git(&self, zaman: Duration) -> Result<(), String> {
        const BOSALT_VE_TAM: c_int = 1 | 1 << 1;
        if unsafe { (self.k.element_seek_simple)(self.boru, ZAMANLA, BOSALT_VE_TAM, zaman.as_nanos() as i64) } == 0 {
            return Err(self.hata().unwrap_or_else(|| "Dosyada o ana gidilemedi".into()));
        }
        Ok(())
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
            self.it(kaynak, b, zaman, sure)
        }
    }

    /// `appsrc`ye görüntüyü kopyalamadan verir. Zamanlar ns.
    pub fn ver_kare(&self, kaynak: &str, kare: &Kare, zaman: u64, sure: u64) -> Result<(), String> {
        unsafe {
            let b = (self.k.buffer_copy_region)(kare.b, AYNI_BELLEK, 0, usize::MAX);
            if b.is_null() {
                return Err("Bellek yetmedi".into());
            }
            self.it(kaynak, b, zaman, sure)
        }
    }

    /// Zamanı yazılan tamponu `appsrc`ye devreder.
    unsafe fn it(&self, kaynak: &str, b: P, zaman: u64, sure: u64) -> Result<(), String> {
        let z = (b as *mut u8).add(ZAMAN) as *mut u64;
        *z = zaman;
        *z.add(2) = sure;
        match (self.k.app_src_push_buffer)(self.oge(kaynak), b) {
            0 => Ok(()),
            _ => Err(self.hata().unwrap_or_else(|| "Görüntü hattı durdu".into())),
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

    /// `appsink`te BGRx görüntü varsa alır (beklemez, kopyalamaz). `true`: kaynak kareyi bozuk işaretlemiş.
    pub fn al_kare(&self, hedef: &str) -> Option<(Kare, bool)> {
        unsafe { kare_al(self.k, self.oge(hedef), 0) }.map(|(k, _, bozuk)| (k, bozuk))
    }

    /// `appsink`teki sıradaki BGRx görüntüyü en çok `bekle` süresince bekleyip alır.
    pub fn kare_bekle(&self, hedef: &str, bekle: Duration) -> Option<Kare> {
        unsafe { kare_al(self.k, self.oge(hedef), bekle.as_nanos() as u64) }.map(|(k, ..)| k)
    }

    /// Hat saat kullanmaz: canlı kaynak, karenin zamanı gelsin diye beklemez.
    pub fn saatsiz(&self) {
        unsafe { (self.k.pipeline_use_clock)(self.boru, std::ptr::null_mut()) }
    }

    /// `hedef`e (`appsink`) gelen her görüntü bekletilmeden `f`ye verilir (boru hattının iş parçacığında).
    pub fn dinle(&self, hedef: &str, f: Dinleyen) {
        unsafe extern "C" fn geldi(oge: P, f: P) -> c_int {
            if let Some((kare, zaman, _)) = k().ok().and_then(|k| kare_al(k, oge, 0)) {
                (*(f as *const Dinleyen))(kare, zaman);
            }
            0
        }
        unsafe extern "C" fn birak(f: P) {
            drop(Box::from_raw(f as *mut Dinleyen));
        }
        let mut b = Bildirimler { bitti: null_mut(), on_kare: null_mut(), kare: Some(geldi), _ayrilmis: [null_mut(); 4] };
        unsafe { (self.k.app_sink_set_callbacks)(self.oge(hedef), &mut b, Box::into_raw(Box::new(f)) as P, Some(birak)) };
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
