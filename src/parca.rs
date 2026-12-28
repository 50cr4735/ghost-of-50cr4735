//! Sesli mesaj ve çıkartmaların görüşme olmadan gönderilmesi: herkese açık mesaj sunucularından, parça parça.
//!
//! Mesaj yalnızca ekin özetini (`Ek`) taşır; içeriği alan taraf parça parça ister ve bitince özetiyle denetler. Gelmeyen
//! parça başka bir sunucu üzerinden yeniden istenir. Şifreleme ve kimden isteneceği çağıranın işidir
//! (`crate::hat`, `crate::ekip`).

use crate::chat::{belki, cikartma_adi, is_image, DosyaBilgi, Ozel};
use crate::gecmis::Satir;
use crate::kasa::{hex, unhex};
use crate::saat::An;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

pub const PARCA: usize = 16 * 1024;
/// Yazının en çok karakteri
pub const YAZI_EN_COK: usize = 2000;
/// Aynı anda beklenen parça sayısı
const UCAN: usize = 4;
/// Bu sürede gelmeyen parça kaybolmuştur.
const BEKLE: Duration = Duration::from_secs(4);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ek {
    /// İçeriğin SHA-256 özeti (hex)
    pub ozet: String,
    pub boyut: u32,
    pub mime: String,
    pub ozel: Ozel,
}

impl Ek {
    pub fn yeni(veri: &[u8], mime: &str, ozel: Ozel) -> Result<Ek, String> {
        let ek = Ek { ozet: hex(&Sha256::digest(veri)), boyut: veri.len() as u32, mime: mime.into(), ozel };
        ek.gecerli().then_some(ek).ok_or_else(|| "Bu gönderilemez: çok büyük ya da biçimi desteklenmiyor.".into())
    }

    pub fn gecerli(&self) -> bool {
        self.boyut > 0 && unhex::<32>(&self.ozet).is_some() && self.ozel.gecerli(&self.mime, self.boyut.into())
    }

    /// Sohbette gösterilecek dosya bilgisi. Aynı içeriğin kimliği hep aynıdır.
    pub fn dosya(&self) -> DosyaBilgi {
        DosyaBilgi {
            id: self.ozet[..16].into(),
            ad: self.ozel.dosya_adi(&self.mime).into(),
            boyut: self.boyut.into(),
            mime: self.mime.clone(),
            gorsel: is_image(&self.mime),
            ozel: Some(self.ozel.clone()),
        }
    }
}

/// Görüşme dışında yazılan mesajın içeriği (doğrudan mesaj, ekip sohbeti)
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Icerik {
    /// Yazı. Çıkartma ve ekte, onu bilmeyen sürümde görünecek karşılığı
    #[serde(default)]
    pub metin: String,
    /// GOS'la gelen çıkartmanın adı
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cikartma: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "belki")]
    pub ek: Option<Ek>,
}

impl Icerik {
    pub fn yazi(metin: &str) -> Result<Icerik, String> {
        let metin: String = metin.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(YAZI_EN_COK).collect();
        if metin.is_empty() {
            return Err("Boş mesaj gönderilemez.".into());
        }
        Ok(Icerik { metin, ..Default::default() })
    }

    pub fn cikartma(ad: &str, emoji: &str) -> Result<Icerik, String> {
        if !cikartma_adi(ad) {
            return Err("Çıkartma bulunamadı.".into());
        }
        Ok(Icerik { cikartma: Some(ad.into()), ..Self::yazi(emoji)? })
    }

    pub fn ek(ek: Ek) -> Icerik {
        let metin = match &ek.ozel {
            Ozel::Ses { sure, .. } => format!("🎤 {}:{:02} (GOS 2.8+)", sure / 60_000, sure / 1000 % 60),
            Ozel::Cikartma => "🖼️ (GOS 2.8+)".into(),
        };
        Icerik { metin, cikartma: None, ek: Some(ek) }
    }

    /// Karşıdan gelen: tanınmayan ya da uydurma bilgiler atılır; geriye bir şey kalmazsa `None`.
    pub fn suz(self) -> Option<Icerik> {
        let i = Self::yazi(&self.metin).unwrap_or_default();
        let i = Icerik { cikartma: self.cikartma.filter(|c| cikartma_adi(c)), ek: self.ek.filter(Ek::gecerli), ..i };
        (i != Icerik::default()).then_some(i)
    }

    /// Sohbette gösterilecek satır
    pub fn satir(&self, s: Satir) -> Satir {
        let dosya = self.ek.as_ref().map(Ek::dosya);
        Satir { metin: dosya.is_none().then(|| self.metin.clone()), dosya, cikartma: self.cikartma.clone(), ..s }
    }
}

/// Göndereceğimiz eklerin içeriği (özetinden)
pub type EkFn = std::sync::Arc<dyn Fn(&str) -> Option<std::sync::Arc<Vec<u8>>> + Send + Sync>;

/// İçeriğin `i`. parçası
pub fn parca(veri: &[u8], i: u16) -> Option<&[u8]> {
    veri.chunks(PARCA).nth(i.into())
}

/// Parçaları toplanan ek
pub struct Inen {
    pub ek: Ek,
    /// İlk parçayla birlikte açılır: sırada bekleyen ekler bellek tutmaz
    veri: Vec<u8>,
    /// Parça geldi mi, en son ne zaman istendi
    parcalar: Vec<(bool, Option<An>)>,
    /// Üst üste kaç kez yanıt gelmedi
    pub bos: u32,
    /// Hangi sunucudan istendiği (bkz. `Signal::yol`)
    pub yol: usize,
}

impl Inen {
    pub fn new(ek: Ek) -> Inen {
        let adet = (ek.boyut as usize).div_ceil(PARCA);
        Inen { ek, veri: Vec::new(), parcalar: vec![(false, None); adet], bos: 0, yol: 0 }
    }

    /// Şimdi istenecek parçalar. Beklenenler gelmediyse sunucu değiştirilir.
    pub fn iste(&mut self, now: An) -> Vec<u16> {
        let mut gecikti = false;
        for (geldi, an) in &mut self.parcalar {
            if !*geldi && an.is_some_and(|a| now - a >= BEKLE) {
                *an = None;
                gecikti = true;
            }
        }
        if gecikti {
            self.bos += 1;
            self.yol += 1;
        }
        let bos_yer = UCAN.saturating_sub(self.parcalar.iter().filter(|p| !p.0 && p.1.is_some()).count());
        let istenmeyen = self.parcalar.iter_mut().enumerate().filter(|(_, p)| !p.0 && p.1.is_none());
        istenmeyen
            .take(bos_yer)
            .map(|(i, p)| {
                p.1 = Some(now);
                i as u16
            })
            .collect()
    }

    /// Beklenen parçalardan ilkinin gecikmiş sayılacağı an
    pub fn vade(&self) -> Option<An> {
        self.parcalar.iter().filter(|p| !p.0).filter_map(|p| p.1).min().map(|a| a + BEKLE)
    }

    /// İstekler boşa çıktı: beklenenler unutulur, baştan istenir.
    pub fn sifirla(&mut self) {
        self.bos = 0;
        self.parcalar.iter_mut().for_each(|p| p.1 = None);
    }

    pub fn ekle(&mut self, i: u16, v: &[u8]) {
        let (bas, boyut) = (i as usize * PARCA, self.ek.boyut as usize);
        let Some(geldi) = self.parcalar.get_mut(i as usize) else { return };
        if !geldi.0 && v.len() == (boyut - bas).min(PARCA) {
            self.veri.resize(boyut, 0);
            self.veri[bas..bas + v.len()].copy_from_slice(v);
            geldi.0 = true;
            self.bos = 0;
        }
    }

    pub fn tamam(&self) -> bool {
        self.parcalar.iter().all(|p| p.0)
    }

    /// İçerik; özeti tutmuyorsa `None`.
    pub fn bitir(self) -> Option<Vec<u8>> {
        (self.tamam() && hex(&Sha256::digest(&self.veri)) == self.ek.ozet).then_some(self.veri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icerik_suzulur() {
        let oku = |s: &str| serde_json::from_str::<Icerik>(s).unwrap().suz();
        assert_eq!(oku(r#"{"metin":" selam\u0007 "}"#).unwrap().metin, "selam");
        assert_eq!(oku(r#"{"metin":"  "}"#), None);
        assert_eq!(oku(r#"{"metin":"👋","cikartma":"../../x","ek":{"tur":"bilinmeyen"}}"#).unwrap(), Icerik::yazi("👋").unwrap());
        let c = Icerik::cikartma("selam", "👋").unwrap();
        assert_eq!(serde_json::from_str::<Icerik>(&serde_json::to_string(&c).unwrap()).unwrap().suz(), Some(c));
        let ses = crate::sesli::kodla(&vec![0.0; 48_000 * 65]).unwrap();
        let e = Icerik::ek(Ek::yeni(&ses.ogg, "audio/ogg", Ozel::Ses { sure: ses.sure, dalga: ses.dalga }).unwrap());
        assert_eq!(e.metin, "🎤 1:05 (GOS 2.8+)");
        let s = e.satir(Satir::yeni("a", "A", false, 1));
        assert!(s.metin.is_none() && s.dosya.is_some_and(|d| d.ad == "voice-message.ogg"));
        assert_eq!(serde_json::from_str::<Icerik>(&serde_json::to_string(&e).unwrap()).unwrap().suz(), Some(e));
    }

    #[test]
    fn parcalar_toplanir() {
        let veri: Vec<u8> = (0..PARCA * 5 + 100).map(|i| (i / 7) as u8).collect();
        assert!(Ek::yeni(&veri, "text/html", Ozel::Cikartma).is_err() && Ek::yeni(&[], "image/webp", Ozel::Cikartma).is_err());
        let ek = Ek::yeni(&veri, "image/webp", Ozel::Cikartma).unwrap();
        assert_eq!((ek.dosya().ad.as_str(), ek.dosya().id.len(), ek.dosya().gorsel), ("sticker.webp", 16, true));
        let mut x = Inen::new(ek.clone());
        let t = An::simdi();
        assert_eq!(x.iste(t), [0, 1, 2, 3]);
        assert!(x.iste(t).is_empty());
        x.ekle(1, parca(&veri, 1).unwrap());
        x.ekle(9, &[1]);
        x.ekle(2, b"kisa");
        assert_eq!(x.iste(t), [4]);
        // Gelmeyenler başka yoldan yeniden istenir
        assert!(x.vade() == Some(t + BEKLE) && x.yol == 0);
        assert_eq!(x.iste(t + BEKLE), [0, 2, 3, 4]);
        assert_eq!((x.yol, x.bos), (1, 1));
        for i in [0, 2, 3, 4, 5] {
            assert!(!x.tamam());
            x.ekle(i, parca(&veri, i).unwrap());
        }
        assert!(x.tamam() && x.iste(t).is_empty() && x.vade().is_none());
        assert_eq!(x.bitir().unwrap(), veri);
        assert!(parca(&veri, 6).is_none());
        // Özeti tutmayan içerik kabul edilmez
        let mut x = Inen::new(ek);
        (0..6).for_each(|i| x.ekle(i, parca(&vec![0; veri.len()], i).unwrap()));
        assert!(x.tamam() && x.bitir().is_none());
    }
}
