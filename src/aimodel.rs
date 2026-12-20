//! Ses modelleri: açma, denetleme, kurma ve listeleme.
//!
//! **RVC v2:** tek bir `.pth` (ya da onu içeren `.zip`). **Beatrice 2:** desteklenen biçim, Beatrice 2'nin eğitim aracının ve resmî modellerin ürettiği **2.0.0-rc** paketidir: bir
//! `beatrice_paraphernalia_*.toml` ve yanında beş ağırlık dosyası (`PARCALAR`). Paket `.zip` olarak ya da
//! klasöre açılmış hâliyle (`.toml` seçilerek) eklenebilir. Dosyalar yalnızca veridir; içlerinden kod çalıştırılmaz.

use crate::beatrice::Weights;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Ağırlık dosyaları
pub const PARCALAR: [&str; 5] =
    ["phone_extractor.bin", "pitch_estimator.bin", "waveform_generator.bin", "speaker_embeddings.bin", "embedding_setter.bin"];
const BILGI: &str = "model.toml";
/// RVC modelinin kurulu klasördeki adı ve bilgisi
pub const RVC_MODEL: &str = "model.pth";
const RVC_BILGI: &str = "rvc.json";
const EN_BUYUK_PTH: u64 = 700 << 20;
/// Öğrendiği perdeler dosyasından anlaşılamayan modelde hedef perdenin sınırları ve başlangıcı (Hz)
const PERDE: [f32; 2] = [90.0, 400.0];
const PERDE_BAS: f32 = 220.0;
const EN_BUYUK_ZIP: u64 = 400 << 20;
/// Tek ağırlık dosyası için üst sınır (gerçekte en büyüğü ~8 MB; çok sesli modellerde ses başına +230 KB)
const EN_BUYUK_PARCA: usize = 128 << 20;
const EN_BUYUK_RESIM: usize = 12 << 20;
const EN_COK_SES: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct Ses {
    pub ad: String,
    pub aciklama: String,
    /// Sesin ortalama perdesi (Hz)
    pub perde: f32,
    pub resim: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Model {
    /// Klasör adı: içeriğin özeti (aynı model iki kez eklenmez)
    pub id: String,
    pub klasor: PathBuf,
    pub ad: String,
    pub sesler: Vec<Ses>,
    pub rvc: bool,
    /// RVC: hedef perdenin sınırları (Hz) ve bunların modelden mi okunduğu
    pub aralik: [f32; 2],
    pub aralik_bilinen: bool,
}

#[derive(serde::Deserialize)]
struct Bilgi {
    model: ModelBilgi,
    #[serde(default)]
    voice: BTreeMap<String, SesBilgi>,
}
#[derive(serde::Deserialize)]
struct ModelBilgi {
    #[serde(default)]
    version: String,
    #[serde(default)]
    name: String,
}
#[derive(serde::Deserialize)]
struct SesBilgi {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    average_pitch: Option<f32>,
    portrait: Option<Resim>,
}
#[derive(serde::Deserialize)]
struct Resim {
    #[serde(default)]
    path: String,
}

const DEGIL: &str = "Bu dosya bir Beatrice 2 ya da RVC modeli değil";
const ESKI: &str = "Bu model Beatrice 2'nin desteklenmeyen bir sürümüyle yapılmış (2.0.0-rc modelleri kullanılabilir)";

/// Model bilgisini okur; sesler numara sırasıyladır (eksik numara varsa model geçersizdir).
fn bilgi(metin: &str) -> Result<(String, Vec<(Ses, String)>), String> {
    let b: Bilgi = toml::from_str(metin.trim_start_matches('\u{feff}')).map_err(|_| DEGIL.to_string())?;
    if !b.model.version.starts_with("2.0.0-rc") {
        return Err(ESKI.into());
    }
    let n = b.voice.len();
    if n == 0 || n > EN_COK_SES {
        return Err(DEGIL.into());
    }
    let kisalt = |s: &str, k: usize| s.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(k).collect::<String>();
    let sesler = (0..n)
        .map(|i| {
            let v = b.voice.get(&i.to_string())?;
            let nota = v.average_pitch.filter(|p| p.is_finite()).unwrap_or(57.0).clamp(30.0, 84.0);
            let ad = kisalt(&v.name, 60);
            Some((
                Ses {
                    ad: if ad.is_empty() { format!("{} {}", kisalt(&b.model.name, 40), i + 1) } else { ad },
                    aciklama: kisalt(&v.description, 1000),
                    perde: 440.0 * ((nota - 69.0) / 12.0).exp2(),
                    resim: None,
                },
                v.portrait.as_ref().map(|p| p.path.clone()).unwrap_or_default(),
            ))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(DEGIL)?;
    Ok((kisalt(&b.model.name, 60), sesler))
}

/// Yolun son parçası (her iki ayırıcıyla da)
fn son_ad(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// Bellekteki paket
struct Paket {
    toml: String,
    parcalar: Vec<Vec<u8>>,
    resimler: Vec<Option<Vec<u8>>>,
}

impl Paket {
    /// `oku(ad, sınır)`: `.toml` ile aynı klasördeki dosyayı verir.
    fn topla(toml: Vec<u8>, mut oku: impl FnMut(&str, usize) -> Option<Vec<u8>>) -> Result<Paket, String> {
        let toml = String::from_utf8(toml).map_err(|_| DEGIL)?;
        let (_, sesler) = bilgi(&toml)?;
        let parcalar = PARCALAR
            .iter()
            .map(|p| oku(p, EN_BUYUK_PARCA).ok_or_else(|| format!("Model eksik: {p} yok")))
            .collect::<Result<Vec<_>, _>>()?;
        let resimler = sesler
            .iter()
            .map(|(_, p)| Some(son_ad(p)).filter(|a| !a.is_empty() && *a != "noimage.png").and_then(|a| oku(a, EN_BUYUK_RESIM)))
            .map(|r| r.filter(|b| resim_turu(b).is_some()))
            .collect();
        // Ağırlıklar gerçekten okunabiliyor ve her sesin karşılığı var mı?
        let w = Weights::yeni(&parcalar.iter().map(|p| p.as_slice()).collect::<Vec<_>>())?;
        if w.konusmaci_sayisi() < sesler.len() {
            return Err(DEGIL.into());
        }
        Ok(Paket { toml, parcalar, resimler })
    }

    fn ac(yol: &Path) -> Result<Paket, String> {
        let acilamadi = |_| "Dosya açılamadı".to_string();
        if yol.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")) {
            let k = yol.parent().ok_or(DEGIL)?.to_path_buf();
            let sinirli = |p: &Path, sinir: usize| {
                std::fs::metadata(p).ok().filter(|m| m.is_file() && m.len() <= sinir as u64).and_then(|_| std::fs::read(p).ok())
            };
            return Paket::topla(sinirli(yol, 1 << 20).ok_or(DEGIL)?, |ad, s| sinirli(&k.join(ad), s));
        }
        if std::fs::metadata(yol).map_err(acilamadi)?.len() > EN_BUYUK_ZIP {
            return Err(DEGIL.into());
        }
        let b = std::fs::read(yol).map_err(acilamadi)?;
        let z = zip::icindekiler(&b).ok_or(DEGIL)?;
        // Aynı eğitimin birkaç adımı bir arada olabilir: adı en büyük olan (son adım) alınır.
        let t = z
            .iter()
            .filter(|g| g.ad.to_ascii_lowercase().ends_with(".toml"))
            .filter(|t| {
                let k = &t.ad[..t.ad.len() - son_ad(&t.ad).len()];
                z.iter().any(|g| g.ad.strip_prefix(k).is_some_and(|a| PARCALAR.contains(&a)))
            })
            .max_by(|a, b| a.ad.cmp(&b.ad));
        let Some(t) = t else {
            let eski = z.iter().any(|g| son_ad(&g.ad) == "formant_shift_embeddings.bin");
            return Err(if eski { ESKI } else { DEGIL }.into());
        };
        let on = t.ad[..t.ad.len() - son_ad(&t.ad).len()].to_string();
        Paket::topla(zip::coz(&b, t, 1 << 20).ok_or(DEGIL)?, |ad, s| {
            z.iter().find(|g| g.ad.strip_prefix(&on) == Some(ad)).and_then(|g| zip::coz(&b, g, s))
        })
    }

    fn id(&self) -> String {
        let mut p = vec![self.toml.as_bytes()];
        p.extend(self.parcalar.iter().map(|p| p.as_slice()));
        ozet(&p)
    }
}

/// Yalnızca tarayıcının gösterebildiği resimler alınır.
pub fn resim_turu(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct RvcBilgi {
    ad: String,
    /// Hedef ortalama perde (Hz)
    perde: f32,
    /// Hedefin sınırları; yoksa model henüz incelenmemiş
    #[serde(default)]
    aralik: Option<[f32; 2]>,
    #[serde(default)]
    bilinen: bool,
}

impl RvcBilgi {
    /// Modelin öğrendiği perdelere göre sınırları koyar; sınır dışında kalmış ayarı uygun başlangıca çeker.
    fn incele(mut self, p: &crate::rvc::pth::Pth) -> RvcBilgi {
        let (mut sinir, mut bas) = (PERDE, PERDE_BAS);
        if let Some(a) = crate::rvc::perde::aralik(p) {
            // Konuşurken perde ortalamanın ~%30 altına ve üstüne iner çıkar: uçlar öğrenilmiş aralıkta kalsın.
            let (alt, ust) = (a.alt * 1.3, a.ust / 1.3);
            sinir = if alt < ust { [alt, ust] } else { [a.orta / 1.05, a.orta * 1.05] };
            bas = a.orta;
            self.bilinen = true;
        }
        let sinir = [sinir[0].round(), sinir[1].round()];
        if !(sinir[0]..=sinir[1]).contains(&self.perde) {
            self.perde = bas.clamp(sinir[0], sinir[1]).round();
        }
        self.aralik = Some(sinir);
        self
    }
}

/// Dosya bir RVC modeliyse (ad, `.pth` içeriği)
fn rvc_ac(yol: &Path) -> Result<Option<(String, Vec<u8>)>, String> {
    let acilamadi = |_| "Dosya açılamadı".to_string();
    let uzanti = yol.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !["pth", "zip"].contains(&uzanti.as_str()) || std::fs::metadata(yol).map_err(acilamadi)?.len() > EN_BUYUK_PTH {
        return Ok(None);
    }
    let b = std::fs::read(yol).map_err(acilamadi)?;
    let govde = |a: &str| a.rsplit_once('.').map_or(a, |x| x.0).to_string();
    if uzanti == "pth" {
        return Ok(Some((govde(&yol.file_name().unwrap_or_default().to_string_lossy()), b)));
    }
    let Some(z) = zip::icindekiler(&b) else { return Ok(None) };
    // "D_*.pth" yalnızca eğitimde kullanılır; birden çok model varsa adı en büyük olan (son adım) alınır.
    let Some(g) = z.iter().filter(|g| g.ad.to_ascii_lowercase().ends_with(".pth") && !son_ad(&g.ad).starts_with("D_")).max_by(|a, b| a.ad.cmp(&b.ad)) else {
        return Ok(None);
    };
    Ok(Some((govde(son_ad(&g.ad)), zip::coz(&b, g, EN_BUYUK_PTH as usize).ok_or("Dosya açılamadı")?)))
}

/// Klasörü önce geçici adla yazar: yarım kalan kurulum model sanılmasın.
fn klasor_yaz(kok: &Path, id: &str, dosyalar: &[(String, &[u8])]) -> Result<Model, String> {
    let (k, g) = (kok.join(id), kok.join(format!("{id}.yarim")));
    let _ = std::fs::remove_dir_all(&g);
    let yaz = || -> std::io::Result<()> {
        std::fs::create_dir_all(&g)?;
        for (ad, b) in dosyalar {
            std::fs::write(g.join(ad), b)?;
        }
        let _ = std::fs::remove_dir_all(&k);
        std::fs::rename(&g, &k)
    };
    if let Err(e) = yaz() {
        let _ = std::fs::remove_dir_all(&g);
        return Err(format!("Model kaydedilemedi: {e}"));
    }
    oku(&k).ok_or_else(|| "Model kaydedilemedi".into())
}

pub fn sha256(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}

/// Aynı olan dosyaya dokunulmaz (kullanımdaki kitaplık değiştirilemez).
fn destek_yaz(k: &Path, ad: &str, v: &[u8]) -> Result<(), String> {
    let (p, y) = (k.join(ad), k.join(format!("{ad}.yarim")));
    if std::fs::read(&p).is_ok_and(|e| e == v) {
        return Ok(());
    }
    std::fs::write(&y, v).and_then(|_| std::fs::rename(&y, &p)).map_err(|e| format!("Dosya kaydedilemedi: {e}"))
}

/// ONNX Runtime'ın Linux paketinden (`.tgz`) yalnızca kitaplığı alır.
#[cfg(not(windows))]
pub fn ort_ac(b: &[u8], k: &Path) -> Result<(), String> {
    use std::io::Read;
    let bozuk = |_| "İndirilen dosya bozuk".to_string();
    let mut t = tar::Archive::new(flate2::read::GzDecoder::new(b));
    for e in t.entries().map_err(bozuk)? {
        let e = e.map_err(bozuk)?;
        let ad = e.path().map_err(bozuk)?.file_name().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
        // `libonnxruntime.so` ve `.so.1` bağlantıdır; asıl dosyanın adında sürüm vardır.
        if e.header().entry_type().is_file() && ad.starts_with("libonnxruntime.so") {
            let mut v = Vec::new();
            e.take(256 << 20).read_to_end(&mut v).map_err(bozuk)?;
            return destek_yaz(k, "libonnxruntime.so", &v);
        }
    }
    Err("İndirilen dosya bozuk".into())
}

/// RVC desteğinin bir `.zip` paketini açar (`onek`: dosyaların paketteki klasörü).
pub fn destek_ac(b: &[u8], onek: &str, k: &Path) -> Result<(), String> {
    let z = zip::icindekiler(b).ok_or("İndirilen dosya bozuk")?;
    std::fs::create_dir_all(k).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    for g in &z {
        let ad = son_ad(&g.ad);
        let dosya = crate::rvc::DESTEK.iter().find(|(d, _)| g.ad.strip_prefix(onek) == Some(*d)).map(|(d, _)| d.to_string());
        let lisans = (g.ad.starts_with("lisanslar/") && ad.ends_with(".txt") && ad.bytes().all(|c| c.is_ascii_alphanumeric() || b"-.".contains(&c))).then(|| ad.to_string());
        let Some(ad) = dosya.or(lisans) else { continue };
        let v = zip::coz(b, g, 256 << 20).ok_or("İndirilen dosya bozuk")?;
        destek_yaz(k, &ad, &v)?;
    }
    Ok(())
}

fn ozet(parcalar: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    parcalar.iter().for_each(|p| h.update(p));
    h.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// Modeli denetleyip `kok` içine kurar.
pub fn kur(yol: &Path, kok: &Path) -> Result<Model, String> {
    if let Some((ad, b)) = rvc_ac(yol)? {
        let id = ozet(&[&b]);
        if let Some(m) = oku(&kok.join(&id)) {
            return Ok(m);
        }
        let p = crate::rvc::pth::oku(&b)?;
        let ad: String = ad.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        let bilgi = RvcBilgi { ad: if ad.is_empty() { "RVC".into() } else { ad }, perde: 0.0, ..varsayilan() }.incele(&p);
        let bilgi = serde_json::to_vec(&bilgi).map_err(|e| e.to_string())?;
        return klasor_yaz(kok, &id, &[(RVC_MODEL.into(), &b), (RVC_BILGI.into(), &bilgi)]);
    }
    let p = Paket::ac(yol)?;
    let id = p.id();
    if let Some(m) = oku(&kok.join(&id)) {
        return Ok(m);
    }
    let mut d: Vec<(String, &[u8])> = PARCALAR.iter().zip(&p.parcalar).map(|(a, b)| (a.to_string(), b.as_slice())).collect();
    d.extend(p.resimler.iter().enumerate().filter_map(|(i, r)| Some((format!("resim-{i}"), r.as_deref()?))));
    d.push((BILGI.into(), p.toml.as_bytes()));
    klasor_yaz(kok, &id, &d)
}

fn varsayilan() -> RvcBilgi {
    RvcBilgi { ad: "RVC".into(), perde: PERDE_BAS, aralik: None, bilinen: false }
}

fn rvc_bilgi(k: &Path) -> Option<RvcBilgi> {
    serde_json::from_slice(&std::fs::read(k.join(RVC_BILGI)).ok()?).ok()
}

fn rvc_bilgi_yaz(k: &Path, b: &RvcBilgi) -> Result<(), String> {
    let y = serde_json::to_vec(b).map_err(|e| e.to_string())?;
    std::fs::write(k.join(RVC_BILGI), y).map_err(|e| format!("Model kaydedilemedi: {e}"))
}

/// RVC sesinin hedef perdesini saklar.
pub fn perde_yaz(kok: &Path, id: &str, hz: f32) -> Result<(), String> {
    let k = kok.join(id);
    let b = Some(id).filter(|i| gecerli_id(i)).filter(|_| k.join(RVC_MODEL).is_file()).map(|_| rvc_bilgi(&k).unwrap_or_else(varsayilan)).ok_or("Model bulunamadı")?;
    let [alt, ust] = b.aralik.unwrap_or(PERDE);
    rvc_bilgi_yaz(&k, &RvcBilgi { perde: if hz.is_finite() { hz.clamp(alt, ust) } else { b.perde }, ..b })
}

fn oku(k: &Path) -> Option<Model> {
    let id = k.file_name()?.to_str()?.to_string();
    if gecerli_id(&id) && k.join(RVC_MODEL).is_file() {
        let mut b = rvc_bilgi(k).unwrap_or_else(varsayilan);
        if b.aralik.is_none() {
            // Önceki sürümle eklenmiş model: bir kez incelenir.
            b = b.incele(&crate::rvc::pth::oku(&std::fs::read(k.join(RVC_MODEL)).ok()?).ok()?);
            let _ = rvc_bilgi_yaz(k, &b);
        }
        let ses = Ses { ad: b.ad.clone(), aciklama: String::new(), perde: b.perde, resim: None };
        return Some(Model { id, klasor: k.to_path_buf(), ad: b.ad, sesler: vec![ses], rvc: true, aralik: b.aralik.unwrap_or(PERDE), aralik_bilinen: b.bilinen });
    }
    if !gecerli_id(&id) || !PARCALAR.iter().all(|p| k.join(p).is_file()) {
        return None;
    }
    let (ad, sesler) = bilgi(&std::fs::read_to_string(k.join(BILGI)).ok()?).ok()?;
    let sesler = sesler
        .into_iter()
        .enumerate()
        .map(|(i, (s, _))| Ses { resim: Some(k.join(format!("resim-{i}"))).filter(|r| r.is_file()), ..s })
        .collect();
    Some(Model { id, klasor: k.to_path_buf(), ad, sesler, rvc: false, aralik: PERDE, aralik_bilinen: false })
}

fn gecerli_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|c| c.is_ascii_hexdigit())
}

/// Kurulu modeller (eklenme sırasıyla)
pub fn listele(kok: &Path) -> Vec<Model> {
    let mut v: Vec<(std::time::SystemTime, Model)> = std::fs::read_dir(kok)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = oku(&e.path())?;
            let t = std::fs::metadata(e.path().join(if m.rvc { RVC_MODEL } else { BILGI })).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            Some((t, m))
        })
        .collect();
    v.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
    v.into_iter().map(|(_, m)| m).collect()
}

pub fn sil(kok: &Path, id: &str) -> Result<(), String> {
    if !gecerli_id(id) {
        return Err("Model bulunamadı".into());
    }
    crate::ai::unut();
    std::fs::remove_dir_all(kok.join(id)).map_err(|e| format!("Model silinemedi: {e}"))
}

/// Küçük zip okuyucu (sıkıştırmasız ve deflate; zip64 ve parola yok). Adlar yalnızca karşılaştırılır,
/// hiçbir zaman diske yazılacak yol olarak kullanılmaz.
pub(crate) mod zip {
    use std::io::Read;

    pub struct Girdi {
        pub ad: String,
        yontem: u16,
        bayrak: u16,
        crc: u32,
        sikisik: usize,
        boyut: usize,
        yer: usize,
    }

    fn u16_(b: &[u8], i: usize) -> Option<usize> {
        Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize)
    }
    fn u32_(b: &[u8], i: usize) -> Option<usize> {
        Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
    }

    pub fn icindekiler(b: &[u8]) -> Option<Vec<Girdi>> {
        // Sondaki dizin kaydı: yorum en fazla 64 KB olabilir.
        let alt = b.len().saturating_sub(22 + 65_535);
        let son = (alt..=b.len().checked_sub(22)?).rev().find(|&i| b[i..].starts_with(b"PK\x05\x06"))?;
        let (n, mut i) = (u16_(b, son + 10)?, u32_(b, son + 16)?);
        let mut v = Vec::new();
        for _ in 0..n {
            if !b.get(i..)?.starts_with(b"PK\x01\x02") {
                return None;
            }
            let (a, e, y) = (u16_(b, i + 28)?, u16_(b, i + 30)?, u16_(b, i + 32)?);
            v.push(Girdi {
                ad: String::from_utf8_lossy(b.get(i + 46..i + 46 + a)?).replace('\\', "/"),
                bayrak: u16_(b, i + 8)? as u16,
                yontem: u16_(b, i + 10)? as u16,
                crc: u32_(b, i + 16)? as u32,
                sikisik: u32_(b, i + 20)?,
                boyut: u32_(b, i + 24)?,
                yer: u32_(b, i + 42)?,
            });
            i += 46 + a + e + y;
        }
        Some(v)
    }

    pub fn coz(b: &[u8], g: &Girdi, sinir: usize) -> Option<Vec<u8>> {
        if g.bayrak & 1 != 0 || g.boyut > sinir || !b.get(g.yer..)?.starts_with(b"PK\x03\x04") {
            return None;
        }
        let i = g.yer + 30 + u16_(b, g.yer + 26)? + u16_(b, g.yer + 28)?;
        let veri = b.get(i..i.checked_add(g.sikisik)?)?;
        let mut o = Vec::new();
        match g.yontem {
            0 => o.extend_from_slice(veri),
            8 => {
                // Söylenen boyuttan fazlası açılmaz (zip bombası)
                flate2::read::DeflateDecoder::new(veri).take(g.boyut as u64 + 1).read_to_end(&mut o).ok()?;
            }
            _ => return None,
        }
        let mut c = flate2::Crc::new();
        c.update(&o);
        (o.len() == g.boyut && c.sum() == g.crc).then_some(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_yap(d: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut b, mut dizin) = (Vec::new(), Vec::new());
        for (i, (ad, veri)) in d.iter().enumerate() {
            let mut c = flate2::Crc::new();
            c.update(veri);
            let (yontem, s) = if i % 2 == 0 {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
                e.write_all(veri).unwrap();
                (8u16, e.finish().unwrap())
            } else {
                (0, veri.to_vec())
            };
            let yer = b.len() as u32;
            let mut ortak = Vec::new();
            ortak.extend([20u8, 0, 0, 0]);
            ortak.extend(yontem.to_le_bytes());
            ortak.extend([0u8; 4]);
            ortak.extend(c.sum().to_le_bytes());
            ortak.extend((s.len() as u32).to_le_bytes());
            ortak.extend((veri.len() as u32).to_le_bytes());
            ortak.extend((ad.len() as u16).to_le_bytes());
            ortak.extend([0u8; 2]);
            b.extend(b"PK\x03\x04");
            b.extend(&ortak);
            b.extend(ad.as_bytes());
            b.extend(&s);
            dizin.extend(b"PK\x01\x02\x14\x00");
            dizin.extend(&ortak);
            dizin.extend([0u8; 10]);
            dizin.extend(yer.to_le_bytes());
            dizin.extend(ad.as_bytes());
        }
        let yer = b.len() as u32;
        b.extend(&dizin);
        b.extend(b"PK\x05\x06\x00\x00\x00\x00");
        b.extend([(d.len() as u16).to_le_bytes(); 2].concat());
        b.extend((dizin.len() as u32).to_le_bytes());
        b.extend(yer.to_le_bytes());
        b.extend([0u8; 2]);
        b
    }

    fn klasor(ad: &str) -> PathBuf {
        let k = std::env::temp_dir().join(format!("gos-aimodel-{ad}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    const TOML: &str = "[model]\nversion = \"2.0.0-rc.0\"\nname = \"M\"\n[voice.0]\nname = \"つくよみちゃん\"\ndescription = \"\"\"\nx\n\"\"\"\naverage_pitch = 69.0\n[voice.0.portrait]\npath = \"a.png\"\n[voice.1]\nname = \"\"\n";

    /// RVC desteği: yalnızca beklenen adlar yazılır, eksik paket kurulu sayılmaz.
    #[test]
    fn destek_paketi_disari_yazmaz() {
        let k = klasor("destek");
        let b = zip_yap(&[("../kotu.txt", b"x"), ("lisanslar/../kotu.txt", b"x"), ("lisanslar/A.txt", b"a"), ("kotu.dll", b"x"), ("p/rmvpe.onnx", b"y"), ("rmvpe.onnx", b"x")]);
        destek_ac(&b, "", &k).unwrap();
        assert!(!crate::rvc::kurulu(&k), "boyutları tutmayan dosyalar");
        let mut v: Vec<_> = std::fs::read_dir(&k).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        assert_eq!(v, ["A.txt", "kotu.txt", "rmvpe.onnx"]);
        assert_eq!(std::fs::read(k.join("rmvpe.onnx")).unwrap(), b"x");
        destek_ac(&b, "p/", &k).unwrap();
        assert_eq!(std::fs::read(k.join("rmvpe.onnx")).unwrap(), b"y");
        assert!(!k.parent().unwrap().join("kotu.txt").exists());
        std::fs::remove_dir_all(&k).unwrap();
    }

    #[test]
    fn zip_acilir_bozuk_reddedilir() {
        let uzun = vec![7u8; 100_000];
        let b = zip_yap(&[("k/a.txt", b"merhaba"), ("k/b.bin", &uzun), ("k/c.bin", &uzun)]);
        let z = zip::icindekiler(&b).unwrap();
        assert_eq!(z.iter().map(|g| g.ad.as_str()).collect::<Vec<_>>(), ["k/a.txt", "k/b.bin", "k/c.bin"]);
        assert_eq!(zip::coz(&b, &z[0], 100).unwrap(), b"merhaba");
        assert_eq!(zip::coz(&b, &z[1], 1 << 20).unwrap(), uzun);
        assert_eq!(zip::coz(&b, &z[2], 1 << 20).unwrap(), uzun);
        assert!(zip::coz(&b, &z[2], 1000).is_none(), "sınırdan büyük");
        // Hiçbir bozulma çökertmez.
        for i in 0..b.len().min(400) {
            let mut x = b.clone();
            x[i] ^= 0xff;
            let n = x.len() - 1 - i;
            x[n] ^= 0xff;
            for g in zip::icindekiler(&x).unwrap_or_default() {
                let _ = zip::coz(&x, &g, 1 << 20);
            }
            let _ = zip::icindekiler(&b[..b.len() - i]);
        }
    }

    #[test]
    fn bilgi_okunur() {
        let (ad, s) = bilgi(TOML).unwrap();
        assert_eq!((ad.as_str(), s.len()), ("M", 2));
        assert_eq!((s[0].0.ad.as_str(), s[0].0.aciklama.as_str(), s[0].1.as_str()), ("つくよみちゃん", "x", "a.png"));
        assert!((s[0].0.perde - 440.0).abs() < 1e-3);
        assert_eq!(s[1].0.ad, "M 2");
        assert_eq!(bilgi(&TOML.replace("rc.0", "beta.1")).unwrap_err(), ESKI);
        assert_eq!(bilgi(&TOML.replace("voice.1", "voice.5")).unwrap_err(), DEGIL);
        assert_eq!(bilgi("selam").unwrap_err(), DEGIL);
    }

    #[test]
    fn paket_kurulur_listelenir_silinir() {
        let (kok, z) = (klasor("kok"), klasor("zip").join("m.zip"));
        let p = crate::beatrice::ornek_parcalar(2);
        let mut d: Vec<(String, &[u8])> = PARCALAR.iter().zip(&p).map(|(a, b)| (format!("model/{a}"), b.as_slice())).collect();
        d.push(("model/beatrice_paraphernalia_x.toml".into(), TOML.as_bytes()));
        d.push(("model/a.png".into(), b"\x89PNG...."));
        let dd: Vec<(&str, &[u8])> = d.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        std::fs::write(&z, zip_yap(&dd)).unwrap();
        let m = kur(&z, &kok).unwrap();
        assert_eq!(m.sesler.len(), 2);
        assert!(m.sesler[0].resim.is_some() && m.sesler[1].resim.is_none());
        assert_eq!(kur(&z, &kok).unwrap().id, m.id, "aynı model iki kez eklenmez");
        let l = listele(&kok);
        assert_eq!((l.len(), l[0].id.as_str()), (1, m.id.as_str()));
        // Kurulan klasör de .toml'u seçilerek eklenebilir (aynı paket).
        std::fs::copy(m.klasor.join(BILGI), m.klasor.join("beatrice_paraphernalia_x.toml")).unwrap();
        assert_eq!(kur(&m.klasor.join("beatrice_paraphernalia_x.toml"), &kok).unwrap().id, m.id);
        assert!(sil(&kok, "..").is_err());
        sil(&kok, &m.id).unwrap();
        assert!(listele(&kok).is_empty());
        // Eksik ya da eski sürüm parçalar reddedilir.
        std::fs::write(&z, zip_yap(&dd[1..])).unwrap();
        assert!(kur(&z, &kok).unwrap_err().contains("phone_extractor.bin"));
        std::fs::write(&z, zip_yap(&[("formant_shift_embeddings.bin", b"x")])).unwrap();
        assert_eq!(kur(&z, &kok).unwrap_err(), ESKI);
        assert!(listele(&kok).is_empty());
        let _ = std::fs::remove_dir_all(&kok);
        let _ = std::fs::remove_dir_all(z.parent().unwrap());
    }
}
