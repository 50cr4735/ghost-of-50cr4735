//! Güçlü gürültü bastırma: DeepFilterNet3 (Schröter vd., MIT/Apache-2.0).
//!
//! RNNoise yalnızca sabit gürültüyü (fan, uğultu) iyi bastırır; klavye ve fare tıkırtıları gibi ani
//! sesler geçer. DeepFilterNet3 48 kHz'de, 10 ms'lik adımlarla çalışan küçük bir sinir ağıdır:
//! konuşma dışındaki her şeyi (tıkırtı, fan, trafik, köpek…) bastırır, işlemcide gerçek zamanlı
//! çalışır. Burada düşük gecikmeli (ileriye bakmayan) "LL" sürümü kullanılır.

use df::tract::{DfParams, DfTract, RuntimeParams};
use ndarray::{ArrayView2, ArrayViewMut2};
use std::io::Read;

/// DeepFilterNet3'ün adım boyu (48 kHz'de 10 ms)
pub const HOP: usize = 480;

pub struct Denoiser {
    df: DfTract,
    out: Vec<f32>,
    /// Son adımın konuşma/gürültü oranı tahmini (dB). Konuşma algılama için kullanılabilir.
    pub lsnr: f32,
}

/// Gömülü modeli (DeepFilterNet3-LL, 16 bit ağırlıklar) açar.
fn model() -> Result<DfParams, String> {
    let hata = |e: &dyn std::fmt::Display| format!("Gürültü modeli açılamadı: {e}");
    let mut paket = Vec::new();
    flate2::read::DeflateDecoder::new(&include_bytes!(concat!(env!("OUT_DIR"), "/dfn3ll.bin"))[..])
        .read_to_end(&mut paket)
        .map_err(|e| hata(&e))?;
    let dosyalar = crate::yarim::ac(&paket).ok_or_else(|| hata(&"paket bozuk"))?;
    drop(paket);
    // Kütüphane modeli yalnızca .tar.gz olarak alıyor: bellekte sıkıştırmadan paketle.
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::none()));
    for (ad, veri) in dosyalar {
        let mut h = tar::Header::new_gnu();
        h.set_size(veri.len() as u64);
        h.set_mode(0o644);
        tar.append_data(&mut h, ad, &veri[..]).map_err(|e| hata(&e))?;
    }
    let gz = tar.into_inner().and_then(|g| g.finish()).map_err(|e| hata(&e))?;
    // SAFETY: `from_bytes` imzası 'static istiyor ama veriyi okuyup kopyalıyor, hiçbir yerde saklamıyor
    // (deep_filter v0.5.6, sürüm sabit). `gz` çağrı boyunca yaşıyor.
    let s: &'static [u8] = unsafe { std::slice::from_raw_parts(gz.as_ptr(), gz.len()) };
    DfParams::from_bytes(s).map_err(|e| hata(&e))
}

impl Denoiser {
    /// `atten_db`: gürültünün en fazla ne kadar kısılacağı (100 = sınırsız). Çok sert bastırma
    /// sessizlikte "boşluk" hissi verir; 30–40 dB doğaldır.
    pub fn new(atten_db: f32) -> Result<Self, String> {
        Self::with_params(model()?, atten_db)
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

/// Uyanırken modele yeniden dinletilen geçmiş (5 × 10 ms): iç durumu güncel sese otursun.
const ISINMA: usize = 5;
/// Bu kadar adım (1 sn) ses çıkmazsa uyu.
const UYKU: u32 = 100;

/// Konuşulmuyorken gürültü modelini durduran sarmalayıcı. Model sessizlikte de aynı işi yapar (bir çekirdeğin
/// ~%11–17'si) ama sonucu hep "hiçbir şey"dir. Burada ucuz bir algılayıcı oda gürültüsünün düzeyini band band
/// izler: herhangi bir bandda onun üstüne çıkan ilk 10 ms'de model uyanır, o 10 ms de işlenir (sözcük başı
/// kaybolmaz). Uykudaki çıkış, modelin gürültüye uyguladığı en çok kısmadır.
pub struct Uyuyan {
    d: Denoiser,
    fft: crate::yanki::Fft,
    t: Vec<f32>,
    f: Vec<realfft::num_complex::Complex32>,
    pencere: Vec<f32>,
    gecmis: std::collections::VecDeque<[f32; HOP]>,
    taban: [f32; BAND.len()],
    sessiz: u32,
    kis: f32,
    uyuyor: bool,
}

/// Algılama bandları (50 Hz'lik frekans sırası): 100 Hz – 16 kHz
const BAND: [(usize, usize); 9] = [(2, 8), (8, 16), (16, 26), (26, 40), (40, 60), (60, 90), (90, 140), (140, 210), (210, 320)];

impl Uyuyan {
    pub fn new(atten_db: f32) -> Result<Self, String> {
        Ok(Uyuyan {
            d: Denoiser::new(atten_db)?,
            fft: crate::yanki::Fft::new(2 * HOP),
            t: vec![0.0; 2 * HOP],
            f: vec![Default::default(); HOP + 1],
            pencere: (0..2 * HOP).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / (2 * HOP) as f32).sin().powi(2)).collect(),
            gecmis: Default::default(),
            taban: [0.0; BAND.len()],
            sessiz: 0,
            kis: 10f32.powf(-atten_db / 20.0),
            uyuyor: false,
        })
    }

    pub fn uyuyor(&self) -> bool {
        self.uyuyor
    }

    /// Oda gürültüsünün üstünde bir ses var mı?
    fn ses_var(&mut self, x: &[f32]) -> bool {
        match self.gecmis.back() {
            Some(g) => self.t[..HOP].copy_from_slice(g),
            None => self.t[..HOP].fill(0.0),
        }
        self.t[HOP..].copy_from_slice(x);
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

    /// `x` HOP uzunluğunda; yerinde işler.
    pub fn process(&mut self, x: &mut [f32]) {
        let mut ham = [0f32; HOP];
        ham.copy_from_slice(x);
        let var = self.ses_var(x);
        if self.uyuyor && var {
            self.uyuyor = false;
            self.sessiz = 0;
            for g in self.gecmis.iter_mut() {
                self.d.process(g); // çıktısı gerekmez (g zaten atılacak)
            }
            self.gecmis.clear();
        }
        if self.uyuyor {
            x.iter_mut().for_each(|v| *v *= self.kis);
        } else {
            self.d.process(x);
            let guc = x.iter().map(|v| v * v).sum::<f32>() / HOP as f32;
            self.sessiz = if var || guc > 1e-6 { 0 } else { self.sessiz + 1 };
            self.uyuyor = self.sessiz >= UYKU;
        }
        if self.gecmis.len() == ISINMA {
            self.gecmis.pop_front();
        }
        self.gecmis.push_back(ham);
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
        temiz.truncate(temiz.len() / HOP * HOP);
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
            let (mut a, mut b) = (Denoiser::new(60.0).unwrap(), Uyuyan::new(60.0).unwrap());
            let (mut ya, mut yb) = (x.clone(), x.clone());
            let t = std::time::Instant::now();
            a.process(&mut ya);
            let ta = t.elapsed().as_secs_f64();
            let (mut uyku, mut enk) = (0, 0f64);
            let t = std::time::Instant::now();
            for h in yb.chunks_exact_mut(HOP) {
                let t = std::time::Instant::now();
                b.process(h);
                enk = enk.max(t.elapsed().as_secs_f64() * 1e3);
                uyku += b.uyuyor() as usize;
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
                "{ad:16} işlemci %{:.1} → %{:.1}, uyku %{:.0}, en yavaş 10 ms: {enk:.1} ms, konuşmada fark {:.1} dB, kayıp {kayip}/{say}",
                ta / sn * 100.0,
                tb / sn * 100.0,
                uyku as f64 * 100.0 / (x.len() / HOP) as f64,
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

/// Yarı hassasiyette gömülen modelin çıktısı, kütüphanedeki asıl (36 MB) modelinkiyle aynı mı?
/// `MOKOKO_ASIL=…/DeepFilterNet3_ll_onnx.tar.gz MOKOKO_TEMIZ=konusma48k.wav cargo test --release yari_hassas -- --ignored --nocapture`
#[cfg(test)]
mod yarim {
    use super::*;

    #[test]
    #[ignore]
    fn yari_hassas_model_ayni() {
        let (Ok(asil), Ok(p)) = (std::env::var("MOKOKO_ASIL"), std::env::var("MOKOKO_TEMIZ")) else { return };
        let raw = std::fs::read(p).unwrap();
        let at = raw.windows(4).position(|w| w == b"data").unwrap() + 8;
        let mut s = 7u32;
        let mut x: Vec<f32> = raw[at..]
            .chunks_exact(2)
            .map(|b| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0 + ((s >> 16) as f32 / 65536.0 - 0.5) * 0.02
            })
            .collect();
        x.truncate(x.len() / HOP * HOP);
        let mut y = x.clone();
        let b: &'static [u8] = Box::leak(std::fs::read(asil).unwrap().into_boxed_slice());
        let t = std::time::Instant::now();
        let mut a = Denoiser::with_params(DfParams::from_bytes(b).unwrap(), 60.0).unwrap();
        let ta = t.elapsed();
        let t = std::time::Instant::now();
        let mut k = Denoiser::new(60.0).unwrap();
        println!("açılış: asıl {ta:?}, yarı hassas {:?}", t.elapsed());
        a.process(&mut x);
        k.process(&mut y);
        let guc = |v: &mut dyn Iterator<Item = f32>| v.map(|x| (x * x) as f64).sum::<f64>();
        let fark = 10.0 * (guc(&mut x.iter().zip(&y).map(|(a, b)| a - b)) / guc(&mut x.iter().copied())).log10();
        println!("iki modelin çıktısı arasındaki fark: {fark:.1} dB");
        assert!(fark < -50.0);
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
