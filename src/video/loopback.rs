//! Yayının bilgisayar sesi: Windows'un "işlem geri döngüsü" (process loopback) ile bilgisayarda çalan
//! her şey yakalanır — **Mokoko'nun kendisi hariç** (oda sesleri yayına geri dönmesin, yankı olmasın).
//! Windows 10 2004 (20H1) ve üstü gerekir. Ses Opus ile kodlanıp yalnızca izleyenlere gönderilir;
//! izleyicide motor bunu konuşmalarla birlikte karıştırır.

use super::gpu::err;
use super::transport::StreamOut;
use crate::codec::{Encoder, FRAME};
use crate::engine::{Net, KIND_STREAM_AUDIO};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::core::{implement, Interface, Ref};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{IAgileObject, IAgileObject_Impl, BLOB};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcessId, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

const RATE: u32 = 48_000;
/// Stereo. Her paket bir öncekinin yedeğini de taşıdığı için hattaki veri bunun iki katıdır.
pub const KBPS: i32 = 128;
/// Ghost odasında (Tor) hat dardır.
pub const KBPS_TOR: i32 = 96;
/// Yedekle birlikte tek UDP paketine sığsın (~1200 bayt)
const EN_BUYUK: usize = 580;

#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct Done(Mutex<Option<mpsc::Sender<()>>>);

impl IAgileObject_Impl for Done_Impl {}

impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _op: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        if let Some(tx) = self.0.lock().unwrap().take() {
            let _ = tx.send(());
        }
        Ok(())
    }
}

/// `pid` verilirse yalnızca o programın (ve alt işlemlerinin), yoksa Mokoko (ve alt işlemleri) dışındaki
/// tüm bilgisayar seslerini yakalayan ses istemcisi.
unsafe fn activate(pid: Option<u32>) -> Result<IAudioClient, String> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid.unwrap_or_else(|| GetCurrentProcessId()),
                ProcessLoopbackMode: if pid.is_some() {
                    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
                } else {
                    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
                },
            },
        },
    };
    let pv = PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB { cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: &mut params as *mut _ as *mut u8 },
                },
            }),
        },
    };
    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Done(Mutex::new(Some(tx))).into();
    let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&pv), &handler)
        .map_err(|e| err("Bilgisayar sesi yakalanamıyor (Windows 10 2004 ya da üstü gerekir)", e))?;
    // PROPVARIANT bir yığın değişkenini gösteriyor: serbest bırakılmamalı.
    std::mem::forget(pv);
    rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "Bilgisayar sesi: Windows yanıt vermedi".to_string())?;
    let mut hr = windows::core::HRESULT(0);
    let mut unk = None;
    op.GetActivateResult(&mut hr, &mut unk).map_err(|e| err("Bilgisayar sesi", e))?;
    hr.ok().map_err(|e| err("Bilgisayar sesi", e))?;
    unk.ok_or("Bilgisayar sesi: istemci yok")?.cast().map_err(|e| err("Bilgisayar sesi", e))
}

fn format(float: bool) -> WAVEFORMATEX {
    let bits = if float { 32 } else { 16 };
    let align = 2 * bits / 8;
    WAVEFORMATEX {
        wFormatTag: if float { 3 } else { 1 }, // WAVE_FORMAT_IEEE_FLOAT / WAVE_FORMAT_PCM
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * align as u32,
        nBlockAlign: align,
        wBitsPerSample: bits,
        cbSize: 0,
    }
}

pub struct Loopback {
    running: Arc<AtomicBool>,
    /// Son 20 ms'nin tepe düzeyi (f32 bitleri): arayüzde "ses geliyor" göstergesi
    pub level: Arc<AtomicU32>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Loopback {
    /// Bilgisayar sesini (`pid` verilirse yalnızca o programınkini) yakalayıp `out`'un izleyicilerine göndermeye başlar.
    pub fn start(net: Net, out: Arc<StreamOut>, pid: Option<u32>, kbps: i32) -> Result<Loopback, String> {
        let level = Arc::new(AtomicU32::new(0));
        let lv = level.clone();
        let mut gonder = Gonderici::new(kbps, net, out)?;
        let (running, t) = yakala("mokoko-yayin-ses", pid, Box::new(move |pcm: &[f32]| gonder.ekle(pcm, &lv)))?;
        Ok(Loopback { running, level, thread: Mutex::new(Some(t)) })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Yakalanan ses (48 kHz stereo, sol-sağ sırayla) bu işleve parça parça verilir.
pub type PcmFn = Box<dyn FnMut(&[f32]) + Send>;

/// Mokoko dışındaki bilgisayar seslerini (`pid` verilirse yalnızca o programınkini) ayrı bir iş parçacığında yakalar.
/// Dönen bayrak indirilince iş parçacığı biter.
pub fn yakala(ad: &str, pid: Option<u32>, mut f: PcmFn) -> Result<(Arc<AtomicBool>, JoinHandle<()>), String> {
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let t = thread::Builder::new()
        .name(ad.into())
        .spawn(move || {
            super::capture::init_thread();
            let _oncelik = crate::oncelik::ses();
            let setup = unsafe {
                (|| -> Result<(IAudioClient, IAudioCaptureClient, HANDLE, bool), String> {
                    let client = activate(pid)?;
                    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
                    if client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &format(true), None).is_err() {
                        // Bazı sistemlerde yalnızca 16 bit kabul edilir; istemci yeniden açılmalı.
                        let c2 = activate(pid)?;
                        c2.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &format(false), None)
                            .map_err(|e| err("Bilgisayar sesi başlatılamadı", e))?;
                        return finish(c2, false);
                    }
                    finish(client, true)
                })()
            };
            let (client, cap, ev, float) = match setup {
                Ok(x) => {
                    let _ = tx.send(Ok(()));
                    x
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            dongu(&cap, ev, float, &r, &mut f);
            unsafe {
                let _ = client.Stop();
                let _ = CloseHandle(ev);
            }
        })
        .map_err(|e| e.to_string())?;
    match rx.recv() {
        Ok(Ok(())) => Ok((running, t)),
        Ok(Err(e)) => {
            let _ = t.join();
            Err(e)
        }
        Err(_) => Err("Bilgisayar sesi başlatılamadı".into()),
    }
}

unsafe fn finish(client: IAudioClient, float: bool) -> Result<(IAudioClient, IAudioCaptureClient, HANDLE, bool), String> {
    let ev = CreateEventW(None, false, false, None).map_err(|e| err("Olay", e))?;
    client.SetEventHandle(ev).map_err(|e| err("Bilgisayar sesi", e))?;
    let cap: IAudioCaptureClient = client.GetService().map_err(|e| err("Bilgisayar sesi", e))?;
    client.Start().map_err(|e| err("Bilgisayar sesi başlatılamadı", e))?;
    Ok((client, cap, ev, float))
}

fn dongu(cap: &IAudioCaptureClient, ev: HANDLE, float: bool, running: &AtomicBool, f: &mut PcmFn) {
    let mut pcm: Vec<f32> = Vec::with_capacity(FRAME * 8); // sol, sağ, sol, sağ…
    while running.load(Ordering::Relaxed) {
        if unsafe { WaitForSingleObject(ev, 100) } != WAIT_OBJECT_0 {
            continue;
        }
        loop {
            let n = unsafe { cap.GetNextPacketSize() }.unwrap_or(0);
            if n == 0 {
                break;
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            if unsafe { cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }.is_err() {
                break;
            }
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            for i in 0..frames as usize {
                let v = if silent || data.is_null() {
                    [0.0; 2]
                } else if float {
                    let p = data as *const f32;
                    unsafe { [*p.add(i * 2), *p.add(i * 2 + 1)] }
                } else {
                    let p = data as *const i16;
                    unsafe { [*p.add(i * 2) as f32 / 32768.0, *p.add(i * 2 + 1) as f32 / 32768.0] }
                };
                pcm.extend_from_slice(&v);
            }
            unsafe {
                let _ = cap.ReleaseBuffer(frames);
            }
        }
        if !pcm.is_empty() {
            f(&pcm);
            pcm.clear();
        }
    }
}

/// Yayının sesi: 20 ms'lik Opus kareleri yalnızca izleyenlere gider.
struct Gonderici {
    enc: Encoder,
    net: Net,
    out: Arc<StreamOut>,
    pcm: Vec<f32>,
    opus: Vec<u8>,
    prev: Vec<u8>,
    seq: u32,
}

impl Gonderici {
    fn new(kbps: i32, net: Net, out: Arc<StreamOut>) -> Result<Gonderici, String> {
        let enc = Encoder::new_music(kbps).map_err(|e| format!("Ses kodlayıcı: {e:?}"))?;
        Ok(Gonderici { enc, net, out, pcm: Vec::with_capacity(FRAME * 8), opus: vec![0u8; EN_BUYUK], prev: Vec::new(), seq: 0 })
    }

    fn ekle(&mut self, yeni: &[f32], level: &AtomicU32) {
        self.pcm.extend_from_slice(yeni);
        while self.pcm.len() >= FRAME * 2 {
            let frame: Vec<f32> = self.pcm.drain(..FRAME * 2).map(|x| x.clamp(-1.0, 1.0)).collect();
            level.store(frame.iter().fold(0f32, |m, x| m.max(x.abs())).to_bits(), Ordering::Relaxed);
            let watchers = self.out.watcher_ids();
            if watchers.is_empty() {
                self.prev.clear();
                continue;
            }
            let Ok(len) = self.enc.encode(&frame, &mut self.opus) else { continue };
            // [sıra u32][uzunluk u16][opus][önceki karenin opus'u (kayıp için yedek)]
            let mut body = Vec::with_capacity(6 + len + self.prev.len());
            body.extend_from_slice(&self.seq.to_be_bytes());
            body.extend_from_slice(&(len as u16).to_be_bytes());
            body.extend_from_slice(&self.opus[..len]);
            let net = &self.net;
            let (yedekli, yedeksiz): (Vec<u64>, Vec<u64>) = watchers.iter().partition(|w| net.yedek_gerek(**w));
            if !yedeksiz.is_empty() {
                net.send_many(&yedeksiz, KIND_STREAM_AUDIO, &body);
            }
            if !yedekli.is_empty() {
                body.extend_from_slice(&self.prev);
                net.send_many(&yedekli, KIND_STREAM_AUDIO, &body);
            }
            self.prev.clear();
            self.prev.extend_from_slice(&self.opus[..len]);
            self.seq = self.seq.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, Config, Engine, Security, Session, VirtualIo};
    use crate::video::StreamInfo;

    /// Başka bir işlemin çaldığı Windows sesi yakalanmalı. Hoparlörden kısa bir ses çıkar.
    #[test]
    #[ignore]
    fn bilgisayar_sesi() {
        let tum = olc(false, true);
        let (program, baska) = (olc(true, true), olc(true, false));
        println!("tüm bilgisayar: {tum:.3}, yalnızca çalan program: {program:.3}, başka program seçiliyken: {baska:.3}");
        assert!(tum > 0.01 && program > 0.01, "ses yakalanmadı");
        assert!(baska < 0.001, "seçilmeyen programın sesi yayına girdi");
    }

    /// `sec`: yalnızca bir programı yakala; `calan`: o program sesi çalan mı, yoksa sessiz başka biri mi.
    fn olc(sec: bool, calan: bool) -> f32 {
        let sock = engine::bind_socket(Some(0), false).unwrap();
        let cfg = Config {
            denoise: false,
            agc: false,
            virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
            ..Config::default()
        };
        let e = Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets: vec![] }, cfg, Arc::new(|_| {})).unwrap();
        let out = Arc::new(StreamOut::start(e.net(), StreamInfo { id: 1, width: 0, height: 0, fps: 30, kbps: 1000, audio: true, ended: false }));
        let mut peak = 0f32;
        let ps = |k: &str| std::process::Command::new("powershell").args(["-NoProfile", "-Command", k]).spawn().unwrap();
        let cal = r"Start-Sleep 2; (New-Object Media.SoundPlayer 'C:\Windows\Media\Windows Notify Email.wav').PlaySync()";
        // Tüm bilgisayar kipinde alt işlemlerimizin sesi hariçtir: sesi bizden bağımsız bir işlem çalmalı (WMI başlatır).
        let mut child = if sec {
            ps(cal)
        } else {
            let k = cal.replace('\'', "''");
            ps(&format!("Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{{CommandLine='powershell -NoProfile -WindowStyle Hidden -Command \"{k}\"'}} | Out-Null"))
        };
        let mut sessiz = ps("Start-Sleep 8");
        let pid = sec.then(|| if calan { child.id() } else { sessiz.id() });
        let lb = Loopback::start(e.net(), out.clone(), pid, KBPS).unwrap();
        for _ in 0..140 {
            thread::sleep(Duration::from_millis(50));
            peak = peak.max(f32::from_bits(lb.level.load(Ordering::Relaxed)));
        }
        let _ = child.wait();
        let _ = sessiz.kill();
        let _ = sessiz.wait();
        lb.stop();
        out.stop();
        e.stop();
        peak
    }
}
