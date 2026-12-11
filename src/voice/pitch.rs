//! Perde (titreşim periyodu) bulucu: normalize özilinti, önce 4 kat seyreltilmiş sinyalde kaba
//! arama, sonra tam çözünürlükte ince ayar. Oktav hatalarına karşı korumalıdır.

use super::dot;

/// Perde arama aralığı (örnek cinsinden periyot): 80 örnek = 600 Hz, 800 örnek = 60 Hz.
pub(super) const P_MIN: usize = 80;
pub(super) const P_MAX: usize = 800;
/// Analiz penceresi: 1536 örnek (32 ms).
pub(crate) const ANALYSIS: usize = 1536;

pub(crate) struct PitchTracker {
    /// Çağıran, son `ANALYSIS` örneği buraya kopyalar.
    pub(crate) full: Vec<f32>,
    dec: Vec<f32>,
    sq_full: Vec<f64>,
    sq_dec: Vec<f64>,
    pub(crate) voiced: bool,
    /// Periyot (örnek, kesirli)
    pub(crate) period: f32,
}

impl PitchTracker {
    pub(crate) fn new() -> Self {
        PitchTracker {
            full: vec![0.0; ANALYSIS],
            dec: vec![0.0; ANALYSIS / 4],
            sq_full: vec![0.0; ANALYSIS + 1],
            sq_dec: vec![0.0; ANALYSIS / 4 + 1],
            voiced: false,
            period: 240.0,
        }
    }

    /// `full` içindeki pencereyi inceler; `voiced` ve `period` güncellenir.
    pub(crate) fn analyze(&mut self) {
        // Karelerin önek toplamları: her gecikme için enerjiler O(1)'de bulunur.
        let n = ANALYSIS / 4;
        for i in 0..n {
            let f = &self.full[4 * i..4 * i + 4];
            let v = (f[0] + f[1] + f[2] + f[3]) * 0.25;
            self.dec[i] = v;
            self.sq_dec[i + 1] = self.sq_dec[i] + (v * v) as f64;
        }
        for i in 0..ANALYSIS {
            self.sq_full[i + 1] = self.sq_full[i] + (self.full[i] * self.full[i]) as f64;
        }
        if self.sq_dec[n] / (n as f64) < 1e-6 {
            self.voiced = false;
            return;
        }
        let ncc = |x: &[f32], sq: &[f64], l: usize| -> f32 {
            let len = x.len();
            let c = dot(&x[l..], &x[..len - l]);
            let e = (sq[len] - sq[l]) * sq[len - l];
            c / (e.sqrt() as f32).max(1e-12)
        };
        let (lo, hi) = (P_MIN / 4, P_MAX / 4);
        let mut r = [0f32; P_MAX / 4 + 2];
        let mut best = 0f32;
        for lag in lo..=hi {
            let v = ncc(&self.dec, &self.sq_dec, lag);
            r[lag] = v;
            best = best.max(v);
        }
        if best < 0.55 {
            self.voiced = false;
            return;
        }
        // Alt oktav hatasından kaçın: en iyi değere yakın İLK tepeyi seç.
        let mut lag = lo;
        for l in lo..=hi {
            let left = if l > lo { r[l - 1] } else { f32::MIN };
            let right = r[l + 1];
            if r[l] >= 0.88 * best && r[l] >= left && r[l] >= right {
                lag = l;
                break;
            }
        }
        // Tam çözünürlükte ince ayar (±5 örnek) + parabolik ara değer.
        let fine = |center: usize| -> (f32, f32) {
            let lo_f = center.saturating_sub(5).max(P_MIN);
            let hi_f = (center + 5).min(P_MAX);
            let mut vals = [0f32; 11];
            let (mut bl, mut bv) = (lo_f, f32::MIN);
            for l in lo_f..=hi_f {
                let v = ncc(&self.full, &self.sq_full, l);
                vals[l - lo_f] = v;
                if v > bv {
                    bv = v;
                    bl = l;
                }
            }
            let mut p = bl as f32;
            if bl > lo_f && bl < hi_f {
                let (a, b, c) = (vals[bl - lo_f - 1], vals[bl - lo_f], vals[bl - lo_f + 1]);
                let d = a - 2.0 * b + c;
                if d.abs() > 1e-9 {
                    p += (0.5 * (a - c) / d).clamp(-0.5, 0.5);
                }
            }
            (p, bv)
        };
        let (mut p, bv) = fine(lag * 4);
        // Ani "oktav aşağı" sıçramalarını engelle: önceki periyot hâlâ güçlüyse onu izle.
        // (10 ms'de perdenin yarıya inmesi gerçek konuşmada olmaz; perde dalgalanması bunu yapar.)
        if self.voiced && p > 1.6 * self.period {
            let (q, qv) = fine(self.period.round() as usize);
            if qv >= 0.75 * bv {
                p = q;
            }
        }
        if self.voiced && (p - self.period).abs() < 0.15 * self.period {
            p = 0.6 * p + 0.4 * self.period;
        }
        self.period = p;
        self.voiced = true;
    }
}
