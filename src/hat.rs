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
//! Arayan rastgele bir görüşme anahtarı üretir ve hemen o anahtarın odasına girer (`ekip_keys(..).oda`); açan kişi aynı
//! odaya gelir. Ses ve görüntü bu sunuculardan geçmez; görüşmenin kendi anahtarları her zamanki gibi ayrıca kurulur.

use crate::crypto::{ekip_keys, RoomKeys};
use crate::ekip::{AramaDurum, GelenBilgi, MesgulFn, Olay, OlayFn, Yanit, GORSEL_EN_COK};
use crate::engine::clip_name;
use crate::kasa::{self, hex, unhex};
use crate::keyring::random_bytes;
use crate::signal::Signal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use x25519_dalek::{PublicKey, StaticSecret};

/// Kimliğin bayt uzunluğu (80 bit → 16 karakter)
const NO_BOY: usize = 10;
pub type No = [u8; NO_BOY];

/// Anahtar duyurusu en geç bu aralıkla yenilenir (silen ya da üstüne yazan olursa hemen).
const K_HER: Duration = Duration::from_secs(300);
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
const MESAJ_EN_COK: usize = GORSEL_EN_COK + 1024;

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
}

// ── Mesajlar ───────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Mesaj {
    /// `k`: görüşme anahtarı (hex)
    Cal { z: u64, c: String, ad: String, k: String },
    Iptal { z: u64, c: String },
    /// `ad`: açanın adı (arayan kimi aradığını görsün)
    Yanit { z: u64, c: String, y: Yanit, #[serde(default)] ad: String },
}

// ── Çalışan durum ──────────────────────────────────────────────────────────

/// Bizim aradığımız
struct Giden {
    no: No,
    konu: String,
    pk: Option<[u8; 32]>,
    c: String,
    anahtar: [u8; 32],
    ad: String,
    bas: Instant,
    son: Option<Instant>,
    ilk: Option<Instant>,
    kac: u32,
    durum: AramaDurum,
    bitti: Option<Instant>,
    sinyal: Arc<Signal>,
}

/// Bizi arayan
struct Gelen {
    no: No,
    pk: [u8; 32],
    c: String,
    ad: String,
    anahtar: [u8; 32],
    bas: Instant,
    son: Instant,
    yanit_son: Instant,
    gorsel: Option<Arc<Vec<u8>>>,
}

struct Durum {
    sk: StaticSecret,
    pk: [u8; 32],
    no: No,
    konu: String,
    k: Kayit,
    ad: String,
    gorsel: Option<Arc<Vec<u8>>>,
    /// Normal moddayız (Ghost'ta hiçbir yere bağlanılmaz)
    normal: bool,
    giden: Option<Giden>,
    gelen: Option<Gelen>,
    eski: VecDeque<(String, Yanit)>,
    k_yayinla: bool,
    anahtarlar: HashMap<[u8; 32], [u8; 32]>,
    ozet: Vec<u8>,
    dis_mesgul: Option<MesgulFn>,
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
            k_yayinla: true,
            anahtarlar: HashMap::new(),
            ozet: Vec::new(),
            dis_mesgul: None,
        };
        let ic = Arc::new(Ic { st: Mutex::new(st), cv: Condvar::new(), sinyal: Mutex::new(None), olay, calisiyor: AtomicBool::new(true) });
        let i = ic.clone();
        let is = thread::Builder::new().name("gos-hat".into()).spawn(move || i.dongu()).ok();
        Hat { ic, is: Mutex::new(is) }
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
        }
        self.ic.cv.notify_all();
    }

    pub fn ben(&self, ad: &str, gorsel: Option<Arc<Vec<u8>>>) {
        let mut st = self.ic.st.lock().unwrap();
        st.ad = clip_name(ad, 40);
        st.gorsel = gorsel.filter(|g| g.len() <= GORSEL_EN_COK);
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
        self.ic.cv.notify_all();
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
        self.ic.cv.notify_all();
    }

    pub fn mesgul_ayarla(&self, f: MesgulFn) {
        self.ic.st.lock().unwrap().dis_mesgul = Some(f);
    }

    /// Şu an çalan bir çağrımız var mı (gelen). Kilitliyse "yok" der: ekiplerin kilidiyle kilitlenme olmasın.
    pub fn caliyor(&self) -> bool {
        self.ic.st.try_lock().is_ok_and(|s| s.gelen.is_some())
    }

    /// Biz birini çaldırıyor muyuz
    pub fn ariyor(&self) -> bool {
        self.ic.st.lock().unwrap().giden.as_ref().is_some_and(|g| g.bitti.is_none())
    }

    /// Kimliği arar. Görüşmenin odasını verir: arayan hemen girer ve orada bekler.
    pub fn ara(&self, metin: &str) -> Result<Oda, String> {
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
        let konu = konu_of(&no);
        let w = Arc::downgrade(&self.ic);
        let konular = vec![konu.clone(), st.konu.clone()];
        let k2 = konular.clone();
        let sinyal = Arc::new(Signal::coklu(
            konular,
            Arc::new(move |i, sub, p| {
                if let Some(ic) = w.upgrade() {
                    ic.gelen(&k2[i], sub, p);
                }
            }),
        ));
        let ad = st.k.gecmis.iter().rev().find(|g| no_oku(&g.no) == Some(no)).map(|g| g.ad.clone()).unwrap_or_default();
        let anahtar = random_bytes::<32>();
        let g = Giden {
            no,
            konu,
            pk: None,
            c: hex(&random_bytes::<8>()),
            anahtar,
            ad: ad.clone(),
            bas: Instant::now(),
            son: None,
            ilk: None,
            kac: 0,
            durum: AramaDurum::Araniyor,
            bitti: None,
            sinyal,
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
        self.ic.cv.notify_all();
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
            (ac.then(|| Oda { no: no_yaz(&g.no), ad: g.ad.clone(), keys: ekip_keys(&g.anahtar).oda }), m)
        };
        self.ic.yolla(&[giden]);
        (self.ic.olay)(Olay::CalanBitti { cevapsiz: false });
        (self.ic.olay)(Olay::Kaydet);
        oda
    }

    pub fn gelen(&self) -> Option<GelenBilgi> {
        self.ic.st.lock().unwrap().gelen.as_ref().map(|g| GelenBilgi {
            cagri: g.c.clone(),
            ekip: "hat".into(),
            ekip_ad: no_yaz(&g.no),
            uye: g.c.clone(),
            ad: g.ad.clone(),
            gorsel: g.gorsel.as_ref().map(|_| g.c.clone()),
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
        self.ic.st.lock().unwrap().k.gecmis.clear();
        (self.ic.olay)(Olay::Kaydet);
        (self.ic.olay)(Olay::Liste);
    }

    /// "Varlığını Yok Et": sunuculardaki anahtar duyurusunu siler ve her şeyi kapatır.
    pub fn yok_et(&self) {
        let konu = self.ic.st.lock().unwrap().konu.clone();
        // Aramalar kapalıysa kalıcı bağlantı yoktur: silmek için kısa bir bağlantı açılır.
        let s = self.ic.sinyal.lock().unwrap().clone().unwrap_or_else(|| Arc::new(Signal::coklu(vec![konu.clone()], Arc::new(|_, _, _| {}))));
        {
            let t = Instant::now();
            while s.connected() == 0 && t.elapsed() < Duration::from_secs(4) {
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
            self.ic.cv.notify_all();
            if let Some(t) = self.is.lock().unwrap().take() {
                let _ = t.join();
            }
            let (g, s) = (self.ic.st.lock().unwrap().giden.take(), self.ic.sinyal.lock().unwrap().take());
            if let Some(g) = g {
                self.ic.bitir_giden(g);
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
        self.muhurle(kime, &Mesaj::Yanit { z: unix_ms(), c: c.into(), y, ad: ad.into() }, None)
    }

    /// Konumuza gelen bir mesaj
    fn mesaj(&mut self, veri: &[u8], giden: &mut Vec<Giden2>, olaylar: &mut Vec<Olay>) {
        if veri.len() < 33 + 40 || veri[0] != 1 {
            return;
        }
        let pk: [u8; 32] = veri[1..33].try_into().unwrap();
        if pk == self.pk {
            return;
        }
        let k = self.anahtar(&pk);
        let Some(govde) = kasa::ac(&k, self.konu.as_bytes(), &veri[33..]) else { return };
        let (json, gorsel) = match govde.iter().position(|b| *b == 0) {
            Some(i) => (&govde[..i], Some(&govde[i + 1..])),
            None => (&govde[..], None),
        };
        let Ok(m) = serde_json::from_slice::<Mesaj>(json) else { return };
        let (Mesaj::Cal { z, c, .. } | Mesaj::Iptal { z, c } | Mesaj::Yanit { z, c, .. }) = &m;
        if unix_ms().abs_diff(*z) > TAZE_MS || c.len() > 32 {
            return;
        }
        let no = no_of(&pk);
        let now = Instant::now();
        let benim = self.ad.clone();
        match m {
            Mesaj::Cal { c, ad, k, .. } => {
                let Some(anahtar) = unhex::<32>(&k) else { return };
                let ad = match clip_name(&ad, 40) {
                    a if a.is_empty() => "Misafir".to_string(),
                    a => a,
                };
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
                    let gorsel = gorsel
                        .filter(|g| g.len() <= GORSEL_EN_COK && crate::portre::webp_boyut(g).is_some())
                        .map(|g| Arc::new(g.to_vec()));
                    olaylar.push(Olay::Calan(GelenBilgi {
                        cagri: c.clone(),
                        ekip: "hat".into(),
                        ekip_ad: no_yaz(&no),
                        uye: c.clone(),
                        ad: ad.clone(),
                        gorsel: gorsel.as_ref().map(|_| c.clone()),
                    }));
                    self.gelen = Some(Gelen { no, pk, c, ad, anahtar, bas: now, son: now, yanit_son: now, gorsel });
                } else {
                    self.gecmise(&no, &ad, Tur::Cevapsiz, true);
                    olaylar.push(Olay::Kaydet);
                }
            }
            Mesaj::Iptal { c, .. } => {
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
            Mesaj::Yanit { c, y, ad, .. } => {
                let Some(a) = self.giden.as_mut().filter(|a| a.c == c && a.pk == Some(pk) && a.bitti.is_none()) else { return };
                let ad = clip_name(&ad, 40);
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
            g.pk.filter(|_| g.bitti.is_none() && g.ilk.is_some()).map(|pk| st.muhurle(&pk, &Mesaj::Iptal { z: unix_ms(), c: g.c.clone() }, None))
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
                    "m" => st.mesaj(veri, &mut giden, &mut olaylar),
                    _ => {}
                }
            } else if sub == "k" {
                if let Some(a) = st.giden.as_mut().filter(|a| a.konu == konu && a.pk.is_none()) {
                    if let Some(pk) = veri.get(1..33).and_then(|b| <[u8; 32]>::try_from(b).ok()).filter(|pk| no_of(pk) == a.no) {
                        a.pk = Some(pk);
                    }
                }
            }
        }
        self.yolla(&giden);
        for o in olaylar {
            (self.olay)(o);
        }
        self.cv.notify_all();
    }

    fn dongu(self: &Arc<Self>) {
        let mut son_k = Instant::now();
        let mut bagliydi = 0;
        while self.calisiyor.load(Ordering::SeqCst) {
            // Kalıcı bağlantı: Normal modda ve aramalar açıkken
            let (iste, konu) = {
                let st = self.st.lock().unwrap();
                (st.normal && !st.k.kapali && st.k.etkin, st.konu.clone())
            };
            let var = self.sinyal.lock().unwrap().is_some();
            if iste && !var {
                let w = Arc::downgrade(self);
                let k2 = konu.clone();
                let s = Signal::coklu(
                    vec![konu.clone()],
                    Arc::new(move |_, sub, p| {
                        if let Some(ic) = w.upgrade() {
                            ic.gelen(&k2, sub, p);
                        }
                    }),
                );
                *self.sinyal.lock().unwrap() = Some(Arc::new(s));
                bagliydi = 0;
            } else if !iste && var {
                if let Some(s) = self.sinyal.lock().unwrap().take() {
                    s.stop();
                }
            }
            let bagli = self.bagli();

            let mut biten = None;
            let mut olaylar = Vec::new();
            let hizli;
            {
                let mut g = self.st.lock().unwrap();
                let st = &mut *g;
                let now = Instant::now();
                if bagli > 0 && (bagli > bagliydi || st.k_yayinla || now - son_k >= K_HER) {
                    let mut v = vec![1u8];
                    v.extend_from_slice(&st.pk);
                    if let Some(s) = self.sinyal.lock().unwrap().as_ref() {
                        s.yayinla(&format!("{konu}/k"), &v, true);
                    }
                    st.k_yayinla = false;
                    son_k = now;
                }
                bagliydi = bagli;

                // Bizim aramamız
                let mut sonuc: Option<(AramaDurum, bool)> = None; // (durum, vazgeç mesajı gitsin mi)
                let ad = st.ad.clone();
                let gorsel = st.gorsel.clone();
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
                        let (c, k, kac) = (a.c.clone(), hex(&a.anahtar), a.kac);
                        let g = gorsel.as_deref().map(|v| v.as_slice()).filter(|_| kac < GORSEL_KAC);
                        let m = st.muhurle(&pk, &Mesaj::Cal { z: unix_ms(), c, ad, k }, g);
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

                // Bizi arayan sustu
                if let Some(g) = st.gelen.take_if(|g| now - g.son > CAL_SUS || now - g.bas > CAL_SURE + CAL_SUS) {
                    st.gecmise(&g.no, &g.ad, Tur::Cevapsiz, true);
                    olaylar.extend([Olay::CalanBitti { cevapsiz: true }, Olay::Kaydet]);
                }

                let ozet = serde_json::to_vec(&st.durum(bagli)).unwrap_or_default();
                if ozet != st.ozet {
                    st.ozet = ozet;
                    olaylar.push(Olay::Liste);
                }
                hizli = st.giden.is_some() || st.gelen.is_some() || (iste && bagli == 0);
            }
            if let Some(b) = biten {
                b.sinyal.stop();
            }
            for o in olaylar {
                (self.olay)(o);
            }
            let g = self.st.lock().unwrap();
            let _ = self.cv.wait_timeout(g, Duration::from_millis(if hizli { 250 } else { 2000 }));
        }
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

    fn bekle(n: u64, f: impl Fn() -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(n) {
            if f() {
                return true;
            }
            thread::sleep(Duration::from_millis(100));
        }
        false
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

        let oda_a = a.ara(&b.no()).unwrap();
        assert!(bekle(20, || b.gelen().is_some()), "B'de çalmadı: {:?}", a.durum().arama);
        let g = b.gelen().unwrap();
        assert_eq!((g.ad.as_str(), g.ekip_ad.as_str()), ("Ayla", a.no().as_str()));
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Caliyor)));
        let oda_b = b.yanitla(&g.cagri, true).unwrap();
        assert_eq!(oda_a.keys.topic, oda_b.keys.topic);
        assert_eq!(oda_a.keys.audio, oda_b.keys.audio);
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Acti && x.ad == "Barış")));
        assert_eq!(b.durum().gecmis.last().map(|g| g.tur), Some(Tur::Gelen));
        assert_eq!(a.durum().gecmis.last().map(|g| (g.tur, g.ad.clone())), Some((Tur::Giden, "Barış".into())));

        // Reddetme
        a.ara(&b.no()).unwrap();
        assert!(bekle(20, || b.gelen().is_some()));
        assert!(b.yanitla(&b.gelen().unwrap().cagri, false).is_none());
        assert!(bekle(5, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Red)));

        // Rahatsız etme: çalmaz, cevapsız olarak yazılır
        b.rahatsiz(true);
        a.ara(&b.no()).unwrap();
        assert!(bekle(20, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Rahatsiz)));
        assert!(b.gelen().is_none());
        assert!(b.durum().gecmis.last().is_some_and(|g| g.tur == Tur::Cevapsiz && g.yeni));
        b.rahatsiz(false);

        // Vazgeçme: B'de cevapsız olur
        a.ara(&b.no()).unwrap();
        assert!(bekle(20, || b.gelen().is_some()));
        a.iptal();
        assert!(bekle(10, || b.gelen().is_none()));
        assert!(vb.lock().unwrap().iter().any(|o| o.contains("cevapsiz: true")));

        // Olmayan kimlik
        let yok = no_yaz(&random_bytes());
        a.ara(&yok).unwrap();
        assert!(bekle(15, || a.durum().arama.is_some_and(|x| x.durum == AramaDurum::Ulasilamiyor)));
        assert!(a.ara(&a.no()).is_err());
        a.stop();
        b.stop();
    }
}
