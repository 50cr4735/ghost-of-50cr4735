//! Windows zamanlayıcısına karşı koruma: gerçek zamanlı ses ve yayın, uygulama tepsideyken ya da
//! yayıncı tam ekran oyundayken de aksamasın.
//!
//! - **Güç kısıtlaması (EcoQoS):** Windows 11 penceresi görünmeyen süreçleri verimli çekirdeklere,
//!   düşük saat hızına ve seyrek zamanlayıcıya alabiliyor. Ses 20 ms'de bir, aktarıcı (relay) her pakette
//!   iş yapmak zorunda; bunu kapatırız.
//! - **İşlemci önceliği:** ses iş parçacıkları MMCSS "Pro Audio" görevine (Windows'un ses için ayırdığı,
//!   oyunun önüne geçen ama sistemi kilitlemeyen sınıf), yayın iş parçacıkları yüksek önceliğe alınır.
//! - **Ekran kartı önceliği:** oyun ekran kartını %100 kullanırken yayının kare dönüştürme işi sırada
//!   bekleyip saniyede birkaç kareye düşüyordu. Süreç ekran kartında "yüksek" sınıfa alınır (OBS de böyle yapar).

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

/// Süreç geneli: güç kısıtlamasını kapat, zamanlayıcıyı 1 ms'ye çek, önceliği "normalin üstü" yap.
/// Birden çok kez çağrılabilir (yalnızca ilki iş yapar).
pub fn surec() {
    static BIR: std::sync::Once = std::sync::Once::new();
    BIR.call_once(|| {
        if kapali() {
            not("öncelik ayarları kapalı (MOKOKO_ONCELIK=0)".into());
            return;
        }
        #[cfg(windows)]
        unsafe {
            use windows::Win32::System::Threading::*;
            let me = GetCurrentProcess();
            // ControlMask: bu bayrakları biz yönetiyoruz; StateMask 0: hiçbiri açık değil = hiç kısma.
            let st = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
                StateMask: 0,
            };
            let r = SetProcessInformation(
                me,
                ProcessPowerThrottling,
                &st as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            not(format!("güç kısıtlaması kapatma: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
            let r = windows::Win32::Media::timeBeginPeriod(1);
            not(format!("zamanlayıcı 1 ms: {}", if r == 0 { "tamam" } else { "olmadı" }));
            let r = SetPriorityClass(me, ABOVE_NORMAL_PRIORITY_CLASS);
            not(format!("süreç önceliği normalin üstü: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
        }
    });
}

/// İş parçacığı sona erince önceliği geri verir.
pub struct Koruma {
    #[cfg(windows)]
    mmcss: Option<windows::Win32::Foundation::HANDLE>,
}

impl Drop for Koruma {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(h) = self.mmcss.take() {
            unsafe {
                let _ = windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(h);
            }
        }
    }
}

/// Bu iş parçacığını gerçek zamanlı ses işine ayırır (mikrofon, hoparlör, ağdan alma, aktarma).
pub fn ses() -> Koruma {
    surec();
    if kapali() {
        return Koruma {
            #[cfg(windows)]
            mmcss: None,
        };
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
                return Koruma { mmcss: Some(h) };
            }
            Err(_) => {
                // MMCSS hizmeti kapalıysa düz yüksek öncelik
                let r = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
                not(format!("ses iş parçacıkları MMCSS olmadı, en yüksek öncelik: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
            }
        }
    }
    Koruma {
        #[cfg(windows)]
        mmcss: None,
    }
}

/// Bu iş parçacığını yayın işine ayırır (ekran yakalama/kodlama, yayın gönderme/alma).
pub fn yayin() {
    surec();
    if kapali() {
        return;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::*;
        kisma_yok();
        let r = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        not(format!("yayın iş parçacıkları yüksek öncelik: {}", if r.is_ok() { "tamam" } else { "olmadı" }));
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
    surec();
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
        olc("normal iş parçacığı");
        let h = std::thread::spawn(move || {
            let _k = super::ses();
            olc("ses iş parçacığı");
        });
        h.join().unwrap();
        println!("{:?}", super::rapor());
    }
}
