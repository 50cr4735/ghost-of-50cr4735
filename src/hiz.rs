//! Ses zincirinin hız ölçümü: mikrofon tarafındaki her adım tek çekirdeğin yüzde kaçını kullanıyor?
//!
//! `MOKOKO_TEMIZ=konusma48k.wav cargo test --release --lib hiz -- --ignored --nocapture`
//! (48 kHz, tek kanal, 16 bit WAV; verilmezse yapay bir konuşma benzeri sinyal kullanılır)

use crate::codec::{Encoder, FRAME};
use crate::yanki::{Yanki, ADIM};
use std::time::Instant;

fn wav(p: &str) -> Vec<f32> {
    let raw = std::fs::read(p).unwrap();
    let at = raw.windows(4).position(|w| w == b"data").unwrap() + 8;
    raw[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

/// Hece hızında açılıp kapanan renkli gürültü ve aralarda sessizlik (gerçek kayıt yoksa).
fn yapay(n: usize, mut s: u32) -> Vec<f32> {
    let mut lp = 0f32;
    (0..n)
        .map(|i| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let r = s as f32 / u32::MAX as f32 * 2.0 - 1.0;
            lp += 0.2 * (r - lp);
            let t = i as f32 / 48_000.0;
            let zarf = ((t * 4.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5) * if (t % 6.0) < 4.0 { 1.0 } else { 0.0 };
            lp * 0.3 * zarf + r * 0.0005
        })
        .collect()
}

fn yuzde(t: Instant, sn: f64) -> f64 {
    t.elapsed().as_secs_f64() / sn * 100.0
}

#[test]
#[ignore]
fn mikrofon_zinciri() {
    let mut x = std::env::var("MOKOKO_TEMIZ").map(|p| wav(&p)).unwrap_or_else(|_| yapay(48_000 * 30, 7));
    x.truncate(48_000 * 30);
    x.truncate(x.len() / FRAME * FRAME);
    let sn = x.len() as f64 / 48_000.0;
    // Karşı tarafın sesi (hoparlörden çalınan) ve onun mikrofona dönen yankısı
    let uzak = yapay(x.len(), 99);
    let yankili: Vec<f32> = x.iter().enumerate().map(|(i, v)| v + if i >= 2400 { uzak[i - 2400] * 0.3 } else { 0.0 }).collect();
    println!("{sn:.0} sn ses; değerler tek çekirdeğin yüzdesi");

    let mut a = Yanki::new();
    let sessiz = [[0f32; ADIM]; 2];
    let t = Instant::now();
    for c in x.chunks_exact(ADIM) {
        let mut b: [f32; ADIM] = c.try_into().unwrap();
        a.isle(&mut b, &sessiz);
    }
    println!("yankı engelleme, hoparlör sessiz:   %{:.2}", yuzde(t, sn));

    let mut a = Yanki::new();
    let t = Instant::now();
    for (c, u) in yankili.chunks_exact(ADIM).zip(uzak.chunks_exact(ADIM)) {
        let mut b: [f32; ADIM] = c.try_into().unwrap();
        let r: [f32; ADIM] = u.try_into().unwrap();
        a.isle(&mut b, &[r, r]);
    }
    println!("yankı engelleme, karşı taraf konuşuyor: %{:.2}", yuzde(t, sn));

    let mut d = crate::denoise::Uyuyan::new(60.0).unwrap();
    let mut y = x.clone();
    let t = Instant::now();
    let mut uyku = 0;
    for c in y.chunks_exact_mut(crate::denoise::HOP) {
        d.process(c);
        uyku += d.uyuyor() as usize;
    }
    println!("DeepFilterNet3 (uyuyan):           %{:.2}  (zamanın %{:.0}'inde uyudu)", yuzde(t, sn), uyku as f64 * 100.0 / (x.len() / crate::denoise::HOP) as f64);

    let mut r = nnnoiseless::DenoiseState::new();
    let (mut i, mut o) = ([0f32; 480], [0f32; 480]);
    let t = Instant::now();
    for c in x.chunks_exact(480) {
        for (a, b) in i.iter_mut().zip(c) {
            *a = b * 32767.0;
        }
        r.process_frame(&mut o, &i);
    }
    println!("RNNoise (konuşma algılama):        %{:.2}", yuzde(t, sn));

    let mut g = crate::agc::Agc::new();
    let mut y = x.clone();
    let t = Instant::now();
    for c in y.chunks_exact_mut(480) {
        g.process(c, 0.9);
    }
    println!("otomatik kazanç:                   %{:.2}", yuzde(t, sn));

    let mut e = Encoder::new(40).unwrap();
    let mut p = [0u8; 1500];
    let t = Instant::now();
    for c in x.chunks_exact(FRAME) {
        e.encode(c, &mut p).unwrap();
    }
    println!("Opus kodlama (40 kbps):            %{:.2}", yuzde(t, sn));

    let mut rs = crate::resample::Resampler::new(44_100, 48_000);
    let x44: Vec<f32> = x.iter().step_by(48).take(x.len() / 48).flat_map(|v| std::iter::repeat(*v).take(44)).collect();
    let mut out = Vec::new();
    let t = Instant::now();
    for c in x44.chunks(441) {
        rs.process(c, &mut out);
        out.clear();
    }
    println!("örnekleme hızı çevirme 44.1→48 kHz:  %{:.2}", yuzde(t, sn));
}

/// Yankı engellemenin öğrenme hızı ve sonucu, gerçekçi bir odada (300 ms'lik sönen yansımalar, 60 ms gecikme,
/// oda gürültüsü): ilk saniyelerde ve sonda yankı ne kadar azalıyor, karşılıklı konuşmada yakın ses ne kadar temiz.
/// `cargo test --release --lib hiz::yanki_ogrenme -- --ignored --nocapture`
#[test]
#[ignore]
fn yanki_ogrenme() {
    let n = 48_000 * 14;
    let uzak = yapay(n, 7);
    // Oda: 60 ms sonra başlayan, ~300 ms'de 60 dB sönen rastgele yansımalar
    let mut s = 12345u32;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let tepki: Vec<f32> = (0..14_400).map(|i| rnd() * 0.08 * (-6.9 * i as f32 / 14_400.0).exp()).collect();
    // Evrişim (FFT ile)
    let m = (n + 2880 + tepki.len()).next_power_of_two();
    let mut p = realfft::RealFftPlanner::<f32>::new();
    let (ileri, geri) = (p.plan_fft_forward(m), p.plan_fft_inverse(m));
    let (mut a, mut b) = (vec![0f32; m], vec![0f32; m]);
    a[..n].copy_from_slice(&uzak);
    b[2880..2880 + tepki.len()].copy_from_slice(&tepki);
    let (mut fa, mut fb) = (ileri.make_output_vec(), ileri.make_output_vec());
    ileri.process(&mut a, &mut fa).unwrap();
    ileri.process(&mut b, &mut fb).unwrap();
    fa.iter_mut().zip(&fb).for_each(|(x, y)| *x = *x * y / m as f32);
    geri.process(&mut fa, &mut a).unwrap();
    let yanki = a[..n].to_vec();
    let mut yakin = yapay(n, 3);
    yakin[..48_000 * 10].fill(0.0);
    let mik: Vec<f32> = yanki.iter().zip(&yakin).map(|(a, b)| a + b + rnd() * 0.0003).collect();
    let mut y = crate::yanki::Yanki::new();
    let mut c = mik.clone();
    for (m, u) in c.chunks_exact_mut(crate::yanki::ADIM).zip(uzak.chunks_exact(crate::yanki::ADIM)) {
        let r: [f32; crate::yanki::ADIM] = u.try_into().unwrap();
        y.isle(m.try_into().unwrap(), &[r, r]);
    }
    let en = |v: &[f32]| v.iter().map(|x| (x * x) as f64).sum::<f64>().max(1e-12);
    let db = |a: usize, b: usize| 10.0 * (en(&c[a..b]) / en(&mik[a..b])).log10();
    let sn = |x: f64| (x * 48_000.0) as usize;
    let d = 128; // yankı engellemenin gecikmesi
    let son = &c[sn(10.0) + d..];
    let fark: f64 = son.iter().zip(&yakin[sn(10.0)..]).map(|(a, b)| ((a - b) * (a - b)) as f64).sum();
    println!(
        "yankı azalması: 0,5–1 sn {:.1} dB, 1–2 sn {:.1} dB, 2–4 sn {:.1} dB, 6–10 sn {:.1} dB; karşılıklı konuşmada yakın ses SNR {:.1} dB",
        db(sn(0.5), sn(1.0)),
        db(sn(1.0), sn(2.0)),
        db(sn(2.0), sn(4.0)),
        db(sn(6.0), sn(10.0)),
        10.0 * (en(&yakin[sn(10.0)..]) / fark).log10()
    );
}
