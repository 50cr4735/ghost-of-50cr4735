//! Ekipler: birbirinin çevrimiçi olduğunu gören ve birbirini çaldırabilen kalıcı gruplar.
//!
//! Sunucumuz yoktur: ekip mesajları da odalar gibi herkese açık MQTT sunucularından (`signal`) geçer. Davet kodunda
//! 256 bitlik rastgele ekip anahtarı vardır; konu adı, mesaj anahtarı ve ekibin görüşme odası ondan türetilir.
//! Her üyenin ekibe özel bir Ed25519 anahtarı vardır; kimliği açık anahtarının özetidir ve her mesajı imzalar:
//! ekip anahtarını bilen bir üye bile başkasının adına çaldıramaz.
//!
//! Konular (`<ekip konusu>/…`):
//! - `<kimlik>`    kalıcı: ad ve durum (`HER`'de bir yenilenir; `BAYAT` kadar eskiyse üye çevrimdışıdır)
//! - `g-<kimlik>`  kalıcı: küçük görsel (WebP)
//! - `m-<kimlik>`  geçici: "çaldırıyorum", "vazgeçtim", yanıt
//!
//! Çaldıran taraf yanıt gelene kadar çağrıyı `CAL_ARA`'da bir yineler (QoS 0'da kaybolan mesaj sorun olmaz);
//! çağrı kesilirse çalan taraf `CAL_SUS` sonra kendiliğinden susar.

use crate::crypto::{ekip_keys, Crypto, RoomKeys};
use crate::engine::{clip_name, MAX_PEOPLE};
use crate::keyring::random_bytes;
use crate::signal::Signal;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Ekip en fazla bu kadar kişidir: herkes aynı görüşmeye sığar.
pub const MAX_UYE: usize = MAX_PEOPLE;
pub const MAX_EKIP: usize = 5;
/// Ekipteki küçük görselin en büyük boyutu
pub const GORSEL_EN_COK: usize = 8 * 1024;
/// Kodun başı (elle yapıştırılan başka bir metinle karışmasın)
const KOD_BASI: &str = "GOS-EKIP-";

/// Durum bu aralıkla yenilenir.
const HER: Duration = Duration::from_secs(45);
/// Son durumu bundan eski olan üye çevrimdışı sayılır.
const BAYAT_MS: u64 = 150_000;
/// Çağrı ve yanıtlar en fazla bu kadar eski olabilir (saat farklarına pay bırakılır, odalardaki gibi).
const TAZE_MS: u64 = 120_000;
const CAL_ARA: Duration = Duration::from_secs(2);
const CAL_SUS: Duration = Duration::from_secs(8);
const CAL_SURE: Duration = Duration::from_secs(30);
/// Sonucu (reddetti, açmadı…) bu kadar gösterilir.
const SONUC_SURE: Duration = Duration::from_secs(8);
const CEVAPSIZ_EN_COK: usize = 10;

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut o = [0u8; N];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(o)
}

// ── Saklanan bilgiler ──────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Uye {
    pub id: String,
    pub ad: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Cevapsiz {
    pub uye: String,
    pub ad: String,
    pub zaman: u64,
}

/// Bir ekibin bu bilgisayarda saklanan bilgileri (gizli: çağıran taraf şifreleyerek saklamalı).
#[derive(Serialize, Deserialize, Clone)]
pub struct Kayit {
    pub ad: String,
    /// Ekip anahtarı (hex)
    anahtar: String,
    /// Bu ekipteki imza anahtarımız (hex)
    kimlik: String,
    pub uyeler: Vec<Uye>,
    /// Ekipten ayrılanlar: geride kalan bir sunucudaki eski duyuruları onları geri getirmesin
    #[serde(default)]
    ayrilan: Vec<String>,
    #[serde(default)]
    pub cevapsiz: Vec<Cevapsiz>,
}

/// Davet kodu: anahtar (32) + sağlama (4) + ekip adı, base32.
const ABC: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";

fn base32(b: &[u8]) -> String {
    let (mut v, mut n, mut o) = (0u32, 0, String::new());
    for x in b {
        v = v << 8 | *x as u32;
        n += 8;
        while n >= 5 {
            n -= 5;
            o.push(ABC[(v >> n & 31) as usize] as char);
        }
    }
    if n > 0 {
        o.push(ABC[(v << (5 - n) & 31) as usize] as char);
    }
    o
}

fn base32_coz(s: &str) -> Option<Vec<u8>> {
    let (mut v, mut n, mut o) = (0u32, 0, Vec::new());
    for c in s.bytes() {
        v = v << 5 | ABC.iter().position(|a| *a == c.to_ascii_lowercase())? as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            o.push((v >> n & 255) as u8);
        }
    }
    Some(o)
}

fn saglama(anahtar: &[u8], ad: &[u8]) -> [u8; 4] {
    Sha256::new().chain_update(b"gos-ekip-kod").chain_update(anahtar).chain_update(ad).finalize()[..4].try_into().unwrap()
}

fn kod_yaz(anahtar: &[u8; 32], ad: &str) -> String {
    let mut b = anahtar.to_vec();
    b.extend_from_slice(&saglama(anahtar, ad.as_bytes()));
    b.extend_from_slice(ad.as_bytes());
    format!("{KOD_BASI}{}", base32(&b))
}

/// Kod, daha uzun bir davet metninin içinde de olabilir.
fn kod_oku(metin: &str) -> Option<([u8; 32], String)> {
    let i = metin.to_ascii_uppercase().find(KOD_BASI)? + KOD_BASI.len();
    let k: String = metin.get(i..)?.chars().take_while(|c| c.is_ascii_alphanumeric()).take(400).collect();
    let b = base32_coz(&k)?;
    if b.len() < 37 {
        return None;
    }
    let anahtar: [u8; 32] = b[..32].try_into().ok()?;
    if b[32..36] != saglama(&anahtar, &b[36..]) {
        return None;
    }
    let ad = clip_name(std::str::from_utf8(&b[36..]).ok()?, 40);
    (!ad.is_empty()).then_some((anahtar, ad))
}

// ── Mesajlar ───────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Hal {
    Acik,
    /// Herhangi bir görüşmede
    Gorusmede,
    Rahatsiz,
    /// Uygulamayı kapattı
    Yok,
    /// Ekipten ayrıldı
    Ayrildi,
}

#[derive(Serialize, Deserialize)]
struct Duyuru {
    z: u64,
    ad: String,
    hal: Hal,
    /// Ekibin görüşme odasında
    oda: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Yanit {
    /// Karşı tarafta çalıyor
    Caliyor,
    Acti,
    Red,
    Rahatsiz,
    Mesgul,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Cagri {
    Cal { z: u64, c: String, kime: String },
    Iptal { z: u64, c: String, kime: String },
    Yanit { z: u64, c: String, kime: String, y: Yanit },
}

fn imzalanan(konu: &str, sub: &str, govde: &[u8]) -> Vec<u8> {
    [b"g50-ekip-1\0", konu.as_bytes(), b"/", sub.as_bytes(), b"\0", govde].concat()
}

/// `[açık anahtar 32][imza 64][gövde]`, ekip anahtarıyla şifreli
fn muhurle(c: &mut Crypto, k: &SigningKey, konu: &str, sub: &str, govde: &[u8]) -> Vec<u8> {
    let mut p = k.verifying_key().to_bytes().to_vec();
    p.extend_from_slice(&k.sign(&imzalanan(konu, sub, govde)).to_bytes());
    p.extend_from_slice(govde);
    let mut o = Vec::new();
    c.seal(&p, &mut o);
    o
}

/// Gövdeyi yalnızca `kimlik` gerçekten imzaladıysa verir.
fn coz(c: &Crypto, konu: &str, sub: &str, kimlik: &str, veri: &[u8]) -> Option<Vec<u8>> {
    let p = c.open(veri)?;
    if p.len() < 96 {
        return None;
    }
    let pk: [u8; 32] = p[..32].try_into().ok()?;
    if kimlik_of(&pk) != kimlik {
        return None;
    }
    let imza = Signature::from_bytes(p[32..96].try_into().ok()?);
    VerifyingKey::from_bytes(&pk).ok()?.verify_strict(&imzalanan(konu, sub, &p[96..]), &imza).ok()?;
    Some(p[96..].to_vec())
}

fn kimlik_of(pk: &[u8; 32]) -> String {
    hex(&Sha256::digest(pk)[..16])
}

// ── Çalışan durum ──────────────────────────────────────────────────────────

#[derive(Default)]
struct Canli {
    /// Son duyurunun zamanı (gönderenin saati); daha eskisi kabul edilmez
    z: u64,
    hal: Option<Hal>,
    oda: bool,
    gorsel: Option<(String, Arc<Vec<u8>>)>,
}

struct Ekip {
    id: String,
    k: Kayit,
    konu: String,
    crypto: Crypto,
    imza: SigningKey,
    ben: String,
    canli: HashMap<String, Canli>,
    /// Katılıyoruz: ekip dolu mu bilinene kadar kendimizi duyurmayız
    deneme: bool,
}

impl Ekip {
    fn yeni(k: Kayit) -> Option<Ekip> {
        let anahtar = unhex::<32>(&k.anahtar)?;
        let imza = SigningKey::from_bytes(&unhex::<32>(&k.kimlik)?);
        let keys = ekip_keys(&anahtar);
        Some(Ekip {
            id: hex(&keys.id),
            ben: kimlik_of(&imza.verifying_key().to_bytes()),
            konu: keys.konu,
            crypto: Crypto::from_key(&keys.mesaj),
            imza,
            k,
            canli: HashMap::new(),
            deneme: false,
        })
    }
    fn mesaj(&mut self, sub: String, govde: &[u8], kalici: bool) -> Giden {
        let veri = muhurle(&mut self.crypto, &self.imza, &self.konu, &sub, govde);
        Giden { konu: format!("{}/{sub}", self.konu), veri, kalici }
    }
    fn cagri(&mut self, c: &Cagri) -> Giden {
        let sub = format!("m-{}", self.ben);
        self.mesaj(sub, &serde_json::to_vec(c).unwrap_or_default(), false)
    }
    fn ad_of(&self, uye: &str) -> String {
        self.k.uyeler.iter().find(|u| u.id == uye).map(|u| u.ad.clone()).unwrap_or_default()
    }
    /// Üyenin şu anki durumu (bayatsa `Yok`)
    fn hal_of(&self, uye: &str, simdi: u64) -> Hal {
        match self.canli.get(uye) {
            Some(c) if simdi.abs_diff(c.z) < BAYAT_MS => c.hal.unwrap_or(Hal::Yok),
            _ => Hal::Yok,
        }
    }
}

struct Giden {
    konu: String,
    veri: Vec<u8>,
    kalici: bool,
}

/// Çaldırdığımız bir üye
struct Arama {
    ekip: String,
    uye: String,
    c: String,
    bas: Instant,
    son: Instant,
    durum: AramaDurum,
    /// Sonuçlandığı an
    bitti: Option<Instant>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "lowercase")]
pub enum AramaDurum {
    /// Karşı taraftan henüz ses yok
    Araniyor,
    Caliyor,
    Acti,
    Red,
    Rahatsiz,
    Mesgul,
    Cevapsiz,
    /// Doğrudan aramada: kimlik bulunamadı ya da karşı taraf çevrimdışı
    Ulasilamiyor,
}

/// Bizi çaldıran biri
struct Gelen {
    ekip: String,
    uye: String,
    c: String,
    bas: Instant,
    son: Instant,
}

/// Gelen çağrının gösterilecek bilgileri
#[derive(Serialize, Clone, Debug)]
pub struct GelenBilgi {
    pub cagri: String,
    pub ekip: String,
    pub ekip_ad: String,
    pub uye: String,
    pub ad: String,
    pub gorsel: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Olay {
    /// Listede gösterilen bir şey değişti
    Liste,
    /// Saklanan bilgiler değişti: `kayitlar()` yeniden yazılmalı
    Kaydet,
    Katildi { ekip: String, ad: String },
    Ayrildi { ekip: String, ad: String },
    /// Bizi çaldırıyorlar
    Calan(GelenBilgi),
    /// Çalma bitti (açıldı, reddedildi, vazgeçildi ya da süresi doldu)
    CalanBitti { cevapsiz: bool },
    /// Doğrudan mesaj geldi (`ad`: kayıtlıysa rehberdeki adı, değilse kendine verdiği ad)
    Yazi { no: String, ad: String, metin: String, z: u64 },
    /// Gönderdiğimiz doğrudan mesaj karşıya ulaştı
    Iletildi { no: String, z: u64 },
}

pub type OlayFn = Arc<dyn Fn(Olay) + Send + Sync>;

#[derive(Default)]
struct Ben {
    ad: String,
    rahatsiz: bool,
    gorsel: Option<Arc<Vec<u8>>>,
    /// Bir görüşmedeyiz; ekip odasındaysak o ekip
    gorusmede: bool,
    oda: Option<String>,
}

#[derive(Default)]
struct Durum {
    ekipler: Vec<Ekip>,
    ben: Ben,
    aramalar: Vec<Arama>,
    gelen: Option<Gelen>,
    /// Bize gelen eski çağrılar ve verdiğimiz yanıt (yanıt kaybolursa yinelenir)
    eski: VecDeque<(String, Yanit)>,
    duyur: bool,
    gorsel_duyur: bool,
    /// Listenin son bildirilen özeti
    ozet: Vec<u8>,
    /// Başka bir yerden (doğrudan arama) çalan bir çağrı var mı
    dis_mesgul: Option<MesgulFn>,
}

/// "Şu an başka bir çağrı çalıyor mu?"
pub type MesgulFn = Arc<dyn Fn() -> bool + Send + Sync>;

struct Ic {
    st: Mutex<Durum>,
    cv: Condvar,
    sinyal: Mutex<Option<Arc<Signal>>>,
    olay: OlayFn,
    calisiyor: AtomicBool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct UyeDurum {
    pub id: String,
    pub ad: String,
    pub ben: bool,
    pub hal: Hal,
    pub oda: bool,
    pub gorsel: Option<String>,
    pub arama: Option<AramaDurum>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct EkipDurum {
    pub id: String,
    pub ad: String,
    pub uyeler: Vec<UyeDurum>,
    pub cevapsiz: Vec<Cevapsiz>,
    /// Buluşma sunucularına bağlı mıyız
    pub bagli: bool,
}

pub struct Ekipler {
    ic: Arc<Ic>,
    is: Mutex<Option<JoinHandle<()>>>,
    /// Bağlantıyı değiştiren işler (kur, katıl, ayrıl, bağlan, kes) sırayla
    baglanti: Mutex<bool>,
}

impl Ekipler {
    /// Bağlanmaz: önce `baglan()` çağrılmalı.
    pub fn new(kayitlar: Vec<Kayit>, olay: OlayFn) -> Ekipler {
        let st = Durum { ekipler: kayitlar.into_iter().filter_map(Ekip::yeni).take(MAX_EKIP).collect(), ..Default::default() };
        let ic = Arc::new(Ic { st: Mutex::new(st), cv: Condvar::new(), sinyal: Mutex::new(None), olay, calisiyor: AtomicBool::new(true) });
        let i = ic.clone();
        let is = thread::Builder::new().name("mokoko-ekip".into()).spawn(move || i.dongu()).ok();
        Ekipler { ic, is: Mutex::new(is), baglanti: Mutex::new(false) }
    }

    pub fn kayitlar(&self) -> Vec<Kayit> {
        self.ic.st.lock().unwrap().ekipler.iter().filter(|e| !e.deneme).map(|e| e.k.clone()).collect()
    }

    /// Buluşma sunucularına bağlanır ve çevrimiçi görünür. Ekip yoksa hiçbir yere bağlanılmaz.
    pub fn baglan(&self) {
        let mut acik = self.baglanti.lock().unwrap();
        if !*acik {
            *acik = true;
            self.yeniden_bagla(true);
        }
    }

    /// Çevrimdışı olur: sunucularla bağlantı tamamen kesilir (Ghost modu).
    pub fn kes(&self) {
        let mut acik = self.baglanti.lock().unwrap();
        *acik = false;
        self.cagrilari_bitir();
        self.yeniden_bagla(false);
    }

    fn yeniden_bagla(&self, ac: bool) {
        let eski = self.ic.sinyal.lock().unwrap().take();
        if let Some(s) = eski {
            if !ac {
                let giden = self.ic.st.lock().unwrap().duyurular(Some(Hal::Yok));
                yolla(&s, giden);
                thread::sleep(Duration::from_millis(200));
            }
            s.stop();
        }
        let konular: Vec<(String, String)> = self.ic.st.lock().unwrap().ekipler.iter().map(|e| (e.id.clone(), e.konu.clone())).collect();
        if ac && !konular.is_empty() {
            let w = Arc::downgrade(&self.ic);
            let idler: Vec<String> = konular.iter().map(|k| k.0.clone()).collect();
            let s = Signal::coklu(
                konular.into_iter().map(|k| k.1).collect(),
                Arc::new(move |i, sub, p| {
                    if let Some(ic) = w.upgrade() {
                        ic.gelen(&idler[i], sub, p);
                    }
                }),
            );
            *self.ic.sinyal.lock().unwrap() = Some(Arc::new(s));
        }
        self.ic.st.lock().unwrap().canlilari_unut(ac);
        (self.ic.olay)(Olay::Liste);
        self.ic.cv.notify_all();
    }

    /// Adımız, "rahatsız etme" ve görüşme durumumuz
    pub fn ben(&self, ad: &str, rahatsiz: bool) {
        let mut st = self.ic.st.lock().unwrap();
        let ad = clip_name(ad, 40);
        if st.ben.ad != ad || st.ben.rahatsiz != rahatsiz {
            (st.ben.ad, st.ben.rahatsiz) = (ad, rahatsiz);
            st.duyur = true;
            self.ic.cv.notify_all();
        }
    }

    /// `oda`: ekibin görüşme odasındaysak o ekibin kimliği
    pub fn gorusme(&self, gorusmede: bool, oda: Option<&str>) {
        let mut st = self.ic.st.lock().unwrap();
        st.ben.gorusmede = gorusmede;
        st.ben.oda = oda.map(str::to_string);
        st.duyur = true;
        drop(st);
        if !gorusmede {
            self.iptal(None); // çıktık: boşuna çalmasın
        }
        self.ic.cv.notify_all();
    }

    /// Başka bir çağrı çalarken gelen ekip çağrısı "başka bir çağrıda" yanıtını alır.
    pub fn mesgul_ayarla(&self, f: MesgulFn) {
        self.ic.st.lock().unwrap().dis_mesgul = Some(f);
    }

    /// Ekipte görünen küçük görselimiz
    pub fn gorsel(&self, g: Option<Arc<Vec<u8>>>) {
        let mut st = self.ic.st.lock().unwrap();
        let g = g.filter(|g| gecerli_gorsel(g));
        if st.ben.gorsel != g {
            st.ben.gorsel = g;
            st.gorsel_duyur = true;
            self.ic.cv.notify_all();
        }
    }

    pub fn kur(&self, ad: &str) -> Result<String, String> {
        let ad = clip_name(ad, 40);
        if ad.is_empty() {
            return Err("Ekibin adını yaz.".into());
        }
        let acik = self.baglanti.lock().unwrap();
        let e = self.ekle(random_bytes::<32>(), ad, false)?;
        self.yeniden_bagla(*acik);
        (self.ic.olay)(Olay::Kaydet);
        Ok(e)
    }

    fn ekle(&self, anahtar: [u8; 32], ad: String, deneme: bool) -> Result<String, String> {
        let mut st = self.ic.st.lock().unwrap();
        let k = Kayit { ad, anahtar: hex(&anahtar), kimlik: hex(&random_bytes::<32>()), uyeler: vec![], ayrilan: vec![], cevapsiz: vec![] };
        let mut e = Ekip::yeni(k).ok_or("Ekip kurulamadı")?;
        if st.ekipler.iter().any(|x| x.id == e.id) {
            return Err("Bu ekiptesin zaten.".into());
        }
        if st.ekipler.len() >= MAX_EKIP {
            return Err(format!("En fazla {MAX_EKIP} ekipte olabilirsin."));
        }
        e.deneme = deneme;
        let id = e.id.clone();
        st.ekipler.push(e);
        Ok(id)
    }

    /// Davet koduyla katılır. Ekip doluysa ya da sunuculara ulaşılamazsa katılmaz.
    pub fn katil(&self, kod: &str) -> Result<String, String> {
        let (anahtar, ad) = kod_oku(kod).ok_or("Davet kodu geçersiz. Kodun tamamını yapıştırdığından emin ol.")?;
        let acik = self.baglanti.lock().unwrap();
        if !*acik {
            return Err("Ekip bağlantısı kapalı.".into());
        }
        let id = self.ekle(anahtar, ad, true)?;
        self.yeniden_bagla(true);
        let t = Instant::now();
        while self.bagli() == 0 && t.elapsed() < Duration::from_secs(8) {
            thread::sleep(Duration::from_millis(50));
        }
        let hata = if self.bagli() == 0 {
            Some("Ekip sunucularına ulaşılamadı. İnternet bağlantını ya da güvenlik duvarını kontrol et (TCP 1883 portu açık olmalı).".to_string())
        } else {
            thread::sleep(Duration::from_millis(1500)); // üyelerin kalıcı duyuruları gelsin
            let st = self.ic.st.lock().unwrap();
            let n = st.ekipler.iter().find(|e| e.id == id).map_or(0, |e| e.k.uyeler.len());
            (n >= MAX_UYE).then(|| format!("Ekip dolu ({MAX_UYE}/{MAX_UYE} kişi)."))
        };
        {
            let mut st = self.ic.st.lock().unwrap();
            if hata.is_some() {
                st.ekipler.retain(|e| e.id != id);
            } else if let Some(e) = st.ekipler.iter_mut().find(|e| e.id == id) {
                e.deneme = false;
            }
            st.duyur = true;
            st.gorsel_duyur = true;
        }
        if let Some(h) = hata {
            self.yeniden_bagla(true);
            return Err(h);
        }
        self.ic.cv.notify_all();
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
        Ok(id)
    }

    pub fn ayril(&self, id: &str) {
        let acik = self.baglanti.lock().unwrap();
        self.iptal(Some((id, None)));
        let giden = {
            let mut st = self.ic.st.lock().unwrap();
            let z = unix_ms();
            let Some(e) = st.ekipler.iter_mut().find(|e| e.id == id) else { return };
            let d = Duyuru { z, ad: String::new(), hal: Hal::Ayrildi, oda: false };
            let (ben, govde) = (e.ben.clone(), serde_json::to_vec(&d).unwrap_or_default());
            let duyuru = e.mesaj(ben, &govde, true);
            let gorsel = Giden { konu: format!("{}/g-{}", e.konu, e.ben), veri: vec![], kalici: true };
            st.ekipler.retain(|e| e.id != id);
            if st.gelen.as_ref().is_some_and(|g| g.ekip == id) {
                st.gelen = None;
            }
            vec![duyuru, gorsel]
        };
        let s = self.ic.sinyal.lock().unwrap().clone();
        if let Some(s) = s {
            yolla(&s, giden);
            thread::sleep(Duration::from_millis(200));
        }
        self.yeniden_bagla(*acik);
        (self.ic.olay)(Olay::Kaydet);
    }

    pub fn kod(&self, id: &str) -> Option<String> {
        let st = self.ic.st.lock().unwrap();
        let e = st.ekipler.iter().find(|e| e.id == id)?;
        Some(kod_yaz(&unhex::<32>(&e.k.anahtar)?, &e.k.ad))
    }

    /// Ekibin görüşme odası: adı ve anahtarları
    pub fn oda(&self, id: &str) -> Option<(String, RoomKeys)> {
        let st = self.ic.st.lock().unwrap();
        let e = st.ekipler.iter().find(|e| e.id == id)?;
        Some((e.k.ad.clone(), ekip_keys(&unhex::<32>(&e.k.anahtar)?).oda))
    }

    fn bagli(&self) -> usize {
        self.ic.sinyal.lock().unwrap().as_ref().map_or(0, |s| s.connected())
    }

    pub fn liste(&self) -> Vec<EkipDurum> {
        let bagli = self.bagli() > 0;
        self.ic.st.lock().unwrap().liste(bagli)
    }

    pub fn uye_gorsel(&self, id: &str, uye: &str) -> Option<Arc<Vec<u8>>> {
        let st = self.ic.st.lock().unwrap();
        let e = st.ekipler.iter().find(|e| e.id == id)?;
        Some(e.canli.get(uye)?.gorsel.as_ref()?.1.clone())
    }

    /// Üyeyi (None: çevrimiçi olan ve odada olmayan herkesi) çaldırır. Kaç kişinin çaldırıldığını verir.
    pub fn cal(&self, id: &str, uye: Option<&str>) -> Result<usize, String> {
        if self.bagli() == 0 {
            return Err("Ekip sunucularına bağlı değilsin.".into());
        }
        let simdi = unix_ms();
        let n = {
            let mut st = self.ic.st.lock().unwrap();
            let st = &mut *st;
            let e = st.ekipler.iter().find(|e| e.id == id).ok_or("Ekip bulunamadı")?;
            let kimler: Vec<String> = e
                .k
                .uyeler
                .iter()
                .filter(|u| uye.is_none_or(|x| x == u.id))
                .filter(|u| {
                    let hal = e.hal_of(&u.id, simdi);
                    matches!(hal, Hal::Acik | Hal::Gorusmede) || (uye.is_some() && hal == Hal::Rahatsiz)
                })
                .filter(|u| !e.canli.get(&u.id).is_some_and(|c| c.oda))
                .map(|u| u.id.clone())
                .collect();
            if kimler.is_empty() {
                return Err(if uye.is_some() { "Bu kişi şu an çaldırılamıyor." } else { "Çaldırılacak çevrimiçi kimse yok." }.into());
            }
            let now = Instant::now();
            let mut n = 0;
            for u in kimler {
                if st.aramalar.iter().any(|a| a.ekip == id && a.uye == u && a.bitti.is_none()) {
                    continue; // zaten çalıyor
                }
                st.aramalar.retain(|a| !(a.ekip == id && a.uye == u));
                st.aramalar.push(Arama {
                    ekip: id.into(),
                    uye: u,
                    c: hex(&random_bytes::<8>()),
                    bas: now,
                    son: now - CAL_ARA,
                    durum: AramaDurum::Araniyor,
                    bitti: None,
                });
                n += 1;
            }
            n
        };
        self.ic.cv.notify_all();
        Ok(n)
    }

    /// Çaldırmaktan vazgeçer. `kim`: (ekip, üye); üye None ise ekipteki herkes, `kim` None ise bütün çağrılar.
    pub fn iptal(&self, kim: Option<(&str, Option<&str>)>) {
        let giden = {
            let mut st = self.ic.st.lock().unwrap();
            let uyar = |a: &Arama| kim.is_none_or(|(e, u)| a.ekip == e && u.is_none_or(|u| a.uye == u));
            let (bizim, kalan): (Vec<_>, Vec<_>) = std::mem::take(&mut st.aramalar).into_iter().partition(uyar);
            st.aramalar = kalan;
            bizim.iter().filter(|a| a.bitti.is_none()).filter_map(|a| st.iptal_mesaji(a)).collect()
        };
        self.ic.yolla(giden);
        self.ic.cv.notify_all();
    }

    /// Bizi çaldırana yanıt. Açılıyorsa girilecek ekibin kimliğini verir (çağrı bu arada bittiyse None).
    pub fn yanitla(&self, cagri: &str, ac: bool) -> Option<String> {
        let (ekip, giden) = {
            let mut st = self.ic.st.lock().unwrap();
            let g = st.gelen.take_if(|g| g.c == cagri)?;
            let m = st.yanitla(&g.ekip, &g.uye, &g.c, if ac { Yanit::Acti } else { Yanit::Red });
            (g.ekip, m.into_iter().collect())
        };
        self.ic.yolla(giden);
        (self.ic.olay)(Olay::CalanBitti { cevapsiz: false });
        ac.then_some(ekip)
    }

    /// Şu an çalan bir çağrımız var mı. Kilitliyse "yok" der: doğrudan aramaların kilidiyle kilitlenme olmasın.
    pub fn caliyor(&self) -> bool {
        self.ic.st.try_lock().is_ok_and(|s| s.gelen.is_some())
    }

    pub fn gelen(&self) -> Option<GelenBilgi> {
        let st = self.ic.st.lock().unwrap();
        st.gelen.as_ref().and_then(|g| st.gelen_bilgi(g))
    }

    pub fn cevapsiz_sil(&self, id: &str) {
        if let Some(e) = self.ic.st.lock().unwrap().ekipler.iter_mut().find(|e| e.id == id) {
            e.k.cevapsiz.clear();
        }
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    fn cagrilari_bitir(&self) {
        self.iptal(None);
        let c = self.ic.st.lock().unwrap().gelen.as_ref().map(|g| g.c.clone());
        if let Some(c) = c {
            self.yanitla(&c, false);
        }
    }

    /// Uygulama kapanıyor: çevrimdışı olduğumuzu söyler.
    pub fn stop(&self) {
        if self.ic.calisiyor.swap(false, Ordering::SeqCst) {
            self.kes();
            self.ic.cv.notify_all();
            if let Some(t) = self.is.lock().unwrap().take() {
                let _ = t.join();
            }
        }
    }
}

impl Drop for Ekipler {
    fn drop(&mut self) {
        self.stop();
    }
}

fn gecerli_gorsel(g: &[u8]) -> bool {
    g.len() <= GORSEL_EN_COK && crate::portre::webp_boyut(g).is_some()
}

fn yolla(s: &Signal, giden: Vec<Giden>) {
    for g in giden {
        s.yayinla(&g.konu, &g.veri, g.kalici);
    }
}

impl Durum {
    /// Bütün ekiplerdeki durumumuz. `hal` verilmezse şu anki.
    fn duyurular(&mut self, hal: Option<Hal>) -> Vec<Giden> {
        let z = unix_ms();
        let (ad, ben) = (self.ben.ad.clone(), &self.ben);
        let simdiki = if ben.rahatsiz {
            Hal::Rahatsiz
        } else if ben.gorusmede {
            Hal::Gorusmede
        } else {
            Hal::Acik
        };
        let oda = if hal.is_none() { ben.oda.clone() } else { None };
        self.ekipler
            .iter_mut()
            .filter(|e| !e.deneme)
            .map(|e| {
                let d = Duyuru { z, ad: ad.clone(), hal: hal.unwrap_or(simdiki), oda: oda.as_deref() == Some(&e.id) };
                let ben = e.ben.clone();
                e.mesaj(ben, &serde_json::to_vec(&d).unwrap_or_default(), true)
            })
            .collect()
    }

    fn gorsel_duyurulari(&mut self) -> Vec<Giden> {
        // Zamanı başa yazılır: eski görsel yenisinin yerine geçmesin. Görsel yoksa yalnızca zaman gider.
        let mut govde = unix_ms().to_be_bytes().to_vec();
        if let Some(g) = &self.ben.gorsel {
            govde.extend_from_slice(g);
        }
        self.ekipler
            .iter_mut()
            .filter(|e| !e.deneme)
            .map(|e| {
                let sub = format!("g-{}", e.ben);
                e.mesaj(sub, &govde, true)
            })
            .collect()
    }

    fn canlilari_unut(&mut self, ac: bool) {
        self.duyur = ac;
        self.gorsel_duyur = ac;
        if !ac {
            for e in &mut self.ekipler {
                for c in e.canli.values_mut() {
                    (c.hal, c.oda) = (None, false);
                }
            }
        }
    }

    fn iptal_mesaji(&mut self, a: &Arama) -> Option<Giden> {
        let e = self.ekipler.iter_mut().find(|e| e.id == a.ekip)?;
        Some(e.cagri(&Cagri::Iptal { z: unix_ms(), c: a.c.clone(), kime: a.uye.clone() }))
    }

    fn yanitla(&mut self, ekip: &str, kime: &str, c: &str, y: Yanit) -> Option<Giden> {
        if y != Yanit::Caliyor {
            self.eski.retain(|(x, _)| x != c);
            self.eski.push_back((c.into(), y));
            if self.eski.len() > 64 {
                self.eski.pop_front();
            }
        }
        let e = self.ekipler.iter_mut().find(|e| e.id == ekip)?;
        Some(e.cagri(&Cagri::Yanit { z: unix_ms(), c: c.into(), kime: kime.into(), y }))
    }

    fn cevapsiz(&mut self, ekip: &str, uye: &str) {
        if let Some(e) = self.ekipler.iter_mut().find(|e| e.id == ekip) {
            let ad = e.ad_of(uye);
            e.k.cevapsiz.push(Cevapsiz { uye: uye.into(), ad, zaman: unix_ms() });
            if e.k.cevapsiz.len() > CEVAPSIZ_EN_COK {
                e.k.cevapsiz.remove(0);
            }
        }
    }

    fn gelen_bilgi(&self, g: &Gelen) -> Option<GelenBilgi> {
        let e = self.ekipler.iter().find(|e| e.id == g.ekip)?;
        Some(GelenBilgi {
            cagri: g.c.clone(),
            ekip: g.ekip.clone(),
            ekip_ad: e.k.ad.clone(),
            uye: g.uye.clone(),
            ad: e.ad_of(&g.uye),
            gorsel: e.canli.get(&g.uye).and_then(|c| c.gorsel.as_ref()).map(|g| g.0.clone()),
        })
    }

    fn liste(&self, bagli: bool) -> Vec<EkipDurum> {
        let simdi = unix_ms();
        self.ekipler
            .iter()
            .filter(|e| !e.deneme)
            .map(|e| {
                let ben_hal = match &self.ben {
                    _ if !bagli => Hal::Yok,
                    b if b.rahatsiz => Hal::Rahatsiz,
                    b if b.gorusmede => Hal::Gorusmede,
                    _ => Hal::Acik,
                };
                let mut uyeler = vec![UyeDurum {
                    id: e.ben.clone(),
                    ad: self.ben.ad.clone(),
                    ben: true,
                    hal: ben_hal,
                    oda: self.ben.oda.as_deref() == Some(&e.id),
                    gorsel: None,
                    arama: None,
                }];
                uyeler.extend(e.k.uyeler.iter().map(|u| {
                    let c = e.canli.get(&u.id);
                    let hal = if bagli { e.hal_of(&u.id, simdi) } else { Hal::Yok };
                    UyeDurum {
                        id: u.id.clone(),
                        ad: u.ad.clone(),
                        ben: false,
                        hal,
                        oda: hal != Hal::Yok && c.is_some_and(|c| c.oda),
                        gorsel: c.and_then(|c| c.gorsel.as_ref()).map(|g| g.0.clone()),
                        arama: self.aramalar.iter().find(|a| a.ekip == e.id && a.uye == u.id).map(|a| a.durum),
                    }
                }));
                EkipDurum { id: e.id.clone(), ad: e.k.ad.clone(), uyeler, cevapsiz: e.k.cevapsiz.clone(), bagli }
            })
            .collect()
    }
}

impl Ic {
    fn yolla(&self, giden: Vec<Giden>) {
        if giden.is_empty() {
            return;
        }
        let s = self.sinyal.lock().unwrap().clone();
        if let Some(s) = s {
            yolla(&s, giden);
        }
    }

    fn gelen(&self, ekip: &str, sub: &str, veri: &[u8]) {
        if veri.is_empty() || veri.len() > GORSEL_EN_COK + 512 {
            return;
        }
        let (tur, kimlik) = match sub.split_once('-') {
            Some((t @ ("g" | "m"), k)) => (t, k),
            _ => ("", sub),
        };
        let mut olaylar = Vec::new();
        let mut giden = Vec::new();
        {
            let mut g = self.st.lock().unwrap();
            let st = &mut *g;
            let Some(e) = st.ekipler.iter_mut().find(|e| e.id == ekip) else { return };
            if kimlik == e.ben || kimlik.len() != 32 {
                return;
            }
            let Some(govde) = coz(&e.crypto, &e.konu, sub, kimlik, veri) else { return };
            match tur {
                "g" => {
                    if e.k.ayrilan.iter().any(|a| a == kimlik) || (e.canli.len() >= 4 * MAX_UYE && !e.canli.contains_key(kimlik)) {
                        return;
                    }
                    let resim = govde.get(8..).unwrap_or_default();
                    let c = e.canli.entry(kimlik.into()).or_default();
                    let ozet = hex(&Sha256::digest(&govde)[..8]);
                    // Aynı görsel üç sunucudan da gelir; daha eskisi kabul edilmez (zaman, özetin yanında durur).
                    let z = govde.get(..8).map(|b| u64::from_be_bytes(b.try_into().unwrap())).unwrap_or(0);
                    let eski = c.gorsel.as_ref().and_then(|g| u64::from_str_radix(g.0.split('.').next().unwrap_or(""), 16).ok()).unwrap_or(0);
                    if z <= eski {
                        return;
                    }
                    c.gorsel = gecerli_gorsel(resim).then(|| (format!("{z:x}.{ozet}"), Arc::new(resim.to_vec())));
                }
                "m" => {
                    let Ok(c) = serde_json::from_slice::<Cagri>(&govde) else { return };
                    if e.k.uyeler.iter().any(|u| u.id == kimlik) {
                        let ben = e.ben.clone();
                        st.cagri_isle(ekip, kimlik, &ben, c, &mut giden, &mut olaylar);
                    }
                }
                _ => {
                    let Ok(d) = serde_json::from_slice::<Duyuru>(&govde) else { return };
                    let deneme = e.deneme;
                    uye_isle(e, kimlik, d, &mut olaylar);
                    if deneme {
                        olaylar.clear(); // katılırken var olan üyeler "katıldı" sayılmaz
                    }
                }
            }
        }
        self.yolla(giden);
        for o in olaylar {
            (self.olay)(o);
        }
        self.cv.notify_all();
    }

    fn dongu(&self) {
        let mut son_duyuru = Instant::now() - HER;
        let mut bagliydi = 0;
        while self.calisiyor.load(Ordering::SeqCst) {
            let bagli = self.sinyal.lock().unwrap().as_ref().map_or(0, |s| s.connected());
            let mut giden = Vec::new();
            let mut olaylar = Vec::new();
            let hizli;
            {
                let mut g = self.st.lock().unwrap();
                let st = &mut *g;
                let now = Instant::now();
                if bagli > 0 {
                    // Yeni bağlanan sunucuda duyurumuz yok: hepsini yeniden gönder.
                    if st.duyur || bagli > bagliydi || now - son_duyuru >= HER {
                        son_duyuru = now;
                        st.duyur = false;
                        giden.extend(st.duyurular(None));
                    }
                    if st.gorsel_duyur || bagli > bagliydi {
                        st.gorsel_duyur = false;
                        giden.extend(st.gorsel_duyurulari());
                    }
                }
                bagliydi = bagli;
                st.aramalari_yurut(now, &mut giden);
                if let Some(g) = st.gelen.take_if(|g| now - g.son > CAL_SUS || now - g.bas > CAL_SURE + CAL_SUS) {
                    st.cevapsiz(&g.ekip, &g.uye);
                    olaylar.extend([Olay::CalanBitti { cevapsiz: true }, Olay::Kaydet]);
                }
                let ozet = serde_json::to_vec(&st.liste(bagli > 0)).unwrap_or_default();
                if ozet != st.ozet {
                    st.ozet = ozet;
                    olaylar.push(Olay::Liste);
                }
                hizli = !st.aramalar.is_empty() || st.gelen.is_some() || (bagli == 0 && st.duyur);
            }
            self.yolla(giden);
            for o in olaylar {
                (self.olay)(o);
            }
            let g = self.st.lock().unwrap();
            if !g.duyur || bagli == 0 {
                let _ = self.cv.wait_timeout(g, Duration::from_millis(if hizli { 250 } else { 2000 }));
            }
        }
    }
}

/// Üyenin duyurusu: yeni üye eklenir, ayrılan çıkarılır, adı ve durumu güncellenir.
fn uye_isle(e: &mut Ekip, kimlik: &str, d: Duyuru, olaylar: &mut Vec<Olay>) {
    if e.k.ayrilan.iter().any(|a| a == kimlik) {
        return;
    }
    let ekip = e.k.ad.clone();
    let var = e.k.uyeler.iter().position(|u| u.id == kimlik);
    if d.z > unix_ms() + TAZE_MS {
        return; // geleceğe ait duyuru sonrakileri engellerdi
    }
    if d.hal == Hal::Ayrildi {
        e.canli.remove(kimlik);
        e.k.ayrilan.push(kimlik.into());
        if e.k.ayrilan.len() > 64 {
            e.k.ayrilan.remove(0);
        }
        if let Some(i) = var {
            let ad = e.k.uyeler.remove(i).ad;
            olaylar.push(Olay::Ayrildi { ekip, ad });
        }
        olaylar.push(Olay::Kaydet);
        return;
    }
    let ad = match clip_name(&d.ad, 40) {
        a if a.is_empty() => "Misafir".to_string(),
        a => a,
    };
    match var {
        // Aynı anda katılanlar sınırı az aşabilir; yine de sınırsız büyümez.
        None if e.k.uyeler.len() >= 2 * MAX_UYE => return,
        None => {
            e.k.uyeler.push(Uye { id: kimlik.into(), ad: ad.clone() });
            olaylar.extend([Olay::Katildi { ekip, ad: ad.clone() }, Olay::Kaydet]);
        }
        Some(_) => {}
    }
    let c = e.canli.entry(kimlik.into()).or_default();
    // Bağlantıyı kesip yeniden kurunca aynı kalıcı duyuru yine gelir: durumu o zaman yeniden öğreniriz.
    if d.z < c.z || (d.z == c.z && c.hal.is_some()) {
        return;
    }
    (c.z, c.hal, c.oda) = (d.z, Some(d.hal), d.oda);
    if let Some(u) = e.k.uyeler.iter_mut().find(|u| u.id == kimlik && u.ad != ad) {
        u.ad = ad;
        olaylar.push(Olay::Kaydet);
    }
}

impl Durum {
    fn cagri_isle(&mut self, ekip: &str, kimden: &str, ben: &str, c: Cagri, giden: &mut Vec<Giden>, olaylar: &mut Vec<Olay>) {
        let (Cagri::Cal { z, kime, .. } | Cagri::Iptal { z, kime, .. } | Cagri::Yanit { z, kime, .. }) = &c;
        if kime != ben || unix_ms().abs_diff(*z) > TAZE_MS {
            return;
        }
        let now = Instant::now();
        match c {
            Cagri::Cal { c, .. } => {
                if c.len() > 32 {
                    return;
                }
                if let Some(g) = self.gelen.as_mut().filter(|g| g.c == c && g.uye == kimden) {
                    // Üç sunucudan gelen kopyalar için bir kez yanıtla
                    if now - g.son > Duration::from_millis(900) {
                        g.son = now;
                        giden.extend(self.yanitla(ekip, kimden, &c, Yanit::Caliyor));
                    }
                    return;
                }
                if let Some((_, y)) = self.eski.iter().find(|(x, _)| *x == c) {
                    let y = *y;
                    giden.extend(self.yanitla(ekip, kimden, &c, y)); // yanıtımız kaybolmuş
                    return;
                }
                let y = if self.ben.oda.as_deref() == Some(ekip) {
                    Yanit::Acti // zaten aynı odadayız
                } else if self.ben.rahatsiz {
                    Yanit::Rahatsiz
                } else if self.gelen.is_some() || self.dis_mesgul.as_ref().is_some_and(|f| f()) {
                    Yanit::Mesgul
                } else {
                    Yanit::Caliyor
                };
                giden.extend(self.yanitla(ekip, kimden, &c, y));
                match y {
                    Yanit::Caliyor => {
                        let g = Gelen { ekip: ekip.into(), uye: kimden.into(), c, bas: now, son: now };
                        olaylar.extend(self.gelen_bilgi(&g).map(Olay::Calan));
                        self.gelen = Some(g);
                    }
                    Yanit::Rahatsiz | Yanit::Mesgul => {
                        self.cevapsiz(ekip, kimden);
                        olaylar.push(Olay::Kaydet);
                    }
                    _ => {}
                }
            }
            Cagri::Iptal { c, .. } => {
                if let Some(g) = self.gelen.take_if(|g| g.c == c && g.uye == kimden) {
                    // Geç kalan bir "çaldırıyorum" yeniden çaldırmasın
                    self.eski.push_back((g.c, Yanit::Red));
                    self.cevapsiz(ekip, kimden);
                    olaylar.extend([Olay::CalanBitti { cevapsiz: true }, Olay::Kaydet]);
                } else if !self.eski.iter().any(|(x, _)| *x == c) && c.len() <= 32 {
                    self.eski.push_back((c, Yanit::Red));
                }
            }
            Cagri::Yanit { c, y, .. } => {
                if let Some(a) = self.aramalar.iter_mut().find(|a| a.c == c && a.uye == kimden && a.bitti.is_none()) {
                    a.durum = match y {
                        Yanit::Caliyor => AramaDurum::Caliyor,
                        Yanit::Acti => AramaDurum::Acti,
                        Yanit::Red => AramaDurum::Red,
                        Yanit::Rahatsiz => AramaDurum::Rahatsiz,
                        Yanit::Mesgul => AramaDurum::Mesgul,
                    };
                    if y != Yanit::Caliyor {
                        a.bitti = Some(now);
                    }
                }
            }
        }
    }

    fn aramalari_yurut(&mut self, now: Instant, giden: &mut Vec<Giden>) {
        let mut aramalar = std::mem::take(&mut self.aramalar);
        for a in &mut aramalar {
            if a.bitti.is_some() {
                continue;
            }
            if now - a.bas >= CAL_SURE {
                a.durum = AramaDurum::Cevapsiz;
                a.bitti = Some(now);
                giden.extend(self.iptal_mesaji(a));
            } else if now - a.son >= CAL_ARA {
                a.son = now;
                if let Some(e) = self.ekipler.iter_mut().find(|e| e.id == a.ekip) {
                    giden.push(e.cagri(&Cagri::Cal { z: unix_ms(), c: a.c.clone(), kime: a.uye.clone() }));
                }
            }
        }
        aramalar.retain(|a| a.bitti.is_none_or(|b| now - b < SONUC_SURE));
        self.aramalar = aramalar;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ekip(anahtar: [u8; 32]) -> Ekip {
        Ekip::yeni(Kayit { ad: "Ekip".into(), anahtar: hex(&anahtar), kimlik: hex(&random_bytes::<32>()), uyeler: vec![], ayrilan: vec![], cevapsiz: vec![] }).unwrap()
    }

    /// Ağsız bir üye: gelen mesajları işler, gönderdiklerini biriktirir.
    struct Sahte {
        ic: Arc<Ic>,
        olaylar: Arc<Mutex<Vec<Olay>>>,
    }
    impl Sahte {
        fn yeni(anahtar: [u8; 32], ad: &str) -> Sahte {
            let olaylar = Arc::new(Mutex::new(vec![]));
            let o = olaylar.clone();
            let st = Durum { ekipler: vec![ekip(anahtar)], ben: Ben { ad: ad.into(), ..Default::default() }, ..Default::default() };
            let ic = Arc::new(Ic {
                st: Mutex::new(st),
                cv: Condvar::new(),
                sinyal: Mutex::new(None),
                olay: Arc::new(move |x| o.lock().unwrap().push(x)),
                calisiyor: AtomicBool::new(true),
            });
            Sahte { ic, olaylar }
        }
        fn st(&self) -> std::sync::MutexGuard<'_, Durum> {
            self.ic.st.lock().unwrap()
        }
        fn kimlik(&self) -> String {
            self.st().ekipler[0].ben.clone()
        }
        fn al(&self, g: &Giden) {
            let (id, konu) = {
                let st = self.st();
                (st.ekipler[0].id.clone(), st.ekipler[0].konu.clone())
            };
            let sub = g.konu.strip_prefix(&format!("{konu}/")).unwrap().to_string();
            self.ic.gelen(&id, &sub, &g.veri);
        }
        fn duyuru(&self, hal: Option<Hal>) -> Giden {
            thread::sleep(Duration::from_millis(2)); // zaman damgası ilerlesin
            self.st().duyurular(hal).remove(0)
        }
        fn cagri(&self, c: Cagri) -> Giden {
            self.st().ekipler[0].cagri(&c)
        }
    }

    #[test]
    fn kod_gidis_donus() {
        let a = random_bytes::<32>();
        let k = kod_yaz(&a, "Gece Kuşları 🦉");
        println!("{k} ({} karakter)", k.len());
        assert_eq!(kod_oku(&k), Some((a, "Gece Kuşları 🦉".into())));
        assert_eq!(kod_oku(&format!("Ekibime gel!\nKod: {}\n(uygulamayı aç)", k.to_lowercase())).unwrap().0, a);
        let mut bozuk = k.clone().into_bytes();
        bozuk[20] = if bozuk[20] == b'a' { b'b' } else { b'a' };
        assert_eq!(kod_oku(std::str::from_utf8(&bozuk).unwrap()), None);
        for s in ["", "GOS-EKIP-", "GOS-EKIP-abc", "merhaba", &k[..k.len() - 12]] {
            assert_eq!(kod_oku(s), None, "{s}");
        }
    }

    /// Başkasının adına konuşulamaz, başka ekibin ya da başka konunun mesajı kabul edilmez.
    #[test]
    fn imza_denetimi() {
        let a = random_bytes::<32>();
        let (mut x, y, mut baska) = (ekip(a), ekip(a), ekip(random_bytes::<32>()));
        let sub = x.ben.clone();
        let g = x.mesaj(sub.clone(), b"{}", true);
        assert_eq!(coz(&y.crypto, &y.konu, &sub, &sub, &g.veri).as_deref(), Some(&b"{}"[..]));
        assert_eq!(coz(&y.crypto, &y.konu, &format!("m-{sub}"), &sub, &g.veri), None, "başka konuda yinelendi");
        assert_eq!(coz(&y.crypto, &y.konu, &y.ben, &y.ben, &g.veri), None, "başkasının kimliği");
        let g2 = baska.mesaj(sub.clone(), b"{}", true);
        assert_eq!(coz(&y.crypto, &y.konu, &sub, &sub, &g2.veri), None, "başka ekip");
    }

    #[test]
    fn uyelik() {
        let a = random_bytes::<32>();
        let (x, y) = (Sahte::yeni(a, "Ayla"), Sahte::yeni(a, "Barış"));
        let eski = y.duyuru(None);
        x.al(&eski);
        {
            let l = x.st().liste(true);
            assert_eq!((l[0].uyeler.len(), l[0].uyeler[1].ad.as_str(), l[0].uyeler[1].hal), (2, "Barış", Hal::Acik));
        }
        assert!(matches!(&x.olaylar.lock().unwrap()[0], Olay::Katildi { ad, .. } if ad == "Barış"));
        // Ad değişir; eski duyuru yeniden gelirse geri dönmez
        y.st().ben.ad = "Barış K.".into();
        x.al(&y.duyuru(Some(Hal::Yok)));
        x.al(&eski);
        let l = x.st().liste(true);
        assert_eq!((l[0].uyeler[1].ad.as_str(), l[0].uyeler[1].hal), ("Barış K.", Hal::Yok));
        // Ayrılan, geride kalan eski duyurusuyla geri gelmez
        let ara = y.duyuru(None);
        x.al(&y.duyuru(Some(Hal::Ayrildi)));
        x.al(&ara);
        assert_eq!(x.st().liste(true)[0].uyeler.len(), 1);
        assert!(x.st().ekipler[0].k.cevapsiz.is_empty());
    }

    #[test]
    fn caldirma() {
        let a = random_bytes::<32>();
        let (x, y) = (Sahte::yeni(a, "Ayla"), Sahte::yeni(a, "Barış"));
        let cal = |c: &str| x.cagri(Cagri::Cal { z: unix_ms(), c: c.into(), kime: y.kimlik() });
        // Üye olduğu bilinmeyen biri çaldıramaz
        y.al(&cal("c0"));
        assert!(y.st().gelen.is_none());
        y.al(&x.duyuru(None));
        // Çalar; aynı çağrının kopyaları bir kez sayılır
        y.al(&cal("c1"));
        y.al(&cal("c1"));
        assert_eq!(y.olaylar.lock().unwrap().iter().filter(|o| matches!(o, Olay::Calan(_))).count(), 1);
        // Vazgeçilince susar, cevapsız yazılır, geç kalan kopya yeniden çaldırmaz
        y.al(&x.cagri(Cagri::Iptal { z: unix_ms(), c: "c1".into(), kime: y.kimlik() }));
        y.al(&cal("c1"));
        assert!(y.st().gelen.is_none());
        assert_eq!(y.st().ekipler[0].k.cevapsiz.len(), 1);
        // Rahatsız etme: çalmaz, cevapsız yazılır
        y.st().ben.rahatsiz = true;
        y.al(&cal("c2"));
        assert!(y.st().gelen.is_none());
        assert_eq!(y.st().ekipler[0].k.cevapsiz.len(), 2);
        y.st().ben.rahatsiz = false;
        // Eski ve başkasına giden çağrılar çalmaz
        y.al(&x.cagri(Cagri::Cal { z: unix_ms() - TAZE_MS - 1000, c: "c3".into(), kime: y.kimlik() }));
        y.al(&x.cagri(Cagri::Cal { z: unix_ms(), c: "c4".into(), kime: x.kimlik() }));
        assert!(y.st().gelen.is_none());
    }

    /// Gerçek sunucularla: kur, katıl, gör, çaldır, aç, reddet, çevrimdışı ol. İnternet gerekir.
    #[test]
    #[ignore]
    fn gercek_ekip() {
        let kisi = |ad: &str| {
            let o = Arc::new(Mutex::new(Vec::<Olay>::new()));
            let o2 = o.clone();
            let e = Ekipler::new(vec![], Arc::new(move |x| o2.lock().unwrap().push(x)));
            e.ben(ad, false);
            e.baglan();
            (e, o)
        };
        let bekle = |ad: &str, f: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !f() {
                assert!(t.elapsed() < Duration::from_secs(20), "{ad}");
                thread::sleep(Duration::from_millis(50));
            }
            println!("{ad}: {:?}", t.elapsed());
        };
        let (a, _) = kisi("Ayla");
        let (b, _) = kisi("Barış");
        let id = a.kur("Deneme Ekibi").unwrap();
        bekle("A bağlandı", &|| a.bagli() > 0);
        assert_eq!(b.katil(&a.kod(&id).unwrap()).unwrap(), id);
        assert!(b.katil(&a.kod(&id).unwrap()).is_err(), "iki kez katıldı");
        let hal = |e: &Ekipler| e.liste().first().and_then(|l| l.uyeler.get(1).map(|u| u.hal));
        bekle("birbirini gördü", &|| hal(&a) == Some(Hal::Acik) && hal(&b) == Some(Hal::Acik));
        assert_eq!(a.oda(&id).unwrap().1.audio, b.oda(&id).unwrap().1.audio);

        let arama = |e: &Ekipler| e.liste()[0].uyeler[1].arama;
        assert_eq!(a.cal(&id, None), Ok(1));
        bekle("B'de çalıyor", &|| b.gelen().is_some());
        bekle("A çaldığını gördü", &|| arama(&a) == Some(AramaDurum::Caliyor));
        assert_eq!(b.yanitla(&b.gelen().unwrap().cagri, true), Some(id.clone()));
        bekle("A açıldığını gördü", &|| arama(&a) == Some(AramaDurum::Acti));

        assert_eq!(b.cal(&id, Some(&b.liste()[0].uyeler[1].id)), Ok(1));
        bekle("A'da çalıyor", &|| a.gelen().is_some());
        b.iptal(None);
        bekle("A sustu", &|| a.gelen().is_none());
        assert_eq!(a.liste()[0].cevapsiz.len(), 1);

        b.kes();
        bekle("B çevrimdışı", &|| hal(&a) == Some(Hal::Yok));
        assert!(a.cal(&id, None).is_err());
        b.baglan();
        bekle("B döndü", &|| hal(&a) == Some(Hal::Acik) && hal(&b) == Some(Hal::Acik));
        b.ayril(&id);
        bekle("B ayrıldı", &|| a.liste()[0].uyeler.len() == 1);
        a.ayril(&id);
        assert!(a.liste().is_empty() && a.kayitlar().is_empty());
        a.stop();
        b.stop();
    }
}
