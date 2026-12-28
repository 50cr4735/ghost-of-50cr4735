//! Uygulama sesleri (bildirim efektleri): katılma, ayrılma, mesaj, mikrofon, Ghost...
//!
//! Hepsi kod içinde sentezlenir (dosya yok, 48 kHz mono). Görüşme sürerken sesler motorun hoparlör
//! karışımına eklenir: seçili çıkış cihazından, görüşmeyle aynı yoldan çıkarlar. Görüşme yokken
//! çağıran taraf (arayüz) onları kısa ömürlü bir hoparlör akışıyla çalar.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub const SR: f32 = 48_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Biri odaya katıldı
    Katildi,
    /// Biri odadan ayrıldı
    Ayrildi,
    /// Sen odaya katıldın / bire bir bağlantı kuruldu
    Baglandi,
    /// Görüşmeyi bitirdin
    Bitti,
    /// Bire bir görüşmede bağlantı koptu
    Koptu,
    /// Yeni mesaj ya da dosya
    Mesaj,
    /// Mikrofon kapandı
    Sustur,
    /// Mikrofon açıldı
    Ac,
    /// Normal moda geçildi
    Normal,
    /// Ghost moduna geçildi
    Ghost,
    /// Ekipten biri çaldırıyor (bir tur; çaldıkça yinelenir)
    Zil,
    /// Birini çaldırıyorsun: karşı tarafta çalıyor sesi
    Arama,
}

const HEPSI: [Cue; 12] = [
    Cue::Katildi,
    Cue::Ayrildi,
    Cue::Baglandi,
    Cue::Bitti,
    Cue::Koptu,
    Cue::Mesaj,
    Cue::Sustur,
    Cue::Ac,
    Cue::Normal,
    Cue::Ghost,
    Cue::Zil,
    Cue::Arama,
];

impl Cue {
    pub fn from_name(s: &str) -> Option<Cue> {
        Some(match s {
            "katildi" => Cue::Katildi,
            "ayrildi" => Cue::Ayrildi,
            "baglandi" => Cue::Baglandi,
            "bitti" => Cue::Bitti,
            "koptu" => Cue::Koptu,
            "mesaj" => Cue::Mesaj,
            "sustur" => Cue::Sustur,
            "ac" => Cue::Ac,
            "normal" => Cue::Normal,
            "ghost" => Cue::Ghost,
            _ => return None,
        })
    }
    fn index(self) -> usize {
        HEPSI.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// Sesin örnekleri (ilk istendiğinde bir kez üretilir).
pub fn samples(c: Cue) -> Arc<[f32]> {
    static CACHE: [OnceLock<Arc<[f32]>>; 12] = [const { OnceLock::new() }; 12];
    CACHE[c.index()].get_or_init(|| render(c).into()).clone()
}

// ── Motorun hoparlör karışımına eklenen sesler ─────────────────────────────

struct Playing {
    pcm: Arc<[f32]>,
    pos: usize,
}

static QUEUE: Mutex<Vec<Playing>> = Mutex::new(Vec::new());
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
/// Sıraya ses girince çağrılır.
static UYANDIR: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

/// Şu an hoparlöre ses yazan bir görüşme (ya da ses denemesi) var mı?
pub fn engine_active() -> bool {
    ACTIVE.load(Ordering::Relaxed) > 0
}

/// Sesi görüşmenin hoparlör karışımına ekler. Görüşme yoksa `false` döner (çağıran kendisi çalmalı).
pub fn enqueue(pcm: Arc<[f32]>) -> bool {
    if !engine_active() {
        return false;
    }
    let mut q = QUEUE.lock().unwrap();
    if q.len() < 8 {
        q.push(Playing { pcm, pos: 0 });
    }
    drop(q);
    uyandir();
    true
}

/// Görüşmenin hoparlörü uyuyorsa uyanır.
pub(crate) fn uyandir() {
    if let Some(f) = &*UYANDIR.lock().unwrap() {
        f();
    }
}

/// Sırada çalınacak ya da çalan ses var mı?
pub fn caliyor() -> bool {
    !QUEUE.lock().unwrap().is_empty() || crate::sesli::caliyor()
}

/// Hoparlör kopup yeniden açıldı: yarıda kalan ses ortasından sürmez. Yarısı çalınmadıysa baştan çalınır.
pub fn kesildi() {
    bastan(&mut QUEUE.lock().unwrap());
}

fn bastan(q: &mut Vec<Playing>) {
    q.retain(|p| p.pos * 2 < p.pcm.len());
    q.iter_mut().for_each(|p| p.pos = 0);
}

/// Hoparlör döngüsü yaşadığı sürece tutulur.
pub struct ActiveGuard(());

impl ActiveGuard {
    /// `uyandir`: sıraya ses girince çağrılır (hoparlör uyuyor olabilir).
    pub fn new(uyandir: impl Fn() + Send + 'static) -> ActiveGuard {
        if ACTIVE.fetch_add(1, Ordering::Relaxed) == 0 {
            QUEUE.lock().unwrap().clear(); // önceki görüşmeden kalan yarım sesler çalmasın
        }
        *UYANDIR.lock().unwrap() = Some(Box::new(uyandir));
        ActiveGuard(())
    }
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Relaxed);
    }
}

/// 48 kHz'lik bir kareye (iki kulağa da) sırada bekleyen sesleri ekler (`gain` ile çarparak).
pub fn mix_into(sol: &mut [f32], sag: &mut [f32], gain: f32) {
    let Ok(mut q) = QUEUE.try_lock() else { return }; // ses iş parçacığı hiç beklemesin
    if q.is_empty() {
        return;
    }
    for p in q.iter_mut() {
        let n = (p.pcm.len() - p.pos).min(sol.len());
        for ((l, r), s) in sol.iter_mut().zip(sag.iter_mut()).zip(&p.pcm[p.pos..p.pos + n]) {
            *l += s * gain;
            *r += s * gain;
        }
        p.pos += n;
    }
    q.retain(|p| p.pos < p.pcm.len());
}

/// Görüşme yokken sesi kısa ömürlü bir hoparlör akışıyla çalar (bitene kadar bekler).
/// `device` seçili çıkış cihazının adı; bulunamazsa varsayılan cihaz kullanılır.
pub fn play_standalone(pcm: &[f32], device: Option<&str>) -> Result<(), String> {
    use ringbuf::traits::{Producer, Split};
    let (_akis, ms) = crate::audio::israrla(|| {
        // Cihaz hızı akış açılınca belli olur: 192 kHz'e kadar yetecek yer ayır.
        let (mut prod, cons) = ringbuf::HeapRb::<f32>::new(pcm.len() * 8 + 8192).split();
        let cikis = crate::audio::uc(crate::audio::Cikis { ses: cons, dinleme: None, zil: Default::default() });
        let (stream, rate, _) = match crate::audio::start_output(device, cikis.clone(), Default::default()) {
            Err(e) if device.is_some() => crate::audio::start_output(None, cikis, Default::default()).map_err(|_| e)?,
            v => v?,
        };
        let mut out = Vec::with_capacity(pcm.len() * rate as usize / 48_000 + 64);
        if cfg!(target_os = "android") {
            out.resize(rate as usize * 150 / 1000, 0.0); // yeni açılan akışın ilk anında ses takılır
        }
        crate::resample::Resampler::new(SR as u32, rate).process(pcm, &mut out);
        // Hoparlör stereo bekler: iki kulağa da aynı ses
        let iki: Vec<f32> = out.iter().flat_map(|v| [*v, *v]).collect();
        prod.push_slice(&iki);
        stream.play()?;
        Ok((stream, out.len() as u64 * 1000 / rate.max(1) as u64 + 150))
    })?;
    std::thread::sleep(std::time::Duration::from_millis(ms));
    Ok(())
}

// ── Sentez ─────────────────────────────────────────────────────────────────

pub(crate) fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR) as usize]
}

/// Yumuşak, hafif parlak bir nota: `at` sn'de başlar, `dur` sn sürer.
pub(crate) fn note(out: &mut [f32], at: f32, f: f32, dur: f32, amp: f32, bright: f32) {
    let s0 = (at * SR) as usize;
    let n = (dur * SR) as usize;
    let tau = dur / 3.2;
    let mut ph = 0f32;
    for i in 0..n {
        let Some(o) = out.get_mut(s0 + i) else { break };
        let t = i as f32 / SR;
        let atk = (t / 0.006).min(1.0);
        let end = ((dur - t) / 0.012).clamp(0.0, 1.0);
        let e = atk * (-t / tau).exp() * end;
        ph += 2.0 * PI * f / SR;
        let v = ph.sin() + bright * (0.3 * (2.0 * ph).sin() + 0.12 * (3.0 * ph).sin());
        *o += v * e * amp;
    }
}

/// Zil (FM): ince, çabuk sönen bir "ding".
pub(crate) fn bell(out: &mut [f32], at: f32, f: f32, dur: f32, amp: f32) {
    let s0 = (at * SR) as usize;
    let n = (dur * SR) as usize;
    let (mut pc, mut pm) = (0f32, 0f32);
    for i in 0..n {
        let Some(o) = out.get_mut(s0 + i) else { break };
        let t = i as f32 / SR;
        let e = (t / 0.003).min(1.0) * (-t / (dur / 4.0)).exp() * ((dur - t) / 0.02).clamp(0.0, 1.0);
        let idx = 2.2 * (-t / 0.08).exp() + 0.3;
        pm += 2.0 * PI * f * 3.5 / SR;
        pc += 2.0 * PI * f / SR;
        *o += (pc + idx * pm.sin()).sin() * e * amp;
    }
}

/// Basit Schroeder yankısı (4 tarak + 2 tüm geçiren). Ghost sesinin karanlık kuyruğu.
pub(crate) fn reverb(x: &mut [f32], wet: f32, fb: f32) {
    let combs = [1557usize, 1617, 1491, 1422].map(|n| n * 109 / 100);
    let mut out = vec![0f32; x.len()];
    for &d in &combs {
        let mut line = vec![0f32; d];
        let (mut i, mut lp) = (0usize, 0f32);
        for (k, s) in x.iter().enumerate() {
            let y = line[i];
            lp = y * 0.6 + lp * 0.4; // tizleri yavaşça söndür
            line[i] = s + lp * fb;
            out[k] += y * 0.25;
            i = (i + 1) % d;
        }
    }
    for d in [245usize, 605] {
        let mut line = vec![0f32; d];
        let mut i = 0;
        for v in out.iter_mut() {
            let b = line[i];
            let y = -*v * 0.5 + b;
            line[i] = *v + b * 0.5;
            *v = y;
            i = (i + 1) % d;
        }
    }
    for (s, w) in x.iter_mut().zip(&out) {
        *s = *s * (1.0 - 0.3 * wet) + w * wet;
    }
}

/// Ghost: Normal'in iki notası (do–sol), iki oktav aşağıdan ve daha ağır; altında kalın bir do,
/// ikinci notanın arkasında kısık bir mi bemol (minör gölge) ve kısa, karanlık bir yankı.
fn ghost() -> Vec<f32> {
    let mut x = buf(1.3);
    for (at, f, dur, amp) in [(0.0, 261.63, 0.34, 0.12), (0.09, 392.0, 0.62, 0.1), (0.09, 311.13, 0.62, 0.045), (0.0, 130.81, 0.7, 0.09)] {
        note(&mut x, at, f, dur, amp, 0.3);
        note(&mut x, at, f * 1.004, dur, amp * 0.4, 0.0); // hafif vuru: ses "soğur"
    }
    reverb(&mut x, 0.3, 0.72);
    x
}

fn render(c: Cue) -> Vec<f32> {
    let mut x = match c {
        Cue::Katildi => {
            let mut x = buf(0.45);
            note(&mut x, 0.0, 587.33, 0.16, 0.22, 0.6);
            note(&mut x, 0.085, 880.0, 0.32, 0.22, 0.6);
            x
        }
        Cue::Ayrildi => {
            let mut x = buf(0.45);
            note(&mut x, 0.0, 880.0, 0.16, 0.2, 0.6);
            note(&mut x, 0.085, 587.33, 0.34, 0.2, 0.6);
            x
        }
        Cue::Baglandi => {
            let mut x = buf(0.85);
            for (i, f) in [523.25, 659.25, 783.99].iter().enumerate() {
                note(&mut x, i as f32 * 0.085, *f, 0.22, 0.17, 0.5);
            }
            note(&mut x, 0.255, 1046.5, 0.55, 0.17, 0.5);
            x
        }
        Cue::Bitti => {
            let mut x = buf(0.75);
            note(&mut x, 0.0, 783.99, 0.2, 0.17, 0.5);
            note(&mut x, 0.1, 659.25, 0.2, 0.17, 0.5);
            note(&mut x, 0.2, 523.25, 0.5, 0.17, 0.5);
            x
        }
        Cue::Koptu => {
            let mut x = buf(0.7);
            note(&mut x, 0.0, 440.0, 0.24, 0.2, 0.9);
            note(&mut x, 0.0, 443.0, 0.24, 0.08, 0.0);
            note(&mut x, 0.16, 349.23, 0.5, 0.2, 0.9);
            note(&mut x, 0.16, 351.5, 0.5, 0.08, 0.0);
            x
        }
        Cue::Mesaj => {
            let mut x = buf(0.7);
            note(&mut x, 0.0, 987.77, 0.08, 0.08, 0.3);
            bell(&mut x, 0.05, 1318.5, 0.6, 0.16);
            x
        }
        Cue::Sustur => {
            let mut x = buf(0.2);
            note(&mut x, 0.0, 660.0, 0.07, 0.16, 0.5);
            note(&mut x, 0.06, 440.0, 0.12, 0.16, 0.5);
            x
        }
        Cue::Ac => {
            let mut x = buf(0.2);
            note(&mut x, 0.0, 440.0, 0.07, 0.16, 0.5);
            note(&mut x, 0.06, 660.0, 0.12, 0.16, 0.5);
            x
        }
        Cue::Normal => {
            let mut x = buf(0.3);
            note(&mut x, 0.0, 1046.5, 0.09, 0.12, 0.3);
            note(&mut x, 0.05, 1567.98, 0.2, 0.1, 0.3);
            x
        }
        Cue::Ghost => ghost(),
        // İki kez yükselen dört nota
        Cue::Zil => {
            let mut x = buf(1.5);
            for at in [0.0, 0.62] {
                for (i, f) in [659.25, 880.0, 1108.73, 880.0].iter().enumerate() {
                    let t = at + i as f32 * 0.11;
                    note(&mut x, t, *f, 0.16, 0.16, 0.5);
                    bell(&mut x, t, *f * 2.0, 0.4, 0.05);
                }
            }
            x
        }
        Cue::Arama => {
            let mut x = buf(1.0);
            note(&mut x, 0.0, 440.0, 0.9, 0.12, 0.2);
            note(&mut x, 0.0, 554.37, 0.9, 0.08, 0.2);
            x
        }
    };
    // Tepe ~-9 dBFS: görüşmedeki seslerin (≈-18 dBFS) biraz üstünde ama rahatsız etmeyecek kadar
    let target = if c == Cue::Arama { 0.12 } else { 0.35 };
    let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    if peak > 0.0 {
        let g = target / peak;
        x.iter_mut().for_each(|v| *v *= g);
    }
    // Son 30 ms'de sıfıra in (yankı kuyruğu kesilirken tık olmasın)
    let n = x.len();
    let fade = ((0.03 * SR) as usize).min(n);
    for (k, v) in x[n - fade..].iter_mut().enumerate() {
        *v *= 1.0 - (k + 1) as f32 / fade as f32;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hoparlör kopunca yarıda kalan ses ortasından sürmez.
    #[test]
    fn kopan_hoparlorde_bastan() {
        let pcm: Arc<[f32]> = vec![0.0; 1000].into();
        let mut q: Vec<Playing> = [0, 499, 500, 900].map(|pos| Playing { pcm: pcm.clone(), pos }).into();
        bastan(&mut q);
        assert_eq!(q.iter().map(|p| p.pos).collect::<Vec<_>>(), [0, 0]);
    }

    #[test]
    fn hepsi_uretilir_ve_kirpmaz() {
        for c in HEPSI {
            let x = samples(c);
            assert!(x.len() > 4000, "{c:?}");
            let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
            // "Çalıyor" sesi bilerek kısıktır: beklerken dinlenir
            let (az, cok) = if c == Cue::Arama { (0.1, 0.15) } else { (0.3, 0.43) };
            assert!(peak > az && peak <= cok, "{c:?} {peak}");
            assert!(x.iter().all(|v| v.is_finite()));
            // Sonu sessiz bitsin (tık yok)
            assert!(x[x.len() - 1].abs() < 0.01, "{c:?} {}", x[x.len() - 1]);
        }
        assert_eq!(Cue::from_name("ghost"), Some(Cue::Ghost));
        assert_eq!(Cue::from_name("yok"), None);
    }

    #[test]
    fn kuyruk_yalnizca_gorusmede_calisir() {
        // Kuyruk bütün süreçte ortak: aynı anda süren motor testleri karışmasın diye ayrı süreçte sına.
        if std::env::var_os("MOKOKO_TEK").is_none() {
            let r = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "cue::tests::kuyruk_yalnizca_gorusmede_calisir"])
                .env("MOKOKO_TEK", "1")
                .output()
                .unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
            return;
        }
        assert!(!enqueue(samples(Cue::Ac)));
        let g = ActiveGuard::new(|| {});
        assert!(enqueue(samples(Cue::Ac)));
        let (mut sol, mut sag) = (vec![0f32; 960], vec![0f32; 960]);
        mix_into(&mut sol, &mut sag, 1.0);
        assert!(sol.iter().any(|v| v.abs() > 0.01) && sol == sag);
        drop(g);
        assert!(!engine_active());
    }
}

#[cfg(test)]
mod elle {
    /// Elle dinleme: `cargo test --release -p mokoko cue::elle -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn hoparlorde_cal() {
        for c in super::HEPSI {
            println!("{c:?}");
            super::play_standalone(&super::samples(c), None).unwrap();
        }
    }
}
