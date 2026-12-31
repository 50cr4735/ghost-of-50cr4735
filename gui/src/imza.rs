//! Güncelleme imzası (Ed25519).
//!
//! Özel anahtar yalnızca geliştiricinin bilgisayarındadır; GitHub'da (depo, Actions gizli değişkenleri) YOKTUR.
//! Böylece GitHub hesabı ele geçirilse bile uygulama, o anahtarla imzalanmamış bir exe'yi kurmaz.
//! İmza sürüm numarasını da kapsar: eski (açığı olan) imzalı bir exe yeni sürüm diye sunulamaz.
//! İmzalar depodaki `imzalar/v<sürüm>.sig` dosyalarıdır; `gui/examples/imzala.rs` üretir.

use ed25519_dalek::{Signature, VerifyingKey};
#[cfg(desktop)]
use sha2::{Digest, Sha256};

/// Geliştiricinin açık anahtarı (gizli değildir).
pub const ACIK_ANAHTAR: &str = include_str!("imza_acik_anahtar.txt");

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn hex_coz<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut b = [0u8; N];
    for (i, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(b)
}

/// İndirilen dosyanın özeti (telefonda dosyayı tarayıcı indirir; özeti GitHub söyler)
#[cfg(desktop)]
pub fn dosya_ozeti(yol: &std::path::Path) -> std::io::Result<[u8; 32]> {
    use std::io::Read;
    let mut f = std::fs::File::open(yol)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            return Ok(h.finalize().into());
        }
        h.update(&b[..n]);
    }
}

/// İmzalanan metin: amaç + sürüm + dosyanın SHA-256 özeti.
pub fn metin(surum: &str, ozet: &[u8; 32]) -> Vec<u8> {
    format!("ghost50cr4735-guncelleme-1\n{surum}\n{}\n", hex(ozet)).into_bytes()
}

pub fn dogrula(acik: &str, imza: &str, surum: &str, ozet: &[u8; 32]) -> bool {
    let (Some(a), Some(i)) = (hex_coz::<32>(acik), hex_coz::<64>(imza)) else { return false };
    let Ok(k) = VerifyingKey::from_bytes(&a) else { return false };
    k.verify_strict(&metin(surum, ozet), &Signature::from_bytes(&i)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn yalnizca_dogru_imza_gecer() {
        let k = SigningKey::from_bytes(&[7; 32]);
        let acik = hex(k.verifying_key().as_bytes());
        let ozet = [3u8; 32];
        let imza = hex(&k.sign(&metin("1.2.0", &ozet)).to_bytes());
        assert!(dogrula(&acik, &format!("{imza}\n"), "1.2.0", &ozet));
        // Başka sürüm (eski exe'yi yeni diye sunma), başka dosya, başka anahtar, bozuk/boş imza
        assert!(!dogrula(&acik, &imza, "1.3.0", &ozet));
        assert!(!dogrula(&acik, &imza, "1.2.0", &[4; 32]));
        let baska = hex(SigningKey::from_bytes(&[8; 32]).verifying_key().as_bytes());
        assert!(!dogrula(&baska, &imza, "1.2.0", &ozet));
        assert!(!dogrula(&acik, &imza.replace(&imza[..2], "zz"), "1.2.0", &ozet));
        assert!(!dogrula(&acik, "", "1.2.0", &ozet));
        assert!(!dogrula(&acik, "404: Not Found", "1.2.0", &ozet));
        assert!(!dogrula(&acik, &"é".repeat(64), "1.2.0", &ozet));
    }

    #[test]
    fn gomulu_anahtar_gecerli() {
        let b = hex_coz::<32>(ACIK_ANAHTAR).expect("açık anahtar 64 onaltılık basamak olmalı");
        assert!(VerifyingKey::from_bytes(&b).is_ok_and(|k| !k.is_weak()));
    }
}
