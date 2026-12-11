//! TD-PSOLA perde/tını kaydırıcı.
//!
//! 1. Perde bulunur (`PitchTracker`, 10 ms'de bir).
//! 2. Ötümlü seste her titreşim darbesine (gırtlak kapanması) bir **perde işareti** konur: bir
//!    periyot ilerideki enerji tepesi aranır. Taneler bu işaretlere ortalanır; böylece her tane
//!    tam bir ses yolu yanıtı içerir ve kaydırma "iki yarım darbe" girişimi (pürüzlü, boğuk ses)
//!    yapmaz.
//! 3. Çıkışta yeni periyotla sentez noktaları dizilir; her noktaya en yakın işaretin tanesi
//!    pencerelenip eklenir. Tane okunurken sıkıştırılıp/genişletilerek tını (formant) bağımsız
//!    olarak kaydırılır.
//!
//! Hedef perde kipinde (anime, kadın, erkek...) sabit yarım ton yerine konuşanın ortalama
//! perdesi izlenir ve sesi hedef perdeye taşıyan oran her an hesaplanır; tını oranı da konuşanın
//! ses yolu boyuna (perdesinden tahmin) göre ayarlanır. Böylece kalın erkek sesi de, ince kadın
//! sesi de aynı "anime kızı" perdesine ve tınısına ulaşır, tonlama da korunur (istenirse abartılır).

use std::collections::VecDeque;

use super::pitch::{PitchTracker, ANALYSIS};
use super::{hann, st, Rng, SR};

const RING: usize = 8192;
const MASK: usize = RING - 1;
/// Tanenin çıkıştaki ve girişte kapladığı yarı uzunluk için üst sınır.
const H_MAX: f32 = 1024.0;
const S_MAX: f32 = 1024.0;
/// Sabit gecikme (örnek): ~43 ms. İşaret bulmak ve taneyi okumak için bir-iki periyot ileriye
/// bakmak gerekir; 85 Hz'den kalın seslerde tanelerin en baştaki küçük bir kısmı kırpılabilir.
pub const SHIFT_DELAY: usize = 2048;
const HOP: usize = 480;
/// Ötümsüz (sürtünmeli, "s", "ş" gibi) seslerde tane aralığı: 5 ms.
const UNVOICED_P: f32 = 240.0;

/// Hedef ses: ortalama perde (Hz), tonlama abartısı (1 = aynı) ve ses yolu ölçeği
/// (yetişkin erkek ≈ 1, kadın ≈ 1.17, çocuk ≈ 1.35).
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) f0: f32,
    pub(super) expr: f32,
    pub(super) size: f32,
}

#[derive(Clone, Copy)]
struct Mark {
    t: f64,
    p: f32,
    voiced: bool,
}

pub(super) struct Psola {
    x: Vec<f32>,
    /// İşaret aramak için alçak geçirilmiş kopya (~1 kHz)
    lp: Vec<f32>,
    lp_z: f32,
    ola: Vec<f32>,
    wsum: Vec<f32>,
    t_in: i64,
    t_out: i64,
    next_syn: f64,
    marks: VecDeque<Mark>,
    last_mark: f64,
    last_voiced: bool,
    tracker: PitchTracker,
    voiced: bool,
    period: f32,
    pitch: f32,
    formant: f32,
    target: Option<Target>,
    /// Konuşanın ortalama perdesi, log2(Hz)
    spk_log: f32,
    spk_n: u32,
    /// (hız Hz, derinlik yarım ton)
    pub(super) vibrato: Option<(f32, f32)>,
    vib_phase: f32,
    /// Periyot oynaması (0.02 = ±%2) ve genlik oynaması: yaşlı/hırıltılı ses
    pub(super) jitter: f32,
    pub(super) shimmer: f32,
    /// Her ikinci darbeyi kısar: alt oktav "hırlama" (iblis, dev)
    pub(super) sub: f32,
    grain_n: u32,
    rng: Rng,
    since_hop: usize,
    /// Bu parçada yapılan perde tahminleri (diğer katmanlar için)
    pub(super) est_log: Vec<(bool, f32)>,
    /// Ek katmansa: ilk katmanın tahminleri ve sıradaki indeks
    follow: Option<(Vec<(bool, f32)>, usize)>,
    #[cfg(test)]
    pub(super) clipped: usize,
}

impl Psola {
    fn base(pitch: f32, formant: f32, target: Option<Target>) -> Self {
        Psola {
            x: vec![0.0; RING],
            lp: vec![0.0; RING],
            lp_z: 0.0,
            ola: vec![0.0; RING],
            wsum: vec![0.0; RING],
            t_in: 0,
            t_out: -(SHIFT_DELAY as i64),
            next_syn: 0.0,
            marks: VecDeque::with_capacity(64),
            last_mark: 0.0,
            last_voiced: false,
            tracker: PitchTracker::new(),
            voiced: false,
            period: UNVOICED_P,
            pitch,
            formant,
            target,
            spk_log: 140f32.log2(),
            spk_n: 0,
            vibrato: None,
            vib_phase: 0.0,
            jitter: 0.0,
            shimmer: 0.0,
            sub: 0.0,
            grain_n: 0,
            rng: Rng::new(0x9E37_79B9),
            since_hop: 0,
            est_log: Vec::with_capacity(8),
            follow: None,
            #[cfg(test)]
            clipped: 0,
        }
    }

    /// Sabit oranlı kaydırma (perde ve tını çarpanı).
    pub(super) fn ratio(pitch: f32, formant: f32) -> Self {
        Self::base(pitch, formant, None)
    }

    /// Hedef sese taşıyan kaydırma.
    pub(super) fn target(f0: f32, expr: f32, size: f32) -> Self {
        Self::base(1.0, 1.0, Some(Target { f0, expr, size }))
    }

    /// Aynı girişi işleyen ilk katmanın perde tahminlerini kullan (yeniden arama).
    pub(super) fn follow_from(&mut self, log: &[(bool, f32)]) {
        let (l, i) = self.follow.get_or_insert_with(|| (Vec::with_capacity(8), 0));
        l.clear();
        l.extend_from_slice(log);
        *i = 0;
    }

    pub(super) fn process(&mut self, io: &mut [f32]) {
        self.est_log.clear();
        let mut off = 0;
        while off < io.len() {
            let n = (HOP - self.since_hop).min(io.len() - off);
            self.block(&mut io[off..off + n]);
            self.since_hop += n;
            if self.since_hop >= HOP {
                self.since_hop = 0;
            }
            off += n;
        }
    }

    #[inline]
    fn at(&self, t: i64) -> f32 {
        self.x[(t as usize) & MASK]
    }

    #[inline]
    fn interp(&self, t: f64) -> f32 {
        let i = t.floor();
        let fr = (t - i) as f32;
        let i = i as i64;
        let a = self.at(i);
        a + (self.at(i + 1) - a) * fr
    }

    fn block(&mut self, io: &mut [f32]) {
        const LP_A: f32 = 0.123; // 1 - e^(-2π·1000/48000)
        for &v in io.iter() {
            let i = (self.t_in as usize) & MASK;
            self.x[i] = v;
            self.lp_z += LP_A * (v - self.lp_z);
            self.lp[i] = self.lp_z;
            self.t_in += 1;
        }
        if self.since_hop + io.len() >= HOP && self.t_in >= ANALYSIS as i64 {
            match self.follow.as_mut() {
                Some((log, i)) => {
                    if let Some(&(v, p)) = log.get(*i) {
                        self.voiced = v;
                        self.period = p;
                    }
                    *i += 1;
                }
                None => {
                    let base = self.t_in - ANALYSIS as i64;
                    for i in 0..ANALYSIS {
                        self.tracker.full[i] = self.x[((base + i as i64) as usize) & MASK];
                    }
                    self.tracker.analyze();
                    self.voiced = self.tracker.voiced;
                    self.period = self.tracker.period;
                    self.est_log.push((self.voiced, self.period));
                }
            }
            if self.voiced {
                self.learn_speaker(SR / self.period);
            }
        }
        self.place_marks();
        self.synthesize();
        for v in io.iter_mut() {
            let i = (self.t_out as usize) & MASK;
            let w = self.wsum[i];
            *v = if w > 1.0 { self.ola[i] / w } else { self.ola[i] };
            self.ola[i] = 0.0;
            self.wsum[i] = 0.0;
            self.t_out += 1;
        }
    }

    /// Konuşanın ortalama perdesini öğrenir: ilk ötümlü anlarda hızlı, sonra ~4 sn'lik ortalama.
    fn learn_speaker(&mut self, f0: f32) {
        let mut l = f0.log2();
        if self.spk_n > 20 {
            // Tek tük perde hataları ortalamayı bozmasın.
            l = l.clamp(self.spk_log - 1.0, self.spk_log + 1.0);
        }
        self.spk_n = self.spk_n.saturating_add(1);
        let a = (1.0 / self.spk_n as f32).max(1.0 / 400.0);
        self.spk_log += a * (l - self.spk_log);
    }

    /// Giriş zamanında yeni perde işaretleri koyar (girişte yeterince ileri bakılabildikçe).
    fn place_marks(&mut self) {
        loop {
            if self.voiced {
                let p = self.period as f64;
                let (lo, hi) = if self.last_voiced {
                    (self.last_mark + 0.7 * p, self.last_mark + 1.3 * p)
                } else {
                    (self.last_mark + 0.25 * p, self.last_mark + 1.25 * p)
                };
                let r = ((p / 8.0).round() as i64).max(4);
                let (lo, hi) = (lo.ceil() as i64, hi.floor() as i64);
                if hi + r + 1 > self.t_in {
                    break;
                }
                // Kayan pencereli enerji: darbe tepesi = periyodun enerji merkezi.
                let sq = |t: i64| {
                    let v = self.lp[(t as usize) & MASK];
                    v * v
                };
                let mut e: f32 = (lo - r..=lo + r).map(sq).sum();
                let pred = self.last_mark + p;
                let (mut bt, mut bs) = (lo, f32::MIN);
                for t in lo..=hi {
                    if t > lo {
                        e += sq(t + r) - sq(t - r - 1);
                    }
                    let s = if self.last_voiced {
                        let d = ((t as f64 - pred) / (0.3 * p)) as f32;
                        e * (1.0 - 0.35 * d * d)
                    } else {
                        e
                    };
                    if s > bs {
                        bs = s;
                        bt = t;
                    }
                }
                // Tanenin periyodu: işaretler arası gerçek aralık (girişin doğal mikro dalgalanması
                // korunur, sentez noktaları işaretlerden kaymaz), uç değerlere karşı sınırlı.
                let p_mark = if self.last_voiced {
                    let gap = (bt as f64 - self.last_mark) as f32;
                    0.75 * gap.clamp(0.9 * self.period, 1.1 * self.period) + 0.25 * self.period
                } else {
                    self.period
                };
                self.marks.push_back(Mark { t: bt as f64, p: p_mark, voiced: true });
                self.last_mark = bt as f64;
                self.last_voiced = true;
            } else {
                let t = self.last_mark + UNVOICED_P as f64;
                if t > self.t_in as f64 {
                    break;
                }
                self.marks.push_back(Mark { t, p: UNVOICED_P, voiced: false });
                self.last_mark = t;
                self.last_voiced = false;
            }
        }
    }

    /// Konuşanın ses yolu ölçeği, ortalama perdesinden (100 Hz → 1.0, oktav başına +0.2).
    fn speaker_size(&self) -> f32 {
        (1.0 + 0.2 * (self.spk_log - 100f32.log2())).clamp(0.95, 1.35)
    }

    /// Bir tane için (çıkış periyodu, tını çarpanı).
    fn grain_params(&mut self, m: &Mark) -> (f32, f32) {
        let f = match self.target {
            Some(t) => (t.size / self.speaker_size()).clamp(0.55, 1.9),
            None => self.formant,
        };
        if !m.voiced {
            return (UNVOICED_P, f);
        }
        let f0_in = SR / m.p;
        let mut f0 = match self.target {
            Some(t) => (t.f0.log2() + t.expr * (f0_in.log2() - self.spk_log)).exp2(),
            None => f0_in * self.pitch,
        };
        if let Some((_, depth)) = self.vibrato {
            f0 *= st(depth * self.vib_phase.sin());
        }
        if self.jitter > 0.0 {
            f0 *= 1.0 + self.jitter * self.rng.uni();
        }
        ((SR / f0).clamp(40.0, 1200.0), f)
    }

    fn synthesize(&mut self) {
        loop {
            // Çok geride kalındıysa (ör. uzun süre işaret yoksa) çıkışa yetiş.
            if self.next_syn < (self.t_out - 1200) as f64 {
                self.next_syn = self.t_out as f64;
            }
            let s = self.next_syn;
            while self.marks.len() >= 2 && self.marks[1].t <= s {
                self.marks.pop_front();
            }
            if self.marks.len() < 2 {
                break;
            }
            let (a, b) = (self.marks[0], self.marks[1]);
            let m = if a.t > s || s - a.t <= b.t - s { a } else { b };
            let (p_out, f) = self.grain_params(&m);
            // Tane yarı uzunluğu: ötümlü seste bir giriş periyodu (tınıya göre ölçekli): tanede
            // tek bir darbe olur. Ötümsüz seste (gürültü) çıkışta boşluk kalmamalı.
            let mut h = if m.voiced { m.p / f } else { (m.p / f).max(p_out) };
            h = h.clamp(24.0, H_MAX);
            if h * f > S_MAX {
                h = S_MAX / f;
            }
            let span = h * f;
            if m.t + span as f64 + 2.0 > self.t_in as f64 {
                break;
            }
            let mut g = 1.0;
            if m.voiced {
                if self.shimmer > 0.0 {
                    g -= self.shimmer * (0.5 + 0.5 * self.rng.uni());
                }
                if self.sub > 0.0 && self.grain_n & 1 == 1 {
                    g *= 1.0 - self.sub;
                }
            }
            let hi = h.floor() as i64;
            let center = s.round() as i64;
            let frac = s - center as f64;
            let inv_h = 1.0 / h;
            for k in -hi..=hi {
                let pos = center + k;
                if pos < self.t_out {
                    #[cfg(test)]
                    {
                        self.clipped += 1;
                    }
                    continue;
                }
                let kk = k as f64 - frac;
                let w = hann(kk.abs() as f32 * inv_h);
                if w <= 0.0 {
                    continue;
                }
                let v = self.interp(m.t + kk * f as f64);
                let o = (pos as usize) & MASK;
                self.ola[o] += w * g * v;
                self.wsum[o] += w;
            }
            self.next_syn += p_out as f64;
            self.grain_n = self.grain_n.wrapping_add(1);
            if let Some((rate, _)) = self.vibrato {
                self.vib_phase = (self.vib_phase + 2.0 * std::f32::consts::PI * rate * p_out / SR) % (2.0 * std::f32::consts::PI);
            }
        }
    }
}
