//! Sponsor listesinin biçimi ve denetimleri. Hem uygulama (`sponsor.rs`) hem imzalama aracı
//! (`examples/imzala.rs`) kullanır; Tauri'ye bağlı değildir.

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::imza::hex_coz;

pub const KADEMELER: [&str; 3] = ["altin", "gumus", "bronz"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sponsor {
    pub kademe: String,
    pub ad: String,
    pub baglanti: String,
    /// `sponsorlar/` klasöründeki dosya adı
    pub gorsel: String,
    /// Görselin SHA-256 özeti (hex)
    pub ozet: String,
    /// Sponsorluğun başladığı gün (YYYY-AA-GG); yalnızca SPONSORS.md için
    #[serde(default)]
    pub baslangic: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Liste {
    /// İmzalandığı an (Unix saniyesi); daha eskisi kabul edilmez
    pub surum: u64,
    pub sponsorlar: Vec<Sponsor>,
}

/// İmzalanan metin: amaç + listenin baytları
pub fn metin(json: &[u8]) -> Vec<u8> {
    let mut m = b"ghost50cr4735-sponsor-1\n".to_vec();
    m.extend_from_slice(json);
    m
}

pub fn dogrula(acik: &str, imza: &str, json: &[u8]) -> bool {
    let (Some(a), Some(i)) = (hex_coz::<32>(acik), hex_coz::<64>(imza)) else { return false };
    let Ok(k) = VerifyingKey::from_bytes(&a) else { return false };
    k.verify_strict(&metin(json), &Signature::from_bytes(&i)).is_ok()
}

/// Bağlantı: yalnızca https, kullanıcı adı/parola ya da port yok; dönen değer sitenin adı.
pub fn site(url: &str) -> Option<String> {
    let kalan = url.strip_prefix("https://")?;
    if url.len() > 300 || url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}')) {
        return None;
    }
    let host = kalan.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let gecerli = !host.is_empty()
        && host.len() <= 100
        && host.contains('.')
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-']);
    gecerli.then(|| host.strip_prefix("www.").unwrap_or(&host).to_string())
}

/// Görsel dosya adı: küçük harf, rakam ve tire; png, jpg ya da webp
pub fn gorsel_adi_gecerli(ad: &str) -> bool {
    let Some((govde, uzanti)) = ad.rsplit_once('.') else { return false };
    !govde.is_empty()
        && govde.len() <= 60
        && govde.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && matches!(uzanti, "png" | "jpg" | "webp")
}

pub fn tur(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Listenin kendisi geçerli mi (imzadan bağımsız denetimler)
pub fn denetle(l: &Liste) -> Result<(), String> {
    if l.sponsorlar.len() > KADEMELER.len() {
        return Err("en fazla 3 sponsor olabilir".into());
    }
    for (i, s) in l.sponsorlar.iter().enumerate() {
        if !KADEMELER.contains(&s.kademe.as_str()) {
            return Err(format!("bilinmeyen kademe: {}", s.kademe));
        }
        if l.sponsorlar[..i].iter().any(|o| o.kademe == s.kademe) {
            return Err(format!("{} kademesi iki kez var", s.kademe));
        }
        if s.ad.trim().is_empty() || s.ad.chars().count() > 40 || s.ad.chars().any(char::is_control) {
            return Err(format!("geçersiz ad: {:?}", s.ad));
        }
        if site(&s.baglanti).is_none() {
            return Err(format!("geçersiz bağlantı (yalnızca https): {}", s.baglanti));
        }
        if !gorsel_adi_gecerli(&s.gorsel) {
            return Err(format!("geçersiz görsel adı: {}", s.gorsel));
        }
        if hex_coz::<32>(&s.ozet).is_none() {
            return Err(format!("geçersiz özet: {}", s.gorsel));
        }
    }
    Ok(())
}

