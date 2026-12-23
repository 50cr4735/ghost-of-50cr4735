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

    let mut d = crate::denoise::Uyuyan::new(60.0);
    let mut y = x.clone();
    let t = Instant::now();
    for c in y.chunks_exact_mut(FRAME) {
        d.process(c.try_into().unwrap());
    }
    println!("gürültü bastırma:                  %{:.2}", yuzde(t, sn));

    let mut r = nnnoiseless::DenoiseState::new();
    let (mut i, mut o) = ([0f32; 480], [0f32; 480]);
    let t = Instant::now();
    for c in x.chunks_exact(480) {
        for (a, b) in i.iter_mut().zip(c) {
            *a = b * 32767.0;
        }
        r.process_frame(&mut o, &i);
    }
    println!("RNNoise (bastırma kapalıyken):     %{:.2}", yuzde(t, sn));

    let mut g = crate::agc::Agc::new();
    let mut y = x.clone();
    let t = Instant::now();
    for c in y.chunks_exact_mut(480) {
        g.process(c, true);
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

/// Opus'un uğraşma düzeyi: işlemci yükü ve sesin aslından ne kadar uzaklaştığı. Bozulma, kulağın bandlarında (Bark) hatanın
/// sese oranıyla (dB) ve band düzeylerinin sapmasıyla ölçülür; farklı bit hızları "kaç kbps'ye denk" demek içindir.
/// `MOKOKO_TEMIZ=konusma48k.wav cargo test --release --lib hiz::opus_ugrasma -- --ignored --nocapture`
#[test]
#[ignore]
fn opus_ugrasma() {
    let mut x = std::env::var("MOKOKO_TEMIZ").map(|p| wav(&p)).unwrap_or_else(|_| yapay(48_000 * 30, 7));
    x.truncate(48_000 * 60);
    x.truncate(x.len() / FRAME * FRAME);
    let sn = x.len() as f64 / 48_000.0;
    let sinir = [100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500];
    let mut fft = crate::yanki::Fft::new(FRAME * 2);
    let mut band = |x: &[f32]| -> Vec<f32> {
        let mut t: Vec<f32> = x.iter().enumerate().map(|(i, v)| v * (std::f32::consts::PI * i as f32 / x.len() as f32).sin()).collect();
        let mut f = vec![Default::default(); FRAME + 1];
        fft.ileri(&mut t, &mut f);
        sinir.windows(2).map(|w| f[w[0] / 25..w[1] / 25].iter().map(|c: &realfft::num_complex::Complex32| c.norm_sqr()).sum::<f32>()).collect()
    };
    for (kbps, k) in [(40, 10), (40, 9), (40, 8), (40, 7), (40, 6), (40, 5), (40, 4), (40, 3), (36, 10), (32, 10), (48, 10), (64, 10), (64, 5), (24, 10), (24, 5)] {
        let mut e = Encoder::new(kbps).unwrap();
        e.set_karmasiklik(k);
        let mut d = crate::codec::Decoder::new().unwrap();
        let mut p = [0u8; 1500];
        let mut y = Vec::with_capacity(x.len());
        let mut o = [0f32; FRAME * 2];
        let (mut sure, mut boy) = (0.0, 0);
        for c in x.chunks_exact(FRAME) {
            let t = Instant::now();
            let n = e.encode(c, &mut p).unwrap();
            sure += t.elapsed().as_secs_f64();
            boy += n;
            d.decode(&p[..n], &mut o);
            y.extend_from_slice(&o[..FRAME]);
        }
        // Kodlayıcının gecikmesi
        let g = (0..960).max_by(|a, b| {
            let f = |g: usize| x[48_000..96_000].iter().zip(&y[48_000 + g..]).map(|(a, b)| a * b).sum::<f32>();
            f(*a).total_cmp(&f(*b))
        }).unwrap();
        let (mut nmr, mut sapma, mut say) = (0.0, 0.0, 0);
        for i in (0..x.len() - 2 * FRAME - g).step_by(FRAME) {
            let (a, b) = (&x[i..i + 2 * FRAME], &y[i + g..i + g + 2 * FRAME]);
            if a.iter().map(|v| v * v).sum::<f32>() < 1e-4 * a.len() as f32 {
                continue;
            }
            let fark: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
            for ((s, c), h) in band(a).into_iter().zip(band(b)).zip(band(&fark)) {
                if s > 1e-3 {
                    nmr += 10.0 * ((h + 1e-9) / s).log10() as f64;
                    sapma += (10.0 * ((c + 1e-9) / s).log10()).abs() as f64;
                    say += 1;
                }
            }
        }
        println!(
            "{kbps} kbps, uğraşma {k:2}: çekirdeğin %{:.2}'si, {:.1} kbps, gecikme {g}, hata/ses {:.2} dB, band sapması {:.2} dB",
            sure / sn * 100.0, boy as f64 * 8.0 / sn / 1000.0, nmr / say as f64, sapma / say as f64
        );
    }
}
