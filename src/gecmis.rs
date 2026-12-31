//! Sohbet geçmişi: isteğe bağlı, yalnızca bu bilgisayarda, şifreli.
//!
//! Klasörde her konuşma bir `<kimlik>.g`, saklanan her dosya bir `<kimlik>.d` olur. Adları hangi konuşma olduğunu
//! söylemez. `.g` sonuna eklenen kayıtlardan oluşur: `[uzunluk 4][şifreli JSON]`. `.d` dosyasının kendi rastgele
//! anahtarı başındadır; silerken yalnızca o kısmın üstüne yazmak büyük dosyayı da okunamaz kılar.

use crate::chat::{DosyaBilgi, Mesaj, Tepki};
use crate::kasa::{self, hex, karala_sil, Okuyucu, Yazici};
use crate::keyring::random_bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zeroize::Zeroizing;

/// Bundan büyük dosyaların kopyası geçmişe konmaz (mesajı görünür).
pub const DOSYA_EN_COK: u64 = 200 << 20;
/// `.d` dosyasının başı: şifreli dosya anahtarı
const ANAHTAR_BOY: usize = 24 + 32 + 16;

/// Geçmiş klasöründe bulunabilecek dosya adı mı: 16 hane + `.g` ya da `.d`
pub fn gecerli_ad(ad: &str) -> bool {
    ad.len() == 18 && (ad.ends_with(".g") || ad.ends_with(".d")) && ad[..16].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn gecerli_kimlik(id: &str) -> Result<(), String> {
    if id.len() == 16 && gecerli_ad(&format!("{id}.g")) {
        Ok(())
    } else {
        Err("Geçersiz kimlik".into())
    }
}

/// Konuşmanın ne olduğu
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Konusma {
    /// "oda" (Buluşma Noktası) | "kurulan" | "ekip" | "hat" | "kod"
    pub tur: String,
    pub ad: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Satir {
    pub kimden: String,
    pub ad: String,
    pub benim: bool,
    pub zaman: u64,
    pub metin: Option<String>,
    pub dosya: Option<DosyaBilgi>,
    /// Dosyanın geçmişteki kopyası
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kopya: Option<String>,
    /// GOS'la gelen çıkartmanın adı
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cikartma: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tepkiler: Vec<Tepki>,
    /// Bize ulaştığı an (ms); yazanın saati yanlışsa sıralama ve gösterim buna göredir
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geldi: Option<u64>,
    /// Ekip sohbetinde: yazanın imzaladığı paket (hex); eksik kalan üyelere bu iletilir
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paket: Option<String>,
}

impl Satir {
    pub fn yeni(kimden: &str, ad: &str, benim: bool, zaman: u64) -> Satir {
        Satir {
            kimden: kimden.into(),
            ad: ad.into(),
            benim,
            zaman,
            metin: None,
            dosya: None,
            kopya: None,
            cikartma: None,
            tepkiler: Vec::new(),
            geldi: None,
            paket: None,
        }
    }

    /// Sohbetteki yeri
    pub fn sira(&self) -> u64 {
        self.geldi.unwrap_or(self.zaman)
    }
}

impl From<&Mesaj> for Satir {
    fn from(m: &Mesaj) -> Satir {
        Satir { metin: m.metin.clone(), dosya: m.dosya.clone(), cikartma: m.cikartma.clone(), ..Satir::yeni(&m.kimden, &m.ad, m.benim, m.zaman) }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Kayit {
    Bas(Konusma),
    Mesaj(Satir),
    /// Daha önce yazılmış bir dosya mesajının kopyası hazır
    Kopya { dosya: String, kopya: String },
    /// Daha önce yazılmış bir mesaja bırakılan (ya da geri alınan) tepki
    Tepki(Tepki),
    /// Yazanlardan birinin fotoğrafı; aynısı bu konuşmada bir kez saklanır
    Foto { kimden: String, ozet: String, kopya: String },
}

/// Okunmuş konuşma
struct Okunan {
    konusma: Konusma,
    satirlar: Vec<Satir>,
    /// Yazanların fotoğrafları: kimden → (özeti, kopyası)
    fotolar: BTreeMap<String, (String, String)>,
}

impl Okunan {
    /// Kullandığı dosya kopyaları
    fn kopyalar(&self) -> HashSet<String> {
        self.satirlar.iter().filter_map(|m| m.kopya.as_ref()).chain(self.fotolar.values().map(|f| &f.1)).cloned().collect()
    }
}

/// Listede görünen konuşma
#[derive(Serialize, Clone, Debug)]
pub struct Ozet {
    pub id: String,
    pub tur: String,
    pub ad: String,
    /// Son mesajın zamanı (ms)
    pub son: u64,
    pub adet: usize,
    /// Dosya kopyalarıyla birlikte diskteki boyut
    pub boyut: u64,
}

pub struct Gecmis {
    dir: PathBuf,
    anahtar: Zeroizing<[u8; 32]>,
    kilit: Mutex<()>,
}

impl Gecmis {
    pub fn new(dir: PathBuf, anahtar: [u8; 32]) -> Gecmis {
        Gecmis { dir, anahtar: Zeroizing::new(anahtar), kilit: Mutex::new(()) }
    }

    /// Konuşmanın kimliği. `gizli`: odanın adı ve parolası ya da ekibin kimliği (geri çıkarılamaz).
    pub fn kimlik(&self, tur: &str, gizli: &str) -> String {
        let mut h = Sha256::new();
        h.update(&self.anahtar[..]);
        h.update(format!("konusma\0{tur}\0{gizli}"));
        hex(&h.finalize()[..8])
    }

    fn yol(&self, id: &str, uzanti: &str) -> PathBuf {
        self.dir.join(format!("{id}.{uzanti}"))
    }

    fn ekle(&self, id: &str, k: &Konusma, kayit: Kayit) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut f = OpenOptions::new().create(true).append(true).open(self.yol(id, "g"))?;
        let mut b = Vec::new();
        if f.metadata()?.len() == 0 {
            b.extend(self.cerceve(id, &Kayit::Bas(k.clone())));
        }
        b.extend(self.cerceve(id, &kayit));
        f.write_all(&b)
    }

    fn cerceve(&self, id: &str, k: &Kayit) -> Vec<u8> {
        let v = kasa::kapat(&self.anahtar, id.as_bytes(), &serde_json::to_vec(k).unwrap_or_default());
        [&(v.len() as u32).to_le_bytes()[..], &v].concat()
    }

    pub fn mesaj(&self, id: &str, k: &Konusma, s: Satir) -> io::Result<()> {
        let _g = self.kilit.lock().unwrap();
        self.ekle(id, k, Kayit::Mesaj(s))
    }

    /// Yazılmış bir mesaja tepki. Konuşma saklanmıyorsa tepkisi de saklanmaz.
    pub fn tepki(&self, id: &str, k: &Konusma, t: &Tepki) -> io::Result<()> {
        let _g = self.kilit.lock().unwrap();
        if self.var(id) { self.ekle(id, k, Kayit::Tepki(t.clone())) } else { Ok(()) }
    }

    /// Mesajı yazılmış bir dosyanın içeriğini saklar.
    pub fn dosya(&self, id: &str, k: &Konusma, dosya: &str, kaynak: &Path) -> io::Result<()> {
        if std::fs::metadata(kaynak)?.len() > DOSYA_EN_COK {
            return Ok(());
        }
        self.icerik(id, k, dosya, &mut File::open(kaynak)?.take(DOSYA_EN_COK))
    }

    /// Şifreli bir kopya yazar, adını verir.
    fn kopyala(&self, kaynak: &mut impl Read) -> io::Result<String> {
        let kopya = hex(&random_bytes::<8>());
        let yol = self.yol(&kopya, "d");
        std::fs::create_dir_all(&self.dir)?;
        let mut yaz = || -> io::Result<()> {
            let dk = Zeroizing::new(random_bytes::<32>());
            let mut f = File::create(&yol)?;
            f.write_all(&kasa::kapat(&self.anahtar, kopya.as_bytes(), &dk[..]))?;
            let mut y = Yazici::new(io::BufWriter::with_capacity(1 << 20, f), &dk)?;
            io::copy(kaynak, &mut y)?;
            y.bitir()?.flush()
        };
        yaz().inspect_err(|_| self.birak(&kopya)).map(|_| kopya)
    }

    /// `dosya` gibi, içeriği bellekten ya da başka bir yerden okuyarak. Aynı içeriğin (ör. aynı çıkartma) kopyası varsa
    /// yenisi yazılmaz.
    pub fn icerik(&self, id: &str, k: &Konusma, dosya: &str, kaynak: &mut impl Read) -> io::Result<()> {
        // Büyük dosya kopyalanırken kilit tutulmaz. Bu arada konuşma silindiyse kopya da silinir.
        let kopya = self.kopyala(kaynak)?;
        let _g = self.kilit.lock().unwrap();
        let satirlar = self.oku_ic(id).map(|o| o.satirlar).unwrap_or_default();
        let ayni: Vec<bool> = satirlar.iter().filter(|m| m.dosya.as_ref().is_some_and(|d| d.id == dosya)).map(|m| m.kopya.is_some()).collect();
        let sonuc = if ayni.contains(&true) {
            self.birak(&kopya);
            return Ok(());
        } else if ayni.is_empty() {
            Err(io::Error::other("mesaj silinmiş"))
        } else {
            self.ekle(id, k, Kayit::Kopya { dosya: dosya.into(), kopya: kopya.clone() })
        };
        if sonuc.is_err() {
            self.birak(&kopya);
        }
        sonuc
    }

    /// Konuşmada yazan birinin fotoğrafını saklar. Konuşma saklanmıyorsa fotoğrafı da saklanmaz.
    pub fn foto(&self, id: &str, kimden: &str, veri: &[u8]) -> io::Result<()> {
        let ozet = hex(&Sha256::digest(veri)[..8]);
        let _g = self.kilit.lock().unwrap();
        let Some(o) = self.oku_ic(id) else { return Ok(()) };
        let eski = o.fotolar.get(kimden);
        if eski.is_some_and(|f| f.0 == ozet) {
            return Ok(());
        }
        let var = o.fotolar.values().find(|f| f.0 == ozet).map(|f| f.1.clone());
        let kopya = var.clone().map_or_else(|| self.kopyala(&mut &veri[..]), Ok)?;
        self.ekle(id, &o.konusma, Kayit::Foto { kimden: kimden.into(), ozet, kopya: kopya.clone() }).inspect_err(|_| {
            if var.is_none() {
                self.birak(&kopya);
            }
        })?;
        // Yerine yenisi gelenin kopyası, başkası da kullanmıyorsa kalmaz.
        if let Some((_, k)) = eski.filter(|e| o.fotolar.values().filter(|f| f.1 == e.1).count() == 1) {
            self.birak(k);
        }
        Ok(())
    }

    /// Bu konuşma saklanıyor mu
    pub fn var(&self, id: &str) -> bool {
        self.yol(id, "g").exists()
    }

    /// Konuşmalardan bağımsız bir içerik saklar (ör. kullanıcının çıkartması); `dosya_oku` ile okunur.
    pub fn koy(&self, veri: &[u8]) -> io::Result<String> {
        self.kopyala(&mut &veri[..])
    }

    /// Kopyayı geri getirilemeyecek biçimde siler.
    pub fn birak(&self, kopya: &str) {
        if gecerli_kimlik(kopya).is_ok() {
            let _ = karala_sil(&self.yol(kopya, "d"), ANAHTAR_BOY as u64);
        }
    }

    fn oku_ic(&self, id: &str) -> Option<Okunan> {
        let b = std::fs::read(self.yol(id, "g")).ok()?;
        let (mut bas, mut satir, mut fotolar) = (None, Vec::<Satir>::new(), BTreeMap::new());
        // Dosya kimliği → kopyası. Aynı içerik (ör. aynı çıkartma) birkaç mesajda geçebilir.
        let mut kopyalar = HashMap::<String, String>::new();
        // Tepki, mesajından önce gelmiş olabilir.
        let mut tepkiler = Vec::<Tepki>::new();
        // Ekip sohbetinin aynı mesajı iki kez yazılmış olabilir.
        let mut gorulen = HashSet::<(String, u64)>::new();
        let mut p = 0;
        while let Some(n) = b.get(p..p + 4) {
            let n = u32::from_le_bytes(n.try_into().unwrap()) as usize;
            // Yarım kalmış ya da bozuk kayıt atlanır, gerisi okunmaya devam eder.
            let Some(v) = b.get(p + 4..(p + 4).saturating_add(n)) else { break };
            p += 4 + n;
            match kasa::ac(&self.anahtar, id.as_bytes(), v).and_then(|v| serde_json::from_slice(&v).ok()) {
                Some(Kayit::Bas(k)) => bas = Some(k),
                Some(Kayit::Mesaj(s)) => {
                    if s.paket.is_some() && !gorulen.insert((s.kimden.clone(), s.zaman)) {
                        continue;
                    }
                    if let (Some(d), Some(k)) = (&s.dosya, &s.kopya) {
                        kopyalar.insert(d.id.clone(), k.clone());
                    }
                    satir.push(s);
                }
                Some(Kayit::Kopya { dosya, kopya }) => drop(kopyalar.insert(dosya, kopya)),
                Some(Kayit::Tepki(t)) => tepkiler.push(t),
                Some(Kayit::Foto { kimden, ozet, kopya }) => drop(fotolar.insert(kimden, (ozet, kopya))),
                None => {}
            }
        }
        if !tepkiler.is_empty() {
            let yerler: HashMap<(String, u64), usize> = satir.iter().enumerate().map(|(i, s)| ((s.kimden.clone(), s.zaman), i)).collect();
            for t in tepkiler {
                if let Some(i) = yerler.get(&(t.kimden.clone(), t.zaman)) {
                    t.uygula(&mut satir[*i].tepkiler);
                }
            }
        }
        let duruyor = |k: &String| gecerli_ad(&format!("{k}.d")) && self.yol(k, "d").exists();
        for s in &mut satir {
            if s.kopya.is_none() {
                s.kopya = s.dosya.as_ref().and_then(|d| kopyalar.get(&d.id).cloned());
            }
            s.kopya = s.kopya.take().filter(duruyor);
        }
        fotolar.retain(|_, f| duruyor(&f.1));
        let konusma: Konusma = bas?;
        if konusma.tur == "ekip" {
            satir.sort_by_key(Satir::sira); // geç ulaşan eski mesajlar
        }
        Some(Okunan { konusma, satirlar: satir, fotolar })
    }

    /// Konuşmanın bütün mesajları (eskiden yeniye)
    pub fn oku(&self, id: &str) -> Result<(Konusma, Vec<Satir>), String> {
        self.oku_fotolu(id).map(|(k, s, _)| (k, s))
    }

    /// `oku` gibi; yazanların saklanan fotoğraflarıyla birlikte (kimden → kopyası)
    pub fn oku_fotolu(&self, id: &str) -> Result<(Konusma, Vec<Satir>, HashMap<String, String>), String> {
        gecerli_kimlik(id)?;
        let _g = self.kilit.lock().unwrap();
        let o = self.oku_ic(id).ok_or("Konuşma bulunamadı")?;
        Ok((o.konusma, o.satirlar, o.fotolar.into_iter().map(|(k, f)| (k, f.1)).collect()))
    }

    /// Klasördeki geçmiş dosyaları (dışa aktarma için)
    pub fn dosyalar(&self) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return vec![] };
        rd.flatten().filter(|e| e.file_name().to_str().is_some_and(gecerli_ad)).map(|e| e.path()).collect()
    }

    fn konusmalar(&self) -> Vec<String> {
        self.dosyalar().iter().filter(|p| p.extension().is_some_and(|e| e == "g")).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect()
    }

    /// Konuşmalar, en son yazışılan başta
    pub fn liste(&self) -> Vec<Ozet> {
        let _g = self.kilit.lock().unwrap();
        let boy = |p: PathBuf| std::fs::metadata(p).map_or(0, |m| m.len());
        let mut v: Vec<Ozet> = self
            .konusmalar()
            .into_iter()
            .filter_map(|id| {
                let o = self.oku_ic(&id)?;
                let boyut = boy(self.yol(&id, "g")) + o.kopyalar().iter().map(|c| boy(self.yol(c, "d"))).sum::<u64>();
                Some(Ozet { son: o.satirlar.last().map_or(0, Satir::sira), adet: o.satirlar.len(), tur: o.konusma.tur, ad: o.konusma.ad, id, boyut })
            })
            .collect();
        v.sort_by_key(|o| std::cmp::Reverse(o.son));
        v
    }

    pub fn boyut(&self) -> u64 {
        self.dosyalar().iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum()
    }

    fn sil_dosya(&self, yol: &Path) -> bool {
        let en_cok = if yol.extension().is_some_and(|e| e == "d") { ANAHTAR_BOY as u64 } else { u64::MAX };
        !yol.exists() || karala_sil(yol, en_cok).is_ok() || !yol.exists()
    }

    fn sonuc(tamam: bool) -> Result<(), String> {
        tamam.then_some(()).ok_or_else(|| "Bazı dosyalar silinemedi; GOS'u yeniden açıp tekrar dene".into())
    }

    /// Bir konuşmayı dosyalarıyla birlikte siler.
    pub fn sil(&self, id: &str) -> Result<(), String> {
        gecerli_kimlik(id)?;
        let _g = self.kilit.lock().unwrap();
        let mut tamam = true;
        for c in self.oku_ic(id).map(|o| o.kopyalar()).unwrap_or_default() {
            tamam &= self.sil_dosya(&self.yol(&c, "d"));
        }
        Self::sonuc(self.sil_dosya(&self.yol(id, "g")) && tamam)
    }

    /// Bütün geçmişi (`yalniz_dosyalar`: yalnızca dosya kopyalarını, mesajlar kalır) siler. `korunan`: `koy` ile saklananlar
    pub fn temizle(&self, yalniz_dosyalar: bool, korunan: &HashSet<String>) -> Result<(), String> {
        let _g = self.kilit.lock().unwrap();
        let mut tamam = true;
        for p in self.dosyalar() {
            let kopya = p.extension().is_some_and(|e| e == "d");
            if kopya && p.file_stem().and_then(|a| a.to_str()).is_some_and(|a| korunan.contains(a)) {
                continue;
            }
            if !yalniz_dosyalar || kopya {
                tamam &= self.sil_dosya(&p);
            }
        }
        if !yalniz_dosyalar {
            let _ = std::fs::remove_dir(&self.dir);
        }
        Self::sonuc(tamam)
    }

    /// `once` zamanından (ms) eski mesajları ve dosyalarını siler.
    pub fn buda(&self, once: u64) {
        let _g = self.kilit.lock().unwrap();
        for id in self.konusmalar() {
            let Some(mut o) = self.oku_ic(&id) else { continue };
            if o.satirlar.iter().all(|m| m.sira() >= once) {
                continue;
            }
            let eski = o.kopyalar();
            o.satirlar.retain(|m| m.sira() >= once);
            let yazanlar: HashSet<&String> = o.satirlar.iter().map(|m| &m.kimden).collect();
            o.fotolar.retain(|k, _| yazanlar.contains(k));
            let kalan = o.kopyalar();
            let yol = self.yol(&id, "g");
            if o.satirlar.is_empty() {
                self.sil_dosya(&yol);
            } else {
                let mut b = self.cerceve(&id, &Kayit::Bas(o.konusma));
                for m in o.satirlar {
                    b.extend(self.cerceve(&id, &Kayit::Mesaj(m)));
                }
                for (kimden, (ozet, kopya)) in o.fotolar {
                    b.extend(self.cerceve(&id, &Kayit::Foto { kimden, ozet, kopya }));
                }
                let yeni = self.dir.join(format!("{id}.yeni"));
                if std::fs::write(&yeni, b).is_err() || !self.sil_dosya(&yol) || std::fs::rename(&yeni, &yol).is_err() {
                    continue;
                }
            }
            for c in eski.difference(&kalan) {
                self.sil_dosya(&self.yol(c, "d"));
            }
        }
    }

    /// Saklanan dosyanın içeriğini `hedef`e yazar.
    pub fn dosya_oku(&self, kopya: &str, hedef: &mut impl Write) -> Result<(), String> {
        gecerli_kimlik(kopya)?;
        let mut f = File::open(self.yol(kopya, "d")).map_err(|_| "Dosyanın kopyası artık yok")?;
        let mut b = [0u8; ANAHTAR_BOY];
        let bozuk = "Dosyanın kopyası bozuk";
        f.read_exact(&mut b).map_err(|_| bozuk)?;
        let dk = kasa::ac(&self.anahtar, kopya.as_bytes(), &b).and_then(|v| <[u8; 32]>::try_from(v).ok()).map(Zeroizing::new).ok_or(bozuk)?;
        let mut o = Okuyucu::new(io::BufReader::with_capacity(1 << 20, f), &dk).map_err(|_| bozuk)?;
        io::copy(&mut o, hedef).map(|_| ()).map_err(|e| if e.kind() == io::ErrorKind::InvalidData { bozuk.into() } else { format!("Dosya kaydedilemedi: {e}") })
    }

    pub fn dosya_boyu(&self, kopya: &str) -> u64 {
        if gecerli_kimlik(kopya).is_err() {
            return 0;
        }
        std::fs::metadata(self.yol(kopya, "d")).map_or(0, |m| m.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn satir(zaman: u64, metin: Option<&str>, dosya: Option<&str>) -> Satir {
        Satir {
            metin: metin.map(Into::into),
            dosya: dosya.map(|d| DosyaBilgi { id: d.into(), ad: "resim.png".into(), boyut: 5, mime: "image/png".into(), gorsel: true, ozel: None }),
            ..Satir::yeni("00000000000000ff", "Ayla", false, zaman)
        }
    }

    /// Yazanların fotoğrafları: aynısı bir kez saklanır, değişenin eskisi silinir; mesajı kalmayanınki budanır.
    #[test]
    fn fotograflar() {
        let k = crate::kasa::tests::klasor("gecmis-foto");
        let g = Gecmis::new(k.join("GOS-history"), [7; 32]);
        let id = g.kimlik("oda", "1");
        let konu = Konusma { tur: "oda".into(), ad: "Oda".into() };
        g.foto(&id, "a", b"foto").unwrap();
        assert!(!g.var(&id) && g.dosyalar().is_empty(), "saklanmayan konuşmanın fotoğrafı da saklanmaz");
        let yazan = |k: &str, z: u64| Satir { kimden: k.into(), ..satir(z, Some("x"), None) };
        for (kim, z) in [("a", 10), ("b", 20), ("c", 30)] {
            g.mesaj(&id, &konu, yazan(kim, z)).unwrap();
        }
        // "b" ile "c": aynı kişinin iki görüşmedeki kimliği
        for (kim, f) in [("a", b"foto-a"), ("b", b"foto-b"), ("c", b"foto-b"), ("a", b"foto-a")] {
            g.foto(&id, kim, f).unwrap();
        }
        assert_eq!(g.dosyalar().len(), 3);
        let oku = |kim: &str| {
            let mut b = vec![];
            g.dosya_oku(g.oku_fotolu(&id).unwrap().2.get(kim)?, &mut b).unwrap();
            Some(b)
        };
        assert_eq!((oku("a").unwrap(), oku("c").unwrap(), oku("d")), (b"foto-a".to_vec(), b"foto-b".to_vec(), None));
        g.foto(&id, "a", b"yeni-a").unwrap();
        g.foto(&id, "b", b"yeni-b").unwrap();
        assert_eq!((oku("a").unwrap(), oku("b").unwrap(), oku("c").unwrap()), (b"yeni-a".to_vec(), b"yeni-b".to_vec(), b"foto-b".to_vec()));
        assert_eq!(g.dosyalar().len(), 4, "a'nın eskisi gitti, b'ninki c'de duruyor");
        assert!(g.liste()[0].boyut > g.dosyalar().iter().map(|p| p.metadata().unwrap().len()).max().unwrap());
        g.buda(20);
        assert_eq!((oku("a"), oku("b").unwrap(), g.dosyalar().len()), (None, b"yeni-b".to_vec(), 3));
        g.temizle(true, &HashSet::new()).unwrap();
        assert!(oku("b").is_none() && g.oku(&id).unwrap().1.len() == 2);
        g.foto(&id, "b", b"yeni-b").unwrap();
        assert!(oku("b").is_some());
        g.sil(&id).unwrap();
        assert!(g.dosyalar().is_empty());
        let _ = std::fs::remove_dir_all(k);
    }

    #[test]
    fn yaz_oku_temizle() {
        let k = crate::kasa::tests::klasor("gecmis");
        let g = Gecmis::new(k.join("GOS-history"), [7; 32]);
        assert!(g.liste().is_empty());
        let (a, b) = (g.kimlik("ekip", "1"), g.kimlik("oda", "1"));
        assert_ne!(a, b);
        let (ka, kb) = (Konusma { tur: "ekip".into(), ad: "Gece".into() }, Konusma { tur: "oda".into(), ad: "Oda".into() });
        for i in 0..50 {
            g.mesaj(&a, &ka, satir(1000 + i, Some("merhaba dünya"), None)).unwrap();
        }
        g.mesaj(&b, &kb, satir(5000, None, Some("f1"))).unwrap();
        let resim = k.join("resim.png");
        let veri: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect();
        std::fs::write(&resim, &veri).unwrap();
        g.dosya(&b, &kb, "f1", &resim).unwrap();
        assert!(g.dosya(&b, &kb, "olmayan", &resim).is_err());
        assert_eq!(g.dosyalar().len(), 3, "sahipsiz kopya kalmamalı");

        // Diskte düz metin yok; adlar da konuşmayı söylemiyor
        for p in g.dosyalar() {
            let h = std::fs::read(&p).unwrap();
            assert!(!h.windows(7).any(|w| w == b"merhaba") && !h.windows(4).any(|w| w == b"Gece"));
        }
        let l = g.liste();
        assert_eq!((l.len(), l[0].ad.as_str(), l[1].adet), (2, "Oda", 50));
        assert!(l[0].boyut > 300_000);
        let (kk, s) = g.oku(&b).unwrap();
        assert_eq!(kk, kb);
        let kopya = s[0].kopya.clone().unwrap();
        let mut o = vec![];
        g.dosya_oku(&kopya, &mut o).unwrap();
        assert_eq!(o, veri);
        assert!(g.dosya_oku("../../../x", &mut vec![]).is_err() && g.oku("..\\x").is_err());
        assert!(Gecmis::new(k.join("GOS-history"), [8; 32]).liste().is_empty(), "başka anahtarla açılmaz");

        // Yarım kalmış son kayıt (elektrik kesintisi) öncekileri etkilemez
        OpenOptions::new().append(true).open(g.yol(&a, "g")).unwrap().write_all(&[90, 0, 0, 0, 1, 2]).unwrap();
        assert_eq!(g.oku(&a).unwrap().1.len(), 50);

        g.buda(1040);
        assert_eq!(g.oku(&a).unwrap().1.len(), 10);
        g.mesaj(&a, &ka, satir(9000, Some("sonra"), None)).unwrap();
        assert_eq!(g.oku(&a).unwrap().1.len(), 11);
        g.temizle(true, &HashSet::new()).unwrap();
        assert!(g.oku(&b).unwrap().1[0].kopya.is_none() && g.liste().len() == 2);
        g.dosya(&b, &kb, "f1", &resim).unwrap();
        g.sil(&b).unwrap();
        assert!(g.oku(&b).is_err() && g.dosyalar().len() == 1);

        // Aynı içerik iki mesajda: bir kez saklanır, eskisi budanınca durur. Tepki, mesajından önce de gelebilir.
        let t = |z: u64, e: &str, an: u64| Tepki { kimden: "00000000000000ff".into(), zaman: z, kim: "a".into(), ad: "A".into(), benim: false, e: e.into(), an };
        g.tepki(&b, &kb, &t(7000, "👍", 1)).unwrap();
        assert!(g.oku(&b).is_err(), "saklanmayan konuşmanın tepkisi");
        g.mesaj(&b, &kb, satir(6000, None, Some("f2"))).unwrap();
        g.icerik(&b, &kb, "f2", &mut &veri[..1000]).unwrap();
        g.tepki(&b, &kb, &t(7000, "👍", 1)).unwrap();
        g.tepki(&b, &kb, &t(7000, "😂", 3)).unwrap();
        g.tepki(&b, &kb, &t(7000, "❤️", 2)).unwrap();
        g.mesaj(&b, &kb, satir(7000, None, Some("f2"))).unwrap();
        let s = g.oku(&b).unwrap().1;
        assert!(s[0].kopya.is_some() && s[0].kopya == s[1].kopya);
        assert_eq!(s[1].tepkiler.iter().map(|t| t.e.as_str()).collect::<Vec<_>>(), ["😂"], "sonraki tepki geçerlidir");
        g.buda(6500);
        let s = g.oku(&b).unwrap().1;
        assert_eq!((s.len(), s[0].tepkiler.len()), (1, 1));
        let mut o = vec![];
        g.dosya_oku(s[0].kopya.as_ref().unwrap(), &mut o).unwrap();
        assert_eq!(o, veri[..1000]);
        let once = g.dosyalar().len();
        g.icerik(&b, &kb, "f2", &mut &veri[..1000]).unwrap();
        assert_eq!(g.dosyalar().len(), once, "aynı içerik ikinci kez saklanmaz");

        // Konuşmalardan bağımsız içerik: geçmiş temizlenince durur
        let c = g.koy(b"cikartma").unwrap();
        g.temizle(false, &HashSet::from([c.clone()])).unwrap();
        let mut o = vec![];
        g.dosya_oku(&c, &mut o).unwrap();
        assert!(o == b"cikartma" && g.liste().is_empty());
        g.birak(&c);
        g.birak("../x");
        assert!(g.dosya_oku(&c, &mut o).is_err());

        // Ekip sohbeti: geç ulaşan eski mesaj yerine oturur, iki kez yazılan bir kez görünür
        let e = |z: u64, geldi: Option<u64>| Satir { geldi, paket: Some("00".into()), ..satir(z, Some("x"), None) };
        for s in [e(10, None), e(30, None), e(20, None), e(30, None), e(99, Some(25))] {
            g.mesaj(&a, &ka, s).unwrap();
        }
        assert_eq!(g.oku(&a).unwrap().1.iter().map(|s| s.zaman).collect::<Vec<_>>(), [10, 20, 99, 30]);
        g.temizle(false, &HashSet::new()).unwrap();
        assert!(g.liste().is_empty() && !k.join("GOS-history").exists());
        let _ = std::fs::remove_dir_all(k);
    }
}
