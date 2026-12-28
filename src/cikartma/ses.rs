//! GOS'la gelen çıkartmaların sesleri; hepsi kod içinde üretilir (48 kHz, tek kanal).

use crate::cue::{bell, buf, note, reverb, SR};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// Çıkartmanın sesi; sesi yoksa `None`.
pub fn hazir(ad: &str) -> Option<Arc<[f32]>> {
    static URETILEN: Mutex<BTreeMap<String, Arc<[f32]>>> = Mutex::new(BTreeMap::new());
    let mut u = URETILEN.lock().unwrap();
    if let Some(x) = u.get(ad) {
        return Some(x.clone());
    }
    let x: Arc<[f32]> = uret(ad)?.into();
    u.insert(ad.into(), x.clone());
    Some(x)
}

fn uret(ad: &str) -> Option<Vec<f32>> {
    let mut x = match ad {
        "gulme" => gulme(),
        "kalp" => kalp(),
        "uzgun" => uzgun(),
        "kizgin" => kizgin(),
        "saskin" => saskin(),
        "kutlama" => kutlama(),
        "oyun" => oyun(),
        "muzik" => muzik(),
        "alkis" => alkis(),
        "bo" => bo(),
        "sus" => sus(),
        _ => return None,
    };
    let tepe = x.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    x.iter_mut().for_each(|v| *v *= 0.4 / tepe);
    let n = x.len();
    let son = (0.04 * SR) as usize;
    for (k, v) in x[n - son..].iter_mut().enumerate() {
        *v *= 1.0 - (k + 1) as f32 / son as f32;
    }
    Some(x)
}

struct Gurultu(u32);

impl Gurultu {
    fn al(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
    /// 0–1
    fn oran(&mut self) -> f32 {
        self.al() * 0.5 + 0.5
    }
}

/// Bant geçiren süzgeç
struct Bant {
    b: f32,
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Bant {
    fn new(f: f32, q: f32) -> Bant {
        let w = TAU * f / SR;
        let al = w.sin() / (2.0 * q);
        Bant { b: al / (1.0 + al), a: [-2.0 * w.cos() / (1.0 + al), (1.0 - al) / (1.0 + al)], x: [0.0; 2], y: [0.0; 2] }
    }
    fn al(&mut self, x: f32) -> f32 {
        let y = self.b * (x - self.x[1]) - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// `at` sn'den başlayarak `dur` sn boyunca `f(saniye)` ile üretilen sesi ekler.
fn ekle(o: &mut [f32], at: f32, dur: f32, mut f: impl FnMut(f32) -> f32) {
    let bas = ((at * SR) as usize).min(o.len());
    let n = ((dur * SR) as usize).min(o.len() - bas);
    for (i, v) in o[bas..bas + n].iter_mut().enumerate() {
        *v += f(i as f32 / SR);
    }
}

/// Yumuşak başlayıp yumuşak biten zarf
fn zarf(t: f32, dur: f32, bas: f32, son: f32) -> f32 {
    (t / bas).min(1.0) * ((dur - t) / son).clamp(0.0, 1.0)
}

/// Üflemeli çalgı gibi: ses yükseldikçe parlaklaşır. `f(t)`: perde (Hz)
fn uflemeli(o: &mut [f32], at: f32, dur: f32, amp: f32, f: impl Fn(f32) -> f32) {
    let mut faz = 0f32;
    ekle(o, at, dur, |t| {
        faz = (faz + f(t) / SR).fract();
        let z = zarf(t, dur, 0.03, 0.07);
        (1..=10).map(|k| (TAU * k as f32 * faz).sin() * (-(k as f32 - 1.0) * (0.75 - 0.45 * z)).exp()).sum::<f32>() * z * amp
    });
}

fn vuru(o: &mut [f32], at: f32, f: f32, dur: f32, amp: f32) {
    let mut faz = 0f32;
    ekle(o, at, dur, |t| {
        faz += TAU * f * (1.0 + 1.6 * (-t / 0.025).exp()) / SR;
        (faz.sin() * 1.8).tanh() * (-t / (dur / 4.0)).exp() * (t / 0.002).min(1.0) * amp
    });
}

/// "Ha-ha-ha": boğaz sesi, iki ses yolu süzgecinden geçer.
fn gulme() -> Vec<f32> {
    let (mut o, mut g) = (buf(1.35), Gurultu(7));
    for i in 0..7 {
        let (at, dur) = (0.02 + i as f32 * 0.165, 0.12);
        let (mut a, mut b, mut c) = (Bant::new(850.0, 5.0), Bant::new(1350.0, 6.0), Bant::new(2900.0, 5.0));
        let perde = 420.0 - i as f32 * 22.0;
        let mut faz = 0f32;
        ekle(&mut o, at, dur, |t| {
            faz = (faz + perde * (1.0 + 0.25 * (-t / 0.03).exp()) / SR).fract();
            let ham = (1.0 - 2.0 * faz) * (t / 0.02).min(1.0) + g.al() * 0.5 * (-t / 0.02).exp();
            (a.al(ham) + 0.7 * b.al(ham) + 0.3 * c.al(ham)) * zarf(t, dur, 0.01, 0.05) * (1.0 - i as f32 * 0.06)
        });
    }
    o
}

fn kalp() -> Vec<f32> {
    let mut o = buf(2.0);
    for i in 0..3 {
        let at = 0.02 + i as f32 * 0.64;
        vuru(&mut o, at, 78.0, 0.26, 1.0);
        vuru(&mut o, at + 0.19, 96.0, 0.2, 0.7);
    }
    o
}

/// Üzgün trombon: inen dört nota, sonuncusu titreyerek düşer
fn uzgun() -> Vec<f32> {
    let mut o = buf(2.3);
    for (i, f) in [293.66f32, 277.18, 261.63].into_iter().enumerate() {
        uflemeli(&mut o, 0.02 + i as f32 * 0.36, 0.33, 0.8, move |t| f * (1.0 - 0.02 * (-t / 0.03).exp()));
    }
    uflemeli(&mut o, 1.1, 1.1, 1.0, |t| 246.94 * (1.0 - 0.11 * (t - 0.25).max(0.0)) * (1.0 + 0.022 * (TAU * 5.6 * t).sin() * (t / 0.3).min(1.0)));
    reverb(&mut o, 0.15, 0.6);
    o
}

/// Hırıltı ve burundan soluma
fn kizgin() -> Vec<f32> {
    let (mut o, mut g) = (buf(1.5), Gurultu(99));
    let (mut a, mut b, mut faz) = (Bant::new(420.0, 2.5), Bant::new(1100.0, 3.0), 0f32);
    ekle(&mut o, 0.0, 0.95, |t| {
        faz = (faz + (92.0 + 26.0 * (t * 3.3).sin() + 6.0 * g.al()) / SR).fract();
        let ham = ((1.0 - 2.0 * faz) * 2.2 + g.al() * 0.5).tanh() * (0.65 + 0.35 * (TAU * 27.0 * t).sin());
        (a.al(ham) + 0.8 * b.al(ham) + 0.15 * ham) * zarf(t, 0.95, 0.12, 0.2)
    });
    let mut s = Bant::new(1700.0, 0.9);
    ekle(&mut o, 1.02, 0.34, |t| s.al(g.al()) * zarf(t, 0.34, 0.03, 0.25) * 0.8);
    o
}

/// Yukarı kayan düdük, sonunda "pop"
fn saskin() -> Vec<f32> {
    let mut o = buf(1.0);
    let mut faz = 0f32;
    ekle(&mut o, 0.0, 0.62, |t| {
        faz += TAU * (430.0 * (1450f32 / 430.0).powf((t / 0.5).min(1.0)) * (1.0 + 0.025 * (TAU * 9.0 * t).sin())) / SR;
        (faz.sin() + 0.12 * (3.0 * faz).sin()) * zarf(t, 0.62, 0.03, 0.05) * 0.7
    });
    vuru(&mut o, 0.7, 420.0, 0.12, 0.9);
    o
}

fn kutlama() -> Vec<f32> {
    let (mut o, mut g) = (buf(2.4), Gurultu(5));
    for (at, f, d) in [(0.0, 523.25, 0.13), (0.15, 523.25, 0.13), (0.3, 523.25, 0.13), (0.45, 659.25, 0.28), (0.75, 587.33, 0.13), (0.9, 783.99, 0.9)] {
        for (k, a) in [(1.0, 0.7), (0.749, 0.35), (0.5, 0.35)] {
            uflemeli(&mut o, at, d, a, move |t| f * k * (1.0 + 0.006 * (TAU * 5.5 * t).sin()));
        }
    }
    // Konfeti
    for i in 0..2 {
        let mut s = Bant::new(1800.0, 0.8);
        ekle(&mut o, 0.9 + i as f32 * 0.22, 0.12, |t| s.al(g.al()) * (-t / 0.02).exp() * 3.0);
    }
    for i in 0..9 {
        bell(&mut o, 1.0 + i as f32 * 0.09 + g.oran() * 0.04, 2093.0 + g.oran() * 1800.0, 0.35, 0.16);
    }
    reverb(&mut o, 0.2, 0.65);
    o
}

/// Eski oyunlar gibi: kare dalgayla çıkan dizi
fn oyun() -> Vec<f32> {
    let mut o = buf(1.15);
    let mut kare = |at: f32, f: f32, dur: f32, amp: f32| {
        let mut faz = 0f32;
        ekle(&mut o, at, dur, |t| {
            faz = (faz + f / SR).fract();
            (if faz < 0.25 { 0.75 } else { -0.25 }) * zarf(t, dur, 0.002, 0.03) * amp
        });
    };
    for (i, f) in [523.25, 659.25, 783.99, 1046.5, 1318.5, 1568.0].into_iter().enumerate() {
        kare(i as f32 * 0.075, f, 0.075, 0.8);
        kare(i as f32 * 0.075, f / 2.0, 0.075, 0.4);
    }
    kare(0.45, 2093.0, 0.6, 0.5);
    kare(0.45, 1046.5, 0.6, 0.4);
    o
}

/// İki ölçülük küçük bir ritim
fn muzik() -> Vec<f32> {
    let (mut o, mut g) = (buf(2.6), Gurultu(31));
    let adim = 60.0 / 112.0 / 4.0;
    for i in 0..16 {
        let at = i as f32 * adim;
        if [0, 6, 8, 11].contains(&i) {
            vuru(&mut o, at, 62.0, 0.22, 1.0);
        }
        if [4, 12].contains(&i) {
            let mut s = Bant::new(1900.0, 0.7);
            ekle(&mut o, at, 0.16, |t| s.al(g.al()) * (-t / 0.045).exp() * 1.6);
        }
        if i % 2 == 0 {
            let mut s = Bant::new(8500.0, 1.2);
            ekle(&mut o, at, 0.05, |t| s.al(g.al()) * (-t / 0.012).exp() * 0.7);
        }
    }
    for (i, f) in [(0, 440.0), (3, 523.25), (6, 659.25), (8, 587.33), (11, 523.25), (14, 659.25)] {
        note(&mut o, i as f32 * adim, f, 0.45, 0.5, 0.8);
    }
    for (i, f) in [(0, 110.0), (3, 110.0), (6, 130.81), (8, 146.83), (11, 146.83), (14, 164.81)] {
        note(&mut o, i as f32 * adim, f, 0.3, 0.7, 1.2);
    }
    reverb(&mut o, 0.12, 0.55);
    o
}

/// Birkaç kişinin alkışı
fn alkis() -> Vec<f32> {
    let (mut o, mut g) = (buf(2.0), Gurultu(1234));
    for kisi in 0..7 {
        let k = kisi as f32;
        let (f, ara) = (880.0 + 190.0 * k, 0.17 + 0.013 * (k * 3.0 % 7.0));
        let mut at = 0.01 + 0.031 * (k * 5.0 % 7.0);
        while at < 1.8 {
            let mut s = Bant::new(f * (0.94 + 0.12 * g.oran()), 1.1);
            let amp = (0.6 + 0.4 * g.oran()) * (1.0 - (at - 1.1).max(0.0));
            ekle(&mut o, at, 0.07, |t| s.al(g.al()) * (-t / 0.012).exp() * (t / 0.0008).min(1.0) * amp);
            at += ara * (0.92 + 0.16 * g.oran());
        }
    }
    reverb(&mut o, 0.18, 0.5);
    o
}

/// Hayalet uğultusu
fn bo() -> Vec<f32> {
    let mut o = buf(2.2);
    for (kat, amp) in [(1.0, 0.8), (1.006, 0.35), (0.5, 0.3)] {
        let mut faz = 0f32;
        ekle(&mut o, 0.0, 1.7, |t| {
            let kayma = 300.0 + 270.0 * (std::f32::consts::PI * (t / 1.7).powf(0.8)).sin();
            faz += TAU * kayma * kat * (1.0 + 0.02 * (TAU * 5.2 * t).sin()) / SR;
            (faz.sin() + 0.25 * (2.0 * faz).sin()) * zarf(t, 1.7, 0.25, 0.5) * amp
        });
    }
    reverb(&mut o, 0.45, 0.75);
    o
}

/// "Şşşt"
fn sus() -> Vec<f32> {
    let (mut o, mut g) = (buf(0.95), Gurultu(77));
    let (mut a, mut b) = (Bant::new(3300.0, 1.4), Bant::new(5600.0, 1.2));
    ekle(&mut o, 0.0, 0.9, |t| {
        let n = g.al();
        (a.al(n) + 0.8 * b.al(n)) * zarf(t, 0.9, 0.09, 0.3)
    });
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hepsi_uretilir_ve_kirpmaz() {
        let adlar = ["gulme", "kalp", "uzgun", "kizgin", "saskin", "kutlama", "oyun", "muzik", "alkis", "bo", "sus"];
        for ad in adlar {
            let x = hazir(ad).unwrap();
            assert!((0.8..=2.7).contains(&(x.len() as f32 / SR)), "{ad}");
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 0.41), "{ad}");
            let guc = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            assert!((0.015..0.25).contains(&guc), "{ad} {guc}");
            assert!(x[x.len() - 1].abs() < 0.01, "{ad}");
            if let Some(d) = std::env::var_os("GOS_SES") {
                let v: Vec<u8> = x.iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect();
                std::fs::write(std::path::Path::new(&d).join(format!("{ad}.s16")), v).unwrap();
            }
        }
        assert!(hazir("selam").is_none());
    }
}
