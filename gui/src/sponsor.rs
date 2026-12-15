//! Sponsorlar: liste GitHub'daki `sponsorlar/` klasöründen, imzalı olarak çekilir.
//!
//! Sponsorlar her hafta değişebilir; bunun için yeni sürüm çıkarmak gerekmesin diye liste exe'de değil depodadır.
//! Liste (`sponsorlar.json`) güncellemelerle aynı Ed25519 anahtarıyla imzalanır (`sponsorlar.sig`); imza tutmazsa
//! hiçbir şey gösterilmez. Böylece GitHub hesabı ele geçirilse bile parşömene sahte bir ad, görsel ya da bağlantı
//! konamaz. Görsellerin SHA-256 özetleri listededir, yani imza onları da kapsar.
//!
//! GitHub'a yalnızca parşömen açılınca ve en fazla 6 saatte bir gidilir. İndirilen liste ve görseller
//! `%LOCALAPPDATA%\com.mokoko.app\sponsorlar` klasöründe saklanır; internet yoksa son doğrulanan liste gösterilir,
//! o da yoksa arayüzdeki gömülü liste. Daha eski tarihli imzalı bir liste kabul edilmez (eski liste geri yüklenemez).
//!
//! Liste `gui/examples/imzala.rs -- sponsor` ile üretilir ve imzalanır (bkz. `sponsor.ps1`).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::imza::{hex, ACIK_ANAHTAR};
pub use crate::sponsor_liste::*;

const ADRES: &str = "https://raw.githubusercontent.com/50cr4735/ghost-of-50cr4735/main/sponsorlar/";
/// GitHub'a en fazla bu sıklıkla gidilir
const ARALIK: Duration = Duration::from_secs(6 * 3600);
const LISTE_EN_COK: u64 = 16 * 1024;
const GORSEL_EN_COK: u64 = 400 * 1024;

/// Arayüze giden hali
#[derive(Serialize, Clone)]
pub struct Gorunum {
    surum: u64,
    sponsorlar: Vec<SponsorGorunum>,
}

#[derive(Serialize, Clone)]
struct SponsorGorunum {
    kademe: String,
    ad: String,
    /// Bağlantının gittiği site (ör. instagram.com): kullanıcı nereye gideceğini görsün
    site: String,
    /// data:image/… adresi
    gorsel: String,
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn klasor(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_local_data_dir().ok()?.join("sponsorlar"))
}

/// Saklanan liste: imzası ve görselleri yeniden doğrulanır (dosyalar elle değiştirildiyse gösterilmez).
fn saklanan(d: &Path) -> Option<(Liste, Vec<Vec<u8>>)> {
    let json = std::fs::read(d.join("sponsorlar.json")).ok()?;
    let imza = std::fs::read_to_string(d.join("sponsorlar.sig")).ok()?;
    if !dogrula(ACIK_ANAHTAR, &imza, &json) {
        return None;
    }
    let l: Liste = serde_json::from_slice(&json).ok()?;
    denetle(&l).ok()?;
    let mut gorseller = Vec::new();
    for s in &l.sponsorlar {
        let b = std::fs::read(d.join(&s.gorsel)).ok()?;
        if hex(&Sha256::digest(&b)) != s.ozet.to_ascii_lowercase() || tur(&b).is_none() {
            return None;
        }
        gorseller.push(b);
    }
    Some((l, gorseller))
}

fn gorunum(l: &Liste, gorseller: &[Vec<u8>]) -> Gorunum {
    Gorunum {
        surum: l.surum,
        sponsorlar: l
            .sponsorlar
            .iter()
            .zip(gorseller)
            .map(|(s, b)| SponsorGorunum {
                kademe: s.kademe.clone(),
                ad: s.ad.clone(),
                site: site(&s.baglanti).unwrap_or_default(),
                gorsel: format!("data:{};base64,{}", tur(b).unwrap_or("image/png"), base64(b)),
            })
            .collect(),
    }
}

/// Listenin adresi. Yalnızca yerel deneme için `GHOST50_GUNCELLEME_TEST=http://127.0.0.1:PORT` verilirse
/// `PORT/sponsorlar/`'dan alınır (imza yine gerçek anahtarla doğrulanır).
fn adres() -> String {
    match std::env::var("GHOST50_GUNCELLEME_TEST") {
        Ok(t) if t.starts_with("http://127.0.0.1:") && !t.contains('@') => format!("{}/sponsorlar/", t.trim_end_matches('/')),
        _ => ADRES.into(),
    }
}

fn indir(adres: &str, en_cok: u64) -> Result<Vec<u8>, String> {
    let out = crate::guncelle::curl()
        .args(["--max-time", "20", "--max-filesize", &en_cok.to_string(), "-f"])
        .arg(adres)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.len() as u64 > en_cok {
        return Err("indirilemedi".into());
    }
    Ok(out.stdout)
}

/// GitHub'dan yeni listeyi çeker; yeni ve geçerliyse saklar.
fn yenile(d: &Path, simdiki: Option<u64>) -> Result<Option<(Liste, Vec<Vec<u8>>)>, String> {
    let kok = adres();
    let json = indir(&format!("{kok}sponsorlar.json"), LISTE_EN_COK)?;
    let imza = String::from_utf8(indir(&format!("{kok}sponsorlar.sig"), 1024)?).map_err(|_| "imza bozuk")?;
    if !dogrula(ACIK_ANAHTAR, &imza, &json) {
        return Err("sponsor listesinin imzası geçersiz".into());
    }
    let l: Liste = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    denetle(&l)?;
    if simdiki.is_some_and(|s| l.surum <= s) {
        return Ok(None);
    }
    let mut gorseller = Vec::new();
    for s in &l.sponsorlar {
        let b = indir(&format!("{kok}{}", s.gorsel), GORSEL_EN_COK)?;
        if hex(&Sha256::digest(&b)) != s.ozet.to_ascii_lowercase() || tur(&b).is_none() {
            return Err(format!("{} görseli listeyle uyuşmuyor", s.gorsel));
        }
        gorseller.push(b);
    }
    // Önce yeni dosyalar yazılır, liste ve imza en son: yarıda kalırsa eski liste geçerli kalır.
    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    for (s, b) in l.sponsorlar.iter().zip(&gorseller) {
        std::fs::write(d.join(&s.gorsel), b).map_err(|e| e.to_string())?;
    }
    std::fs::write(d.join("sponsorlar.json.yeni"), &json).map_err(|e| e.to_string())?;
    std::fs::write(d.join("sponsorlar.sig.yeni"), &imza).map_err(|e| e.to_string())?;
    std::fs::rename(d.join("sponsorlar.sig.yeni"), d.join("sponsorlar.sig")).map_err(|e| e.to_string())?;
    std::fs::rename(d.join("sponsorlar.json.yeni"), d.join("sponsorlar.json")).map_err(|e| e.to_string())?;
    // Artık listede olmayan görseller silinir
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let ad = e.file_name().to_string_lossy().to_string();
            if gorsel_adi_gecerli(&ad) && !l.sponsorlar.iter().any(|s| s.gorsel == ad) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(Some((l, gorseller)))
}

static SON_DENEME: Mutex<Option<Instant>> = Mutex::new(None);
/// Sponsor bağlantıları: yalnızca doğrulanmış listeden açılır
static BAGLANTILAR: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn baglantilari_ayarla(l: &Liste) {
    *BAGLANTILAR.lock().unwrap() = l.sponsorlar.iter().map(|s| (s.kademe.clone(), s.baglanti.clone())).collect();
}

/// Doğrulanmış listedeki bağlantı (liste hiç alınmadıysa `None`; o zaman gömülü bağlantı kullanılır)
pub fn baglanti(kademe: &str) -> Option<Option<String>> {
    let b = BAGLANTILAR.lock().unwrap();
    if b.is_empty() {
        return None;
    }
    Some(b.iter().find(|(k, _)| k == kademe).map(|(_, u)| u.clone()))
}

/// Sponsor listesi. `yenile`: gerekirse GitHub'dan yenisi çekilir (parşömen açılınca; Ghost'ta asla).
/// Doğrulanmış liste yoksa `None` döner; arayüz gömülü listeyi gösterir. Arayüzdeki liste (`bilinen` sürüm) zaten
/// güncelse görseller yeniden kodlanıp gönderilmez: sponsor dizisi boş döner.
#[tauri::command]
pub async fn sponsorlar(app: AppHandle, yenile: bool, bilinen: Option<u64>) -> Option<Gorunum> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = klasor(&app)?;
        let eski = saklanan(&d);
        let git = yenile && {
            let mut s = SON_DENEME.lock().unwrap();
            let git = s.is_none_or(|t| t.elapsed() >= ARALIK);
            if git {
                *s = Some(Instant::now());
            }
            git
        };
        let yeni = if git { self::yenile(&d, eski.as_ref().map(|(l, _)| l.surum)).ok().flatten() } else { None };
        let (l, g) = yeni.or(eski)?;
        baglantilari_ayarla(&l);
        if bilinen == Some(l.surum) {
            return Some(Gorunum { surum: l.surum, sponsorlar: Vec::new() });
        }
        Some(gorunum(&l, &g))
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imza::hex;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn site_denetimi() {
        assert_eq!(site("https://www.instagram.com/gul.hali/").as_deref(), Some("instagram.com"));
        assert_eq!(site("https://steamcommunity.com/profiles/1").as_deref(), Some("steamcommunity.com"));
        assert_eq!(site("http://github.com/x"), None);
        assert_eq!(site("https://user@evil.com/"), None);
        assert_eq!(site("https://evil.com:8080/"), None);
        assert_eq!(site("https://a b.com"), None);
        assert_eq!(site("javascript:alert(1)"), None);
        assert_eq!(site("https://localhost/"), None);
    }

    #[test]
    fn imza_ve_liste() {
        let k = SigningKey::from_bytes(&[7; 32]);
        let acik = hex(k.verifying_key().as_bytes());
        let json = br#"{"surum":1,"sponsorlar":[]}"#;
        let s = hex(&k.sign(&metin(json)).to_bytes());
        assert!(dogrula(&acik, &s, json));
        assert!(!dogrula(&acik, &s, br#"{"surum":2,"sponsorlar":[]}"#));
        // Güncelleme imzası sponsor listesi yerine geçemez (ayrı amaç metni)
        let g = hex(&k.sign(&crate::imza::metin("1.0.0", &[0; 32])).to_bytes());
        assert!(!dogrula(&acik, &g, json));

        let iyi = Sponsor { kademe: "altin".into(), ad: "A".into(), baglanti: "https://x.com/a".into(), gorsel: "altin-1a2b.png".into(), ozet: "00".repeat(32), baslangic: String::new() };
        assert!(denetle(&Liste { surum: 1, sponsorlar: vec![iyi.clone()] }).is_ok());
        assert!(denetle(&Liste { surum: 1, sponsorlar: vec![iyi.clone(), iyi.clone()] }).is_err());
        assert!(denetle(&Liste { surum: 1, sponsorlar: vec![Sponsor { gorsel: "../x.png".into(), ..iyi.clone() }] }).is_err());
        assert!(denetle(&Liste { surum: 1, sponsorlar: vec![Sponsor { kademe: "elmas".into(), ..iyi }] }).is_err());
    }

    #[test]
    fn base64_dogru() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn depodaki_liste_gecerli() {
        // Depodaki imzalı liste (varsa) gerçek anahtarla doğrulanır ve görselleri tutar
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sponsorlar");
        if d.join("sponsorlar.json").exists() {
            assert!(saklanan(&d).is_some(), "sponsorlar/ klasöründeki liste, imza ya da görseller uyuşmuyor");
        }
    }
}
