//! İşletim sisteminin zamanlayıcısına karşı koruma: gerçek zamanlı ses ve yayın, uygulama tepsideyken ya da
//! yayıncı tam ekran oyundayken de aksamasın.
//!
//! - **Güç kısıtlaması (EcoQoS):** Windows 11 penceresi görünmeyen süreçleri verimli çekirdeklere,
//!   düşük saat hızına ve seyrek zamanlayıcıya alabiliyor. Ses 20 ms'de bir, aktarıcı (relay) her pakette
//!   iş yapmak zorunda; bunu kapatırız.
//! - **İşlemci önceliği:** ses iş parçacıkları MMCSS "Pro Audio" görevine (Windows'un ses için ayırdığı,
//!   oyunun önüne geçen ama sistemi kilitlemeyen sınıf), yayın iş parçacıkları yüksek önceliğe alınır.
//! - **Ekran kartı önceliği:** oyun ekran kartını %100 kullanırken yayının kare dönüştürme işi sırada
//!   bekleyip saniyede birkaç kareye düşüyordu. Süreç ekran kartında "yüksek" sınıfa alınır (OBS de böyle yapar).
//!
//! Süreç geneli ayarlar yalnızca ses ya da yayın iş parçacıkları çalışırken geçerlidir (`Koruma`): GOS tepside
//! beklerken 1 ms'lik zamanlayıcı bütün bilgisayarı saniyede 1000 kez uyandırıp pili boşuna harcardı.
//!
//! Linux'ta yalnızca işlemci önceliği vardır: iş parçacığının "nice" değeri düşürülür. Bunu sıradan bir program
//! kendisi yapamaz; masaüstlerinde ses sunucusuyla gelen RealtimeKit (rtkit) hizmetinden istenir. Gerçek zamanlı
//! sınıf (SCHED_RR) istenmez: onun koşulu olan süre sınırı aşılırsa çekirdek bütün uygulamayı öldürür.

use std::sync::Mutex;

/// Hangi ayarın tuttuğu (tanılama ve testler için).
static RAPOR: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn not(s: String) {
    let mut r = RAPOR.lock().unwrap();
    if !r.contains(&s) {
        r.push(s);
    }
}

/// Uygulanan öncelik ayarları ve sonuçları.
pub fn rapor() -> Vec<String> {
    RAPOR.lock().unwrap().clone()
}

/// Kapatmak için (karşılaştırmalı ölçüm): `MOKOKO_ONCELIK=0`.
fn kapali() -> bool {
    std::env::var("MOKOKO_ONCELIK").is_ok_and(|v| v == "0")
}

/// Süreç geneli ayarları isteyen iş parçacığı sayısı ve sürecin önceki öncelik sınıfı
#[cfg(windows)]
static SUREC: Mutex<(u32, u32)> = Mutex::new((0, 0));

/// Süreç geneli: güç kısıtlamasını kapatır, zamanlayıcıyı 1 ms'ye çeker, önceliği "normalin üstü" yapar (`acik`) ya da
/// hepsini geri alır. Döndürür: önceki öncelik sınıfı.
#[cfg(windows)]
fn surec(acik: bool, eski: u32) -> u32 {
    use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
    use windows::Win32::System::Threading::*;
    let tamam = |oldu: bool| if oldu { "tamam" } else { "olmadı" };
    unsafe {
        let me = GetCurrentProcess();
        // ControlMask: bu bayrakları biz yönetiyoruz (0: Windows yönetir); StateMask 0: hiçbiri açık değil = hiç kısma.
        let st = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: if acik { PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION } else { 0 },
            StateMask: 0,
        };
        let r = SetProcessInformation(me, ProcessPowerThrottling, &st as *const _ as _, std::mem::size_of_val(&st) as u32);
        if !acik {
            timeEndPeriod(1);
            let _ = SetPriorityClass(me, PROCESS_CREATION_FLAGS(eski));
            return eski;
        }
        not(format!("güç kısıtlaması kapatma: {}", tamam(r.is_ok())));
        not(format!("zamanlayıcı 1 ms: {}", tamam(timeBeginPeriod(1) == 0)));
        let eski = match GetPriorityClass(me) {
            0 => NORMAL_PRIORITY_CLASS.0,
            s => s,
        };
        not(format!("süreç önceliği normalin üstü: {}", tamam(SetPriorityClass(me, ABOVE_NORMAL_PRIORITY_CLASS).is_ok())));
        eski
    }
}

/// Önceliği yükseltilmiş iş parçacığı. Bırakılınca (iş parçacığı bitince) önceliği, sonuncusu bırakılınca süreç geneli
/// ayarları geri verir.
#[must_use]
pub struct Koruma {
    #[cfg(windows)]
    mmcss: Option<windows::Win32::Foundation::HANDLE>,
}

impl Koruma {
    fn al() -> Koruma {
        #[cfg(windows)]
        {
            let mut s = SUREC.lock().unwrap();
            if s.0 == 0 && !kapali() {
                s.1 = surec(true, 0);
            }
            s.0 += 1;
        }
        Koruma {
            #[cfg(windows)]
            mmcss: None,
        }
    }
}

#[cfg(windows)]
impl Drop for Koruma {
    fn drop(&mut self) {
        if let Some(h) = self.mmcss.take() {
            unsafe {
                let _ = windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(h);
            }
        }
        let mut s = SUREC.lock().unwrap();
        s.0 -= 1;
        if s.0 == 0 && !kapali() {
            surec(false, s.1);
        }
    }
}

/// Bu iş parçacığını gerçek zamanlı ses işine ayırır (mikrofon, hoparlör, ağdan alma, aktarma).
pub fn ses() -> Koruma {
    #[allow(unused_mut)]
    let mut k = Koruma::al();
    if kapali() {
        not("öncelik ayarları kapalı (MOKOKO_ONCELIK=0)".into());
        return k;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::*;
        kisma_yok();
        let mut idx = 0u32;
        match AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut idx) {
            Ok(h) => {
                let _ = AvSetMmThreadPriority(h, AVRT_PRIORITY_HIGH);
                not("ses iş parçacıkları MMCSS Pro Audio: tamam".into());
                k.mmcss = Some(h);
            }
            Err(_) => {
                // MMCSS hizmeti kapalıysa düz yüksek öncelik
                let r = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
                not(format!("ses iş parçacıkları MMCSS olmadı, en yüksek öncelik: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
            }
        }
    }
    #[cfg(target_os = "linux")]
    linux::yukselt("ses", linux::SES);
    #[cfg(target_os = "android")]
    android("ses", -19); // ANDROID_PRIORITY_URGENT_AUDIO
    k
}

/// Bu iş parçacığını yayın işine ayırır (ekran yakalama/kodlama, yayın gönderme/alma).
pub fn yayin() -> Koruma {
    let k = Koruma::al();
    if kapali() {
        return k;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::*;
        kisma_yok();
        let r = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        not(format!("yayın iş parçacıkları yüksek öncelik: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
    }
    #[cfg(target_os = "linux")]
    linux::yukselt("yayın", linux::YAYIN);
    #[cfg(target_os = "android")]
    android("yayın", -8); // ANDROID_PRIORITY_URGENT_DISPLAY
    k
}

/// Android programların kendi iş parçacıklarını öne almasına izin verir.
#[cfg(target_os = "android")]
fn android(ad: &str, nice: i32) {
    let oldu = unsafe { libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, nice) } == 0;
    not(format!("{ad} iş parçacıkları öncelik {nice}: {}", if oldu { "tamam" } else { "olmadı" }));
}

/// `ses`in, iş parçacığını başkasının (ses kitaplığının) açtığı geri çağırmalar için olanı: her çağrıda
/// çağrılabilir, yalnızca ilki iş yapar.
#[cfg(target_os = "linux")]
pub fn ses_geri_cagrisi() {
    thread_local!(static OLDU: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if !OLDU.replace(true) {
        let _ = ses();
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::not;
    use gio::glib::Variant;
    use gio::prelude::*;

    /// Ses sunucusu PulseAudio'nun kendine istediği değer
    pub const SES: i32 = -11;
    /// Yayın oyunun önüne geçsin ama sesin gerisinde kalsın
    pub const YAYIN: i32 = -6;

    /// "Kısa ama sık çalışırım": çekirdek (6.12+) uyanan iş parçacığını uzun işlerin dilimi bitmeden çalıştırır. İzin
    /// istemez; eski çekirdekler değeri yok sayar. Açılan iş parçacıklarına ne bu ne öncelik geçer.
    /// Yalnızca ses için: yayının işi uzundur, sık bölünmesi ona yaramaz (`dilim` 0: çekirdeğin olağan dilimi).
    unsafe fn sinif(dilim: u64) {
        #[repr(C)]
        struct Nitelik {
            boyut: u32,
            sinif: u32,
            bayrak: u64,
            nice: i32,
            oncelik: u32,
            dilim: u64,
            son: u64,
            donem: u64,
        }
        const CATALDA_SIFIRLA: u64 = 1; // SCHED_FLAG_RESET_ON_FORK
        let n = Nitelik { boyut: 48, sinif: libc::SCHED_OTHER as u32, bayrak: CATALDA_SIFIRLA, nice: 0, oncelik: 0, dilim, son: 0, donem: 0 };
        libc::syscall(libc::SYS_sched_setattr, 0, &n, 0);
    }

    /// Çağıran iş parçacığının önceliğini yükseltir. Beklemez: hizmetin yanıtı başka bir iş parçacığında alınır.
    pub fn yukselt(ad: &'static str, nice: i32) {
        let tid = unsafe { libc::syscall(libc::SYS_gettid) };
        let sonuc = move |s: String| not(format!("{ad} iş parçacıkları öncelik {nice}: {s}"));
        // Sistem izin veriyorsa (RLIMIT_NICE) hizmete gerek yok. Açtığı iş parçacıkları normal önceliğe döner.
        let oldu = unsafe {
            sinif(if nice == SES { 500_000 } else { 0 });
            libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, nice) == 0
        };
        if oldu {
            return sonuc("tamam".into());
        }
        let iste = move || {
            let r = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).and_then(|b| {
                let v: Variant = (tid as u64, nice).to_variant();
                let (ad, yol) = ("org.freedesktop.RealtimeKit1", "/org/freedesktop/RealtimeKit1");
                b.call_sync(Some(ad), yol, ad, "MakeThreadHighPriority", Some(&v), None, gio::DBusCallFlags::NONE, 3000, gio::Cancellable::NONE)
            });
            sonuc(r.map_or_else(|e| format!("olmadı ({})", e.message()), |_| "tamam (rtkit)".into()));
        };
        let _ = std::thread::Builder::new().name("gos-oncelik".into()).spawn(iste);
    }
}

/// İş parçacığı düzeyinde de verimlilik kipini (EcoQoS) kapat.
#[cfg(windows)]
unsafe fn kisma_yok() {
    use windows::Win32::System::Threading::*;
    let st = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    let _ = SetThreadInformation(
        GetCurrentThread(),
        ThreadPowerThrottling,
        &st as *const _ as *const core::ffi::c_void,
        std::mem::size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
    );
}

/// Ekran kartında bu süreci öne al. Oyun ekran kartını doldururken yayının dönüştürme/kodlama işi
/// sırada beklemesin. "Gerçek zamanlı" sınıf yönetici izni ister ve donanım zamanlamasında (HAGS)
/// sorun çıkarabilir; "yüksek" sınıf izinsiz çalışır.
#[cfg(windows)]
pub fn ekran_karti(device: &windows::Win32::Graphics::Direct3D11::ID3D11Device) {
    use windows::core::Interface;
    if kapali() {
        return;
    }
    unsafe {
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        type F = unsafe extern "system" fn(windows::Win32::Foundation::HANDLE, i32) -> i32;
        const YUKSEK: i32 = 4; // D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH
        let sonuc = match LoadLibraryW(windows::core::w!("gdi32.dll")) {
            Ok(m) => match GetProcAddress(m, windows::core::s!("D3DKMTSetProcessSchedulingPriorityClass")) {
                Some(p) => {
                    let f: F = std::mem::transmute(p);
                    let st = f(windows::Win32::System::Threading::GetCurrentProcess(), YUKSEK);
                    if st == 0 { "tamam".to_string() } else { format!("olmadı (0x{:08X})", st as u32) }
                }
                None => "işlev yok".into(),
            },
            Err(_) => "gdi32 yok".into(),
        };
        not(format!("ekran kartı süreç sınıfı yüksek: {sonuc}"));
        // Aygıt düzeyi öncelik (+7 en yüksek). Yönetici değilse Windows reddeder; o zaman sınıf yeter.
        if let Ok(dx) = device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice>() {
            let r = dx.SetGPUThreadPriority(7);
            not(format!("ekran kartı aygıt önceliği +7: {}", if r.is_ok() { "tamam" } else { "olmadı (yönetici izni gerekir)" }));
        }
    }
}

#[cfg(test)]
mod tests {
    /// Süreç geneli ayarlar yalnızca ses ya da yayın iş parçacığı varken geçerlidir. (Başka testler de aynı anda ses
    /// iş parçacığı açabilir: sayı ile ayar kilit altında birlikte bakılır.)
    #[cfg(windows)]
    #[test]
    fn surec_ayarlari_geri_alinir() {
        use windows::Win32::System::Threading::{GetCurrentProcess, GetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS};
        let kac = || {
            let s = super::SUREC.lock().unwrap();
            let yuksek = unsafe { GetPriorityClass(GetCurrentProcess()) } == ABOVE_NORMAL_PRIORITY_CLASS.0;
            assert_eq!(yuksek, s.0 > 0);
            s.0
        };
        let once = kac();
        let (a, b) = (super::ses(), super::yayin());
        assert!(kac() >= 2);
        drop(a);
        assert!(kac() >= 1);
        drop(b);
        println!("önce {once}, sonra {}", kac());
    }

    /// Öncelik verilebildiyse gerçekten bu iş parçacığına verilmiş olmalı, açtıklarına geçmemeli.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_onceligi() {
        let nice = || unsafe { libc::getpriority(libc::PRIO_PROCESS, libc::syscall(libc::SYS_gettid) as libc::id_t) };
        std::thread::spawn(move || {
            let once = nice();
            let _k = super::ses();
            // Hizmeti olmayan sistemde (ya da art arda çok istekte) öncelik verilmez; o zaman bunun bildirilmesi yeter.
            let olmadi = || super::rapor().iter().any(|s| s.starts_with("ses iş") && s.contains("olmadı"));
            for _ in 0..100 {
                if nice() == super::linux::SES || olmadi() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            println!("{} {:?}", nice(), super::rapor());
            assert!(nice() == super::linux::SES || (olmadi() && nice() == once));
            assert!(std::thread::spawn(nice).join().unwrap() >= once.min(0));
        })
        .join()
        .unwrap();
    }

    /// Ölçüm: 1 ms'lik uykular gerçekte ne kadar sürüyor? `MOKOKO_KIS=1` ile Windows'un arka plandaki
    /// süreçlere uyguladığı kısıtlama (EcoQoS) elle açılır; `MOKOKO_ONCELIK=0` ile bizim ayarlarımız kapanır.
    #[test]
    #[ignore]
    fn uyku_olcumu() {
        #[cfg(windows)]
        if std::env::var("MOKOKO_KIS").is_ok() {
            unsafe {
                use windows::Win32::System::Threading::*;
                let f = PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION;
                let st = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: f, StateMask: f };
                SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &st as *const _ as _, std::mem::size_of_val(&st) as u32).unwrap();
            }
        }
        let olc = |ad: &str| {
            let mut v: Vec<f64> = (0..1500)
                .map(|_| {
                    let t = std::time::Instant::now();
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    t.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("{ad}: ortalama {:.2} ms, ortanca {:.2}, %99 {:.2}, en kötü {:.2}", v.iter().sum::<f64>() / v.len() as f64, v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1]);
        };
        // Sesin gerçek işine benzer: 20 ms'de bir, birkaç ms işlemci süresi. Kare ne kadar geç bitti?
        let kare = |ad: &str| {
            let is = |tur: u32| (0..tur).fold(1u32, |a, b| std::hint::black_box(a.wrapping_mul(b | 1)));
            let bas = std::time::Instant::now();
            let mut v: Vec<f64> = (1..=500u32)
                .map(|i| {
                    let zaman = std::time::Duration::from_millis(20) * i;
                    std::thread::sleep(zaman.saturating_sub(bas.elapsed()));
                    is(6_000_000); // yüksüzken birkaç ms
                    bas.elapsed().as_secs_f64() * 1000.0 - zaman.as_secs_f64() * 1000.0
                })
                .collect();
            let gec = v.iter().filter(|x| **x > 20.0).count();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("{ad}, 20 ms'lik kare: ortanca {:.1} ms, %99 {:.1}, en kötü {:.1}, yetişmeyen {gec}/500", v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1]);
        };
        olc("normal iş parçacığı");
        kare("normal iş parçacığı");
        let h = std::thread::spawn(move || {
            let _k = super::ses();
            std::thread::sleep(std::time::Duration::from_millis(300));
            olc("ses iş parçacığı");
            kare("ses iş parçacığı");
        });
        h.join().unwrap();
        println!("{:?}", super::rapor());
    }
}
