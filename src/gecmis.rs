//! Sohbet geçmişi: isteğe bağlı, yalnızca bu bilgisayarda, şifreli.
//!
//! Klasörde her konuşma bir `<kimlik>.g`, saklanan her dosya bir `<kimlik>.d` olur. Adları hangi konuşma olduğunu
//! söylemez. `.g` sonuna eklenen kayıtlardan oluşur: `[uzunluk 4][şifreli JSON]`. `.d` dosyasının kendi rastgele
//! anahtarı başındadır; silerken yalnızca o kısmın üstüne yazmak büyük dosyayı da okunamaz kılar.

use crate::chat::{DosyaBilgi, Mesaj};
use crate::kasa::{self, hex, karala_sil, Okuyucu, Yazici};
use crate::keyring::random_bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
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
}

impl From<&Mesaj> for Satir {
    fn from(m: &Mesaj) -> Satir {
        Satir { kimden: m.kimden.clone(), ad: m.ad.clone(), benim: m.benim, zaman: m.zaman, metin: m.metin.clone(), dosya: m.dosya.clone(), kopya: None }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Kayit {
    Bas(Konusma),
    Mesaj(Satir),
    /// Daha önce yazılmış bir dosya mesajının kopyası hazır
    Kopya { dosya: String, kopya: String },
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

    /// Mesajı yazılmış bir dosyanın içeriğini saklar.
    pub fn dosya(&self, id: &str, k: &Konusma, dosya: &str, kaynak: &Path) -> io::Result<()> {
        if std::fs::metadata(kaynak)?.len() > DOSYA_EN_COK {
            return Ok(());
        }
        let kopya = hex(&random_bytes::<8>());
        let yol = self.yol(&kopya, "d");
        std::fs::create_dir_all(&self.dir)?;
        let yaz = || -> io::Result<()> {
            let dk = Zeroizing::new(random_bytes::<32>());
            let mut f = File::create(&yol)?;
            f.write_all(&kasa::kapat(&self.anahtar, kopya.as_bytes(), &dk[..]))?;
            let mut y = Yazici::new(io::BufWriter::with_capacity(1 << 20, f), &dk)?;
            io::copy(&mut File::open(kaynak)?.take(DOSYA_EN_COK), &mut y)?;
            y.bitir()?.flush()
        };
        // Büyük dosya kopyalanırken kilit tutulmaz. Bu arada konuşma silindiyse kopya da silinir.
        let mut sonuc = yaz();
        let _g = self.kilit.lock().unwrap();
        if sonuc.is_ok() {
            sonuc = match self.oku_ic(id) {
                Some((_, s)) if s.iter().any(|m| m.dosya.as_ref().is_some_and(|d| d.id == dosya)) => {
                    self.ekle(id, k, Kayit::Kopya { dosya: dosya.into(), kopya: kopya.clone() })
                }
                _ => Err(io::Error::other("mesaj silinmiş")),
            };
        }
        if sonuc.is_err() {
            let _ = karala_sil(&yol, ANAHTAR_BOY as u64);
        }
        sonuc
    }

    fn oku_ic(&self, id: &str) -> Option<(Konusma, Vec<Satir>)> {
        let b = std::fs::read(self.yol(id, "g")).ok()?;
        let (mut bas, mut satir, mut dosyalar) = (None, Vec::<Satir>::new(), HashMap::<String, usize>::new());
        let mut p = 0;
        while let Some(n) = b.get(p..p + 4) {
            let n = u32::from_le_bytes(n.try_into().unwrap()) as usize;
            // Yarım kalmış ya da bozuk kayıt atlanır, gerisi okunmaya devam eder.
            let Some(v) = b.get(p + 4..(p + 4).saturating_add(n)) else { break };
            p += 4 + n;
            match kasa::ac(&self.anahtar, id.as_bytes(), v).and_then(|v| serde_json::from_slice(&v).ok()) {
                Some(Kayit::Bas(k)) => bas = Some(k),
                Some(Kayit::Mesaj(s)) => {
                    if let Some(d) = &s.dosya {
                        dosyalar.insert(d.id.clone(), satir.len());
                    }
                    satir.push(s);
                }
                Some(Kayit::Kopya { dosya, kopya }) => {
                    if let Some(i) = dosyalar.get(&dosya) {
                        satir[*i].kopya = Some(kopya);
                    }
                }
                None => {}
            }
        }
        for s in &mut satir {
            if s.kopya.as_ref().is_some_and(|k| !gecerli_ad(&format!("{k}.d")) || !self.yol(k, "d").exists()) {
                s.kopya = None;
            }
        }
        Some((bas?, satir))
    }

    /// Konuşmanın bütün mesajları (eskiden yeniye)
    pub fn oku(&self, id: &str) -> Result<(Konusma, Vec<Satir>), String> {
        gecerli_kimlik(id)?;
        let _g = self.kilit.lock().unwrap();
        self.oku_ic(id).ok_or_else(|| "Konuşma bulunamadı".into())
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
                let (k, s) = self.oku_ic(&id)?;
                let boyut = boy(self.yol(&id, "g")) + s.iter().filter_map(|m| m.kopya.as_ref()).map(|c| boy(self.yol(c, "d"))).sum::<u64>();
                Some(Ozet { son: s.last().map_or(0, |m| m.zaman), adet: s.len(), tur: k.tur, ad: k.ad, id, boyut })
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
        for c in self.oku_ic(id).map(|(_, s)| s).unwrap_or_default().iter().filter_map(|m| m.kopya.as_ref()) {
            tamam &= self.sil_dosya(&self.yol(c, "d"));
        }
        Self::sonuc(self.sil_dosya(&self.yol(id, "g")) && tamam)
    }

    /// Bütün geçmişi (`yalniz_dosyalar`: yalnızca dosya kopyalarını, mesajlar kalır) siler.
    pub fn temizle(&self, yalniz_dosyalar: bool) -> Result<(), String> {
        let _g = self.kilit.lock().unwrap();
        let mut tamam = true;
        for p in self.dosyalar() {
            if !yalniz_dosyalar || p.extension().is_some_and(|e| e == "d") {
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
            let Some((k, s)) = self.oku_ic(&id) else { continue };
            if s.iter().all(|m| m.zaman >= once) {
                continue;
            }
            let (kalan, giden): (Vec<_>, Vec<_>) = s.into_iter().partition(|m| m.zaman >= once);
            let yol = self.yol(&id, "g");
            if kalan.is_empty() {
                self.sil_dosya(&yol);
            } else {
                let mut b = self.cerceve(&id, &Kayit::Bas(k));
                for m in kalan {
                    b.extend(self.cerceve(&id, &Kayit::Mesaj(m)));
                }
                let yeni = self.dir.join(format!("{id}.yeni"));
                if std::fs::write(&yeni, b).is_err() || !self.sil_dosya(&yol) || std::fs::rename(&yeni, &yol).is_err() {
                    continue;
                }
            }
            for c in giden.iter().filter_map(|m| m.kopya.as_ref()) {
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
            kimden: "00000000000000ff".into(),
            ad: "Ayla".into(),
            benim: false,
            zaman,
            metin: metin.map(Into::into),
            dosya: dosya.map(|d| DosyaBilgi { id: d.into(), ad: "resim.png".into(), boyut: 5, mime: "image/png".into(), gorsel: true }),
            kopya: None,
        }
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
        g.temizle(true).unwrap();
        assert!(g.oku(&b).unwrap().1[0].kopya.is_none() && g.liste().len() == 2);
        g.dosya(&b, &kb, "f1", &resim).unwrap();
        g.sil(&b).unwrap();
        assert!(g.oku(&b).is_err() && g.dosyalar().len() == 1);
        g.temizle(false).unwrap();
        assert!(g.liste().is_empty() && !k.join("GOS-history").exists());
        let _ = std::fs::remove_dir_all(k);
    }
}
