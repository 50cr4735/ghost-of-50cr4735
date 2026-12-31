//! Güncelleme: GitHub'daki son sürümü denetler; yeni sürümün exe'si varsa indirip
//! çalışan exe'nin yerine koyar ve uygulamayı yeniden başlatır.
//!
//! İstekler Windows'un kendi `curl.exe`'siyle yapılır (Windows 10 1803 ve sonrası; ek kütüphane yok).
//! GitHub'a uygulama açılınca (ayarlardan kapatılabilir) ve "Güncellemeleri denetle"ye basınca gidilir;
//! indirme ve kurma yalnızca kullanıcı "Güncelle"ye basınca yapılır.
//! İndirilen exe, geliştiricinin çevrimdışı anahtarıyla imzalanmamışsa kurulmaz (bkz. `imza.rs`).
//!
//! Android'de APK'yı tarayıcı indirir, kullanıcı ona dokunup kurar: uygulama kurma izni isteyen uygulamaları Google Play
//! Protect zararlı sanabiliyor. Tarayıcı açılmadan önce imza, GitHub'ın bildirdiği özetle doğrulanır.

use serde::Serialize;
#[cfg(desktop)]
use std::path::{Path, PathBuf};
#[cfg(desktop)]
use std::process::Command;
use std::sync::Mutex;
#[cfg(desktop)]
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

const SAYFA: &str = "https://github.com/50cr4735/ghost-of-50cr4735/releases";
const API: &str = "https://api.github.com/repos/50cr4735/ghost-of-50cr4735/releases/latest";
/// İndirmeye yalnızca bu deponun sürüm dosyalarından izin verilir.
const INDIRME_ONEK: &str = "https://github.com/50cr4735/ghost-of-50cr4735/releases/download/";
/// Sürüm imzaları: `<önek>v<sürüm>.sig`, Linux'unki `<önek>v<sürüm>-linux.sig` (sürüm yayımlandıktan sonra depoya eklenir).
const IMZA_ONEK: &str = "https://raw.githubusercontent.com/50cr4735/ghost-of-50cr4735/main/imzalar/";
#[cfg(windows)]
const IMZA_EK: &str = "";
#[cfg(target_os = "linux")]
const IMZA_EK: &str = "-linux";
#[cfg(target_os = "android")]
const IMZA_EK: &str = "-android";
/// Sürüme eklenmiş olması gereken dosyanın adı.
#[cfg(windows)]
const VARLIK: &str = "GOS.exe";
#[cfg(target_os = "linux")]
const VARLIK: &str = "GOS-x86_64.AppImage";
#[cfg(target_os = "android")]
const VARLIK: &str = "GOS.apk";
/// 1.5.1 ve öncesindeki ad. O sürümler güncellemeyi bu adla arar ve eski adla kurar; ilk açılışta düzeltilir.
#[cfg(desktop)]
const ESKI_VARLIK: &str = "Ghost50cr4735.exe";
pub const SURUM: &str = env!("CARGO_PKG_VERSION");

/// Yalnızca yerel deneme için: `GHOST50_GUNCELLEME_TEST=http://127.0.0.1:PORT` verilirse
/// sürüm bilgisi `PORT/latest`'ten, dosya `PORT/download/…`'dan, imza `PORT/imzalar/…`'dan alınır.
/// Başka adres kabul edilmez; imza denemede de gerçek anahtarla doğrulanır.
#[cfg_attr(target_os = "android", allow(dead_code))]
struct Kaynak {
    api: String,
    indirme: String,
    imza: String,
    /// curl'ün kullanabileceği protokoller (yönlendirmeler dahil): gerçekte yalnızca HTTPS
    protokol: &'static str,
}

fn kaynak() -> Kaynak {
    match std::env::var("GHOST50_GUNCELLEME_TEST") {
        Ok(t) if t.starts_with("http://127.0.0.1:") && !t.contains('@') => {
            let t = t.trim_end_matches('/');
            Kaynak { api: format!("{t}/latest"), indirme: format!("{t}/download/"), imza: format!("{t}/imzalar/"), protokol: "=http" }
        }
        _ => Kaynak { api: API.into(), indirme: INDIRME_ONEK.into(), imza: IMZA_ONEK.into(), protokol: "=https" },
    }
}

#[derive(Serialize)]
pub struct Denetim {
    simdiki: &'static str,
    /// GitHub'daki son sürüm (hiç sürüm yayımlanmadıysa yok)
    son: Option<String>,
    yeni: bool,
    sayfa: Option<String>,
    /// Yeni sürümde indirilebilir exe var mı
    indirilebilir: bool,
    /// İmzası yayımlanmış mı (yayımlanmadan kurulamaz)
    imzali: bool,
}

#[cfg(desktop)]
#[derive(Serialize, Clone)]
pub struct Ilerleme {
    /// "yok" | "iniyor" | "bekliyor" (görüşmenin bitmesini) | "bitti" | "hata"
    durum: &'static str,
    inen: u64,
    toplam: u64,
    hata: Option<String>,
}

#[derive(Clone)]
struct Bekleyen {
    adres: String,
    surum: String,
    #[cfg(desktop)]
    boyut: u64,
    /// Dosyanın GitHub'ın bildirdiği SHA-256'sı
    #[cfg(target_os = "android")]
    ozet: [u8; 32],
}

static BEKLEYEN: Mutex<Option<Bekleyen>> = Mutex::new(None);
#[cfg(desktop)]
static ILERLEME: Mutex<Ilerleme> = Mutex::new(Ilerleme { durum: "yok", inen: 0, toplam: 0, hata: None });

/// Yerel denemede (`GHOST50_GUNCELLEME_TEST`) dosyanın adresi
#[cfg(desktop)]
pub fn yerel_deneme(dosya: &str) -> Option<String> {
    let k = kaynak();
    (k.protokol == "=http").then(|| format!("{}{dosya}", k.indirme))
}

#[cfg(desktop)]
pub fn curl() -> Command {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let kok = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut c = Command::new(kok.join("System32").join("curl.exe"));
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(not(windows))]
    let mut c = crate::sistem_komutu("curl");
    c.args(["-sS", "-L", "--proto", kaynak().protokol, "-H", "User-Agent: Ghost50cr4735"]);
    c
}

/// Adresin içeriği: durum kodu ve gövde (en çok 20 sn). Bağlanılamazsa `None`.
#[cfg(desktop)]
pub fn http_al(adres: &str, kabul: &str, en_cok: Option<u64>) -> Option<(u16, Vec<u8>)> {
    let mut c = curl();
    c.args(["--max-time", "20", "-w", "\n%{http_code}"]);
    if !kabul.is_empty() {
        c.args(["-H", &format!("Accept: {kabul}")]);
    }
    if let Some(n) = en_cok {
        c.args(["--max-filesize", &n.to_string()]);
    }
    let mut out = c.arg(adres).output().ok().filter(|o| o.status.success())?.stdout;
    let i = out.iter().rposition(|b| *b == b'\n')?;
    let kod = std::str::from_utf8(&out[i + 1..]).ok()?.trim().parse().ok()?;
    out.truncate(i);
    Some((kod, out))
}

#[cfg(target_os = "android")]
pub fn http_al(adres: &str, kabul: &str, en_cok: Option<u64>) -> Option<(u16, Vec<u8>)> {
    let g = std::env::temp_dir().join(format!("http-{:016x}", u64::from_be_bytes(mokoko::keyring::random_bytes::<8>())));
    let r = crate::android::http(adres, &g, 20, en_cok, kabul).ok().map(|k| (k, std::fs::read(&g).unwrap_or_default()));
    let _ = std::fs::remove_file(&g);
    r
}

/// Adresi dosyaya indirir (en çok 30 dk).
#[cfg(desktop)]
fn dosyaya_indir(adres: &str, hedef: &Path) -> bool {
    curl().args(["-f", "--max-time", "1800", "-o"]).arg(hedef).arg(adres).status().is_ok_and(|s| s.success())
}

/// "1.2.3" → [1, 2, 3] ("v" öneki ve "-beta" gibi ekler yok sayılır).
fn parcalar(s: &str) -> Vec<u64> {
    s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("")
        .split('.')
        .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect()
}

fn daha_yeni(a: &str, b: &str) -> bool {
    let (mut x, mut y) = (parcalar(a), parcalar(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x > y
}

fn denetle() -> Result<Denetim, String> {
    let k = kaynak();
    let (kod, govde) = http_al(&k.api, "application/vnd.github+json", None).ok_or("GitHub'a bağlanılamadı")?;
    match kod {
        200 => {}
        // Depoda henüz yayımlanmış sürüm yok
        404 => {
            return Ok(Denetim { simdiki: SURUM, son: None, yeni: false, sayfa: None, indirilebilir: false, imzali: false });
        }
        k => return Err(format!("GitHub yanıtı: {k}")),
    }
    let v: serde_json::Value = serde_json::from_slice(&govde).map_err(|_| "GitHub yanıtı okunamadı".to_string())?;
    let etiket = v["tag_name"].as_str().ok_or("GitHub yanıtı okunamadı")?;
    let son = etiket.trim_start_matches(['v', 'V']).to_string();
    let yeni = daha_yeni(&son, SURUM);
    let varlik = v["assets"].as_array().and_then(|a| {
        a.iter().find(|x| x["name"].as_str() == Some(VARLIK)).and_then(|x| {
            let adres = x["browser_download_url"].as_str()?;
            // Özeti bildirilmeyen dosyanın imzası denetlenemez: sürümler sayfası açılır.
            #[cfg(target_os = "android")]
            let ozet = crate::imza::hex_coz::<32>(x["digest"].as_str()?.strip_prefix("sha256:")?)?;
            adres.starts_with(&k.indirme).then(|| Bekleyen {
                adres: adres.to_string(),
                surum: son.clone(),
                #[cfg(desktop)]
                boyut: x["size"].as_u64().unwrap_or(0),
                #[cfg(target_os = "android")]
                ozet,
            })
        })
    });
    let varlik = varlik.filter(|_| yeni && kurulabilir());
    let indirilebilir = varlik.is_some();
    let imzali = varlik.as_ref().is_some_and(|b| imza_denetle(b).is_ok());
    *BEKLEYEN.lock().unwrap() = varlik;
    Ok(Denetim {
        simdiki: SURUM,
        son: Some(son),
        yeni,
        sayfa: v["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).map(String::from),
        indirilebilir,
        imzali,
    })
}

#[tauri::command]
pub fn surum() -> &'static str {
    SURUM
}

#[tauri::command]
pub async fn guncelleme_denetle() -> Result<Denetim, String> {
    tauri::async_runtime::spawn_blocking(denetle).await.map_err(|e| e.to_string())?
}

/// Yeni sürüm indirilemiyorsa sürümler sayfasını tarayıcıda açar.
#[tauri::command]
pub fn guncelleme_sayfasi() -> Result<(), String> {
    crate::sistemde_ac(SAYFA)
}

/// Uygulamanın kendi dosyası. Windows, dosyanın adı çalışırken değişirse `current_exe`'de eski adı söylemeyi sürdürür.
#[cfg(desktop)]
static KENDI: OnceLock<PathBuf> = OnceLock::new();

/// Linux'ta AppImage çalışırken `current_exe` paketin geçici bağlama noktasını söyler; asıl dosya `$APPIMAGE`'dır.
#[cfg(desktop)]
pub(crate) fn kendi_yolum() -> std::io::Result<PathBuf> {
    if let Some(p) = KENDI.get() {
        return Ok(p.clone());
    }
    #[cfg(target_os = "linux")]
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file()) {
        return Ok(p);
    }
    std::env::current_exe()
}

/// Uygulama kendini güncelleyebilir mi? Linux'ta yalnızca AppImage: paket yöneticisiyle (.deb) kurulan
/// sürüm, sistem klasöründe olduğu için sürümler sayfasından güncellenir.
fn kurulabilir() -> bool {
    #[cfg(not(target_os = "linux"))]
    return true;
    #[cfg(target_os = "linux")]
    std::env::var_os("APPIMAGE").is_some()
}

#[cfg(test)]
pub(crate) fn yolu_ayarla(p: PathBuf) {
    let _ = KENDI.set(p);
}

/// Eski adla kurulmuş uygulamanın dosya adını `GOS.exe` yapar. Kullanıcı başka bir ad verdiyse ya da klasörde
/// zaten `GOS.exe` varsa dokunmaz. Değiştiyse yeni yolu döner.
#[cfg(desktop)]
fn adi_duzelt(exe: &Path) -> Option<PathBuf> {
    let yeni = exe.with_file_name(VARLIK);
    let eski_adli = exe.file_name()?.to_str()?.eq_ignore_ascii_case(ESKI_VARLIK);
    (eski_adli && !yeni.exists() && std::fs::rename(exe, &yeni).is_ok()).then_some(yeni)
}

/// Açılışta, başka bir şeyden önce çağrılır.
#[cfg(desktop)]
pub fn eski_adi_duzelt() {
    if let Some(y) = std::env::current_exe().ok().and_then(|e| adi_duzelt(&e)) {
        let _ = KENDI.set(y);
    }
}

/// `GOS.exe` → `GOS.exe.yeni` (AppImage'da `GOS-x86_64.AppImage.yeni`)
#[cfg(desktop)]
fn ekle(exe: &Path, ek: &str) -> PathBuf {
    let mut s = exe.as_os_str().to_os_string();
    s.push(ek);
    PathBuf::from(s)
}
#[cfg(desktop)]
fn yeni_yol(exe: &Path) -> PathBuf {
    ekle(exe, ".yeni")
}
#[cfg(desktop)]
fn eski_yol(exe: &Path) -> PathBuf {
    ekle(exe, ".eski")
}

#[cfg(desktop)]
#[tauri::command]
pub fn guncelleme_ilerleme() -> Ilerleme {
    let mut p = ILERLEME.lock().unwrap().clone();
    if p.durum == "iniyor" {
        if let Ok(exe) = kendi_yolum() {
            p.inen = std::fs::metadata(yeni_yol(&exe)).map(|m| m.len()).unwrap_or(0);
        }
    }
    p
}

#[cfg(desktop)]
fn ilerleme(durum: &'static str, toplam: u64, hata: Option<String>) {
    *ILERLEME.lock().unwrap() = Ilerleme { durum, inen: 0, toplam, hata };
}

fn gorusmede(app: &AppHandle) -> Result<(), String> {
    let var = app.state::<crate::AppState>().inner.lock().unwrap().engine.is_some();
    if var { Err("Görüşme sürerken güncellenemez".into()) } else { Ok(()) }
}

/// İmzası doğrulanan APK'yı tarayıcıda indirir; kurmayı kullanıcı, inen dosyaya dokunarak yapar.
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn guncelle(app: AppHandle) -> Result<(), String> {
    gorusmede(&app)?;
    crate::blocking(|| {
        let b = BEKLEYEN.lock().unwrap().clone().ok_or("Önce güncellemeleri denetle")?;
        imza_denetle(&b)?;
        crate::sistemde_ac(&b.adres)
    })
    .await
}

/// İndirip yerine koyar ve yeniden başlatır (arka planda; durum `guncelleme_ilerleme` ile izlenir).
#[cfg(desktop)]
#[tauri::command]
pub fn guncelle(app: AppHandle) -> Result<(), String> {
    gorusmede(&app)?;
    if matches!(ILERLEME.lock().unwrap().durum, "iniyor" | "bekliyor") {
        return Ok(());
    }
    let b = BEKLEYEN.lock().unwrap().take().ok_or("Önce güncellemeleri denetle")?;
    ilerleme("iniyor", b.boyut, None);
    std::thread::spawn(move || match indir_ve_kur(&b) {
        Ok(exe) => {
            // İndirme sürerken bir görüşmeye girildiyse onu kesme: bitince yeniden başlat.
            while gorusmede(&app).is_err() {
                ilerleme("bekliyor", b.boyut, None);
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            ilerleme("bitti", b.boyut, None);
            std::thread::sleep(std::time::Duration::from_millis(700));
            // Yeni exe, bu süreç kapanana kadar bekleyip açılır (tek kopya kuralı yüzünden).
            // Temiz ortamla: yoksa yeni AppImage, eskisinin kitaplık yollarını devralır.
            let mut c = crate::sistem_komutu(&exe);
            c.args(["--bekle", &std::process::id().to_string()]);
            if std::env::args().any(|a| a == "--coklu") {
                c.arg("--coklu");
            }
            let _ = c.spawn();
            crate::cik(&app);
        }
        Err(e) => {
            ilerleme("hata", b.boyut, Some(e));
            *BEKLEYEN.lock().unwrap() = Some(b); // "Tekrar dene" yeniden denetlemeden çalışsın
        }
    });
    Ok(())
}

/// Sürümün imzası. Sürüm numarası adrese girdiği için yalnızca rakam ve nokta kabul edilir.
fn imza_al(surum: &str) -> Result<String, String> {
    if surum.is_empty() || surum.len() > 20 || !surum.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return Err("Güncelleme indirilemedi".into());
    }
    match http_al(&format!("{}v{surum}{IMZA_EK}.sig", kaynak().imza), "", Some(4096)) {
        Some((200, govde)) => Ok(String::from_utf8_lossy(&govde).trim().to_string()),
        Some((404, _)) => Err("Bu sürüm henüz imzalanmadı. Biraz sonra yeniden dene.".into()),
        _ => Err("GitHub'a bağlanılamadı".into()),
    }
}

/// İmzası yayımlanmış ve GitHub'daki dosyanın özetini tutuyor mu
#[cfg(target_os = "android")]
fn imza_denetle(b: &Bekleyen) -> Result<(), String> {
    let gecerli = crate::imza::dogrula(crate::imza::ACIK_ANAHTAR, &imza_al(&b.surum)?, &b.surum, &b.ozet);
    if gecerli { Ok(()) } else { Err("Güncellemenin imzası geçersiz, kurulmadı".into()) }
}

/// İmzası yayımlanmış mı? Dosya inince doğrulanır (`indir_ve_kur`).
#[cfg(desktop)]
fn imza_denetle(b: &Bekleyen) -> Result<(), String> {
    imza_al(&b.surum).map(drop)
}

#[cfg(desktop)]
fn indir_ve_kur(b: &Bekleyen) -> Result<PathBuf, String> {
    let exe = kendi_yolum().map_err(|e| e.to_string())?;
    let yeni = yeni_yol(&exe);
    let _ = std::fs::remove_file(&yeni);
    // Önce imza: yoksa 80 MB boşuna inmesin.
    let imza = imza_al(&b.surum)?;
    if !dosyaya_indir(&b.adres, &yeni) {
        let _ = std::fs::remove_file(&yeni);
        return Err("Güncelleme indirilemedi".into());
    }
    // Basit doğrulama: boyut GitHub'ın söylediğiyle aynı ve dosya bir program (Windows'ta MZ, Linux'ta ELF).
    #[cfg(windows)]
    const BAS: &[u8] = b"MZ";
    #[cfg(target_os = "linux")]
    const BAS: &[u8] = b"\x7fELF";
    let boyut = std::fs::metadata(&yeni).map(|m| m.len()).unwrap_or(0);
    let mut bas = [0u8; BAS.len()];
    let program = std::fs::File::open(&yeni).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bas)).is_ok() && bas == BAS;
    if !program || boyut < 1 << 20 || (b.boyut > 0 && boyut != b.boyut) {
        let _ = std::fs::remove_file(&yeni);
        return Err("İndirilen dosya bozuk".into());
    }
    // Asıl doğrulama: dosya ve sürüm, geliştiricinin anahtarıyla imzalanmış olmalı.
    let gecerli = crate::imza::dosya_ozeti(&yeni).is_ok_and(|o| crate::imza::dogrula(crate::imza::ACIK_ANAHTAR, &imza, &b.surum, &o));
    if !gecerli {
        let _ = std::fs::remove_file(&yeni);
        return Err("Güncellemenin imzası geçersiz, kurulmadı".into());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::set_permissions(&yeni, std::fs::Permissions::from_mode(0o755)).is_err() {
            let _ = std::fs::remove_file(&yeni);
            return Err("Uygulama dosyası değiştirilemedi (bu klasöre yazma izni yok)".into());
        }
    }
    // Çalışan exe silinemez ama adı değiştirilebilir: eskisi kenara, yenisi yerine.
    let eski = eski_yol(&exe);
    let _ = std::fs::remove_file(&eski);
    if std::fs::rename(&exe, &eski).is_err() {
        let _ = std::fs::remove_file(&yeni);
        return Err("Uygulama dosyası değiştirilemedi (bu klasöre yazma izni yok)".into());
    }
    if std::fs::rename(&yeni, &exe).is_err() {
        let _ = std::fs::rename(&eski, &exe);
        let _ = std::fs::remove_file(&yeni);
        return Err("Uygulama dosyası değiştirilemedi (bu klasöre yazma izni yok)".into());
    }
    Ok(exe)
}

/// Açılışta: önceki güncellemeden kalan dosyaları siler.
#[cfg(target_os = "android")]
pub fn artiklari_sil() {
    // 2.8.0 ve öncesi, APK'yı kendisi indirirdi
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join("guncelleme"));
}

#[cfg(desktop)]
pub fn artiklari_sil() {
    if let Ok(exe) = kendi_yolum() {
        // Güncelleme eski addan yapıldıysa kalanlar da o addadır.
        for e in [exe.with_file_name(ESKI_VARLIK), exe] {
            let _ = std::fs::remove_file(eski_yol(&e));
            let _ = std::fs::remove_file(yeni_yol(&e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eski_ad_duzelir() {
        let k = std::env::temp_dir().join(format!("gos-ad-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        let (eski, yeni, baska) = (k.join(ESKI_VARLIK), k.join(VARLIK), k.join("Oyun.exe"));
        std::fs::write(&eski, "a").unwrap();
        std::fs::write(&baska, "b").unwrap();
        assert_eq!(adi_duzelt(&baska), None, "kullanıcının verdiği ad kalır");
        assert_eq!(adi_duzelt(&eski), Some(yeni.clone()));
        assert!(yeni.exists() && !eski.exists());
        std::fs::write(&eski, "c").unwrap();
        assert_eq!(adi_duzelt(&eski), None, "var olan GOS.exe ezilmez");
        assert_eq!(std::fs::read(&yeni).unwrap(), b"a");
        std::fs::remove_dir_all(&k).unwrap();
    }

    #[test]
    fn surum_karsilastirma() {
        assert!(daha_yeni("0.2.0", "0.1.0"));
        assert!(daha_yeni("v1.0", "0.9.9"));
        assert!(daha_yeni("0.1.10", "0.1.9"));
        assert!(!daha_yeni("0.1.0", "0.1.0"));
        assert!(!daha_yeni("v0.1.0", "0.1"));
        assert!(!daha_yeni("0.0.9", "0.1.0"));
        assert!(daha_yeni("0.2.0-beta", "0.1.0"));
    }
}
