//! Linux: PulseAudio ya da PipeWire ses sunucusuna doğrudan bağlantı (PipeWire aynı arayüzü sunar).
//!
//! ALSA'nın "default" cihazı her dağıtımda sunucuya gitmez: `pipewire-alsa` kurulu değilse (ör. Kali) doğrudan ses
//! kartını açmaya çalışır, kartı ise sunucu tutar ve cihaz "meşgul" görünür. `libpulse` çalışma anında yüklenir;
//! kitaplık ya da sunucu yoksa ALSA kullanılır (bkz. audio.rs).

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const HIZ: u32 = 48_000;

type P = *mut c_void;
type Bildirim = unsafe extern "C" fn(P, *mut Geri);
type Istek = unsafe extern "C" fn(P, usize, *mut Geri);
type Liste = unsafe extern "C" fn(P, *const Bilgi, c_int, *mut Vec<Cihaz>);
type CalanListe = unsafe extern "C" fn(P, *const CalanBilgi, c_int, *mut Vec<Calan>);
type Olay = unsafe extern "C" fn(P, c_int, u32, *const AtomicBool);
type Sunucu = unsafe extern "C" fn(P, *const SunucuBilgi, *mut [String; 2]);

#[repr(C)]
#[derive(Clone, Copy)]
struct Bicim {
    format: c_int,
    hiz: u32,
    kanal: u8,
}

#[repr(C)]
struct Tampon {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

/// `pa_sink_info` ve `pa_source_info`: ikisinin de başı aynıdır (gerisi okunmaz)
#[repr(C)]
struct Bilgi {
    ad: *const c_char,
    sira: u32,
    aciklama: *const c_char,
    bicim: Bicim,
    kanal_sayisi: u8,
    kanallar: [c_int; 32],
    modul: u32,
    duzey_sayisi: u8,
    duzeyler: [u32; 32],
    sessiz: c_int,
    /// Kaynakta: dinlediği hoparlör (mikrofonsa `u32::MAX`). Hoparlörde: onu dinleyen kaynak
    izledigi: u32,
}

/// `pa_sink_input_info`: bir programın çaldığı ses (gerisi okunmaz)
#[repr(C)]
struct CalanBilgi {
    sira: u32,
    ad: *const c_char,
    modul: u32,
    istemci: u32,
    hoparlor: u32,
    bicim: Bicim,
    kanal_sayisi: u8,
    kanallar: [c_int; 32],
    duzey_sayisi: u8,
    duzeyler: [u32; 32],
    gecikme: [u64; 2],
    yontem: *const c_char,
    surucu: *const c_char,
    sessiz: c_int,
    ozellikler: P,
}

#[repr(C)]
struct SunucuBilgi {
    metin: [*const c_char; 4],
    bicim: Bicim,
    cikis: *const c_char,
    giris: *const c_char,
}

macro_rules! kitaplik {
    ($($ad:ident: fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Kitaplik { $($ad: unsafe extern "C" fn($($t),*) $(-> $r)?,)* _k: libloading::Library }
        impl Kitaplik {
            fn yukle() -> Option<Self> {
                unsafe {
                    let k = libloading::Library::new("libpulse.so.0").ok()?;
                    Some(Kitaplik { $($ad: *k.get(concat!("pa_", stringify!($ad), "\0").as_bytes()).ok()?,)* _k: k })
                }
            }
        }
    };
}

kitaplik! {
    threaded_mainloop_new: fn() -> P;
    threaded_mainloop_start: fn(P) -> c_int;
    threaded_mainloop_stop: fn(P);
    threaded_mainloop_free: fn(P);
    threaded_mainloop_lock: fn(P);
    threaded_mainloop_unlock: fn(P);
    threaded_mainloop_get_api: fn(P) -> P;
    context_new: fn(P, *const c_char) -> P;
    context_connect: fn(P, *const c_char, c_int, P) -> c_int;
    context_get_state: fn(P) -> c_int;
    context_disconnect: fn(P);
    context_unref: fn(P);
    context_errno: fn(P) -> c_int;
    context_get_sink_info_list: fn(P, Liste, *mut Vec<Cihaz>) -> P;
    context_get_source_info_list: fn(P, Liste, *mut Vec<Cihaz>) -> P;
    context_get_server_info: fn(P, Sunucu, *mut [String; 2]) -> P;
    context_get_sink_input_info_list: fn(P, CalanListe, *mut Vec<Calan>) -> P;
    context_set_subscribe_callback: fn(P, Option<Olay>, *const AtomicBool);
    context_subscribe: fn(P, c_int, P, P) -> P;
    proplist_gets: fn(P, *const c_char) -> *const c_char;
    stream_set_monitor_stream: fn(P, u32) -> c_int;
    operation_get_state: fn(P) -> c_int;
    operation_cancel: fn(P);
    operation_unref: fn(P);
    strerror: fn(c_int) -> *const c_char;
    stream_new: fn(P, *const c_char, *const Bicim, P) -> P;
    stream_set_state_callback: fn(P, Option<Bildirim>, *mut Geri);
    stream_set_read_callback: fn(P, Option<Istek>, *mut Geri);
    stream_set_write_callback: fn(P, Option<Istek>, *mut Geri);
    stream_connect_record: fn(P, *const c_char, *const Tampon, c_int) -> c_int;
    stream_connect_playback: fn(P, *const c_char, *const Tampon, c_int, P, P) -> c_int;
    stream_get_state: fn(P) -> c_int;
    stream_get_device_name: fn(P) -> *const c_char;
    stream_peek: fn(P, *mut *const c_void, *mut usize) -> c_int;
    stream_drop: fn(P) -> c_int;
    stream_write: fn(P, *const c_void, usize, P, i64, c_int) -> c_int;
    stream_disconnect: fn(P) -> c_int;
    stream_unref: fn(P);
}

fn kitaplik() -> Option<&'static Kitaplik> {
    static K: OnceLock<Option<Kitaplik>> = OnceLock::new();
    K.get_or_init(Kitaplik::yukle).as_ref()
}

unsafe fn metin(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

/// Sunucudaki bir mikrofon ya da hoparlör
pub struct Cihaz {
    /// Sunucunun kullandığı ad
    kimlik: String,
    /// Kullanıcıya gösterilen ad
    pub ad: String,
    sira: u32,
    /// Hoparlörde: çalanı veren kaynak
    izleyen: u32,
}

/// Bir programın o an çaldığı ses
pub struct Calan {
    pub sira: u32,
    pub hoparlor: u32,
    /// Çalan işlem (bilinmiyorsa 0)
    pub pid: u32,
    /// Bu bağlantıyı açan uygulamanın kendi sesi (adı "GOS")
    pub bizim: bool,
}

/// `Pulse::dinle` ile dinlenen bir program; `Pulse::birak` ile kapatılır.
pub struct Dinleme {
    akis: P,
    geri: *mut Geri,
}

/// Mikrofon mono, hoparlör stereo (sol, sağ, sol, sağ…) örneklerle çalışır.
pub enum Isleyici {
    Mikrofon(Box<dyn FnMut(&[f32]) + Send>),
    Hoparlor(Box<dyn FnMut(&mut [f32]) + Send>),
}

/// Geri çağırmaların verisi
struct Geri {
    k: &'static Kitaplik,
    isle: Isleyici,
    tampon: Vec<f32>,
    koptu: Arc<AtomicBool>,
}

/// Sunucuya bağlantı; `ac` ile tek bir ses akışına dönüşür. Bırakılınca her şey kapanır.
pub struct Pulse {
    k: &'static Kitaplik,
    dongu: P,
    baglam: P,
    akis: P,
    geri: *mut Geri,
    /// Çalan programlar değişti (adresi sabit kalmalı: sunucu iş parçacığı yazar)
    calan_degisti: Option<Box<AtomicBool>>,
}

impl Pulse {
    /// Kitaplık ya da çalışan sunucu yoksa `None`.
    pub fn baglan() -> Option<Pulse> {
        let k = kitaplik()?;
        unsafe {
            let dongu = (k.threaded_mainloop_new)();
            if dongu.is_null() {
                return None;
            }
            let mut p = Pulse { k, dongu, baglam: null_mut(), akis: null_mut(), geri: null_mut(), calan_degisti: None };
            p.baglam = (k.context_new)((k.threaded_mainloop_get_api)(dongu), c"GOS".as_ptr());
            // 1: sunucu çalışmıyorsa başlatma
            if p.baglam.is_null() || (k.context_connect)(p.baglam, null(), 1, null_mut()) < 0 || (k.threaded_mainloop_start)(dongu) < 0 {
                return None;
            }
            // 4: hazır, 5: olmadı, 6: kapandı
            p.bekle(|| Some((k.context_get_state)(p.baglam)).filter(|d| *d >= 4))
                .is_some_and(|d| d == 4)
                .then_some(p)
        }
    }

    /// Ses döngüsü durmuşken çalışır.
    fn kilitli<T>(&self, f: impl FnOnce() -> T) -> T {
        unsafe {
            (self.k.threaded_mainloop_lock)(self.dongu);
            let r = f();
            (self.k.threaded_mainloop_unlock)(self.dongu);
            r
        }
    }

    /// Sunucunun yanıtını en çok 3 sn bekler.
    fn bekle<T>(&self, f: impl Fn() -> Option<T>) -> Option<T> {
        let son = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(x) = self.kilitli(&f) {
                return Some(x);
            }
            if Instant::now() > son {
                return None;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Yanıtı `baslat` içinde verilen yere yazan bir isteği bitene kadar bekler.
    fn iste(&self, baslat: impl FnOnce() -> P) {
        let k = self.k;
        let op = self.kilitli(baslat);
        if op.is_null() {
            return;
        }
        // 0: sürüyor. Yanıt gelmediyse iptal edilir ki sonradan boşalmış yere yazmasın.
        self.bekle(|| (unsafe { (k.operation_get_state)(op) } != 0).then_some(()));
        self.kilitli(|| unsafe {
            (k.operation_cancel)(op);
            (k.operation_unref)(op);
        });
    }

    pub fn cihazlar(&self, giris: bool) -> Vec<Cihaz> {
        let mut v: Vec<Cihaz> = Vec::new();
        let yer = &mut v as *mut _;
        self.iste(|| unsafe {
            if giris {
                (self.k.context_get_source_info_list)(self.baglam, kaynak_geldi, yer)
            } else {
                (self.k.context_get_sink_info_list)(self.baglam, hoparlor_geldi, yer)
            }
        });
        // Aynı model iki cihaz: seçilebilsinler diye numaralanır
        for i in 1..v.len() {
            let n = v[..i].iter().filter(|c| c.ad == v[i].ad).count();
            if n > 0 {
                v[i].ad = format!("{} ({})", v[i].ad, n + 1);
            }
        }
        v
    }

    /// Varsayılan cihazın gösterilen adı
    pub fn varsayilan(&self, giris: bool, liste: &[Cihaz]) -> Option<String> {
        let mut v: [String; 2] = Default::default();
        let yer = &mut v as *mut _;
        self.iste(|| unsafe { (self.k.context_get_server_info)(self.baglam, sunucu_geldi, yer) });
        liste.iter().find(|c| c.kimlik == v[giris as usize]).map(|c| c.ad.clone())
    }

    /// Sunucuyla bağlantı sürüyor mu?
    pub fn bagli(&self) -> bool {
        self.kilitli(|| unsafe { (self.k.context_get_state)(self.baglam) } == 4)
    }

    /// Son sorulduğundan beri çalan programlar değişti mi? (İlk soruda her zaman evet.)
    pub fn degisti(&mut self) -> bool {
        if let Some(d) = &self.calan_degisti {
            return d.swap(false, Ordering::Relaxed);
        }
        let d = self.calan_degisti.insert(Box::new(AtomicBool::new(false)));
        let d: *const AtomicBool = &**d;
        let (k, b) = (self.k, self.baglam);
        self.kilitli(|| unsafe {
            (k.context_set_subscribe_callback)(b, Some(olay), d);
            let op = (k.context_subscribe)(b, 4, null_mut(), null_mut()); // 4: çalan sesler
            if !op.is_null() {
                (k.operation_unref)(op);
            }
        });
        true
    }

    /// O an ses çalan programlar
    pub fn calanlar(&self) -> Vec<Calan> {
        let mut v: Vec<Calan> = Vec::new();
        let yer = &mut v as *mut _;
        self.iste(|| unsafe { (self.k.context_get_sink_input_info_list)(self.baglam, calan_geldi, yer) });
        v
    }

    /// Bir programın çaldığı sesi dinler: 48 kHz stereo (sol, sağ…). Açılamazsa sessiz kalır.
    pub fn dinle(&self, c: &Calan, f: Box<dyn FnMut(&[f32]) + Send>) -> Dinleme {
        let k = self.k;
        let kaynak = self.cihazlar(false).iter().find(|h| h.sira == c.hoparlor).map(|h| CString::new(h.izleyen.to_string()).unwrap_or_default());
        let geri = Box::into_raw(Box::new(Geri { k, isle: Isleyici::Mikrofon(f), tampon: Vec::new(), koptu: Arc::default() }));
        let bicim = Bicim { format: 5, hiz: HIZ, kanal: 2 };
        let tampon = Tampon { maxlength: u32::MAX, tlength: u32::MAX, prebuf: u32::MAX, minreq: u32::MAX, fragsize: HIZ / 100 * 8 };
        let akis = self.kilitli(|| unsafe {
            let a = (k.stream_new)(self.baglam, c"Yay\u{131}n".as_ptr(), &bicim, null_mut());
            if !a.is_null() {
                (k.stream_set_monitor_stream)(a, c.sira);
                (k.stream_set_read_callback)(a, Some(oku), geri);
                // Başka kaynağa taşınmasın + gecikmeyi ayarla
                (k.stream_connect_record)(a, kaynak.as_ref().map_or(null(), |k| k.as_ptr()), &tampon, 0x200 | 0x2000);
            }
            a
        });
        Dinleme { akis, geri }
    }

    pub fn birak(&self, d: Dinleme) {
        let k = self.k;
        // Sunucu akışın açıldığını henüz bildirmediyse kapatma isteği gitmez, akış sahipsiz kalır: kısa süre beklenir.
        const ACILIYOR: c_int = 1;
        let son = Instant::now() + Duration::from_millis(500);
        while !d.akis.is_null() && self.bagli() && Instant::now() < son && self.kilitli(|| unsafe { (k.stream_get_state)(d.akis) }) == ACILIYOR {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.kilitli(|| unsafe {
            if !d.akis.is_null() {
                (k.stream_set_read_callback)(d.akis, None, null_mut());
                (k.stream_disconnect)(d.akis);
                (k.stream_unref)(d.akis);
            }
            drop(Box::from_raw(d.geri));
        });
    }

    fn hata(&self) -> String {
        let e = self.kilitli(|| unsafe { metin((self.k.strerror)((self.k.context_errno)(self.baglam))) });
        format!("Ses cihazı açılamadı: {e}")
    }

    /// Akışı açar ve başlatır; cihazın adıyla birlikte döner. `ad` yoksa sistemin varsayılanı kullanılır. `gecikme`:
    /// hoparlörde önden tutulan ses ve geri çağırma aralığı (ms).
    pub fn ac(mut self, ad: Option<&str>, isle: Isleyici, koptu: Arc<AtomicBool>, gecikme: (u32, u32)) -> Result<(Pulse, String), String> {
        let giris = matches!(isle, Isleyici::Mikrofon(_));
        let liste = self.cihazlar(giris);
        let kimlik = match ad {
            Some(ad) => {
                let c = liste.iter().find(|c| c.ad == ad).ok_or_else(|| format!("'{ad}' adında ses cihazı bulunamadı"))?;
                Some(CString::new(c.kimlik.as_str()).map_err(|e| e.to_string())?)
            }
            // Mikrofon yokken sunucu varsayılan olarak hoparlörde çalanı verir: odaya bilgisayarın sesi gitmesin.
            None if liste.is_empty() && !(giris && std::env::var_os("PULSE_SOURCE").is_some()) => {
                return Err("Varsayılan ses cihazı bulunamadı".into());
            }
            None => None,
        };
        let kanal = if giris { 1 } else { 2 };
        let bicim = Bicim { format: 5, hiz: HIZ, kanal }; // 5: float32le
        let ms = |n: u32| HIZ / 1000 * n * kanal as u32 * 4;
        let tampon = Tampon { maxlength: u32::MAX, tlength: ms(gecikme.0), prebuf: 0, minreq: ms(gecikme.1), fragsize: ms(gecikme.1) };
        const GECIKMEYI_AYARLA: c_int = 0x2000;
        let k = self.k;
        self.geri = Box::into_raw(Box::new(Geri { k, isle, tampon: Vec::with_capacity(9600), koptu }));
        let (geri, baglam) = (self.geri, self.baglam);
        let hedef = kimlik.as_ref().map_or(null(), |c| c.as_ptr());
        let (akis, oldu) = self.kilitli(|| unsafe {
            let a = (k.stream_new)(baglam, if giris { c"Mikrofon" } else { c"Ses" }.as_ptr(), &bicim, null_mut());
            if a.is_null() {
                return (a, false);
            }
            (k.stream_set_state_callback)(a, Some(durum), geri);
            let r = if giris {
                (k.stream_set_read_callback)(a, Some(oku), geri);
                (k.stream_connect_record)(a, hedef, &tampon, GECIKMEYI_AYARLA)
            } else {
                (k.stream_set_write_callback)(a, Some(yaz), geri);
                (k.stream_connect_playback)(a, hedef, &tampon, GECIKMEYI_AYARLA, null_mut(), null_mut())
            };
            (a, r >= 0)
        });
        self.akis = akis;
        // 2: hazır, 3: olmadı, 4: kapandı
        if !oldu || self.bekle(|| Some(unsafe { (k.stream_get_state)(akis) }).filter(|d| *d >= 2)) != Some(2) {
            return Err(self.hata());
        }
        let acilan = self.kilitli(|| unsafe { metin((k.stream_get_device_name)(akis)) });
        let adi = liste.into_iter().find(|c| c.kimlik == acilan).map_or(acilan, |c| c.ad);
        Ok((self, adi))
    }
}

impl Drop for Pulse {
    fn drop(&mut self) {
        let k = self.k;
        unsafe {
            // Önce döngü durur: bundan sonra geri çağırma gelmez.
            (k.threaded_mainloop_stop)(self.dongu);
            if !self.akis.is_null() {
                (k.stream_set_state_callback)(self.akis, None, null_mut()); // kendi kapatışımız "koptu" sayılmasın
                (k.stream_set_read_callback)(self.akis, None, null_mut());
                (k.stream_set_write_callback)(self.akis, None, null_mut());
                (k.stream_disconnect)(self.akis);
                (k.stream_unref)(self.akis);
            }
            if !self.baglam.is_null() {
                (k.context_disconnect)(self.baglam);
                (k.context_unref)(self.baglam);
            }
            (k.threaded_mainloop_free)(self.dongu);
            if !self.geri.is_null() {
                drop(Box::from_raw(self.geri));
            }
        }
    }
}

unsafe fn ekle(b: *const Bilgi, v: *mut Vec<Cihaz>) {
    let (kimlik, aciklama) = (metin((*b).ad), metin((*b).aciklama));
    (*v).push(Cihaz { ad: if aciklama.is_empty() { kimlik.clone() } else { aciklama }, kimlik, sira: (*b).sira, izleyen: (*b).izledigi });
}

unsafe extern "C" fn hoparlor_geldi(_: P, b: *const Bilgi, son: c_int, v: *mut Vec<Cihaz>) {
    if son == 0 && !b.is_null() {
        ekle(b, v);
    }
}

unsafe extern "C" fn kaynak_geldi(_: P, b: *const Bilgi, son: c_int, v: *mut Vec<Cihaz>) {
    // Hoparlörü dinleyen kaynaklar mikrofon değildir
    if son == 0 && !b.is_null() && (*b).izledigi == u32::MAX {
        ekle(b, v);
    }
}

unsafe extern "C" fn calan_geldi(_: P, b: *const CalanBilgi, son: c_int, v: *mut Vec<Calan>) {
    let (Some(k), 0, false) = (kitaplik(), son, b.is_null()) else { return };
    let deger = |ad: &CStr| metin((k.proplist_gets)((*b).ozellikler, ad.as_ptr()));
    (*v).push(Calan {
        sira: (*b).sira,
        hoparlor: (*b).hoparlor,
        pid: deger(c"application.process.id").parse().unwrap_or(0),
        bizim: deger(c"application.name") == "GOS",
    });
}

unsafe extern "C" fn olay(_: P, _: c_int, _: u32, degisti: *const AtomicBool) {
    (*degisti).store(true, Ordering::Relaxed);
}

unsafe extern "C" fn sunucu_geldi(_: P, b: *const SunucuBilgi, v: *mut [String; 2]) {
    if !b.is_null() {
        *v = [metin((*b).cikis), metin((*b).giris)];
    }
}

/// Sunucu kapandı ya da akışı kesti
unsafe extern "C" fn durum(akis: P, g: *mut Geri) {
    if ((*g).k.stream_get_state)(akis) >= 3 {
        (*g).koptu.store(true, Ordering::Relaxed);
    }
}

unsafe extern "C" fn oku(akis: P, _: usize, g: *mut Geri) {
    let Geri { k, isle: Isleyici::Mikrofon(f), tampon, .. } = &mut *g else { return };
    crate::oncelik::ses_geri_cagrisi();
    loop {
        let (mut veri, mut n) = (null(), 0usize);
        if (k.stream_peek)(akis, &mut veri, &mut n) < 0 || n == 0 {
            return;
        }
        if veri.is_null() {
            // Arada boşluk var: zaman kaymasın diye sessizlik sayılır
            tampon.clear();
            tampon.resize(n / 4, 0.0);
            f(tampon);
        } else {
            f(std::slice::from_raw_parts(veri as *const f32, n / 4));
        }
        (k.stream_drop)(akis);
    }
}

unsafe extern "C" fn yaz(akis: P, n: usize, g: *mut Geri) {
    let Geri { k, isle: Isleyici::Hoparlor(f), tampon, .. } = &mut *g else { return };
    crate::oncelik::ses_geri_cagrisi();
    tampon.clear();
    tampon.resize(n / 8 * 2, 0.0);
    f(tampon);
    (k.stream_write)(akis, tampon.as_ptr() as *const c_void, tampon.len() * 4, null_mut(), 0, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio;
    use ringbuf::traits::{Consumer, Producer, Split};

    /// Gerçek ses sunucusu ister: hoparlöre verilen ses, hoparlörü dinleyen kaynaktan (PULSE_SOURCE) geri okunur.
    /// `PULSE_SOURCE=cik.monitor cargo test --release gercek_ses_sunucusu -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_ses_sunucusu() {
        let (g, vg) = audio::device_names(true);
        let (c, vc) = audio::device_names(false);
        println!("mikrofonlar {g:?} (varsayılan {vg:?}), hoparlörler {c:?} (varsayılan {vc:?})");
        let (mut op, oc) = ringbuf::HeapRb::<f32>::new(960_000).split();
        let (ip, mut ic) = ringbuf::HeapRb::<f32>::new(960_000).split();
        let koptu: [Arc<AtomicBool>; 2] = Default::default();
        let cikis = |ses| audio::uc(audio::Cikis { ses, dinleme: None, zil: Default::default() });
        let (_os, oh, oad) = audio::start_output(c.first().map(String::as_str), cikis(oc), koptu[0].clone()).unwrap();
        let (_is, ih, iad) = audio::start_input(None, audio::uc(audio::Giris { ses: ip, damga: None, zil: Default::default() }), koptu[1].clone()).unwrap();
        println!("hoparlör {oad} {oh} Hz, mikrofon {iad} {ih} Hz");
        std::thread::sleep(Duration::from_millis(1500));
        ic.clear();
        // 4 sn'lik ses: gecikmesi ve aradaki kopukluklar ölçülür
        let ses: Vec<f32> = (0..HIZ * 4).flat_map(|i| [(i as f32 * 440.0 * std::f32::consts::TAU / HIZ as f32).sin() * 0.3; 2]).collect();
        op.push_slice(&ses);
        std::thread::sleep(Duration::from_millis(4600));
        let mut v = vec![0f32; 960_000];
        let n = ic.pop_slice(&mut v);
        let v = &v[..n];
        let bas = v.iter().position(|x| x.abs() > 0.01).expect("ses geri gelmedi");
        let son = v.iter().rposition(|x| x.abs() > 0.01).unwrap();
        let sure = (son - bas) as f32 / HIZ as f32;
        let tepe = v.iter().fold(0f32, |m, x| m.max(x.abs()));
        let atlama = v[bas..son].windows(2).filter(|w| (w[1] - w[0]).abs() > 0.03).count();
        println!("gecikme {} ms, süre {sure:.3} sn, tepe {tepe:.3}, kopukluk {atlama}", bas * 1000 / HIZ as usize);
        assert!((sure - 4.0).abs() < 0.01 && (tepe - 0.3).abs() < 0.01 && atlama == 0);
        assert!(!koptu[0].load(Ordering::Relaxed) && !koptu[1].load(Ordering::Relaxed));
        assert!(audio::start_output(Some("yok böyle bir cihaz"), cikis(ringbuf::HeapRb::new(8).split().1), Default::default()).is_err());
        // Sunucu kapanınca akışlar koptuğunu bildirmeli (motor yeniden açar)
        if let Ok(pid) = std::env::var("SUNUCU_PID") {
            std::process::Command::new("kill").arg(pid).status().unwrap();
            let son = Instant::now() + Duration::from_secs(3);
            while Instant::now() < son && !koptu.iter().all(|k| k.load(Ordering::Relaxed)) {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(koptu.iter().all(|k| k.load(Ordering::Relaxed)), "kopuş bildirilmedi");
            println!("kopuş bildirildi");
        }
    }
}
