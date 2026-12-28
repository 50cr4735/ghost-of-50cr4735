//! Kurulan oda ("Oda Kur"): yeni gelenleri odayı kuran kişi içeri alır. İsterse birini herkes için susturur, odadan
//! çıkarır ya da odayı yeni gelenlere kilitler. Oda, kuran kişi içindeyken açıktır.
//!
//! Bunların hepsi tek bir **durumda** yazar: üyeler, susturulanlar, çıkarılanlar, kilit. Durumu kuran kişi, odayı
//! kurarken ürettiği geçici Ed25519 anahtarıyla imzalar ve odadakilere yollar: görüşmenin şifreli kanalından, normal
//! modda buluşma duyurusuyla da. Odadakiler ilk gördükleri kuranın anahtarına bağlı kalır; Ghost'ta anahtarı Tor
//! üzerinden kuranın kendisinden alırlar.
//!
//! **Kapı** (`girebilir`): motor yalnızca üye listesindekilerin paketlerini kabul eder. Parolayı bilen ama çıkarılmış ya
//! da kilitli odaya gelen biri kimseyi duyamaz, kimse de onu duymaz. Üye, görüşmeye özel geçici X25519 anahtarıyla
//! birlikte yazılır: çıkarılan kişi başka bir üyenin kimliğiyle geri giremez.

use crate::engine::{Engine, MAX_PEOPLE};
use crate::keyring::random_bytes;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `[kuranın anahtarı:32][imza:64][durum]`
pub const KIND_ODA: u8 = 29;

/// Kuran kişi durumu bu aralıkla yineler.
const YINELE: Duration = Duration::from_secs(2);
/// Kuran kişiden bu kadar haber gelmezse oda kapanmış sayılır. Kısa kopmalarda konuşma sürer.
const KAYIP: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 45 });
/// Duyurusu var ama kendisinden haber yok: programı kapanmış birinden kalmadır.
const OLU: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 8 });
/// Bağlı kaldığımız kuran bu kadar sustuysa aynı adla yeniden kurulan odaya geçilir.
const YENIDEN: Duration = Duration::from_secs(12);
/// Aynı oda iki kez kurulduysa biri vazgeçer. Bu süre geçince yalnızca içinde kimse olmayan oda.
const CIFT: Duration = Duration::from_secs(20);
/// Kapıda bekleyen biri bu kadar sürede oda bulamazsa "oda yok" denir (aramaya devam edilir).
const ARA: Duration = Duration::from_secs(4);
/// Duyuru en fazla bu kadar eski olabilir (saat farklarına pay bırakılır).
const TAZE_MS: u64 = 120_000;
/// Listelerde en çok bu kadar kimlik tutulur (durum tek pakete sığmalı).
const LISTE: usize = 24;

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Uye {
    id: u64,
    /// Görüşmeye özel geçici açık anahtarı
    anahtar: [u8; 32],
}

/// Odanın imzalanan durumu
#[derive(Clone, Debug, Default, PartialEq)]
struct Durum {
    /// Her değişiklikte büyür: eski bir durum yeniden yollanıp geçerli kılınamaz.
    no: u64,
    zaman: u64,
    kuran: u64,
    kilitli: bool,
    kapandi: bool,
    uyeler: Vec<Uye>,
    susan: Vec<u64>,
    atilan: Vec<u64>,
}

const SURUM: u8 = 1;
const ALAN: &[u8] = b"g50-kurulan-oda-v1";

impl Durum {
    fn uye(&self, id: u64) -> Option<&Uye> {
        self.uyeler.iter().find(|u| u.id == id)
    }

    fn yaz(&self) -> Vec<u8> {
        let mut v = vec![SURUM, self.kilitli as u8 | (self.kapandi as u8) << 1];
        for n in [self.no, self.zaman, self.kuran] {
            v.extend_from_slice(&n.to_be_bytes());
        }
        v.push(self.uyeler.len() as u8);
        for u in &self.uyeler {
            v.extend_from_slice(&u.id.to_be_bytes());
            v.extend_from_slice(&u.anahtar);
        }
        for l in [&self.susan, &self.atilan] {
            v.push(l.len() as u8);
            l.iter().for_each(|id| v.extend_from_slice(&id.to_be_bytes()));
        }
        v
    }

    fn oku(b: &[u8]) -> Option<Durum> {
        let mut b = b;
        let mut al = |n: usize| {
            let (x, kalan) = (b.len() >= n).then(|| b.split_at(n))?;
            b = kalan;
            Some(x)
        };
        let bas = al(2)?;
        if bas[0] != SURUM {
            return None;
        }
        let bayrak = bas[1];
        let sayi = |x: &[u8]| u64::from_be_bytes(x.try_into().unwrap());
        let mut d = Durum { kilitli: bayrak & 1 != 0, kapandi: bayrak & 2 != 0, ..Durum::default() };
        (d.no, d.zaman, d.kuran) = (sayi(al(8)?), sayi(al(8)?), sayi(al(8)?));
        for _ in 0..al(1)?[0] {
            d.uyeler.push(Uye { id: sayi(al(8)?), anahtar: al(32)?.try_into().unwrap() });
        }
        for _ in 0..al(1)?[0] {
            d.susan.push(sayi(al(8)?));
        }
        for _ in 0..al(1)?[0] {
            d.atilan.push(sayi(al(8)?));
        }
        Some(d)
    }
}

fn muhurle(k: &SigningKey, d: &Durum) -> Vec<u8> {
    let veri = d.yaz();
    let mut v = k.verifying_key().to_bytes().to_vec();
    v.extend_from_slice(&k.sign(&[ALAN, &veri].concat()).to_bytes());
    v.extend_from_slice(&veri);
    v
}

/// İmzası tutan durum ve imzalayanın anahtarı
fn ac(b: &[u8]) -> Option<([u8; 32], Durum)> {
    if b.len() < 96 {
        return None;
    }
    let pk: [u8; 32] = b[..32].try_into().unwrap();
    let imza = Signature::from_bytes(b[32..96].try_into().unwrap());
    VerifyingKey::from_bytes(&pk).ok()?.verify_strict(&[ALAN, &b[96..]].concat(), &imza).ok()?;
    Some((pk, Durum::oku(&b[96..])?))
}

/// Katılanın bağlı kaldığı kuran
struct Kuran {
    pk: [u8; 32],
    durum: Option<Durum>,
    /// Son geçerli durumun geldiği an
    an: Instant,
    /// Şu an gerçekten orada: durumu motordan geldi ya da duyurusunu yeniledi
    canli: bool,
    /// Anahtarı Tor'dan kendisi verdi (değiştirilemez)
    kesin: bool,
}

/// Aynı ad ve parolayla kurulmuş başka bir oda
struct Baska {
    /// Son duyurusunun zamanı (kuranın saatiyle) ve bize geldiği an
    zaman: u64,
    an: Instant,
    kisi: usize,
    /// Duyurusunu yeniledi: programı kapanmış birinden kalma değil
    canli: bool,
}

pub(crate) const KAPANDI: &str = "Odayı kuran kişi çıktı, oda kapandı. Yeniden açarsa kendiliğinden bağlanacaksın.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Son {
    Yok,
    Kapandi,
    Koptu,
}

struct Ic {
    ben: u64,
    anahtar: [u8; 32],
    bas: Instant,
    // Kuran kişide
    durum: Durum,
    /// Bir kez içeri alınanlar (son görüldükleri an): bağlantısı kopan, oda kilitliyken de geri dönebilir.
    taninan: HashMap<u64, ([u8; 32], Instant)>,
    /// Durum değişti, yollanmalı
    degisti: bool,
    /// Aynı ad ve parolayla kurulmuş başka odalar (kuranlarının anahtarıyla)
    baska: HashMap<[u8; 32], Baska>,
    /// Ghost: aynı adreste başka bir oda bulundu
    vazgec: Option<Neden>,
    // Katılanda
    kuran: Option<Kuran>,
    son: Son,
    atildim: bool,
}

impl Baska {
    fn acik(&self) -> bool {
        self.canli && self.an.elapsed() < YENIDEN
    }
}

/// Üyenin duyurusunda, kimin odasında olduğu
type OdaNo = [u8; 8];

fn oda_no(pk: &[u8; 32]) -> OdaNo {
    pk[..8].try_into().unwrap()
}

impl Ic {
    /// Aynı adla kurulmuş başka bir oda mı kalsın? Kalabalık olan, eşitlikte kuranının anahtarı küçük olan kalır: iki
    /// taraf da aynı sonuca varır. Parolayı bilen biri, içinde insan olan bir odayı sonradan kapattıramaz.
    fn obur_kalir(&self, pk: &[u8; 32]) -> bool {
        let n = self.durum.uyeler.len();
        let iyi = |o: &[u8; 32], b: &Baska| b.acik() && (b.kisi > n || (b.kisi == n && o < pk));
        (n == 1 || self.bas.elapsed() < CIFT) && self.baska.iter().any(|(o, b)| iyi(o, b))
    }
}

/// Durum değişti: buluşma duyurusu beklemeden yenilensin
pub type Duyur = Box<dyn Fn() + Send>;

/// Görüşmenin kendiliğinden bitme nedeni
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Neden {
    /// Odayı kuran bizi çıkardı
    Cikarildin,
    /// Aynı ad ve parolayla başkası da oda kurdu, onunki kaldı
    IkiOda,
    /// Ghost: aynı ad ve parolayla kurulmuş bir oda zaten varmış
    OdaVar,
}
/// Oda işini gören iş parçacığından çağrılır: görüşmeyi başka bir iş parçacığında bitirmeli.
pub type Bitti = Box<dyn Fn(Neden) + Send>;

pub struct Yonet {
    /// Odayı biz kurduysak imza anahtarımız
    imza: Option<SigningKey>,
    /// Ghost: kuran kişinin durumu gelene dek kapı açıktır. Herkes zaten onun Tor adresinden gelir; eski sürümler de
    /// durum yollamaz.
    ghost: bool,
    ic: Mutex<Ic>,
    is_var: Condvar,
    bitti: AtomicBool,
    is: Mutex<Option<thread::JoinHandle<()>>>,
}

impl std::fmt::Debug for Yonet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Yonet")
    }
}

/// Motorun uygulayacağı kapı
pub(crate) struct Kapi {
    /// `None`: herkes girebilir
    uyeler: Option<Vec<u64>>,
    susan: Vec<u64>,
}

impl Kapi {
    pub fn icerde(&self, id: u64) -> bool {
        self.uyeler.as_ref().is_none_or(|u| u.contains(&id))
    }
    pub fn sustu(&self, id: u64) -> bool {
        self.susan.contains(&id)
    }
}

/// Arayüz için
#[derive(Clone, Debug, PartialEq)]
pub struct Bilgi {
    /// Odayı biz kurduk
    pub benim: bool,
    pub kuran: Option<u64>,
    pub kilitli: bool,
    /// Odayı kuran bizi susturdu
    pub sustum: bool,
}

impl Yonet {
    pub fn new(kur: bool, ghost: bool) -> Arc<Yonet> {
        Arc::new(Yonet {
            imza: kur.then(|| SigningKey::from_bytes(&random_bytes::<32>())),
            ghost,
            ic: Mutex::new(Ic {
                ben: 0,
                anahtar: [0; 32],
                bas: Instant::now(),
                durum: Durum::default(),
                taninan: HashMap::new(),
                degisti: false,
                baska: HashMap::new(),
                vazgec: None,
                kuran: None,
                son: Son::Yok,
                atildim: false,
            }),
            is_var: Condvar::new(),
            bitti: AtomicBool::new(false),
            is: Mutex::new(None),
        })
    }

    /// Odayı biz mi kurduk?
    pub fn kurdum(&self) -> bool {
        self.imza.is_some()
    }

    /// İmza anahtarımızın açık yarısı (yalnızca kuran kişide)
    pub fn pk(&self) -> Option<[u8; 32]> {
        self.imza.as_ref().map(|k| k.verifying_key().to_bytes())
    }

    /// Motor başlarken: görüşmedeki kimliğimiz ve geçici açık anahtarımız
    pub(crate) fn basla(&self, ben: u64, anahtar: [u8; 32]) {
        let mut ic = self.ic.lock().unwrap();
        (ic.ben, ic.anahtar) = (ben, anahtar);
        if self.kurdum() {
            ic.durum.kuran = ben;
            ic.durum.uyeler = vec![Uye { id: ben, anahtar }];
            ic.degisti = true;
        }
    }

    // ── Kapı ────────────────────────────────────────────────────────────────

    /// Bu kişinin paketi kabul edilsin mi? `anahtar`: paketi yollayanın geçici anahtarı (biliniyorsa). Odayı kuran kişide
    /// yeni gelen burada içeri alınır.
    pub(crate) fn girebilir(&self, id: u64, anahtar: Option<&[u8; 32]>) -> bool {
        let mut ic = self.ic.lock().unwrap();
        let ic = &mut *ic;
        if id == ic.ben {
            return true;
        }
        let tutar = |a: &[u8; 32]| anahtar.is_none_or(|k| k == a);
        if !self.kurdum() {
            return match ic.kuran.as_ref().and_then(|k| k.durum.as_ref()) {
                // Kapıda beklerken içeridekilerle bağlantı denenmez.
                Some(d) => d.uye(ic.ben).is_some() && d.uye(id).is_some_and(|u| tutar(&u.anahtar)),
                None => self.ghost,
            };
        }
        if let Some(u) = ic.durum.uye(id) {
            return tutar(&u.anahtar);
        }
        let Some(k) = anahtar.filter(|_| !ic.durum.atilan.contains(&id) && ic.durum.uyeler.len() < MAX_PEOPLE) else { return false };
        match ic.taninan.get(&id) {
            Some((eski, _)) if eski != k => return false,
            None if ic.durum.kilitli => return false,
            _ => {}
        }
        ic.taninan.insert(id, (*k, Instant::now()));
        ic.durum.uyeler.push(Uye { id, anahtar: *k });
        ic.degisti = true;
        self.is_var.notify_all();
        true
    }

    /// Buluşma sunucusunda duyurulan kişi: odayı biz kurduysak içeri alınır. Kendi odasını kuran (`kuran`) ve aynı adla
    /// kurulmuş başka bir odada olduğunu söyleyen (`oda`) bizim odamızda sayılmaz.
    pub(crate) fn duyurdu(&self, id: u64, anahtar: &[u8; 32], kuran: bool, oda: Option<OdaNo>) {
        if self.kurdum() {
            let mut ic = self.ic.lock().unwrap();
            if id == ic.ben {
                return;
            }
            if kuran || oda.is_some() && oda != self.pk().map(|p| oda_no(&p)) {
                let once = ic.durum.uyeler.len();
                ic.durum.uyeler.retain(|u| u.id != id);
                if ic.durum.uyeler.len() != once {
                    ic.degisti = true;
                    self.is_var.notify_all();
                }
                return;
            }
        }
        self.girebilir(id, Some(anahtar));
    }

    /// Kimin odasındayız (yalnızca katılanda ve kuran yerindeyken)
    pub(crate) fn odam(&self) -> Option<OdaNo> {
        let ic = self.ic.lock().unwrap();
        ic.kuran.as_ref().filter(|k| k.canli && k.an.elapsed() < YENIDEN).map(|k| oda_no(&k.pk))
    }

    pub(crate) fn kapi(&self) -> Kapi {
        let ic = self.ic.lock().unwrap();
        match self.gecerli(&ic) {
            Some(d) if d.uye(ic.ben).is_some() => Kapi { uyeler: Some(d.uyeler.iter().map(|u| u.id).collect()), susan: d.susan.clone() },
            Some(_) => Kapi { uyeler: Some(Vec::new()), susan: Vec::new() },
            None => Kapi { uyeler: (!self.ghost).then(Vec::new), susan: Vec::new() },
        }
    }

    fn gecerli<'a>(&self, ic: &'a Ic) -> Option<&'a Durum> {
        if self.kurdum() { Some(&ic.durum) } else { ic.kuran.as_ref()?.durum.as_ref() }
    }

    // ── Kuran kişinin yetkileri ─────────────────────────────────────────────

    fn yap(&self, f: impl FnOnce(&mut Durum)) -> Result<(), String> {
        if !self.kurdum() {
            return Err("Bunu yalnızca odayı kuran kişi yapabilir.".into());
        }
        let mut ic = self.ic.lock().unwrap();
        f(&mut ic.durum);
        ic.degisti = true;
        self.is_var.notify_all();
        Ok(())
    }

    /// Kişiyi herkes için susturur ya da sesini geri verir.
    pub fn sustur(&self, id: u64, sus: bool) -> Result<(), String> {
        self.yap(|d| {
            d.susan.retain(|x| *x != id);
            if sus && id != d.kuran {
                d.susan.push(id);
                sigdir(&mut d.susan);
            }
        })
    }

    /// Kişiyi odadan çıkarır. Parolayı bildiği için yeniden katılabilir; istenmiyorsa oda kilitlenmelidir.
    pub fn cikar(&self, id: u64) -> Result<(), String> {
        self.yap(|d| {
            if id != d.kuran {
                d.uyeler.retain(|u| u.id != id);
                d.susan.retain(|x| *x != id);
                if !d.atilan.contains(&id) {
                    d.atilan.push(id);
                    sigdir(&mut d.atilan);
                }
            }
        })
    }

    /// Kilitliyken yeni kimse giremez (bağlantısı kopan üyeler geri dönebilir).
    pub fn kilitle(&self, kilitli: bool) -> Result<(), String> {
        self.yap(|d| d.kilitli = kilitli)
    }

    // ── Durum alışverişi ────────────────────────────────────────────────────

    /// Ghost: odanın Tor adresindeki kişi imza anahtarını kendisi verdi. (`None`: eski sürüm)
    pub(crate) fn sabitle(&self, pk: Option<[u8; 32]>) {
        let mut ic = self.ic.lock().unwrap();
        if ic.kuran.as_ref().map(|k| k.pk) != pk {
            ic.kuran = pk.map(|pk| Kuran { pk, durum: None, an: Instant::now(), canli: false, kesin: true });
        }
    }

    /// Ghost: kuranla Tor bağlantısı koptu.
    pub(crate) fn tor_koptu(&self) {
        self.ic.lock().unwrap().kuran = None;
        self.is_var.notify_all();
    }

    /// Bağlantı kopmadı, odayı kuran kişi çıktı.
    pub(crate) fn kapandi(&self) -> bool {
        self.ic.lock().unwrap().son == Son::Kapandi
    }

    /// Kuran olduğunu söyleyen birinden imzalı durum geldi. `duyuru`: motordan değil, buluşma sunucusundan.
    /// Dönen: kapı değişti mi (motora ve bekleyen duyurulara uygulanmalı)?
    pub(crate) fn geldi(&self, b: &[u8], duyuru: bool) -> bool {
        let Some((pk, d)) = ac(b) else { return false };
        let mut ic = self.ic.lock().unwrap();
        let ic = &mut *ic;
        if self.kurdum() {
            if Some(pk) != self.pk() {
                // Aynı ad ve parolayla başka biri de oda kurmuş
                let eski = ic.baska.get(&pk).map(|b| b.zaman);
                if d.kapandi {
                    ic.baska.remove(&pk);
                } else if eski.is_none_or(|z| z < d.zaman) && (eski.is_some() || ic.baska.len() < 8) {
                    // Bağlantısı yeni gelen kuran, bizim odamızdakileri bir an kendi odasında sanabilir.
                    let kisi = d.uyeler.iter().filter(|u| ic.durum.uye(u.id).is_none()).count();
                    ic.baska.insert(pk, Baska { zaman: d.zaman, an: Instant::now(), kisi, canli: eski.is_some() });
                    self.is_var.notify_all();
                }
            }
            return false;
        }
        if duyuru && unix_ms().abs_diff(d.zaman) > TAZE_MS {
            return false;
        }
        let ayni = match &ic.kuran {
            Some(k) if k.pk == pk => true,
            // Bağlı kaldığımız kuran yerindeyken başkası yerine geçemez.
            Some(k) if k.kesin || (k.canli && k.an.elapsed() < YENIDEN) || k.durum.as_ref().is_some_and(|e| e.zaman >= d.zaman) => return false,
            None if self.ghost => return false, // anahtarı Tor'dan gelmeli
            _ => false,
        };
        if !ayni {
            if d.kapandi {
                return false;
            }
            ic.kuran = Some(Kuran { pk, durum: None, an: Instant::now(), canli: false, kesin: false });
        }
        let k = ic.kuran.as_mut().unwrap();
        let eski = k.durum.as_ref();
        if eski.is_some_and(|e| d.no < e.no || d.zaman < e.zaman) {
            return false;
        }
        let once = k.canli;
        k.canli |= !duyuru || eski.is_some_and(|e| e.zaman != d.zaman);
        k.an = Instant::now();
        if d.kapandi {
            ic.kuran = None;
            ic.son = Son::Kapandi;
            self.is_var.notify_all();
            return true;
        }
        let degisti = eski.is_none_or(|e| (e.no, &e.uyeler, &e.susan) != (d.no, &d.uyeler, &d.susan));
        ic.atildim |= d.atilan.contains(&ic.ben);
        k.durum = Some(d);
        let haber = degisti || k.canli != once;
        ic.son = Son::Yok;
        if haber {
            self.is_var.notify_all();
        }
        degisti
    }

    /// Aynı ad ve parolayla kurulmuş, kuranı içinde olan başka bir oda var mı? Eskiden kalma bir duyuru yenilenmez.
    pub(crate) fn baskasi_kurmus(&self) -> bool {
        let mut ic = self.ic.lock().unwrap();
        let son = Instant::now() + Duration::from_millis(6500);
        while !ic.baska.values().any(|b| b.canli) {
            let kalan = son.saturating_duration_since(Instant::now());
            if ic.baska.is_empty() || kalan.is_zero() {
                return false;
            }
            ic = self.is_var.wait_timeout(ic, kalan).unwrap().0;
        }
        true
    }

    /// Ghost: odanın adresinde başkasının odası bulundu, bizimki kapanmalı.
    pub(crate) fn vazgec(&self, neden: Neden) {
        self.ic.lock().unwrap().vazgec = Some(neden);
        self.is_var.notify_all();
    }

    /// Durumun imzalı hâli (yalnızca kuran kişide)
    pub(crate) fn muhurlu(&self) -> Option<Vec<u8>> {
        let k = self.imza.as_ref()?;
        let mut ic = self.ic.lock().unwrap();
        ic.durum.zaman = unix_ms().max(ic.durum.zaman + 1);
        Some(muhurle(k, &ic.durum))
    }

    /// Görüşme sürdükçe çalışır: kuran kişi durumu yollar, katılan kuranın yerinde olup olmadığını izler.
    pub fn calistir(self: &Arc<Self>, motor: Arc<Engine>, duyur: Option<Duyur>, bitti: Bitti) {
        let y = self.clone();
        {
            let y = Arc::downgrade(self);
            let w = Arc::downgrade(&motor);
            motor.net().set_handler(
                KIND_ODA,
                Arc::new(move |_, b| {
                    if let (Some(y), Some(m)) = (y.upgrade(), w.upgrade()) {
                        if y.geldi(b, false) {
                            m.kapi_uygula();
                        }
                    }
                }),
            );
        }
        let is = move || if y.kurdum() { y.kuran_dongusu(&motor, duyur, bitti) } else { y.katilan_dongusu(&motor, duyur, bitti) };
        *self.is.lock().unwrap() = Some(thread::Builder::new().name("mokoko-oda".into()).spawn(is).expect("iş parçacığı açılamadı"));
    }

    fn kuran_dongusu(&self, m: &Engine, duyur: Option<Duyur>, bitti: Bitti) {
        let net = m.net();
        let pk = self.pk().unwrap_or_default();
        let mut son = Instant::now();
        while !self.bitti.load(Ordering::SeqCst) {
            {
                let ic = self.ic.lock().unwrap();
                if !ic.degisti && ic.vazgec.is_none() {
                    let _ = self.is_var.wait_timeout(ic, Duration::from_millis(500)).unwrap();
                }
            }
            let kimler = m.kimler(); // `ic` kilitliyken istenmez: motor kişileri kilitliyken kapıyı sorar
            let (degisti, vazgec) = {
                let mut ic = self.ic.lock().unwrap();
                let ic = &mut *ic;
                for id in &kimler {
                    if let Some(t) = ic.taninan.get_mut(id) {
                        t.1 = Instant::now();
                    }
                }
                // Ayrılanlar listeden düşer. (Yeni alınan, motora birazdan eklenir.)
                let (once, kuran, taninan) = (ic.durum.uyeler.len(), ic.durum.kuran, &ic.taninan);
                let yeni = |id| taninan.get(&id).is_some_and(|t| t.1.elapsed() < Duration::from_secs(5));
                ic.durum.uyeler.retain(|u| u.id == kuran || kimler.contains(&u.id) || yeni(u.id));
                ic.degisti |= ic.durum.uyeler.len() != once;
                let d = std::mem::take(&mut ic.degisti);
                ic.durum.no += d as u64;
                (d, ic.vazgec.or(ic.obur_kalir(&pk).then_some(Neden::IkiOda)))
            };
            if self.bitti.load(Ordering::SeqCst) {
                break;
            }
            if let Some(neden) = vazgec {
                bitti(neden);
                break;
            }
            if !degisti && son.elapsed() < YINELE {
                continue;
            }
            son = Instant::now();
            let Some(b) = self.muhurlu() else { return };
            if !degisti {
                net.send_many(&kimler, KIND_ODA, &b);
                continue;
            }
            m.sustur_uygula();
            if let Some(f) = &duyur {
                f();
            }
            // Çıkarılan da duysun diye önce yollanır, sonra bırakılır. (Kapı ona çoktan kapandı.)
            for ara in [0, 100, 200] {
                thread::sleep(Duration::from_millis(ara));
                net.send_many(&kimler, KIND_ODA, &b);
            }
            m.kapi_uygula();
        }
        // Oda kapandı: herkes kapıya döner.
        {
            let mut ic = self.ic.lock().unwrap();
            ic.durum.no += 1;
            ic.durum.kapandi = true;
        }
        let b = self.muhurlu().unwrap_or_default();
        for _ in 0..3 {
            net.send_many(&m.kimler(), KIND_ODA, &b);
            thread::sleep(Duration::from_millis(40));
        }
    }

    fn katilan_dongusu(&self, m: &Engine, duyur: Option<Duyur>, bitti: Bitti) {
        let mut odam = None;
        while !self.bitti.load(Ordering::SeqCst) {
            let (kayip, atildim) = {
                let ic = self.ic.lock().unwrap();
                let mut ic = if ic.atildim { ic } else { self.is_var.wait_timeout(ic, Duration::from_millis(1000)).unwrap().0 };
                let canli = ic.kuran.as_ref().is_some_and(|k| k.canli);
                let kayip = !self.ghost && ic.kuran.as_ref().is_some_and(|k| k.an.elapsed() > if canli { KAYIP } else { OLU });
                if kayip {
                    ic.kuran = None;
                    ic.son = if canli { Son::Koptu } else { Son::Yok };
                }
                (kayip, ic.atildim)
            };
            if kayip {
                m.kapi_uygula();
            }
            // Odası değişen bunu hemen duyurur: aynı adla kurulmuş öbür odanın kuranı onu kendi odasında sanmasın.
            let simdi = self.odam();
            if simdi != odam {
                odam = simdi;
                if let Some(f) = &duyur {
                    f();
                }
            }
            if atildim && !self.bitti.load(Ordering::SeqCst) {
                bitti(Neden::Cikarildin);
                return;
            }
        }
    }

    /// Görüşme bitiyor: odayı kuransak herkese kapandığı bildirilir. Motor durmadan önce çağrılır.
    pub fn bitir(&self) {
        self.bitti.store(true, Ordering::SeqCst);
        drop(self.ic.lock().unwrap());
        self.is_var.notify_all();
        if let Some(h) = self.is.lock().unwrap().take().filter(|h| h.thread().id() != thread::current().id()) {
            let _ = h.join();
        }
    }

    // ── Arayüz ──────────────────────────────────────────────────────────────

    pub fn bilgi(&self) -> Bilgi {
        let ic = self.ic.lock().unwrap();
        let d = self.gecerli(&ic);
        Bilgi {
            benim: self.kurdum(),
            kuran: d.map(|d| d.kuran),
            kilitli: d.is_some_and(|d| d.kilitli),
            sustum: d.is_some_and(|d| d.susan.contains(&ic.ben)),
        }
    }

    /// Kullanıcıya gösterilecek durum (normal mod; Ghost'ta Tor'un durumu gösterilir)
    pub fn yazi(&self) -> String {
        let ic = self.ic.lock().unwrap();
        if self.kurdum() {
            return if ic.durum.kilitli {
                "Oda kilitli: yeni kimse giremez."
            } else {
                "Oda açık. Arkadaşların aynı oda adı ve parolayla \"Odaya katıl\"a basınca gelir."
            }
            .into();
        }
        match ic.kuran.as_ref().and_then(|k| k.durum.as_ref()) {
            Some(d) if d.uye(ic.ben).is_some() => "Odadasın. Odayı kuran kişi çıkınca oda kapanır.".into(),
            Some(d) if d.kilitli => "Oda kilitli: odayı kuran kişi yeni gelenleri almıyor. Kilidi açarsa kendiliğinden gireceksin.".into(),
            Some(d) if d.uyeler.len() >= MAX_PEOPLE => format!("Oda dolu ({MAX_PEOPLE}/{MAX_PEOPLE} kişi). Biri çıkınca kendiliğinden gireceksin."),
            Some(_) => "Odaya giriliyor…".into(),
            None => match ic.son {
                Son::Kapandi => KAPANDI,
                Son::Koptu => "Odayı kuran kişiyle bağlantı koptu. Yeniden bağlanılıyor…",
                Son::Yok if ic.bas.elapsed() < ARA => "Oda aranıyor…",
                Son::Yok => "Oda bulunamadı: odayı kuran kişi henüz açmamış olabilir (ya da ad/parola farklı). Açılınca kendiliğinden bağlanacaksın.",
            }
            .into(),
        }
    }
}

/// Liste uzarsa en eskisi düşer.
fn sigdir(l: &mut Vec<u64>) {
    if l.len() > LISTE {
        l.remove(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::kurulan_keys;
    use crate::engine::{bind_socket, Config, Security, Session, VirtualIo};
    use crate::room::{JoinParams, Room};

    /// Kuranın o anki durumunu üyeye verir.
    fn tasi(kuran: &Yonet, uye: &Yonet) -> bool {
        let mut ic = kuran.ic.lock().unwrap();
        ic.durum.no += std::mem::take(&mut ic.degisti) as u64;
        drop(ic);
        uye.geldi(&kuran.muhurlu().unwrap(), false)
    }

    #[test]
    fn kapi() {
        let (k, a) = (Yonet::new(true, false), Yonet::new(false, false));
        k.basla(1, [1; 32]);
        a.basla(2, [2; 32]);
        // Oda kurulmadan kimse kimseyi duymaz
        assert!(!a.girebilir(1, None) && !a.girebilir(3, Some(&[3; 32])));
        // Yeni gelen anahtarıyla alınır; anahtarsız ya da başkasının kimliğiyle giremez
        assert!(!k.girebilir(2, None));
        assert!(k.girebilir(2, Some(&[2; 32])) && k.girebilir(2, None) && !k.girebilir(2, Some(&[9; 32])));
        assert!(tasi(&k, &a) && !tasi(&k, &a), "yalnızca değişiklik uygulanır");
        assert!(a.girebilir(1, None) && a.girebilir(1, Some(&[1; 32])) && !a.girebilir(1, Some(&[9; 32])));
        assert!(!a.girebilir(3, Some(&[3; 32])), "üye kimseyi içeri alamaz");
        assert_eq!(a.bilgi(), Bilgi { benim: false, kuran: Some(1), kilitli: false, sustum: false });
        // Kilitliyken yeni gelen giremez, tanınan dönebilir
        k.kilitle(true).unwrap();
        assert!(!k.girebilir(3, Some(&[3; 32])));
        k.ic.lock().unwrap().durum.uyeler.retain(|u| u.id != 2);
        assert!(!k.girebilir(2, None) && !k.girebilir(2, Some(&[9; 32])) && k.girebilir(2, Some(&[2; 32])));
        k.kilitle(false).unwrap();
        assert!(k.girebilir(3, Some(&[3; 32])));
        // Çıkarılan bir daha giremez
        assert!(tasi(&k, &a) && a.girebilir(3, None));
        k.cikar(3).unwrap();
        assert!(!k.girebilir(3, Some(&[3; 32])) && tasi(&k, &a) && !a.girebilir(3, None) && !a.ic.lock().unwrap().atildim);
        // Herkes için susturma
        let eski = k.muhurlu().unwrap();
        k.sustur(2, true).unwrap();
        assert!(tasi(&k, &a) && a.bilgi().sustum && a.kapi().sustu(2) && !a.kapi().sustu(1));
        assert!(!a.geldi(&eski, false) && a.bilgi().sustum, "eski durum geri getirilemez");
        // Yetkiler yalnızca kuranda; kuran kendini susturamaz ve çıkaramaz
        assert!(a.sustur(1, true).is_err() && a.cikar(1).is_err() && a.kilitle(true).is_err());
        k.sustur(1, true).unwrap();
        k.cikar(1).unwrap();
        assert!(!k.kapi().sustu(1) && k.kapi().icerde(1));
        k.cikar(2).unwrap();
        tasi(&k, &a);
        assert!(a.ic.lock().unwrap().atildim);
    }

    #[test]
    fn imza_ve_kuran() {
        let (k, sahte, a) = (Yonet::new(true, false), Yonet::new(true, false), Yonet::new(false, false));
        k.basla(1, [1; 32]);
        sahte.basla(7, [7; 32]);
        a.basla(2, [2; 32]);
        for i in 0..40 {
            k.girebilir(100 + i, Some(&[i as u8; 32]));
            k.sustur(100 + i, true).unwrap();
        }
        for i in 0..30 {
            k.cikar(200 + i).unwrap();
        }
        let d = k.muhurlu().unwrap();
        let ic = k.ic.lock().unwrap();
        assert_eq!((ic.durum.uyeler.len(), ic.durum.susan.len(), ic.durum.atilan.len()), (MAX_PEOPLE, LISTE, LISTE));
        assert_eq!(ac(&d).unwrap().1, ic.durum);
        assert!(d.len() < 1000, "tek pakete sığmalı: {}", d.len());
        drop(ic);
        // Değiştirilen ya da kısalan durum açılmaz
        for i in [0, 40, 97, 100, d.len() - 1] {
            let mut b = d.clone();
            b[i] ^= 1;
            assert!(!a.geldi(&b, false), "{i}");
        }
        assert!((0..d.len()).all(|n| !a.geldi(&d[..n], false)));
        assert!(!a.girebilir(1, None));
        // Eskiden kalma olabilecek bir duyurunun yerine yenisi geçer; yerinde olduğu görülen kuranın yerine kimse geçemez
        let yeni = |y: &Yonet| {
            thread::sleep(Duration::from_millis(3)); // duyurular aynı milisaniyede olmasın
            y.muhurlu().unwrap()
        };
        assert!(a.geldi(&yeni(&sahte), true) && a.geldi(&yeni(&k), true) && a.bilgi().kuran == Some(1));
        a.geldi(&yeni(&k), true);
        assert!(!a.geldi(&yeni(&sahte), true) && a.bilgi().kuran == Some(1));
        // Ghost'ta kuranın anahtarı Tor'dan gelir; gelene (ve durumu bilinene) dek kapı açıktır
        let g = Yonet::new(false, true);
        g.basla(2, [2; 32]);
        assert!(!g.geldi(&d, false) && g.girebilir(5, None));
        g.sabitle(sahte.pk());
        assert!(!g.geldi(&d, false) && g.girebilir(5, None));
        assert!(g.geldi(&sahte.muhurlu().unwrap(), false) && !g.girebilir(7, None), "içeri alınmadan kimseyle bağlanılmaz");
        assert!(sahte.girebilir(2, Some(&[2; 32])) && tasi(&sahte, &g) && !g.girebilir(5, None) && g.girebilir(7, None));
        g.tor_koptu();
        assert!(g.girebilir(5, None));
    }

    /// Aynı oda iki kez kurulduysa biri kalır; içinde insan olan oda sonradan kapattırılamaz.
    #[test]
    fn iki_odadan_biri() {
        let kur = |id: u64| {
            let y = Yonet::new(true, false);
            y.basla(id, [id as u8; 32]);
            y
        };
        let (a, b) = (kur(1), kur(2));
        let vazgecer = |y: &Yonet| y.ic.lock().unwrap().obur_kalir(&y.pk().unwrap());
        let duyur = |k: &Yonet, o: &Yonet| assert!(!o.geldi(&k.muhurlu().unwrap(), true));
        let bnin = b.pk().map(|p| oda_no(&p));
        a.duyurdu(3, &[3; 32], false, bnin);
        assert_eq!(a.ic.lock().unwrap().durum.uyeler.len(), 1, "öbür odanın duyurusu daha gelmedi");
        duyur(&a, &b);
        duyur(&b, &a);
        assert!(!vazgecer(&a) && !vazgecer(&b), "tek duyuru, programı kapanmış birinden kalma olabilir");
        duyur(&a, &b);
        duyur(&b, &a);
        assert!(vazgecer(&a) != vazgecer(&b), "ikisi de boş: tam biri vazgeçer");
        // Öbür odayı kuran ve onun odasındakiler bizde sayılmaz
        a.duyurdu(1, &[1; 32], true, None); // kendi duyurusu
        a.duyurdu(2, &[2; 32], true, None);
        a.duyurdu(3, &[3; 32], false, bnin);
        assert_eq!(a.ic.lock().unwrap().durum.uyeler.len(), 1);
        a.duyurdu(3, &[3; 32], false, None);
        assert_eq!(a.ic.lock().unwrap().durum.uyeler.len(), 2);
        a.duyurdu(3, &[3; 32], false, bnin);
        assert_eq!(a.ic.lock().unwrap().durum.uyeler.len(), 1, "öbür odaya geçti");
        assert!(b.girebilir(5, Some(&[5; 32])));
        assert!(a.girebilir(5, Some(&[5; 32])));
        duyur(&a, &b);
        assert!(!vazgecer(&b), "bizim odamızdakini kendisinin sanıyor");
        a.duyurdu(5, &[5; 32], false, bnin);
        duyur(&b, &a);
        assert!(vazgecer(&a) && !vazgecer(&b), "içinde insan olan kalır");
        for y in [&a, &b] {
            y.ic.lock().unwrap().bas -= CIFT;
        }
        assert!(vazgecer(&a) && !vazgecer(&b), "boş oda sonradan da vazgeçer");
        assert!(a.girebilir(6, Some(&[6; 32])) && a.girebilir(7, Some(&[7; 32])));
        duyur(&a, &b);
        assert!(!vazgecer(&a) && !vazgecer(&b), "dolu oda kapattırılamaz");
        b.ic.lock().unwrap().durum.uyeler.truncate(1);
        assert!(vazgecer(&b));
        a.ic.lock().unwrap().durum.kapandi = true;
        duyur(&a, &b);
        assert!(!vazgecer(&b), "öbürü kapandı");
    }

    struct Kisi {
        oda: Room,
        y: Arc<Yonet>,
        ses: Arc<Mutex<Vec<f32>>>,
        bitti: Arc<Mutex<Option<Neden>>>,
    }

    impl Kisi {
        fn id(&self) -> u64 {
            self.oda.engine().my_id()
        }
        fn kac(&self) -> usize {
            self.oda.engine().peer_count()
        }
        fn duydugu(&self) -> f32 {
            self.ses.lock().unwrap().clear();
            thread::sleep(Duration::from_millis(500));
            let s = self.ses.lock().unwrap();
            (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
        }
    }

    /// Hep konuşan (ton) ya da susan ses kartı
    fn ses_karti(ton: bool) -> (Arc<Mutex<Vec<f32>>>, VirtualIo) {
        let ses = Arc::new(Mutex::new(Vec::new()));
        let mut ph = 0f32;
        let input = move |b: &mut [f32]| {
            for x in b.iter_mut() {
                ph += 440.0 * std::f32::consts::TAU / 48_000.0;
                *x = if ton { 0.3 * ph.sin() } else { 0.0 };
            }
        };
        (ses.clone(), VirtualIo { input: Arc::new(Mutex::new(input)), output: ses })
    }

    fn katil(oda: &str, ad: &str, kur: bool, ton: bool) -> Result<Kisi, String> {
        let y = Yonet::new(kur, false);
        let (ses, io) = ses_karti(ton);
        let bitti = Arc::new(Mutex::new(None));
        let b = bitti.clone();
        let p = JoinParams {
            room: oda,
            password: "p",
            name: ad,
            public: None,
            keepalive_server: None,
            keys: None,
            yonet: Some((y.clone(), Box::new(move |n| *b.lock().unwrap() = Some(n)))),
        };
        let cfg = Config { denoise: false, agc: false, virtual_io: Some(io), ..Config::default() };
        let oda = Room::join(bind_socket(Some(0), false).unwrap(), p, cfg, Arc::new(|_| {}))?;
        Ok(Kisi { oda, y, ses, bitti })
    }

    fn olana_dek(ne: &str, sn: u64, f: impl Fn() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(sn), "olmadı: {ne}");
            thread::sleep(Duration::from_millis(30));
        }
        println!("{ne}: {:.1} sn", t.elapsed().as_secs_f32());
    }

    /// Baştan sona bir kurulan oda (yerel buluşma sunucularıyla).
    #[test]
    fn kurulan_oda() {
        crate::signal::sahte::baslat();
        const ODA: &str = "kurulan oda";
        let a = katil(ODA, "Ayla", false, true).unwrap();
        let b = katil(ODA, "Barış", false, false).unwrap();
        thread::sleep(Duration::from_millis(800));
        assert!(a.kac() == 0 && b.kac() == 0, "oda kurulmadan buluşulmaz");
        assert!(a.y.yazi().starts_with("Oda "), "{}", a.y.yazi());

        let k = katil(ODA, "Kaan", true, false).unwrap();
        olana_dek("herkes bağlandı", 10, || [&a, &b, &k].iter().all(|x| x.kac() == 2));
        assert!(a.y.yazi().starts_with("Odadasın"));
        assert!(b.duydugu() > 0.05);

        k.y.sustur(a.id(), true).unwrap();
        olana_dek("susturuldu", 3, || a.y.bilgi().sustum && b.oda.engine().stats().peers.iter().any(|p| p.id == a.id() && p.susturuldu));
        thread::sleep(Duration::from_millis(300));
        assert!(b.duydugu() < 0.002);
        k.y.sustur(a.id(), false).unwrap();
        olana_dek("sesi geri geldi", 5, || b.duydugu() > 0.05);

        k.y.kilitle(true).unwrap();
        let c = katil(ODA, "Cem", false, false).unwrap();
        olana_dek("kilitli denildi", 4, || c.y.yazi().contains("kilitli"));
        assert_eq!((c.kac(), k.kac()), (0, 2));
        k.y.kilitle(false).unwrap();
        olana_dek("kilit açılınca girdi", 10, || [&a, &b, &c, &k].iter().all(|x| x.kac() == 3));

        k.y.cikar(b.id()).unwrap();
        olana_dek("çıkarıldı", 3, || *b.bitti.lock().unwrap() == Some(Neden::Cikarildin) && [&a, &c, &k].iter().all(|x| x.kac() == 2));
        // Programı kapanmasa da ne duyar ne duyulur
        thread::sleep(Duration::from_millis(1500));
        assert!([&a, &c, &k].iter().all(|x| x.oda.engine().stats().peers.iter().all(|p| p.id != b.id())));
        assert!(b.duydugu() < 0.002);
        b.oda.leave();

        let e = katil(ODA, "Sahte", true, false).err();
        assert!(e.as_ref().is_some_and(|e| e.contains("zaten var")), "{e:?}");

        k.oda.leave();
        olana_dek("oda kapandı", 4, || a.kac() == 0 && c.kac() == 0 && a.y.yazi().contains("oda kapandı"));
        // Başkası yeniden kurunca bekleyenler kendiliğinden girer
        let k = katil(ODA, "Kerem", true, false).unwrap();
        olana_dek("yeniden kuruldu", 10, || [&a, &c, &k].iter().all(|x| x.kac() == 2));
        for x in [a, c, k] {
            x.oda.leave();
        }
    }

    /// Kuranın bağlantısı kopukken ya da aynı anda ikinci kez kurulan oda: sonunda tek oda kalır.
    #[test]
    fn iki_kez_kurulan_oda() {
        let sunucular = crate::signal::sahte::baslat();
        let bitti = |k: &Kisi| *k.bitti.lock().unwrap() == Some(Neden::IkiOda);
        // İlk kuranın buluşma bağlantısı kopar; ikincisi onu göremeden kurar.
        let iki = |oda: &str| {
            let a = katil(oda, "Ayla", true, false).unwrap();
            let konu = format!("{}/x", kurulan_keys(oda, "p").topic);
            sunucular.iter().for_each(|s| s.unut(&konu));
            (a, katil(oda, "Barış", true, false).unwrap())
        };
        let (a, b) = iki("iki kez 1");
        let c = katil("iki kez 1", "Cem", false, false).unwrap();
        olana_dek("ikinci odaya girdi", 15, || b.kac() == 1 && c.kac() == 1);
        crate::signal::nabiz(Duration::from_secs(3)); // ilk kuranın bağlantısı geri gelir
        olana_dek("boş oda kapandı", 20, || bitti(&a));
        assert!(!bitti(&b) && b.kac() == 1 && c.kac() == 1);

        let (d, e) = iki("iki kez 2");
        crate::signal::nabiz(Duration::from_secs(3));
        olana_dek("biri vazgeçti", 20, || bitti(&d) || bitti(&e));
        thread::sleep(Duration::from_secs(2));
        assert!(bitti(&d) != bitti(&e));
        for x in [a, b, c, d, e] {
            x.oda.leave();
        }
    }

    /// Gerçek Tor ağı: aynı oda ikinci kez kurulamaz; aynı anda kurulursa biri kalır. İnternet ister, birkaç dakika sürer.
    #[test]
    #[ignore]
    fn tor_ayni_oda() {
        type Biten = Arc<Mutex<Option<Neden>>>;
        let kur = |tohum: &[u8; 32], ad: &str| {
            let y = Yonet::new(true, true);
            let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            let adres = sock.local_addr().unwrap();
            let cfg = Config { denoise: false, agc: false, ghost: true, virtual_io: Some(ses_karti(false).1), yonet: Some(y.clone()), ..Config::default() };
            let s = Session { name: ad.into(), security: Security::RoomKey([9; 32]), targets: vec![] };
            let e = Arc::new(Engine::start(sock, s, cfg, Arc::new(|_| {})).unwrap());
            let t = crate::tor::TorRoom::start(tohum, y.clone(), adres, Arc::new(|_, _| {}), Arc::new(|_| false)).unwrap();
            let bitti: Biten = Arc::default();
            let b = bitti.clone();
            y.calistir(e.clone(), None, Box::new(move |n| *b.lock().unwrap() = Some(n)));
            (e, y, t, bitti)
        };
        let biten = |b: &Biten| *b.lock().unwrap();
        let t = random_bytes::<32>();
        let a = kur(&t, "Bir");
        olana_dek("oda açıldı", 240, || a.2.status().contains("Tor'da açık"));
        let b = kur(&t, "İki");
        olana_dek("ikincisine oda var denildi", 120, || biten(&b.3) == Some(Neden::OdaVar));
        assert_eq!(biten(&a.3), None);
        drop((a, b));
        let t = random_bytes::<32>();
        let (a, b) = (kur(&t, "Bir"), kur(&t, "İki"));
        olana_dek("aynı anda kuranlardan biri vazgeçti", 400, || biten(&a.3).is_some() || biten(&b.3).is_some());
        println!("{:?} {:?}", biten(&a.3), biten(&b.3));
        thread::sleep(Duration::from_secs(40));
        assert!(biten(&a.3).is_some() != biten(&b.3).is_some());
    }

    /// Gerçek Tor ağı: kuran, içeridekiler, kilit, çıkarma. İnternet ister, birkaç dakika sürer.
    #[test]
    #[ignore]
    fn tor_kurulan_oda() {
        let tohum = random_bytes::<32>();
        let kur = |ad: &str, kur: bool, ton: bool| {
            let y = Yonet::new(kur, true);
            let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            let adres = sock.local_addr().unwrap();
            let (ses, io) = ses_karti(ton);
            let cfg = Config { denoise: false, agc: false, ghost: true, jitter_ms: 250, virtual_io: Some(io), yonet: Some(y.clone()), ..Config::default() };
            let s = Session { name: ad.into(), security: Security::RoomKey([9; 32]), targets: vec![] };
            let e = Arc::new(Engine::start(sock, s, cfg, Arc::new(|_| {})).unwrap());
            let t = crate::tor::dene_baslat(&tohum, &y, &e, adres);
            (e, y, t, ses)
        };
        let k = kur("Kuran", true, false);
        let a = kur("Ayla", false, true);
        let b = kur("Barış", false, false);
        let kac = |e: &Engine| e.stats().peers.iter().filter(|p| p.rtt_ms > 0).count();
        olana_dek("üç kişi buluştu", 400, || kac(&k.0) == 2 && kac(&a.0) == 2 && kac(&b.0) == 2);
        println!("{} | {} | {}", k.2.status(), a.2.status(), b.2.status());
        k.1.kilitle(true).unwrap();
        let c = kur("Cem", false, false);
        olana_dek("kilitli denildi", 180, || c.2.status().contains("kilitli"));
        assert!(kac(&k.0) == 2 && kac(&c.0) == 0);
        k.1.sustur(a.0.my_id(), true).unwrap();
        olana_dek("susturuldu", 20, || a.1.bilgi().sustum && b.1.bilgi().kilitli);
        k.1.cikar(b.0.my_id()).unwrap();
        olana_dek("çıkarıldı", 30, || kac(&k.0) == 1 && kac(&a.0) == 1);
        k.1.kilitle(false).unwrap();
        olana_dek("kilit açılınca girdi", 120, || kac(&k.0) == 2 && kac(&a.0) == 2 && kac(&c.0) == 2);
        b.1.bitir();
        // Uygulamadaki sırayla. (Tor o an tıkalıysa kapandı haberi yolda kaybolur; hat kapanınca katılan yine öğrenir.)
        let (e, y, mut t, _ses) = k;
        y.bitir();
        e.stop();
        thread::sleep(Duration::from_millis(400));
        t.stop();
        olana_dek("oda kapandı", 60, || a.1.bilgi().kuran.is_none());
        println!("haberi geldi: {}", a.1.kapandi());
        drop((a, b, c));
    }
}
