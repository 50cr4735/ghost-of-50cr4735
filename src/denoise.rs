//! Güçlü gürültü bastırma: DeepFilterNet3 (Schröter vd., MIT/Apache-2.0).
//!
//! RNNoise yalnızca sabit gürültüyü (fan, uğultu) iyi bastırır; klavye ve fare tıkırtıları gibi ani
//! sesler geçer. DeepFilterNet3 48 kHz'de, 10 ms'lik adımlarla çalışan küçük bir sinir ağıdır:
//! konuşma dışındaki her şeyi (tıkırtı, fan, trafik, köpek…) bastırır, işlemcide gerçek zamanlı
//! çalışır. Burada düşük gecikmeli (ileriye bakmayan) "LL" sürümü kullanılır.

use df::tract::{DfParams, DfTract, RuntimeParams};
use ndarray::{ArrayView2, ArrayViewMut2};

/// DeepFilterNet3'ün adım boyu (48 kHz'de 10 ms)
pub const HOP: usize = 480;

pub struct Denoiser {
    df: DfTract,
    out: Vec<f32>,
    /// Son adımın konuşma/gürültü oranı tahmini (dB). Konuşma algılama için kullanılabilir.
    pub lsnr: f32,
}

impl Denoiser {
    /// `atten_db`: gürültünün en fazla ne kadar kısılacağı (100 = sınırsız). Çok sert bastırma
    /// sessizlikte "boşluk" hissi verir; 30–40 dB doğaldır.
    pub fn new(atten_db: f32) -> Result<Self, String> {
        Self::with_params(DfParams::default(), atten_db)
    }

    pub fn with_params(p: DfParams, atten_db: f32) -> Result<Self, String> {
        let rp = RuntimeParams::default_with_ch(1).with_atten_lim(atten_db).with_post_filter(0.02);
        let df = DfTract::new(p, &rp).map_err(|e| format!("DeepFilterNet açılamadı: {e}"))?;
        debug_assert_eq!(df.hop_size, HOP);
        Ok(Denoiser { df, out: vec![0.0; HOP], lsnr: 0.0 })
    }

    /// Algoritmik gecikme (örnek): STFT penceresi + ileriye bakma.
    pub fn latency(&self) -> usize {
        self.df.fft_size - self.df.hop_size + self.df.lookahead * self.df.hop_size
    }

    /// `x` uzunluğu HOP'un katı olmalı; yerinde işler.
    pub fn process(&mut self, x: &mut [f32]) {
        for chunk in x.chunks_exact_mut(HOP) {
            let inp = ArrayView2::from_shape((1, HOP), &*chunk).unwrap();
            let outv = ArrayViewMut2::from_shape((1, HOP), &mut self.out[..]).unwrap();
            match self.df.process(inp, outv) {
                Ok(l) => {
                    self.lsnr = l;
                    chunk.copy_from_slice(&self.out);
                }
                // Model hatası olursa sesi kesmek yerine işlenmemiş sesi geçir.
                Err(_) => self.lsnr = 0.0,
            }
        }
    }
}

/// `MOKOKO_TEMIZ=konusma48k.wav cargo test --release denoise -- --ignored --nocapture`
/// Temiz konuşmaya klavye tıkırtısı + fan gürültüsü ekler; RNNoise ile DeepFilterNet3'ü karşılaştırır.
#[cfg(test)]
mod tests {
    use super::*;

    fn read_wav(p: &str) -> Vec<f32> {
        let raw = std::fs::read(p).unwrap();
        let at = raw.windows(4).position(|w| w == b"data").unwrap() + 8;
        raw[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
    }

    fn add_noise(clean: &[f32]) -> Vec<f32> {
        let mut rng = 0x1234_5678u32;
        let mut r = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        let mut noisy = clean.to_vec();
        let mut lp = 0.0;
        for v in noisy.iter_mut() {
            lp += 0.05 * (r() - lp);
            *v += lp * 0.04; // fan
        }
        // tıkırtılar: rastgele aralıklarla (60–150 ms) 4 ms'lik çift tık (bas + bırak)
        let mut i = 1000;
        while i + 3000 < noisy.len() {
            for (off, amp) in [(0usize, 0.35f32), (2200, 0.2)] {
                for k in 0..250 {
                    noisy[i + off + k] += r() * amp * (-(k as f32) / 35.0).exp();
                }
            }
            i += 2900 + ((r() + 1.0) * 2200.0) as usize;
        }
        noisy
    }

    /// (sessizlikteki artık / giriş dB, konuşmada çıkışın temiz sese göre SNR'si dB)
    fn score(clean: &[f32], noisy: &[f32], y: &[f32], delay: usize) -> (f32, f32) {
        let (mut ni, mut no, mut sig, mut err) = (0f64, 0f64, 0f64, 0f64);
        for f in 50..(clean.len() - delay) / 480 - 1 {
            let c = &clean[f * 480..(f + 1) * 480];
            let e = c.iter().map(|v| v * v).sum::<f32>() / 480.0;
            let yy = &y[f * 480 + delay..(f + 1) * 480 + delay];
            if e < 1e-6 {
                ni += noisy[f * 480..(f + 1) * 480].iter().map(|v| (v * v) as f64).sum::<f64>();
                no += yy.iter().map(|v| (v * v) as f64).sum::<f64>();
            } else if e > 1e-3 {
                sig += c.iter().map(|v| (v * v) as f64).sum::<f64>();
                err += c.iter().zip(yy).map(|(a, b)| ((a - b) * (a - b)) as f64).sum::<f64>();
            }
        }
        ((10.0 * (no / ni).log10()) as f32, (10.0 * (sig / err).log10()) as f32)
    }

    /// Çıkışın girişe göre gecikmesini (örnek) bulur.
    fn find_delay(clean: &[f32], y: &[f32]) -> usize {
        (0..1500).max_by_key(|&d| {
            let c: f64 = clean[48_000..96_000].iter().zip(&y[48_000 + d..]).map(|(a, b)| (a * b) as f64).sum();
            (c * 1e6) as i64
        }).unwrap()
    }

    #[test]
    #[ignore]
    fn tikirtilari_bastirir() {
        let Ok(p) = std::env::var("MOKOKO_TEMIZ") else { return };
        let clean = read_wav(&p);
        let n = clean.len() / HOP * HOP;
        let clean = &clean[..n];
        let noisy = add_noise(clean);
        let secs = n as f32 / 48_000.0;
        let (s0, p0) = score(clean, &noisy, &noisy, 0);
        println!("İşlenmemiş        : sessizlikte {s0:6.1} dB, konuşmada SNR {p0:5.1} dB");

        let mut rn = nnnoiseless::DenoiseState::new();
        let mut z = noisy.clone();
        let (mut a, mut b) = ([0f32; 480], [0f32; 480]);
        for c in z.chunks_exact_mut(480) {
            for (d, x) in a.iter_mut().zip(c.iter()) {
                *d = x * 32767.0;
            }
            rn.process_frame(&mut b, &a);
            for (x, d) in c.iter_mut().zip(b.iter()) {
                *x = d / 32767.0;
            }
        }
        let d = find_delay(clean, &z);
        let (s1, p1) = score(clean, &noisy, &z, d);
        println!("RNNoise           : sessizlikte {s1:6.1} dB, konuşmada SNR {p1:5.1} dB, gecikme {} ms", d / 48);

        let mut den = Denoiser::new(100.0).unwrap();
        let mut y = noisy.clone();
        let t = std::time::Instant::now();
        den.process(&mut y);
        let rtf = t.elapsed().as_secs_f32() / secs;
        let d = find_delay(clean, &y);
        let (s2, p2) = score(clean, &noisy, &y, d);
        println!("DeepFilterNet3-LL : sessizlikte {s2:6.1} dB, konuşmada SNR {p2:5.1} dB, gecikme {} ms, işlemci {:.1}% (bir çekirdek)", d / 48, rtf * 100.0);
        if let Ok(o) = std::env::var("MOKOKO_SES_CIKTI") {
            let w = |name: &str, x: &[f32]| {
                let mut b = Vec::new();
                let nb = (x.len() * 2) as u32;
                b.extend_from_slice(b"RIFF");
                b.extend_from_slice(&(36 + nb).to_le_bytes());
                b.extend_from_slice(b"WAVEfmt ");
                for v in [16u32, 1 | (1 << 16), 48_000, 96_000, 2 | (16 << 16)] {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                b.extend_from_slice(b"data");
                b.extend_from_slice(&nb.to_le_bytes());
                for v in x {
                    b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
                }
                std::fs::write(std::path::Path::new(&o).join(name), b).unwrap();
            };
            w("gurultulu.wav", &noisy);
            w("rnnoise.wav", &z);
            w("deepfilter.wav", &y);
        }
        assert!(s2 < s1 - 10.0, "DeepFilterNet tıkırtıları RNNoise'dan belirgin daha iyi bastırmalı");
        assert!(p2 > p1, "konuşma kalitesi RNNoise'dan iyi olmalı");
    }
}

#[cfg(test)]
mod hiz {
    /// Ölçüm: DeepFilterNet3 20 ms'lik sesi kaç ms'de işliyor (tek çekirdek)? 1'den küçük olmalı;
    /// yavaş (verimlilik) çekirdeklerde ya da yük altında bu oran yükselir.
    #[test]
    #[ignore]
    fn gercek_zaman_orani() {
        let mut d = super::Denoiser::new(60.0).unwrap();
        let mut x: Vec<f32> = (0..48_000 * 10).map(|i| ((i as f32 * 0.03).sin() * 0.2) + ((i * 7919 % 1000) as f32 / 1000.0 - 0.5) * 0.05).collect();
        let t = std::time::Instant::now();
        let mut worst = 0f64;
        for ch in x.chunks_mut(480) {
            let a = std::time::Instant::now();
            d.process(ch);
            worst = worst.max(a.elapsed().as_secs_f64() * 1000.0);
        }
        let s = t.elapsed().as_secs_f64();
        println!("10 sn ses {:.2} sn'de işlendi: gerçek zamanın %{:.0}'i; en yavaş 10 ms'lik parça {worst:.1} ms", s, s * 10.0);
    }
}
