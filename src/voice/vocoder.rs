//! LPC ses kodlayıcı (vocoder): sesin "ağız şekli" (spektral zarf) her 10 ms'de doğrusal
//! öngörüyle (24. derece) çıkarılır ve gırtlak titreşimi yerine yapay bir kaynakla yeniden
//! seslendirilir:
//!
//! - sabit perdeli darbe dizisi → klasik konuşan robot,
//! - girişin perdesini izleyen (yarım tona yuvarlanmış, kare dalga) darbeler → 8-bit oyun sesi,
//! - yalnızca gürültü → gerçek fısıltı (hayalet, yaşlı sesindeki nefes).
//!
//! Sürtünmeli sessizler ("s", "ş", "f") her zaman gürültüyle seslendirilir; anlaşılırlık korunur.

use super::pitch::{PitchTracker, ANALYSIS};
use super::{dot, hann, Rng, SR};

const ORD: usize = 24;
const WIN: usize = 960;
const HOP: usize = 480;
const PRE: f32 = 0.9;
/// Zarfın girişe göre gecikmesi (pencere ortası + ara değer): katmanları hizalamak için.
pub(super) const VOC_LAT: usize = 720;

#[derive(Clone, Copy)]
pub(super) enum Excite {
    /// Sabit perdeli darbe dizisi (Hz).
    Fixed(f32),
    /// Girişin perdesini izler: oran, yarım tona yuvarla, kare dalga (yalnızca tek harmonikler).
    Follow { ratio: f32, quantize: bool, square: bool },
    /// Yalnızca gürültü (fısıltı).
    Whisper,
}

pub(super) struct Vocoder {
    excite: Excite,
    /// Ön vurgulu giriş (halka)
    hist: Vec<f32>,
    pos: usize,
    since: usize,
    frame: Vec<f32>,
    k: [f32; ORD],
    dk: [f32; ORD],
    g: f32,
    dg: f32,
    bs: [f32; ORD + 1],
    pre_z: f32,
    de_z: f32,
    /// Ötümlülük (0 = gürültü, 1 = darbe) ve hedefi
    voicing: f32,
    v_tgt: f32,
    phase: f64,
    carry: f32,
    sign: f32,
    f0: f32,
    /// Perde izleme için ham giriş ve bulucu (yalnızca `Follow`)
    raw: Vec<f32>,
    raw_pos: usize,
    tracker: Option<Box<PitchTracker>>,
    rng: Rng,
}

impl Vocoder {
    pub(super) fn new(excite: Excite) -> Self {
        let follow = matches!(excite, Excite::Follow { .. });
        Vocoder {
            excite,
            hist: vec![0.0; WIN],
            pos: 0,
            since: 0,
            frame: vec![0.0; WIN],
            k: [0.0; ORD],
            dk: [0.0; ORD],
            g: 0.0,
            dg: 0.0,
            bs: [0.0; ORD + 1],
            pre_z: 0.0,
            de_z: 0.0,
            voicing: 0.0,
            v_tgt: 0.0,
            phase: 0.0,
            carry: 0.0,
            sign: 1.0,
            f0: match excite {
                Excite::Fixed(hz) => hz,
                _ => 150.0,
            },
            raw: if follow { vec![0.0; ANALYSIS] } else { Vec::new() },
            raw_pos: 0,
            tracker: if follow { Some(Box::new(PitchTracker::new())) } else { None },
            rng: Rng::new(0x1234_5678),
        }
    }

    pub(super) fn process(&mut self, io: &mut [f32]) {
        for v in io.iter_mut() {
            let x = *v;
            self.hist[self.pos] = x - PRE * self.pre_z;
            self.pre_z = x;
            if !self.raw.is_empty() {
                self.raw[self.raw_pos] = x;
                self.raw_pos = (self.raw_pos + 1) % ANALYSIS;
            }
            self.pos = (self.pos + 1) % WIN;
            self.since += 1;
            if self.since == HOP {
                self.since = 0;
                self.analyze();
            }
            for i in 0..ORD {
                self.k[i] += self.dk[i];
            }
            self.g += self.dg;
            self.voicing += 0.004 * (self.v_tgt - self.voicing);

            let e = self.excitation();
            // Tüm kutuplu kafes süzgeç (yansıma katsayıları ara değerlenirken bile kararlı).
            let mut f = e * self.g.max(0.0);
            for i in (1..=ORD).rev() {
                f -= self.k[i - 1] * self.bs[i - 1];
                self.bs[i] = self.bs[i - 1] + self.k[i - 1] * f;
            }
            self.bs[0] = f;
            // Ön vurguyu geri al.
            self.de_z = f + PRE * self.de_z;
            *v = self.de_z;
        }
    }

    fn excitation(&mut self) -> f32 {
        let noise = self.rng.uni() * 1.732; // birim güç
        if self.voicing < 0.01 {
            return noise;
        }
        // Darbe dizisi: periyot kesirli olabilir, darbe iki örneğe bölünür (titremesiz perde).
        let square = matches!(self.excite, Excite::Follow { square: true, .. });
        let rate = if square { 2.0 } else { 1.0 } * self.f0 as f64 / SR as f64;
        let amp = (1.0 / rate).sqrt() as f32; // birim güç
        let mut pulse = self.carry;
        self.carry = 0.0;
        self.phase += rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let frac = (self.phase / rate) as f32; // darbe bu kadar örnek önce olmalıydı
            let a = amp * self.sign;
            pulse += a * (1.0 - frac);
            self.carry = a * frac;
            if square {
                self.sign = -self.sign;
            }
        }
        self.voicing * pulse + (1.0 - self.voicing) * noise
    }

    fn analyze(&mut self) {
        // Pencere (en eski örnekten başlayarak).
        let mut ew = 0.0;
        for i in 0..WIN {
            let u = (2.0 * i as f32 / (WIN - 1) as f32 - 1.0).abs();
            let w = hann(u);
            self.frame[i] = self.hist[(self.pos + i) % WIN] * w;
            ew += w * w;
        }
        let mut r = [0f64; ORD + 1];
        for (j, rj) in r.iter_mut().enumerate() {
            *rj = dot(&self.frame[j..], &self.frame[..WIN - j]) as f64;
        }
        // Gürültü tabanı ve bant genişliği genişletme (keskin, çınlayan tepeleri yumuşatır).
        r[0] = r[0] * 1.0001 + 1e-10;
        for (j, rj) in r.iter_mut().enumerate().skip(1) {
            let a = 2.0 * std::f64::consts::PI * 40.0 * j as f64 / SR as f64;
            *rj *= (-0.5 * a * a).exp();
        }
        let (k, err) = levinson(&r);
        let g = ((err / ew as f64).max(0.0).sqrt()) as f32;
        for i in 0..ORD {
            self.dk[i] = (k[i] - self.k[i]) / HOP as f32;
        }
        self.dg = (g - self.g) / HOP as f32;

        // Ötümlülük: sıfır geçiş oranı (sürtünmeli sesler çok sık sıfırdan geçer).
        let zc = self.frame.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count() as f32 / WIN as f32;
        let mut v = ((0.22 - zc) / 0.12).clamp(0.0, 1.0);
        match self.excite {
            Excite::Whisper => v = 0.0,
            Excite::Fixed(_) => {}
            Excite::Follow { ratio, quantize, .. } => {
                let t = self.tracker.as_mut().expect("izleyici");
                for i in 0..ANALYSIS {
                    t.full[i] = self.raw[(self.raw_pos + i) % ANALYSIS];
                }
                t.analyze();
                if t.voiced {
                    let mut f = SR / t.period * ratio;
                    if quantize {
                        let n = (12.0 * (f / 440.0).log2()).round();
                        f = 440.0 * (n / 12.0).exp2();
                    }
                    self.f0 = f.clamp(50.0, 1000.0);
                } else {
                    v = v.min(0.2);
                }
            }
        }
        self.v_tgt = v;
    }
}

/// Levinson-Durbin: özilintiden yansıma katsayıları ve öngörü hatası enerjisi.
/// A(z) = 1 + Σ aᵢ z⁻ⁱ kuralıyla.
fn levinson(r: &[f64; ORD + 1]) -> ([f32; ORD], f64) {
    let mut a = [0f64; ORD + 1];
    a[0] = 1.0;
    let mut k = [0f32; ORD];
    let mut e = r[0];
    for i in 1..=ORD {
        if e <= 1e-12 {
            break;
        }
        let mut acc = r[i];
        for j in 1..i {
            acc += a[j] * r[i - j];
        }
        let ki = (-acc / e).clamp(-0.995, 0.995);
        let prev = a;
        for j in 1..i {
            a[j] = prev[j] + ki * prev[i - j];
        }
        a[i] = ki;
        e *= 1.0 - ki * ki;
        k[i - 1] = ki as f32;
    }
    (k, e)
}

#[cfg(test)]
pub(super) fn levinson_for_test(r: &[f64]) -> ([f32; ORD], Vec<f64>) {
    let mut rr = [0f64; ORD + 1];
    rr.copy_from_slice(&r[..=ORD]);
    let (k, _) = levinson(&rr);
    // k → a (adım adım yükseltme), karşılaştırma için
    let mut a = vec![0f64; ORD + 1];
    a[0] = 1.0;
    for i in 1..=ORD {
        let ki = k[i - 1] as f64;
        let prev = a.clone();
        for j in 1..i {
            a[j] = prev[j] + ki * prev[i - j];
        }
        a[i] = ki;
    }
    (k, a)
}

#[cfg(test)]
pub(super) const ORDER: usize = ORD;

#[cfg(test)]
pub(super) fn lattice_impulse(k: &[f32; ORD], n: usize) -> Vec<f32> {
    let mut bs = [0f32; ORD + 1];
    (0..n)
        .map(|t| {
            let mut f = if t == 0 { 1.0 } else { 0.0 };
            for i in (1..=ORD).rev() {
                f -= k[i - 1] * bs[i - 1];
                bs[i] = bs[i - 1] + k[i - 1] * f;
            }
            bs[0] = f;
            f
        })
        .collect()
}
