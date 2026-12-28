//! libopus (saf Rust çevirisi) için küçük, güvenli sarmalayıcılar.

use unsafe_libopus::{self as opus, opus_decoder_ctl};

pub const SAMPLE_RATE: u32 = 48_000;
/// 20 ms'lik kare (48 kHz mono).
pub const FRAME: usize = 960;

/// 16 bitlik sesin en küçük basamağından (-90 dB) alçak ses sessizlik sayılır.
pub fn sessiz(x: &[f32]) -> bool {
    x.iter().all(|v| v.abs() < 3e-5)
}

/// Bu kadar sessiz kareden (200 ms) sonra kodlayıcı dinlenir
const DINLEN: u32 = 10;

/// Kodlayıcının ne kadar uğraşacağı (0–10). 5'te işlemci yükü %40 azalır; ses, bit hızı ~2 kbps düşmüş kadar değişir
/// (`hiz::opus_ugrasma` ile ölçüldü). Telefonda pile değer.
const UGRASMA: i32 = if cfg!(target_os = "android") { 5 } else { 10 };

/// Opus sessizliği de konuşma kadar uğraşarak kodlar; oysa görüşmede çoğu zaman susulur. Sessizlik yerleşince
/// kodlayıcı durur, son paketi yinelenir: gönderilen paketlerin sayısı ve (Ghost'ta) boyutu değişmez.
pub struct Encoder {
    st: *mut opus::OpusEncoder,
    /// Kanal sayısı (stereoda örnekler sol, sağ, sol, sağ…)
    ch: usize,
    /// Art arda gelen sessiz kare sayısı (`DINLEN`e kadar)
    sessiz: u32,
    /// Son kodlanan paket
    son: Vec<u8>,
}

// Kodlayıcı yalnızca tek bir iş parçacığında kullanılıyor.
unsafe impl Send for Encoder {}

impl Encoder {
    pub fn new(bitrate_kbps: i32) -> Result<Self, String> {
        Self::create(bitrate_kbps, 1, opus::OPUS_APPLICATION_VOIP)
    }

    fn create(bitrate_kbps: i32, ch: usize, application: i32) -> Result<Self, String> {
        let mut err = 0i32;
        let st = unsafe { opus::opus_encoder_create(SAMPLE_RATE as i32, ch as i32, application, &mut err) };
        if st.is_null() || err != opus::OPUS_OK {
            return Err(format!("Opus kodlayıcı oluşturulamadı (hata {err})"));
        }
        let enc = Encoder { st, ch, sessiz: 0, son: Vec::new() };
        unsafe {
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_BITRATE_REQUEST, bitrate_kbps * 1000);
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_VBR_REQUEST, 1);
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_COMPLEXITY_REQUEST, UGRASMA);
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_SIGNAL_REQUEST, opus::OPUS_SIGNAL_VOICE);
            opus::opus_encoder_ctl!(
                st,
                opus::OPUS_SET_MAX_BANDWIDTH_REQUEST,
                opus::OPUS_BANDWIDTH_FULLBAND
            );
            // Opus'un yerleşik FEC/PLC'si unsafe-libopus'ta bozuk çıktı üretiyor (ölçüldü):
            // kullanmıyoruz. Kayıplar uygulama düzeyinde yedekleme + kendi PLC'mizle karşılanıyor.
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_INBAND_FEC_REQUEST, 0);
            // Kayıp beklendiğini bildir: kodlayıcı kareler arası bağımlılığı azaltır,
            // atlanan kareden sonra çözme daha temiz olur.
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_PACKET_LOSS_PERC_REQUEST, 10);
            opus::opus_encoder_ctl!(st, opus::OPUS_SET_DTX_REQUEST, 0);
        }
        Ok(enc)
    }

    /// Müzik/oyun sesi için (yayının bilgisayar sesi): stereo, konuşma varsayımı yok.
    /// Mono çözücü kullanan eski sürümler bu paketleri kendiliğinden tek kanala indirir.
    pub fn new_music(bitrate_kbps: i32) -> Result<Self, String> {
        let e = Encoder::create(bitrate_kbps, 2, opus::OPUS_APPLICATION_AUDIO)?;
        unsafe {
            opus::opus_encoder_ctl!(e.st, opus::OPUS_SET_SIGNAL_REQUEST, opus::OPUS_SIGNAL_MUSIC);
        }
        Ok(e)
    }

    /// Ölçümler için: kodlayıcının ne kadar uğraşacağı (0–10)
    #[cfg(test)]
    pub fn set_karmasiklik(&mut self, k: i32) {
        unsafe {
            opus::opus_encoder_ctl!(self.st, opus::OPUS_SET_COMPLEXITY_REQUEST, k);
        }
    }

    pub fn set_bitrate(&mut self, kbps: i32) {
        self.sessiz = 0;
        unsafe {
            opus::opus_encoder_ctl!(self.st, opus::OPUS_SET_BITRATE_REQUEST, kbps * 1000);
        }
    }

    /// Kodlayıcının sesin başına eklediği gecikme (örnek)
    pub fn gecikme(&self) -> u16 {
        let mut n = 0i32;
        unsafe { opus::opus_encoder_ctl!(self.st, opus::OPUS_GET_LOOKAHEAD_REQUEST, &mut n) };
        n as u16
    }

    /// Sabit bit hızı: her paket aynı boyutta olur. Değişken bit hızında paket boyutu konuşmaya göre değişir
    /// ve yalnızca boyutlara bakılarak ne zaman (hatta kabaca ne) konuşulduğu tahmin edilebilir. (Ghost modu)
    pub fn set_cbr(&mut self) {
        unsafe {
            opus::opus_encoder_ctl!(self.st, opus::OPUS_SET_VBR_REQUEST, 0);
        }
    }

    /// `pcm` kanal başına tam olarak FRAME örnek olmalı, [-1, 1] aralığında.
    /// Paket `out`tan büyük olmaz (gerekirse kalitesi düşürülür).
    pub fn encode(&mut self, pcm: &[f32], out: &mut [u8]) -> Result<usize, String> {
        assert_eq!(pcm.len(), FRAME * self.ch);
        if !sessiz(pcm) {
            self.sessiz = 0;
        } else if self.sessiz < DINLEN {
            self.sessiz += 1;
        } else if let Some(o) = out.get_mut(..self.son.len()) {
            o.copy_from_slice(&self.son);
            return Ok(o.len());
        }
        let n = unsafe {
            opus::opus_encode_float(
                self.st,
                pcm.as_ptr(),
                FRAME as i32,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        if n < 0 {
            return Err(format!("Opus kodlama hatası {n}"));
        }
        self.son.clear();
        self.son.extend_from_slice(&out[..n as usize]);
        Ok(n as usize)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { opus::opus_encoder_destroy(self.st) }
    }
}

/// Kayıptan sonra eski çözücünün de çalıştırılıp karşılaştırıldığı kare sayısı
const DENETIM: usize = 3;

/// Opus, sesi öncekine bakarak çözer. Araya hiç gelmeyen bir kare girince bu öngörü tutmaz ve ses bir anda
/// birkaç katına fırlayabilir (kısa bir patlama). Bu yüzden konuşmada kayıptan sonra sıfırlanmış bir çözücüyle
/// devam edilir; eskisi birkaç kare daha denetçi olarak çalışır. İkisi de yüksekse ses gerçekten yüksektir;
/// yalnızca biri fırladıysa kısık olanın düzeyine indirilir. (Ölçüldü: patlama bitiyor, ses de aslına daha yakın oluyor.)
/// Yayının müziğinde (stereo) patlama olmuyor, sıfırlamak ise sesi bozuyor: orada eskisi gibi sürer.
pub struct Decoder {
    st: *mut opus::OpusDecoder,
    /// Kayıptan sonra yer değiştirilecek ikinci çözücü (stereoda yok: null)
    yedek: *mut opus::OpusDecoder,
    ch: usize,
    /// Kayıp olduysa sıradaki karenin en yüksek tepesi (bkz. `Concealer::sinir`)
    kayip: Option<f32>,
    /// Kalan denetim karesi
    denetim: usize,
    /// Son karenin sonundaki kısma çarpanı
    kazanc: f32,
    /// Son paket sessizlik olarak çözüldüyse kendisi (yoksa boş)
    sessiz: Vec<u8>,
}

unsafe impl Send for Decoder {}

impl Decoder {
    pub fn new() -> Result<Self, String> {
        Self::create(1)
    }

    /// Stereo çıkış (sol, sağ, sol, sağ…). Mono paketler iki kanala da aynen yazılır.
    pub fn new_stereo() -> Result<Self, String> {
        Self::create(2)
    }

    fn create(ch: usize) -> Result<Self, String> {
        let mut err = 0i32;
        let st = unsafe { opus::opus_decoder_create(SAMPLE_RATE as i32, ch as i32, &mut err) };
        if st.is_null() || err != opus::OPUS_OK {
            return Err(format!("Opus çözücü oluşturulamadı (hata {err})"));
        }
        // Açılamazsa (null) yalnızca kayıptan sonraki toparlanma olmaz.
        let yedek = if ch == 1 { unsafe { opus::opus_decoder_create(SAMPLE_RATE as i32, 1, &mut err) } } else { std::ptr::null_mut() };
        Ok(Decoder { st, yedek, ch, kayip: None, denetim: 0, kazanc: 1.0, sessiz: Vec::new() })
    }

    /// Sıradaki paketten önce en az bir kare hiç gelmedi. `sinir`: o paketin sesinin en yüksek tepesi
    /// (`Concealer::sinir`).
    pub fn kayip(&mut self, sinir: f32) {
        self.kayip = Some(sinir);
    }

    /// Normal çözme. `out` kanal başına en az FRAME örnek olmalı. Kanal başına çözülen örneği döner.
    /// Kayıp kareler için bu çözücüyü ÇAĞIRMAYIN (bkz. plc.rs): sadece gelen paketleri verin,
    /// kayıptan sonraki ilk paketten önce `kayip` çağırın.
    pub fn decode(&mut self, packet: &[u8], out: &mut [f32]) -> usize {
        // Dinlenen kodlayıcının yinelediği sessizlik: kodlayıcı gibi çözücü de olduğu yerde bekler.
        if self.kayip.is_none() && !self.sessiz.is_empty() && self.sessiz == packet {
            out[..FRAME * self.ch].fill(0.0);
            return FRAME;
        }
        let n = self.denetimli(packet, out);
        self.sessiz.clear();
        if out[..n * self.ch].iter().all(|x| x.abs() < 1e-4) {
            self.sessiz.extend_from_slice(packet);
        }
        n
    }

    fn denetimli(&mut self, packet: &[u8], out: &mut [f32]) -> usize {
        let ilk = self.kayip.take().filter(|_| !self.yedek.is_null());
        if ilk.is_some() {
            std::mem::swap(&mut self.st, &mut self.yedek);
            unsafe { opus_decoder_ctl!(self.st, opus::OPUS_RESET_STATE) };
            self.denetim = DENETIM;
        }
        let n = self.coz(self.st, packet, out);
        if self.denetim == 0 && self.kazanc == 1.0 {
            return n;
        }
        let mut hedef = 1.0;
        if self.denetim > 0 {
            self.denetim -= 1;
            let mut eski = [0f32; FRAME];
            self.coz(self.yedek, packet, &mut eski);
            let tepe = |s: &[f32]| s.iter().fold(0f32, |m, x| m.max(x.abs()));
            let (t, sinir) = (tepe(&out[..FRAME]), (tepe(&eski) + 0.01).min(ilk.unwrap_or(f32::INFINITY)));
            if t > sinir {
                hedef = sinir / t;
            }
        }
        // Kısma 5 ms'de değişir; kayıptan sonraki ilk karede zaten gizlenen sesten yumuşak geçilir.
        let bas = if ilk.is_some() { hedef } else { self.kazanc };
        for (i, x) in out[..FRAME].iter_mut().enumerate() {
            *x *= bas + (hedef - bas) * (i as f32 / 240.0).min(1.0);
        }
        self.kazanc = hedef;
        n
    }

    fn coz(&self, st: *mut opus::OpusDecoder, packet: &[u8], out: &mut [f32]) -> usize {
        assert!(out.len() >= FRAME * self.ch);
        let n = unsafe {
            opus::opus_decode_float(
                st,
                packet.as_ptr(),
                packet.len() as i32,
                out.as_mut_ptr(),
                FRAME as i32,
                0,
            )
        };
        if n < 0 {
            out[..FRAME * self.ch].fill(0.0);
            FRAME
        } else {
            n as usize
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe {
            opus::opus_decoder_destroy(self.st);
            if !self.yedek.is_null() {
                opus::opus_decoder_destroy(self.yedek);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Konuşmaya benzer sinyal: perdesi değişen harmonikli ses + hafif gürültü.
    fn voice(n: usize, mut seed: u32) -> Vec<f32> {
        let mut ph = 0f32;
        (0..n)
            .map(|i| {
                let t = i as f32 / 48000.0;
                let f0 = 140.0 + 40.0 * (2.0 * std::f32::consts::PI * 0.7 * t).sin();
                ph += 2.0 * std::f32::consts::PI * f0 / 48000.0;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                let env = 0.5 + 0.5 * (2.0 * std::f32::consts::PI * 2.0 * t).sin().abs();
                env * (0.25 * ph.sin() + 0.12 * (2.0 * ph).sin() + 0.06 * (3.0 * ph).sin()) + 0.005 * noise
            })
            .collect()
    }

    fn max_jump(s: &[f32]) -> f32 {
        s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
    }

    /// Kayıplı akış: kayıp karede Opus'a hiçbir şey verilmez, PLC doldurur.
    fn run(seed: u32, loss: impl Fn(usize) -> bool) -> (Vec<f32>, Vec<f32>) {
        let src = voice(48000 * 4, seed);
        let mut enc = Encoder::new(40).unwrap();
        let mut dec = Decoder::new().unwrap();
        let mut plc = crate::plc::Concealer::new();
        let mut buf = [0u8; 1500];
        let mut out = Vec::new();
        let mut f = [0f32; FRAME];
        for (i, fr) in src.chunks_exact(FRAME).enumerate() {
            let n = enc.encode(fr, &mut buf).unwrap();
            if loss(i) {
                plc.conceal(&mut f);
                dec.kayip(plc.sinir());
            } else {
                assert_eq!(dec.decode(&buf[..n], &mut f), FRAME);
                plc.good(&mut f);
            }
            out.extend_from_slice(&f);
        }
        (src, out)
    }

    #[test]
    fn kayipsiz_temiz() {
        let (src, out) = run(1, |_| false);
        let peak = out.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!(peak < 0.6, "tepe {peak}");
        assert!(max_jump(&out) < max_jump(&src) * 2.5 + 0.02);
    }

    /// Yayın sesi: sol ve sağ birbirine karışmamalı; eski sürümün mono çözücüsü ikisini birden duymalı,
    /// eski sürümün mono paketi de yeni sürümde iki kulakta duyulmalı.
    #[test]
    fn stereo_yayin_sesi() {
        let guc = |x: &[f32], hz: f32| {
            let (mut s, mut c) = (0f32, 0f32);
            for (i, v) in x.iter().enumerate() {
                let (a, b) = (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin_cos();
                s += v * a;
                c += v * b;
            }
            (s * s + c * c).sqrt() * 2.0 / x.len() as f32
        };
        let ses = |i: usize, hz: f32| 0.3 * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
        let mut en = Encoder::new_music(128).unwrap();
        let mut mono_en = Encoder::new(40).unwrap();
        let (mut st, mut mono, mut st2) = (Decoder::new_stereo().unwrap(), Decoder::new().unwrap(), Decoder::new_stereo().unwrap());
        let mut buf = [0u8; 580];
        let (mut l, mut r, mut m, mut m2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for k in 0..100 {
            let at = k * FRAME;
            let x: Vec<f32> = (at..at + FRAME).flat_map(|i| [ses(i, 440.0), ses(i, 1000.0)]).collect();
            let n = en.encode(&x, &mut buf).unwrap();
            let mut o = [0f32; FRAME * 2];
            assert_eq!(st.decode(&buf[..n], &mut o), FRAME);
            l.extend(o.iter().step_by(2));
            r.extend(o.iter().skip(1).step_by(2));
            assert_eq!(mono.decode(&buf[..n], &mut o[..FRAME]), FRAME);
            m.extend_from_slice(&o[..FRAME]);
            let y: Vec<f32> = (at..at + FRAME).map(|i| ses(i, 440.0)).collect();
            let n = mono_en.encode(&y, &mut buf).unwrap();
            st2.decode(&buf[..n], &mut o);
            assert!(o.chunks(2).all(|c| c[0] == c[1]));
            m2.extend(o.iter().step_by(2));
        }
        let (l, r, m, m2) = (&l[9600..], &r[9600..], &m[9600..], &m2[9600..]);
        println!("sol {:.3}/{:.3} sağ {:.3}/{:.3} mono {:.3}/{:.3} eski {:.3}", guc(l, 440.0), guc(l, 1000.0), guc(r, 440.0), guc(r, 1000.0), guc(m, 440.0), guc(m, 1000.0), guc(m2, 440.0));
        assert!(guc(l, 440.0) > 0.28 && guc(l, 1000.0) < 0.01);
        assert!(guc(r, 1000.0) > 0.28 && guc(r, 440.0) < 0.01);
        assert!(guc(m, 440.0) > 0.12 && guc(m, 1000.0) > 0.12);
        assert!(guc(m2, 440.0) > 0.25);
    }

    /// Susulunca kodlayıcı dinlenir: paketler aynı kalır, iki taraf da sessizdir; konuşma dönünce ses yine aslı gibidir.
    /// Her paketi çözen eski sürümler de aynısını duymalı.
    #[test]
    fn sessizlikte_dinlenir() {
        let konus = voice(48_000, 3);
        let mut ses = konus.clone();
        ses.extend(vec![0.0; 48_000 * 3]);
        ses.extend(&konus);
        for sabit in [false, true] {
            let (mut en, mut yeni, mut eski) = (Encoder::new(40).unwrap(), Decoder::new().unwrap(), Decoder::new().unwrap());
            let (mut hep_en, mut hep) = (Encoder::new(40).unwrap(), Decoder::new().unwrap()); // hiç dinlenmeyen
            if sabit {
                en.set_cbr();
                hep_en.set_cbr();
            }
            let (mut buf, mut o) = ([0u8; 1500], [0f32; FRAME]);
            let (mut a, mut b, mut c, mut paketler) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for x in ses.chunks_exact(FRAME) {
                let n = en.encode(x, &mut buf).unwrap();
                paketler.push(buf[..n].to_vec());
                yeni.decode(&buf[..n], &mut o);
                a.extend_from_slice(&o);
                eski.sessiz.clear(); // yineleneni tanımayan sürüm
                eski.decode(&buf[..n], &mut o);
                b.extend_from_slice(&o);
                hep_en.sessiz = 0;
                let n = hep_en.encode(x, &mut buf).unwrap();
                hep.decode(&buf[..n], &mut o);
                c.extend_from_slice(&o);
            }
            assert!(paketler[61..200].iter().all(|p| *p == paketler[60]), "kodlayıcı dinlenmiyor");
            assert!(!sabit || paketler.iter().all(|p| p.len() == paketler[60].len()), "Ghost'ta boyut sabit kalmalı");
            let tepe = |s: &[f32]| s.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(tepe(&a[62 * FRAME..200 * FRAME]) == 0.0 && tepe(&b[62 * FRAME..200 * FRAME]) < 1e-4);
            // Opus 6,5 ms geciktirir
            let snr = |s: &[f32], i: usize| {
                let (mut h, mut g) = (0.0, 0.0);
                for (x, y) in konus[..47_000].iter().zip(&s[i + 312..]) {
                    h += (x - y) * (x - y);
                    g += x * x;
                }
                10.0 * (g / h).log10()
            };
            let [son, son_eski, son_hep] = [&a, &b, &c].map(|s| snr(s, 200 * FRAME));
            println!("sabit {sabit}: sessizlikten sonra konuşma SNR {son:.1} dB, eski sürümde {son_eski:.1} dB, hiç dinlenmese {son_hep:.1} dB");
            assert!(son.min(son_eski) > son_hep - 1.0 && max_jump(&a[198 * FRAME..]) < max_jump(&konus) * 1.5);
        }
    }

    #[test]
    fn plc_patlama_yok() {
        // %15 kayıp + ara ara 3'lü ardışık kayıp. Patlama, sesteki duyulmayacak kadar küçük farklarla bile bir
        // görünüp bir kaybolur: bu yüzden farklı gürültülerle ve farklı yerlerdeki kayıplarla sınanır.
        for seed in 1..=40 {
            let (src, out) = run(seed, |i| i % 7 == 3 + seed as usize % 4 || (i % 50 >= 20 && i % 50 < 23));
            let peak = out.iter().fold(0f32, |m, x| m.max(x.abs()));
            let src_jump = max_jump(&src);
            let out_jump = max_jump(&out);
            assert!(peak < 0.6, "{seed}: tepe {peak} (kırpılma/patlama)");
            assert!(out_jump < src_jump * 2.5 + 0.02, "{seed}: sıçrama {out_jump} > kaynak {src_jump}");
        }
    }

    #[test]
    fn mikrofon_kaydi_kayipli() {
        // MOKOKO_TEST_KAYIT=mikrofon.f32 verilirse gerçek kayıtla da sına.
        let Ok(p) = std::env::var("MOKOKO_TEST_KAYIT") else { return };
        let b = std::fs::read(p).unwrap();
        let src: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let in_peak = src.iter().fold(0f32, |m, x| m.max(x.abs()));
        let mut enc = Encoder::new(40).unwrap();
        let mut dec = Decoder::new().unwrap();
        let mut plc = crate::plc::Concealer::new();
        let mut buf = [0u8; 1500];
        let mut f = [0f32; FRAME];
        let mut peak = 0f32;
        for (i, fr) in src.chunks_exact(FRAME).enumerate() {
            let n = enc.encode(fr, &mut buf).unwrap();
            if i % 7 == 3 { plc.conceal(&mut f); dec.kayip(plc.sinir()) } else { dec.decode(&buf[..n], &mut f); plc.good(&mut f) }
            peak = peak.max(f.iter().fold(0f32, |m, x| m.max(x.abs())));
        }
        assert!(peak < in_peak * 2.0 + 0.02, "çıkış tepe {peak}, giriş tepe {in_peak}");
    }

    #[test]
    fn resampler_ratio() {
        let mut r = crate::resample::Resampler::new(44_100, 48_000);
        let mut out = Vec::new();
        for _ in 0..100 {
            r.process(&vec![0.1; 441], &mut out);
        }
        assert!((out.len() as i64 - 48_000).abs() < 10, "{}", out.len());
        assert!(out[1000..].iter().all(|x| (x - 0.1).abs() < 1e-4));
    }

    #[test]
    fn jitter_yedekten_kurtarma() {
        use crate::jitter::{Frame, JitterBuffer};
        let mut j = JitterBuffer::new(60);
        // 0,1,2 gelir; 3 kaybolur ama 4 içinde yedeği var; 5 kaybolur, 6 hiç gelmez (yedek yok)
        for s in [0u32, 2, 1] {
            j.insert(s, vec![s as u8], s as f64 * 20.0);
        }
        let mut now = 40.0;
        let mut kinds = |j: &mut JitterBuffer| {
            now += 20.0;
            match j.pop(now, 0.0) {
                Frame::Packet { data, eksik, .. } => format!("{}{}", if eksik { "K" } else { "P" }, data[0]),
                Frame::Lost(ms) => format!("L{ms}"),
                Frame::Silence => "S".into(),
            }
        };
        assert_eq!(kinds(&mut j), "P0");
        j.insert(4, vec![4], 80.0);
        j.insert_redundant(3, vec![3], 80.0);
        let rest: Vec<String> = (0..6).map(|_| kinds(&mut j)).collect();
        // Gelmeyen paket 10'ar ms tahminle beklenir
        assert_eq!(rest, ["P1", "P2", "P3", "P4", "L10", "L10"]);
        assert_eq!(j.recovered, 1);
        assert_eq!(j.concealed(), 1);
        // 7 ve 8 geldi, 5-6 yok: kaybın kalan 20 ms'si de gizlenir, sonra 7 çalınır (gecikme artmaz)
        j.insert(7, vec![7], 150.0);
        j.insert(8, vec![8], 150.0);
        let rest: Vec<String> = (0..3).map(|_| kinds(&mut j)).collect();
        assert_eq!(rest, ["L20", "K7", "P8"]);
        // 9 gecikti (tahminle beklendi) ama sonunda geldi: çözücü hiçbir kareyi kaçırmadı
        assert_eq!(kinds(&mut j), "L10");
        j.insert(9, vec![9], 260.0);
        assert_eq!(kinds(&mut j), "P9");
    }
}
