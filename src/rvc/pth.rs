//! RVC `.pth` dosyalarını okur: PyTorch'un zip + pickle biçiminden **yalnızca sayıları** alır.
//!
//! Pickle biçimi dosyanın istediği işlevi çağırmasına izin verir; kötü niyetli bir "model" böyle kod çalıştırabilir.
//! Burada hiçbir işlev çağrılmaz: tanınan birkaç ad yalnızca birer işarettir, başka her ad dosyanın reddedilmesine
//! yol açar.

use crate::aimodel::zip;
use std::collections::HashMap;

const EN_COK_ISLEM: usize = 2_000_000;
const EN_BUYUK_PARCA: usize = 512 << 20;

pub struct Tensor {
    pub boyut: Vec<usize>,
    pub veri: Vec<f32>,
}

pub struct Pth {
    pub agirlik: HashMap<String, Tensor>,
    /// Örnekleme hızı (32000, 40000 ya da 48000)
    pub hiz: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tip {
    F16,
    Bf16,
    F32,
    F64,
    I64,
}

impl Tip {
    fn bayt(self) -> usize {
        match self {
            Tip::F16 | Tip::Bf16 => 2,
            Tip::F32 => 4,
            Tip::F64 | Tip::I64 => 8,
        }
    }
}

/// Pickle değeri. Kaplar `Okuyucu`daki dizilerde durur (iç içe yapı yığını taşıramaz).
#[derive(Clone, Copy, Debug)]
enum D {
    Bos,
    Sayi(i64),
    Metin(usize),
    Dizi(usize),
    Sozluk(usize),
    Tip(Tip),
    /// torch._utils._rebuild_tensor_v2
    TensorKur,
    /// torch._utils._rebuild_parameter
    ParametreKur,
    SiraliSozluk,
    Depo(usize),
    Tensor(usize),
}

struct Dilim {
    depo: usize,
    bas: usize,
    boyut: Vec<usize>,
    adim: Vec<usize>,
}

#[derive(Default)]
struct Okuyucu {
    metin: Vec<String>,
    dizi: Vec<Vec<D>>,
    sozluk: Vec<Vec<(D, D)>>,
    depo: Vec<(Tip, String)>,
    tensor: Vec<Dilim>,
}

const BOZUK: &str = "Dosya bozuk ya da tanınmayan bir biçimde";
const GUVENSIZ: &str = "Bu dosyada ses modeli dışında kod var; güvenlik için açılmadı";

struct Girdi<'a>(&'a [u8]);
impl<'a> Girdi<'a> {
    fn al(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err(BOZUK.into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<usize, String> {
        Ok(self.al(1)?[0] as usize)
    }
    fn u16(&mut self) -> Result<usize, String> {
        Ok(u16::from_le_bytes(self.al(2)?.try_into().unwrap()) as usize)
    }
    fn u32(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.al(4)?.try_into().unwrap()) as usize)
    }
    fn satir(&mut self) -> Result<&'a str, String> {
        let n = self.0.iter().take(256).position(|b| *b == b'\n').ok_or(BOZUK)?;
        let s = std::str::from_utf8(self.al(n)?).map_err(|_| BOZUK)?;
        self.al(1)?;
        Ok(s)
    }
}

impl Okuyucu {
    fn ad(modul: &str, ad: &str) -> Result<D, String> {
        Ok(match (modul, ad) {
            ("torch._utils", "_rebuild_tensor_v2") => D::TensorKur,
            ("torch._utils", "_rebuild_parameter") => D::ParametreKur,
            ("collections", "OrderedDict") => D::SiraliSozluk,
            ("torch", "HalfStorage") => D::Tip(Tip::F16),
            ("torch", "BFloat16Storage") => D::Tip(Tip::Bf16),
            ("torch", "FloatStorage") => D::Tip(Tip::F32),
            ("torch", "DoubleStorage") => D::Tip(Tip::F64),
            ("torch", "LongStorage") => D::Tip(Tip::I64),
            _ => return Err(GUVENSIZ.into()),
        })
    }

    fn dizi_yap(&mut self, v: Vec<D>) -> D {
        self.dizi.push(v);
        D::Dizi(self.dizi.len() - 1)
    }
    fn metin_yap(&mut self, b: &[u8]) -> D {
        self.metin.push(String::from_utf8_lossy(b).into_owned());
        D::Metin(self.metin.len() - 1)
    }
    fn metni(&self, d: D) -> Option<&str> {
        match d {
            D::Metin(i) => Some(&self.metin[i]),
            _ => None,
        }
    }
    fn sayilar(&self, d: D) -> Option<Vec<usize>> {
        let D::Dizi(i) = d else { return None };
        self.dizi[i].iter().map(|d| if let D::Sayi(n) = d { usize::try_from(*n).ok() } else { None }).collect()
    }

    fn cagir(&mut self, f: D, arg: D) -> Option<D> {
        let D::Dizi(a) = arg else { return None };
        let a = &self.dizi[a];
        match f {
            D::SiraliSozluk if a.is_empty() => {
                self.sozluk.push(vec![]);
                Some(D::Sozluk(self.sozluk.len() - 1))
            }
            D::ParametreKur => a.first().copied().filter(|d| matches!(d, D::Tensor(_))),
            D::TensorKur => {
                let (Some(D::Depo(depo)), Some(D::Sayi(bas))) = (a.first(), a.get(1)) else { return None };
                let (boyut, adim) = (self.sayilar(*a.get(2)?)?, self.sayilar(*a.get(3)?)?);
                if boyut.len() != adim.len() || boyut.len() > 8 {
                    return None;
                }
                self.tensor.push(Dilim { depo: *depo, bas: usize::try_from(*bas).ok()?, boyut, adim });
                Some(D::Tensor(self.tensor.len() - 1))
            }
            _ => None,
        }
    }

    fn oku(&mut self, b: &[u8]) -> Result<D, String> {
        let mut g = Girdi(b);
        let mut y: Vec<D> = Vec::new();
        let mut isaret: Vec<usize> = Vec::new();
        let mut hafiza: HashMap<usize, D> = HashMap::new();
        let bozuk = || BOZUK.to_string();
        for _ in 0..EN_COK_ISLEM {
            match g.al(1)?[0] {
                0x80 => drop(g.al(1)?),
                0x95 => drop(g.al(8)?),
                b'.' => return y.pop().ok_or_else(bozuk),
                b'(' => isaret.push(y.len()),
                b'}' => {
                    self.sozluk.push(vec![]);
                    y.push(D::Sozluk(self.sozluk.len() - 1));
                }
                b']' | b')' => y.push(self.dizi_yap(vec![])),
                b't' => {
                    let i = isaret.pop().filter(|i| *i <= y.len()).ok_or_else(bozuk)?;
                    let v = y.split_off(i);
                    y.push(self.dizi_yap(v));
                }
                k @ 0x85..=0x87 => {
                    let i = y.len().checked_sub(k as usize - 0x84).ok_or_else(bozuk)?;
                    let v = y.split_off(i);
                    y.push(self.dizi_yap(v));
                }
                k @ (b'q' | b'r' | 0x94) => {
                    let i = match k {
                        b'q' => g.u8()?,
                        b'r' => g.u32()?,
                        _ => hafiza.len(),
                    };
                    hafiza.insert(i, *y.last().ok_or_else(bozuk)?);
                }
                k @ (b'h' | b'j') => {
                    let i = if k == b'h' { g.u8()? } else { g.u32()? };
                    y.push(*hafiza.get(&i).ok_or_else(bozuk)?);
                }
                k @ (b'X' | 0x8c | b'U') => {
                    let n = if k == b'X' { g.u32()? } else { g.u8()? };
                    let s = g.al(n)?;
                    y.push(self.metin_yap(s));
                }
                b'c' => {
                    let (m, a) = (g.satir()?, g.satir()?);
                    y.push(Self::ad(m, a)?);
                }
                0x93 => {
                    let (a, m) = (y.pop().ok_or_else(bozuk)?, y.pop().ok_or_else(bozuk)?);
                    let d = Self::ad(self.metni(m).ok_or_else(bozuk)?, self.metni(a).ok_or_else(bozuk)?)?;
                    y.push(d);
                }
                b'R' => {
                    let (a, f) = (y.pop().ok_or_else(bozuk)?, y.pop().ok_or_else(bozuk)?);
                    y.push(self.cagir(f, a).ok_or_else(bozuk)?);
                }
                // ("storage", tip, anahtar, aygıt, adet)
                b'Q' => {
                    let Some(D::Dizi(i)) = y.pop() else { return Err(bozuk()) };
                    let v = &self.dizi[i];
                    let (Some(D::Tip(t)), Some(k)) = (v.get(1).copied(), v.get(2).and_then(|k| self.metni(*k))) else { return Err(bozuk()) };
                    self.depo.push((t, k.to_string()));
                    y.push(D::Depo(self.depo.len() - 1));
                }
                b'J' => y.push(D::Sayi(g.u32()? as u32 as i32 as i64)),
                b'K' => y.push(D::Sayi(g.u8()? as i64)),
                b'M' => y.push(D::Sayi(g.u16()? as i64)),
                0x8a => {
                    let n = g.u8()?;
                    let s = g.al(n)?;
                    let eksi = s.last().is_some_and(|b| b & 0x80 != 0);
                    let mut t = [if eksi { 0xff } else { 0 }; 8];
                    t.get_mut(..n).ok_or_else(bozuk)?.copy_from_slice(s);
                    y.push(D::Sayi(i64::from_le_bytes(t)));
                }
                b'G' => {
                    g.al(8)?;
                    y.push(D::Bos);
                }
                b'N' => y.push(D::Bos),
                0x88 => y.push(D::Sayi(1)),
                0x89 => y.push(D::Sayi(0)),
                b'0' => drop(y.pop().ok_or_else(bozuk)?),
                // Nesne durumu (OrderedDict'in ek alanları): kullanılmaz.
                b'b' => drop(y.pop().ok_or_else(bozuk)?),
                k @ (b's' | b'u' | b'a' | b'e') => {
                    let i = match k {
                        b's' => y.len().checked_sub(2),
                        b'a' => y.len().checked_sub(1),
                        _ => isaret.pop().filter(|i| *i <= y.len()),
                    };
                    let v = y.split_off(i.ok_or_else(bozuk)?);
                    match (y.last(), k) {
                        (Some(D::Sozluk(s)), b's' | b'u') => self.sozluk[*s].extend(v.chunks_exact(2).map(|c| (c[0], c[1]))),
                        (Some(D::Dizi(l)), b'a' | b'e') => self.dizi[*l].extend(v),
                        _ => return Err(bozuk()),
                    }
                }
                _ => return Err(bozuk()),
            }
        }
        Err(bozuk())
    }

    fn bul(&self, s: usize, ad: &str) -> Option<D> {
        self.sozluk[s].iter().rev().find(|(k, _)| self.metni(*k) == Some(ad)).map(|(_, v)| *v)
    }
}

fn yarim(h: u16) -> f32 {
    let (e, m) = ((h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = match e {
        0 => m * 2f32.powi(-24),
        31 => return f32::NAN,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    };
    if h & 0x8000 != 0 {
        -v
    } else {
        v
    }
}

fn sayilari_oku(b: &[u8], t: Tip, d: &Dilim) -> Option<Vec<f32>> {
    let n = d.boyut.iter().try_fold(1usize, |a, b| a.checked_mul(*b))?;
    if n == 0 {
        return Some(vec![]);
    }
    let w = t.bayt();
    // Adımlar dosyanın dışını gösteremez; aynı sayıyı defalarca okutup belleği doldurmak da engellenir.
    let son = d.boyut.iter().zip(&d.adim).try_fold(d.bas, |a, (b, s)| a.checked_add((b - 1).checked_mul(*s)?))?;
    if son.checked_add(1)?.checked_mul(w)? > b.len() || n > b.len() / w {
        return None;
    }
    let oku = |i: usize| {
        let s = &b[i * w..(i + 1) * w];
        match t {
            Tip::F16 => yarim(u16::from_le_bytes([s[0], s[1]])),
            Tip::Bf16 => f32::from_bits((u16::from_le_bytes([s[0], s[1]]) as u32) << 16),
            Tip::F32 => f32::from_le_bytes(s.try_into().unwrap()),
            Tip::F64 => f64::from_le_bytes(s.try_into().unwrap()) as f32,
            Tip::I64 => i64::from_le_bytes(s.try_into().unwrap()) as f32,
        }
    };
    let mut o = Vec::with_capacity(n);
    let mut k = vec![0usize; d.boyut.len()];
    let mut yer = d.bas;
    loop {
        o.push(oku(yer));
        let mut e = k.len();
        loop {
            if e == 0 {
                return Some(o);
            }
            e -= 1;
            k[e] += 1;
            yer += d.adim[e];
            if k[e] < d.boyut[e] {
                break;
            }
            yer -= d.adim[e] * d.boyut[e];
            k[e] = 0;
        }
    }
}

/// weight_norm çiftlerini (g, v) tek ağırlığa çevirir: w = g · v / |v| (norm 0. eksen dışında)
fn birlestir(g: &Tensor, v: Tensor) -> Option<Tensor> {
    let n = *v.boyut.first()?;
    if n == 0 || g.veri.len() != n {
        return None;
    }
    let satir = v.veri.len() / n;
    let mut veri = v.veri;
    for (s, g) in veri.chunks_exact_mut(satir.max(1)).zip(&g.veri) {
        let norm = s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
        s.iter_mut().for_each(|x| *x = (*x as f64 * *g as f64 / norm.max(1e-12)) as f32);
    }
    Some(Tensor { boyut: v.boyut, veri })
}

/// RVC v2 modelini okur.
pub fn oku(b: &[u8]) -> Result<Pth, String> {
    let z = zip::icindekiler(b).ok_or("Bu bir RVC modeli (.pth) değil")?;
    let ana = z.iter().find(|g| g.ad.ends_with("/data.pkl") || g.ad == "data.pkl").ok_or("Bu bir RVC modeli (.pth) değil")?;
    let kok = &ana.ad[..ana.ad.len() - "data.pkl".len()];
    let pkl = zip::coz(b, ana, 32 << 20).ok_or(BOZUK)?;
    let mut o = Okuyucu::default();
    let D::Sozluk(en_dis) = o.oku(&pkl)? else { return Err(BOZUK.into()) };
    let ic = ["weight", "model"].iter().find_map(|a| match o.bul(en_dis, a) {
        Some(D::Sozluk(s)) => Some(s),
        _ => None,
    });
    let s = ic.unwrap_or(en_dis);

    let girdi: HashMap<&str, &zip::Girdi> = z.iter().filter_map(|g| Some((g.ad.strip_prefix(kok)?.strip_prefix("data/")?, g))).collect();
    let mut ham: HashMap<String, Tensor> = HashMap::new();
    for (k, v) in &o.sozluk[s] {
        let (Some(ad), D::Tensor(t)) = (o.metni(*k), *v) else { continue };
        // Yalnızca eğitimde kullanılan kısım
        if ad.starts_with("enc_q.") {
            continue;
        }
        let d = &o.tensor[t];
        let (tip, anahtar) = &o.depo[d.depo];
        let veri = girdi.get(anahtar.as_str()).and_then(|g| zip::coz(b, g, EN_BUYUK_PARCA)).and_then(|h| sayilari_oku(&h, *tip, d)).ok_or(BOZUK)?;
        if veri.iter().any(|v| !v.is_finite()) {
            return Err("Modelin içinde geçersiz sayılar var; dosya bozuk".into());
        }
        let ad = ad.replace("parametrizations.weight.original0", "weight_g").replace("parametrizations.weight.original1", "weight_v");
        ham.insert(ad, Tensor { boyut: d.boyut.clone(), veri });
    }
    let adlar: Vec<String> = ham.keys().filter_map(|k| k.strip_suffix("weight_v").map(String::from)).collect();
    for a in adlar {
        let (v, g) = (ham.remove(&format!("{a}weight_v")).unwrap(), ham.remove(&format!("{a}weight_g")).ok_or(BOZUK)?);
        ham.insert(format!("{a}weight"), birlestir(&g, v).ok_or(BOZUK)?);
    }

    let boyut = |a: &str, i: usize| ham.get(a).and_then(|t| t.boyut.get(i).copied());
    match boyut("enc_p.emb_phone.weight", 1) {
        Some(768) => {}
        Some(256) => return Err("Bu bir RVC v1 modeli; yalnızca RVC v2 modelleri çalışır".into()),
        _ => return Err("Bu dosyada RVC ses modeli bulunamadı".into()),
    }
    if !ham.contains_key("dec.m_source.l_linear.weight") {
        return Err("Bu model perde bilgisi olmadan eğitilmiş; yalnızca perdeli (f0) RVC modelleri çalışır".into());
    }
    // Örnekleme hızını ilk yukarı örnekleme çekirdeği belirler (dosyadaki yazıya güvenmeye gerek yok).
    let hiz = match boyut("dec.ups.0.weight", 2) {
        Some(24) => 48_000,
        Some(16) => 40_000,
        Some(20) => 32_000,
        _ => return Err("Bu RVC modelinin yapısı desteklenmiyor".into()),
    };
    Ok(Pth { agirlik: ham, hiz })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dosyanın çağırmak istediği hiçbir işlev kabul edilmez.
    #[test]
    fn kod_iceren_dosya_reddedilir() {
        for p in [&b"\x80\x02cos\nsystem\n(X\x03\x00\x00\x00dirtR."[..], b"\x80\x02cbuiltins\neval\n.", b"\x80\x04\x8c\x02nt\x8c\x06system\x93."] {
            assert_eq!(Okuyucu::default().oku(p).unwrap_err(), GUVENSIZ);
        }
    }

    #[test]
    fn bozuk_pickle_cokmez() {
        let iyi = b"\x80\x02}q\x00(X\x01\x00\x00\x00aK\x05X\x01\x00\x00\x00b](K\x01K\x02eu.";
        let mut o = Okuyucu::default();
        let D::Sozluk(s) = o.oku(iyi).unwrap() else { panic!() };
        assert!(matches!(o.bul(s, "a"), Some(D::Sayi(5))));
        assert_eq!(o.sayilar(o.bul(s, "b").unwrap()), Some(vec![1, 2]));
        for i in 0..iyi.len() {
            for x in 0..=255u8 {
                let mut b = iyi.to_vec();
                b[i] = x;
                let _ = Okuyucu::default().oku(&b);
                let _ = Okuyucu::default().oku(&iyi[..i]);
            }
        }
    }

    #[test]
    fn dilim_siniri_asamaz() {
        let b: Vec<u8> = (0..6).flat_map(|i| (i as f32).to_le_bytes()).collect();
        let d = |bas, boyut: &[usize], adim: &[usize]| Dilim { depo: 0, bas, boyut: boyut.into(), adim: adim.into() };
        assert_eq!(sayilari_oku(&b, Tip::F32, &d(0, &[2, 3], &[3, 1])).unwrap(), [0., 1., 2., 3., 4., 5.]);
        assert_eq!(sayilari_oku(&b, Tip::F32, &d(0, &[3, 2], &[1, 3])).unwrap(), [0., 3., 1., 4., 2., 5.]);
        assert!(sayilari_oku(&b, Tip::F32, &d(1, &[2, 3], &[3, 1])).is_none());
        assert!(sayilari_oku(&b, Tip::F32, &d(0, &[1 << 40], &[0])).is_none());
        assert!(sayilari_oku(&b, Tip::F32, &d(0, &[usize::MAX, 4], &[1, 1])).is_none());
        assert_eq!(yarim(0x3c00), 1.0);
        assert_eq!(yarim(0xc000), -2.0);
        assert!((yarim(0x3555) - 1.0 / 3.0).abs() < 1e-3);
    }
}
