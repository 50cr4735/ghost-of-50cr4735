//! Sürüm imzalama aracı (yalnızca geliştirici için; uygulamaya girmez).
//!
//! cargo run --release -p mokoko-gui --example imzala -- anahtar        (bir kez: anahtar üretir)
//! cargo run --release -p mokoko-gui --example imzala -- 1.2.0 <exe>    (imzalar/v1.2.0.sig yazar)
//! cargo run --release -p mokoko-gui --example imzala -- sponsor        (sponsorlar/liste.txt → imzalı liste; bkz. sponsor.ps1)
//!
//! Özel anahtar `%USERPROFILE%\.ghost50-imza\ozel-anahtar.txt` dosyasındadır (GHOST50_IMZA_ANAHTARI ile değişir).
//! Depoya konmaz, kimseyle paylaşılmaz. Kaybolursa yeni sürümler uygulama içinden kurulamaz: YEDEKLE.

#[allow(dead_code)]
#[path = "../src/imza.rs"]
mod imza;
#[allow(dead_code)]
#[path = "../src/sponsor_liste.rs"]
mod sponsor_liste;

use ed25519_dalek::{Signer, SigningKey};
use sha2::Digest;
use std::io::Write;
use std::path::{Path, PathBuf};

fn anahtar_yolu() -> PathBuf {
    match std::env::var_os("GHOST50_IMZA_ANAHTARI") {
        Some(p) => p.into(),
        None => PathBuf::from(std::env::var_os("USERPROFILE").expect("USERPROFILE yok")).join(".ghost50-imza").join("ozel-anahtar.txt"),
    }
}

fn ozel_anahtar() -> Result<SigningKey, String> {
    let yol = anahtar_yolu();
    let metin = std::fs::read_to_string(&yol).map_err(|e| format!("{}: {e}", yol.display()))?;
    let k = SigningKey::from_bytes(&imza::hex_coz::<32>(&metin).ok_or("özel anahtar dosyası bozuk")?);
    if imza::hex(k.verifying_key().as_bytes()) != imza::ACIK_ANAHTAR.trim() {
        return Err("bu özel anahtar uygulamadaki açık anahtarla eşleşmiyor".into());
    }
    Ok(k)
}

/// Unix saniyesi → "YYYY-AA-GG" (UTC)
fn gun(t: u64) -> String {
    let z = (t / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

const DILLER: [(&str, [&str; 3]); 5] = [
    ("README.md", ["GOLD SPONSOR", "SILVER SPONSOR", "BRONZE SPONSOR"]),
    ("README.tr.md", ["ALTIN SPONSOR", "GÜMÜŞ SPONSOR", "BRONZ SPONSOR"]),
    ("README.de.md", ["GOLD-SPONSOR", "SILBER-SPONSOR", "BRONZE-SPONSOR"]),
    ("README.ru.md", ["ЗОЛОТОЙ СПОНСОР", "СЕРЕБРЯНЫЙ СПОНСОР", "БРОНЗОВЫЙ СПОНСОР"]),
    ("README.zh.md", ["金牌赞助", "银牌赞助", "铜牌赞助"]),
];
const KADEME_EN: [&str; 3] = ["Gold", "Silver", "Bronze"];
const GENISLIK: [u32; 3] = [120, 100, 84];

fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// README'de gösterilen görsel: varsa `readme/` altındaki halkalı hali
fn readme_gorseli(d: &Path, s: &sponsor_liste::Sponsor) -> String {
    let halkali = Path::new("readme").join(&s.gorsel).with_extension("png");
    if d.join(&halkali).exists() {
        format!("sponsorlar/readme/{}", halkali.file_name().unwrap().to_string_lossy())
    } else {
        format!("sponsorlar/{}", s.gorsel)
    }
}

/// İki işaret arasını değiştirir
fn yerlestir(dosya: &Path, icerik: &str) -> Result<(), String> {
    let s = std::fs::read_to_string(dosya).map_err(|e| format!("{}: {e}", dosya.display()))?;
    let (a, b) = ("<!--SPONSORLAR-->", "<!--/SPONSORLAR-->");
    let (Some(i), Some(j)) = (s.find(a), s.find(b)) else { return Err(format!("{}: {a} işareti yok", dosya.display())) };
    let yeni = format!("{}{a}\n{icerik}{}", &s[..i], &s[j..]);
    std::fs::write(dosya, yeni).map_err(|e| e.to_string())
}

fn sponsor() -> Result<(), String> {
    use sponsor_liste::{denetle, Liste, Sponsor, KADEMELER};
    let kok = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let d = kok.join("sponsorlar");
    let simdi = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let bugun = gun(simdi);
    let eski: Option<Liste> = std::fs::read(d.join("sponsorlar.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());

    // liste.txt: "kademe | ad | bağlantı | kaynak görsel" ('#' ile başlayan satırlar açıklamadır)
    let metin = std::fs::read_to_string(d.join("liste.txt")).map_err(|e| format!("sponsorlar/liste.txt: {e}"))?;
    let mut sponsorlar = Vec::new();
    for (n, satir) in metin.lines().enumerate() {
        let satir = satir.trim().trim_start_matches('\u{feff}');
        if satir.is_empty() || satir.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = satir.split('|').map(str::trim).collect();
        let [kademe, ad, baglanti, ..] = p[..] else { return Err(format!("liste.txt {}. satır: \"kademe | ad | bağlantı | görsel\" olmalı", n + 1)) };
        // sponsor.ps1 görseli "<kademe>-<özet>.png" adıyla hazırlar
        let adaylar: Vec<String> = std::fs::read_dir(&d)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|a| a.starts_with(&format!("{kademe}-")) && sponsor_liste::gorsel_adi_gecerli(a))
            .collect();
        let [gorsel] = &adaylar[..] else {
            return Err(format!("sponsorlar/ klasöründe {kademe} için tam bir görsel olmalı ({} bulundu). Önce sponsor.ps1 çalıştır.", adaylar.len()))
        };
        let bayt = std::fs::read(d.join(gorsel)).map_err(|e| e.to_string())?;
        if sponsor_liste::tur(&bayt).is_none() || bayt.len() > 400 * 1024 {
            return Err(format!("{gorsel}: png/jpg/webp ve en fazla 400 KB olmalı"));
        }
        let ozet = imza::hex(&sha2::Sha256::digest(&bayt));
        let baslangic = eski
            .as_ref()
            .and_then(|l| l.sponsorlar.iter().find(|s| s.kademe == kademe && s.ad == ad))
            .map(|s| s.baslangic.clone())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| bugun.clone());
        sponsorlar.push(Sponsor { kademe: kademe.into(), ad: ad.into(), baglanti: baglanti.into(), gorsel: gorsel.clone(), ozet, baslangic });
    }
    sponsorlar.sort_by_key(|s| KADEMELER.iter().position(|k| *k == s.kademe).unwrap_or(9));
    let liste = Liste { surum: simdi.max(eski.as_ref().map_or(0, |l| l.surum + 1)), sponsorlar };
    denetle(&liste)?;

    // Ayrılan sponsorlar geçmişe yazılır
    if let Some(e) = &eski {
        let mut g = std::fs::read_to_string(d.join("gecmis.txt")).unwrap_or_default();
        for s in e.sponsorlar.iter().filter(|s| !liste.sponsorlar.iter().any(|y| y.kademe == s.kademe && y.ad == s.ad)) {
            g.push_str(&format!("{} | {} | {} | {} | {}\n", s.baslangic, bugun, s.kademe, s.ad, s.baglanti));
        }
        std::fs::write(d.join("gecmis.txt"), g).map_err(|e| e.to_string())?;
    }

    let json = serde_json::to_vec_pretty(&liste).map_err(|e| e.to_string())?;
    let k = ozel_anahtar()?;
    let s = imza::hex(&k.sign(&sponsor_liste::metin(&json)).to_bytes());
    assert!(sponsor_liste::dogrula(imza::ACIK_ANAHTAR, &s, &json));
    std::fs::write(d.join("sponsorlar.json"), &json).map_err(|e| e.to_string())?;
    std::fs::write(d.join("sponsorlar.sig"), format!("{s}\n")).map_err(|e| e.to_string())?;

    // README'lerdeki sponsor tabloları
    for (dosya, etiket) in DILLER {
        let mut t = String::from("<table align=\"center\"><tr>\n");
        for sp in &liste.sponsorlar {
            let i = KADEMELER.iter().position(|k| *k == sp.kademe).unwrap();
            t.push_str(&format!(
                "<td align=\"center\" width=\"33%\"><a href=\"{}\"><img src=\"{}\" width=\"{}\" alt=\"{}\"></a><br><b>{}</b><br><sub>{}</sub></td>\n",
                html(&sp.baglanti), readme_gorseli(&d, sp), GENISLIK[i], html(&sp.ad), html(&sp.ad), etiket[i]
            ));
        }
        t.push_str("</tr></table>\n");
        yerlestir(&kok.join(dosya), &t)?;
    }

    // SPONSORS.md: kademeler ve bütün sponsorlar
    let mut m = String::new();
    for sp in &liste.sponsorlar {
        let i = KADEMELER.iter().position(|k| *k == sp.kademe).unwrap();
        m.push_str(&format!(
            "## {} sponsor\n\n<a href=\"{}\"><img src=\"{}\" width=\"{}\" alt=\"{}\"></a>\n\n### [{}]({})\n\n---\n\n",
            KADEME_EN[i], html(&sp.baglanti), readme_gorseli(&d, sp), [180, 140, 112][i], html(&sp.ad), sp.ad.replace(['[', ']'], ""), sp.baglanti
        ));
    }
    m.push_str("</div>\n\n## All sponsors\n\n| Sponsor | Tier | From | Until | Link |\n|---|---|---|---|---|\n");
    for sp in &liste.sponsorlar {
        let i = KADEMELER.iter().position(|k| *k == sp.kademe).unwrap();
        m.push_str(&format!("| {} | {} | {} | today | {} |\n", sp.ad.replace('|', "/"), KADEME_EN[i], sp.baslangic, sp.baglanti));
    }
    let gecmis = std::fs::read_to_string(d.join("gecmis.txt")).unwrap_or_default();
    for satir in gecmis.lines().rev() {
        let p: Vec<&str> = satir.split('|').map(str::trim).collect();
        if let [bas, bit, kademe, ad, baglanti] = p[..] {
            let k = KADEMELER.iter().position(|x| *x == kademe).map_or(kademe, |i| KADEME_EN[i]);
            m.push_str(&format!("| {} | {k} | {bas} | {bit} | {baglanti} |\n", ad.replace('|', "/")));
        }
    }
    m.push('\n');
    yerlestir(&kok.join("SPONSORS.md"), &m)?;

    println!("Sponsor listesi imzalandı ({} sponsor, sürüm {}).", liste.sponsorlar.len(), liste.surum);
    for sp in &liste.sponsorlar {
        println!("  {:<6} {}  →  {}", sp.kademe, sp.ad, sp.baglanti);
    }
    Ok(())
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
        ["sponsor"] => sponsor()?,
        // Linux AppImage'ının ve Android APK'sının imzaları ayrı dosyalara: v<sürüm>-linux.sig, v<sürüm>-android.sig
        [surum, exe] | [surum, exe, "linux" | "android"] => {
            let ek = a.get(2).map(|p| format!("-{p}")).unwrap_or_default();
            let surum = surum.trim_start_matches('v');
            let k = ozel_anahtar()?;
            let ozet = imza::dosya_ozeti(Path::new(exe)).map_err(|e| format!("{exe}: {e}"))?;
            let s = imza::hex(&k.sign(&imza::metin(surum, &ozet)).to_bytes());
            assert!(imza::dogrula(imza::ACIK_ANAHTAR, &s, surum, &ozet));
            let d = std::env::var_os("GHOST50_IMZA_KLASORU").map(PathBuf::from).unwrap_or_else(|| kok.join("../imzalar"));
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            let c = d.join(format!("v{surum}{ek}.sig"));
            std::fs::write(&c, format!("{s}\n")).map_err(|e| e.to_string())?;
            println!("SHA-256: {}\nİmza yazıldı: {}", imza::hex(&ozet), c.display());
        }
        _ => return Err("kullanım: imzala anahtar | imzala <sürüm> <exe> | imzala <sürüm> <AppImage> linux | imzala <sürüm> <apk> android | imzala sponsor".into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = calis() {
        eprintln!("Hata: {e}");
        std::process::exit(1);
    }
}
