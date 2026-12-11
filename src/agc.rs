//! Otomatik kazanç kontrolü (AGC) ve yumuşak sınırlayıcı.
//!
//! Kısık mikrofonlarda konuşmayı standart bir seviyeye (~ -18 dBFS RMS) yükseltir.
//! Kazanç yalnızca konuşma varken (VAD) uyarlanır: böylece sessizlikte arka plan
//! gürültüsü şişirilmez. Kazanç yavaş artar, hızlı düşer; ani yüksek seslerde
//! sınırlayıcı devreye girer, sinyal asla kırpılmaz.

/// Hedef konuşma seviyesi (RMS). 0.12 ≈ -18 dBFS
const TARGET: f32 = 0.12;
const MAX_GAIN: f32 = 31.6; // +30 dB
const MIN_GAIN: f32 = 0.5; // -6 dB

pub struct Agc {
    gain: f32,
    /// Konuşma seviyesinin yavaş izlenen tahmini (kazanç öncesi)
    level: f32,
    voiced_frames: u32,
}

impl Agc {
    pub fn new() -> Self {
        Agc { gain: 1.0, level: 0.0, voiced_frames: 0 }
    }

    pub fn gain_db(&self) -> f32 {
        20.0 * self.gain.log10()
    }

    /// Kazanç öncesi konuşma seviyesi (dBFS). Yeterince (≥1 sn) net konuşma duyulmadıysa None:
    /// sessiz odada ara sıra yanlış "konuşma" algılanan uğultu, sahte bir "çok kısık" uyarısı üretmesin.
    pub fn level_db(&self) -> Option<f32> {
        (self.voiced_frames >= 100).then(|| 20.0 * self.level.max(1e-6).log10())
    }

    /// `vad`: 0..1 konuşma olasılığı (RNNoise'tan).
    pub fn process(&mut self, x: &mut [f32], vad: f32) {
        let rms = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
        let old_gain = self.gain;

        // Gerçek konuşmada RNNoise VAD'ı genelde >0.9 verir; 0.6–0.85 arası çoğunlukla
        // klavye/uğultu gibi belirsiz seslerdir. -66 dBFS altı ise her durumda oda gürültüsüdür.
        if vad > 0.85 && rms > 5e-4 {
            self.voiced_frames += 1;
            // İlk konuşmada hızlı, sonra yavaş seviye takibi.
            let a = if self.voiced_frames < 20 { 0.3 } else { 0.05 };
            self.level = if self.level == 0.0 { rms } else { self.level * (1.0 - a) + rms * a };
            let desired = (TARGET / self.level).clamp(MIN_GAIN, MAX_GAIN);
            // Kazanç düşerken hızlı (~50 ms), artarken yavaş (~1 sn) — "pompalama" olmasın.
            let k = if desired < self.gain { 0.2 } else { 0.02 };
            self.gain *= (desired / self.gain).powf(k);
        }

        // Kazancı kare boyunca doğrusal geçir (cızırtı olmasın), sonra sınırla.
        let n = x.len() as f32;
        for (i, s) in x.iter_mut().enumerate() {
            let g = old_gain + (self.gain - old_gain) * (i as f32 + 1.0) / n;
            *s = soft_limit(*s * g);
        }
    }
}

/// 0.8'e kadar doğrusal, üstünde yumuşakça 1.0'a yaklaşır: asla kırpmaz.
pub fn soft_limit(x: f32) -> f32 {
    const K: f32 = 0.8;
    let a = x.abs();
    if a <= K {
        x
    } else {
        x.signum() * (K + (1.0 - K) * ((a - K) / (1.0 - K)).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kisik_sesi_yukseltir_kirpmaz() {
        let mut agc = Agc::new();
        let mut out_rms = 0.0;
        // 0.01 RMS'lik (çok kısık, ~ -40 dBFS) "konuşma", 3 saniye
        for f in 0..300 {
            let mut x: Vec<f32> = (0..480)
                .map(|i| 0.0141 * (2.0 * std::f32::consts::PI * 200.0 * (f * 480 + i) as f32 / 48000.0).sin())
                .collect();
            agc.process(&mut x, 0.95);
            assert!(x.iter().all(|s| s.abs() <= 1.0));
            out_rms = (x.iter().map(|s| s * s).sum::<f32>() / 480.0).sqrt();
        }
        assert!((out_rms - TARGET).abs() < 0.03, "çıkış rms {out_rms}");
        assert!(agc.gain_db() > 15.0);
    }

    #[test]
    fn sessizlikte_gurultuyu_sisirmez() {
        let mut agc = Agc::new();
        for _ in 0..300 {
            let mut x = vec![0.001f32; 480];
            agc.process(&mut x, 0.05); // konuşma yok
        }
        assert!((agc.gain_db()).abs() < 0.01);
    }

    #[test]
    fn sinirlayici() {
        assert_eq!(soft_limit(0.5), 0.5);
        assert!(soft_limit(5.0) <= 1.0 && soft_limit(5.0) > 0.99);
        assert!(soft_limit(-5.0) >= -1.0);
        assert!(soft_limit(0.9) < 0.9 && soft_limit(0.9) > 0.8);
    }
}
