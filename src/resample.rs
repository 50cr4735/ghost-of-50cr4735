//! Akış tabanlı örnekleme hızı dönüştürücü (pencerelenmiş sinc, çok fazlı süzgeç).
//! Cihaz 48 kHz değilse (ör. 44.1 kHz ya da 16 kHz Bluetooth mikrofon) devreye girer.
//!
//! Her çıkış örneği, girişteki komşu örneklerin ağırlıklı toplamıdır; ağırlıklar (faz başına bir dizi) baştan
//! hesaplanır. Yeni hızın taşıyamayacağı tizler süzülür: kübik yöntemdeki gibi yankılanıp bozulmaya dönüşmez.
//! Gecikme: düşük olan hızda 32 örnek (44.1 kHz'de 0,7 ms).

/// Süzgeç uzunluğu (düşük olan hızda örnek)
const UZUNLUK: f64 = 64.0;
/// Kaiser penceresi: durdurma bandı ~80 dB
const BETA: f64 = 7.9;
/// Hız oranı bundan çok faz gerektiriyorsa (alışılmadık hızlar) en yakın faz kullanılır.
const EN_COK_FAZ: u64 = 2048;

pub struct Resampler {
    /// Faz sayısı ve her çıkış örneğinde ilerlenen faz (sadeleşmiş çıkış / giriş hızı)
    l: u64,
    m: u64,
    faz: u64,
    tablo_faz: usize,
    n: usize,
    /// `tablo_faz` × `n` ağırlık
    tablo: Vec<f32>,
    /// Geçmiş + yeni giriş; `buf[..n]` sıradaki çıkışın penceresi
    buf: Vec<f32>,
    passthrough: bool,
}

/// Sıfırıncı derece değiştirilmiş Bessel işlevi (Kaiser penceresi için).
fn i0(x: f64) -> f64 {
    let (mut t, mut s) = (1.0, 1.0);
    for k in 1..40 {
        t *= (x / 2.0 / k as f64).powi(2);
        s += t;
    }
    s
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        let (a, b) = (in_rate.max(1) as u64, out_rate.max(1) as u64);
        let passthrough = a == b;
        let g = {
            let (mut x, mut y) = (a, b);
            while y != 0 {
                (x, y) = (y, x % y);
            }
            x
        };
        let (l, m) = (b / g, a / g);
        let tablo_faz = l.min(EN_COK_FAZ) as usize;
        // Yavaşlatırken süzgeç giriş örneği cinsinden uzar, kesim çıkış hızının yarısına iner.
        let oran = (b as f64 / a as f64).min(1.0);
        let n = ((UZUNLUK / oran).ceil() as usize).next_multiple_of(8);
        // Kesim: geçiş bandı düşük hızın yarısında bitsin (44.1 kHz'de 18,5 kHz'e kadar düz)
        let gecis = (80.0 - 8.0) / (2.285 * std::f64::consts::TAU * UZUNLUK);
        let fc = (0.5 - gecis / 2.0) * oran;
        let mut tablo = Vec::new();
        if !passthrough {
            tablo.reserve(tablo_faz * n);
            for f in 0..tablo_faz {
                let orta = (n / 2 - 1) as f64 + f as f64 / tablo_faz as f64;
                let w: Vec<f64> = (0..n)
                    .map(|i| {
                        let t = i as f64 - orta;
                        let x = std::f64::consts::TAU * fc * t;
                        let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                        let p = (t / (n as f64 / 2.0)).clamp(-1.0, 1.0);
                        sinc * i0(BETA * (1.0 - p * p).sqrt())
                    })
                    .collect();
                let top: f64 = w.iter().sum();
                tablo.extend(w.iter().map(|x| (x / top) as f32));
            }
        }
        Resampler { l, m, faz: 0, tablo_faz, n, tablo, buf: if passthrough { Vec::new() } else { vec![0.0; n - 1] }, passthrough }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        let mut at = 0;
        while at + self.n <= self.buf.len() {
            let f = (self.faz * self.tablo_faz as u64 / self.l) as usize;
            let w = &self.tablo[f * self.n..(f + 1) * self.n];
            let x = &self.buf[at..at + self.n];
            // 8'li toplamlar: derleyici vektör buyruklarına çevirebilsin
            let mut s = [0f32; 8];
            for (a, b) in x.chunks_exact(8).zip(w.chunks_exact(8)) {
                for k in 0..8 {
                    s[k] += a[k] * b[k];
                }
            }
            out.push(s.iter().sum());
            self.faz += self.m;
            at += (self.faz / self.l) as usize;
            self.faz %= self.l;
        }
        // Yavaşlatırken (ör. 192 → 48 kHz) `at` elimizdeki verinin ötesine geçmez: adım pencereden kısadır.
        self.buf.drain(..at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (düzey dB, geri kalan her şey dB): tek sinüsün dönüşümden sonraki hâli.
    fn olc(a: u32, b: u32, hz: f64) -> (f64, f64) {
        let x: Vec<f32> = (0..a as usize * 2).map(|k| ((k as f64 * hz / a as f64 * std::f64::consts::TAU).sin() * 0.5) as f32).collect();
        let mut r = Resampler::new(a, b);
        let mut y = Vec::new();
        // Ses kartının verdiği gibi değişken boylu parçalar
        let mut at = 0;
        for n in [441usize, 1, 480, 7, 1024].iter().cycle() {
            if at >= x.len() {
                break;
            }
            let son = (at + n).min(x.len());
            r.process(&x[at..son], &mut y);
            at = son;
        }
        assert!((y.len() as i64 - b as i64 * 2).abs() < 3, "{a}→{b}: {} örnek", y.len());
        let y = &y[b as usize / 2..b as usize * 3 / 2];
        let w = hz / b as f64 * std::f64::consts::TAU;
        let (mut s, mut c) = (0f64, 0f64);
        for (k, v) in y.iter().enumerate() {
            s += *v as f64 * (w * k as f64).sin();
            c += *v as f64 * (w * k as f64).cos();
        }
        let m = 2.0 / y.len() as f64;
        let (s, c) = (s * m, c * m);
        let e: f64 = y.iter().enumerate().map(|(k, v)| (*v as f64 - s * (w * k as f64).sin() - c * (w * k as f64).cos()).powi(2)).sum();
        (10.0 * ((s * s + c * c) / 0.25).log10(), 10.0 * (e / y.len() as f64 / 0.125).log10())
    }

    /// Eski (kübik) yöntemde bozulma 10 kHz'de −26 dB, 15 kHz'de −14 dB'ydi.
    #[test]
    fn duz_ve_temiz() {
        for (a, b, en_cok) in [(44_100, 48_000, 18_000.0), (48_000, 44_100, 18_000.0), (96_000, 48_000, 18_000.0), (48_000, 96_000, 18_000.0), (192_000, 48_000, 18_000.0), (16_000, 48_000, 6_000.0), (8_000, 48_000, 3_000.0), (11_025, 48_000, 4_000.0)] {
            for hz in [200.0, 1000.0, 5000.0, 10_000.0, 15_000.0, 18_000.0] {
                if hz > en_cok {
                    continue;
                }
                let (d, boz) = olc(a, b, hz);
                println!("{a}→{b} {hz} Hz: düzey {d:.2} dB, bozulma {boz:.0} dB");
                assert!(d.abs() < 0.1 && boz < -70.0, "{a}→{b} {hz} Hz: düzey {d:.2} dB, bozulma {boz:.0} dB");
            }
        }
        // Çıkışın taşıyamayacağı ses kalmamalı (kübik yöntemde başka bir tize dönüşüyordu).
        let (d, boz) = olc(96_000, 48_000, 30_000.0);
        assert!(d < -60.0 && boz < -60.0, "30 kHz sızdı: {d:.0} / {boz:.0} dB");
    }
}
