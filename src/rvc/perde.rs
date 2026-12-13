//! Bir RVC modelinin hangi perdeleri öğrendiğini dosyasından bulur.
//!
//! Modellerin çoğu RVC'nin ön eğitimli üreteciyle başlar. Eğitim, perde tablosunun (256 satır, 50–1100 Hz) yalnızca
//! kayıtlarda geçen perdelere ait satırlarını değiştirir; ötekiler başlangıçtaki hâliyle kalır. Öğrenilmemiş perdede
//! ses boğuk ve pürüzlü çıkar. Başka bir tabandan eğitilmiş modelde karşılaştırma yapılamaz: `None` döner.

use super::pth::Pth;

/// `araclar/rvc_perde_izi.py` çıktısı: 40k ve 48k tabanları için satır başına (norm, 8 öbek toplamı)
static IZ: &[u8] = include_bytes!("perde_izi.bin");
const OBEK: usize = 8;
/// Aradaki bu kadar öğrenilmemiş satır aralığı bölmez.
const BOSLUK: usize = 5;

/// Modelin en yoğun öğrendiği aralık (Hz)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aralik {
    pub alt: f32,
    pub ust: f32,
    pub orta: f32,
}

/// Kaba perde kodunun ortasındaki frekans (`super::kaba`nın tersi)
fn hz(kod: usize) -> f32 {
    let mel = |f: f32| 1127.0 * (1.0 + f / 700.0).ln();
    let m = (kod as f32 - 1.0) / 254.0 * (mel(1100.0) - mel(50.0)) + mel(50.0);
    700.0 * ((m / 1127.0).exp() - 1.0)
}

pub fn aralik(p: &Pth) -> Option<Aralik> {
    let t = p.agirlik.get("enc_p.emb_pitch.weight").filter(|t| t.boyut == [256, 192])?;
    let a: Vec<[f32; OBEK]> = t.veri.chunks_exact(192).map(|s| std::array::from_fn(|j| s.iter().skip(j).step_by(OBEK).sum())).collect();
    let iz: Vec<f32> = IZ.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    iz.chunks_exact(256 * (OBEK + 1)).find_map(|b| karsilastir(&a, b))
}

fn karsilastir(a: &[[f32; OBEK]], taban: &[f32]) -> Option<Aralik> {
    // 0. satır kullanılmaz, 1. satır ötümsüz seslerindir.
    let satir = |k: usize| (&a[k], &taban[k * (OBEK + 1) + 1..(k + 1) * (OBEK + 1)], taban[k * (OBEK + 1)]);
    // Eğitim bütün satırları aynı oranda küçültür (ağırlık azaltma): önce o oran bulunur.
    let mut oran: Vec<f32> = (2..256)
        .map(|k| {
            let (x, c, _) = satir(k);
            let (xc, cc) = x.iter().zip(c).fold((0.0, 1e-12), |(p, q), (x, c)| (p + x * c, q + c * c));
            xc / cc
        })
        .collect();
    oran.sort_by(|x, y| (x - 1.0).abs().total_cmp(&(y - 1.0).abs()));
    oran.truncate(100);
    oran.sort_by(f32::total_cmp);
    let oran = oran[oran.len() / 2];
    let fark: Vec<f32> = (0..256)
        .map(|k| {
            let (x, c, n) = satir(k);
            x.iter().zip(c).map(|(x, c)| (x - oran * c).powi(2)).sum::<f32>().sqrt() / n.max(1e-6)
        })
        .collect();
    // Taban bu değilse hiçbir satır eşleşmez; model hiç eğitilmemişse hepsi eşleşir.
    if fark[2..].iter().filter(|f| **f < 0.003).count() < 25 {
        return None;
    }
    let mut en_iyi: Option<(f32, Aralik)> = None;
    let mut k = 2;
    while k < 256 {
        if fark[k] < 0.01 {
            k += 1;
            continue;
        }
        let (bas, mut son, mut top, mut log) = (k, k, 0.0, 0.0);
        while k < 256 && k - son <= BOSLUK {
            if fark[k] >= 0.01 {
                son = k;
                top += fark[k];
                log += fark[k] * hz(k).ln();
            }
            k += 1;
        }
        // Birkaç satır konuşma aralığı sayılmaz.
        if son - bas >= 10 && en_iyi.is_none_or(|(t, _)| top > t) {
            en_iyi = Some((top, Aralik { alt: hz(bas), ust: hz(son), orta: (log / top).exp() }));
        }
    }
    en_iyi.map(|(_, a)| a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rvc::kaba;

    fn taban(i: usize) -> (Vec<[f32; OBEK]>, Vec<f32>) {
        let iz: Vec<f32> = IZ.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let b = iz[i * 256 * (OBEK + 1)..(i + 1) * 256 * (OBEK + 1)].to_vec();
        ((0..256).map(|k| std::array::from_fn(|j| b[k * (OBEK + 1) + 1 + j])).collect(), b)
    }

    #[test]
    fn ogrenilen_aralik_bulunur() {
        for i in 0..2 {
            let (mut a, b) = taban(i);
            assert_eq!(karsilastir(&a, &b), None, "eğitilmemiş model");
            let (x, y) = (kaba(120.0) as usize, kaba(300.0) as usize);
            for (k, s) in a.iter_mut().enumerate() {
                s.iter_mut().for_each(|v| *v *= 0.997);
                if (x..=y).contains(&k) && k != x + 20 {
                    s[k % OBEK] += 0.1 * b[k * (OBEK + 1)];
                }
            }
            let r = karsilastir(&a, &b).unwrap();
            assert!((r.alt - 120.0).abs() < 4.0 && (r.ust - 300.0).abs() < 4.0 && (170.0..220.0).contains(&r.orta), "{r:?}");
            assert_eq!(karsilastir(&a, &taban(1 - i).1), None, "başka taban");
        }
    }

    /// GOS_MODEL=m.pth cargo test --release --lib perde_araligi -- --ignored --nocapture
    #[test]
    #[ignore]
    fn perde_araligi() {
        let p = crate::rvc::pth::oku(&std::fs::read(std::env::var("GOS_MODEL").unwrap()).unwrap()).unwrap();
        println!("aralık {:?}", aralik(&p));
    }
}
