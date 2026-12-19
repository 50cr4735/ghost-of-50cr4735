//! Yayının bilgisayar sesi: bilgisayarda çalan her şey yakalanır — **GOS'un kendisi hariç** (oda sesleri yayına geri
//! dönmesin, yankı olmasın). Yakalama sisteme özgüdür (`ses`: Windows'ta ses_win.rs, Linux'ta linux/ses.rs). Ses Opus
//! ile kodlanıp yalnızca izleyenlere gönderilir; izleyicide motor bunu konuşmalarla birlikte karıştırır.

pub use super::ses::yakala;
use super::transport::StreamOut;
use crate::codec::{Encoder, FRAME};
use crate::engine::{Net, KIND_STREAM_AUDIO};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Stereo. Her paket bir öncekinin yedeğini de taşıdığı için hattaki veri bunun iki katıdır.
pub const KBPS: i32 = 128;
/// Ghost odasında (Tor) hat dardır.
pub const KBPS_TOR: i32 = 96;
/// Yedekle birlikte tek UDP paketine sığsın (~1200 bayt)
const EN_BUYUK: usize = 580;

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

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{thread, time::Duration};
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
