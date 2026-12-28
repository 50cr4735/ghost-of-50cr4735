//! Ekibin ortak sohbeti: görüşmede olsun olmasın bütün üyeler yazışır.
//!
//! Sunucumuz yoktur; mesajlar da durum duyuruları gibi herkese açık MQTT sunucularından, ekip anahtarıyla şifreli geçer.
//! Konular (`<sohbet konusu>/…`; eski sürümler bunları dinlemez):
//! - `c/<kimlik>`  geçici: üyenin şimdi yazdığı mesaj
//! - `s/<kimlik>`  kalıcı: üyenin son mesajları; o sırada çevrimdışı olan, bağlanınca bunları alır
//! - `i/<kimlik>`  geçici: o üyeden istenen eski mesajlar ve ekler (sesli mesaj, çıkartma)
//! - `p/<kimlik>`  geçici: o üyenin istenenleri verdiği yer; yalnızca bir şey beklerken dinlenir
//!
//! Her mesajı yazanı imzalar ve içinde bir önceki mesajının zamanı (`o`) vardır: eksik kalan böyle anlaşılır ve çevrimiçi
//! üyelerden istenir. İmzalı olduğu için onu kimin ilettiği önemsizdir. Mesajın kimliği, yazanı ve zamanıdır (`z`).
//! Tepkiler aynı yoldan gider ama bu zincire girmez: `o`ları sıfırdır.

use super::*;
use crate::parca::{parca, Ek, Inen};
use std::collections::BTreeMap;

/// Sohbeti bilen sürümler bunu durum duyurusunda söyler.
pub(super) const SURUM: u8 = 1;
pub(super) const DALLAR: [&str; 4] = ["c", "s", "i", "p"];
/// Kalıcı listenin en büyük boyutu ve en eski mesajı
const LISTE_BOY: usize = 8 * 1024;
const LISTE_YAS_MS: u64 = 14 * 86_400_000;
/// Liste, son mesajdan bu kadar sonra (ama ilkinden en geç bu kadar sonra) yayınlanır.
const LISTE_BEKLE: Duration = Duration::from_millis(2500);
const LISTE_EN_GEC: Duration = Duration::from_secs(10);
/// Bir istekle verilen mesajların toplam boyutu
const YANIT_BOY: usize = 16 * 1024;
const VERI_EN_COK: usize = 24 * 1024;
/// Bellekte tutulan (eksik kalan üyelere verilebilen) mesajlar
const GUNLUK_EN_COK: usize = 600;
const GUNLUK_BOY: usize = 1 << 20;
/// Bundan eski eksikler aranmaz
const EKSIK_YAS_MS: u64 = 30 * 86_400_000;
/// İstenen mesajlar bu sürede gelmezse başka bir üyeden istenir.
const ISTE_BEKLE: Duration = Duration::from_secs(3);
/// Bu kadar yakında yazan üye, durumu bilinmese de çevrimiçi sayılır.
const TEMAS: Duration = Duration::from_secs(180);
/// Aynı parça bu süre içinde bir daha istenirse yeniden yayınlanmaz: ilk yayını herkes alır.
const AYNI_PARCA: Duration = Duration::from_millis(1500);
const P_DINLE: Duration = Duration::from_secs(10);
/// Aynı anda indirilen ek
const INEN_EN_COK: usize = 2;
/// Yazanın saati bundan çok şaşıyorsa mesaj, bize geldiği zamanla gösterilir.
const SAAT_FARKI_MS: u64 = 30_000;

/// Sohbetin saklanan bilgileri (mesajların kendisi sohbet geçmişindedir)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SohbetKayit {
    /// Üyelerin görülen son mesajları: yeniden gelirse "yeni" sayılmaz
    #[serde(default)]
    son: HashMap<String, u64>,
    /// Kendi son mesajımız (tepki değil)
    #[serde(default)]
    onceki: u64,
    /// Bu ana kadarki mesajlar silindi: başkasından gelse de gösterilmez
    #[serde(default)]
    taban: u64,
    /// Ekibe katıldığımız an: öncekiler yeni sayılmaz, eksikleri aranmaz
    #[serde(default)]
    pub(super) katildi: u64,
    #[serde(default)]
    okunmamis: u32,
    #[serde(default)]
    sessiz: bool,
}

impl SohbetKayit {
    /// Okunmamış mesaj sayısı, bildirimler kapalı mı
    pub(super) fn ozet(&self) -> (u32, bool) {
        (self.okunmamis, self.sessiz)
    }
}

/// İmzalanan gövde
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Govde {
    z: u64,
    o: u64,
    ad: String,
    #[serde(flatten)]
    i: Icerik,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tepki: Option<TepkiGovde>,
}

/// Tepki bırakılan mesajın sahibi ve zamanı, emoji (boşsa geri alındı)
#[derive(Serialize, Deserialize, Clone, Debug)]
struct TepkiGovde {
    k: String,
    m: u64,
    e: String,
}

/// Bir üyeden istenenler (`i/<kimlik>`)
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Istek {
    /// `kim`in `ilk` ile `son` arasında (ikisi hariç) yazdıkları
    Mesaj { kim: String, ilk: u64, son: u64 },
    Ek { ozet: String, p: Vec<u16> },
}

/// Günlükteki mesaj: `[açık anahtar 32][imza 64][gövde]`
struct Kutu {
    ham: Arc<Vec<u8>>,
    o: u64,
    tepki: bool,
}

/// `kim`in `ilk` ile `son` arasında yazdıkları eksik
struct Bosluk {
    kim: String,
    ilk: u64,
    son: u64,
    denenen: Vec<String>,
    istendi: Option<An>,
}

struct InenEk {
    x: Inen,
    yazan: String,
    /// Şu an istenen üye
    kime: Option<String>,
    denenen: Vec<String>,
}

#[derive(Default)]
pub(super) struct Sohbet {
    gunluk: HashMap<String, BTreeMap<u64, Kutu>>,
    boy: usize,
    /// Yazan başına: buraya kadarı bilinmiyor ya da bellekten çıktı, aranmaz
    alt: HashMap<String, u64>,
    /// Yazılmış, henüz yayınlanmamış mesajlarımız
    giden: Vec<(u64, Arc<Vec<u8>>)>,
    /// Kalıcı listemiz değişti: ilk değişiklik ve yayınlanacağı an
    liste: Option<(An, An)>,
    bosluk: Vec<Bosluk>,
    inen: Vec<InenEk>,
    temas: HashMap<String, An>,
    p_son: Option<An>,
    /// Üç sunucudan gelen kopyalar bir kez işlenir
    gorulen: VecDeque<[u8; 8]>,
    verilen: Vec<(String, u16, usize, An)>,
}

impl Sohbet {
    /// Görülmüş mesajlar, saklanmadıysa geri gelmez. Okunmamış varken hepsi alınır: yoksa okunamadan kaybolurlardı.
    pub(super) fn yeni(k: &SohbetKayit) -> Sohbet {
        Sohbet { alt: if k.okunmamis == 0 { k.son.clone() } else { HashMap::new() }, ..Default::default() }
    }

    fn var(&self, kim: &str, z: u64) -> bool {
        self.gunluk.get(kim).is_some_and(|m| m.contains_key(&z))
    }

    fn ekle(&mut self, kim: &str, g: &Govde, ham: Arc<Vec<u8>>) {
        self.boy += ham.len();
        if let Some(e) = self.gunluk.entry(kim.into()).or_default().insert(g.z, Kutu { ham, o: g.o, tepki: g.tepki.is_some() }) {
            self.boy -= e.ham.len();
        }
        while self.boy > GUNLUK_BOY || self.gunluk.values().map(BTreeMap::len).sum::<usize>() > GUNLUK_EN_COK {
            let Some(kim) = self.gunluk.iter().filter_map(|(k, m)| Some((m.keys().next()?, k))).min().map(|x| x.1.clone()) else { return };
            if let Some((z, k)) = self.gunluk.get_mut(&kim).and_then(BTreeMap::pop_first) {
                self.boy -= k.ham.len();
                let alt = self.alt.entry(kim).or_default();
                *alt = (*alt).max(z);
            }
        }
    }

    /// Üye çevrimiçi oldu: ondan yeniden istenebilir.
    pub(super) fn geldi(&mut self, uye: &str) {
        self.bosluk.iter_mut().map(|b| &mut b.denenen).chain(self.inen.iter_mut().map(|i| &mut i.denenen)).for_each(|d| d.retain(|x| x != uye));
    }

    fn ilk_kez(&mut self, veri: &[u8]) -> bool {
        let h: [u8; 8] = Sha256::digest(veri)[..8].try_into().unwrap();
        if self.gorulen.contains(&h) {
            return false;
        }
        self.gorulen.push_back(h);
        if self.gorulen.len() > 256 {
            self.gorulen.pop_front();
        }
        true
    }
}

/// Yalnızca bir sunucudan gidecek istek ya da yanıt: (kaçıncı sunucu, konu, veri)
pub(super) type Tekil = (usize, String, Vec<u8>);

impl Ekip {
    fn s_muhurle(&mut self, veri: &[u8]) -> Vec<u8> {
        let mut o = Vec::new();
        self.s_crypto.seal(veri, &mut o);
        o
    }

    /// Dinlenecek sohbet konuları
    pub(super) fn sohbet_konulari(&self, now: An) -> Vec<String> {
        if self.deneme {
            return vec![];
        }
        let k = &self.s_konu;
        let mut v = vec![format!("{k}/c/+"), format!("{k}/s/+"), format!("{k}/i/{}", self.ben)];
        if self.sohbet.p_son.is_some_and(|p| now - p < P_DINLE) {
            v.push(format!("{k}/p/+"));
        }
        v
    }

    /// Yeni bir mesajımızı yazar: imzalanır, yayınlanacaklara girer.
    fn sohbete_yaz(&mut self, ad: &str, i: Icerik, tepki: Option<TepkiGovde>) -> (Govde, Arc<Vec<u8>>) {
        let son = self.k.sohbet.son.get(&self.ben).copied().unwrap_or(0);
        let o = if tepki.is_some() { 0 } else { self.k.sohbet.onceki };
        let g = Govde { z: unix_ms().max(son + 1), o, ad: ad.into(), i, tepki };
        let govde = serde_json::to_vec(&g).unwrap_or_default();
        let imza = self.imza.sign(&imzalanan(&self.s_konu, "c", &govde)).to_bytes();
        let ham = Arc::new([&self.imza.verifying_key().to_bytes()[..], &imza, &govde].concat());
        self.k.sohbet.son.insert(self.ben.clone(), g.z);
        if g.tepki.is_none() {
            self.k.sohbet.onceki = g.z;
        }
        let ben = self.ben.clone();
        self.sohbet.ekle(&ben, &g, ham.clone());
        self.sohbet.giden.push((g.z, ham.clone()));
        let now = An::simdi();
        let ilk = self.sohbet.liste.map_or(now, |l| l.0);
        self.sohbet.liste = Some((ilk, (now + LISTE_BEKLE).min(ilk + LISTE_EN_GEC)));
        (g, ham)
    }

    /// Kalıcı liste: `[açık anahtar 32]([uzunluk 2][imza 64][gövde])…`
    pub(super) fn sohbet_listesi(&mut self) -> Option<Giden> {
        self.sohbet.liste = None;
        let taban = unix_ms().saturating_sub(LISTE_YAS_MS);
        let mut v = self.imza.verifying_key().to_bytes().to_vec();
        for (_, k) in self.sohbet.gunluk.get(&self.ben)?.iter().rev().take_while(|(z, _)| **z > taban) {
            let p = &k.ham[32..];
            // En yenisi uzun da olsa girer: çevrimdışı olanlar onu yalnızca buradan alır
            if v.len() > 32 && v.len() + p.len() + 2 > LISTE_BOY {
                break;
            }
            v.extend_from_slice(&(p.len() as u16).to_be_bytes());
            v.extend_from_slice(p);
        }
        (v.len() > 32).then(|| Giden { konu: format!("{}/s/{}", self.s_konu, self.ben), veri: self.s_muhurle(&v), kalici: true })
    }

    /// Bekleyen bir şey varsa hemen yayınlanacaklar (kapanırken, telefon arkaya geçerken)
    pub(super) fn sohbeti_bosalt(&mut self) -> Vec<Giden> {
        let konu = format!("{}/c/{}", self.s_konu, self.ben);
        let giden = std::mem::take(&mut self.sohbet.giden);
        let mut v: Vec<Giden> = giden.iter().map(|(_, ham)| Giden { konu: konu.clone(), veri: self.s_muhurle(ham), kalici: false }).collect();
        if self.sohbet.liste.is_some() {
            v.extend(self.sohbet_listesi());
        }
        v
    }

    /// İmzası doğru ve yeni bir mesajsa günlüğe ekler. `canli`: şimdi yazıldı, geçmişten gelmedi.
    fn sohbet_isle(&mut self, ham: &[u8], canli: bool, olaylar: &mut Vec<Olay>, ekler: &mut Vec<(Ek, String)>) -> bool {
        let (Some(pk), Some(imza), Some(govde)) = (ham.get(..32), ham.get(32..96), ham.get(96..)) else { return false };
        let (pk, imza): ([u8; 32], [u8; 64]) = (pk.try_into().unwrap(), imza.try_into().unwrap());
        let (kim, simdi) = (kimlik_of(&pk), unix_ms());
        let Ok(g) = serde_json::from_slice::<Govde>(govde) else { return false };
        let (benim, taban) = (kim == self.ben, self.k.sohbet.taban);
        let gorulmus = g.z <= self.sohbet.alt.get(&kim).copied().unwrap_or(0);
        if g.z <= taban || g.z > simdi + 86_400_000 || self.sohbet.var(&kim, g.z) || (gorulmus && !benim) || (canli && self.k.ayrilan.contains(&kim)) {
            return false;
        }
        let dogru = VerifyingKey::from_bytes(&pk).is_ok_and(|k| k.verify_strict(&imzalanan(&self.s_konu, "c", govde), &Signature::from_bytes(&imza)).is_ok());
        if !dogru {
            return false;
        }
        if benim && g.tepki.is_none() {
            self.k.sohbet.onceki = g.z.max(self.k.sohbet.onceki);
        }
        if gorulmus {
            // Kendi kalıcı listemizden: gösterilmez ama sıradaki listede de yer alır
            self.sohbet.ekle(&kim, &g, Arc::new(ham.to_vec()));
            return false;
        }
        let son = self.k.sohbet.son.entry(kim.clone()).or_default();
        let yeni = !benim && g.z > *son && g.z > self.k.sohbet.katildi;
        *son = g.z.max(*son);
        self.sohbet.ekle(&kim, &g, Arc::new(ham.to_vec()));
        let ad = match self.ad_of(&kim) {
            a if a.is_empty() => clip_name(&g.ad, 40),
            a => a,
        };
        let (ekip, ekip_ad) = (self.id.clone(), self.k.ad.clone());
        match g.tepki {
            Some(t) if t.k.len() <= 64 && crate::chat::tepki_gecerli(&t.e) => {
                let tepki = Tepki { kimden: t.k, zaman: t.m, kim, ad, benim, e: t.e, an: g.z };
                olaylar.push(Olay::SohbetTepki { ekip, ekip_ad, tepki });
            }
            Some(_) => {}
            None => {
                // Hiçbir şeyi tanınmayan mesaj daha yeni bir sürümdendir: boş yazılır, arayüz bunu söyler.
                let i = g.i.suz().unwrap_or_default();
                if let Some(ek) = i.ek.clone().filter(|_| simdi.saturating_sub(g.z) < LISTE_YAS_MS) {
                    ekler.push((ek, kim.clone()));
                }
                let geldi = (canli && simdi.abs_diff(g.z) > SAAT_FARKI_MS).then_some(simdi);
                let satir = i.satir(Satir { geldi, paket: Some(hex(ham)), ..Satir::yeni(&kim, &ad, benim, g.z) });
                self.k.sohbet.okunmamis += yeni as u32;
                olaylar.push(Olay::Sohbet { ekip, ekip_ad, satir, yeni: yeni && !self.k.sohbet.sessiz });
            }
        }
        true
    }

    /// Zincirdeki eksikleri bulur; denenen üyeler, aynı eksik sürüyorsa unutulmaz.
    fn bosluklari_bul(&mut self) {
        let esik = self.k.sohbet.katildi.max(self.k.sohbet.taban).max(unix_ms().saturating_sub(EKSIK_YAS_MS));
        let mut eski = std::mem::take(&mut self.sohbet.bosluk);
        for (kim, m) in &self.sohbet.gunluk {
            let mut once = self.sohbet.alt.get(kim).copied().unwrap_or(0);
            for (z, k) in m.iter().filter(|(_, k)| !k.tepki) {
                if k.o > once && k.o > esik {
                    let ayni = eski.iter().position(|b| (&b.kim, b.ilk, b.son) == (kim, once, *z)).map(|i| eski.swap_remove(i));
                    self.sohbet.bosluk.push(ayni.unwrap_or(Bosluk { kim: kim.clone(), ilk: once, son: *z, denenen: vec![], istendi: None }));
                }
                once = once.max(*z);
            }
        }
    }

    /// Bir şey istenebilecek üyeler, `once` başta
    fn adaylar(&self, once: &str, simdi: Simdi, now: An) -> Vec<String> {
        let acik = |u: &str| {
            self.sohbet.temas.get(u).is_some_and(|t| now - *t < TEMAS)
                || (self.canli.get(u).is_some_and(|c| c.s >= SURUM) && self.hal_of(u, simdi) != Hal::Yok)
        };
        let mut v: Vec<String> = self.k.uyeler.iter().map(|u| u.id.clone()).filter(|u| acik(u)).collect();
        v.sort_by_key(|u| u != once);
        v
    }

    fn istek(&mut self, yol: usize, kime: &str, i: &Istek) -> Tekil {
        let veri = self.s_muhurle(&serde_json::to_vec(i).unwrap_or_default());
        (yol, format!("{}/i/{kime}", self.s_konu), veri)
    }

    /// Zamanı gelen işler: yayınlar, eksik mesajlar ve ekler. `yeni`: yeni bir sunucuya bağlanıldı
    pub(super) fn sohbeti_yurut(&mut self, now: An, simdi: Simdi, yeni: bool, arkada: bool, giden: &mut Vec<Giden>, tekil: &mut Vec<Tekil>, vade: &mut Vec<An>) {
        if self.deneme {
            return;
        }
        let konu = format!("{}/c/{}", self.s_konu, self.ben);
        for (_, ham) in std::mem::take(&mut self.sohbet.giden) {
            giden.push(Giden { konu: konu.clone(), veri: self.s_muhurle(&ham), kalici: false });
        }
        match self.sohbet.liste {
            Some((_, an)) if an > now && !arkada && !yeni => vade.push(an),
            None if !yeni => {}
            _ => giden.extend(self.sohbet_listesi()),
        }

        let mut istekler: Vec<(usize, String, Istek)> = Vec::new();
        let mut bosluk = std::mem::take(&mut self.sohbet.bosluk);
        let mut suren = 0;
        for b in &mut bosluk {
            if suren >= 4 {
                break;
            }
            if let Some(a) = b.istendi.filter(|a| now - *a < ISTE_BEKLE) {
                suren += 1;
                vade.push(a + ISTE_BEKLE);
                continue;
            }
            b.istendi = None;
            if let Some(kime) = self.adaylar(&b.kim, simdi, now).into_iter().find(|a| !b.denenen.contains(a)) {
                istekler.push((b.denenen.len(), kime.clone(), Istek::Mesaj { kim: b.kim.clone(), ilk: b.ilk, son: b.son }));
                b.denenen.push(kime);
                b.istendi = Some(now);
                suren += 1;
                vade.push(now + ISTE_BEKLE);
            }
        }
        self.sohbet.bosluk = bosluk;

        let mut inen = std::mem::take(&mut self.sohbet.inen);
        let mut suren = 0;
        for i in &mut inen {
            if suren >= INEN_EN_COK {
                break;
            }
            let mut p = if i.kime.is_some() { i.x.iste(now) } else { vec![] };
            if i.x.bos >= 3 {
                i.denenen.extend(i.kime.take());
            }
            if i.kime.is_none() {
                i.kime = self.adaylar(&i.yazan, simdi, now).into_iter().find(|a| !i.denenen.contains(a));
                i.x.sifirla();
                p = if i.kime.is_some() { i.x.iste(now) } else { vec![] };
            }
            let Some(kime) = &i.kime else { continue };
            suren += 1;
            if !p.is_empty() {
                istekler.push((i.x.yol, kime.clone(), Istek::Ek { ozet: i.x.ek.ozet.clone(), p }));
            }
            vade.extend(i.x.vade());
        }
        self.sohbet.inen = inen;

        if !istekler.is_empty() {
            self.sohbet.p_son = Some(now);
        }
        vade.extend(self.sohbet.p_son.map(|p| p + P_DINLE).filter(|v| *v > now));
        tekil.extend(istekler.into_iter().map(|(yol, kime, i)| self.istek(yol, &kime, &i)));
    }

    /// İstenen mesajlar (yeniden eskiye), `[1]([uzunluk 2][mesaj])…`
    fn mesajlari_ver(&mut self, kim: &str, ilk: u64, son: u64) -> Option<Vec<u8>> {
        let mut v = vec![1u8];
        for (_, k) in self.sohbet.gunluk.get(kim)?.range(ilk.checked_add(1)?..son.max(ilk + 1)).rev() {
            if v.len() > 1 && v.len() + k.ham.len() > YANIT_BOY {
                break;
            }
            v.extend_from_slice(&(k.ham.len() as u16).to_be_bytes());
            v.extend_from_slice(&k.ham);
        }
        (v.len() > 1).then(|| self.s_muhurle(&v))
    }

    /// Yayınlanmayı bekleyen mesajlarımız
    pub(super) fn sohbet_bekleyen(&self) -> Vec<u64> {
        self.sohbet.giden.iter().map(|g| g.0).collect()
    }
}

/// `[uzunluk 2][veri]` dizisi
fn parcala(mut b: &[u8]) -> Vec<&[u8]> {
    let mut v = Vec::new();
    while let Some(n) = b.get(..2) {
        let n = u16::from_be_bytes(n.try_into().unwrap()) as usize;
        let Some(p) = b.get(2..2 + n) else { break };
        v.push(p);
        b = &b[2 + n..];
    }
    v
}

impl Ic {
    /// Sohbet konularından birine gelen veri
    pub(super) fn sohbet_gelen(&self, ekip: &str, dal: &str, kimlik: &str, veri: &[u8]) {
        if veri.is_empty() || veri.len() > VERI_EN_COK || kimlik.len() != 32 {
            return;
        }
        let yol = crate::signal::gelen_yol();
        let (mut olaylar, mut ekler, mut istenen, mut biten) = (Vec::new(), Vec::new(), None, None);
        {
            let mut g = self.st.lock().unwrap();
            let Some(e) = g.ekipler.iter_mut().find(|e| e.id == ekip && !e.deneme) else { return };
            if !e.sohbet.ilk_kez(veri) {
                return;
            }
            let Some(p) = e.s_crypto.open(veri) else { return };
            match dal {
                "c" | "s" => {
                    let canli = dal == "c";
                    if p.len() < 96 || kimlik_of(p[..32].try_into().unwrap()) != kimlik {
                        return;
                    }
                    if canli {
                        e.sohbet.temas.insert(kimlik.into(), An::simdi());
                        e.sohbet.geldi(kimlik);
                        e.sohbet_isle(&p, true, &mut olaylar, &mut ekler);
                    } else {
                        // Listede yeniden eskiye durur
                        for x in parcala(&p[32..]).into_iter().rev() {
                            e.sohbet_isle(&[&p[..32], x].concat(), false, &mut olaylar, &mut ekler);
                        }
                    }
                }
                "p" => match p.first() {
                    Some(1) => {
                        for x in parcala(&p[1..]).into_iter().rev() {
                            e.sohbet_isle(x, false, &mut olaylar, &mut ekler);
                        }
                    }
                    Some(2) if p.len() > 35 => {
                        let (ozet, i) = (hex(&p[1..33]), u16::from_be_bytes([p[33], p[34]]));
                        if let Some(n) = e.sohbet.inen.iter().position(|x| x.x.ek.ozet == ozet) {
                            e.sohbet.inen[n].x.ekle(i, &p[35..]);
                            if e.sohbet.inen[n].x.tamam() {
                                biten = e.sohbet.inen.remove(n).x.bitir().map(|v| (ozet, v));
                            }
                        }
                    }
                    _ => return,
                },
                "i" if kimlik == e.ben => match serde_json::from_slice(&p) {
                    Ok(Istek::Mesaj { kim, ilk, son }) => istenen = e.mesajlari_ver(&kim, ilk, son).map(|v| vec![v]).map(Ok),
                    Ok(Istek::Ek { ozet, p }) if unhex::<32>(&ozet).is_some() => istenen = Some(Err((ozet, p))),
                    _ => return,
                },
                _ => return,
            }
            if !olaylar.is_empty() {
                e.bosluklari_bul();
                olaylar.push(Olay::Kaydet);
            }
        }
        if let Some(i) = istenen {
            self.sohbet_ver(ekip, yol, i);
        }
        for o in olaylar {
            (self.olay)(o);
        }
        if let Some((ozet, v)) = biten {
            (self.olay)(Olay::SohbetEk { ekip: ekip.into(), ozet, veri: Arc::new(v) });
        }
        for (ek, yazan) in ekler {
            self.sohbet_ek(ekip, ek, &yazan);
        }
        self.uyandir();
    }

    /// İstenen mesajları (`Ok`) ya da ek parçalarını (`Err`) isteğin geldiği sunucudan yayınlar.
    fn sohbet_ver(&self, ekip: &str, yol: usize, istenen: Result<Vec<Vec<u8>>, (String, Vec<u16>)>) {
        let mut st = self.st.lock().unwrap();
        let (veriler, konu) = match istenen {
            Ok(v) => (v, st.ekip(ekip).map(|e| format!("{}/p/{}", e.s_konu, e.ben))),
            Err((ozet, p)) => {
                let f = st.ekler.clone();
                drop(st);
                let veri = f.and_then(|f| f(ekip, &ozet));
                st = self.st.lock().unwrap();
                let (Some(veri), Some(e)) = (veri, st.ekip(ekip)) else { return };
                let now = An::simdi();
                e.sohbet.verilen.retain(|v| now - v.3 < AYNI_PARCA);
                let mut v = Vec::new();
                for i in p.into_iter().take(8) {
                    let Some(d) = parca(&veri, i).filter(|_| !e.sohbet.verilen.iter().any(|x| (&x.0, x.1, x.2) == (&ozet, i, yol))) else { continue };
                    e.sohbet.verilen.push((ozet.clone(), i, yol, now));
                    let b = [&[2u8][..], &unhex::<32>(&ozet).unwrap_or_default(), &i.to_be_bytes(), d].concat();
                    v.push(e.s_muhurle(&b));
                }
                (v, Some(format!("{}/p/{}", e.s_konu, e.ben)))
            }
        };
        drop(st);
        let (Some(s), Some(konu)) = (self.sinyal.lock().unwrap().clone(), konu) else { return };
        for v in &veriler {
            s.yayinla_yol(yol, &konu, v);
        }
    }

    /// Mesajın eki: bizde varsa hemen verilir, yoksa üyelerden istenir.
    fn sohbet_ek(&self, ekip: &str, ek: Ek, yazan: &str) {
        let f = self.st.lock().unwrap().ekler.clone();
        if let Some(veri) = f.and_then(|f| f(ekip, &ek.ozet)) {
            return (self.olay)(Olay::SohbetEk { ekip: ekip.into(), ozet: ek.ozet, veri });
        }
        let mut st = self.st.lock().unwrap();
        let Some(e) = st.ekip(ekip) else { return };
        match e.sohbet.inen.iter_mut().find(|i| i.x.ek.ozet == ek.ozet) {
            Some(i) => i.denenen.clear(),
            None => e.sohbet.inen.push(InenEk { x: Inen::new(ek), yazan: yazan.into(), kime: None, denenen: vec![] }),
        }
        drop(st);
        self.uyandir();
    }
}

impl Durum {
    fn ekip(&mut self, id: &str) -> Option<&mut Ekip> {
        self.ekipler.iter_mut().find(|e| e.id == id)
    }
}

/// Yazılan mesaj: gösterilecek ve saklanacak satırı
pub struct Yazilan {
    pub ekip_ad: String,
    pub satir: Satir,
}

impl Ekipler {
    /// Eklerin (sesli mesaj, çıkartma) içeriğini veren işlev: (ekip, özet)
    pub fn ekler_ayarla(&self, f: SohbetEkFn) {
        self.ic.st.lock().unwrap().ekler = Some(f);
    }

    /// Geçmişte saklanan mesajları yükler: eksik kalan üyelere bunlar da verilir. Bağlanmadan önce çağrılır.
    pub fn sohbet_yukle(&self, id: &str, paketler: &[String]) {
        let mut st = self.ic.st.lock().unwrap();
        let Some(e) = st.ekip(id) else { return };
        for ham in paketler.iter().filter_map(|p| kasa_unhex(p)) {
            let (Some(pk), Some(Ok(g))) = (ham.get(..32), ham.get(96..).map(serde_json::from_slice::<Govde>)) else { continue };
            let kim = kimlik_of(pk.try_into().unwrap());
            let son = e.k.sohbet.son.entry(kim.clone()).or_default();
            *son = g.z.max(*son);
            if kim == e.ben {
                e.k.sohbet.onceki = g.z.max(e.k.sohbet.onceki);
            }
            e.sohbet.ekle(&kim, &g, Arc::new(ham));
        }
        // İlk saklanandan öncesi aranmaz; saklananların arasındaki eksikler aranır.
        for (kim, m) in &e.sohbet.gunluk {
            if let Some(ilk) = m.keys().next() {
                e.sohbet.alt.insert(kim.clone(), ilk - 1);
            }
        }
        e.bosluklari_bul();
    }

    /// Ekibin sohbetine yazar. Bağlı değilsek bağlanınca gider.
    pub fn sohbet_yaz(&self, id: &str, i: Icerik) -> Result<Yazilan, String> {
        let (ekip_ad, ben, g, ham) = self.sohbete(id, i, None)?;
        let satir = g.i.satir(Satir { paket: Some(hex(&ham)), ..Satir::yeni(&ben, &g.ad, true, g.z) });
        Ok(Yazilan { ekip_ad, satir })
    }

    /// Sohbetteki bir mesaja emoji bırakır (boşsa geri alır). `kimden`, `zaman`: mesajın yazanı ve zamanı. Ekibin adını
    /// ve tepkiyi verir.
    pub fn sohbet_tepki(&self, id: &str, kimden: &str, zaman: u64, e: &str) -> Result<(String, Tepki), String> {
        if !crate::chat::tepki_gecerli(e) {
            return Err("Tepki yalnızca bir emoji olabilir.".into());
        }
        let t = TepkiGovde { k: kimden.into(), m: zaman, e: e.into() };
        let (ekip_ad, ben, g, _) = self.sohbete(id, Icerik::default(), Some(t))?;
        Ok((ekip_ad, Tepki { kimden: kimden.into(), zaman, kim: ben, ad: g.ad, benim: true, e: e.into(), an: g.z }))
    }

    fn sohbete(&self, id: &str, i: Icerik, tepki: Option<TepkiGovde>) -> Result<(String, String, Govde, Arc<Vec<u8>>), String> {
        let sonuc = {
            let mut st = self.ic.st.lock().unwrap();
            let ad = st.ben.ad.clone();
            let e = st.ekip(id).ok_or("Ekip bulunamadı")?;
            let (g, ham) = e.sohbete_yaz(&ad, i, tepki);
            (e.k.ad.clone(), e.ben.clone(), g, ham)
        };
        (self.ic.olay)(Olay::Kaydet);
        self.ic.uyandir();
        Ok(sonuc)
    }

    /// Görüşmede doğrudan gelen kopya (bkz. `Chat::ekip_metni`). Bu ekibin mesajıysa doğru döner.
    pub fn sohbet_paket(&self, id: &str, paket: &str) -> bool {
        let Some(ham) = kasa_unhex(paket).filter(|h| h.len() > 96 && h.len() <= VERI_EN_COK) else { return false };
        let (mut olaylar, mut ekler) = (Vec::new(), Vec::new());
        {
            let mut st = self.ic.st.lock().unwrap();
            let Some(e) = st.ekip(id) else { return false };
            let kim = kimlik_of(ham[..32].try_into().unwrap());
            if !e.sohbet_isle(&ham, true, &mut olaylar, &mut ekler) {
                // Sunuculardan daha önce gelmiş olabilir
                return serde_json::from_slice::<Govde>(&ham[96..]).is_ok_and(|g| e.sohbet.var(&kim, g.z));
            }
            e.sohbet.temas.insert(kim, An::simdi());
            e.bosluklari_bul();
            olaylar.push(Olay::Kaydet);
        }
        olaylar.into_iter().for_each(|o| (self.ic.olay)(o));
        ekler.into_iter().for_each(|(ek, yazan)| self.ic.sohbet_ek(id, ek, &yazan));
        self.ic.uyandir();
        true
    }

    /// İnmemiş bir eki yeniden ister.
    pub fn sohbet_ek_iste(&self, id: &str, paket: &str) {
        let Some(ham) = kasa_unhex(paket).filter(|h| h.len() > 96) else { return };
        let Some(ek) = serde_json::from_slice::<Govde>(&ham[96..]).ok().and_then(|g| g.i.ek).filter(Ek::gecerli) else { return };
        self.ic.sohbet_ek(id, ek, &kimlik_of(ham[..32].try_into().unwrap()));
    }

    fn sohbet_degis(&self, id: &str, f: impl FnOnce(&mut SohbetKayit) -> bool) {
        let degisti = self.ic.st.lock().unwrap().ekip(id).is_some_and(|e| f(&mut e.k.sohbet));
        if degisti {
            (self.ic.olay)(Olay::Kaydet);
            self.ic.uyandir();
        }
    }

    pub fn sohbet_okundu(&self, id: &str) {
        self.sohbet_degis(id, |s| std::mem::take(&mut s.okunmamis) > 0);
    }

    /// Yeni mesajda ses ve bildirim olmasın
    pub fn sohbet_sessiz(&self, id: &str, sessiz: bool) {
        self.sohbet_degis(id, |s| std::mem::replace(&mut s.sessiz, sessiz) != sessiz);
    }

    /// `kadar` anına (ms) dek yazılanlar bu cihazdan silindi: başkalarından geri gelmez.
    pub fn sohbet_sil(&self, id: &str, kadar: u64) {
        let mut st = self.ic.st.lock().unwrap();
        let Some(e) = st.ekip(id) else { return };
        e.k.sohbet.taban = e.k.sohbet.taban.max(kadar);
        let s = &mut e.sohbet;
        for m in s.gunluk.values_mut() {
            *m = m.split_off(&(kadar + 1));
        }
        s.boy = s.gunluk.values().flat_map(BTreeMap::values).map(|k| k.ham.len()).sum();
        s.bosluk.clear();
        if s.gunluk.values().all(BTreeMap::is_empty) {
            s.inen.clear();
            e.k.sohbet.okunmamis = 0;
        }
        drop(st);
        (self.ic.olay)(Olay::Kaydet);
        self.ic.uyandir();
    }
}

/// Sohbet eklerinin içeriği: (ekip, özet)
pub type SohbetEkFn = Arc<dyn Fn(&str, &str) -> Option<Arc<Vec<u8>>> + Send + Sync>;

fn kasa_unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Ozel;
    use crate::parca::EkFn;

    type Olaylar = Arc<Mutex<Vec<Olay>>>;

    /// Yerel sunuculara bağlanan üye ve aldığı olaylar
    struct Uye2 {
        e: Ekipler,
        o: Olaylar,
        ekler: Arc<Mutex<HashMap<String, Arc<Vec<u8>>>>>,
    }

    impl Uye2 {
        fn ac(ad: &str, k: Vec<Kayit>, gecmis: &[String]) -> Uye2 {
            crate::signal::sahte::baslat();
            let (o, ekler): (Olaylar, Arc<Mutex<HashMap<String, Arc<Vec<u8>>>>>) = Default::default();
            let (o2, e2) = (o.clone(), ekler.clone());
            let id = k.first().and_then(|k| Ekip::yeni(k.clone())).map(|e| e.id);
            let e = Ekipler::new(k, Arc::new(move |x| o2.lock().unwrap().push(x)));
            let f: EkFn = Arc::new(move |z| e2.lock().unwrap().get(z).cloned());
            e.ekler_ayarla(Arc::new(move |_, z| f(z)));
            if let Some(id) = id {
                e.sohbet_yukle(&id, gecmis);
            }
            e.ben(ad, false);
            e.baglan();
            Uye2 { e, o, ekler }
        }
        /// Gösterilen mesajlar: (yazan, içerik, yeni mi)
        fn yazilar(&self) -> Vec<(String, String, bool)> {
            let o = self.o.lock().unwrap();
            o.iter()
                .filter_map(|o| match o {
                    Olay::Sohbet { satir: s, yeni, .. } => Some((s.ad.clone(), s.metin.clone().or(s.dosya.as_ref().map(|d| d.ad.clone())).unwrap(), *yeni)),
                    _ => None,
                })
                .collect()
        }
        /// Gelen mesajların saklanacak halleri, yazıldıkları sırayla (sunucular sırayı bozabilir)
        fn paketler(&self) -> Vec<String> {
            let mut v: Vec<_> = self.o.lock().unwrap().iter().filter_map(|o| if let Olay::Sohbet { satir, .. } = o { Some((satir.zaman, satir.paket.clone()?)) } else { None }).collect();
            v.sort();
            v.into_iter().map(|p| p.1).collect()
        }
        fn yaz(&self, id: &str, m: &str) -> Yazilan {
            self.e.sohbet_yaz(id, Icerik::yazi(m).unwrap()).unwrap()
        }
        fn bagli(&self) -> bool {
            self.e.bagli() == 3
        }
    }

    fn bekle(ne: &str, f: impl Fn() -> bool) {
        crate::signal::sahte::bekle(ne, 20, f)
    }

    fn y(ad: &str, m: &str, yeni: bool) -> (String, String, bool) {
        (ad.into(), m.into(), yeni)
    }

    /// Bozuk ve boş veriler çökertmez.
    #[test]
    fn bozuk_veriler() {
        let a = Ekipler::new(vec![], Arc::new(|_| {}));
        let id = a.kur("Gece").unwrap();
        let mut b = Ekip::yeni(a.kayitlar().remove(0)).unwrap();
        let ben = b.ben.clone();
        for v in [&b""[..], &[1], &[1, 0], &[1, 0, 9, 7], &[2], &[2; 40], &[3], &[0; 96], &[9; 130], b"{}", br#"{"t":"mesaj","kim":"x","ilk":18446744073709551615,"son":0}"#] {
            for dal in DALLAR {
                a.ic.sohbet_gelen(&id, dal, &ben, &b.s_muhurle(v));
            }
        }
        assert!(a.ic.st.lock().is_ok());
    }

    /// Görüşme yok. İki üye yazışır; o sırada kapalı olan üçüncüsü açılınca yazılanları alır; tepkiler ulaşır.
    #[test]
    fn herkes_yazisir() {
        let (a, b) = (Uye2::ac("Ayla", vec![], &[]), Uye2::ac("Barış", vec![], &[]));
        let id = a.e.kur("Gece").unwrap();
        let kod = a.e.kod(&id).unwrap();
        bekle("A bağlandı", || a.bagli());
        b.e.katil(&kod).unwrap();
        let c = Uye2::ac("Cem", vec![], &[]);
        c.e.katil(&kod).unwrap();
        bekle("tanıştılar", || [&a, &b, &c].iter().all(|x| x.e.liste()[0].uyeler.iter().filter(|u| u.hal == Hal::Acik).count() == 3));
        assert!(a.e.liste()[0].uyeler.iter().all(|u| !u.eski));

        let m = a.yaz(&id, " selam ");
        assert_eq!((m.ekip_ad.as_str(), m.satir.metin.as_deref(), m.satir.benim), ("Gece", Some("selam"), true));
        bekle("herkes aldı", || b.yazilar() == [y("Ayla", "selam", true)] && c.yazilar() == [y("Ayla", "selam", true)]);
        assert_eq!((b.e.liste()[0].okunmamis, a.e.liste()[0].okunmamis), (1, 0));
        b.e.sohbet_okundu(&id);
        assert_eq!(b.e.liste()[0].okunmamis, 0);
        b.e.sohbet_sessiz(&id, true);

        // Cem kapanır; bu sırada yazılanlar, silinen ve bırakılan tepkiler
        let k = c.e.kayitlar();
        c.e.stop();
        assert_eq!(k[0].sohbet.okunmamis, 1);
        b.yaz(&id, "buradayım");
        a.e.sohbet_yaz(&id, Icerik::cikartma("selam", "👋").unwrap()).unwrap();
        b.e.sohbet_tepki(&id, &m.satir.kimden, m.satir.zaman, "👍").unwrap();
        bekle("A tepkiyi aldı", || a.o.lock().unwrap().iter().any(|o| matches!(o, Olay::SohbetTepki { tepki: t, .. } if t.e == "👍" && t.zaman == m.satir.zaman && t.ad == "Barış" && !t.benim)));
        assert!(a.e.sohbet_tepki(&id, "x", 1, "uzun yazı").is_err());
        bekle("B, sessizde", || b.yazilar().last() == Some(&y("Ayla", "👋", false)));
        assert_eq!(b.e.liste()[0].okunmamis, 1);
        thread::sleep(LISTE_BEKLE + Duration::from_millis(500));

        // Okumadan kapattığı da geri gelir (geçmişi kapalı) ama yeniden "yeni" sayılmaz
        let c = Uye2::ac("Cem", k, &[]);
        bekle("Cem hepsini aldı", || c.yazilar().len() == 3);
        let mut g = c.yazilar();
        g.sort();
        assert_eq!(g, [y("Ayla", "selam", false), y("Ayla", "👋", true), y("Barış", "buradayım", true)]);
        bekle("Cem tepkiyi aldı", || c.o.lock().unwrap().iter().any(|o| matches!(o, Olay::SohbetTepki { .. })));
        assert_eq!(c.e.liste()[0].okunmamis, 3);
        c.e.sohbet_okundu(&id);

        // Yeniden açılınca okunmuş olanlar geri gelmez; silinenler de
        let k = c.e.kayitlar();
        c.e.stop();
        let c = Uye2::ac("Cem", k, &[]);
        bekle("Cem döndü", || c.bagli() && c.e.liste()[0].uyeler.iter().filter(|u| u.hal == Hal::Acik).count() == 3);
        a.yaz(&id, "son");
        bekle("yalnızca yenisi", || !c.yazilar().is_empty());
        thread::sleep(Duration::from_millis(500));
        assert_eq!(c.yazilar(), [y("Ayla", "son", true)]);

        // Ayrılanın listesi sunuculardan silinir, sonraki mesajları alınmaz
        b.e.ayril(&id);
        bekle("ayrıldı", || a.e.liste()[0].uyeler.len() == 2);
        for x in [&a, &b, &c] {
            x.e.stop();
        }
    }

    /// Kaybolan mesaj, zincirdeki boşluktan anlaşılır ve yazan çevrimdışı olsa bile başka bir üyeden alınır. Geçmişten
    /// yüklenen mesajlar da verilir.
    #[test]
    fn eksik_mesaj_istenir() {
        let (a, b) = (Uye2::ac("Ayla", vec![], &[]), Uye2::ac("Barış", vec![], &[]));
        let id = a.e.kur("Zincir").unwrap();
        bekle("A bağlandı", || a.bagli());
        b.e.katil(&a.e.kod(&id).unwrap()).unwrap();
        for i in 0..5 {
            a.yaz(&id, &format!("m{i}"));
        }
        bekle("B aldı", || b.yazilar().len() == 5);
        let paketler = b.paketler();
        assert_eq!(paketler.len(), 5);
        thread::sleep(LISTE_BEKLE + Duration::from_millis(500));
        a.yaz(&id, "m5");
        bekle("B yine aldı", || b.yazilar().len() == 6);
        let mut k = b.e.kayitlar();
        b.e.stop();

        // B'nin geçmişinde yalnızca m0 ve m3 var: ötekiler A'dan istenir
        k[0].sohbet.okunmamis = 0;
        let b = Uye2::ac("Barış", k, &[paketler[0].clone(), paketler[3].clone()]);
        bekle("eksikler tamamlandı", || b.yazilar().len() == 4);
        let mut g = b.yazilar();
        g.sort();
        assert_eq!(g, [y("Ayla", "m1", false), y("Ayla", "m2", false), y("Ayla", "m4", false), y("Ayla", "m5", false)]);
        assert!(b.e.ic.st.lock().unwrap().ekipler[0].sohbet.bosluk.is_empty());

        // Yeni katılan yalnızca kalıcı listeyi alır, eskiler ona "yeni" sayılmaz
        let c = Uye2::ac("Cem", vec![], &[]);
        c.e.katil(&b.e.kod(&id).unwrap()).unwrap();
        bekle("Cem listeyi aldı", || c.yazilar().len() >= 5);
        assert!(c.yazilar().iter().all(|x| !x.2) && c.e.liste()[0].okunmamis == 0);

        // Yazan (A) kapandı. Cem'e ulaşmayan mesajı, Barış verir.
        let ulasmayan = a.yaz(&id, "kayıp");
        bekle("ikisi de aldı", || b.yazilar().iter().any(|x| x.1 == "kayıp") && c.yazilar().iter().any(|x| x.1 == "kayıp"));
        let son = a.yaz(&id, "ardından");
        bekle("ikisi de aldı", || c.yazilar().iter().any(|x| x.1 == "ardından") && b.yazilar().iter().any(|x| x.1 == "ardından"));
        a.e.stop();
        let kim = son.satir.kimden.clone();
        {
            let mut st = c.e.ic.st.lock().unwrap();
            st.ekipler[0].sohbet.gunluk.get_mut(&kim).unwrap().remove(&ulasmayan.satir.zaman);
            st.ekipler[0].bosluklari_bul();
            assert_eq!(st.ekipler[0].sohbet.bosluk.len(), 1);
        }
        c.o.lock().unwrap().clear();
        c.e.ic.uyandir();
        bekle("Barış'tan geldi", || c.yazilar().iter().any(|x| x.1 == "kayıp"));
        for x in [&b, &c] {
            x.e.stop();
        }
    }

    /// Sesli mesaj ve çıkartma: içerik üyelerden istenir; yazan kapansa da alan başka bir üye verir.
    #[test]
    fn ekler_uyelerden_gelir() {
        let (a, b) = (Uye2::ac("Ayla", vec![], &[]), Uye2::ac("Barış", vec![], &[]));
        let id = a.e.kur("Ekler").unwrap();
        bekle("A bağlandı", || a.bagli());
        b.e.katil(&a.e.kod(&id).unwrap()).unwrap();
        let veri: Arc<Vec<u8>> = Arc::new((0..200_000u32).map(|i| (i * 31 / 7) as u8).collect());
        let ek = Ek::yeni(&veri, "audio/ogg", Ozel::Ses { sure: 9000, dalga: "0".repeat(48) }).unwrap();
        a.ekler.lock().unwrap().insert(ek.ozet.clone(), veri.clone());
        let t = An::simdi();
        let m = a.e.sohbet_yaz(&id, Icerik::ek(ek.clone())).unwrap();
        assert_eq!(m.satir.dosya.as_ref().unwrap().ad, "voice-message.ogg");
        let geldi = |x: &Uye2| x.o.lock().unwrap().iter().any(|o| matches!(o, Olay::SohbetEk { ozet, veri: v, .. } if *ozet == ek.ozet && **v == **veri));
        bekle("B içeriği aldı", || geldi(&b));
        println!("200 KB: {:?}", t.gecen());
        b.ekler.lock().unwrap().insert(ek.ozet.clone(), veri.clone());
        thread::sleep(LISTE_BEKLE + Duration::from_millis(500));

        a.e.stop();
        let c = Uye2::ac("Cem", vec![], &[]);
        c.e.katil(&b.e.kod(&id).unwrap()).unwrap();
        bekle("C içeriği B'den aldı", || geldi(&c));
        // Yanıtları dinlemeyi bir süre sonra bırakır
        let konu = format!("{}/p/{}", b.e.ic.st.lock().unwrap().ekipler[0].s_konu, "0".repeat(32));
        let dinleyen = || crate::signal::sahte::baslat().iter().map(|s| s.dinleyen(&konu)).sum::<usize>();
        assert!(dinleyen() > 0);
        bekle("bıraktı", || dinleyen() == 0);
        for x in [&b, &c] {
            x.e.stop();
        }
    }

    /// Başkasının adına yazılamaz; silinen geri gelmez; yeni sürümden gelen tanınmayan içerik boş görünür.
    #[test]
    fn denetimler() {
        let anahtar = random_bytes::<32>();
        let kayit = |ad: &str| Kayit { ad: ad.into(), anahtar: hex(&anahtar), kimlik: hex(&random_bytes::<32>()), uyeler: vec![], ayrilan: vec![], cevapsiz: vec![], sohbet: Default::default() };
        let (mut a, mut b) = (Ekip::yeni(kayit("E")).unwrap(), Ekip::yeni(kayit("E")).unwrap());
        let al = |b: &mut Ekip, ham: &[u8], canli: bool| {
            let mut o = vec![];
            b.sohbet_isle(ham, canli, &mut o, &mut vec![]).then_some(o)
        };
        let (_, ham) = a.sohbete_yaz("Ayla", Icerik::yazi("selam").unwrap(), None);
        let mut sahte = ham.to_vec();
        sahte[..32].copy_from_slice(&b.imza.verifying_key().to_bytes());
        assert!(al(&mut b, &sahte, true).is_none(), "başkasının anahtarı");
        let mut sahte = ham.to_vec();
        *sahte.last_mut().unwrap() = b' ';
        assert!(al(&mut b, &sahte, true).is_none(), "değiştirilmiş");
        assert!(al(&mut b, &ham[..90], true).is_none());
        assert!(al(&mut b, &ham, true).is_some());
        assert!(al(&mut b, &ham, true).is_none(), "ikinci kopya");

        // Tanınmayan içerik ve tepki
        let imzala = |e: &Ekip, govde: &str| {
            let imza = e.imza.sign(&imzalanan(&e.s_konu, "c", govde.as_bytes())).to_bytes();
            [&e.imza.verifying_key().to_bytes()[..], &imza, govde.as_bytes()].concat()
        };
        let z = unix_ms() + 10;
        let o = al(&mut b, &imzala(&a, &format!(r#"{{"z":{z},"o":0,"ad":"Ayla","anket":{{"soru":"?"}}}}"#)), true).unwrap();
        assert!(matches!(&o[0], Olay::Sohbet { satir: s, yeni: true, .. } if s.metin.as_deref() == Some("") && s.dosya.is_none()));
        let o = al(&mut b, &imzala(&a, &format!(r#"{{"z":{},"o":0,"ad":"Ayla","tepki":{{"k":"x","m":1,"e":"<b>"}}}}"#, z + 1)), true).unwrap();
        assert!(o.is_empty());
        // Saati ileride olan: bize geldiği zamanla
        let o = al(&mut b, &imzala(&a, &format!(r#"{{"z":{},"o":0,"ad":"Ayla","metin":"ileri"}}"#, z + 3_600_000)), true).unwrap();
        assert!(matches!(&o[0], Olay::Sohbet { satir: s, .. } if s.geldi.is_some_and(|g| g < z + 60_000)));
        assert!(al(&mut b, &imzala(&a, &format!(r#"{{"z":{},"o":0,"ad":"Ayla","metin":"çok ileri"}}"#, z + 2 * 86_400_000)), true).is_none());

        // Listeye sığan kadarı girer, sırası yeniden eskiye
        for i in 0..40 {
            a.sohbete_yaz("Ayla", Icerik::yazi(&format!("{i} {}", "x".repeat(300))).unwrap(), None);
        }
        let l = a.sohbet_listesi().unwrap();
        assert!(l.kalici && l.veri.len() > 6000 && l.veri.len() < LISTE_BOY + 64, "{}", l.veri.len());
        let p = b.s_crypto.open(&l.veri).unwrap();
        let v = parcala(&p[32..]);
        assert!(v.len() > 10 && v[0].windows(3).any(|w| w == b"39 "));
        // En yeni mesaj en uzun yazı da olsa tek başına girer, istenince de verilir
        let (_, ham) = a.sohbete_yaz(&"👻".repeat(40), Icerik::yazi(&"👻".repeat(3000)).unwrap(), None);
        assert!(ham.len() > LISTE_BOY);
        let l = a.sohbet_listesi().unwrap();
        let p = b.s_crypto.open(&l.veri).unwrap();
        assert!(l.veri.len() < VERI_EN_COK && parcala(&p[32..]) == [&ham[32..]]);
        let ben = a.ben.clone();
        assert!(a.mesajlari_ver(&ben, 0, u64::MAX).is_some_and(|v| v.len() > LISTE_BOY));

        // Günlük sınırlı: en eskiler çıkar, sonra aranmaz
        for i in 0..GUNLUK_EN_COK {
            a.sohbete_yaz("Ayla", Icerik::yazi(&i.to_string()).unwrap(), None);
        }
        assert_eq!(a.sohbet.gunluk[&a.ben].len(), GUNLUK_EN_COK);
        a.bosluklari_bul();
        assert!(a.sohbet.bosluk.is_empty());
        assert_eq!(a.sohbet.boy, a.sohbet.gunluk.values().flat_map(BTreeMap::values).map(|k| k.ham.len()).sum::<usize>());

        // Eski sürümün kaydı
        let k: Kayit = serde_json::from_str(r#"{"ad":"E","anahtar":"","kimlik":"","uyeler":[]}"#).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(k.sohbet.ozet(), (0, false));
    }

    /// Silinen sohbet, başka üyelerden geri gelmez; sonra yazılanlar gelir.
    #[test]
    fn silinen_geri_gelmez() {
        let (a, b) = (Uye2::ac("Ayla", vec![], &[]), Uye2::ac("Barış", vec![], &[]));
        let id = a.e.kur("Silinen").unwrap();
        bekle("A bağlandı", || a.bagli());
        b.e.katil(&a.e.kod(&id).unwrap()).unwrap();
        a.yaz(&id, "bir");
        a.yaz(&id, "iki");
        bekle("B aldı", || b.yazilar().len() == 2);
        thread::sleep(LISTE_BEKLE + Duration::from_millis(300));
        b.e.sohbet_sil(&id, unix_ms());
        assert_eq!(b.e.liste()[0].okunmamis, 0);
        let k = b.e.kayitlar();
        b.e.stop();
        let b = Uye2::ac("Barış", k, &[]);
        bekle("B döndü", || b.bagli());
        a.yaz(&id, "üç");
        bekle("yalnızca sonraki", || !b.yazilar().is_empty());
        thread::sleep(Duration::from_millis(500));
        assert_eq!(b.yazilar(), [y("Ayla", "üç", true)]);
        // Görüşmedeki kopya: sunuculardan geldiyse yeniden gösterilmez, bu ekibin değilse reddedilir
        let m = a.yaz(&id, "dört");
        bekle("B aldı", || b.yazilar().len() == 2);
        assert!(b.e.sohbet_paket(&id, m.satir.paket.as_ref().unwrap()));
        assert_eq!(b.yazilar().len(), 2);
        assert!(!b.e.sohbet_paket(&id, "00ff") && !b.e.sohbet_paket("yok", m.satir.paket.as_ref().unwrap()));
        for x in [&a, &b] {
            x.e.stop();
        }
    }
}
