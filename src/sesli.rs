//! Sesli mesaj: kayıt, dosya biçimi (Ogg/Opus) ve çalma.
//!
//! Kayıt, görüşmedeki sesin geçtiği yoldan gelir (gürültü bastırma, ses efekti): karşıdakiler görüşmede hangi sesi
//! duyuyorsa mesajda da o vardır. Dosya, her programın çalabildiği sıradan bir .ogg'dur. Çalma da görüşmenin hoparlör
//! yolundan geçer; mesaj hoparlörden çalınsa bile yankı engelleme onu karşıya geri yollamaz.

use crate::codec::{Decoder, Encoder, FRAME, SAMPLE_RATE};
use crate::keyring::random_bytes;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const EN_UZUN: Duration = Duration::from_secs(300);
/// Bundan kısası yanlışlıkla basılmıştır
pub const EN_KISA_MS: u32 = 700;
const KBPS: i32 = 24;
const KARE_MS: u32 = 20;
/// Sona, düğmeye basma sesi karışır: atılan kare sayısı
const SON_KIRP: usize = 5;
/// Ses düzeyi çizgisindeki çubuk sayısı; her biri 0–31 (`0`–`v`)
const CUBUK: usize = 48;
const HANE: &[u8; 32] = b"0123456789abcdefghijklmnopqrstuv";

// ── Kayıt ──────────────────────────────────────────────────────────────────

/// Biten kayıt
pub struct Sesli {
    pub ogg: Vec<u8>,
    /// Süresi (ms)
    pub sure: u32,
    pub dalga: String,
}

pub struct Kaydedici {
    enc: Encoder,
    paketler: Vec<Vec<u8>>,
    /// Kare başına ses düzeyi
    duzey: Vec<f32>,
}

impl Kaydedici {
    pub fn new() -> Result<Kaydedici, String> {
        Ok(Kaydedici { enc: Encoder::new(KBPS)?, paketler: Vec::new(), duzey: Vec::new() })
    }

    /// 20 ms'lik kareyi ekler; yer dolduysa bir şey yapmaz.
    pub fn ekle(&mut self, kare: &[f32]) {
        if self.dolu() {
            return;
        }
        let mut x: [f32; FRAME] = kare.try_into().expect("kare boyu");
        if self.paketler.is_empty() {
            x.iter_mut().enumerate().for_each(|(i, v)| *v *= i as f32 / FRAME as f32); // tık sesiyle başlamasın
        }
        let mut b = [0u8; 1275];
        if let Ok(n) = self.enc.encode(&x, &mut b) {
            self.paketler.push(b[..n].to_vec());
            self.duzey.push((x.iter().map(|v| v * v).sum::<f32>() / FRAME as f32).sqrt());
        }
    }

    pub fn dolu(&self) -> bool {
        self.ms() as u128 >= EN_UZUN.as_millis()
    }

    pub fn ms(&self) -> u32 {
        self.paketler.len() as u32 * KARE_MS
    }

    /// Son karenin ses düzeyi (RMS, 0–1)
    pub fn seviye(&self) -> f32 {
        self.duzey.last().copied().unwrap_or(0.0)
    }

    /// Çok kısaysa `None`.
    pub fn bitir(mut self) -> Option<Sesli> {
        if self.ms() < EN_KISA_MS {
            return None;
        }
        let n = self.paketler.len() - SON_KIRP;
        self.paketler.truncate(n);
        self.duzey.truncate(n);
        Some(Sesli { sure: self.ms(), dalga: dalga(&self.duzey), ogg: ogg_yaz(&self.paketler, self.enc.gecikme()) })
    }
}

/// Bir sesin tamamından mesaj yapar (48 kHz, tek kanal). Uzunsa sonu atılır.
pub fn kodla(pcm: &[f32]) -> Result<Sesli, String> {
    let mut k = Kaydedici::new()?;
    for c in pcm.chunks(FRAME) {
        let mut x = [0f32; FRAME];
        x[..c.len()].copy_from_slice(c);
        k.ekle(&x);
    }
    Ok(Sesli { sure: k.ms(), dalga: dalga(&k.duzey), ogg: ogg_yaz(&k.paketler, k.enc.gecikme()) })
}

fn dalga(duzey: &[f32]) -> String {
    let en = duzey.iter().fold(0.02f32, |m, v| m.max(*v));
    let n = duzey.len().max(1);
    (0..CUBUK)
        .map(|i| {
            let (a, b) = (i * n / CUBUK, ((i + 1) * n).div_ceil(CUBUK));
            let t = duzey.get(a..b).unwrap_or(&[]).iter().fold(0f32, |m, v| m.max(*v));
            HANE[((t / en).sqrt() * 31.0).round() as usize] as char
        })
        .collect()
}

/// Karşıdan gelen çizgi gerçekten çizgi mi?
pub fn dalga_gecerli(s: &str) -> bool {
    s.len() == CUBUK && s.bytes().all(|b| HANE.contains(&b))
}

// ── Ogg ────────────────────────────────────────────────────────────────────

/// Ogg sayfalarının sağlama toplamı (0x04c11db7, ters çevirmeden)
fn crc(b: &[u8]) -> u32 {
    const T: [u32; 256] = {
        let (mut t, mut i) = ([0u32; 256], 0);
        while i < 256 {
            let (mut r, mut k) = ((i as u32) << 24, 0);
            while k < 8 {
                r = if r >> 31 == 1 { (r << 1) ^ 0x04c1_1db7 } else { r << 1 };
                k += 1;
            }
            t[i] = r;
            i += 1;
        }
        t
    };
    b.iter().fold(0, |c, x| (c << 8) ^ T[((c >> 24) as u8 ^ x) as usize])
}

fn sayfa(o: &mut Vec<u8>, seri: [u8; 4], sira: u32, tur: u8, ornek: u64, paketler: &[Vec<u8>]) {
    let bas = o.len();
    o.extend(b"OggS\0");
    o.push(tur);
    o.extend(ornek.to_le_bytes());
    o.extend(seri);
    o.extend(sira.to_le_bytes());
    o.extend([0; 4]);
    let boylar: Vec<u8> = paketler.iter().flat_map(|p| std::iter::repeat_n(255, p.len() / 255).chain([(p.len() % 255) as u8])).collect();
    o.push(boylar.len() as u8);
    o.extend(boylar);
    paketler.iter().for_each(|p| o.extend(p));
    let c = crc(&o[bas..]);
    o[bas + 22..bas + 26].copy_from_slice(&c.to_le_bytes());
}

/// `atla`: kodlayıcının başa eklediği gecikme (örnek)
fn ogg_yaz(paketler: &[Vec<u8>], atla: u16) -> Vec<u8> {
    let seri = random_bytes::<4>();
    let mut kafa = b"OpusHead\x01\x01".to_vec();
    kafa.extend(atla.to_le_bytes());
    kafa.extend(SAMPLE_RATE.to_le_bytes());
    kafa.extend([0; 3]);
    let etiket = [&b"OpusTags"[..], &3u32.to_le_bytes(), b"GOS", &[0; 4]].concat();
    let mut o = Vec::new();
    sayfa(&mut o, seri, 0, 2, 0, &[kafa]);
    sayfa(&mut o, seri, 1, 0, 0, &[etiket]);
    let mut n = 0;
    let adet = paketler.len().div_ceil(50);
    for (i, p) in paketler.chunks(50).enumerate() {
        n += p.len() * FRAME;
        sayfa(&mut o, seri, 2 + i as u32, if i + 1 == adet { 4 } else { 0 }, n as u64, p);
    }
    o
}

/// Dosyadaki ses paketleri ve baştan atlanacak örnek sayısı
fn ogg_oku(b: &[u8]) -> Option<(usize, Vec<Vec<u8>>)> {
    let (mut p, mut paketler, mut yarim) = (0, Vec::new(), Vec::new());
    while let Some(h) = b.get(p..p + 27) {
        if &h[..4] != b"OggS" {
            return None;
        }
        let boylar = b.get(p + 27..p + 27 + h[26] as usize)?;
        p += 27 + boylar.len();
        for n in boylar {
            yarim.extend(b.get(p..p + *n as usize)?);
            p += *n as usize;
            if *n < 255 {
                paketler.push(std::mem::take(&mut yarim));
            }
        }
    }
    let kafa = paketler.first().filter(|k| k.len() >= 19 && k.starts_with(b"OpusHead"))?;
    let atla = u16::from_le_bytes([kafa[10], kafa[11]]) as usize;
    if paketler.len() < 3 {
        return None;
    }
    paketler.drain(..2);
    Some((atla, paketler))
}

// ── Çalma ──────────────────────────────────────────────────────────────────

/// Paketleri sırayla çözen okuyucu (48 kHz, tek kanal)
struct Okur {
    paketler: Vec<Vec<u8>>,
    atla: usize,
    sira: usize,
    dec: Decoder,
    kare: [f32; FRAME * 2],
    /// `kare`de okunmuş örnek
    oku: usize,
}

impl Okur {
    fn new(ogg: &[u8]) -> Option<Okur> {
        let (atla, paketler) = ogg_oku(ogg)?;
        let mut o = Okur { paketler, atla, sira: 0, dec: Decoder::new().ok()?, kare: [0.0; FRAME * 2], oku: FRAME };
        o.git(0);
        Some(o)
    }

    fn toplam(&self) -> usize {
        (self.paketler.len() * FRAME).saturating_sub(self.atla)
    }

    /// `ornek`e gider. Çözücü öncekilere bakarak çalışır: 80 ms geriden başlanır.
    fn git(&mut self, ornek: usize) {
        let hedef = ornek.min(self.toplam()) + self.atla;
        let k = hedef / FRAME;
        self.sira = k.saturating_sub(4);
        self.oku = FRAME;
        while self.sira <= k && self.sonraki() {}
        self.oku = if self.sira > k { hedef % FRAME } else { FRAME };
    }

    fn sonraki(&mut self) -> bool {
        let Some(p) = self.paketler.get(self.sira) else { return false };
        self.dec.decode(p, &mut self.kare);
        self.sira += 1;
        self.oku = 0;
        true
    }

    /// `x`i doldurur; bittiyse kalanı sessizliktir. Dönen: okunan örnek
    fn al(&mut self, x: &mut [f32]) -> usize {
        let mut n = 0;
        while n < x.len() {
            if self.oku == FRAME && !self.sonraki() {
                x[n..].fill(0.0);
                break;
            }
            let k = (FRAME - self.oku).min(x.len() - n);
            x[n..n + k].copy_from_slice(&self.kare[self.oku..self.oku + k]);
            self.oku += k;
            n += k;
        }
        n
    }
}

/// Sesin perdesini değiştirmeden hızlandırır (WSOLA): ses 20 ms'lik parçalara bölünür, aradakiler atlanır; her parça bir
/// öncekinin devamına en çok benzeyen yerden alınıp yumuşak geçişle eklenir.
struct Hizli {
    okur: Okur,
    hiz: f32,
    /// Okunmuş ama henüz atılmamış ses
    g: Vec<f32>,
    /// `g[0]`ın baştan sırası
    bas: usize,
    /// Sıradaki parçanın olması gereken yer
    yer: f64,
    /// Son parçanın kaldığı yer (`g` içinde); yoksa düz okunur
    son: Option<usize>,
}

const PARCA: usize = FRAME;
const ARA: usize = 480;

impl Hizli {
    fn new(okur: Okur, hiz: f32, ornek: usize) -> Hizli {
        let mut h = Hizli { okur, hiz, g: Vec::new(), bas: 0, yer: 0.0, son: None };
        h.git(ornek);
        h
    }

    fn git(&mut self, ornek: usize) {
        let ornek = ornek.min(self.okur.toplam());
        self.okur.git(ornek);
        (self.bas, self.yer, self.son) = (ornek, ornek as f64, None);
        self.g.clear();
    }

    fn konum(&self) -> usize {
        (self.yer as usize).min(self.okur.toplam())
    }

    fn bitti(&self) -> bool {
        self.yer as usize >= self.okur.toplam()
    }

    fn set_hiz(&mut self, hiz: f32) {
        if hiz != self.hiz {
            let k = self.konum();
            self.hiz = hiz;
            self.git(k);
        }
    }

    /// Sıradaki 20 ms
    fn al(&mut self, x: &mut [f32; PARCA]) {
        if self.hiz == 1.0 {
            self.okur.al(x);
            self.yer += PARCA as f64;
            return;
        }
        let gerek = self.yer as usize - self.bas + ARA + PARCA * 2;
        if self.g.len() < gerek {
            let n = self.g.len();
            self.g.resize(gerek, 0.0);
            self.okur.al(&mut self.g[n..]);
        }
        let hedef = self.yer as usize - self.bas;
        let yer = match self.son {
            None => hedef,
            Some(s) => {
                let dogal = &self.g[s..s + ARA];
                let puan = |k: usize| {
                    let c = &self.g[k..k + ARA];
                    let (mut b, mut e) = (0f32, 1e-6f32);
                    for i in (0..ARA).step_by(3) {
                        b += dogal[i] * c[i];
                        e += c[i] * c[i];
                    }
                    b / e.sqrt()
                };
                let en_iyi = |aday: &mut dyn Iterator<Item = usize>| aday.map(|k| (k, puan(k))).fold((hedef, f32::MIN), |m, a| if a.1 > m.1 { a } else { m }).0;
                let k = en_iyi(&mut (hedef.saturating_sub(ARA)..=hedef + ARA).step_by(8));
                en_iyi(&mut (k.saturating_sub(8)..=(k + 8).min(hedef + ARA)))
            }
        };
        x.copy_from_slice(&self.g[yer..yer + PARCA]);
        if let Some(s) = self.son {
            for (i, v) in x[..ARA].iter_mut().enumerate() {
                let w = (i as f32 + 0.5) / ARA as f32;
                *v = self.g[s + i] * (1.0 - w) + *v * w;
            }
        }
        self.son = Some(yer + PARCA);
        self.yer += PARCA as f64 * self.hiz as f64;
        // Bir daha bakılmayacak ses atılır
        let at = (yer + PARCA).min((self.yer as usize - self.bas).saturating_sub(ARA)).min(self.g.len());
        self.g.drain(..at);
        self.bas += at;
        self.son = Some(yer + PARCA - at);
    }
}

struct Calan {
    id: String,
    ses: Hizli,
    kare: [f32; PARCA],
    /// `kare`de verilmiş örnek
    verildi: usize,
    caliyor: bool,
    /// Duraklarken ve sürerken 5 ms'de kısılıp açılır
    kazanc: f32,
}

static CALAN: Mutex<Option<Calan>> = Mutex::new(None);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CalarDurum {
    pub id: String,
    pub ms: u32,
    pub sure: u32,
    pub caliyor: bool,
    pub hiz: f32,
}

const fn ms(ornek: usize) -> u32 {
    (ornek / (SAMPLE_RATE as usize / 1000)) as u32
}
fn ornek(ms: u32) -> usize {
    ms as usize * (SAMPLE_RATE as usize / 1000)
}

/// `id`li sesi `bas`tan (ms) çalar; çalan başka ses varsa susar. Görüşme yoksa kendi hoparlör akışını açar (`cihaz`:
/// seçili çıkış).
pub fn cal(id: &str, ogg: &[u8], bas: u32, hiz: f32, cihaz: Option<String>) -> Result<(), String> {
    let okur = Okur::new(ogg).ok_or("Ses açılamadı: dosya bozuk.")?;
    let ses = Hizli::new(okur, hiz.clamp(0.5, 2.0), ornek(bas));
    *CALAN.lock().unwrap() = Some(Calan { id: id.into(), ses, kare: [0.0; PARCA], verildi: PARCA, caliyor: true, kazanc: 0.0 });
    hoparlor(cihaz);
    Ok(())
}

/// Çalan sesi duraklatır ya da sürdürür.
pub fn duraklat(dur: bool, cihaz: Option<String>) {
    if let Some(c) = CALAN.lock().unwrap().as_mut() {
        c.caliyor = !dur;
    }
    if !dur {
        hoparlor(cihaz);
    }
}

pub fn atla(yeni: u32) {
    if let Some(c) = CALAN.lock().unwrap().as_mut() {
        c.ses.git(ornek(yeni));
        (c.verildi, c.kazanc) = (PARCA, 0.0);
    }
}

pub fn hiz(h: f32) {
    if let Some(c) = CALAN.lock().unwrap().as_mut() {
        c.ses.set_hiz(h.clamp(0.5, 2.0));
    }
}

/// Susturur. `id` verilirse yalnızca o çalıyorsa.
pub fn sus(id: Option<&str>) {
    CALAN.lock().unwrap().take_if(|c| id.is_none_or(|i| c.id == i));
}

/// `None`: bitti ya da hiç çalmadı
pub fn durum() -> Option<CalarDurum> {
    CALAN.lock().unwrap().as_ref().map(|c| CalarDurum {
        id: c.id.clone(),
        ms: ms(c.ses.konum()),
        sure: ms(c.ses.okur.toplam()),
        caliyor: c.caliyor,
        hiz: c.ses.hiz,
    })
}

pub fn caliyor() -> bool {
    CALAN.lock().unwrap().as_ref().is_some_and(|c| c.caliyor || c.kazanc > 0.0)
}

/// Çalan sesi hoparlör karışımına ekler (48 kHz; iki kulağa da). Dönen: çalan var mı?
pub(crate) fn karistir(sol: &mut [f32], sag: &mut [f32], gain: f32) -> bool {
    let Ok(mut g) = CALAN.try_lock() else { return true }; // ses iş parçacığı beklemesin
    let Some(c) = g.as_mut() else { return false };
    let mut bitti = false;
    for (l, r) in sol.iter_mut().zip(sag) {
        c.kazanc = (c.kazanc + if c.caliyor { 1.0 } else { -1.0 } / 240.0).clamp(0.0, 1.0);
        if c.kazanc == 0.0 {
            return false; // durakladı
        }
        if c.verildi == PARCA {
            if c.ses.bitti() {
                bitti = true;
                break;
            }
            c.ses.al(&mut c.kare);
            c.verildi = 0;
        }
        let v = c.kare[c.verildi] * c.kazanc * gain;
        c.verildi += 1;
        *l += v;
        *r += v;
    }
    if bitti {
        *g = None;
    }
    !bitti
}

/// Görüşme yokken çalan sesin hoparlör akışı
fn hoparlor(cihaz: Option<String>) {
    use ringbuf::traits::{Observer, Producer, Split};
    static ACIK: Mutex<bool> = Mutex::new(false);
    if crate::cue::engine_active() {
        crate::cue::uyandir();
        return;
    }
    if std::mem::replace(&mut *ACIK.lock().unwrap(), true) {
        return; // akış zaten açık, yeni sesi o çalar
    }
    let is = move || {
        let zil = Arc::<crate::audio::Zil>::default();
        let (mut prod, cons) = ringbuf::HeapRb::<f32>::new(192_000).split();
        let cikis = crate::audio::uc(crate::audio::Cikis { ses: cons, dinleme: None, zil: zil.clone() });
        let ac = |ad: Option<&str>| crate::audio::israrla(|| crate::audio::start_output(ad, cikis.clone(), Default::default()));
        let akis = ac(cihaz.as_deref()).or_else(|e| if cihaz.is_some() { ac(None) } else { Err(e) });
        let (akis, hiz) = match akis.and_then(|(a, h, _)| a.play().map(|_| (a, h))) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("Sesli mesaj çalınamadı: {e}");
                *ACIK.lock().unwrap() = false;
                return sus(None);
            }
        };
        let mut rs = crate::resample::Resampler::new(SAMPLE_RATE, hiz);
        let (mut sol, mut sag, mut cikan) = ([0f32; PARCA / 2], [0f32; PARCA / 2], Vec::new());
        let dolu = hiz as usize * 60 / 1000 * 2;
        if cfg!(target_os = "android") {
            prod.push_slice(&vec![0.0; hiz as usize * 150 / 1000 * 2]); // yeni açılan akışın ilk anında ses takılır
        }
        // Duraklayınca akış birkaç saniye açık kalır: sürdürünce beklenmesin.
        let mut bos = 0;
        while bos < 300 && !crate::cue::engine_active() {
            if prod.occupied_len() >= dolu {
                zil.bekle(dolu / 2, || prod.occupied_len() <= dolu / 2);
                continue;
            }
            sol.fill(0.0);
            sag.fill(0.0);
            let var = karistir(&mut sol, &mut sag, 1.0);
            let bitti = CALAN.lock().unwrap().is_none();
            bos = if var { 0 } else { bos + if bitti { 10 } else { 1 } };
            cikan.clear();
            rs.process(&sol, &mut cikan);
            let cift: Vec<f32> = cikan.iter().flat_map(|v| [*v, *v]).collect();
            prod.push_slice(&cift);
        }
        let mut a = ACIK.lock().unwrap();
        drop(akis);
        *a = false;
        drop(a);
        // Kapanırken yeni bir ses istenmiş olabilir
        if caliyor() && !crate::cue::engine_active() {
            hoparlor(cihaz);
        }
    };
    if std::thread::Builder::new().name("gos-sesli".into()).spawn(is).is_err() {
        *ACIK.lock().unwrap() = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ton(hz: f32, sn: f32) -> Vec<f32> {
        (0..(sn * SAMPLE_RATE as f32) as usize).map(|i| 0.4 * (i as f32 * hz * std::f32::consts::TAU / SAMPLE_RATE as f32).sin()).collect()
    }

    /// Bir frekansın gücü (Goertzel)
    fn guc(x: &[f32], hz: f32) -> f32 {
        let k = 2.0 * (hz * std::f32::consts::TAU / SAMPLE_RATE as f32).cos();
        let (mut a, mut b) = (0f32, 0f32);
        for v in x {
            (a, b) = (v + k * a - b, a);
        }
        ((a * a + b * b - k * a * b).max(0.0)).sqrt() * 2.0 / x.len() as f32
    }

    fn hepsi(h: &mut Hizli) -> Vec<f32> {
        let mut o = Vec::new();
        while !h.bitti() {
            let mut x = [0f32; PARCA];
            h.al(&mut x);
            o.extend(x);
        }
        o
    }

    #[test]
    fn kayit_ve_dosya() {
        assert_eq!(crc(b"123456789"), 0x89A1_897F);
        let mut k = Kaydedici::new().unwrap();
        ton(440.0, 0.3).chunks(FRAME).for_each(|c| k.ekle(c));
        assert!(k.bitir().is_none(), "çok kısa");
        // Yarısı sessiz, yarısı ses: çizgi bunu gösterir
        let mut k = Kaydedici::new().unwrap();
        let pcm = [vec![0.0; 96_000], ton(440.0, 2.0)].concat();
        pcm.chunks(FRAME).for_each(|c| k.ekle(c));
        assert!(k.seviye() > 0.2);
        let s = k.bitir().unwrap();
        assert_eq!(s.sure, 3900);
        assert!(dalga_gecerli(&s.dalga) && !dalga_gecerli("0123") && !dalga_gecerli(&"~".repeat(CUBUK)));
        assert!(s.dalga.starts_with("0000000000") && s.dalga.ends_with("vvvvv"), "{}", s.dalga);
        assert!(s.ogg.len() < 15_000, "{}", s.ogg.len());
        if let Some(y) = std::env::var_os("GOS_OGG") {
            std::fs::write(y, &s.ogg).unwrap(); // başka bir programla denemek için
        }
        let mut h = Hizli::new(Okur::new(&s.ogg).unwrap(), 1.0, 0);
        assert_eq!(ms(h.okur.toplam()), 3893); // başındaki kodlayıcı gecikmesi (6,5 ms) sayılmaz
        let o = hepsi(&mut h);
        assert!(guc(&o[20_000..70_000], 440.0) < 0.01);
        assert!((guc(&o[110_000..170_000], 440.0) - 0.4).abs() < 0.05);
        // Ortadan başlamak, baştan çözmekle aynı sesi verir
        let mut h = Hizli::new(Okur::new(&s.ogg).unwrap(), 1.0, ornek(3000));
        assert_eq!(ms(h.konum()), 3000);
        let orta = hepsi(&mut h);
        let fark = orta[..20_000].iter().zip(&o[ornek(3000)..]).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(fark < 0.02, "{fark}");
        assert!(Okur::new(b"OggS").is_none() && Okur::new(&s.ogg[..300]).is_none() && Okur::new(&[]).is_none());
    }

    /// Hızlı çalınca süre kısalır, perde aynı kalır, ses kırılmaz.
    #[test]
    fn hizli_calma() {
        let s = kodla(&ton(220.0, 4.0)).unwrap();
        for hiz in [1.5f32, 2.0, 0.75] {
            let mut h = Hizli::new(Okur::new(&s.ogg).unwrap(), hiz, 0);
            let o = hepsi(&mut h);
            let sure = o.len() as f32 / SAMPLE_RATE as f32;
            assert!((sure - 4.0 / hiz).abs() < 0.08, "{hiz}: {sure}");
            let orta = &o[9_600..o.len() - 9_600];
            assert!((guc(orta, 220.0) - 0.4).abs() < 0.04, "{hiz}: {}", guc(orta, 220.0));
            let sicrama = orta.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
            assert!(sicrama < 0.03, "{hiz}: {sicrama}"); // 220 Hz'lik sesin kendi en dik yeri 0,0115
        }
    }

    /// Görüşme karışımı: duraklatma, ileri sarma, bitiş
    #[test]
    fn calar() {
        let s = kodla(&ton(440.0, 1.0)).unwrap();
        assert!(cal("x", b"bozuk", 0, 1.0, None).is_err());
        let _g = crate::cue::ActiveGuard::new(|| {});
        cal("a", &s.ogg, 0, 1.0, None).unwrap();
        let al = |n: usize| {
            let (mut l, mut r) = (vec![0f32; 480], vec![0f32; 480]);
            let mut son = false;
            for _ in 0..n {
                l.fill(0.0);
                r.fill(0.0);
                son = karistir(&mut l, &mut r, 1.0);
            }
            assert_eq!(l, r);
            (l.iter().fold(0f32, |m, v| m.max(v.abs())), son)
        };
        assert!(al(20).0 > 0.3);
        assert_eq!(durum().unwrap(), CalarDurum { id: "a".into(), ms: 200, sure: 993, caliyor: true, hiz: 1.0 });
        duraklat(true, None);
        assert_eq!(al(3), (0.0, false));
        assert!(!caliyor() && durum().is_some_and(|d| !d.caliyor && d.ms < 240));
        duraklat(false, None);
        atla(900);
        assert!(al(3).0 > 0.3);
        assert!(!al(20).1 && durum().is_none(), "bitince bırakılır");
        cal("b", &s.ogg, 0, 2.0, None).unwrap();
        sus(Some("a"));
        assert!(durum().is_some_and(|d| d.id == "b"));
        sus(Some("b"));
        assert!(durum().is_none());
    }
}
