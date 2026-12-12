//! Sürüm imzalama aracı (yalnızca geliştirici için; uygulamaya girmez).
//!
//! cargo run --release -p mokoko-gui --example imzala -- anahtar        (bir kez: anahtar üretir)
//! cargo run --release -p mokoko-gui --example imzala -- 1.2.0 <exe>    (imzalar/v1.2.0.sig yazar)
//!
//! Özel anahtar `%USERPROFILE%\.ghost50-imza\ozel-anahtar.txt` dosyasındadır (GHOST50_IMZA_ANAHTARI ile değişir).
//! Depoya konmaz, kimseyle paylaşılmaz. Kaybolursa yeni sürümler uygulama içinden kurulamaz: YEDEKLE.

#[allow(dead_code)]
#[path = "../src/imza.rs"]
mod imza;

use ed25519_dalek::{Signer, SigningKey};
use std::io::Write;
use std::path::{Path, PathBuf};

fn anahtar_yolu() -> PathBuf {
    match std::env::var_os("GHOST50_IMZA_ANAHTARI") {
        Some(p) => p.into(),
        None => PathBuf::from(std::env::var_os("USERPROFILE").expect("USERPROFILE yok")).join(".ghost50-imza").join("ozel-anahtar.txt"),
    }
}

fn calis() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let kok = Path::new(env!("CARGO_MANIFEST_DIR"));
    let yol = anahtar_yolu();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["anahtar"] => {
            let k = SigningKey::from_bytes(&mokoko::keyring::random_bytes::<32>());
            if let Some(d) = yol.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            // create_new: var olan anahtarın üzerine asla yazılmaz.
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&yol).map_err(|e| format!("{}: {e}", yol.display()))?;
            writeln!(f, "{}", imza::hex(k.as_bytes())).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
            let acik = imza::hex(k.verifying_key().as_bytes());
            std::fs::write(kok.join("src/imza_acik_anahtar.txt"), format!("{acik}\n")).map_err(|e| e.to_string())?;
            println!("Özel anahtar: {} (YEDEKLE, paylaşma)\nAçık anahtar: {acik}", yol.display());
        }
        [surum, exe] => {
            let surum = surum.trim_start_matches('v');
            let metin = std::fs::read_to_string(&yol).map_err(|e| format!("{}: {e}", yol.display()))?;
            let k = SigningKey::from_bytes(&imza::hex_coz::<32>(&metin).ok_or("özel anahtar dosyası bozuk")?);
            if imza::hex(k.verifying_key().as_bytes()) != imza::ACIK_ANAHTAR.trim() {
                return Err("bu özel anahtar uygulamadaki açık anahtarla eşleşmiyor".into());
            }
            let ozet = imza::dosya_ozeti(Path::new(exe)).map_err(|e| format!("{exe}: {e}"))?;
            let s = imza::hex(&k.sign(&imza::metin(surum, &ozet)).to_bytes());
            assert!(imza::dogrula(imza::ACIK_ANAHTAR, &s, surum, &ozet));
            let d = std::env::var_os("GHOST50_IMZA_KLASORU").map(PathBuf::from).unwrap_or_else(|| kok.join("../imzalar"));
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            let c = d.join(format!("v{surum}.sig"));
            std::fs::write(&c, format!("{s}\n")).map_err(|e| e.to_string())?;
            println!("SHA-256: {}\nİmza yazıldı: {}", imza::hex(&ozet), c.display());
        }
        _ => return Err("kullanım: imzala anahtar | imzala <sürüm> <exe>".into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = calis() {
        eprintln!("Hata: {e}");
        std::process::exit(1);
    }
}
