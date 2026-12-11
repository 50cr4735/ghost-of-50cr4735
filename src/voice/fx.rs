//! Zincirin arkasındaki efekt aşamaları: filtreler, tarak, halka modülasyonu, bozucu, yankı...

use super::{Rng, PI, SR};

pub(super) enum Stage {
    Biquad(Biquad),
    Comb(Comb),
    RingMod(RingMod),
    Drive(Drive),
    Crush(Crush),
    Echo(Echo),
    Reverb(Box<Reverb>),
    Chorus(Box<Chorus>),
    Tremolo(Tremolo),
    Squelch(Squelch),
}

impl Stage {
    pub(super) fn process(&mut self, x: &mut [f32]) {
        match self {
            Stage::Biquad(s) => x.iter_mut().for_each(|v| *v = s.tick(*v)),
            Stage::Comb(s) => s.process(x),
            Stage::RingMod(s) => s.process(x),
            Stage::Drive(s) => s.process(x),
            Stage::Crush(s) => s.process(x),
            Stage::Echo(s) => s.process(x),
            Stage::Reverb(s) => s.process(x),
            Stage::Chorus(s) => s.process(x),
            Stage::Tremolo(s) => s.process(x),
            Stage::Squelch(s) => s.process(x),
        }
    }
}

/// RBJ "Audio EQ Cookbook" ikinci derece filtre.
pub(super) struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn coefs(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Biquad {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    fn w(f: f32) -> (f32, f32) {
        let w = 2.0 * PI * f.min(SR * 0.45) / SR;
        (w.cos(), w.sin())
    }
    pub(super) fn lp(f: f32, q: f32) -> Biquad {
        let (c, s) = Self::w(f);
        let a = s / (2.0 * q);
        Self::coefs((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    pub(super) fn hp(f: f32, q: f32) -> Biquad {
        let (c, s) = Self::w(f);
        let a = s / (2.0 * q);
        Self::coefs((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    pub(super) fn peak(f: f32, q: f32, db: f32) -> Biquad {
        let (c, s) = Self::w(f);
        let a = s / (2.0 * q);
        let g = 10f32.powf(db / 40.0);
        Self::coefs(1.0 + a * g, -2.0 * c, 1.0 - a * g, 1.0 + a / g, -2.0 * c, 1.0 - a / g)
    }
    fn shelf(f: f32, db: f32, high: bool) -> Biquad {
        let (c, s) = Self::w(f);
        let g = 10f32.powf(db / 40.0);
        let a = s / 2.0 * 2f32.sqrt(); // eğim S = 1
        let k = 2.0 * g.sqrt() * a;
        if high {
            Self::coefs(
                g * ((g + 1.0) + (g - 1.0) * c + k),
                -2.0 * g * ((g - 1.0) + (g + 1.0) * c),
                g * ((g + 1.0) + (g - 1.0) * c - k),
                (g + 1.0) - (g - 1.0) * c + k,
                2.0 * ((g - 1.0) - (g + 1.0) * c),
                (g + 1.0) - (g - 1.0) * c - k,
            )
        } else {
            Self::coefs(
                g * ((g + 1.0) - (g - 1.0) * c + k),
                2.0 * g * ((g - 1.0) - (g + 1.0) * c),
                g * ((g + 1.0) - (g - 1.0) * c - k),
                (g + 1.0) + (g - 1.0) * c + k,
                -2.0 * ((g - 1.0) + (g + 1.0) * c),
                (g + 1.0) + (g - 1.0) * c - k,
            )
        }
    }

    // Zincir için kısayollar
    pub(super) fn lowpass(f: f32, q: f32) -> Stage {
        Stage::Biquad(Self::lp(f, q))
    }
    pub(super) fn highpass(f: f32, q: f32) -> Stage {
        Stage::Biquad(Self::hp(f, q))
    }
    pub(super) fn peaking(f: f32, q: f32, db: f32) -> Stage {
        Stage::Biquad(Self::peak(f, q, db))
    }
    pub(super) fn lowshelf(f: f32, db: f32) -> Stage {
        Stage::Biquad(Self::shelf(f, db, false))
    }
    pub(super) fn highshelf(f: f32, db: f32) -> Stage {
        Stage::Biquad(Self::shelf(f, db, true))
    }

    #[inline]
    pub(super) fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Basit gecikme hattı.
pub(super) struct Delay {
    buf: Vec<f32>,
    pos: usize,
}

impl Delay {
    pub(super) fn new(len: usize) -> Self {
        Delay { buf: vec![0.0; len.max(1)], pos: 0 }
    }
    /// Uzunluk kadar önce yazılmış değer (tam gecikme).
    #[inline]
    pub(super) fn read(&self) -> f32 {
        self.buf[self.pos]
    }
    /// `back` örnek önce yazılmış değer (1 = son yazılan).
    #[inline]
    pub(super) fn read_back(&self, back: usize) -> f32 {
        let len = self.buf.len();
        self.buf[(self.pos + len - back.clamp(1, len)) % len]
    }
    /// `back` örnek önceki değer, kesirli (doğrusal ara değer).
    #[inline]
    pub(super) fn read_frac(&self, back: f32) -> f32 {
        let len = self.buf.len();
        let b = back.clamp(1.0, (len - 2) as f32);
        let i = b.floor() as usize;
        let fr = b - i as f32;
        let a = self.buf[(self.pos + len - i) % len];
        let c = self.buf[(self.pos + len - i - 1) % len];
        a + (c - a) * fr
    }
    #[inline]
    pub(super) fn write(&mut self, v: f32) {
        self.buf[self.pos] = v;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
    }
}

/// Geri beslemeli tarak filtresi: metalik, "teneke" tını.
pub(super) struct Comb {
    d: Delay,
    fb: f32,
    mix: f32,
}

impl Comb {
    pub(super) fn new(ms: f32, fb: f32, mix: f32) -> Stage {
        Stage::Comb(Comb { d: Delay::new((ms * SR / 1000.0) as usize), fb, mix })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            let y = *v + self.fb * self.d.read();
            self.d.write(y);
            *v = (1.0 - self.mix) * *v + self.mix * y * (1.0 - self.fb);
        }
    }
}

/// Halka modülasyonu: sesi bir sinüsle çarpar (robotik / uzaylı tını).
pub(super) struct RingMod {
    phase: f32,
    inc: f32,
    mix: f32,
}

impl RingMod {
    pub(super) fn new(hz: f32, mix: f32) -> Stage {
        Stage::RingMod(RingMod { phase: 0.0, inc: 2.0 * PI * hz / SR, mix })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            *v *= 1.0 - self.mix + self.mix * self.phase.sin();
            self.phase += self.inc;
            if self.phase > 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
        }
    }
}

/// Yumuşak doyum (tanh) bozucusu.
pub(super) struct Drive {
    g: f32,
    norm: f32,
}

impl Drive {
    pub(super) fn new(g: f32) -> Stage {
        Stage::Drive(Drive { g, norm: 1.0 / g.tanh() })
    }
    fn process(&mut self, x: &mut [f32]) {
        x.iter_mut().for_each(|v| *v = (*v * self.g).tanh() * self.norm * 0.5 + *v * 0.5);
    }
}

/// Bit ve örnekleme hızı düşürücü (eski oyun konsolu).
pub(super) struct Crush {
    levels: f32,
    hold: usize,
    n: usize,
    last: f32,
}

impl Crush {
    pub(super) fn new(bits: u32, hold: usize) -> Stage {
        Stage::Crush(Crush { levels: (1u32 << (bits - 1)) as f32, hold: hold.max(1), n: 0, last: 0.0 })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            if self.n == 0 {
                self.last = (*v * self.levels).round() / self.levels;
            }
            self.n = (self.n + 1) % self.hold;
            *v = self.last;
        }
    }
}

/// Geri beslemeli yankı; her yankıda tizler biraz söner (gerçek kaya/duvar yansıması gibi).
pub(super) struct Echo {
    d: Delay,
    fb: f32,
    mix: f32,
    lp: f32,
}

impl Echo {
    pub(super) fn new(ms: f32, fb: f32, mix: f32) -> Stage {
        Stage::Echo(Echo { d: Delay::new((ms * SR / 1000.0) as usize), fb, mix, lp: 0.0 })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            let e = self.d.read();
            self.lp += 0.35 * (e - self.lp);
            self.d.write(*v + self.fb * self.lp);
            *v += self.mix * self.lp;
        }
    }
}

/// Geri beslemeli gecikme ağı (FDN) yankısı: 8 gecikme hattı, Householder karışımı, hat başına
/// tiz sönümü ve iki yayıcı tüm geçiren. Eski 4 taraklı Schroeder yankısının metalik "çınlaması"
/// yoktur; yankı süresi (RT60) doğrudan saniye olarak verilir.
pub(super) struct Reverb {
    pre: Delay,
    diff: [(Delay, f32); 2],
    lines: [Delay; 8],
    g: [f32; 8],
    lp: [f32; 8],
    damp: f32,
    norm: f32,
    wet: f32,
    dry: f32,
}

impl Reverb {
    /// `rt60` sn, `size` oda büyüklüğü çarpanı (1 ≈ 30–60 ms hatlar), `damp` 0..1 tiz sönümü,
    /// `pre_ms` ön gecikme, `mix` 0..1 yankı payı.
    pub(super) fn new(rt60: f32, size: f32, damp: f32, pre_ms: f32, mix: f32) -> Stage {
        const BASE: [usize; 8] = [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797];
        let lens = BASE.map(|n| ((n as f32 * size) as usize).max(64));
        let g = lens.map(|n| 10f32.powf(-3.0 * n as f32 / (rt60.max(0.1) * SR)));
        let g_avg = g.iter().sum::<f32>() / 8.0;
        Stage::Reverb(Box::new(Reverb {
            pre: Delay::new(((pre_ms * SR / 1000.0) as usize).max(1)),
            diff: [(Delay::new(142), 0.6), (Delay::new(379), 0.6)],
            lines: lens.map(Delay::new),
            g,
            lp: [0.0; 8],
            damp: damp.clamp(0.0, 0.95),
            // Dürtü yanıtının enerjisi ~1 olsun: yankı payı kuru sesle aynı yükseklikte duyulsun.
            norm: ((1.0 - g_avg * g_avg) / 8.0).sqrt() * 1.4,
            wet: mix,
            dry: 1.0 - 0.35 * mix,
        }))
    }
    fn process(&mut self, x: &mut [f32]) {
        const SIGN: [f32; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
        for v in x.iter_mut() {
            let mut d = self.pre.read();
            self.pre.write(*v);
            for (ap, g) in self.diff.iter_mut() {
                let b = ap.read();
                let w = d + *g * b;
                ap.write(w);
                d = b - *g * w;
            }
            let mut y = [0f32; 8];
            let mut sum = 0.0;
            let mut out = 0.0;
            for i in 0..8 {
                let o = self.lines[i].read();
                out += SIGN[i] * o;
                self.lp[i] = o + self.damp * (self.lp[i] - o);
                y[i] = self.lp[i] * self.g[i];
                sum += y[i];
            }
            let h = sum * 0.25; // Householder: y - (2/N)·Σy
            for i in 0..8 {
                self.lines[i].write(y[i] - h + d);
            }
            *v = *v * self.dry + out * self.norm * self.wet;
        }
    }
}

/// İki sesli koro: yavaşça salınan kısa gecikmelerle "kalabalık" tını.
pub(super) struct Chorus {
    d: Delay,
    phase: [f32; 2],
    mix: f32,
}

impl Chorus {
    pub(super) fn new(mix: f32) -> Stage {
        Stage::Chorus(Box::new(Chorus { d: Delay::new(2048), phase: [0.0, 1.7], mix }))
    }
    fn process(&mut self, x: &mut [f32]) {
        const RATES: [f32; 2] = [0.8, 1.13];
        const BASE: [f32; 2] = [18.0, 26.0];
        for v in x.iter_mut() {
            self.d.write(*v);
            let mut wet = 0.0;
            for k in 0..2 {
                let ms = BASE[k] + 3.0 * self.phase[k].sin();
                wet += self.d.read_frac(ms * SR / 1000.0);
                self.phase[k] += 2.0 * PI * RATES[k] / SR;
                if self.phase[k] > 2.0 * PI {
                    self.phase[k] -= 2.0 * PI;
                }
            }
            *v = *v * (1.0 - 0.4 * self.mix) + wet * 0.5 * self.mix;
        }
    }
}

/// Genlik titremesi.
pub(super) struct Tremolo {
    phase: f32,
    inc: f32,
    depth: f32,
}

impl Tremolo {
    pub(super) fn new(hz: f32, depth: f32) -> Stage {
        Stage::Tremolo(Tremolo { phase: 0.0, inc: 2.0 * PI * hz / SR, depth })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            *v *= 1.0 - self.depth * (0.5 + 0.5 * self.phase.sin());
            self.phase += self.inc;
            if self.phase > 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
        }
    }
}

/// Telsiz susturucusu: konuşurken arkada hafif parazit, konuşma bitince kısa "kşşt" kuyruğu.
pub(super) struct Squelch {
    env: f32,
    open: bool,
    hold: usize,
    tail: usize,
    rng: Rng,
}

impl Squelch {
    const HOLD: usize = (0.22 * SR) as usize;
    const TAIL: usize = (0.16 * SR) as usize;

    pub(super) fn new() -> Stage {
        Stage::Squelch(Squelch { env: 0.0, open: false, hold: 0, tail: 0, rng: Rng::new(0x5EED_1234) })
    }
    fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            let a = v.abs();
            // Zarf: hızlı yükselir (~2 ms), yavaş düşer (~60 ms).
            let k = if a > self.env { 0.01 } else { 0.00035 };
            self.env += k * (a - self.env);
            if self.env > 0.02 {
                self.open = true;
                self.hold = Self::HOLD;
                self.tail = 0;
            } else if self.open {
                self.hold -= 1;
                if self.hold == 0 {
                    self.open = false;
                    self.tail = Self::TAIL;
                }
            }
            let n = self.rng.uni();
            if self.open {
                *v += n * 0.012;
            } else if self.tail > 0 {
                let r = self.tail as f32 / Self::TAIL as f32;
                *v += n * 0.16 * r * r.sqrt();
                self.tail -= 1;
            }
        }
    }
}
