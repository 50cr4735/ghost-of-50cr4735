//! Fon müziğinin hoparlör çıkışı. Görüşmenin akışı gecikme olmasın diye saniyede 100 kez uyanır; müzikte gecikme
//! önemsizdir: 200 ms'lik ses önden verilir, saniyede 10 kez uyanılır. Sistemin varsayılan hoparlöründen çalar.

/// Aygıtta önden duran ses ve uyanma aralığı (ms)
const GECIKME: (u32, u32) = (200, 100);

/// `f`, verilen sessiz yere sıradaki sesi ekler (48 kHz; sol, sağ, sol, sağ…); ikinci değer, ondan önce çalınacak kare
/// sayısıdır. `false` döndürünce bekleyen ses çalınır ve aygıt kapatılır; çağıran iş parçacığı o ana dek bekler.
#[cfg(windows)]
pub fn cal(mut f: impl FnMut(&mut [f32], usize) -> bool + Send + 'static) -> Result<(), String> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Threading::{AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW};

    /// COM bu iş parçacığında açık kaldığı sürece tutulur.
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    unsafe fn kimlik(d: &IMMDevice) -> windows::core::Result<String> {
        let p = d.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s)
    }
    let bekle = || std::thread::sleep(std::time::Duration::from_millis(GECIKME.1 as u64));
    // Varsayılan hoparlör değişince ya da çıkarılınca yenisi açılır.
    let mut ac = || unsafe {
        let liste: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let varsayilan = || liste.GetDefaultAudioEndpoint(eRender, eConsole);
        loop {
            let aygit = varsayilan()?;
            let ad = kimlik(&aygit)?;
            let ses: IAudioClient = aygit.Activate(CLSCTX_ALL, None)?;
            let cevir = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            ses.Initialize(AUDCLNT_SHAREMODE_SHARED, cevir, GECIKME.0 as i64 * 10_000, 0, &crate::video::ses::format(true), None)?;
            let (boy, yaz) = (ses.GetBufferSize()?, ses.GetService::<IAudioRenderClient>()?);
            for tur in 0u32.. {
                let Ok(dolu) = ses.GetCurrentPadding() else { break };
                let bos = boy - dolu;
                if bos > 0 {
                    let Ok(yer) = yaz.GetBuffer(bos) else { break };
                    let x = std::slice::from_raw_parts_mut(yer as *mut f32, bos as usize * 2);
                    x.fill(0.0);
                    let surer = f(x, dolu as usize);
                    let verildi = yaz.ReleaseBuffer(bos, 0);
                    if !surer {
                        bekle();
                        bekle();
                        let _ = ses.Stop();
                        return Ok(());
                    }
                    if verildi.is_err() || tur == 0 && ses.Start().is_err() {
                        break;
                    }
                }
                bekle();
                if tur % 20 == 19 && varsayilan().and_then(|d| kimlik(&d)).is_ok_and(|y| y != ad) {
                    break;
                }
            }
            bekle();
        }
    };
    unsafe {
        let _com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok().then_some(Com);
        let oncelik = AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut 0);
        let r = ac().map_err(|e: windows::core::Error| e.to_string());
        if let Ok(h) = oncelik {
            let _ = AvRevertMmThreadCharacteristics(h);
        }
        r
    }
}

#[cfg(not(windows))]
pub fn cal(f: impl FnMut(&mut [f32], usize) -> bool + Send + 'static) -> Result<(), String> {
    use crate::audio::{start_output, uc, Kaynak};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::{self, Thread};
    use std::time::Duration;

    struct Fon<F> {
        f: F,
        bitti: Arc<AtomicBool>,
        bekleyen: Thread,
    }
    impl<F: FnMut(&mut [f32], usize) -> bool + Send + 'static> Kaynak for Fon<F> {
        const GECIKME: (u32, u32) = GECIKME;
        fn al(&mut self, x: &mut [f32]) -> bool {
            x.fill(0.0);
            let once = (GECIKME.0 as usize * 48).saturating_sub(x.len() / 2);
            if !self.bitti.load(Ordering::Relaxed) && !(self.f)(x, once) {
                self.bitti.store(true, Ordering::Relaxed);
                self.bekleyen.unpark();
            }
            true
        }
    }
    let (bitti, koptu) = (Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
    let (akis, hiz, _) = start_output(None, uc(Fon { f, bitti: bitti.clone(), bekleyen: thread::current() }), koptu.clone())?;
    if hiz != 48_000 {
        return Err(format!("Hoparlör 48 kHz yerine {hiz} Hz istiyor"));
    }
    akis.play()?;
    while !bitti.load(Ordering::Relaxed) {
        if koptu.load(Ordering::Relaxed) {
            return Err("Ses cihazının bağlantısı kesildi".into());
        }
        thread::park_timeout(Duration::from_secs(1));
    }
    thread::sleep(Duration::from_millis(GECIKME.0 as u64));
    Ok(())
}
