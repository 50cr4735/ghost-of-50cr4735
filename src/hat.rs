//! Doğrudan arama ("hat"): telefon numarası gibi kişisel bir GOS kimliğiyle bire bir çaldırma.
//!
//! Sunucumuz yoktur: çağrılar da ekipler gibi herkese açık MQTT sunucularından (`signal`) geçer.
//! - Herkesin bilgisayarında kalıcı bir X25519 anahtarı vardır. **GOS kimliği** açık anahtarın özetinin ilk 80 bitidir
//!   (16 karakter, ör. `K7M2-Q9XD-4HNB-ZP3A`). Kimlikten bir konu adı türetilir: `g50/h1/<özet>`.
//! - `<konu>/k` kalıcı: açık anahtar. Arayan önce bunu alır ve özetin kimlikle tuttuğunu denetler; başkası yerine
//!   kendi anahtarını koysa da kabul edilmez.
//! - `<konu>/m` geçici: çağrı, vazgeçme ve yanıt. Her mesaj iki kişinin X25519 ortak sırrından türetilen anahtarla
//!   şifrelenir (XChaCha20-Poly1305); açık anahtarı mesajda olan gönderenin kimliği böylece kanıtlanmış olur.
//!   Sunucular çağrının içeriğini, adları ve görüşme anahtarını göremez; hangi konuya yazıldığını görür.
//!
//! **Rehber ve mesajlar:** kişiler kimliğiyle ve istenen adla bu bilgisayarda saklanır. Doğrudan mesajlar da aynı yoldan,
//! aynı şifrelemeyle gider (`Yazi`); alan "aldım" der (`Aldim`). Sunucumuz olmadığı için mesaj ancak iki GOS da açıkken
//! ulaşır: o zamana kadar gönderenin giden kutusunda bekler ve aralıklarla yeniden gönderilir (GOS kapanıp açılsa da).
//! Sesli mesaj ve çıkartmanın içeriğini alan taraf parça parça ister (`Iste`, `Parca`; bkz. `parca`); mesaj ancak içeriği
//! tamamlanınca gösterilir ve "aldım" denir.
//!
//! **Fotoğraf:** kullanıcının küçük görseli yalnızca kendisinin yazdığı, aradığı ya da çağrısını açtığı kişilere, o
//! mesajın içinde (şifreli) gider. Alan taraf "aldım" derken elindekinin özetini söyler; aynı fotoğraf bir daha gitmez.
//!
//! Arayan rastgele bir görüşme anahtarı üretir ve hemen o anahtarın odasına girer (`ekip_keys(..).oda`); açan kişi aynı
//! odaya gelir. Ses ve görüntü bu sunuculardan geçmez; görüşmenin kendi anahtarları her zamanki gibi ayrıca kurulur.

use crate::crypto::{ekip_keys, RoomKeys};
use crate::ekip::{AramaDurum, GelenBilgi, MesgulFn, Olay, OlayFn, Yanit, GORSEL_EN_COK};
use crate::engine::clip_name;
use crate::kasa::{self, hex, unhex};
use crate::keyring::random_bytes;
use crate::parca::{parca, EkFn, Icerik, Inen, PARCA};
use crate::saat::An;
use crate::signal::Signal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use x25519_dalek::{PublicKey, StaticSecret};

/// Kimliğin bayt uzunluğu (80 bit → 16 karakter)
const NO_BOY: usize = 10;
pub type No = [u8; NO_BOY];

/// Anahtar duyurusu en geç bu aralıkla yenilenir (silen ya da üstüne yazan olursa hemen).
const K_HER: Duration = Duration::from_secs(300);
/// Silen ya da üstüne yazan olsa da bundan sık yenilenmez.
const K_EN_SIK: Duration = Duration::from_secs(2);
/// Telefon arkada beklerken daha seyrek ve nabızlarda
const K_HER_ARKADA: Duration = Duration::from_secs(1800);
const CAL_ARA: Duration = Duration::from_secs(2);
const CAL_SUS: Duration = Duration::from_secs(8);
const CAL_SURE: Duration = Duration::from_secs(30);
/// Bu kadar sürede anahtar bulunamazsa kimlik yok sayılır.
const ANAHTAR_BEKLE: Duration = Duration::from_secs(10);
/// İlk çağrıdan sonra bu kadar ses gelmezse karşı taraf çevrimdışıdır.
const YANIT_BEKLE: Duration = Duration::from_secs(10);
/// Sonucu (reddetti, açmadı…) bu kadar gösterilir.
const SONUC_SURE: Duration = Duration::from_secs(8);
const TAZE_MS: u64 = 120_000;
const GECMIS_EN_COK: usize = 30;
/// Görsel ilk bu kadar çağrı mesajında gider (biri kaybolsa da yetişsin)
const GORSEL_KAC: u32 = 3;
/// Mesajın en büyük boyutu
const MESAJ_EN_COK: usize = PARCA + 1024;
/// Anahtar duyurusunun sonunda, neleri bildiğimiz: 1 tepki, sesli mesaj ve çıkartma; 2 ayrıca mesajla gelen fotoğraf.
/// Eskiler hiçbir şey yazmaz (0).
const SURUM: u8 = 2;
/// Ulaşmayan tepki bu kadar beklenir
const TEPKI_BEKLE_MS: u64 = 7 * 86_400_000;
/// Aynı anda en çok bu kadar mesajın eki indirilir; üst üste bu kadar yanıtsız kalan, gönderen yineleyene dek bekler.
const INEN_EN_COK: usize = 4;
const INEN_BOS: u32 = 4;
/// Rehberde en çok bu kadar kişi
const KISI_EN_COK: usize = 500;
/// Giden kutusunda en çok bu kadar mesaj bekler
const KUTU_EN_COK: usize = 300;
/// Bekleyen mesaj ilk birkaç kez sık, sonra seyrek yeniden gönderilir
const YAZI_SIK: Duration = Duration::from_secs(15);
const YAZI_SEYREK: Duration = Duration::from_secs(120);
const YAZI_SIK_KAC: u32 = 8;
/// Alıcının geldiği görülünce bekleyen mesaj hemen gider; son gönderiş bundan yeniyse zaten yoldadır.
const YAZI_EN_SIK: Duration = Duration::from_secs(5);
/// Aynı mesaj iki kez gösterilmesin: son alınanlar
const ALINAN_EN_COK: usize = 400;

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

// ── Kimlik ─────────────────────────────────────────────────────────────────

const ABC: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";

pub fn no_of(pk: &[u8; 32]) -> No {
    Sha256::new().chain_update(b"gos-hat-1\0").chain_update(pk).finalize()[..NO_BOY].try_into().unwrap()
}

/// `K7M2-Q9XD-4HNB-ZP3A`
pub fn no_yaz(no: &No) -> String {
    let (mut v, mut n, mut o) = (0u32, 0, String::new());
    for x in no {
        v = (v << 8 | *x as u32) & 0xffff;
        n += 8;
        while n >= 5 {
            n -= 5;
            if o.len() % 5 == 4 {
                o.push('-');
            }
            o.push(ABC[(v >> n & 31) as usize].to_ascii_uppercase() as char);
        }
    }
    o
}

/// Kimliği bir metnin içinden okur: büyük/küçük harf, boşluk ve tire önemsizdir; "o" sıfır sayılır.
pub fn no_oku(metin: &str) -> Option<No> {
    let coz = |s: &str| -> Option<No> {
        if s.len() != 16 {
            return None;
        }
        let (mut v, mut n, mut o) = (0u32, 0, Vec::with_capacity(NO_BOY));
        for c in s.bytes() {
            let c = match c.to_ascii_lowercase() {
                b'o' => b'0',
                c => c,
            };
            v = (v << 5 | ABC.iter().position(|a| *a == c)? as u32) & 0xffff;
            n += 5;
            if n >= 8 {
                n -= 8;
                o.push((v >> n & 255) as u8);
            }
        }
        o.try_into().ok()
    };
    let bitisik: String = metin.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    coz(&bitisik).or_else(|| {
        // Daha uzun bir metnin içinde: "XXXX-XXXX-XXXX-XXXX" ya da 16 karakterlik tek parça
        let parca: Vec<&str> = metin.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').collect();
        parca.iter().find_map(|p| coz(&p.replace('-', "")))
    })
}

fn konu_of(no: &No) -> String {
    let h = Sha256::new().chain_update(b"gos-hat-konu\0").chain_update(no).finalize();
    format!("g50/h1/{}", hex(&h[..16]))
}

/// Fotoğrafın özeti: aynısı yeniden gönderilmesin, değişince fark edilsin
fn foto_ozeti(b: &[u8]) -> String {
    hex(&Sha256::digest(b)[..8])
}

/// İki kişinin mesaj anahtarı (iki yönde de aynı)
fn ortak(sk: &StaticSecret, ben: &[u8; 32], o: &[u8; 32]) -> [u8; 32] {
    let s = sk.diffie_hellman(&PublicKey::from(*o));
    let (a, b) = if ben < o { (ben, o) } else { (o, ben) };
    Sha256::new().chain_update(b"gos-hat-mesaj\0").chain_update(s.as_bytes()).chain_update(a).chain_update(b).finalize().into()
}

// ── Saklanan bilgiler ──────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tur {
    Giden,
    Gelen,
    Cevapsiz,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct GecmisOge {
    /// Kimlik (`K7M2-…`)
    pub no: String,
    pub ad: String,
    pub z: u64,
    pub tur: Tur,
    /// Cevapsız ve henüz görülmedi
    #[serde(default)]
    pub yeni: bool,
}

/// Bu bilgisayarda saklananlar (gizli: çağıran taraf şifreleyerek saklamalı)
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Kayit {
    /// X25519 gizli anahtarı (hex); boşsa ilk açılışta üretilir
    #[serde(default)]
    anahtar: String,
    #[serde(default)]
    pub rahatsiz: bool,
    /// Aramaları alma: sunuculara yalnızca biz ararken bağlanılır
    #[serde(default)]
    pub kapali: bool,
    /// Kimlik bir kez paylaşıldı (kopyalandı ya da biri arandı). Ondan önce kimse bizi arayamaz,
    /// bu yüzden sunuculara boşuna bağlanılmaz.
    #[serde(default)]
    pub etkin: bool,
    #[serde(default)]
    pub gecmis: Vec<GecmisOge>,
    /// Rehber
    #[serde(default)]
    pub kisiler: Vec<Kisi>,
    /// Mesajlaşılan herkes (rehberde olmayanlar da): son mesaj ve okunmamışlar
    #[serde(default)]
    pub sohbetler: Vec<SohbetOzet>,
    /// Henüz ulaşmamış doğrudan mesajlarımız
    #[serde(default)]
    kutu: Vec<Taslak>,
    /// Son alınan mesajlar ("gönderen kimliği:zaman"): yeniden gelirse yalnızca "aldım" denir
    #[serde(default)]
    alinan: VecDeque<String>,
    /// Kişilerin fotoğrafları (kimlik → özet); içeriklerini çağıran taraf saklar (`Olay::Foto`)
    #[serde(default)]
    pub fotolar: BTreeMap<String, String>,
    /// Bizim hangi fotoğrafımız onlarda (kimlik → özet; boş: yok)
    #[serde(default)]
    fotom: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Kisi {
    /// Kimlik (`K7M2-…`)
    pub no: String,
    /// Kullanıcının verdiği ad
    pub ad: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SohbetOzet {
    pub no: String,
    /// Karşının kendine verdiği ad (rehberde değilse gösterilir)
    pub ad: String,
    /// Son mesajın zamanı (ms)
    pub z: u64,
    pub okunmamis: u32,
}

/// Giden kutusundaki mesaj. `z` (yazıldığı an, ms) kişi başına kimliğidir.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Taslak {
    no: String,
    z: u64,
    #[serde(flatten)]
    i: Icerik,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tepki: Option<Tepki>,
    #[serde(skip)]
    son: Option<An>,
    #[serde(skip)]
    kac: u32,
}

/// Bir mesaja bırakılan emoji. `m`: mesajın yazıldığı an, `benim`: mesaj da tepkiyi bırakanın
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Tepki {
    m: u64,
    benim: bool,
    e: String,
}

/// Arayüzde bekliyor görünen mesaj
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Bekleyen {
    pub no: String,
    pub z: u64,
}

// ── Mesajlar ───────────────────────────────────────────────────────────────

/// `f`: gönderenin fotoğrafının özeti (yoksa boş; 2.8.0 ve öncesi yazmaz). Alıcıda yoksa içeriği JSON'dan sonra gelir.
/// "Aldım"da: gönderenin bizdeki fotoğrafı
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Mesaj {
    /// `k`: görüşme anahtarı (hex), `v`: görüntülü (2.6.3 ve öncesi bilmez, sesli çalar)
    Cal {
        z: u64,
        c: String,
        ad: String,
        k: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        v: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        f: Option<String>,
    },
    Iptal { z: u64, c: String },
    /// `ad`: açanın adı (arayan kimi aradığını görsün)
    Yanit {
        z: u64,
        c: String,
        y: Yanit,
        #[serde(default)]
        ad: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        f: Option<String>,
    },
    /// Doğrudan mesaj. `c`: yazıldığı an (ms, ondalık); `z` her gönderimde yenilenir.
    Yazi {
        z: u64,
        c: String,
        ad: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        f: Option<String>,
        #[serde(flatten)]
        i: Icerik,
    },
    /// `c`: bırakıldığı an (ms, ondalık)
    Tepki { z: u64, c: String, #[serde(flatten)] tepki: Tepki },
    /// Mesaj ya da tepki alındı (`c`: onun `c`si)
    Aldim {
        z: u64,
        c: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        f: Option<String>,
    },
    /// Mesajın ekinden istenen parçalar. `c`: ekin özetinin başı
    Iste { z: u64, c: String, p: Vec<u16> },
    /// Ekin bir parçası; içeriği JSON'dan sonra gelir
    Parca { z: u64, c: String, i: u16 },
}

/// Gelen mesaj
struct GelenYazi {
    pk: [u8; 32],
    c: String,
    ad: String,
    i: Icerik,
}

/// Bizden istenen parçalar: (isteyen, ekin özeti, parçalar)
type Istek = ([u8; 32], String, Vec<u16>);

/// `Iste` ve `Parca`daki `c`
fn ek_kisa(ozet: &str) -> &str {
    &ozet[..32]
}

// ── Çalışan durum ──────────────────────────────────────────────────────────

/// Bizim aradığımız
struct Giden {
    no: No,
    pk: Option<[u8; 32]>,
    c: String,
    anahtar: [u8; 32],
    ad: String,
    bas: An,
    son: Option<An>,
    ilk: Option<An>,
    kac: u32,
    durum: AramaDurum,
    bitti: Option<An>,
    sinyal: Arc<Signal>,
    goruntulu: bool,
}

/// Bizi arayan
struct Gelen {
    no: No,
    pk: [u8; 32],
    c: String,
    ad: String,
    anahtar: [u8; 32],
    bas: An,
    son: An,
    yanit_son: An,
    gorsel: Option<Arc<Vec<u8>>>,
    goruntulu: bool,
}

struct Durum {
    sk: StaticSecret,
    pk: [u8; 32],
    no: No,
    konu: String,
    k: Kayit,
    ad: String,
    /// Fotoğrafımız ve özeti
    gorsel: Option<(String, Arc<Vec<u8>>)>,
    /// Normal moddayız (Ghost'ta hiçbir yere bağlanılmaz)
    normal: bool,
    giden: Option<Giden>,
    gelen: Option<Gelen>,
    eski: VecDeque<(String, Yanit)>,
    /// En son açtığımız çağrı (kimliği ve arayan); arayan vazgeçerse boşalır
    acilan: Option<(String, [u8; 32])>,
    k_yayinla: bool,
    /// Döngü beklemeden yeniden baksın
    bak: bool,
    /// Telefon arkada çağrı bekliyor: aralıklı işler nabızlarda yapılır
    arkada: Option<Duration>,
    nabiz: bool,
    anahtarlar: HashMap<[u8; 32], [u8; 32]>,
    ozet: Vec<u8>,
    dis_mesgul: Option<MesgulFn>,
    /// Bildiğimiz açık anahtarlar ve (duyurdularsa) GOS sürümleri; giden kutusu için
    pkler: HashMap<No, ([u8; 32], Option<u8>)>,
    /// Eki indirilen mesajlar
    inen: Vec<(GelenYazi, Inen)>,
    /// Gönderdiğimiz (ve daha önce aldığımız) eklerin içeriği
    ekler: Option<EkFn>,
    /// Giden kutusunun bağlantısı ve dinlediği konular
    posta: Option<(Vec<String>, Arc<Signal>)>,
}

/// Arayüzde gösterilenler
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct HatDurum {
    pub no: String,
    /// Aramalar için sunuculara bağlı mıyız
    pub bagli: bool,
    pub normal: bool,
    pub rahatsiz: bool,
    pub kapali: bool,
    pub etkin: bool,
    pub gecmis: Vec<GecmisOge>,
    pub arama: Option<AramaBilgi>,
    pub kisiler: Vec<Kisi>,
    pub sohbetler: Vec<SohbetOzet>,
    pub bekleyen: Vec<Bekleyen>,
    /// Sesli mesajı ve çıkartmayı bilmeyen eski bir sürüm kullananlar
    pub eski: Vec<String>,
    /// Fotoğrafı olanlar: kimlik → özeti
    pub fotolar: BTreeMap<String, String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AramaBilgi {
    pub no: String,
    pub ad: String,
    pub durum: AramaDurum,
}

/// Açılan bir çağrının odası
pub struct Oda {
    pub no: String,
    pub ad: String,
    pub keys: RoomKeys,
}

struct Ic {
    st: Mutex<Durum>,
    cv: Condvar,
    sinyal: Mutex<Option<Arc<Signal>>>,
    olay: OlayFn,
    calisiyor: AtomicBool,
}

pub struct Hat {
    ic: Arc<Ic>,
    is: Mutex<Option<JoinHandle<()>>>,
}

impl Hat {
    /// Bağlanmaz: `normal(true)` ile Normal moda geçilince bağlanır.
    pub fn new(mut k: Kayit, olay: OlayFn) -> Hat {
        let sk = match unhex::<32>(&k.anahtar) {
            Some(b) => StaticSecret::from(b),
            None => {
                let b = random_bytes::<32>();
                k.anahtar = hex(&b);
                (olay)(Olay::Kaydet);
                StaticSecret::from(b)
            }
        };
        let pk = PublicKey::from(&sk).to_bytes();
        let no = no_of(&pk);
        k.kutu.retain(|t| t.tepki.is_none() || unix_ms().abs_diff(t.z) < TEPKI_BEKLE_MS);
        let st = Durum {
            sk,
            pk,
            no,
            konu: konu_of(&no),
            k,
            ad: String::new(),
            gorsel: None,
            normal: false,
            giden: None,
            gelen: None,
            eski: VecDeque::new(),
            acilan: None,
            k_yayinla: true,
            bak: false,
            arkada: None,
            nabiz: false,
            anahtarlar: HashMap::new(),
            ozet: Vec::new(),
            dis_mesgul: None,
            pkler: HashMap::new(),
            inen: Vec::new(),
            ekler: None,
            posta: None,
        };
        let ic = Arc::new(Ic { st: Mutex::new(st), cv: Condvar::new(), sinyal: Mutex::new(None), olay, calisiyor: AtomicBool::new(true) });
        let i = ic.clone();
        let is = thread::Builder::new().name("gos-hat".into()).spawn(move || i.dongu()).ok();
        let w = Arc::downgrade(&ic);
        crate::signal::nabizda(move || w.upgrade().map(|ic| ic.nabiz()).is_some());
        Hat { ic, is: Mutex::new(is) }
    }

    /// Telefon arkada çağrı bekliyor (`None`: ekrana dönüldü)
    pub fn arkada(&self, aralik: Option<Duration>) {
        self.ic.st.lock().unwrap().arkada = aralik;
        self.ic.uyandir();
    }

    /// Bir arama beklenebilir mi ya da gidecek mesaj var mı
    pub fn bekliyor(&self) -> bool {
        let st = self.ic.st.lock().unwrap();
        (st.k.etkin && !st.k.kapali) || !st.k.kutu.is_empty()
    }

    /// Bir çağrı çalıyor: bizde ya da aradığımızda
    pub fn calisiyor(&self) -> bool {
        let st = self.ic.st.lock().unwrap();
        st.gelen.is_some() || st.giden.as_ref().is_some_and(|g| g.bitti.is_none())
    }

    pub fn kayit(&self) -> Kayit {
        self.ic.st.lock().unwrap().k.clone()
    }

    pub fn no(&self) -> String {
        no_yaz(&self.ic.st.lock().unwrap().no)
    }

    pub fn durum(&self) -> HatDurum {
        let bagli = self.ic.bagli();
        self.ic.st.lock().unwrap().durum(bagli)
    }

    /// Normal mod: aramalar için bağlanılır. Ghost: bütün bağlantılar ve çağrılar kesilir.
    pub fn normal(&self, acik: bool) {
        let mut st = self.ic.st.lock().unwrap();
        if st.normal == acik {
            return;
        }
        st.normal = acik;
        if !acik {
            let giden = st.giden.take();
            let gelen = st.gelen.take();
            drop(st);
            if let Some(g) = giden {
                g.sinyal.stop();
            }
            if gelen.is_some() {
                (self.ic.olay)(Olay::CalanBitti { cevapsiz: false });
            }
        } else {
            drop(st);
        }
        self.ic.uyandir();
    }

    pub fn ben(&self, ad: &str, gorsel: Option<Arc<Vec<u8>>>) {
        let mut st = self.ic.st.lock().unwrap();
        st.ad = clip_name(ad, 40);
        st.gorsel = gorsel.filter(|g| g.len() <= GORSEL_EN_COK).map(|g| (foto_ozeti(&g), g));
    }

    pub fn rahatsiz(&self, r: bool) {
        self.ic.st.lock().unwrap().k.rahatsiz = r;
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// Aramaları alma: kapalıyken sunuculara yalnızca biz ararken bağlanılır.
    pub fn kapali(&self, k: bool) {
        self.ic.st.lock().unwrap().k.kapali = k;
        (self.ic.olay)(Olay::Kaydet);
        self.ic.uyandir();
    }

    /// Kimlik paylaşıldı: bundan sonra aramalar için sunuculara bağlı durulur.
    pub fn etkinlestir(&self) {
        let mut st = self.ic.st.lock().unwrap();
        if st.k.etkin {
            return;
        }
        st.k.etkin = true;
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
        self.ic.uyandir();
    }

    pub fn mesgul_ayarla(&self, f: MesgulFn) {
        self.ic.st.lock().unwrap().dis_mesgul = Some(f);
    }

    /// Şu an çalan bir çağrımız var mı (gelen). Kilitliyse "yok" der: ekiplerin kilidiyle kilitlenme olmasın.
    pub fn caliyor(&self) -> bool {
        self.ic.st.try_lock().is_ok_and(|s| s.gelen.is_some())
    }

    /// Süren ya da az önce sonuçlanan aramamız
    pub fn arama(&self) -> Option<AramaDurum> {
        self.ic.st.lock().unwrap().giden.as_ref().map(|g| g.durum)
    }

    /// Biz birini çaldırıyor muyuz
    pub fn ariyor(&self) -> bool {
        self.ic.st.lock().unwrap().giden.as_ref().is_some_and(|g| g.bitti.is_none())
    }

    /// Kimliği arar. Görüşmenin odasını verir: arayan hemen girer ve orada bekler.
    pub fn ara(&self, metin: &str, goruntulu: bool) -> Result<Oda, String> {
        let no = no_oku(metin).ok_or("Bu bir GOS kimliği değil. 16 karakterlik kimliğin tamamını yapıştır.")?;
        let mut st = self.ic.st.lock().unwrap();
        if !st.normal {
            return Err("Doğrudan arama Ghost modunda kullanılamaz.".into());
        }
        if no == st.no {
            return Err("Bu senin kendi kimliğin; arayacağın kişininkini yaz.".into());
        }
        // Aranan kişi artık kimliğimizi görür ve geri arayabilir
        let ilk = !st.k.etkin;
        st.k.etkin = true;
        let eski = st.giden.take();
        let sinyal = self.ic.dinle(vec![konu_of(&no), st.konu.clone()]);
        let ad = st
            .kisi_adi(&no)
            .or_else(|| st.k.gecmis.iter().rev().find(|g| no_oku(&g.no) == Some(no)).map(|g| g.ad.clone()))
            .unwrap_or_default();
        let anahtar = random_bytes::<32>();
        let g = Giden {
            no,
            pk: None,
            c: hex(&random_bytes::<8>()),
            anahtar,
            ad: ad.clone(),
            bas: An::simdi(),
            son: None,
            ilk: None,
            kac: 0,
            durum: AramaDurum::Araniyor,
            bitti: None,
            sinyal,
            goruntulu,
        };
        st.giden = Some(g);
        drop(st);
        if let Some(e) = eski {
            self.ic.bitir_giden(e);
        }
        if ilk {
            (self.ic.olay)(Olay::Kaydet);
        }
        (self.ic.olay)(Olay::Liste);
        self.ic.uyandir();
        Ok(Oda { no: no_yaz(&no), ad, keys: ekip_keys(&anahtar).oda })
    }

    /// Aramaktan vazgeçer (görüşmeden çıkınca da çağrılır).
    pub fn iptal(&self) {
        let g = self.ic.st.lock().unwrap().giden.take();
        if let Some(g) = g {
            self.ic.bitir_giden(g);
        }
        (self.ic.olay)(Olay::Liste);
    }

    /// Görüşmeden çıktık: hâlâ çaldırıyorsak vazgeç.
    pub fn gorusme(&self, gorusmede: bool) {
        if !gorusmede {
            self.iptal();
        }
    }

    /// Bizi arayana yanıt. Açılıyorsa görüşmenin odası (çağrı bu arada bittiyse None).
    pub fn yanitla(&self, cagri: &str, ac: bool) -> Option<Oda> {
        let (oda, giden) = {
            let mut st = self.ic.st.lock().unwrap();
            let g = st.gelen.take_if(|g| g.c == cagri)?;
            let ad = st.ad.clone();
            let m = st.yanit_mesaji(&g.pk, &g.c, if ac { Yanit::Acti } else { Yanit::Red }, &ad);
            st.gecmise(&g.no, &g.ad, if ac { Tur::Gelen } else { Tur::Cevapsiz }, false);
            if ac {
                st.acilan = Some((g.c.clone(), g.pk));
            }
            (ac.then(|| Oda { no: no_yaz(&g.no), ad: g.ad.clone(), keys: ekip_keys(&g.anahtar).oda }), m)
        };
        self.ic.yolla(&[giden]);
        (self.ic.olay)(Olay::CalanBitti { cevapsiz: false });
        (self.ic.olay)(Olay::Kaydet);
        oda
    }

    /// Son açtığımız çağrıdan arayan vazgeçti mi (biz odaya girerken kapatmış olabilir)
    pub fn arayan_vazgecti(&self) -> bool {
        self.ic.st.lock().unwrap().acilan.is_none()
    }

    pub fn gelen(&self) -> Option<GelenBilgi> {
        self.ic.st.lock().unwrap().gelen.as_ref().map(|g| GelenBilgi {
            cagri: g.c.clone(),
            ekip: "hat".into(),
            ekip_ad: no_yaz(&g.no),
            uye: g.c.clone(),
            ad: g.ad.clone(),
            gorsel: g.gorsel.as_ref().map(|_| g.c.clone()),
            goruntulu: g.goruntulu,
        })
    }

    /// Bizi arayanın görseli
    pub fn gorsel(&self, cagri: &str) -> Option<Arc<Vec<u8>>> {
        self.ic.st.lock().unwrap().gelen.as_ref().filter(|g| g.c == cagri)?.gorsel.clone()
    }

    /// Cevapsızlar görüldü
    pub fn goruldu(&self) {
        let mut st = self.ic.st.lock().unwrap();
        if st.k.gecmis.iter().any(|g| g.yeni) {
            st.k.gecmis.iter_mut().for_each(|g| g.yeni = false);
            drop(st);
            (self.ic.olay)(Olay::Kaydet);
            (self.ic.olay)(Olay::Liste);
        }
    }

    pub fn gecmis_sil(&self) {
        let mut st = self.ic.st.lock().unwrap();
        st.k.gecmis.clear();
        st.foto_ele();
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// Rehbere ekler ya da adını değiştirir. `eski`: düzenlenen kişinin önceki kimliği. Kaydedilen kimliği verir.
    pub fn kisi_kaydet(&self, metin: &str, ad: &str, eski: Option<&str>) -> Result<String, String> {
        let no = no_oku(metin).ok_or("Bu bir GOS kimliği değil. 16 karakterlik kimliğin tamamını yapıştır.")?;
        let ad = clip_name(ad, 40);
        if ad.is_empty() {
            return Err("Kişiye bir ad ver.".into());
        }
        let mut st = self.ic.st.lock().unwrap();
        if no == st.no {
            return Err("Bu senin kendi kimliğin.".into());
        }
        let yaz = no_yaz(&no);
        let eski = eski.and_then(no_oku).map(|n| no_yaz(&n));
        if st.k.kisiler.iter().any(|k| k.no == yaz && Some(&k.no) != eski.as_ref()) && eski.is_some() {
            return Err("Bu kimlik rehberde zaten kayıtlı.".into());
        }
        st.k.kisiler.retain(|k| k.no != yaz && Some(&k.no) != eski.as_ref());
        if st.k.kisiler.len() >= KISI_EN_COK {
            return Err(format!("Rehberde en çok {KISI_EN_COK} kişi olabilir."));
        }
        st.k.kisiler.push(Kisi { no: yaz.clone(), ad });
        st.k.kisiler.sort_by_key(|k| k.ad.to_lowercase());
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
        Ok(yaz)
    }

    /// Rehberden siler (mesajları ve son aramaları kalır).
    pub fn kisi_sil(&self, metin: &str) {
        let Some(no) = no_oku(metin).map(|n| no_yaz(&n)) else { return };
        let mut st = self.ic.st.lock().unwrap();
        st.k.kisiler.retain(|k| k.no != no);
        st.foto_ele();
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// Doğrudan mesaj yazar: giden kutusuna girer, karşı taraf çevrimiçi olunca ulaşır. Mesajın kimliği `z`
    /// (yazıldığı an, ms) ve kimliğin yazılışı döner.
    pub fn yaz(&self, metin_no: &str, i: Icerik) -> Result<(String, u64), String> {
        self.kutuya(metin_no, i, None)
    }

    /// Yazışmadaki bir mesaja emoji bırakır (boşsa geri alır). `benim`: mesajı biz yazdık, `m`: yazıldığı an
    pub fn tepki(&self, metin_no: &str, benim: bool, m: u64, e: &str) -> Result<(String, u64), String> {
        if !crate::chat::tepki_gecerli(e) {
            return Err("Tepki yalnızca bir emoji olabilir.".into());
        }
        self.kutuya(metin_no, Icerik::default(), Some(Tepki { m, benim, e: e.into() }))
    }

    /// Eklerin içeriğini veren işlev (`Hat`ı çağırmamalı)
    pub fn ekler_ayarla(&self, f: EkFn) {
        self.ic.st.lock().unwrap().ekler = Some(f);
    }

    /// Karşıya ulaşmayı bekleyen eklerin özetleri
    pub fn bekleyen_ekler(&self) -> Vec<String> {
        self.ic.st.lock().unwrap().k.kutu.iter().filter_map(|t| t.i.ek.as_ref()).map(|e| e.ozet.clone()).collect()
    }

    fn kutuya(&self, metin_no: &str, i: Icerik, tepki: Option<Tepki>) -> Result<(String, u64), String> {
        let no = no_oku(metin_no).ok_or("Bu bir GOS kimliği değil.")?;
        let mut st = self.ic.st.lock().unwrap();
        if !st.normal {
            return Err("Doğrudan mesajlar Ghost modunda kullanılamaz.".into());
        }
        if no == st.no {
            return Err("Kendine mesaj gönderemezsin.".into());
        }
        if st.k.kutu.len() >= KUTU_EN_COK {
            return Err("Gönderilmeyi bekleyen çok fazla mesaj var. Karşı taraf GOS'u açınca gidecekler.".into());
        }
        let yaz = no_yaz(&no);
        // Aynı milisaniyede iki mesaj olmasın (z kişi başına kimliktir)
        let mut z = unix_ms();
        while st.k.kutu.iter().any(|t| t.no == yaz && t.z == z) {
            z += 1;
        }
        if let Some(t) = &tepki {
            // Aynı mesaja yenisi: gitmemiş eskisi artık gereksiz
            st.k.kutu.retain(|k| k.no != yaz || k.tepki.as_ref().is_none_or(|x| (x.m, x.benim) != (t.m, t.benim)));
        } else {
            let ad = st.k.sohbetler.iter().find(|s| s.no == yaz).map(|s| s.ad.clone()).unwrap_or_default();
            st.sohbete(&yaz, &ad, z, false);
        }
        st.k.kutu.push(Taslak { no: yaz.clone(), z, i, tepki, son: None, kac: 0 });
        // Mesaj attığımız kişi bize de yazabilsin / bizi arayabilsin
        st.k.etkin = true;
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
        self.ic.uyandir();
        Ok((yaz, z))
    }

    /// Kişinin mesajları okundu
    pub fn okundu(&self, metin_no: &str) {
        let Some(no) = no_oku(metin_no).map(|n| no_yaz(&n)) else { return };
        let mut st = self.ic.st.lock().unwrap();
        let Some(s) = st.k.sohbetler.iter_mut().find(|s| s.no == no && s.okunmamis > 0) else { return };
        s.okunmamis = 0;
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// Kişiyle mesajlaşmayı listeden kaldırır; ulaşmamış mesajları da gönderilmez.
    pub fn sohbet_sil(&self, metin_no: &str) {
        let Some(no) = no_oku(metin_no).map(|n| no_yaz(&n)) else { return };
        let mut st = self.ic.st.lock().unwrap();
        st.k.sohbetler.retain(|s| s.no != no);
        st.k.kutu.retain(|t| t.no != no);
        st.foto_ele();
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// Rehberdeki adı (yoksa None)
    pub fn kisi_adi(&self, metin_no: &str) -> Option<String> {
        let no = no_oku(metin_no)?;
        self.ic.st.lock().unwrap().kisi_adi(&no)
    }

    /// "Varlığını Yok Et": sunuculardaki anahtar duyurusunu siler ve her şeyi kapatır.
    pub fn yok_et(&self) {
        let konu = self.ic.st.lock().unwrap().konu.clone();
        // Aramalar kapalıysa kalıcı bağlantı yoktur: silmek için kısa bir bağlantı açılır.
        let s = self.ic.sinyal.lock().unwrap().clone().unwrap_or_else(|| Arc::new(Signal::coklu(vec![konu.clone()], Arc::new(|_, _, _| {}))));
        {
            let t = An::simdi();
            while s.connected() == 0 && t.gecen() < Duration::from_secs(4) {
                thread::sleep(Duration::from_millis(100));
            }
            s.yayinla(&format!("{konu}/k"), &[], true);
            thread::sleep(Duration::from_millis(200));
        }
        self.stop();
        s.stop();
    }

    pub fn stop(&self) {
        if self.ic.calisiyor.swap(false, Ordering::SeqCst) {
            self.ic.uyandir();
            if let Some(t) = self.is.lock().unwrap().take() {
                let _ = t.join();
            }
            let (g, s) = (self.ic.st.lock().unwrap().giden.take(), self.ic.sinyal.lock().unwrap().take());
            if let Some(g) = g {
                self.ic.bitir_giden(g);
            }
            let posta = self.ic.st.lock().unwrap().posta.take(); // kapanırken gelen mesajlar kilidi bekliyor olabilir
            if let Some((_, p)) = posta {
                p.stop();
            }
            if let Some(s) = s {
                s.stop();
            }
        }
    }
}

impl Drop for Hat {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Gönderilecek bir mesaj: (konu, veri)
type Giden2 = (String, Vec<u8>);

impl Durum {
    fn durum(&self, bagli: usize) -> HatDurum {
        HatDurum {
            no: no_yaz(&self.no),
            bagli: bagli > 0,
            normal: self.normal,
            rahatsiz: self.k.rahatsiz,
            kapali: self.k.kapali,
            etkin: self.k.etkin,
            gecmis: self.k.gecmis.clone(),
            arama: self.giden.as_ref().map(|g| AramaBilgi { no: no_yaz(&g.no), ad: g.ad.clone(), durum: g.durum }),
            kisiler: self.k.kisiler.clone(),
            sohbetler: self.k.sohbetler.clone(),
            bekleyen: self.k.kutu.iter().filter(|t| t.tepki.is_none()).map(|t| Bekleyen { no: t.no.clone(), z: t.z }).collect(),
            eski: self.pkler.iter().filter(|(_, (_, s))| *s == Some(0)).map(|(no, _)| no_yaz(no)).filter(|no| self.k.sohbetler.iter().any(|s| s.no == *no)).collect(),
            fotolar: self.k.fotolar.clone(),
        }
    }

    /// Fotoğrafımızın özeti (yoksa boş) ve içeriği
    fn fotografim(&self) -> (String, Option<Arc<Vec<u8>>>) {
        self.gorsel.as_ref().map(|(o, g)| (o.clone(), Some(g.clone()))).unwrap_or_default()
    }

    /// Mesajla gelen fotoğraf (`f`: özeti, `veri`: gelmişse içeriği) kişinin eskisinin yerine geçer.
    fn foto_geldi(&mut self, no: &No, f: Option<&str>, veri: Option<&[u8]>, olaylar: &mut Vec<Olay>) {
        let no = no_yaz(no);
        if f == Some("") {
            if self.k.fotolar.remove(&no).is_some() {
                olaylar.push(Olay::Kaydet);
            }
            return;
        }
        let Some(g) = veri.filter(|g| g.len() <= GORSEL_EN_COK && crate::portre::webp_boyut(g).is_some()) else { return };
        let ozet = foto_ozeti(g);
        if f.is_none_or(|f| f == ozet) && self.k.fotolar.get(&no) != Some(&ozet) {
            self.k.fotolar.insert(no.clone(), ozet.clone());
            olaylar.extend([Olay::Foto { no, ozet, veri: Arc::new(g.to_vec()) }, Olay::Kaydet]);
        }
    }

    /// Artık hiçbir listede olmayan kişilerin fotoğrafı da kalmaz.
    fn foto_ele(&mut self) {
        let k = &mut self.k;
        let mut kalan: HashSet<String> = k.kisiler.iter().map(|x| &x.no).chain(k.sohbetler.iter().map(|x| &x.no)).chain(k.gecmis.iter().map(|x| &x.no)).cloned().collect();
        // Şu an çalan, konuşulan ya da sesli mesajı inen daha listede olmayabilir
        let simdi = [self.gelen.as_ref().map(|g| g.no), self.giden.as_ref().map(|g| g.no), self.acilan.as_ref().map(|a| no_of(&a.1))];
        kalan.extend(simdi.into_iter().flatten().chain(self.inen.iter().map(|(g, _)| no_of(&g.pk))).map(|n| no_yaz(&n)));
        k.fotolar.retain(|n, _| kalan.contains(n));
        k.fotom.retain(|n, _| kalan.contains(n));
    }

    fn kisi_adi(&self, no: &No) -> Option<String> {
        let yaz = no_yaz(no);
        self.k.kisiler.iter().find(|k| k.no == yaz).map(|k| k.ad.clone())
    }

    /// Mesajlaşma listesini günceller (`ad` boşsa eskisi kalır)
    fn sohbete(&mut self, no: &str, ad: &str, z: u64, gelen: bool) {
        let s = match self.k.sohbetler.iter().position(|s| s.no == no) {
            Some(i) => &mut self.k.sohbetler[i],
            None => {
                self.k.sohbetler.push(SohbetOzet { no: no.into(), ad: String::new(), z, okunmamis: 0 });
                self.k.sohbetler.last_mut().unwrap()
            }
        };
        if !ad.is_empty() {
            s.ad = clip_name(ad, 40);
        }
        s.z = s.z.max(z);
        if gelen {
            s.okunmamis = s.okunmamis.saturating_add(1);
        }
        self.k.sohbetler.sort_by(|a, b| b.z.cmp(&a.z));
        if self.k.sohbetler.len() > KISI_EN_COK {
            self.k.sohbetler.truncate(KISI_EN_COK);
            self.foto_ele();
        }
    }

    fn anahtar(&mut self, o: &[u8; 32]) -> [u8; 32] {
        if let Some(k) = self.anahtarlar.get(o) {
            return *k;
        }
        if self.anahtarlar.len() > 64 {
            self.anahtarlar.clear();
        }
        let k = ortak(&self.sk, &self.pk, o);
        self.anahtarlar.insert(*o, k);
        k
    }

    /// `[1][açık anahtarımız 32][şifreli: json 0 görsel]`, alıcının konusuna
    fn muhurle(&mut self, kime: &[u8; 32], m: &Mesaj, gorsel: Option<&[u8]>) -> Giden2 {
        let konu = konu_of(&no_of(kime));
        let mut govde = serde_json::to_vec(m).unwrap_or_default();
        if let Some(g) = gorsel {
            govde.push(0);
            govde.extend_from_slice(g);
        }
        let k = self.anahtar(kime);
        let mut v = vec![1u8];
        v.extend_from_slice(&self.pk);
        v.extend_from_slice(&kasa::kapat(&k, konu.as_bytes(), &govde));
        (format!("{konu}/m"), v)
    }

    fn yanit_mesaji(&mut self, kime: &[u8; 32], c: &str, y: Yanit, ad: &str) -> Giden2 {
        if y != Yanit::Caliyor {
            self.eski.retain(|(x, _)| x != c);
            self.eski.push_back((c.into(), y));
            if self.eski.len() > 64 {
                self.eski.pop_front();
            }
        }
        // Çağrısını açtığımız kişi bizi fotoğrafımızla görür
        let (f, foto) = if y == Yanit::Acti { self.fotografim() } else { Default::default() };
        let m = Mesaj::Yanit { z: unix_ms(), c: c.into(), y, ad: ad.into(), f: (y == Yanit::Acti).then_some(f) };
        self.muhurle(kime, &m, foto.as_deref().map(Vec::as_slice))
    }

    /// "Aldım": gönderenin bizdeki fotoğrafının özetiyle
    fn aldim(&mut self, pk: &[u8; 32], c: String) -> Giden2 {
        let f = self.k.fotolar.get(&no_yaz(&no_of(pk))).cloned().unwrap_or_default();
        self.muhurle(pk, &Mesaj::Aldim { z: unix_ms(), c, f: Some(f) }, None)
    }

    /// Mesaj (ekiyle birlikte) tamam: gösterilir ve "aldım" denir.
    fn yazi_geldi(&mut self, g: GelenYazi, veri: Option<Arc<Vec<u8>>>, giden: &mut Vec<Giden2>, olaylar: &mut Vec<Olay>) {
        let (no, Ok(z)) = (no_of(&g.pk), g.c.parse::<u64>()) else { return };
        giden.push(self.aldim(&g.pk, g.c.clone()));
        self.alindi(&no, &g.c);
        let (kendi, yaz) = (clip_name(&g.ad, 40), no_yaz(&no));
        self.sohbete(&yaz, &kendi, z, true);
        let ad = self.kisi_adi(&no).or_else(|| (!kendi.is_empty()).then_some(kendi)).unwrap_or_else(|| yaz.clone());
        olaylar.extend([Olay::Yazi { no: yaz, ad, i: g.i, z, veri }, Olay::Kaydet]);
    }

    fn alindi(&mut self, no: &No, c: &str) {
        self.k.alinan.push_back(format!("{}:{c}", no_yaz(no)));
        while self.k.alinan.len() > ALINAN_EN_COK {
            self.k.alinan.pop_front();
        }
    }

    /// Konumuza gelen bir mesaj
    fn mesaj(&mut self, veri: &[u8], giden: &mut Vec<Giden2>, olaylar: &mut Vec<Olay>, istekler: &mut Vec<Istek>) {
        if veri.len() < 33 + 40 || veri[0] != 1 {
            return;
        }
        let pk: [u8; 32] = veri[1..33].try_into().unwrap();
        if pk == self.pk {
            return;
        }
        let k = self.anahtar(&pk);
        let Some(govde) = kasa::ac(&k, self.konu.as_bytes(), &veri[33..]) else { return };
        let (json, ek) = match govde.iter().position(|b| *b == 0) {
            Some(i) => (&govde[..i], Some(&govde[i + 1..])),
            None => (&govde[..], None),
        };
        let Ok(m) = serde_json::from_slice::<Mesaj>(json) else { return };
        let (Mesaj::Cal { z, c, .. }
        | Mesaj::Iptal { z, c }
        | Mesaj::Yanit { z, c, .. }
        | Mesaj::Yazi { z, c, .. }
        | Mesaj::Tepki { z, c, .. }
        | Mesaj::Aldim { z, c, .. }
        | Mesaj::Iste { z, c, .. }
        | Mesaj::Parca { z, c, .. }) = &m;
        if unix_ms().abs_diff(*z) > TAZE_MS || c.len() > 32 {
            return;
        }
        let no = no_of(&pk);
        let now = An::simdi();
        let benim = self.ad.clone();
        if let Mesaj::Yazi { f, .. } | Mesaj::Cal { f, .. } = &m {
            self.foto_geldi(&no, f.as_deref(), ek, olaylar);
        }
        match m {
            Mesaj::Yazi { c, .. } | Mesaj::Tepki { c, .. } if self.k.alinan.contains(&format!("{}:{c}", no_yaz(&no))) => {
                giden.push(self.aldim(&pk, c)); // önceki yanıtımız kaybolmuş
            }
            Mesaj::Yazi { c, ad, f, i, .. } => {
                // Fotoğrafını (yoksa boş) bildiren en az 2. sürümdür: ilk yanıtımız, duyurusu gelmeden de fotoğrafımızı taşır
                let surum = &mut self.pkler.entry(no).or_insert((pk, None)).1;
                *surum = (*surum).max(f.map(|_| 2));
                let Some(i) = i.suz() else {
                    return giden.push(self.aldim(&pk, c));
                };
                if let Some(n) = self.inen.iter().position(|(g, _)| g.pk == pk && g.c == c) {
                    if i.ek.is_some() {
                        let x = &mut self.inen[n].1;
                        if x.bos >= INEN_BOS {
                            x.sifirla(); // gönderen yeniden çevrimiçi
                        }
                        return;
                    }
                    self.inen.remove(n);
                }
                let ek = i.ek.clone();
                let g = GelenYazi { pk, c, ad, i };
                let Some(ek) = ek else { return self.yazi_geldi(g, None, giden, olaylar) };
                let elde = self.ekler.as_ref().and_then(|f| f(&ek.ozet)).filter(|v| v.len() == ek.boyut as usize);
                if elde.is_some() {
                    return self.yazi_geldi(g, elde, giden, olaylar);
                }
                if self.inen.len() >= INEN_EN_COK {
                    // Göndereni gitmiş olan yer açar; yoksa bu mesaj yinelenince alınır.
                    let Some(n) = self.inen.iter().position(|(_, x)| x.bos >= INEN_BOS) else { return };
                    self.inen.remove(n);
                }
                self.inen.push((g, Inen::new(ek)));
            }
            Mesaj::Tepki { c, tepki: t, .. } => {
                let Ok(an) = c.parse::<u64>() else { return };
                giden.push(self.aldim(&pk, c.clone()));
                self.alindi(&no, &c);
                if crate::chat::tepki_gecerli(&t.e) {
                    let yaz = no_yaz(&no);
                    let ad = self.kisi_adi(&no).or_else(|| self.k.sohbetler.iter().find(|s| s.no == yaz && !s.ad.is_empty()).map(|s| s.ad.clone()));
                    let ad = ad.unwrap_or_else(|| yaz.clone());
                    olaylar.push(Olay::YaziTepki { no: yaz, ad, benim: !t.benim, m: t.m, e: t.e, an });
                }
                olaylar.push(Olay::Kaydet);
            }
            Mesaj::Iste { c, p, .. } => {
                let yaz = no_yaz(&no);
                let ek = self.k.kutu.iter().filter(|t| t.no == yaz).filter_map(|t| t.i.ek.as_ref()).find(|e| ek_kisa(&e.ozet) == c);
                istekler.extend(ek.map(|e| (pk, e.ozet.clone(), p)));
            }
            Mesaj::Parca { c, i, .. } => {
                let Some(n) = self.inen.iter().position(|(g, x)| g.pk == pk && ek_kisa(&x.ek.ozet) == c) else { return };
                self.inen[n].1.ekle(i, ek.unwrap_or_default());
                if self.inen[n].1.tamam() {
                    let (g, x) = self.inen.remove(n);
                    // Özeti tutmayan içerik atılır; gönderen mesajı yineleyince baştan istenir.
                    if let Some(v) = x.bitir() {
                        self.yazi_geldi(g, Some(Arc::new(v)), giden, olaylar);
                    }
                }
            }
            Mesaj::Aldim { c, f, .. } => {
                let (Ok(zm), yaz) = (c.parse::<u64>(), no_yaz(&no)) else { return };
                let once = self.k.kutu.len();
                self.k.kutu.retain(|t| !(t.no == yaz && t.z == zm));
                if self.k.kutu.len() != once {
                    if let Some(f) = f.filter(|f| f.len() <= 16) {
                        self.k.fotom.insert(yaz.clone(), f);
                    }
                    olaylar.extend([Olay::Iletildi { no: yaz, z: zm }, Olay::Kaydet]);
                }
            }
            Mesaj::Cal { c, ad, k, v, .. } => {
                let Some(anahtar) = unhex::<32>(&k) else { return };
                let ad = match clip_name(&ad, 40) {
                    a if a.is_empty() => "Misafir".to_string(),
                    a => a,
                };
                // Rehberdeyse oradaki adıyla çalar
                let ad = self.kisi_adi(&no).unwrap_or(ad);
                if let Some(g) = self.gelen.as_mut().filter(|g| g.c == c && g.pk == pk) {
                    // Aynı çağrı üç sunucudan ve 2 sn'de bir gelir: bir kez yanıtla
                    g.son = now;
                    if now - g.yanit_son > Duration::from_millis(900) {
                        g.yanit_son = now;
                        giden.push(self.yanit_mesaji(&pk, &c, Yanit::Caliyor, &benim));
                    }
                    return;
                }
                if let Some((_, y)) = self.eski.iter().find(|(x, _)| *x == c) {
                    let y = *y;
                    giden.push(self.yanit_mesaji(&pk, &c, y, &benim)); // yanıtımız kaybolmuş
                    return;
                }
                let y = if self.k.rahatsiz {
                    Yanit::Rahatsiz
                } else if self.gelen.is_some()
                    || self.giden.as_ref().is_some_and(|g| g.bitti.is_none())
                    || self.dis_mesgul.as_ref().is_some_and(|f| f())
                {
                    Yanit::Mesgul
                } else {
                    Yanit::Caliyor
                };
                giden.push(self.yanit_mesaji(&pk, &c, y, &benim));
                if y == Yanit::Caliyor {
                    let gorsel = ek
                        .filter(|g| g.len() <= GORSEL_EN_COK && crate::portre::webp_boyut(g).is_some())
                        .map(|g| Arc::new(g.to_vec()));
                    olaylar.push(Olay::Calan(GelenBilgi {
                        cagri: c.clone(),
                        ekip: "hat".into(),
                        ekip_ad: no_yaz(&no),
                        uye: c.clone(),
                        ad: ad.clone(),
                        gorsel: gorsel.as_ref().map(|_| c.clone()),
                        goruntulu: v,
                    }));
                    self.gelen = Some(Gelen { no, pk, c, ad, anahtar, bas: now, son: now, yanit_son: now, gorsel, goruntulu: v });
                } else {
                    self.gecmise(&no, &ad, Tur::Cevapsiz, true);
                    olaylar.push(Olay::Kaydet);
                }
            }
            Mesaj::Iptal { c, .. } => {
                self.acilan.take_if(|(x, kim)| *x == c && *kim == pk);
                if let Some(g) = self.gelen.take_if(|g| g.c == c && g.pk == pk) {
                    self.eski.push_back((g.c, Yanit::Red)); // geç kalan bir çağrı yeniden çaldırmasın
                    self.gecmise(&no, &g.ad, Tur::Cevapsiz, true);
                    olaylar.extend([Olay::CalanBitti { cevapsiz: true }, Olay::Kaydet]);
                } else if !self.eski.iter().any(|(x, _)| *x == c) {
                    self.eski.push_back((c, Yanit::Red));
                }
                if self.eski.len() > 64 {
                    self.eski.pop_front();
                }
            }
            Mesaj::Yanit { c, y, ad, f, .. } => {
                if !self.giden.as_ref().is_some_and(|a| a.c == c && a.pk == Some(pk) && a.bitti.is_none()) {
                    return;
                }
                self.foto_geldi(&no, f.as_deref(), ek, olaylar);
                let rehber = self.kisi_adi(&no);
                let Some(a) = self.giden.as_mut() else { return };
                let ad = rehber.unwrap_or_else(|| clip_name(&ad, 40));
                if !ad.is_empty() {
                    a.ad = ad;
                }
                a.durum = match y {
                    Yanit::Caliyor => AramaDurum::Caliyor,
                    Yanit::Acti => AramaDurum::Acti,
                    Yanit::Red => AramaDurum::Red,
                    Yanit::Rahatsiz => AramaDurum::Rahatsiz,
                    Yanit::Mesgul => AramaDurum::Mesgul,
                };
                if y != Yanit::Caliyor {
                    a.bitti = Some(now);
                    let (no, ad) = (a.no, a.ad.clone());
                    self.gecmise(&no, &ad, Tur::Giden, false);
                    olaylar.push(Olay::Kaydet);
                }
            }
        }
    }

    fn gecmise(&mut self, no: &No, ad: &str, tur: Tur, yeni: bool) {
        self.k.gecmis.push(GecmisOge { no: no_yaz(no), ad: clip_name(ad, 40), z: unix_ms(), tur, yeni });
        let fazla = self.k.gecmis.len().saturating_sub(GECMIS_EN_COK);
        self.k.gecmis.drain(..fazla);
        self.foto_ele();
    }
}

impl Ic {
    fn bagli(&self) -> usize {
        self.sinyal.lock().unwrap().as_ref().map_or(0, |s| s.connected())
    }

    fn yolla(&self, m: &[Giden2]) {
        let s = self.sinyal.lock().unwrap().clone();
        let g = self.st.lock().unwrap().giden.as_ref().map(|g| g.sinyal.clone());
        // Kalıcı bağlantı yoksa (aramalar kapalı) çağrının kendi bağlantısından gider.
        if let Some(s) = s.filter(|s| s.connected() > 0).or(g) {
            for (konu, v) in m {
                s.yayinla(konu, v, false);
            }
        }
    }

    /// Biten ya da vazgeçilen arama: gerekiyorsa karşıya "vazgeçtim" denir, geçmişe yazılır, bağlantısı kapanır.
    fn bitir_giden(&self, g: Giden) {
        let iptal = {
            let mut st = self.st.lock().unwrap();
            if g.bitti.is_none() {
                st.gecmise(&g.no, &g.ad, Tur::Giden, false);
            }
            // Az önce açıldıysa da gider: karşı taraf daha odaya girmemiş olabilir, boş odada beklemesin
            let suren = g.bitti.is_none() || g.durum == AramaDurum::Acti;
            g.pk.filter(|_| suren && g.ilk.is_some()).map(|pk| st.muhurle(&pk, &Mesaj::Iptal { z: unix_ms(), c: g.c.clone() }, None))
        };
        if let Some((konu, v)) = iptal {
            g.sinyal.yayinla(&konu, &v, false);
            thread::sleep(Duration::from_millis(150));
        }
        g.sinyal.stop();
        (self.olay)(Olay::Kaydet);
    }

    fn gelen(&self, konu: &str, sub: &str, veri: &[u8]) {
        if veri.len() > MESAJ_EN_COK {
            return;
        }
        let mut olaylar = Vec::new();
        let mut giden = Vec::new();
        let mut istekler = Vec::new();
        {
            let mut g = self.st.lock().unwrap();
            let st = &mut *g;
            if konu == st.konu {
                match sub {
                    "k" => {
                        if veri.get(1..33) != Some(&st.pk[..]) {
                            st.k_yayinla = true; // biri sildi ya da üstüne yazdı
                        }
                    }
                    "m" => {
                        st.mesaj(veri, &mut giden, &mut olaylar, &mut istekler);
                        // Hiçbir listeye girmeyen göndericinin (geçersiz ya da eski bir mesaj) fotoğrafı saklanmaz
                        if olaylar.iter().any(|o| matches!(o, Olay::Foto { .. })) {
                            st.foto_ele();
                            olaylar.retain(|o| !matches!(o, Olay::Foto { no, .. } if !st.k.fotolar.contains_key(no)));
                        }
                    }
                    _ => {}
                }
            } else if sub == "k" {
                if let Some(pk) = veri.get(1..33).and_then(|b| <[u8; 32]>::try_from(b).ok()) {
                    let no = no_of(&pk);
                    // Konu kimlikten türer: duyurunun kendi konusuna ait olduğu böyle denetlenir
                    if konu_of(&no) == konu {
                        st.pkler.insert(no, (pk, Some(veri.get(33).copied().unwrap_or(0))));
                        // Alıcı çevrimiçi (anahtarını şimdi duyurdu): bekleyen mesajlar hemen gitsin
                        let yaz = no_yaz(&no);
                        for t in st.k.kutu.iter_mut().filter(|t| t.no == yaz && t.son.is_some_and(|s| s.gecen() > YAZI_EN_SIK)) {
                            t.son = None;
                        }
                        if let Some(a) = st.giden.as_mut().filter(|a| a.no == no && a.pk.is_none()) {
                            a.pk = Some(pk);
                        }
                    }
                }
            }
        }
        self.yolla(&giden);
        for i in istekler {
            self.ek_yolla(i);
        }
        for o in olaylar {
            (self.olay)(o);
        }
        self.uyandir();
    }

    /// Açık bağlantılar; kendi konumuzu dinleyen önce
    fn baglantilar(&self) -> Vec<Arc<Signal>> {
        let kalici = self.sinyal.lock().unwrap().clone();
        let posta = self.st.lock().unwrap().posta.as_ref().map(|p| p.1.clone());
        kalici.into_iter().chain(posta).filter(|s| s.connected() > 0).collect()
    }

    /// İstenen parçalar, isteğin geldiği sunucudan gider.
    fn ek_yolla(&self, (pk, ozet, p): Istek) {
        let yol = crate::signal::gelen_yol();
        let ekler = self.st.lock().unwrap().ekler.clone();
        let Some(veri) = ekler.and_then(|f| f(&ozet)) else {
            // İçeriği kaybolmuş: mesaj eksiz sürer
            let mut st = self.st.lock().unwrap();
            return st.k.kutu.iter_mut().filter(|t| t.i.ek.as_ref().is_some_and(|e| e.ozet == ozet)).for_each(|t| t.i.ek = None);
        };
        let baglantilar = self.baglantilar();
        for i in p.into_iter().take(8) {
            let Some(d) = parca(&veri, i) else { continue };
            let m = Mesaj::Parca { z: unix_ms(), c: ek_kisa(&ozet).into(), i };
            let (konu, m) = self.st.lock().unwrap().muhurle(&pk, &m, Some(d));
            baglantilar.iter().any(|s| s.yayinla_yol(yol, &konu, &m));
        }
    }

    /// İnen eklerin sıradaki parçalarını ister. Yeniden bakılacak anı verir.
    fn ek_iste(&self) -> Option<An> {
        let s = self.baglantilar().into_iter().next()?;
        let now = An::simdi();
        let (mut gidecek, mut vade) = (Vec::new(), None);
        {
            let mut st = self.st.lock().unwrap();
            let mut inen = std::mem::take(&mut st.inen);
            for (g, x) in inen.iter_mut().filter(|(_, x)| x.bos < INEN_BOS) {
                let p = x.iste(now);
                if x.bos >= INEN_BOS {
                    continue;
                }
                if let Some(yol) = s.yol(x.yol).filter(|_| !p.is_empty()) {
                    gidecek.push((yol, st.muhurle(&g.pk, &Mesaj::Iste { z: unix_ms(), c: ek_kisa(&x.ek.ozet).into(), p }, None)));
                }
                vade = vade.into_iter().chain(x.vade()).min();
            }
            st.inen = inen;
        }
        for (yol, (konu, v)) in gidecek {
            s.yayinla_yol(yol, &konu, &v);
        }
        vade
    }

    /// Telefon uyandı: zamanı gelen (ya da yaklaşan) işler şimdi yapılsın.
    fn nabiz(&self) {
        self.st.lock().unwrap().nabiz = true;
        self.uyandir();
    }

    /// Döngü beklemeden yeniden baksın.
    fn uyandir(&self) {
        self.st.lock().unwrap().bak = true;
        self.cv.notify_all();
    }

    /// `konular`ı dinleyen bir bağlantı; mesajlar `gelen`e gider.
    fn dinle(self: &Arc<Self>, konular: Vec<String>) -> Arc<Signal> {
        let (w, w2, k2) = (Arc::downgrade(self), Arc::downgrade(self), konular.clone());
        Arc::new(Signal::izlenen(
            konular,
            Arc::new(move |i, sub, p| {
                if let Some(ic) = w.upgrade() {
                    ic.gelen(&k2[i], sub, p);
                }
            }),
            Arc::new(move || {
                if let Some(ic) = w2.upgrade() {
                    ic.uyandir();
                }
            }),
        ))
    }

    /// Giden kutusu: bekleyen mesaj varsa alıcıların konularını dinleyen bir bağlantı açar (anahtarları ve
    /// "aldım" yanıtları için) ve zamanı gelenleri gönderir. `kalici`: kendi konumuzu kalıcı bağlantı dinliyor.
    /// Sıradaki gönderimin anını verir.
    fn posta(self: &Arc<Self>, kalici: bool, nabiz: bool) -> Option<An> {
        let mut st = self.st.lock().unwrap();
        let mut konular: Vec<String> =
            if st.normal { st.k.kutu.iter().filter_map(|t| no_oku(&t.no)).map(|n| konu_of(&n)).collect() } else { Vec::new() };
        konular.sort();
        konular.dedup();
        if !konular.is_empty() && !kalici {
            konular.push(st.konu.clone()); // "aldım" yanıtları kalıcı bağlantı yoksa buradan gelir
        }
        if st.posta.as_ref().map(|p| &p.0) != Some(&konular) {
            let eski = st.posta.take();
            if !konular.is_empty() {
                let s = self.dinle(konular.clone());
                st.posta = Some((konular, s));
            }
            if let Some((_, s)) = eski {
                drop(st); // durdururken gelen mesajlar kilidi bekliyor olabilir
                s.stop();
                st = self.st.lock().unwrap();
            }
        }
        let s = st.posta.as_ref().map(|p| p.1.clone())?;
        if s.connected() == 0 {
            return None; // bağlanınca uyandırılırız
        }
        let now = An::simdi();
        let ad = st.ad.clone();
        let (ozet, foto) = st.fotografim();
        let arkada = st.arkada;
        let mut vade = None;
        let mut gidecek = Vec::new();
        // Fotoğraf, onu bilmeyen kişiye giden ilk mesajla
        let mut fotolu = HashSet::new();
        for i in 0..st.k.kutu.len() {
            let t = &st.k.kutu[i];
            // Alıcının anahtarı gelince uyandırılırız.
            let Some((pk, surum)) = no_oku(&t.no).and_then(|n| st.pkler.get(&n).copied()) else { continue };
            if t.tepki.is_some() && surum.unwrap_or(0) == 0 {
                continue; // eski sürüm tepkiyi bilmez; güncellenince gider
            }
            let ara = if t.kac < YAZI_SIK_KAC { YAZI_SIK } else { YAZI_SEYREK };
            let bekle = match (t.son, arkada) {
                (None, _) => Duration::ZERO,
                (Some(s), None) => ara.saturating_sub(now - s),
                // Telefon arkadayken yalnızca nabızlarda
                (Some(s), Some(_)) => if nabiz { YAZI_SIK.saturating_sub(now - s) } else { Duration::MAX },
            };
            if !bekle.is_zero() {
                if bekle < Duration::MAX {
                    vade = Some(vade.map_or(now + bekle, |v: An| v.min(now + bekle)));
                }
                continue;
            }
            let (z, c) = (unix_ms(), t.z.to_string());
            let m = match &t.tepki {
                Some(x) => Mesaj::Tepki { z, c, tepki: x.clone() },
                None => Mesaj::Yazi { z, c, ad: ad.clone(), f: Some(ozet.clone()), i: t.i.clone() },
            };
            let gerek = t.tepki.is_none() && surum.is_some_and(|s| s >= 2) && st.k.fotom.get(&t.no) != Some(&ozet);
            let g = foto.as_deref().filter(|_| gerek && fotolu.insert(pk)).map(Vec::as_slice);
            gidecek.push(st.muhurle(&pk, &m, g));
            let t = &mut st.k.kutu[i];
            t.son = Some(now);
            t.kac += 1;
            if arkada.is_none() {
                vade = Some(vade.map_or(now + YAZI_SIK, |v: An| v.min(now + YAZI_SIK)));
            }
        }
        drop(st);
        for (konu, v) in gidecek {
            s.yayinla(&konu, &v, false);
        }
        vade
    }

    /// Zamanı gelen işleri yapar, bir sonrakine (ya da `uyandir`a) dek bekler.
    fn dongu(self: &Arc<Self>) {
        let mut son_k = An::SIFIR;
        let mut bagliydi = 0;
        while self.calisiyor.load(Ordering::SeqCst) {
            // Kalıcı bağlantı: Normal modda ve aramalar açıkken
            let (iste, konu, nabiz) = {
                let mut st = self.st.lock().unwrap();
                st.bak = false;
                (st.normal && !st.k.kapali && st.k.etkin, st.konu.clone(), std::mem::take(&mut st.nabiz))
            };
            let var = self.sinyal.lock().unwrap().is_some();
            if iste && !var {
                let s = self.dinle(vec![konu.clone()]);
                *self.sinyal.lock().unwrap() = Some(s);
                bagliydi = 0;
            } else if !iste && var {
                let s = self.sinyal.lock().unwrap().take();
                if let Some(s) = s {
                    s.stop();
                }
            }
            let bagli = self.bagli();
            let mut vade: Vec<An> = self.posta(iste, nabiz).into_iter().collect();
            vade.extend(self.ek_iste());

            let mut biten = None;
            let mut olaylar = Vec::new();
            {
                let mut g = self.st.lock().unwrap();
                let st = &mut *g;
                let now = An::simdi();
                let vakti = if st.arkada.is_some() { nabiz && now - son_k >= K_HER_ARKADA } else { now - son_k >= K_HER };
                if bagli > 0 && (bagli > bagliydi || vakti || (st.k_yayinla && now - son_k >= K_EN_SIK)) {
                    let mut v = vec![1u8];
                    v.extend_from_slice(&st.pk);
                    v.push(SURUM);
                    if let Some(s) = self.sinyal.lock().unwrap().as_ref() {
                        s.yayinla(&format!("{konu}/k"), &v, true);
                    }
                    st.k_yayinla = false;
                    son_k = now;
                }
                if bagli > 0 && (st.k_yayinla || st.arkada.is_none()) {
                    vade.push(son_k + if st.k_yayinla { K_EN_SIK } else { K_HER });
                }
                bagliydi = bagli;

                // Bizim aramamız
                let mut sonuc: Option<(AramaDurum, bool)> = None; // (durum, vazgeç mesajı gitsin mi)
                let ad = st.ad.clone();
                let (ozet, gorsel) = st.fotografim();
                if let Some(a) = st.giden.as_ref() {
                    if let Some(b) = a.bitti {
                        if now - b >= SONUC_SURE {
                            biten = st.giden.take();
                        }
                    } else if a.pk.is_none() && now - a.bas >= ANAHTAR_BEKLE {
                        sonuc = Some((AramaDurum::Ulasilamiyor, false));
                    } else if a.durum == AramaDurum::Araniyor && a.ilk.is_some_and(|i| now - i >= YANIT_BEKLE) {
                        sonuc = Some((AramaDurum::Ulasilamiyor, true));
                    } else if now - a.bas >= CAL_SURE {
                        sonuc = Some((AramaDurum::Cevapsiz, true));
                    } else if let Some(pk) = a.pk.filter(|_| a.son.is_none_or(|s| now - s >= CAL_ARA)) {
                        let (c, k, kac, v) = (a.c.clone(), hex(&a.anahtar), a.kac, a.goruntulu);
                        let g = gorsel.as_deref().map(|v| v.as_slice()).filter(|_| kac < GORSEL_KAC);
                        let m = st.muhurle(&pk, &Mesaj::Cal { z: unix_ms(), c, ad, k, v, f: Some(ozet) }, g);
                        let a = st.giden.as_mut().unwrap();
                        a.sinyal.yayinla(&m.0, &m.1, false);
                        a.son = Some(now);
                        a.ilk.get_or_insert(now);
                        a.kac += 1;
                    }
                }
                if let Some((d, iptal)) = sonuc {
                    let a = st.giden.as_ref().unwrap();
                    let (no, adi, c, pk) = (a.no, a.ad.clone(), a.c.clone(), a.pk);
                    st.gecmise(&no, &adi, Tur::Giden, false);
                    if let Some(pk) = pk.filter(|_| iptal) {
                        let m = st.muhurle(&pk, &Mesaj::Iptal { z: unix_ms(), c }, None);
                        st.giden.as_ref().unwrap().sinyal.yayinla(&m.0, &m.1, false);
                    }
                    let a = st.giden.as_mut().unwrap();
                    a.durum = d;
                    a.bitti = Some(now);
                    olaylar.push(Olay::Kaydet);
                }
                vade.extend(st.giden.as_ref().map(|a| match (a.bitti, a.pk) {
                    (Some(b), _) => b + SONUC_SURE,
                    (None, None) => a.bas + ANAHTAR_BEKLE,
                    (None, Some(_)) => a.son.map_or(now, |s| s + CAL_ARA),
                }));

                // Bizi arayan sustu
                if let Some(g) = st.gelen.take_if(|g| now - g.son > CAL_SUS || now - g.bas > CAL_SURE + CAL_SUS) {
                    st.gecmise(&g.no, &g.ad, Tur::Cevapsiz, true);
                    olaylar.extend([Olay::CalanBitti { cevapsiz: true }, Olay::Kaydet]);
                }
                vade.extend(st.gelen.as_ref().map(|g| (g.son + CAL_SUS).min(g.bas + CAL_SURE + CAL_SUS) + Duration::from_millis(1)));

                let ozet = serde_json::to_vec(&st.durum(bagli)).unwrap_or_default();
                if ozet != st.ozet {
                    st.ozet = ozet;
                    olaylar.push(Olay::Liste);
                }
            }
            if let Some(b) = biten {
                b.sinyal.stop();
            }
            for o in olaylar {
                (self.olay)(o);
            }
            let g = self.st.lock().unwrap();
            if !g.bak && self.calisiyor.load(Ordering::SeqCst) {
                let _g = match vade.iter().min() {
                    Some(v) => self.cv.wait_timeout(g, *v - An::simdi()).unwrap().0,
                    None => self.cv.wait(g).unwrap(),
                };
            }
        }
    }
}

// ── Görüşmenin kendiliğinden bitmesi ───────────────────────────────────────

/// Doğrudan arama neden kendiliğinden bitti
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Bitis {
    /// Karşı taraf kapattı (ya da bağlantısı koptu ve dönmedi)
    Ayrildi,
    /// Açıldı ama iki taraf birbirine ulaşamadı
    Baglanamadi,
    Red,
    Rahatsiz,
    Mesgul,
    Cevapsiz,
    Ulasilamiyor,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Karar {
    Surer,
    /// Arama az önce olumsuz sonuçlandı; sonucu biraz ekranda durur
    Sonuclandi,
    Bitir(Bitis),
}

/// Karşı tarafla şimdiye dek ne oldu. Geri dönmez: iki bakışın arasına sığan da kaçmaz.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Temas {
    Yok,
    /// Odaya geldi ama ondan hiç paket alınmadı
    Geldi,
    /// Bağlanıldı ya da kapattığını kendisi bildirdi: odada kimse kalmadıysa arama bitmiştir
    Kesin,
}

/// Doğrudan aramanın ne zaman biteceğine karar verir: telefon gibi, karşı taraf kapatınca, açmayınca ya da hiç
/// bağlanılamayınca. Görüşme odasındaki kişilere ve aramanın durumuna bakar.
pub struct Bekci {
    /// Karşı taraf odaya geldi (daha bağlanmamış olabilir)
    geldi: bool,
    /// Çağrı açıldı: karşı taraf odada olmalı
    acildi: Option<An>,
    /// Odada en son biri görüldü
    kisi: An,
    sonuc: Option<(An, Bitis)>,
}

impl Bekci {
    /// Olumsuz sonuç bu kadar gösterilir.
    const SONUC: Duration = Duration::from_millis(2500);
    /// Çağrı açıldı ama karşı taraf odaya hiç gelmedi (tam o anda vazgeçmiş olabilir)
    const GELMEDI: Duration = Duration::from_secs(30);
    /// Geldi ama bağlanamadan çıktı (eski sürümler bunu bildirmez). Odadaki biri 5 saniyede bir duyurulur: çıkmadıysa bu sürede yeniden görünür.
    const CIKTI: Duration = Duration::from_secs(6);
    /// İki taraf da odada ama aralarında bağlantı kurulamıyor
    const BAGLANAMADI: Duration = Duration::from_secs(90);

    /// `giden`: arayan biziz (değilsek çağrıyı açmış durumdayız)
    pub fn new(giden: bool) -> Bekci {
        let an = An::simdi();
        Bekci { geldi: false, acildi: (!giden).then_some(an), kisi: an, sonuc: None }
    }

    /// `kisi`: odada şu anda olan öbür kişiler; `temas`: karşı tarafla şimdiye dek ne oldu; `arama`: aramamızın durumu
    pub fn bak(&mut self, an: An, kisi: usize, temas: Temas, arama: Option<AramaDurum>) -> Karar {
        if kisi > 0 || (temas != Temas::Yok && !self.geldi) {
            self.geldi = true;
            self.kisi = an;
            self.acildi.get_or_insert(an); // yanıtı kaybolmuş olsa da odaya yalnızca aranan kişi gelebilir
        }
        if temas == Temas::Kesin {
            return if kisi == 0 { Karar::Bitir(Bitis::Ayrildi) } else { Karar::Surer };
        }
        if self.acildi.is_none() {
            let sonuc = match arama {
                Some(AramaDurum::Araniyor | AramaDurum::Caliyor) => return Karar::Surer,
                Some(AramaDurum::Acti) => {
                    (self.acildi, self.kisi) = (Some(an), an);
                    return Karar::Surer;
                }
                Some(AramaDurum::Red) => Bitis::Red,
                Some(AramaDurum::Rahatsiz) => Bitis::Rahatsiz,
                Some(AramaDurum::Mesgul) => Bitis::Mesgul,
                Some(AramaDurum::Ulasilamiyor) => Bitis::Ulasilamiyor,
                Some(AramaDurum::Cevapsiz) | None => Bitis::Cevapsiz,
            };
            let Some((t, s)) = self.sonuc else {
                self.sonuc = Some((an, sonuc));
                return Karar::Sonuclandi;
            };
            return if an - t >= Self::SONUC { Karar::Bitir(s) } else { Karar::Surer };
        }
        if self.geldi && an - self.kisi >= Self::CIKTI {
            return Karar::Bitir(Bitis::Ayrildi);
        }
        let acildi = self.acildi.unwrap_or(an);
        if an - self.kisi >= Self::GELMEDI || an - acildi >= Self::BAGLANAMADI {
            return Karar::Bitir(Bitis::Baglanamadi);
        }
        Karar::Surer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kimlik_yaz_oku() {
        for _ in 0..200 {
            let no: No = random_bytes();
            let s = no_yaz(&no);
            assert_eq!(s.len(), 19);
            assert_eq!(no_oku(&s), Some(no));
            assert_eq!(no_oku(&s.to_lowercase().replace('-', " ")), Some(no));
            assert_eq!(no_oku(&format!("GOS'ta beni ara! Kimliğim: {s} (Doğrudan → Ara)")), Some(no));
            assert_eq!(no_oku(&s.replace('0', "O")), Some(no));
        }
        assert_eq!(no_oku("merhaba"), None);
        assert_eq!(no_oku("ABCD-EFGH-JKMN-PQR"), None);
        assert_eq!(no_oku("ABCD-EFGH-JKMN-PQRI"), None); // "I" alfabede yok
    }

    #[test]
    fn gorusme_kendiliginden_biter() {
        use Temas::{Geldi, Kesin, Yok};
        let sn = Duration::from_secs;
        let bas = An::simdi();
        // Aradık, açtı, konuşuldu, kapattı
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 0, Yok, Some(AramaDurum::Araniyor)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(20), 0, Yok, Some(AramaDurum::Caliyor)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(21), 0, Yok, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(22), 1, Geldi, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(24), 1, Kesin, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(3600), 1, Kesin, None), Karar::Surer, "kopan ama listeden düşmeyen beklenir");
        assert_eq!(b.bak(bas + sn(3601), 0, Kesin, None), Karar::Bitir(Bitis::Ayrildi));
        // Olumsuz sonuç: önce gösterilir, sonra biter
        for (d, s) in [(AramaDurum::Red, Bitis::Red), (AramaDurum::Mesgul, Bitis::Mesgul), (AramaDurum::Cevapsiz, Bitis::Cevapsiz)] {
            let mut b = Bekci::new(true);
            assert_eq!(b.bak(bas, 0, Yok, Some(d)), Karar::Sonuclandi);
            assert_eq!(b.bak(bas + sn(1), 0, Yok, Some(d)), Karar::Surer);
            assert_eq!(b.bak(bas + sn(3), 0, Yok, None), Karar::Bitir(s), "sonuç bu arada silinmiş olabilir");
        }
        // Sonuç hiç görülmedi (cihaz uyudu)
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 0, Yok, None), Karar::Sonuclandi);
        assert_eq!(b.bak(bas + sn(3), 0, Yok, None), Karar::Bitir(Bitis::Cevapsiz));
        // Yanıtı kaybolan ama odaya gelen kişi beklenir
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 0, Yok, Some(AramaDurum::Cevapsiz)), Karar::Sonuclandi);
        assert_eq!(b.bak(bas + sn(2), 1, Geldi, Some(AramaDurum::Cevapsiz)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(9), 1, Kesin, None), Karar::Surer);
        // Bağlanır bağlanmaz kapattı: odada hiç görülmedi
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 0, Yok, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(1), 0, Kesin, Some(AramaDurum::Acti)), Karar::Bitir(Bitis::Ayrildi));
        // Geldi, bağlanamadan çıktı; duyurusu yalnızca gecikmişse geri gelir
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 1, Geldi, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(5), 0, Geldi, None), Karar::Surer);
        assert_eq!(b.bak(bas + sn(6), 1, Geldi, None), Karar::Surer);
        assert_eq!(b.bak(bas + sn(11), 0, Geldi, None), Karar::Surer);
        assert_eq!(b.bak(bas + sn(12), 0, Geldi, None), Karar::Bitir(Bitis::Ayrildi));
        // Çağrıyı açtıktan epey sonra odaya girip hemen çıktı: odada hiç görülmedi
        let mut b = Bekci::new(true);
        assert_eq!(b.bak(bas, 0, Yok, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(9), 0, Geldi, Some(AramaDurum::Acti)), Karar::Surer);
        assert_eq!(b.bak(bas + sn(15), 0, Geldi, None), Karar::Bitir(Bitis::Ayrildi));
        // Biz açtık ama arayan o anda vazgeçmiş
        let mut b = Bekci::new(false);
        let bas = b.kisi;
        assert_eq!(b.bak(bas + sn(29), 0, Yok, None), Karar::Surer);
        assert_eq!(b.bak(bas + sn(30), 0, Yok, None), Karar::Bitir(Bitis::Baglanamadi));
        // İkisi de odada, bağlantı kurulamıyor
        let mut b = Bekci::new(false);
        let bas = b.kisi;
        for s in 0..90 {
            assert_eq!(b.bak(bas + sn(s), 1, Geldi, None), Karar::Surer);
        }
        assert_eq!(b.bak(bas + sn(90), 1, Geldi, None), Karar::Bitir(Bitis::Baglanamadi));
    }

    #[test]
    fn mesaj_yalnizca_aliciya_acilir() {
        let (a, b, c) = (StaticSecret::from(random_bytes::<32>()), StaticSecret::from(random_bytes::<32>()), StaticSecret::from(random_bytes::<32>()));
        let (pa, pb, pc) = (PublicKey::from(&a).to_bytes(), PublicKey::from(&b).to_bytes(), PublicKey::from(&c).to_bytes());
        assert_eq!(ortak(&a, &pa, &pb), ortak(&b, &pb, &pa));
        assert_ne!(ortak(&a, &pa, &pb), ortak(&c, &pc, &pb));
    }

    fn olaylar() -> (OlayFn, Arc<Mutex<Vec<String>>>) {
        let v = Arc::new(Mutex::new(Vec::new()));
        let v2 = v.clone();
        (Arc::new(move |o| v2.lock().unwrap().push(format!("{o:?}"))), v)
    }

    fn yazi(m: &str) -> Icerik {
        Icerik::yazi(m).unwrap()
    }

    fn bekle(n: u64, f: impl Fn() -> bool) -> bool {
        let t = An::simdi();
        while t.gecen() < Duration::from_secs(n) {
            if f() {
                return true;
            }
            thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// Rehber: kaydetme, ad değiştirme, kimlik düzeltme, silme; geçersiz girişler. Ağ gerekmez.
    #[test]
    fn rehber() {
        let (o, _) = olaylar();
        let h = Hat::new(Kayit::default(), o);
        let kimlik = no_yaz(&random_bytes());
        let baska = no_yaz(&random_bytes());
        // Küçük harf, boşluklu yazım da kabul edilir; kimlik düzgün yazılır
        assert_eq!(h.kisi_kaydet(&kimlik.to_lowercase().replace('-', " "), "  Ayla  ", None).unwrap(), kimlik);
        assert_eq!(h.kisi_adi(&kimlik).as_deref(), Some("Ayla"));
        // Aynı kimlik yeniden eklenirse adı değişir, iki kez girmez
        h.kisi_kaydet(&kimlik, "Ayla (iş)", None).unwrap();
        assert_eq!(h.durum().kisiler.len(), 1);
        // Düzenlerken kimlik düzeltilebilir
        h.kisi_kaydet(&baska, "Ayla", Some(&kimlik)).unwrap();
        assert_eq!(h.durum().kisiler.iter().map(|k| k.no.as_str()).collect::<Vec<_>>(), [baska.as_str()]);
        assert!(h.kisi_adi(&kimlik).is_none());
        // Başka bir kişinin kimliğine düzenlenemez
        h.kisi_kaydet(&kimlik, "Bora", None).unwrap();
        assert!(h.kisi_kaydet(&baska, "Bora", Some(&kimlik)).is_err());
        assert!(h.kisi_kaydet(&h.no(), "Ben", None).is_err());
        assert!(h.kisi_kaydet("merhaba", "X", None).is_err());
        assert!(h.kisi_kaydet(&kimlik, "   ", None).is_err());
        // Ada göre sıralı
        assert_eq!(h.durum().kisiler.iter().map(|k| k.ad.as_str()).collect::<Vec<_>>(), ["Ayla", "Bora"]);
        h.kisi_sil(&kimlik);
        assert_eq!(h.durum().kisiler.len(), 1);
        // Ghost'ta (Normal değilken) mesaj yazılamaz; boş mesaj da
        assert!(h.yaz(&baska, yazi("selam")).is_err());
        h.ic.st.lock().unwrap().normal = true;
        assert!(Icerik::yazi("  ").is_err());
        let (no, z) = h.yaz(&baska, yazi("selam")).unwrap();
        let (_, z2) = h.yaz(&baska, yazi("nasılsın")).unwrap();
        assert_ne!(z, z2, "aynı kişiye iki mesajın kimliği farklı olmalı");
        let d = h.durum();
        assert_eq!(d.bekleyen.len(), 2);
        assert_eq!((d.sohbetler.len(), d.sohbetler[0].no.as_str(), d.sohbetler[0].okunmamis), (1, no.as_str(), 0));
        // Giden kutusu saklanır, yeniden açılınca bekler
        let k = h.kayit();
        h.stop();
        let k2: Kayit = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        assert_eq!(k2.kutu.len(), 2);
        let t: Taslak = serde_json::from_str(r#"{"no":"x","z":5,"metin":"2.7.1'den kalan"}"#).unwrap();
        assert_eq!((t.i, t.tepki), (yazi("2.7.1'den kalan"), None));
        h.ic.st.lock().unwrap().normal = false;
        let (o, _) = olaylar();
        let h2 = Hat::new(k2, o);
        h2.sohbet_sil(&baska);
        assert!(h2.durum().bekleyen.is_empty() && h2.durum().sohbetler.is_empty());
        h2.stop();
    }

    /// Yerel sunucularla: arkada bekleyen telefon aranır; çevrimdışıyken yazılan mesaj, alıcı bağlanır bağlanmaz ulaşır.
    #[test]
    fn yerel_arama_ve_mesaj() {
        crate::signal::sahte::baslat();
        let ((oa, va), (ob, vb)) = (olaylar(), olaylar());
        let (a, b) = (Hat::new(Kayit::default(), oa), Hat::new(Kayit::default(), ob));
        for (h, ad) in [(&a, "Ayla"), (&b, "Barış")] {
            assert!(!h.bekliyor());
            h.ben(ad, None);
            h.normal(true);
            assert!(!h.bekliyor(), "kimliği paylaşılmayan aranamaz");
        }
        b.etkinlestir();
        assert!(b.bekliyor());
        assert!(bekle(5, || b.ic.bagli() == 3));
        b.arkada(Some(Duration::from_secs(240)));

        a.ara(&b.no(), false).unwrap();
        assert!(bekle(5, || b.gelen().is_some_and(|g| g.ad == "Ayla")), "çalmadı");
        assert!(a.calisiyor() && b.calisiyor());
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Caliyor)));
        assert!(b.yanitla(&b.gelen().unwrap().cagri, false).is_none());
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Red)));
        assert!(!a.calisiyor() && !b.calisiyor());

        // B açar; A, B daha odaya girmeden vazgeçer
        a.ara(&b.no(), false).unwrap();
        assert!(bekle(5, || b.gelen().is_some()));
        assert!(b.yanitla(&b.gelen().unwrap().cagri, true).is_some());
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Acti)));
        assert!(!b.arayan_vazgecti());
        a.gorusme(false);
        assert!(bekle(5, || b.arayan_vazgecti()));

        // B çevrimdışı: mesaj bekler; B gelince beklemeden gider
        b.normal(false);
        assert!(bekle(5, || b.ic.bagli() == 0));
        let (no, z) = a.yaz(&b.no(), yazi("selam")).unwrap();
        assert!(bekle(5, || a.ic.st.lock().unwrap().k.kutu[0].kac == 1), "ilk gönderim");
        a.ic.st.lock().unwrap().k.kutu[0].son = Some(An::simdi() - Duration::from_secs(6));
        b.normal(true);
        let ulasti = format!("{:?}", Olay::Iletildi { no, z });
        assert!(bekle(3, || va.lock().unwrap().contains(&ulasti)), "alıcı gelince hemen ulaşmalı");
        assert!(vb.lock().unwrap().iter().any(|o| o.contains("selam")));
        assert!(a.durum().bekleyen.is_empty());

        // Arkadayken bekleyen mesaj yalnızca nabızda yinelenir
        b.normal(false);
        a.arkada(Some(Duration::from_secs(240)));
        a.yaz(&b.no(), yazi("orada mısın")).unwrap();
        let kac = || a.ic.st.lock().unwrap().k.kutu[0].kac;
        assert!(bekle(5, || kac() == 1));
        a.ic.st.lock().unwrap().k.kutu[0].son = Some(An::simdi() - Duration::from_secs(200));
        a.ic.uyandir();
        thread::sleep(Duration::from_millis(200));
        assert_eq!(kac(), 1);
        a.ic.nabiz();
        assert!(bekle(5, || kac() == 2));
        a.stop();
        b.stop();
    }

    /// Yerel sunucularla: sesli mesaj, çıkartma ve tepki. Sesli mesaj içeriğiyle birlikte ulaşır; ikinci kez gönderilen
    /// aynı çıkartma yeniden indirilmez; tepki değiştirilir ve geri alınır.
    #[test]
    fn yerel_ek_ve_tepki() {
        use crate::chat::Ozel;
        use crate::parca::Ek;
        crate::signal::sahte::baslat();
        let (ob, vb) = olaylar();
        let gelen: Arc<Mutex<Vec<Olay>>> = Arc::default();
        let (g2, (oa, va)) = (gelen.clone(), olaylar());
        let ob: OlayFn = Arc::new(move |o| {
            ob(o.clone());
            g2.lock().unwrap().push(o);
        });
        let (a, b) = (Hat::new(Kayit::default(), oa), Hat::new(Kayit::default(), ob));
        let veri: Arc<Vec<u8>> = Arc::new((0..100_000u32).map(|i| (i * 7 / 3) as u8).collect());
        let depo: Arc<Mutex<HashMap<String, Arc<Vec<u8>>>>> = Arc::default();
        let (d, okuma) = (depo.clone(), Arc::new(std::sync::atomic::AtomicUsize::new(0)));
        let o2 = okuma.clone();
        a.ekler_ayarla(Arc::new(move |z| {
            o2.fetch_add(1, Ordering::SeqCst);
            d.lock().unwrap().get(z).cloned()
        }));
        for (h, ad) in [(&a, "Ayla"), (&b, "Barış")] {
            h.ben(ad, None);
            h.etkinlestir();
            h.normal(true);
        }
        assert!(bekle(5, || a.ic.bagli() == 3 && b.ic.bagli() == 3));
        let ek = Ek::yeni(&veri, "audio/ogg", Ozel::Ses { sure: 5000, dalga: "0".repeat(48) }).unwrap();
        depo.lock().unwrap().insert(ek.ozet.clone(), veri.clone());
        let (_, z) = a.yaz(&b.no(), Icerik::ek(ek.clone())).unwrap();
        assert_eq!(a.bekleyen_ekler(), [ek.ozet.clone()]);
        let geldi = |n: usize| gelen.lock().unwrap().iter().filter(|o| matches!(o, Olay::Yazi { .. })).nth(n).cloned();
        assert!(bekle(10, || geldi(0).is_some()), "sesli mesaj");
        let Some(Olay::Yazi { i, veri: v, z: z2, ad, .. }) = geldi(0) else { unreachable!() };
        assert_eq!((i.ek.unwrap(), v.unwrap(), z2, ad.as_str()), (ek.clone(), veri.clone(), z, "Ayla"));
        assert!(bekle(5, || a.durum().bekleyen.is_empty()) && a.bekleyen_ekler().is_empty());
        assert!(va.lock().unwrap().iter().any(|o| o.contains("Iletildi")));
        assert!(a.durum().eski.is_empty());

        // B'de zaten olan içerik yeniden istenmez
        let d = depo.clone();
        b.ekler_ayarla(Arc::new(move |z| d.lock().unwrap().get(z).cloned()));
        let once = okuma.load(Ordering::SeqCst);
        a.yaz(&b.no(), Icerik::ek(ek.clone())).unwrap();
        assert!(bekle(5, || geldi(1).is_some()));
        assert_eq!(okuma.load(Ordering::SeqCst), once);
        a.yaz(&b.no(), Icerik::cikartma("selam", "👋").unwrap()).unwrap();
        assert!(bekle(5, || matches!(geldi(2), Some(Olay::Yazi { i, .. }) if i.cikartma.as_deref() == Some("selam"))));

        // Tepki: B, A'nın mesajına bırakır, değiştirir, geri alır
        for e in ["👍", "❤️", ""] {
            b.tepki(&a.no(), false, z, e).unwrap();
            let beklenen = format!("{:?}", Olay::YaziTepki { no: b.no(), ad: b.no(), benim: true, m: z, e: e.into(), an: 0 });
            let beklenen = beklenen.rsplit_once(", an").unwrap().0.to_string();
            assert!(bekle(5, || va.lock().unwrap().iter().any(|o| o.starts_with(&beklenen))), "{e}: {:?}", va.lock().unwrap());
        }
        assert!(b.tepki(&a.no(), false, z, "selam").is_err());
        assert!(bekle(5, || b.ic.st.lock().unwrap().k.kutu.is_empty()));
        assert!(!vb.lock().unwrap().iter().any(|o| o.contains("YaziTepki")));

        // İçeriği kaybolmuş mesaj, eksiz (yazı karşılığıyla) ulaşır
        depo.lock().unwrap().clear();
        let ek2 = Ek::yeni(&veri[1..], "image/webp", Ozel::Cikartma).unwrap();
        a.yaz(&b.no(), Icerik::ek(ek2)).unwrap();
        assert!(bekle(5, || a.bekleyen_ekler().is_empty()));
        a.ic.st.lock().unwrap().k.kutu[0].son = None;
        a.ic.uyandir();
        assert!(bekle(5, || matches!(geldi(3), Some(Olay::Yazi { i, .. }) if i.ek.is_none() && i.metin.contains("2.8"))));
        a.stop();
        b.stop();
    }

    /// Eski sürüme: sesli mesaj yazı karşılığıyla görünür, tepki o güncellenene dek bekler.
    #[test]
    fn eski_surume_mesaj() {
        #[derive(Deserialize)]
        struct Eski {
            t: String,
            metin: String,
        }
        let m = Mesaj::Yazi { z: 1, c: "1".into(), ad: "A".into(), f: Some("ab".into()), i: Icerik::cikartma("selam", "👋").unwrap() };
        let e: Eski = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!((e.t.as_str(), e.metin.as_str()), ("yazi", "👋"));
        let m: Mesaj = serde_json::from_str(r#"{"t":"yazi","z":1,"c":"1","ad":"A","metin":"selam"}"#).unwrap();
        assert!(matches!(m, Mesaj::Yazi { i, f: None, .. } if i == yazi("selam")));
        assert!(matches!(serde_json::from_str(r#"{"t":"aldim","z":1,"c":"1"}"#).unwrap(), Mesaj::Aldim { f: None, .. }));
        let t = Mesaj::Tepki { z: 1, c: "2".into(), tepki: Tepki { m: 5, benim: true, e: "👍".into() } };
        let s = serde_json::to_string(&t).unwrap();
        assert_eq!(s, r#"{"t":"tepki","z":1,"c":"2","m":5,"benim":true,"e":"👍"}"#);

        crate::signal::sahte::baslat();
        let (o, _) = olaylar();
        let h = Hat::new(Kayit::default(), o);
        h.ben("Ayla", None);
        h.normal(true);
        let pk = PublicKey::from(&StaticSecret::from(random_bytes::<32>())).to_bytes();
        let no = no_of(&pk);
        h.yaz(&no_yaz(&no), yazi("selam")).unwrap();
        h.tepki(&no_yaz(&no), true, 7, "👍").unwrap();
        h.tepki(&no_yaz(&no), true, 7, "😂").unwrap();
        let kutu = h.ic.st.lock().unwrap().k.kutu.len();
        assert_eq!((kutu, h.durum().bekleyen.len()), (2, 1));
        let karsi = Signal::start(konu_of(&no), Arc::new(|_, _| {}));
        assert!(bekle(5, || karsi.connected() == 3));
        let kac = || h.ic.st.lock().unwrap().k.kutu.iter().map(|t| t.kac).collect::<Vec<_>>();
        karsi.publish("k", &[&[1u8], &pk[..]].concat(), true);
        assert!(bekle(5, || kac() == [1, 0]), "{:?}", kac());
        assert_eq!(h.durum().eski, [no_yaz(&no)]);
        karsi.publish("k", &[&[1u8], &pk[..], &[1]].concat(), true);
        assert!(bekle(5, || kac()[1] == 1), "{:?}", kac());
        assert!(h.durum().eski.is_empty());
        h.stop();
        karsi.stop();
    }

    /// Yazana verilen ilk yanıt, onun anahtar duyurusu hiç gelmese de fotoğrafımızı taşır: sürümü mesajından anlaşılır.
    #[test]
    fn ilk_yanitta_fotograf() {
        crate::signal::sahte::baslat();
        let mut foto = vec![3; 4000];
        foto[..30].copy_from_slice(b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x5f\0\0\x5f\0\0");
        let foto = Arc::new(foto);
        for (f, kac) in [(Some(String::new()), 1), (None, 0)] {
            let (a, b) = (Arc::new(Hat::new(Kayit::default(), olaylar().0)), Hat::new(Kayit::default(), olaylar().0));
            b.ben("Barış", Some(foto.clone()));
            b.normal(true);
            // A yalnızca dinler, kendini duyurmaz
            let konu = konu_of(&no_oku(&a.no()).unwrap());
            let karsi = {
                let (a, konu) = (a.clone(), konu.clone());
                Signal::start(konu.clone(), Arc::new(move |sub, veri| a.ic.gelen(&konu, sub, veri)))
            };
            assert!(bekle(5, || karsi.connected() == 3));
            let (konu, pk) = {
                let st = b.ic.st.lock().unwrap();
                (st.konu.clone(), st.pk)
            };
            let m = Mesaj::Yazi { z: unix_ms(), c: "5".into(), ad: "Ayla".into(), f: f.clone(), i: yazi("selam") };
            let m = a.ic.st.lock().unwrap().muhurle(&pk, &m, None);
            b.ic.gelen(&konu, "m", &m.1);
            b.yaz(&a.no(), yazi("sana da")).unwrap();
            assert!(bekle(8, || a.durum().sohbetler.len() == 1), "yanıt gelmedi");
            assert_eq!(a.durum().fotolar.len(), kac, "{f:?}");
            b.stop();
            karsi.stop();
        }
    }

    /// Görüntülü aramayı bilmeyen eski sürümle: onun çağrısı sesli çalar, bizim sesli çağrımız eskisiyle aynı görünür.
    #[test]
    fn eski_surum_cagrisi() {
        let m: Mesaj = serde_json::from_str(r#"{"t":"cal","z":1,"c":"x","ad":"A","k":"00"}"#).unwrap();
        assert!(matches!(m, Mesaj::Cal { v: false, f: None, .. }));
        assert!(!serde_json::to_string(&m).unwrap().contains("\"v\""));
    }

    /// Yerel sunucularla: fotoğraf ilk mesajla gider, aynısı yinelenmez; değişince ve kaldırılınca karşıda da değişir.
    /// Arayanınki çağrıyla, açanınki yanıtla gelir. Hiçbir listede kalmayan kişinin fotoğrafı unutulur.
    #[test]
    fn yerel_fotograf() {
        crate::signal::sahte::baslat();
        let gelen: Arc<Mutex<Vec<Olay>>> = Arc::default();
        let kulak = |g: &Arc<Mutex<Vec<Olay>>>| -> OlayFn {
            let g = g.clone();
            Arc::new(move |o| g.lock().unwrap().push(o))
        };
        let gelen_a: Arc<Mutex<Vec<Olay>>> = Arc::default();
        let (a, b) = (Hat::new(Kayit::default(), kulak(&gelen_a)), Hat::new(Kayit::default(), kulak(&gelen)));
        let foto = |n: usize, t: u8| {
            let mut v = vec![t; n];
            v[..30].copy_from_slice(b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x5f\0\0\x5f\0\0");
            Arc::new(v)
        };
        let (f1, f2, fb) = (foto(GORSEL_EN_COK, 1), foto(3000, 2), foto(4000, 3));
        a.ben("Ayla", Some(f1.clone()));
        b.ben("Barış", Some(fb.clone()));
        for h in [&a, &b] {
            h.etkinlestir();
            h.normal(true);
        }
        assert!(bekle(5, || a.ic.bagli() == 3 && b.ic.bagli() == 3));
        let fotolar = |g: &Arc<Mutex<Vec<Olay>>>| -> Vec<Arc<Vec<u8>>> {
            g.lock().unwrap().iter().filter_map(|o| if let Olay::Foto { veri, .. } = o { Some(veri.clone()) } else { None }).collect()
        };
        let yaz = |m: &str| {
            a.yaz(&b.no(), yazi(m)).unwrap();
            assert!(bekle(8, || a.durum().bekleyen.is_empty()), "{m}: ulaşmadı");
        };
        // En uzun yazıyla en büyük fotoğraf tek mesaja sığar
        yaz(&"\u{1F44B}".repeat(2000));
        assert!(bekle(5, || fotolar(&gelen) == [f1.clone()]), "ilk mesajla");
        assert_eq!(b.durum().fotolar, BTreeMap::from([(a.no(), foto_ozeti(&f1))]));
        assert!(fotolar(&gelen_a).is_empty() && a.durum().fotolar.is_empty(), "B yazmadan onunki gelmez");
        assert_eq!(a.ic.st.lock().unwrap().k.fotom.get(&b.no()), Some(&foto_ozeti(&f1)), "karşıda olduğu bilinir");
        yaz("bir daha");
        a.ben("Ayla", Some(f2.clone()));
        yaz("yenisi");
        assert!(bekle(5, || fotolar(&gelen) == [f1.clone(), f2.clone()]));
        a.ben("Ayla", None);
        yaz("kaldırdım");
        assert!(bekle(5, || b.durum().fotolar.is_empty()));
        a.ben("Ayla", Some(f2.clone()));

        // Arama: arayanınki çalarken, açanınki açınca gelir
        a.ara(&b.no(), false).unwrap();
        assert!(bekle(5, || b.gelen().is_some_and(|g| g.gorsel.is_some())));
        assert!(bekle(5, || b.durum().fotolar.len() == 1));
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Caliyor)));
        assert!(a.durum().fotolar.is_empty(), "açmadan gelmez");
        b.yanitla(&b.gelen().unwrap().cagri, true).unwrap();
        assert!(bekle(5, || fotolar(&gelen_a) == [fb.clone()]));
        a.gorusme(false);
        assert!(bekle(5, || b.arayan_vazgecti()));

        // Başka hiçbir listede kalmayan kişi
        b.gecmis_sil();
        assert_eq!(b.durum().fotolar.len(), 1, "yazışması duruyor");
        b.sohbet_sil(&a.no());
        assert!(b.durum().fotolar.is_empty());
        // Saklanan içeriği kaybolmuşsa yeniden istenmiş olur: "aldım" boş özetle gider
        yaz("yeniden");
        assert!(bekle(5, || fotolar(&gelen).len() == 4), "{}", fotolar(&gelen).len());
        // Geçersiz bir mesajla gelen fotoğraf hiç saklanmaz
        b.gecmis_sil();
        b.sohbet_sil(&a.no());
        let (konu, pk) = {
            let st = b.ic.st.lock().unwrap();
            (st.konu.clone(), st.pk)
        };
        let mesaj = |metin: &str| Mesaj::Yazi { z: unix_ms(), c: "7".into(), ad: "Ayla".into(), f: None, i: Icerik { metin: metin.into(), ..Default::default() } };
        for (metin, kac) in [("", 0), ("geçerli", 1)] {
            let m = a.ic.st.lock().unwrap().muhurle(&pk, &mesaj(metin), Some(&f2));
            b.ic.gelen(&konu, "m", &m.1);
            assert_eq!((b.durum().fotolar.len(), fotolar(&gelen).len()), (kac, 4 + kac), "{metin:?}");
        }
        a.stop();
        b.stop();
    }

    /// Gerçek sunucularla: A, B'yi arar; B açar, ikisi aynı odanın anahtarlarını alır. Sonra reddetme,
    /// rahatsız etme ve olmayan kimlik. (İnternet gerekir.)
    #[test]
    #[ignore]
    fn gercek_arama() {
        let (oa, _) = olaylar();
        let (ob, vb) = olaylar();
        let a = Hat::new(Kayit::default(), oa);
        let b = Hat::new(Kayit::default(), ob);
        a.etkinlestir();
        b.etkinlestir();
        a.ben("Ayla", None);
        b.ben("Barış", None);
        a.normal(true);
        b.normal(true);
        assert!(bekle(15, || a.durum().bagli && b.durum().bagli), "sunuculara bağlanılamadı");
        thread::sleep(Duration::from_secs(2)); // anahtar duyurusu yerleşsin

        let oda_a = a.ara(&b.no(), true).unwrap();
        assert!(bekle(20, || b.gelen().is_some()), "B'de çalmadı: {:?}", a.durum().arama);
        let g = b.gelen().unwrap();
        assert_eq!((g.ad.as_str(), g.ekip_ad.as_str(), g.goruntulu), ("Ayla", a.no().as_str(), true));
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Caliyor)));
        let oda_b = b.yanitla(&g.cagri, true).unwrap();
        assert_eq!(oda_a.keys.topic, oda_b.keys.topic);
        assert_eq!(oda_a.keys.audio, oda_b.keys.audio);
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Acti && x.ad == "Barış")));
        assert_eq!(b.durum().gecmis.last().map(|g| g.tur), Some(Tur::Gelen));
        assert_eq!(a.durum().gecmis.last().map(|g| (g.tur, g.ad.clone())), Some((Tur::Giden, "Barış".into())));

        // Reddetme
        a.ara(&b.no(), false).unwrap();
        assert!(bekle(20, || b.gelen().is_some()));
        assert!(!b.gelen().unwrap().goruntulu);
        assert!(b.yanitla(&b.gelen().unwrap().cagri, false).is_none());
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Red)));

        // Rahatsız etme: çalmaz, cevapsız olarak yazılır
        b.rahatsiz(true);
        a.ara(&b.no(), false).unwrap();
        assert!(bekle(20, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Rahatsiz)));
        assert!(b.gelen().is_none());
        assert!(b.durum().gecmis.last().is_some_and(|g| g.tur == Tur::Cevapsiz && g.yeni));
        b.rahatsiz(false);

        // Vazgeçme: B'de cevapsız olur
        a.ara(&b.no(), false).unwrap();
        assert!(bekle(20, || b.gelen().is_some()));
        a.iptal();
        assert!(bekle(10, || b.gelen().is_none()));
        assert!(vb.lock().unwrap().iter().any(|o| o.contains("cevapsiz: true")));

        // Olmayan kimlik
        let yok = no_yaz(&random_bytes());
        a.ara(&yok, false).unwrap();
        assert!(bekle(15, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Ulasilamiyor)));
        assert!(a.ara(&a.no(), false).is_err());
        a.stop();
        b.stop();
    }
}
