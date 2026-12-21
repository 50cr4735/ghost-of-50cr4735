use super::fx::Stage;
use super::*;

/// Konuşmaya benzer test sinyali: değişen perdeli dürtü dizisi + iki formant filtresi.
pub(super) fn voice_like(secs: f32, f0: f32) -> Vec<f32> {
    voice_like_vib(secs, f0, 0.08)
}

pub(super) fn voice_like_vib(secs: f32, f0: f32, vib: f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let mut out = vec![0f32; n];
    let mut f1: Stage = Biquad::peaking(700.0, 3.0, 18.0);
    let mut f2: Stage = Biquad::peaking(1800.0, 4.0, 14.0);
    let mut phase = 0f32;
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let f = f0 * (1.0 + vib * (2.0 * PI * 1.5 * t).sin());
        phase += f / SR;
        let mut v = if phase >= 1.0 {
            phase -= 1.0;
            1.0
        } else {
            0.0
        };
        v -= f / SR; // DC'yi kaldır
        f1.process(std::slice::from_mut(&mut v));
        f2.process(std::slice::from_mut(&mut v));
        *o = v * 0.05;
    }
    out
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |m, v| m.max(v.abs()))
}

/// Basit periyot ölçümü (özilinti), Hz.
fn measure_f0(x: &[f32]) -> f32 {
    let (lo, hi) = (50usize, 900usize);
    let n = 4096.min(x.len() - hi);
    let mut best = (0usize, f32::MIN);
    let mut r = vec![0f32; hi + 1];
    for lag in lo..=hi {
        let (mut c, mut e0, mut e1) = (0f32, 0f32, 0f32);
        for i in 0..n {
            c += x[i] * x[i + lag];
            e0 += x[i] * x[i];
            e1 += x[i + lag] * x[i + lag];
        }
        r[lag] = c / (e0 * e1).sqrt().max(1e-12);
        if r[lag] > best.1 {
            best = (lag, r[lag]);
        }
    }
    // ilk güçlü tepe
    for lag in lo + 1..hi {
        if r[lag] > 0.85 * best.1 && r[lag] >= r[lag - 1] && r[lag] >= r[lag + 1] {
            return SR / lag as f32;
        }
    }
    SR / best.0 as f32
}

fn run(preset: VoiceSettings, input: &[f32]) -> Vec<f32> {
    let mut vc = VoiceChanger::new(preset);
    let mut out = input.to_vec();
    for chunk in out.chunks_mut(960) {
        vc.process(chunk);
    }
    out
}

#[test]
fn tum_efektler_saglam() {
    let inp = voice_like(2.0, 130.0);
    let pin = peak(&inp);
    for p in Preset::ALL {
        let out = run(VoiceSettings { preset: p, pitch_st: 4.0, formant_st: 2.0 }, &inp);
        assert!(out.iter().all(|v| v.is_finite()), "{}: NaN", p.id());
        let pk = peak(&out[9600..]);
        assert!(pk > pin * 0.1, "{}: ses kayboldu ({pk})", p.id());
        assert!(pk < pin * 4.0, "{}: aşırı yüksek ({pk} / {pin})", p.id());
    }
}

#[test]
fn perde_kaydirma_dogru() {
    let inp = voice_like(1.5, 140.0);
    let f_in = measure_f0(&inp[24000..]);
    for (semi, form) in [(12.0, 0.0), (7.0, 3.0), (-7.0, -2.0), (5.0, -3.0)] {
        let out = run(VoiceSettings { preset: Preset::Ozel, pitch_st: semi, formant_st: form }, &inp);
        let f_out = measure_f0(&out[24000..]);
        let want = f_in * st(semi);
        let err_st = 12.0 * (f_out / want).log2();
        assert!(err_st.abs() < 0.7, "{semi:+} yt: giriş {f_in:.1} Hz, çıkış {f_out:.1} Hz, beklenen {want:.1} Hz");
    }
}

#[test]
fn hedef_perdeye_ulasir() {
    // Kalın erkek sesi de ince kadın sesi de hedef perdeye taşınmalı.
    for (preset, want) in [(Preset::Kadin, 205.0), (Preset::Erkek, 108.0), (Preset::Dev, 66.0), (Preset::Sincap, 520.0)] {
        for f0 in [95.0, 190.0] {
            let out = run(VoiceSettings::preset(preset), &voice_like_vib(2.0, f0, 0.0));
            let f = measure_f0(&out[48000..]);
            let err = 12.0 * (f / want).log2();
            assert!(err.abs() < 0.8, "{}: giriş {f0} Hz → {f:.1} Hz (hedef {want})", preset.id());
        }
    }
}

#[test]
fn tane_kirpilmaz() {
    // 85 Hz'e kadar olan seslerde taneler sabit gecikmeye sığmalı.
    for f0 in [85.0, 120.0, 250.0] {
        for (pitch, formant) in [(1.0, 1.0), (2.0, 1.25), (0.5, 0.8)] {
            let mut p = Psola::ratio(pitch, formant);
            let mut x = voice_like(1.5, f0);
            for c in x.chunks_mut(960) {
                p.process(c);
            }
            assert!(p.clipped < 200, "{f0} Hz, x{pitch}: {} örnek kırpıldı", p.clipped);
        }
    }
}

#[test]
fn robot_tek_perde() {
    // Giriş perdesi ne olursa olsun çıkış ~105 Hz olmalı.
    for f0 in [110.0, 180.0, 240.0] {
        let out = run(VoiceSettings::preset(Preset::Robot), &voice_like(1.5, f0));
        let f = measure_f0(&out[24000..]);
        assert!((f - 105.0).abs() < 8.0, "giriş {f0} Hz → {f} Hz");
    }
}

#[test]
fn kafes_suzgec_dogru() {
    // Kafes (lattice) tüm kutuplu süzgecin dürtü yanıtı, doğrudan biçimli 1/A(z) ile aynı olmalı.
    let x = voice_like(0.1, 150.0);
    let n = vocoder::ORDER;
    let mut r = vec![0f64; n + 1];
    for (j, rj) in r.iter_mut().enumerate() {
        *rj = (0..x.len() - j).map(|i| x[i] as f64 * x[i + j] as f64).sum();
    }
    r[0] *= 1.001;
    let (k, a) = vocoder::levinson_for_test(&r);
    let lat = vocoder::lattice_impulse(&k, 200);
    let mut y = vec![0f64; 200];
    for t in 0..200 {
        let mut v = if t == 0 { 1.0 } else { 0.0 };
        for i in 1..=n {
            if t >= i {
                v -= a[i] * y[t - i];
            }
        }
        y[t] = v;
    }
    for t in 0..200 {
        assert!((lat[t] as f64 - y[t]).abs() < 1e-3 * (1.0 + y[t].abs()), "t={t}: {} / {}", lat[t], y[t]);
    }
}

#[test]
fn notr_kaydirma_seffaf() {
    // Sabit perdeli girişte etkisiz kaydırma girişi (sabit bir gecikmeyle) aynen vermeli.
    let inp = voice_like_vib(1.0, 150.0, 0.0);
    let mut p = Psola::ratio(1.0, 1.0);
    let mut out = inp.clone();
    for c in out.chunks_mut(960) {
        p.process(c);
    }
    // Sentez noktası en yakın işarete en çok yarım periyot uzak: gecikme bu aralıkta aranır.
    let mut snr = f32::MIN;
    for d in SHIFT_DELAY - 200..=SHIFT_DELAY + 200 {
        let (mut err, mut sig) = (0f32, 0f32);
        for i in 9600..inp.len() {
            err += (out[i] - inp[i - d]).powi(2);
            sig += inp[i - d].powi(2);
        }
        snr = snr.max(10.0 * (sig / err.max(1e-12)).log10());
    }
    assert!(snr > 25.0, "SNR {snr:.1} dB");
}

#[test]
fn gecis_tiksiz() {
    // Efekt değişiminde ani sıçrama olmamalı.
    let inp = voice_like(2.0, 150.0);
    let mut vc = VoiceChanger::new(VoiceSettings::default());
    let mut out = inp.clone();
    for (k, c) in out.chunks_mut(960).enumerate() {
        if k == 30 {
            vc.set(VoiceSettings::preset(Preset::Kadin));
        }
        if k == 60 {
            vc.set(VoiceSettings::preset(Preset::Robot));
        }
        vc.process(c);
    }
    let max_in = inp.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    let max_out = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    assert!(max_out < max_in * 3.0, "sıçrama {max_out} (girişte en çok {max_in})");
}

/// Gerçek kayıtla dinleme testi (elle çalıştırılır):
/// `MOKOKO_SES_KAYIT=mikrofon.f32 MOKOKO_SES_CIKTI=klasör cargo test --release voice::kayit -- --ignored --nocapture`
/// Kayıt: 48 kHz mono ham f32 ya da 16 bit WAV. Her efekt için bir WAV yazar ve perde ölçümlerini yazdırır.
mod kayit {
    use super::super::*;

    fn wav(path: &std::path::Path, x: &[f32]) {
        let mut b = Vec::with_capacity(44 + x.len() * 2);
        let n = (x.len() * 2) as u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes());
        b.extend_from_slice(&96000u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&n.to_le_bytes());
        for v in x {
            b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    /// Ötümlü 40 ms'lik pencerelerde ortanca perde (Hz) ve ötümlü pencere oranı.
    fn median_f0(x: &[f32]) -> (f32, f32) {
        let mut f0s = Vec::new();
        let mut total = 0;
        for w in x.chunks_exact(1920) {
            total += 1;
            let e: f32 = w.iter().map(|v| v * v).sum::<f32>() / w.len() as f32;
            if e < 1e-4 {
                continue;
            }
            let mut best = (0usize, 0f32);
            for lag in 60..=1000 {
                let (mut c, mut e0, mut e1) = (0f32, 0f32, 0f32);
                for i in lag..w.len() {
                    c += w[i] * w[i - lag];
                    e0 += w[i] * w[i];
                    e1 += w[i - lag] * w[i - lag];
                }
                let r = c / (e0 * e1).sqrt().max(1e-12);
                if r > best.1 {
                    best = (lag, r);
                }
            }
            if best.1 > 0.6 {
                f0s.push(48000.0 / best.0 as f32);
            }
        }
        f0s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med = f0s.get(f0s.len() / 2).copied().unwrap_or(0.0);
        (med, f0s.len() as f32 / total.max(1) as f32)
    }

    #[test]
    #[ignore]
    fn kayit_efektleri() {
        let Ok(path) = std::env::var("MOKOKO_SES_KAYIT") else { return };
        let out_dir = std::path::PathBuf::from(std::env::var("MOKOKO_SES_CIKTI").unwrap_or_else(|_| ".".into()));
        std::fs::create_dir_all(&out_dir).unwrap();
        let raw = std::fs::read(&path).unwrap();
        let mut x: Vec<f32> = if path.to_lowercase().ends_with(".wav") {
            // 48 kHz mono 16 bit WAV: "data" parçasını bul.
            let at = raw.windows(4).position(|w| w == b"data").expect("data parçası yok") + 8;
            raw[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
        } else {
            raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
        };
        // Görüşmedeki AGC gibi: en gür %10'luk bölümün RMS'ini ~0.12'ye getir.
        let mut rms: Vec<f32> = x.chunks(960).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        rms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let loud = rms[rms.len() * 9 / 10].max(1e-6);
        let g = (0.12 / loud).min(100.0);
        println!("kayıt: {:.1} sn, en gür %10 RMS {:.4} → kazanç x{g:.1}", x.len() as f32 / 48000.0, loud);
        x.iter_mut().for_each(|v| *v = crate::agc::soft_limit(*v * g));
        let (f_in, v_in) = median_f0(&x);
        println!("{:<12} perde {:>6.1} Hz  (ötümlü %{:.0})", "giriş", f_in, v_in * 100.0);
        for p in Preset::ALL {
            let mut y = x.clone();
            let mut vc = VoiceChanger::new(VoiceSettings { preset: p, pitch_st: 4.0, formant_st: 2.0 });
            let t0 = std::time::Instant::now();
            for c in y.chunks_mut(960) {
                vc.process(c);
            }
            let cpu = t0.elapsed().as_secs_f32() / (y.len() as f32 / 48000.0) * 100.0;
            y.iter_mut().for_each(|v| *v = crate::agc::soft_limit(*v));
            let (f, v) = median_f0(&y);
            let peak = y.iter().fold(0f32, |m, v| m.max(v.abs()));
            let jump = y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
            println!(
                "{:<12} perde {:>6.1} Hz ({:+5.1} yt)  ötümlü %{:>3.0}  tepe {:.2}  en büyük sıçrama {:.3}  işlemci %{:.2}",
                p.name(),
                f,
                if f > 0.0 && f_in > 0.0 { 12.0 * (f / f_in).log2() } else { 0.0 },
                v * 100.0,
                peak,
                jump,
                cpu
            );
            wav(&out_dir.join(format!("{:02}_{}.wav", Preset::ALL.iter().position(|q| *q == p).unwrap(), p.id())), &y);
        }
    }
}

/// Uzun sessizlikte efekt durur; ses dönünce hiç durmamış gibi sürer.
#[test]
fn sessizlikte_dinlenir() {
    for p in Preset::ALL.into_iter().filter(|p| *p != Preset::Orijinal) {
        let ayar = VoiceSettings { preset: p, pitch_st: 4.0, formant_st: 2.0 };
        let konus = voice_like(1.0, 130.0);
        let mut v = VoiceChanger::new(ayar);
        let mut ses = konus.clone();
        ses.extend(vec![0.0; 48_000 * 12]);
        ses.extend(&konus);
        ses.chunks_mut(960).for_each(|k| v.process(k));
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!(ses[48_000 * 12..48_000 * 13].iter().all(|v| *v == 0.0), "{}: durmadı", p.id());
        let (ilk, son) = (rms(&ses[9600..48_000]), rms(&ses[48_000 * 13 + 9600..]));
        assert!((20.0 * (son / ilk).log10()).abs() < 1.5, "{}: önce {ilk}, sonra {son}", p.id());
    }
}
