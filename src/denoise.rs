//! Güçlü gürültü bastırma: DeepFilterNet3 (Schröter vd., MIT/Apache-2.0).
//!
//! RNNoise yalnızca sabit gürültüyü (fan, uğultu) iyi bastırır; klavye ve fare tıkırtıları gibi ani
//! sesler geçer. DeepFilterNet3 48 kHz'de, 10 ms'lik adımlarla çalışan bir sinir ağıdır: konuşma dışındaki her şeyi
//! (tıkırtı, fan, trafik, köpek…) bastırır, işlemcide gerçek zamanlı çalışır. Burada düşük gecikmeli (ileriye
//! bakmayan) "LL" sürümü kullanılır; ağın kendisi `dfn.rs`'dedir.

use crate::codec::FRAME;
use crate::dfn::{Dfn, HOP};

/// Bir karedeki (20 ms) adım sayısı
pub const ADIM: usize = FRAME / HOP;
/// Uyanırken modele yeniden dinletilen geçmiş (5 × 10 ms): iç durumu güncel sese otursun.
const ISINMA: usize = 5;
/// Bu kadar adım (1 sn) ses çıkmazsa uyu.
const UYKU: u32 = 100;
/// Modelin konuşma/gürültü oranı tahmini bu kadar adım (50 ms) boyunca artıysa konuşma sayılır: gürültüde tek tük
/// adımlar da artı çıkabilir.
const KONUSMA: u32 = 5;

/// Konuşulmuyorken gürültü modelini durduran sarmalayıcı. Model sessizlikte de aynı işi yapar ama sonucu hep "hiçbir
/// şey"dir. Burada ucuz bir algılayıcı oda gürültüsünün düzeyini band band izler: herhangi bir bandda onun üstüne
/// çıkan ilk 10 ms'de model uyanır, o 10 ms de işlenir (sözcük başı kaybolmaz). Uykudaki çıkış sessizliktir: modelin
/// 60 dB kıstığı gürültü de zaten duyulmaz, sonraki adımlar da (bkz. `codec::Encoder`) dinlenebilir.
pub struct Uyuyan {
    d: Dfn,
    fft: crate::yanki::Fft,
    t: Vec<f32>,
    f: Vec<realfft::num_complex::Complex32>,
    pencere: Vec<f32>,
    /// Son adımların işlenmemiş sesi; en sonda içinde bulunulan kare
    gecmis: [f32; ISINMA * HOP + FRAME],
    taban: [f32; BAND.len()],
    sessiz: u32,
    konusma: u32,
    uyuyor: bool,
}

/// Algılama bandları (50 Hz'lik frekans sırası): 100 Hz – 16 kHz
const BAND: [(usize, usize); 9] = [(2, 8), (8, 16), (16, 26), (26, 40), (40, 60), (60, 90), (90, 140), (140, 210), (210, 320)];

impl Uyuyan {
    /// `atten_db`: gürültünün en fazla ne kadar kısılacağı
    pub fn new(atten_db: f32) -> Self {
        Uyuyan {
            d: Dfn::new(atten_db),
            fft: crate::yanki::Fft::new(2 * HOP),
            t: vec![0.0; 2 * HOP],
            f: vec![Default::default(); HOP + 1],
            pencere: (0..2 * HOP).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / (2 * HOP) as f32).sin().powi(2)).collect(),
            gecmis: [0.0; ISINMA * HOP + FRAME],
            taban: [0.0; BAND.len()],
            sessiz: 0,
            konusma: 0,
            uyuyor: false,
        }
    }

    /// Geçmişin `i`. adımında oda gürültüsünün üstünde bir ses var mı?
    fn ses_var(&mut self, i: usize) -> bool {
        self.t.copy_from_slice(&self.gecmis[(i - 1) * HOP..(i + 1) * HOP]);
        self.t.iter_mut().zip(&self.pencere).for_each(|(a, b)| *a *= b);
        self.fft.ileri(&mut self.t, &mut self.f);
        let mut var = false;
        for (t, (a, b)) in self.taban.iter_mut().zip(BAND) {
            // 1e-6·genişlik: ~ -95 dBFS; bunun altı (sayısal sessizlik) ses sayılmaz
            let e = self.f[a..b].iter().map(|c| c.norm_sqr()).sum::<f32>() + 1e-6 * (b - a) as f32;
            if *t == 0.0 {
                *t = e;
            }
            // Dar (pes) bandların enerjisi daha çok dalgalanır: eşikleri daha yüksek.
            let esik = if b - a < 12 { 8.0 } else { 5.0 };
            var |= e > esik * *t;
            // Gürültü düzeyi: altındaysa hızla in, biraz üstündeyse ortala, çok üstündeyse (ses) ağır ağır çık.
            *t = if e < *t * 3.0 { *t + 0.05 * (e - *t) } else { *t * 1.005 };
        }
        var
    }

    /// Yerinde işler. Dönen: karenin her 10 ms'sinde konuşma var mı?
    pub fn process(&mut self, x: &mut [f32; FRAME]) -> [bool; ADIM] {
        self.gecmis.copy_within(FRAME.., 0);
        self.gecmis[ISINMA * HOP..].copy_from_slice(x);
        let var: [bool; ADIM] = std::array::from_fn(|i| self.ses_var(ISINMA + i));
        let mut konusma = [false; ADIM];
        if self.uyuyor && var == konusma {
            x.fill(0.0);
            return konusma;
        }
        let mut lsnr = [0f32; ADIM];
        if self.uyuyor {
            // Uyanış: geçmiş de dinletilir, çıktısının yalnızca bu kareye düşeni kullanılır.
            (self.uyuyor, self.sessiz) = (false, 0);
            let mut g = self.gecmis;
            lsnr.copy_from_slice(&self.d.isle(&mut g)[ISINMA..]);
            x.copy_from_slice(&g[ISINMA * HOP..]);
        } else {
            lsnr.copy_from_slice(self.d.isle(x));
        }
        for (i, h) in x.chunks_exact(HOP).enumerate() {
            let guc = h.iter().map(|v| v * v).sum::<f32>() / HOP as f32;
            self.sessiz = if var[i] || guc > 1e-6 { 0 } else { self.sessiz + 1 };
            self.konusma = if lsnr[i] > 0.0 { self.konusma + 1 } else { 0 };
            konusma[i] = self.konusma >= KONUSMA;
        }
        self.uyuyor = self.sessiz >= UYKU;
        konusma
    }
}

/// Uyuyan model sürekli çalışanla aynı konuşmayı vermeli.
/// `MOKOKO_TEMIZ=konusma48k.wav cargo test --release uyku_konusmayi -- --ignored --nocapture`
#[cfg(test)]
mod uyku {
    use super::*;

    #[test]
    #[ignore]
    fn uyku_konusmayi_bozmaz() {
        let Ok(p) = std::env::var("MOKOKO_TEMIZ") else { return };
        let raw = std::fs::read(p).unwrap();
        let at = raw.windows(4).position(|w| w == b"data").unwrap() + 8;
        let c: Vec<f32> = raw[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        // 3 sn konuşma, 5 sn sessizlik
        let mut temiz = Vec::new();
        for k in c.chunks(144_000).take(12) {
            temiz.extend_from_slice(k);
            temiz.resize(temiz.len() + 240_000, 0.0);
        }
        temiz.truncate(temiz.len() / FRAME * FRAME);
        for (ad, gur, kis) in [("sessiz oda", 0.0001f32, 0.3f32), ("fan", 0.004, 1.0), ("fan, kısık ses", 0.004, 0.15), ("gürültülü fan", 0.02, 1.0)] {
            let (mut s, mut lp) = (9u32, 0f32);
            let x: Vec<f32> = temiz
                .iter()
                .map(|t| {
                    s ^= s << 13;
                    s ^= s >> 17;
                    s ^= s << 5;
                    let r = s as f32 / u32::MAX as f32 * 2.0 - 1.0;
                    lp += 0.1 * (r - lp);
                    t * kis + gur * (lp * 4.0 + r * 0.3)
                })
                .collect();
            let (mut a, mut b) = (Dfn::new(60.0), Uyuyan::new(60.0));
            let (mut ya, mut yb) = (x.clone(), x.clone());
            let t = std::time::Instant::now();
            ya.chunks_exact_mut(FRAME).for_each(|c| {
                a.isle(c);
            });
            let ta = t.elapsed().as_secs_f64();
            let (mut uyku, mut enk) = (0, 0f64);
            let t = std::time::Instant::now();
            for h in yb.chunks_exact_mut(FRAME) {
                let t = std::time::Instant::now();
                b.process(h.try_into().unwrap());
                enk = enk.max(t.elapsed().as_secs_f64() * 1e3);
                uyku += b.uyuyor as usize;
            }
            let tb = t.elapsed().as_secs_f64();
            let sn = x.len() as f64 / 48_000.0;
            let e = |v: &[f32]| v.iter().map(|x| (x * x) as f64).sum::<f64>();
            // Konuşma içeren (sürekli modelin çıktısında > -50 dBFS) 10 ms'lerde fark
            let (mut ses, mut fark, mut kayip, mut say) = (0.0, 0.0, 0, 0);
            for (p, q) in ya.chunks_exact(HOP).zip(yb.chunks_exact(HOP)) {
                if e(p) > 1e-5 * HOP as f64 {
                    ses += e(p);
                    fark += p.iter().zip(q).map(|(a, b)| ((a - b) * (a - b)) as f64).sum::<f64>();
                    say += 1;
                    kayip += (e(q) < 0.25 * e(p)) as usize;
                }
            }
            println!(
                "{ad:16} işlemci %{:.1} → %{:.1}, uyku %{:.0}, en yavaş kare: {enk:.1} ms, konuşmada fark {:.1} dB, kayıp {kayip}/{say}",
                ta / sn * 100.0,
                tb / sn * 100.0,
                uyku as f64 * 100.0 / (x.len() / FRAME) as f64,
                10.0 * (fark / ses).log10()
            );
            assert!(kayip * 200 <= say, "konuşma parçaları kayboldu");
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
        let n = clean.len() / FRAME * FRAME;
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

        let mut den = Dfn::new(100.0);
        let mut y = noisy.clone();
        let t = std::time::Instant::now();
        y.chunks_exact_mut(FRAME).for_each(|c| {
            den.isle(c);
        });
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
