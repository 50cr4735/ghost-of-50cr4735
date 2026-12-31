//! Kullanıcının bütün bilgileri (ayarlar, ad, görsel, ekipler ve anahtarları) uygulamanın yanındaki tek dosyada:
//! `GOS-data.gos`. Açıksa sohbet geçmişi yanındaki `GOS-history` klasöründe. İkisi de şifrelidir (bkz. `mokoko::kasa`).
//!
//! Uygulamanın klasörüne yazılamıyorsa (ör. Program Files) ya da uygulama zip'in içinden çalıştırıldıysa
//! `%LOCALAPPDATA%\<kimlik>` kullanılır. 1.9.0 ve öncesinin bilgileri ilk açılışta buraya taşınır.
//!
//! Linux'ta uygulamanın yanı kullanılmaz (AppImage salt okunurdur, paketle kurulan sistem klasöründedir):
//! bilgiler her zaman `~/.local/share/<kimlik>` klasöründedir.

use crate::secici::{self, Istek};
#[cfg(desktop)]
use crate::guncelle;
use crate::{blocking, ekip, metin, AppState};
use mokoko::gecmis::Gecmis;
use mokoko::kasa::{self, hex, unhex, Dosya, Hata};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const DOSYA: &str = "GOS-data.gos";
const GECMIS: &str = "GOS-history";
/// Art arda değişen ayarlar (ör. ses kaydırağı) bu kadar beklenip birlikte yazılır.
const BEKLE: Duration = Duration::from_millis(400);

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct GecmisAyar {
    pub acik: bool,
    /// Dosya ve görsellerin kopyası da saklansın
    pub dosyalar: bool,
    /// Bundan eski mesajlar silinir (0: süresiz)
    pub gun: u32,
    /// Hangi görüşmeler kaydedilsin (eski dosyalarda yoksa hepsi). `oda`: Buluşma Noktası ve kurulan odalar
    #[serde(default = "evet")]
    pub oda: bool,
    #[serde(default = "evet")]
    pub ekip: bool,
    /// Doğrudan arama
    #[serde(default = "evet")]
    pub hat: bool,
    /// Kodla bire bir bağlantı
    #[serde(default = "evet")]
    pub kod: bool,
}

fn evet() -> bool {
    true
}

impl Default for GecmisAyar {
    /// Yeni kurulumda açık (Ghost sohbetleri hiçbir zaman kaydedilmez)
    fn default() -> Self {
        GecmisAyar { acik: true, dosyalar: true, gun: 0, oda: true, ekip: true, hat: true, kod: true }
    }
}

impl GecmisAyar {
    /// Bu türdeki görüşmenin sohbeti kaydedilsin mi (`tur`: oda, kurulan, ekip, hat, kod)
    pub fn kaydet(&self, tur: &str) -> bool {
        self.acik
            && match tur {
                "oda" | "kurulan" => self.oda,
                "ekip" => self.ekip,
                "hat" => self.hat,
                "kod" => self.kod,
                _ => true,
            }
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Icerik {
    #[serde(default)]
    ayarlar: BTreeMap<String, Value>,
    #[serde(default)]
    ekip: ekip::Dosya,
    #[serde(default)]
    gecmis: GecmisAyar,
    /// Sohbet geçmişinin anahtarı (hex)
    #[serde(default)]
    gecmis_anahtar: String,
    #[serde(default)]
    saklilar: Vec<Sakli>,
    /// Doğrudan mesajlaşılanların fotoğrafları: GOS kimliği → (özeti, kopyası). Kopyalar `saklilar`ınki gibi durur.
    #[serde(default)]
    fotolar: BTreeMap<String, (String, String)>,
}

/// Geçmişten bağımsız saklanan içerik: kullanıcının çıkartması ya da ulaşmayı bekleyen sesli mesaj, çıkartma.
/// Kopyası geçmiş klasöründedir (aynı anahtarla şifreli).
#[derive(Serialize, Deserialize, Clone)]
struct Sakli {
    /// İçeriğin özeti (hex)
    ozet: String,
    kopya: String,
    /// Kullanıcının çıkartmaları arasında
    #[serde(default)]
    cikartma: bool,
    #[serde(default)]
    sesli: bool,
}

struct Ic {
    icerik: Icerik,
    /// Yok edildikten ya da içe aktarıldıktan sonra boş: artık hiçbir şey yazılmaz
    dosya: Option<Dosya>,
    kirli: bool,
}

struct Veri {
    dir: PathBuf,
    /// `%LOCALAPPDATA%\<kimlik>`: WebView2'nin önbelleği, AI modelleri; gerekirse veri dosyası da
    yerel: PathBuf,
    ic: Mutex<Ic>,
    cv: Condvar,
    gecmis: Gecmis,
    /// Dosya bu açılışta oluşturuldu: arayüz eski sürümün ayarlarını getirir
    yeni: bool,
    uyari: Option<&'static str>,
}

static VERI: OnceLock<Veri> = OnceLock::new();

fn veri() -> &'static Veri {
    VERI.get().expect("veri::baslat çağrılmadı")
}

fn ic() -> MutexGuard<'static, Ic> {
    veri().ic.lock().unwrap()
}

pub fn gecmis() -> &'static Gecmis {
    &veri().gecmis
}

pub fn gecmis_ayar_al() -> GecmisAyar {
    ic().icerik.gecmis
}

// ── Yalnızca bu Windows hesabı açabilir (DPAPI) ──────────────────────────────

#[cfg(windows)]
pub fn dpapi(veri: &[u8], sifrele: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let giris = CRYPT_INTEGER_BLOB { cbData: veri.len() as u32, pbData: veri.as_ptr() as *mut u8 };
    let mut cikis = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let r = if sifrele {
            CryptProtectData(&giris, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut cikis)
        } else {
            CryptUnprotectData(&giris, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut cikis)
        };
        r.ok()?;
        let v = std::slice::from_raw_parts(cikis.pbData, cikis.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(cikis.pbData.cast())));
        Some(v)
    }
}

/// Linux'ta DPAPI yok. Dosyanın anahtarı, yalnızca bu kullanıcının okuyabildiği ayrı bir dosyadaki hesap anahtarıyla
/// sarılır: `~/.config/<kimlik>/hesap.anahtar` (izinler 0600). Veri klasörü tek başına kopyalanırsa açılmaz.
#[cfg(not(windows))]
pub fn dpapi(veri: &[u8], sifrele: bool) -> Option<Vec<u8>> {
    const BAG: &[u8] = b"GOS-hesap-anahtari";
    let mut k = hesap_anahtari(sifrele)?;
    let r = if sifrele { Some(kasa::kapat(&k, BAG, veri)) } else { kasa::ac(&k, BAG, veri) };
    k.fill(0);
    r
}

#[cfg(not(windows))]
static KIMLIK: OnceLock<String> = OnceLock::new();

#[cfg(not(windows))]
fn hesap_anahtari_yolu() -> PathBuf {
    let kimlik = KIMLIK.get().map_or("com.mokoko.app", String::as_str);
    xdg("XDG_CONFIG_HOME", ".config").join(kimlik).join("hesap.anahtar")
}

/// `olustur`: yoksa yenisi yazılır (yalnızca yeni veri dosyası kurulurken).
#[cfg(not(windows))]
fn hesap_anahtari(olustur: bool) -> Option<[u8; 32]> {
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let yol = hesap_anahtari_yolu();
    let mut k = [0u8; 32];
    if let Ok(mut f) = std::fs::File::open(&yol) {
        return f.read_exact(&mut k).ok().map(|_| k);
    }
    if !olustur {
        return None;
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(yol.parent()?).ok()?;
    k.copy_from_slice(&mokoko::keyring::random_bytes::<32>());
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&yol).ok()?;
    f.write_all(&k).and_then(|_| f.sync_all()).ok()?;
    Some(k)
}

/// XDG klasörü: değişken verilmemişse `~/<yedek>`
#[cfg(not(windows))]
fn xdg(degisken: &str, yedek: &str) -> PathBuf {
    std::env::var_os(degisken)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(yedek)))
        .unwrap_or_else(std::env::temp_dir)
}

// ── Açılış ───────────────────────────────────────────────────────────────────

struct Acilan {
    dosya: Dosya,
    icerik: Icerik,
    yeni: bool,
    uyari: Option<&'static str>,
}

/// Klasördeki veri dosyasını açar, yoksa oluşturur. Açılamayan dosya silinmez, kenara alınır.
fn ac_ya_da_kur(dir: &Path) -> Result<Acilan, Hata> {
    let yol = dir.join(DOSYA);
    let mut uyari = None;
    let mut sonuc = Dosya::ac(&yol, dpapi);
    // Virüs tarayıcısı ya da yedekleme programı dosyayı kısa süre tutuyor olabilir.
    for _ in 0..10 {
        if !matches!(sonuc, Err(Hata::Io(_))) || !yol.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
        sonuc = Dosya::ac(&yol, dpapi);
    }
    match sonuc {
        Ok((dosya, v)) if v.is_empty() => return Ok(Acilan { dosya, icerik: Icerik::default(), yeni: true, uyari }),
        Ok((dosya, v)) => {
            if let Ok(icerik) = serde_json::from_slice(&v) {
                return Ok(Acilan { dosya, icerik, yeni: false, uyari });
            }
        }
        Err(Hata::Yok) => {}
        Err(Hata::Acilmadi) => {}
        Err(e) => return Err(e),
    }
    if yol.exists() {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        std::fs::rename(&yol, dir.join(format!("GOS-data.acilamadi-{t}.gos")))?;
        let _ = std::fs::rename(dir.join(GECMIS), dir.join(format!("{GECMIS}.acilamadi-{t}")));
        #[cfg(windows)]
        let u = "GOS-data.gos bu Windows hesabında açılamadı ve kenara alındı; GOS boş bir dosyayla başladı. Başka bir cihazdan taşımak için orada \"Dışa aktar\"ı kullan.";
        #[cfg(not(windows))]
        let u = "GOS-data.gos bu kullanıcı hesabında açılamadı ve kenara alındı; GOS boş bir dosyayla başladı. Başka bir cihazdan taşımak için orada \"Dışa aktar\"ı kullan.";
        uyari = Some(u);
    }
    Ok(Acilan { dosya: Dosya::olustur(&yol, dpapi)?, icerik: Icerik::default(), yeni: true, uyari })
}

/// Daha önce yazılabilir bir klasör olmadığı için yerel klasöre konmuş verileri uygulamanın yanına getirir.
fn tasi(nereden: &Path, nereye: &Path) -> std::io::Result<()> {
    if nereye.join(DOSYA).exists() || !nereden.join(DOSYA).exists() {
        return Ok(());
    }
    let (g1, g2) = (nereden.join(GECMIS), nereye.join(GECMIS));
    if let Ok(rd) = std::fs::read_dir(&g1) {
        std::fs::create_dir_all(&g2)?;
        for e in rd.flatten() {
            std::fs::copy(e.path(), g2.join(e.file_name()))?;
        }
    }
    // Veri dosyası en son: yarıda kalırsa bir sonraki açılışta yeniden denenir.
    let yarim = nereye.join("GOS-data.yarim");
    std::fs::copy(nereden.join(DOSYA), &yarim)?;
    std::fs::rename(&yarim, nereye.join(DOSYA))?;
    let _ = kasa::karala_sil(&nereden.join(DOSYA), u64::MAX);
    kasa::klasoru_karala(&g1, 4096);
    Ok(())
}

pub fn yerel_klasor(kimlik: &str) -> PathBuf {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(kimlik);
    #[cfg(not(windows))]
    xdg("XDG_DATA_HOME", ".local/share").join(kimlik)
}

fn ayar_betigi(i: &Icerik, yeni: bool) -> String {
    format!("window.GOS_AYAR={};window.GOS_YENI={yeni};", serde_json::to_string(&i.ayarlar).unwrap_or_else(|_| "{}".into()))
}

/// Ekran yeniden açılıyor (süreç yaşıyordu): sayfa, süreç başlarkenki değil şimdiki ayarlarla başlasın.
#[cfg(target_os = "android")]
pub fn simdiki_betik() -> String {
    ayar_betigi(&veri().ic.lock().unwrap().icerik, false)
}

/// Bu telefonda daha önce kullanılmış mı?
#[cfg(target_os = "android")]
pub fn var(kimlik: &str) -> bool {
    yerel_klasor(kimlik).join(DOSYA).exists()
}

/// Pencereler açılmadan önce bir kez çağrılır. Sayfaya verilecek başlangıç kodunu döner. Android'de ekransız başlangıçta
/// açılmışsa yeniden açılmaz.
pub fn baslat(kimlik: &str) -> String {
    #[cfg(target_os = "android")]
    static SIRA: Mutex<()> = Mutex::new(());
    #[cfg(target_os = "android")]
    let _sira = SIRA.lock().unwrap();
    #[cfg(target_os = "android")]
    if VERI.get().is_some() {
        return simdiki_betik();
    }
    #[cfg(not(windows))]
    let _ = KIMLIK.set(kimlik.to_string());
    let yerel = yerel_klasor(kimlik);
    #[cfg(windows)]
    let yaninda = guncelle::kendi_yolum().ok().filter(|e| !e.starts_with(std::env::temp_dir())).and_then(|e| Some(e.parent()?.to_path_buf()));
    #[cfg(not(windows))]
    let yaninda: Option<PathBuf> = None;
    let mut dir = yerel.clone();
    let mut acilan = None;
    if let Some(d) = yaninda {
        if let Err(e) = tasi(&yerel, &d) {
            eprintln!("Bilgiler taşınamadı: {e}");
        } else {
            acilan = ac_ya_da_kur(&d).ok();
            // Dosya orada ama açılamıyor: başka yerde sessizce boş bir kimlikle başlanmaz.
            if acilan.is_some() || d.join(DOSYA).exists() {
                dir = d;
            }
        }
    }
    if acilan.is_none() && dir == yerel {
        let _ = std::fs::create_dir_all(&yerel);
        acilan = ac_ya_da_kur(&yerel).map_err(|e| eprintln!("Veri dosyası açılamadı: {e:?}")).ok();
    }
    let (dosya, mut icerik, yeni, uyari) = match acilan {
        Some(a) => (Some(a.dosya), a.icerik, a.yeni, a.uyari),
        None => (None, Icerik::default(), false, Some("Veri dosyan açılamadı (GOS'un ikinci bir kopyası ya da başka bir program kullanıyor olabilir). Bilgilerin duruyor ama şimdi yapacağın değişiklikler kaydedilmez; GOS'u kapatıp yeniden aç.")),
    };
    let eski = yerel.join("ekipler.bin");
    let mut eski_geldi = false;
    if yeni {
        if let Some(d) = std::fs::read(&eski).ok().and_then(|h| dpapi(&h, false)).and_then(|v| serde_json::from_slice(&v).ok()) {
            icerik.ekip = d;
            eski_geldi = true;
        }
    }
    let anahtar = unhex::<32>(&icerik.gecmis_anahtar).unwrap_or_else(mokoko::keyring::random_bytes::<32>);
    icerik.gecmis_anahtar = hex(&anahtar);
    let js = ayar_betigi(&icerik, yeni);
    let _ = VERI.set(Veri {
        gecmis: Gecmis::new(dir.join(GECMIS), anahtar),
        dir,
        yerel,
        ic: Mutex::new(Ic { icerik, dosya, kirli: yeni }),
        cv: Condvar::new(),
        yeni,
        uyari,
    });
    if kaydet_simdi().is_ok() && eski_geldi {
        let _ = kasa::karala_sil(&eski, u64::MAX);
    }
    std::thread::spawn(kaydedici);
    std::thread::spawn(buda);
    js
}

fn kaydedici() {
    let v = veri();
    loop {
        drop(v.cv.wait_while(v.ic.lock().unwrap(), |i| !i.kirli).unwrap());
        std::thread::sleep(BEKLE);
        if let Err(e) = kaydet_simdi() {
            eprintln!("Bilgiler kaydedilemedi: {e}");
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}

/// Bekleyen değişiklikleri hemen yazar (uygulama kapanırken, ekip değişince).
pub fn kaydet_simdi() -> Result<(), String> {
    yaz(&mut ic())
}

fn yaz(i: &mut Ic) -> Result<(), String> {
    if !i.kirli {
        return Ok(());
    }
    if let Some(d) = &mut i.dosya {
        let v = serde_json::to_vec(&i.icerik).map_err(|e| e.to_string())?;
        d.yaz(&v).map_err(|e| e.to_string())?;
    }
    i.kirli = false;
    Ok(())
}

/// Bundan (ms) eski mesajlar saklanmaz (`None`: süresiz)
pub fn gecmis_tabani() -> Option<u64> {
    let gun = gecmis_ayar_al().gun;
    let simdi = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    (gun > 0).then(|| simdi.saturating_sub(gun as u64 * 86_400_000))
}

fn buda() {
    if let Some(t) = gecmis_tabani() {
        gecmis().buda(t);
    }
}

// ── Çıkartmalar ve gönderilmeyi bekleyen içerikler ───────────────────────────

const CIKARTMA_EN_COK: usize = 300;

/// `id`: özetin ilk 16 hanesi
pub fn sakli_oku(id: &str) -> Option<Vec<u8>> {
    let kopya = ic().icerik.saklilar.iter().find(|s| s.ozet.get(..16) == Some(id))?.kopya.clone();
    let mut b = Vec::new();
    gecmis().dosya_oku(&kopya, &mut b).ok().map(|_| b)
}

/// İçeriği saklar. `cikartma`: kullanıcının çıkartması olsun (sesli mi)
pub fn sakli_koy(ozet: &str, veri: &[u8], cikartma: Option<bool>) -> Result<(), String> {
    let var = |i: &Icerik| i.saklilar.iter().position(|s| s.ozet == ozet);
    let kopya = {
        let i = ic();
        if cikartma.is_some() && i.icerik.saklilar.iter().filter(|s| s.cikartma).count() >= CIKARTMA_EN_COK {
            return Err("Çok fazla çıkartman var; önce birkaçını sil.".into());
        }
        var(&i.icerik).is_none()
    }
    .then(|| gecmis().koy(veri).map_err(|e| format!("Dosya kaydedilemedi: {e}")))
    .transpose()?;
    let mut i = ic();
    let mut s = match var(&i.icerik) {
        Some(n) => {
            if let Some(k) = kopya {
                gecmis().birak(&k); // bu arada başkası koymuş
            }
            if cikartma.is_none() {
                return Ok(());
            }
            i.icerik.saklilar.remove(n)
        }
        None => Sakli { ozet: ozet.into(), kopya: kopya.unwrap_or_default(), cikartma: false, sesli: false },
    };
    if let Some(sesli) = cikartma {
        (s.cikartma, s.sesli) = (true, sesli);
    }
    i.icerik.saklilar.push(s);
    i.kirli = true;
    yaz(&mut i)
}

/// Artık kimsenin beklemediği, çıkartma da olmayan içerikleri siler.
pub fn sakli_temizle(bekleyen: &[String]) {
    let mut i = ic();
    let (kalan, giden) = std::mem::take(&mut i.icerik.saklilar).into_iter().partition(|s| s.cikartma || bekleyen.contains(&s.ozet));
    i.icerik.saklilar = kalan;
    if giden.is_empty() {
        return;
    }
    i.kirli = true;
    veri().cv.notify_all();
    drop(i);
    giden.iter().for_each(|s: &Sakli| gecmis().birak(&s.kopya));
}

/// Kullanıcının çıkartmaları (kimliği, sesli mi), en son eklenen başta
pub fn cikartmalar() -> Vec<(String, bool)> {
    ic().icerik.saklilar.iter().rev().filter(|s| s.cikartma).map(|s| (s.ozet[..16].to_string(), s.sesli)).collect()
}

pub fn cikartma_birak(id: &str, bekleyen: &[String]) {
    if let Some(s) = ic().icerik.saklilar.iter_mut().find(|s| s.ozet.get(..16) == Some(id)) {
        s.cikartma = false;
    }
    sakli_temizle(bekleyen);
}

/// Geçmiş silinirken kalacak kopyalar
pub fn korunan() -> HashSet<String> {
    let i = ic();
    i.icerik.saklilar.iter().map(|s| &s.kopya).chain(i.icerik.fotolar.values().map(|f| &f.1)).cloned().collect()
}

// ── Kişilerin fotoğrafları (doğrudan mesajlar) ───────────────────────────────

/// Kişinin fotoğrafını eskisinin yerine saklar. Kimlerinkinin kalacağını `hat::Kayit::fotolar` söyler (`ekip_yaz`).
pub fn foto_koy(no: &str, ozet: &str, icerik: &[u8]) -> Result<(), String> {
    let kopya = gecmis().koy(icerik).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    let mut i = ic();
    let eski = i.icerik.fotolar.insert(no.into(), (ozet.into(), kopya));
    i.kirli = true;
    veri().cv.notify_all();
    drop(i);
    if let Some((_, k)) = eski {
        gecmis().birak(&k);
    }
    Ok(())
}

pub fn foto_oku(no: &str) -> Option<Vec<u8>> {
    let kopya = ic().icerik.fotolar.get(no)?.1.clone();
    let mut b = Vec::new();
    gecmis().dosya_oku(&kopya, &mut b).ok().map(|_| b)
}

/// Fotoğrafı olanlar: kimlik → özeti
pub fn foto_ozetleri() -> BTreeMap<String, String> {
    ic().icerik.fotolar.iter().map(|(no, f)| (no.clone(), f.0.clone())).collect()
}

pub fn foto_var(no: &str, ozet: &str) -> bool {
    ic().icerik.fotolar.get(no).is_some_and(|f| f.0 == ozet && gecmis().dosya_boyu(&f.1) > 0)
}

pub fn ekip_al() -> ekip::Dosya {
    ic().icerik.ekip.clone()
}

pub fn ekip_yaz(d: ekip::Dosya) -> Result<(), String> {
    let mut i = ic();
    let (kalan, giden) = std::mem::take(&mut i.icerik.fotolar).into_iter().partition(|(no, f)| d.hat.fotolar.get(no) == Some(&f.0));
    i.icerik.fotolar = kalan;
    i.icerik.ekip = d;
    i.kirli = true;
    let sonuc = yaz(&mut i);
    drop(i);
    BTreeMap::values(&giden).for_each(|f| gecmis().birak(&f.1));
    sonuc
}

/// Sayı olarak saklanan bir ayar
pub fn ayar_sayi(ad: &str) -> Option<f64> {
    ic().icerik.ayarlar.get(ad)?.as_f64()
}

/// Saklanan bir ayarın kendisi
pub fn ayar(ad: &str) -> Option<Value> {
    ic().icerik.ayarlar.get(ad).cloned()
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

/// Tek bir ayarı saklar (`null`: siler).
#[tauri::command]
pub fn veri_yaz(ad: String, deger: Value) -> Result<(), String> {
    if ad.is_empty() || ad.len() > 200 {
        return Err("Geçersiz ayar".into());
    }
    let mut i = ic();
    if deger.is_null() {
        i.icerik.ayarlar.remove(&ad);
    } else if i.icerik.ayarlar.get(&ad) == Some(&deger) {
        return Ok(());
    } else {
        i.icerik.ayarlar.insert(ad, deger);
    }
    i.kirli = true;
    veri().cv.notify_all();
    Ok(())
}

/// 1.9.0 ve öncesinin ayarlarını (WebView2'nin deposundaydı) bir kez alır ve hemen kaydeder.
#[tauri::command]
pub async fn veri_eski(ayarlar: BTreeMap<String, Value>) -> Result<(), String> {
    blocking(move || {
        if !veri().yeni {
            return Err("Bilgiler zaten var".into());
        }
        let mut i = ic();
        for (k, v) in ayarlar {
            i.icerik.ayarlar.entry(k).or_insert(v);
        }
        i.kirli = true;
        yaz(&mut i)
    })
    .await
}

#[derive(Serialize)]
pub struct VeriDurum {
    /// Veri dosyasının yeri
    yol: String,
    uyari: Option<&'static str>,
    gecmis: GecmisAyar,
    gecmis_boyut: u64,
}

#[tauri::command]
pub async fn veri_durum() -> Result<VeriDurum, String> {
    blocking(|| {
        let v = veri();
        let sakli: u64 = korunan().iter().map(|k| v.gecmis.dosya_boyu(k)).sum();
        Ok(VeriDurum { yol: v.dir.join(DOSYA).to_string_lossy().into(), uyari: v.uyari, gecmis: gecmis_ayar_al(), gecmis_boyut: v.gecmis.boyut().saturating_sub(sakli) })
    })
    .await
}

#[tauri::command]
pub async fn gecmis_ayar(app: AppHandle, ayar: GecmisAyar) -> Result<(), String> {
    blocking(move || {
        let mut i = ic();
        i.icerik.gecmis = ayar;
        i.kirli = true;
        yaz(&mut i)?;
        drop(i);
        buda();
        if let Ok(e) = ekip::ekip_tut(&app) {
            crate::yazisma::budandi(&e);
        }
        Ok(())
    })
    .await
}

fn gorusme_yok(app: &AppHandle) -> Result<(), String> {
    if app.state::<AppState>().inner.lock().unwrap().engine.is_some() {
        return Err("Önce görüşmeyi bitir".into());
    }
    Ok(())
}

/// Bugünün tarihi (yerel saatle), "2026-01-31"
fn bugun() -> String {
    #[cfg(desktop)]
    {
        let [y, a, g, ..] = crate::anlik::yerel_saat();
        format!("{y:04}-{a:02}-{g:02}")
    }
    #[cfg(target_os = "android")]
    crate::android::cagir("bugun", serde_json::json!({})).ok().and_then(|v| Some(v.as_str()?.to_string())).unwrap_or_default()
}

/// Yer seçtirip parolalı bir yedek yazar. Vazgeçilirse `None`.
#[tauri::command]
pub async fn veri_disa_aktar(parola: String, sohbet: bool) -> Result<Option<String>, String> {
    blocking(move || {
        let baslik = metin(["Yedeğin kaydedileceği yer", "Where to save the backup", "Speicherort der Sicherung", "Куда сохранить копию", "选择备份保存位置"]);
        let istek = Istek { baslik, suzgec: Some(("GOS", &["gos"])), klasor: None };
        secici::kaydet(istek, &format!("GOS-backup-{}.gos", bugun()), |hedef| disa_aktar(hedef, &parola, sohbet))
    })
    .await
}

fn disa_aktar(hedef: &Path, parola: &str, sohbet: bool) -> Result<(), String> {
    let v = veri();
    if hedef.file_name().is_some_and(|a| a.eq_ignore_ascii_case(DOSYA)) {
        return Err("Bu ad GOS'un kendi veri dosyasına ait; başka bir ad seç".into());
    }
    let mut icerik = ic().icerik.clone();
    if !sohbet {
        // Sohbet, çıkartmalar ve fotoğraflar yedekte yoksa anahtarı da girmez.
        icerik.gecmis_anahtar.clear();
        icerik.saklilar.clear();
        icerik.fotolar.clear();
    }
    let icerik = serde_json::to_vec(&icerik).map_err(|e| e.to_string())?;
    kasa::disa_aktar(hedef, parola, &icerik, &if sohbet { v.gecmis.dosyalar() } else { vec![] })
}

static SECILEN: Mutex<Option<PathBuf>> = Mutex::new(None);

/// İçe aktarılacak dosyayı seçtirir; dosyanın adını döner.
#[tauri::command]
pub async fn veri_sec() -> Result<Option<String>, String> {
    blocking(|| {
        let baslik = metin(["GOS yedeğini seç", "Choose a GOS backup", "GOS-Sicherung auswählen", "Выбери копию GOS", "选择 GOS 备份文件"]);
        let istek = Istek { baslik, suzgec: Some(("GOS", &["gos"])), klasor: None };
        let p = secici::sec(istek, false, &std::env::temp_dir().join("secilen"))?.into_iter().next();
        let ad = p.as_ref().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
        *SECILEN.lock().unwrap() = p;
        Ok(ad)
    })
    .await
}

/// Seçilen yedeği açar, bu bilgisayardaki bilgilerin yerine koyar ve uygulamayı yeniden başlatır.
#[tauri::command]
pub async fn veri_ice_aktar(app: AppHandle, parola: String) -> Result<(), String> {
    blocking(move || {
        gorusme_yok(&app)?;
        let yol = SECILEN.lock().unwrap().clone().ok_or("Önce bir yedek dosyası seç")?;
        ice_aktar(&yol, &parola)?;
        secici::gecici_sil(&yol);
        yeniden_baslat(&app);
        Ok(())
    })
    .await
}

fn ice_aktar(yol: &Path, parola: &str) -> Result<(), String> {
    let v = veri();
    let gelen = v.dir.join("GOS-history.gelen");
    let _ = std::fs::remove_dir_all(&gelen);
    let (json, sohbet) = kasa::ice_aktar(yol, parola, &gelen)?;
    let sonuc = (|| {
        let mut yeni: Icerik = serde_json::from_slice(&json).map_err(|_| "Bu yedek okunamadı (GOS'un daha yeni bir sürümüyle oluşturulmuş olabilir)".to_string())?;
        let mut i = ic();
        if !sohbet || unhex::<32>(&yeni.gecmis_anahtar).is_none() {
            // Yedekte sohbet yok: buradaki geçmiş, çıkartmalar, fotoğraflar ve anahtarı kalır.
            yeni.gecmis_anahtar = i.icerik.gecmis_anahtar.clone();
            yeni.saklilar = i.icerik.saklilar.clone();
            yeni.fotolar = i.icerik.fotolar.clone();
        }
        let mut d = i.dosya.take().ok_or("Bilgilerin kaydedilemiyor: veri dosyası açılamadı")?;
        let yazildi = serde_json::to_vec(&yeni).map_err(|e| e.to_string()).and_then(|b| d.yaz(&b).map_err(|e| e.to_string()));
        if let Err(e) = yazildi {
            i.dosya = Some(d);
            return Err(e);
        }
        // Dosya kapandı: yeniden başlayana kadar arayüz ve ekipler eskisini geri yazamaz.
        Ok(())
    })();
    if sonuc.is_err() {
        let _ = std::fs::remove_dir_all(&gelen);
    } else if sohbet {
        let _ = v.gecmis.temizle(false, &HashSet::new());
        let hedef = v.dir.join(GECMIS);
        kasa::klasoru_karala(&hedef, 4096);
        std::fs::rename(&gelen, &hedef).map_err(|e| format!("Sohbet geçmişi yerine konamadı: {e}"))?;
    }
    sonuc
}

#[cfg(target_os = "android")]
fn yeniden_baslat(app: &AppHandle) {
    ekip::kapat(app);
    let _ = crate::android::cagir("yeniden_baslat", serde_json::json!({}));
}

#[cfg(desktop)]
fn yeniden_baslat(app: &AppHandle) {
    if let Ok(exe) = guncelle::kendi_yolum() {
        let mut c = crate::sistem_komutu(exe);
        c.args(["--bekle", &std::process::id().to_string()]);
        if std::env::args().any(|a| a == "--coklu") {
            c.arg("--coklu");
        }
        let _ = c.spawn();
    }
    crate::cik(app);
}

// ── Varlığını yok et ─────────────────────────────────────────────────────────

/// Bu bilgisayardaki bütün GOS bilgilerini geri getirilemeyecek biçimde siler ve uygulamayı kapatır.
/// `modeller`: eklenen AI sesleri ve RVC paketi de. `inenler`: İndirilenler'deki "Ghost of 50cr4735" klasörü de.
#[tauri::command]
pub async fn veri_yok_et(app: AppHandle, modeller: bool, inenler: bool) -> Result<(), String> {
    blocking(move || {
        gorusme_yok(&app)?;
        crate::deneme_bitir(&app);
        ekip::yok_ol(&app);
        let kalan = yok_et(modeller) + if inenler { kasa::klasoru_karala(&mokoko::chat::default_dir(), u64::MAX) } else { 0 };
        crate::otobaslat::kaldir();
        crate::eski_izleri_sil();
        // Android uygulamanın geri kalan her şeyini (tarayıcının deposu, önbellek, izinler) kendisi siler ve süreci kapatır.
        #[cfg(target_os = "android")]
        {
            let _ = kalan;
            crate::android::cagir("her_seyi_sil", serde_json::json!({})).map(drop)
        }
        #[cfg(desktop)]
        {
            // Kalan: WebView2'nin önbelleği. Uygulama açıkken silinemez; kapanınca kısa süre çalışan ikinci bir süreç siler.
            if let Ok(exe) = guncelle::kendi_yolum() {
                let dil = crate::DIL.load(std::sync::atomic::Ordering::Relaxed);
                let _ = crate::sistem_komutu(exe).args(["--temizle", &std::process::id().to_string(), &dil.to_string(), &kalan.to_string()]).spawn();
            }
            crate::cik(&app);
            Ok(())
        }
    })
    .await
}

/// Silinemeyen dosya sayısını döner.
fn yok_et(modeller: bool) -> usize {
    let v = veri();
    let mut kalan = 0;
    let mut i = ic();
    i.icerik = Icerik::default();
    if let Some(d) = i.dosya.take() {
        kalan += d.yok_et().is_err() as usize;
    }
    drop(i);
    kalan += v.gecmis.temizle(false, &HashSet::new()).is_err() as usize;
    kalan + dosyalari_sil(&v.dir, &v.yerel, modeller)
}

/// Kaldırıcının isteği: uygulama açılmadan, kurulu kopyanın bütün bilgilerini siler. Silinemeyen dosya sayısını döner.
#[cfg(windows)]
pub fn bilgileri_sil(kimlik: &str) -> usize {
    let yerel = yerel_klasor(kimlik);
    let Some(dir) = guncelle::kendi_yolum().ok().and_then(|e| Some(e.parent()?.to_path_buf())) else { return 1 };
    let mut kalan = dosyalari_sil(&dir, &yerel, true);
    for k in tarayici_klasorleri(kimlik, &yerel) {
        kalan += kasa::klasoru_karala(&k, 16 << 20);
    }
    let _ = std::fs::remove_dir_all(yerel.join("sponsorlar"));
    let _ = std::fs::remove_dir(&yerel);
    kalan
}

fn dosyalari_sil(dir: &Path, yerel: &Path, modeller: bool) -> usize {
    let mut kalan = 0;
    for d in [dir, yerel] {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let ad = e.file_name().to_string_lossy().into_owned();
            let p = e.path();
            // Yalnızca GOS'un kendi adlandırdıkları: uygulamanın yanında kullanıcının başka dosyaları olabilir.
            if ad.starts_with(GECMIS) && p.is_dir() {
                kalan += kasa::klasoru_karala(&p, 4096);
            } else if ad == DOSYA || ad.starts_with("GOS-data.") || (d == yerel && ad.starts_with("ekipler.")) {
                kalan += (kasa::karala_sil(&p, u64::MAX).is_err() && p.exists()) as usize;
            }
        }
    }
    // Veri dosyası gidince hesap anahtarının sardığı bir şey kalmaz; o da silinir.
    #[cfg(not(windows))]
    {
        let k = hesap_anahtari_yolu();
        if k.exists() {
            kalan += kasa::karala_sil(&k, u64::MAX).is_err() as usize;
        }
        if let Some(d) = k.parent() {
            let _ = std::fs::remove_dir(d);
        }
    }
    if modeller {
        for d in ["ai-modeller", "rvc-destek"] {
            let d = yerel.join(d);
            if d.exists() && std::fs::remove_dir_all(&d).is_err() {
                kalan += 1;
            }
        }
        let _ = std::fs::remove_file(yerel.join("rvc-destek.zip.yarim"));
    }
    kalan
}

#[cfg(desktop)]
/// `--temizle <süreç> <dil> <kalan>`: asıl süreç kapanınca WebView2'nin klasörlerini siler ve sonucu söyler.
pub fn temizle_sonra(kimlik: &str, args: &[String]) {
    let sayi = |i: usize| args.get(i).and_then(|a| a.parse::<u32>().ok());
    let (Some(pid), Some(dil)) = (sayi(0), sayi(1)) else { return };
    crate::DIL.store(dil as u8, std::sync::atomic::Ordering::Relaxed);
    crate::tek::surec_bitsin(pid);
    let yerel = yerel_klasor(kimlik);
    let klasorler = tarayici_klasorleri(kimlik, &yerel);
    for _ in 0..40 {
        for k in &klasorler {
            // WebKitGTK'nin yazdıklarının bir kısmı klasör değil, tek dosyadır.
            if k.is_file() {
                let _ = kasa::karala_sil(k, u64::MAX);
            } else {
                kasa::klasoru_karala(k, 16 << 20);
            }
        }
        if klasorler.iter().all(|k| !k.exists()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = std::fs::remove_dir(&yerel); // boşsa (modeller duruyorsa kalır)
    let tamam = sayi(2) == Some(0) && klasorler.iter().all(|k| !k.exists());
    #[cfg(windows)]
    if let Some(k) = crate::kurulum::kaldirici().filter(|_| tamam) {
        let evet = rfd::MessageDialog::new()
            .set_title("GOS")
            .set_level(rfd::MessageLevel::Info)
            .set_buttons(rfd::MessageButtons::YesNo)
            .set_description(metin([
                "Bu bilgisayardaki GOS bilgilerin yok edildi. GOS da kaldırılsın mı? Hayır dersen yeniden açtığında boş başlar.",
                "Your GOS data on this computer has been destroyed. Uninstall GOS too? If you choose No, it starts empty the next time you open it.",
                "Deine GOS-Daten auf diesem Computer wurden vernichtet. GOS auch deinstallieren? Bei Nein startet es beim nächsten Öffnen leer.",
                "Твои данные GOS на этом компьютере уничтожены. Удалить и само приложение GOS? Если нет, при новом запуске оно начнёт с нуля.",
                "此电脑上的 GOS 数据已销毁。是否同时卸载 GOS？选择“否”，下次打开时将从零开始。",
            ]))
            .show();
        if evet == rfd::MessageDialogResult::Yes {
            let _ = std::process::Command::new(k).arg("/S").spawn();
        }
        return;
    }
    rfd::MessageDialog::new()
        .set_title("GOS")
        .set_level(if tamam { rfd::MessageLevel::Info } else { rfd::MessageLevel::Warning })
        .set_description(if tamam {
            let m = metin([
                "Bu bilgisayardaki GOS bilgilerin yok edildi. İstersen GOS.exe'yi de silebilirsin; yeniden açarsan boş başlar.",
                "Your GOS data on this computer has been destroyed. You can delete GOS.exe too; if you open it again, it starts empty.",
                "Deine GOS-Daten auf diesem Computer wurden vernichtet. Du kannst auch GOS.exe löschen; öffnest du sie erneut, startet sie leer.",
                "Твои данные GOS на этом компьютере уничтожены. Можно удалить и GOS.exe; при новом запуске он начнёт с нуля.",
                "此电脑上的 GOS 数据已销毁。你也可以删除 GOS.exe；再次打开时将从零开始。",
            ]);
            if cfg!(windows) { m.to_string() } else { m.replace("GOS.exe'yi", "GOS'u").replace("GOS.exe", "GOS") }
        } else {
            format!(
                "{}\n{}",
                metin([
                    "Bazı dosyalar silinemedi (başka bir program kullanıyor olabilir). Bu klasörü elle silebilirsin:",
                    "Some files couldn't be deleted (another program may be using them). You can delete this folder yourself:",
                    "Einige Dateien konnten nicht gelöscht werden (vielleicht verwendet sie ein anderes Programm). Du kannst diesen Ordner selbst löschen:",
                    "Некоторые файлы не удалось удалить (возможно, их использует другая программа). Эту папку можно удалить вручную:",
                    "部分文件无法删除（可能正被其他程序使用）。你可以手动删除此文件夹：",
                ]),
                yerel.display()
            )
        })
        .show();
}

/// Gömülü tarayıcının (Windows'ta WebView2, Linux'ta WebKitGTK) önbellek ve depolama klasörleri.
#[cfg(windows)]
fn tarayici_klasorleri(_: &str, yerel: &Path) -> Vec<PathBuf> {
    vec![yerel.join("EBWebView"), yerel.join("izleyici")]
}

#[cfg(target_os = "linux")]
fn tarayici_klasorleri(kimlik: &str, yerel: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(yerel)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                // GOS'un kendi dosyaları değil, WebKitGTK'nin yazdıkları
                .filter(|p| !p.file_name().is_some_and(|n| ["ai-modeller", "rvc-destek", "sponsorlar"].iter().any(|k| n == *k)))
                .filter(|p| p.is_dir() || p.extension().is_some_and(|e| e == "sqlite" || e == "sqlite-journal" || e == "sqlite-wal"))
                .collect()
        })
        .unwrap_or_default();
    v.push(xdg("XDG_CACHE_HOME", ".cache").join(kimlik));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bütün süreçte tek `VERI` olduğundan uçtan uca tek test: geçiş, kayıt, dışa/içe aktarma, yok etme.
    #[test]
    fn bastan_sona() {
        let kok = std::env::temp_dir().join(format!("gos-veri-{}", hex(&mokoko::keyring::random_bytes::<6>())));
        std::env::set_var("LOCALAPPDATA", &kok);
        std::env::set_var("XDG_DATA_HOME", &kok);
        std::env::set_var("XDG_CONFIG_HOME", kok.join("ayar"));
        #[cfg(not(windows))]
        let _ = KIMLIK.set("com.gostest.birim".into()); // uygulamada `baslat` her şeyden önce koyar
        let yerel = kok.join("com.gostest.birim");
        std::fs::create_dir_all(yerel.join("ai-modeller/x")).unwrap();
        // 1.9.0'ın ekip dosyası
        let eski = serde_json::json!({ "ad": "Ayla", "rahatsiz": true, "gorsel": [1, 2], "ekipler": [] });
        std::fs::write(yerel.join("ekipler.bin"), dpapi(eski.to_string().as_bytes(), true).unwrap()).unwrap();

        // Test exe'si geçici klasörde değilse veriler yanına yazılırdı: yalnızca yerel klasörle sına.
        let a = ac_ya_da_kur(&yerel).unwrap();
        assert!(a.yeni && a.uyari.is_none());
        drop(a);
        std::fs::remove_file(yerel.join(DOSYA)).unwrap();
        guncelle::yolu_ayarla(yerel.join("GOS.exe"));

        let js = baslat("com.gostest.birim");
        assert!(js.contains("GOS_YENI=true"), "{js}");
        assert!(!yerel.join("ekipler.bin").exists());
        assert_eq!((ekip_al().ad.as_str(), ekip_al().rahatsiz), ("Ayla", true));
        veri_yaz("oda".into(), "gizli-oda".into()).unwrap();
        kaydet_simdi().unwrap();
        let ham = std::fs::read(yerel.join(DOSYA)).unwrap();
        assert!(!ham.windows(4).any(|w| w == b"Ayla") && !ham.windows(9).any(|w| w == b"gizli-oda"));

        let k = mokoko::gecmis::Konusma { tur: "oda".into(), ad: "x".into() };
        let id = gecmis().kimlik("oda", "x");
        let satir = |m: &str| mokoko::gecmis::Satir { metin: Some(m.into()), ..mokoko::gecmis::Satir::yeni("0", "a", true, 5) };
        gecmis().mesaj(&id, &k, satir("ilk")).unwrap();

        // Çıkartmalar ve gönderilmeyi bekleyenler: geçmiş silinince kalırlar
        let ozet = |c: &str| c.repeat(64);
        sakli_koy(&ozet("a"), b"cikartma", Some(true)).unwrap();
        sakli_koy(&ozet("b"), b"bekleyen", None).unwrap();
        sakli_koy(&ozet("c"), b"ikisi", None).unwrap();
        sakli_koy(&ozet("c"), b"ikisi", Some(false)).unwrap();
        let kisa = |c: &str| c.repeat(16);
        assert_eq!(cikartmalar(), [(kisa("c"), false), (kisa("a"), true)]);
        gecmis().temizle(true, &korunan()).unwrap();
        assert_eq!((sakli_oku(&kisa("a")).unwrap(), sakli_oku(&kisa("b")).unwrap()), (b"cikartma".to_vec(), b"bekleyen".to_vec()));
        sakli_temizle(&[ozet("b")]);
        assert!(sakli_oku(&kisa("b")).is_some());
        sakli_temizle(&[]);
        assert!(sakli_oku(&kisa("b")).is_none() && korunan().len() == 2);
        cikartma_birak(&kisa("c"), &[ozet("c")]);
        assert_eq!((cikartmalar().len(), sakli_oku(&kisa("c")).is_some()), (1, true), "hâlâ gönderiliyor");
        sakli_temizle(&[]);
        assert_eq!(korunan().len(), 1);

        // Kişilerin fotoğrafları: yenisi eskisinin yerine geçer, listeden çıkanınki silinir
        for (no, ozet, foto) in [("A", "1", "eski"), ("A", "2", "yeni"), ("B", "3", "b")] {
            foto_koy(no, ozet, foto.as_bytes()).unwrap();
        }
        assert_eq!((foto_oku("A").unwrap(), korunan().len(), gecmis().dosyalar().len()), (b"yeni".to_vec(), 3, 4));
        assert!(foto_var("A", "2") && !foto_var("A", "1") && !foto_var("C", "2"));
        assert_eq!(foto_ozetleri(), BTreeMap::from([("A".into(), "2".into()), ("B".into(), "3".into())]));
        let mut d = ekip_al();
        d.hat.fotolar.insert("A".into(), "2".into());
        ekip_yaz(d).unwrap();
        assert!(foto_var("A", "2") && foto_oku("B").is_none() && gecmis().dosyalar().len() == 3);
        let yedek = kok.join("yedek.gos");
        assert!(disa_aktar(&yerel.join(DOSYA), "parola-123", true).is_err(), "kendi dosyasının üstüne yazmamalı");
        disa_aktar(&yedek, "parola-123", true).unwrap();
        veri_yaz("oda".into(), "baska".into()).unwrap();
        gecmis().mesaj(&id, &k, satir("sonraki")).unwrap();
        sakli_koy(&ozet("d"), b"sonradan", Some(false)).unwrap();
        assert!(ice_aktar(&yedek, "yanlis-parola").is_err());
        assert_eq!(gecmis().oku(&id).unwrap().1.len(), 2, "yanlış parola hiçbir şeyi değiştirmez");
        ice_aktar(&yedek, "parola-123").unwrap();
        // İçe aktardıktan sonra eski bilgiler geri yazılamaz
        veri_yaz("oda".into(), "hayalet".into()).unwrap();
        kaydet_simdi().unwrap();
        let a = ac_ya_da_kur(&yerel).unwrap();
        assert!(!a.yeni);
        assert_eq!(a.icerik.ayarlar["oda"], "gizli-oda");
        assert_eq!((a.icerik.saklilar.len(), a.icerik.fotolar.len()), (1, 1));
        let mut b = vec![];
        gecmis().dosya_oku(&a.icerik.saklilar[0].kopya, &mut b).unwrap();
        assert_eq!(b, b"cikartma");
        assert_eq!(a.icerik.ekip.ad, "Ayla");
        assert_eq!(gecmis().oku(&id).unwrap().1.len(), 1);
        ic().dosya = Some(a.dosya);

        std::fs::write(yerel.join("benim-notum.txt"), b"x").unwrap();
        assert_eq!(yok_et(true), 0);
        let kalan: Vec<_> = std::fs::read_dir(&yerel).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(kalan, ["benim-notum.txt"]);

        // Başka bir süreç dosyayı tutuyor: içeriğe dokunulmaz, hata döner
        {
            let _tutan = Dosya::olustur(&yerel.join(DOSYA), dpapi).unwrap();
            assert!(matches!(ac_ya_da_kur(&yerel), Err(Hata::Io(_))));
        }

        // Başka hesaptan kopyalanmış dosya: silinmez, kenara alınır
        std::fs::write(yerel.join(DOSYA), vec![7u8; 9000]).unwrap();
        let a = ac_ya_da_kur(&yerel).unwrap();
        assert!(a.yeni && a.uyari.is_some());
        assert!(std::fs::read_dir(&yerel).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("GOS-data.acilamadi-")));
        drop(a);
        // Yerelden uygulamanın yanına taşıma
        let yan = kok.join("yan");
        std::fs::create_dir_all(&yan).unwrap();
        tasi(&yerel, &yan).unwrap();
        assert!(yan.join(DOSYA).exists() && !yerel.join(DOSYA).exists());
        assert!(!ac_ya_da_kur(&yan).unwrap().icerik.ayarlar.contains_key("oda"));
        assert!(bugun().starts_with("20") && bugun().len() == 10);
        let _ = std::fs::remove_dir_all(kok);
    }
}
