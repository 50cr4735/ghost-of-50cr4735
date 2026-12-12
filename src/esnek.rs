//! Sesi perdesini değiştirmeden kısaltma / uzatma (gecikmeyi kare atmadan ayarlamak için).
//!
//! Konuşma birkaç milisaniyede bir kendini tekrarlar (perde periyodu). Tam bir periyot, iki ucu yumuşakça
//! harmanlanarak çıkarılır ya da bir kez daha çalınır: perde aynı kalır, konuşma birkaç yüzde hızlanır/yavaşlar.

use crate::codec::FRAME;

const EN_KISA: usize = 120; // 2,5 ms (400 Hz)
const EN_UZUN: usize = 600; // 12,5 ms (80 Hz)
const PENCERE: usize = 360; // benzerlik penceresi (7,5 ms)
const MS: f64 = 48.0;

/// Çözülmüş, çalınmayı bekleyen ses (kanal başına). Bir kişinin bir akışı.
pub struct Esnek {
    ses: Vec<Vec<f32>>,
    /// Son ayardan beri eklenen örnek
    gecen: usize,
}

impl Esnek {
    pub fn new(kanal: usize) -> Esnek {
        Esnek { ses: vec![Vec::with_capacity(FRAME * 3); kanal], gecen: 0 }
    }

    /// Bekleyen örnek (kanal başına)
    pub fn len(&self) -> usize {
        self.ses[0].len()
    }

    /// Yeni çözülmüş parçayı ekler. `ayar` ms: + kısalt, − uzat (0: olduğu gibi). Her seferinde en fazla bir periyot;
    /// gerçekte kısaltılan süreyi (ms) döner.
    pub fn ekle(&mut self, kanal: &[&[f32]], ayar: f64) -> f64 {
        let n = kanal[0].len();
        let eski = self.len();
        self.gecen = self.gecen.saturating_add(n);
        if let Some(p) = (ayar != 0.0 && n == FRAME).then(|| self.periyot(kanal, ayar)).flatten() {
            self.gecen = 0;
            let f = p.min(FRAME - p);
            for (s, x) in self.ses.iter_mut().zip(kanal) {
                // Kısaltma: x[0..f] → x[p..p+f] geçişi. Uzatma: x[0..p], sonra x[p..p+f] → x[0..f] geçişi.
                let (a, b) = if ayar > 0.0 { (&x[..f], &x[p..p + f]) } else { (&x[p..p + f], &x[..f]) };
                if ayar < 0.0 {
                    s.extend_from_slice(&x[..p]);
                }
                s.extend(a.iter().zip(b).enumerate().map(|(i, (a, b))| {
                    let w = (i as f32 + 0.5) / f as f32;
                    a * (1.0 - w) + b * w
                }));
                s.extend_from_slice(&x[if ayar > 0.0 { p + f } else { f }..]);
            }
        } else {
            for (s, x) in self.ses.iter_mut().zip(kanal) {
                s.extend_from_slice(x);
            }
        }
        (n as f64 - (self.len() - eski) as f64) / MS
    }

    /// Çıkarılacak / tekrarlanacak periyot (örnek); şimdi ayar yapılmamalıysa None.
    fn periyot(&self, kanal: &[&[f32]], ayar: f64) -> Option<usize> {
        let x: Vec<f32> = (0..FRAME).map(|i| kanal.iter().map(|k| k[i]).sum()).collect();
        let en_uzun = if ayar > 0.0 { (((ayar + 2.0) * MS) as usize).min(EN_UZUN) } else { EN_UZUN };
        if en_uzun < EN_KISA {
            return None;
        }
        // Sessizlikte ne yapılsa duyulmaz: 10 ms birden.
        if x.iter().all(|v| v.abs() < 0.003) {
            return Some(en_uzun.min(480));
        }
        // Konuşurken: kısaltma 100 ms'de bir, uzatma (gecikme yetmiyor, acele) 40 ms'de bir.
        let (ara, vazgec) = if ayar > 0.0 { (4800, 48_000) } else { (1920, 9600) };
        if self.gecen < ara {
            return None;
        }
        let a = &x[..PENCERE];
        let ea: f32 = a.iter().map(|v| v * v).sum();
        let (mut en_iyi, mut p) = (-1f32, 0);
        for k in EN_KISA..=en_uzun {
            let (mut xy, mut yy) = (0f32, 1e-9f32);
            for (u, v) in a.iter().zip(&x[k..k + PENCERE]) {
                xy += u * v;
                yy += v * v;
            }
            let c = xy / (ea * yy + 1e-12).sqrt();
            if c > en_iyi {
                (en_iyi, p) = (c, k);
            }
        }
        // Benzemeyen yerde harmanlama hafif boğukluk yapar: iyi yeri bekle, uzun süre gelmezse en iyisiyle yetin.
        (en_iyi > 0.85 || self.gecen >= vazgec).then_some(p)
    }

    /// `out` kadar sesi alır (kanal başına); yeterli ses olmalı.
    pub fn al<const N: usize>(&mut self, out: &mut [[f32; N]; 2]) {
        for (c, o) in out.iter_mut().enumerate() {
            let s = &self.ses[c.min(self.ses.len() - 1)];
            o.copy_from_slice(&s[..N]);
        }
        for s in &mut self.ses {
            s.drain(..N);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Perde aynı kalmalı, süre değişmeli, tık olmamalı (ardışık örnek farkı asıl sinyalinkini aşmamalı).
    #[test]
    fn perde_korunur_tik_olmaz() {
        for hz in [90.0, 140.0, 220.0, 350.0] {
            for ayar in [30.0, -30.0] {
                let mut k = 0u64;
                let mut kare = || -> Vec<f32> {
                    (0..FRAME)
                        .map(|_| {
                            let t = k as f64 / 48_000.0;
                            k += 1;
                            (1..6).map(|h| (TAU * hz * h as f64 * t).sin() / h as f64).sum::<f64>() as f32 * 0.15
                        })
                        .collect()
                };
                let (mut e, mut fark) = (Esnek::new(1), 0.0);
                let mut asil = 0f32;
                for _ in 0..100 {
                    let x = kare();
                    asil = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(asil, f32::max);
                    fark += e.ekle(&[&x], ayar);
                }
                let y = &e.ses[0];
                assert!((y.len() as f64 - (96_000.0 - fark * MS)).abs() < 1.0);
                assert!(fark * ayar > 0.0 && fark.abs() > 40.0, "{hz} Hz, {ayar}: yalnızca {fark:.1} ms");
                let sicrama = y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
                assert!(sicrama < asil * 1.1, "{hz} Hz: tık ({sicrama} / {asil})");
                // Temel frekansın yükselen sıfır geçişleri: tüm harmonikler eş evreli, periyot başına bir belirgin geçiş
                let g = y.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 / (y.len() as f64 / 48_000.0);
                println!("{hz} Hz, ayar {ayar}: {:.0} ms değişti, perde {g:.1} Hz", -fark);
                assert!((g / hz - 1.0).abs() < 0.03, "{hz} Hz → {g}");
            }
        }
    }
}
