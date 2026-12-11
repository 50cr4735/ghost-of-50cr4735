//! Ses değiştirici.
//!
//! - **İnsan sesleri** (anime kızı, kadın, erkek, çocuk, dev...) perde eşzamanlı üst üste ekleme
//!   (TD-PSOLA, `psola.rs`) ile yapılır. Taneler gırtlak darbelerine hizalanır; perde sabit yarım
//!   ton yerine konuşanın kendi ortalama perdesine göre **hedef sese** taşınır, tını (formant) da
//!   konuşanın ses yolu boyuna göre ayarlanır. Kalın erkek sesi de ince kadın sesi de aynı hedefe
//!   ulaşır, tonlama korunur (anime için abartılır).
//! - **Makine sesleri** (robot, 8-bit) ve **fısıltı** (hayalet, yaşlı sesindeki nefes) LPC ses
//!   kodlayıcıyla (`vocoder.rs`) yapılır: ağız şekli korunur, ses kaynağı değiştirilir.
//! - Üstüne gerçekçi bir efekt zinciri (`fx.rs`): FDN yankı, telsiz susturucusu, filtreler...
//!
//! Hepsi 48 kHz mono üzerinde çalışır, kurulumdan sonra bellek ayırmaz ve bir çekirdeğin
//! yaklaşık %1'inden az işlemci kullanır. İnsan sesi efektleri ~43 ms gecikme ekler;
//! "Orijinal" hiç gecikme eklemez.

use std::f32::consts::PI;

mod fx;
pub(crate) mod pitch;
mod psola;
#[cfg(test)]
mod tests;
mod vocoder;

use fx::*;
use psola::Psola;
use vocoder::{Excite, Vocoder, VOC_LAT};

pub use psola::SHIFT_DELAY;

const SR: f32 = 48_000.0;

// ───────────────────────────── Hazır sesler ─────────────────────────────

/// Seçilebilir ses efektleri.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Orijinal,
    Anime,
    Kadin,
    Erkek,
    Cocuk,
    Sincap,
    Dev,
    Iblis,
    Cyborg,
    Robot,
    Uzayli,
    Hayalet,
    Yasli,
    Telsiz,
    Magara,
    Koro,
    Retro,
    Ozel,
}

impl Preset {
    pub const ALL: [Preset; 18] = [
        Preset::Orijinal,
        Preset::Anime,
        Preset::Kadin,
        Preset::Erkek,
        Preset::Cocuk,
        Preset::Sincap,
        Preset::Dev,
        Preset::Iblis,
        Preset::Cyborg,
        Preset::Robot,
        Preset::Uzayli,
        Preset::Hayalet,
        Preset::Yasli,
        Preset::Telsiz,
        Preset::Magara,
        Preset::Koro,
        Preset::Retro,
        Preset::Ozel,
    ];

    /// Komut satırı / arayüz kimliği.
    pub fn id(self) -> &'static str {
        match self {
            Preset::Orijinal => "orijinal",
            Preset::Anime => "anime",
            Preset::Kadin => "kadin",
            Preset::Erkek => "erkek",
            Preset::Cocuk => "cocuk",
            Preset::Sincap => "sincap",
            Preset::Dev => "dev",
            Preset::Iblis => "iblis",
            Preset::Cyborg => "cyborg",
            Preset::Robot => "robot",
            Preset::Uzayli => "uzayli",
            Preset::Hayalet => "hayalet",
            Preset::Yasli => "yasli",
            Preset::Telsiz => "telsiz",
            Preset::Magara => "magara",
            Preset::Koro => "koro",
            Preset::Retro => "retro",
            Preset::Ozel => "ozel",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Orijinal => "Orijinal",
            Preset::Anime => "Anime kızı",
            Preset::Kadin => "Kadın",
            Preset::Erkek => "Erkek",
            Preset::Cocuk => "Çocuk",
            Preset::Sincap => "Sincap",
            Preset::Dev => "Dev",
            Preset::Iblis => "İblis",
            Preset::Cyborg => "Cyborg",
            Preset::Robot => "Robot",
            Preset::Uzayli => "Uzaylı",
            Preset::Hayalet => "Hayalet",
            Preset::Yasli => "Yaşlı",
            Preset::Telsiz => "Telsiz",
            Preset::Magara => "Mağara",
            Preset::Koro => "Koro",
            Preset::Retro => "8-bit",
            Preset::Ozel => "Özel",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Preset::Orijinal => "🎙️",
            Preset::Anime => "🌸",
            Preset::Kadin => "👩",
            Preset::Erkek => "👨",
            Preset::Cocuk => "🧒",
            Preset::Sincap => "🐿️",
            Preset::Dev => "🗿",
            Preset::Iblis => "😈",
            Preset::Cyborg => "🦾",
            Preset::Robot => "🤖",
            Preset::Uzayli => "👽",
            Preset::Hayalet => "👻",
            Preset::Yasli => "👴",
            Preset::Telsiz => "📻",
            Preset::Magara => "🏔️",
            Preset::Koro => "🎶",
            Preset::Retro => "👾",
            Preset::Ozel => "🎛️",
        }
    }

    pub fn from_id(s: &str) -> Option<Preset> {
        let s = s.trim().to_lowercase();
        Preset::ALL.iter().copied().find(|p| p.id() == s)
    }
}

/// Seçili efekt ve "Özel" için perde/tını ayarı (yarım ton).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceSettings {
    pub preset: Preset,
    /// Perde kaydırma, yarım ton (-12..+12). Yalnızca `Ozel` için.
    pub pitch_st: f32,
    /// Tını kaydırma, yarım ton (-8..+8). Yalnızca `Ozel` için.
    pub formant_st: f32,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        VoiceSettings { preset: Preset::Orijinal, pitch_st: 0.0, formant_st: 0.0 }
    }
}

impl VoiceSettings {
    pub fn preset(p: Preset) -> Self {
        VoiceSettings { preset: p, ..Default::default() }
    }
}

fn st(semitones: f32) -> f32 {
    2f32.powf(semitones / 12.0)
}

// ───────────────────────────── Ses değiştirici ─────────────────────────────

/// Görüşme sırasında efekt değiştirilebilen ses değiştirici.
/// Değişimde 20 ms sönme + 20 ms belirme yapılır, tık sesi olmaz.
pub struct VoiceChanger {
    current: VoiceSettings,
    chain: Chain,
    pending: Option<VoiceSettings>,
    fade_in: bool,
}

impl VoiceChanger {
    pub fn new(s: VoiceSettings) -> Self {
        VoiceChanger { current: s, chain: Chain::build(&s), pending: None, fade_in: false }
    }

    pub fn settings(&self) -> VoiceSettings {
        self.pending.unwrap_or(self.current)
    }

    /// Efekti değiştirir (bir sonraki `process` çağrısında yumuşak geçişle uygulanır).
    pub fn set(&mut self, s: VoiceSettings) {
        if s != self.current {
            self.pending = Some(s);
        } else {
            self.pending = None;
        }
    }

    pub fn is_active(&self) -> bool {
        !self.chain.is_empty() || self.pending.is_some() || self.fade_in
    }

    /// Yerinde işler. Herhangi bir uzunlukta parça verilebilir.
    pub fn process(&mut self, x: &mut [f32]) {
        let _ftz = FlushDenormals::on();
        self.chain.process(x);
        let n = x.len().max(1) as f32;
        if let Some(next) = self.pending.take() {
            // Eski efektle sön, yenisine geç; yenisi bir sonraki parçada belirecek.
            for (i, v) in x.iter_mut().enumerate() {
                *v *= 1.0 - (i as f32 + 1.0) / n;
            }
            self.current = next;
            self.chain = Chain::build(&next);
            self.fade_in = true;
        } else if self.fade_in {
            for (i, v) in x.iter_mut().enumerate() {
                *v *= (i as f32 + 1.0) / n;
            }
            self.fade_in = false;
        }
    }
}

/// Paralel ses katmanı.
enum Layer {
    Psola(Box<Psola>),
    Voc(Box<Vocoder>),
}

/// Bir efektin tüm aşamaları: paralel katmanlar (kaydırıcı / ses kodlayıcı) + ardışık efektler.
struct Chain {
    /// (katman, karışım kazancı)
    layers: Vec<(Layer, f32)>,
    /// Katmanlar varken kuru sesin karışım payı (0 = yalnızca işlenmiş ses)
    dry: f32,
    stages: Vec<Stage>,
    gain: f32,
    /// Efektler arası ses yüksekliği eşitleme (dB), konuşma kayıtlarıyla ölçülmüş
    makeup_db: f32,
    /// Katmanları hizalamak için giriş geçmişi (PSOLA katmanı varsa onun gecikmesine göre)
    latency: usize,
    hist: Option<Delay>,
    scratch: Vec<f32>,
    acc: Vec<f32>,
    dly: Vec<f32>,
    vdl: Vec<f32>,
}

impl Chain {
    fn empty() -> Self {
        Chain {
            layers: Vec::new(),
            dry: 0.0,
            stages: Vec::new(),
            gain: 1.0,
            makeup_db: 0.0,
            latency: 0,
            hist: None,
            scratch: Vec::new(),
            acc: Vec::new(),
            dly: Vec::new(),
            vdl: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.layers.is_empty() && self.stages.is_empty() && self.gain == 1.0
    }

    /// Sabit yarım tonla perde/tını kaydırma katmanı.
    fn shift(self, pitch_st: f32, formant_st: f32, mix: f32) -> Self {
        self.psola(Psola::ratio(st(pitch_st), st(formant_st)), mix)
    }
    /// Hedef sese taşıyan katman: ortalama perde (Hz), tonlama abartısı, ses yolu ölçeği.
    fn target(self, f0: f32, expr: f32, size: f32, mix: f32) -> Self {
        self.psola(Psola::target(f0, expr, size), mix)
    }
    fn psola(mut self, p: Psola, mix: f32) -> Self {
        self.layers.push((Layer::Psola(Box::new(p)), mix));
        self
    }
    fn voc(mut self, e: Excite, mix: f32) -> Self {
        self.layers.push((Layer::Voc(Box::new(Vocoder::new(e))), mix));
        self
    }
    fn dry(mut self, d: f32) -> Self {
        self.dry = d;
        self
    }
    fn stage(mut self, s: Stage) -> Self {
        self.stages.push(s);
        self
    }
    fn makeup(mut self, db: f32) -> Self {
        self.makeup_db = db;
        self
    }

    fn build(s: &VoiceSettings) -> Chain {
        let c = Chain::empty();
        let with = |mut p: Psola, f: &dyn Fn(&mut Psola)| {
            f(&mut p);
            p
        };
        match s.preset {
            Preset::Orijinal => c,
            Preset::Ozel => {
                if s.pitch_st.abs() < 0.05 && s.formant_st.abs() < 0.05 {
                    c
                } else {
                    c.shift(s.pitch_st.clamp(-12.0, 12.0), s.formant_st.clamp(-8.0, 8.0), 1.0)
                }
            }
            // Sevimli, parlak genç kız sesi: ~330 Hz, hareketli tonlama, kısa ses yolu.
            Preset::Anime => c
                .target(360.0, 1.6, 1.24, 1.0)
                .stage(Biquad::highpass(220.0, 0.7))
                .stage(Biquad::lowshelf(450.0, -7.0))
                .stage(Biquad::peaking(1300.0, 0.8, 4.5))
                .stage(Biquad::peaking(3100.0, 1.2, -6.0))
                .stage(Biquad::highshelf(6000.0, -4.0)),
            Preset::Kadin => c
                .target(205.0, 1.15, 1.17, 1.0)
                .stage(Biquad::highpass(130.0, 0.7))
                .stage(Biquad::peaking(2600.0, 1.0, 1.5)),
            Preset::Erkek => c.target(108.0, 0.95, 0.97, 1.0).stage(Biquad::lowshelf(220.0, 1.5)),
            Preset::Cocuk => c.target(285.0, 1.25, 1.38, 1.0).stage(Biquad::highpass(200.0, 0.7)),
            Preset::Sincap => c.target(520.0, 1.2, 1.75, 1.0).stage(Biquad::highpass(300.0, 0.7)),
            Preset::Dev => c
                .psola(with(Psola::target(66.0, 0.85, 0.76), &|p| p.sub = 0.15), 1.0)
                .stage(Biquad::lowshelf(180.0, 3.0))
                .stage(Biquad::lowpass(6500.0, 0.7))
                .stage(Reverb::new(1.4, 1.5, 0.45, 15.0, 0.2)),
            // Kalın, hırıltılı iki katman (alt oktav hırlama) + karanlık, geniş yankı.
            Preset::Iblis => c
                .psola(with(Psola::target(55.0, 0.8, 0.72), &|p| p.sub = 0.45), 1.0)
                .psola(with(Psola::target(82.0, 0.8, 0.8), &|p| p.jitter = 0.03), 0.45)
                .stage(Drive::new(2.2))
                .stage(Biquad::lowshelf(200.0, 3.0))
                .stage(Biquad::lowpass(5000.0, 0.7))
                .stage(Reverb::new(2.6, 1.4, 0.5, 25.0, 0.35)),
            // Yarı insan yarı makine: kendi sesin + perdeni izleyen metalik sentez sesi.
            Preset::Cyborg => c
                .shift(-1.0, -0.5, 0.6)
                .voc(Excite::Follow { ratio: 1.0, quantize: false, square: false }, 0.75)
                .stage(Biquad::highpass(150.0, 0.7))
                .stage(Comb::new(2.4, 0.55, 0.45))
                .stage(Biquad::peaking(2300.0, 1.0, 3.0))
                .stage(Biquad::lowpass(8000.0, 0.7)),
            // Klasik konuşan robot: sabit perdeli sentez kaynağı.
            Preset::Robot => c
                .voc(Excite::Fixed(105.0), 1.0)
                .stage(Biquad::highpass(120.0, 0.7))
                .stage(Comb::new(4.0, 0.35, 0.25))
                .stage(Biquad::lowpass(7500.0, 0.7)),
            Preset::Uzayli => c
                .psola(with(Psola::ratio(st(4.0), st(2.5)), &|p| p.vibrato = Some((8.0, 1.0))), 1.0)
                .stage(RingMod::new(300.0, 0.25))
                .stage(Chorus::new(0.6))
                .stage(Biquad::highpass(200.0, 0.7)),
            // Fısıltı + hafif pes, dalgalı ses + uzun, soğuk yankı.
            Preset::Hayalet => c
                .voc(Excite::Whisper, 0.9)
                .psola(with(Psola::ratio(st(-3.0), st(-1.0)), &|p| p.vibrato = Some((3.0, 0.5))), 0.35)
                .stage(Biquad::highpass(250.0, 0.7))
                .stage(Tremolo::new(0.8, 0.3))
                .stage(Reverb::new(2.8, 1.5, 0.3, 40.0, 0.42)),
            // Titrek (5.5 Hz), düzensiz, nefesli ses.
            Preset::Yasli => c
                .psola(
                    with(Psola::ratio(st(-1.0), st(-0.6)), &|p| {
                        p.vibrato = Some((5.5, 0.45));
                        p.jitter = 0.025;
                        p.shimmer = 0.25;
                    }),
                    1.0,
                )
                .voc(Excite::Whisper, 0.28)
                .stage(Biquad::lowpass(5500.0, 0.7))
                .stage(Tremolo::new(5.5, 0.12)),
            Preset::Telsiz => c
                .stage(Squelch::new())
                .stage(Biquad::highpass(400.0, 0.8))
                .stage(Biquad::highpass(400.0, 0.8))
                .stage(Biquad::peaking(1800.0, 1.0, 6.0))
                .stage(Drive::new(3.5))
                .stage(Biquad::lowpass(3000.0, 0.8))
                .stage(Biquad::lowpass(3000.0, 0.8)),
            Preset::Magara => c.stage(Echo::new(230.0, 0.3, 0.28)).stage(Reverb::new(3.5, 1.8, 0.45, 25.0, 0.5)),
            // Kendi sesin + tiz (soprano) + pes (bas) + bir eşlikçi; koro salonu yankısı.
            Preset::Koro => c
                .dry(1.0)
                .psola(with(Psola::ratio(st(12.0), st(2.5)), &|p| p.vibrato = Some((5.0, 0.15))), 0.3)
                .psola(with(Psola::ratio(st(-12.0), st(-2.5)), &|p| p.vibrato = Some((4.6, 0.1))), 0.35)
                .psola(with(Psola::ratio(st(0.15), st(1.0)), &|p| p.vibrato = Some((4.3, 0.2))), 0.4)
                .stage(Chorus::new(0.5))
                .stage(Reverb::new(2.8, 1.4, 0.35, 20.0, 0.35)),
            // Oyun konsolu: perdeni notaya yuvarlayan kare dalga + düşük çözünürlük.
            Preset::Retro => c
                .voc(Excite::Follow { ratio: 1.0, quantize: true, square: true }, 1.0)
                .stage(Biquad::highpass(150.0, 0.7))
                .stage(Crush::new(6, 4)),
        }
        .makeup(Self::loudness(s.preset))
        .finish()
    }

    /// Efektlerin ses yüksekliğini orijinale eşitleyen ek kazanç (dB): erkek ve kadın konuşma
    /// kayıtlarında gür bölümlerin ortalama düzeyi ölçülerek bulundu.
    fn loudness(p: Preset) -> f32 {
        match p {
            Preset::Anime => 6.0,
            Preset::Kadin => 2.0,
            Preset::Erkek => 0.6,
            Preset::Cocuk => 3.2,
            Preset::Sincap => 5.5,
            Preset::Dev => 1.6,
            Preset::Iblis => 1.5,
            Preset::Cyborg => 6.0,
            Preset::Robot => 3.0,
            Preset::Uzayli => 5.0,
            Preset::Hayalet => 5.0,
            Preset::Yasli => 2.4,
            Preset::Telsiz => -2.3,
            Preset::Koro => 2.9,
            Preset::Retro => 0.8,
            Preset::Orijinal | Preset::Ozel | Preset::Magara => 0.0,
        }
    }

    /// Gecikmeleri hizalar ve ses yüksekliğini kabaca eşitler.
    fn finish(mut self) -> Self {
        let has_psola = self.layers.iter().any(|l| matches!(l.0, Layer::Psola(_)));
        self.latency = if has_psola { SHIFT_DELAY } else { 0 };
        if self.latency > 0 {
            self.hist = Some(Delay::new(self.latency + 1));
        }
        let mut g = 1.0;
        for s in &self.stages {
            g *= match s {
                Stage::Drive(_) => 0.8,
                Stage::Comb(_) => 0.9,
                _ => 1.0,
            };
        }
        if !self.layers.is_empty() {
            let wet: f32 = self.layers.iter().map(|l| l.1).sum::<f32>() + self.dry;
            g /= wet.max(1.0).sqrt();
        }
        self.gain = g * 10f32.powf(self.makeup_db / 20.0);
        self
    }

    fn process(&mut self, x: &mut [f32]) {
        if !self.layers.is_empty() {
            let n = x.len();
            self.acc.clear();
            self.acc.resize(n, 0.0);
            self.scratch.resize(n, 0.0);
            // PSOLA katmanı varsa kuru ses ve ses kodlayıcı girişi onun gecikmesine hizalanır.
            if let Some(h) = self.hist.as_mut() {
                self.dly.resize(n, 0.0);
                self.vdl.resize(n, 0.0);
                for i in 0..n {
                    h.write(x[i]);
                    self.dly[i] = h.read_back(self.latency + 1);
                    self.vdl[i] = h.read_back(self.latency + 1 - VOC_LAT);
                }
            }
            let mut lead: Option<usize> = None;
            for k in 0..self.layers.len() {
                // Tüm PSOLA katmanları aynı girişi gördüğü için perdeyi yalnızca ilki arar.
                if let Some(l) = lead {
                    let (head, tail) = self.layers.split_at_mut(k);
                    if let (Layer::Psola(src), Layer::Psola(dst)) = (&head[l].0, &mut tail[0].0) {
                        dst.follow_from(&src.est_log);
                    }
                } else if matches!(self.layers[k].0, Layer::Psola(_)) {
                    lead = Some(k);
                }
                let (layer, mix) = &mut self.layers[k];
                match layer {
                    Layer::Psola(p) => {
                        self.scratch.copy_from_slice(x);
                        p.process(&mut self.scratch);
                    }
                    Layer::Voc(v) => {
                        self.scratch.copy_from_slice(if self.hist.is_some() { &self.vdl } else { x });
                        v.process(&mut self.scratch);
                    }
                }
                for (a, v) in self.acc.iter_mut().zip(&self.scratch) {
                    *a += *v * *mix;
                }
            }
            if self.dry > 0.0 {
                let d: &[f32] = if self.hist.is_some() { &self.dly } else { x };
                for (a, v) in self.acc.iter_mut().zip(d) {
                    *a += v * self.dry;
                }
            }
            x.copy_from_slice(&self.acc);
        }
        for s in &mut self.stages {
            s.process(x);
        }
        if self.gain != 1.0 {
            x.iter_mut().for_each(|v| *v *= self.gain);
        }
    }
}

// ───────────────────────────── Ortak yardımcılar ─────────────────────────────

/// İşlem süresince "denormal" (sıfıra çok yakın) sayıları sıfır say. Sessizlikte sönen yankı,
/// süzgeç ve ses kodlayıcı durumları bu bölgeye düşer; x86 işlemciler bu sayılarla onlarca kat
/// yavaş hesap yapar. Ses için fark duyulmaz. Önceki durum geri yüklenir.
struct FlushDenormals {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    old: u32,
}

impl FlushDenormals {
    #[inline]
    #[allow(deprecated)]
    fn on() -> Self {
        #[cfg(target_arch = "x86_64")]
        use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
        #[cfg(target_arch = "x86")]
        use std::arch::x86::{_mm_getcsr, _mm_setcsr};
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            // SAFETY: MXCSR yalnızca bu iş parçacığının kayan nokta kipini değiştirir; FTZ (bit 15)
            // ve DAZ (bit 6) sonuçları yalnızca denormal bölgede etkiler. Drop'ta geri yüklenir.
            let old = unsafe { _mm_getcsr() };
            unsafe { _mm_setcsr(old | 0x8040) };
            FlushDenormals { old }
        }
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        FlushDenormals {}
    }
}

impl Drop for FlushDenormals {
    #[inline]
    #[allow(deprecated)]
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: on() içinde okunan değeri geri yazar.
        unsafe {
            std::arch::x86_64::_mm_setcsr(self.old)
        };
        #[cfg(target_arch = "x86")]
        // SAFETY: on() içinde okunan değeri geri yazar.
        unsafe {
            std::arch::x86::_mm_setcsr(self.old)
        };
    }
}

/// Hızlı sözde rastgele sayı (xorshift32): gürültü, titreme.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Rng(seed.max(1))
    }
    /// [-1, 1) aralığında düzgün dağılımlı.
    #[inline]
    fn uni(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
    }
}

/// Hann penceresi w(u) = 0.5 + 0.5·cos(πu), u ∈ [0, 1]; önceden hesaplanmış tablodan.
#[inline]
fn hann(u: f32) -> f32 {
    const N: usize = 1024;
    static TABLE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| (0..=N + 1).map(|i| 0.5 + 0.5 * (PI * (i as f32 / N as f32).min(1.0)).cos()).collect());
    if u >= 1.0 {
        return 0.0;
    }
    let x = u * N as f32;
    let i = x as usize;
    t[i] + (t[i + 1] - t[i]) * (x - i as f32)
}

/// Nokta çarpım, 8 ayrı toplayıcıyla: kayan nokta sırası serbest kaldığı için derleyici
/// bunu SIMD komutlarına çevirebilir (tek toplayıcılı döngüden birkaç kat hızlı).
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mut acc = [0f32; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    let mut s: f32 = acc.iter().sum();
    for (x, y) in ra.iter().zip(rb) {
        s += x * y;
    }
    s
}
