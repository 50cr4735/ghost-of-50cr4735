//! Yapay zekâ sesi: konuşmayı (tonlaması korunarak) başka bir sesle yeniden üretir (`crate::beatrice`).
//!
//! Model dosyaları uygulamayla gelmez; kullanıcı kendi Beatrice 2 modelini ekler (`crate::aimodel`).
//! İşlemcide, 10 ms'lik adımlarla çalışır; ekran kartı kullanmaz.

use crate::beatrice::{Converter, Stream48, Voice, Weights};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;

/// Seçilen yapay zekâ sesi
#[derive(Clone, Debug, PartialEq)]
pub struct AiSes {
    pub ad: String,
    /// Modelin kurulu olduğu klasör (`aimodel::Model::klasor`)
    pub klasor: PathBuf,
    /// Modeldeki konuşmacı sırası
    pub konusmaci: usize,
    /// Hedef ortalama perde (Hz): konuşanın sesi kalın da olsa ince de olsa buraya taşınır
    pub perde: f32,
    /// Tonlama ölçeği (1 = aynı)
    pub ifade: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum AiDurum {
    Kapali,
    Yukleniyor,
    Hazir,
    /// Model açılamadı: sessizlik gönderilir (gerçek ses sızmaz)
    Hata,
    /// Bilgisayar yetişemiyor: ses kesilebilir
    Yavas,
}

/// Motorun ses iş parçacığından arayüze: durum
#[derive(Default)]
pub struct AiGosterge(AtomicU32);

impl AiGosterge {
    pub fn durum(&self) -> AiDurum {
        match self.0.load(Ordering::Relaxed) {
            1 => AiDurum::Yukleniyor,
            2 => AiDurum::Hazir,
            3 => AiDurum::Hata,
            4 => AiDurum::Yavas,
            _ => AiDurum::Kapali,
        }
    }
    pub fn yaz(&self, d: AiDurum) {
        self.0.store(d as u32, Ordering::Relaxed);
    }
}

/// Son açılan model (ses kapatılıp açılınca yeniden okunmasın)
static BELLEK: Mutex<Option<(PathBuf, Arc<Weights>)>> = Mutex::new(None);

fn agirliklar(yol: &PathBuf) -> Result<Arc<Weights>, String> {
    let mut b = BELLEK.lock().unwrap();
    if let Some((_, w)) = b.as_ref().filter(|(p, _)| p == yol) {
        return Ok(w.clone());
    }
    let w = Arc::new(Weights::load(yol)?);
    *b = Some((yol.clone(), w.clone()));
    Ok(w)
}

/// Modeli bellekten atar (dosyası silinirken).
pub fn unut() {
    *BELLEK.lock().unwrap() = None;
}

/// 20 ms'lik kareler; bu kadar süren sessizlikten sonra model çalıştırılmaz (işlemci boşa yorulmasın).
const UYKU_KARE: u32 = 25;
/// Bunun altı sessizlik sayılır (−80 dBFS)
const SESSIZ: f32 = 1e-4;

/// Mikrofon iş parçacığındaki uç
pub struct AiStream {
    rx: mpsc::Receiver<Result<Stream48, String>>,
    st: Option<Stream48>,
    g: Arc<AiGosterge>,
    acilis: f32,
    /// Alçak frekans süzgeci (modelin çıkışında hafif doğru akım olabiliyor)
    hp: [f64; 4],
    sure: f32,
    sessiz: u32,
}

impl AiStream {
    /// Modeli arka planda yükler; bu çağrı beklemez.
    pub fn start(v: AiSes, g: Arc<AiGosterge>) -> Self {
        g.yaz(AiDurum::Yukleniyor);
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("ai-ses-yukle".into()).spawn(move || {
            let r = agirliklar(&v.klasor).and_then(|w| {
                let ses = Voice { spk: v.konusmaci, perde: v.perde, ifade: v.ifade, kaydirma: 0.0, formant: 0.0 };
                Ok(Stream48::new(Converter::new(&w, ses)?))
            });
            let _ = tx.send(r);
        });
        AiStream { rx, st: None, g, acilis: 0.0, hp: [0.0; 4], sure: 0.0, sessiz: 0 }
    }

    /// Yerinde işler (48 kHz). Model hazır değilse ya da açılamadıysa sessizlik yazar: gerçek ses sızmaz.
    pub fn process(&mut self, x: &mut [f32]) {
        if self.st.is_none() {
            match self.rx.try_recv() {
                Ok(Ok(s)) => {
                    self.st = Some(s);
                    self.g.yaz(AiDurum::Hazir);
                }
                Ok(Err(e)) => {
                    eprintln!("AI sesi açılamadı: {e}");
                    self.g.yaz(AiDurum::Hata);
                }
                Err(_) => {}
            }
        }
        let Some(st) = self.st.as_mut() else {
            x.fill(0.0);
            return;
        };
        self.sessiz = if x.iter().all(|v| v.abs() < SESSIZ) { self.sessiz.saturating_add(1) } else { 0 };
        if self.sessiz > UYKU_KARE {
            x.fill(0.0);
            return;
        }
        let t0 = Instant::now();
        st.process(x);
        for v in x.iter_mut() {
            // 2. dereceden Butterworth yüksek geçiren, 50 Hz (48 kHz)
            const B: [f64; 3] = [0.995_382_689_587_065, -1.990_765_379_174_130, 0.995_382_689_587_065];
            const A: [f64; 2] = [-1.990_744_059_505_049, 0.990_786_698_843_212];
            let h = &mut self.hp;
            let xv = *v as f64;
            let y = B[0] * xv + B[1] * h[0] + B[2] * h[1] - A[0] * h[2] - A[1] * h[3];
            *h = [xv, h[0], y, h[2]];
            self.acilis = (self.acilis + 1.0 / 960.0).min(1.0);
            *v = if y.is_finite() { y as f32 * self.acilis } else { 0.0 };
        }
        if !self.hp.iter().all(|v| v.is_finite()) {
            self.hp = [0.0; 4];
        }
        // İşlem süresinin sesin süresine oranı (1 = ancak yetişiyor)
        let oran = t0.elapsed().as_secs_f32() * 48_000.0 / x.len().max(1) as f32;
        self.sure += 0.02 * (oran - self.sure);
        let d = self.g.durum();
        if self.sure > 0.8 && d == AiDurum::Hazir {
            self.g.yaz(AiDurum::Yavas);
        } else if self.sure < 0.6 && d == AiDurum::Yavas {
            self.g.yaz(AiDurum::Hazir);
        }
    }
}

impl Drop for AiStream {
    fn drop(&mut self) {
        self.g.yaz(AiDurum::Kapali);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Model açılamazsa konuşanın gerçek sesi asla gönderilmez.
    #[test]
    fn model_yoksa_gercek_ses_sizmaz() {
        let g = Arc::new(AiGosterge::default());
        let v = AiSes { ad: "x".into(), klasor: "yok/boyle".into(), konusmaci: 0, perde: 300.0, ifade: 1.0 };
        let mut s = AiStream::start(v, g.clone());
        for _ in 0..100 {
            let mut x = [0.5f32; 960];
            s.process(&mut x);
            assert!(x.iter().all(|v| *v == 0.0));
            if g.durum() == AiDurum::Hata {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(g.durum(), AiDurum::Hata);
        drop(s);
        assert_eq!(g.durum(), AiDurum::Kapali);
    }

    /// Bir kaydı uygulamadaki gibi (20 ms'lik karelerle) dönüştürür ve hızını ölçer:
    /// MOKOKO_AI_MODEL=model_klasoru MOKOKO_AI_GIRIS=48k_mono.wav MOKOKO_AI_CIKIS=y.wav [MOKOKO_AI_PERDE=330] cargo test --release --lib ai_kayit -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ai_kayit() {
        let e = |k: &str| std::env::var(k).ok();
        let b = std::fs::read(e("MOKOKO_AI_GIRIS").expect("MOKOKO_AI_GIRIS")).unwrap();
        let i = b.windows(4).position(|w| w == b"data").unwrap() + 8;
        let mut x: Vec<f32> = b[i..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        let g = Arc::new(AiGosterge::default());
        let v = AiSes {
            ad: "deneme".into(),
            klasor: e("MOKOKO_AI_MODEL").expect("MOKOKO_AI_MODEL").into(),
            konusmaci: e("MOKOKO_AI_SES").and_then(|s| s.parse().ok()).unwrap_or(0),
            perde: e("MOKOKO_AI_PERDE").and_then(|s| s.parse().ok()).unwrap_or(330.0),
            ifade: e("MOKOKO_AI_IFADE").and_then(|s| s.parse().ok()).unwrap_or(1.2),
        };
        let mut s = AiStream::start(v, g.clone());
        while g.durum() == AiDurum::Yukleniyor {
            s.process(&mut [0.0; 960]);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(g.durum(), AiDurum::Hazir);
        let n = x.len();
        let (mut top, mut en) = (0.0f64, 0.0f64);
        for f in x.chunks_mut(960) {
            let t = Instant::now();
            s.process(f);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            top += ms;
            en = en.max(ms);
        }
        println!("{:.1} sn ses, işlemci: gerçek zamanın %{:.1}'i, en uzun kare {en:.1} ms (sınır 20)", n as f64 / 48e3, top / (n as f64 / 48.0) * 100.0);
        if let Some(p) = e("MOKOKO_AI_CIKIS") {
            let mut f = b[..i - 4].to_vec();
            f.extend_from_slice(&((n * 2) as u32).to_le_bytes());
            x.iter().for_each(|v| f.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
            std::fs::write(p, f).unwrap();
        }
    }
}
