//! Yazışmalar, uygulama tarafı: doğrudan mesajlar ve ekip sohbeti (görüşme gerekmez). Sesli mesaj, çıkartma ve tepkiler
//! görüşmenin sohbetine de buradan gider. Gönderme, giden kutusu ve şifreleme `mokoko::hat` ile `mokoko::ekip`'tedir.
//!
//! Yazışma, o kişiyle ya da ekiple yapılan görüşmelerin sohbetiyle aynı konuşmada saklanır (sohbet geçmişi, tür "hat"
//! ya da "ekip"). Sohbet geçmişi ya da o türün kaydı kapalıysa mesajlar yalnızca GOS açık kaldıkça bellekte durur.

use crate::{blocking, chat_of, ekip, gonderilen, ham_veri, muzik, parse_id, veri, AppState, Ayarlar};
use mokoko::chat::{Chat, Ozel, Tepki};
use mokoko::engine::{Config, Engine, Security, Session};
use mokoko::gecmis::{Konusma, Satir};
use mokoko::parca::{Ek, Icerik};
use mokoko::{cikartma, sesli};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tauri::ipc::{Request, Response};
use tauri::{AppHandle, Emitter, Manager};

/// Kaydedilmeyen mesajlar: (tür, kişinin ya da ekibin kimliği) → mesajlar
static BELLEK: Mutex<BTreeMap<(String, String), Vec<Satir>>> = Mutex::new(BTreeMap::new());
/// Bellekte yazışma başına en çok bu kadar mesaj
const BELLEK_EN_COK: usize = 500;
/// Bir seferde en çok bu kadar mesaj gösterilir
const SAYFA: usize = 150;
/// Son kullanılan sesli mesaj ve çıkartmaların içeriği: (dosya kimliği, içerik)
static ONBELLEK: Mutex<VecDeque<(String, Arc<Vec<u8>>)>> = Mutex::new(VecDeque::new());
const ONBELLEK_BOY: usize = if cfg!(target_os = "android") { 16 << 20 } else { 48 << 20 };
/// Ekranda açık olan yazışma: ona gelen mesajın sesi çalmaz, okunmuş sayılır
static GORUNEN: Mutex<Option<Hedef>> = Mutex::new(None);

/// Nereye yazılıyor ya da içerik nereden isteniyor
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Hedef {
    /// "gorusme" (süren görüşmenin sohbeti) | "hat" | "ekip"; içerik isterken "gecmis", "cikartma" ve "taslak" da
    pub tur: String,
    /// Kişinin GOS kimliği, ekibin kimliği ya da geçmişteki kopyanın adı
    #[serde(default)]
    pub kim: String,
}

impl Hedef {
    fn yeni(tur: &str, kim: &str) -> Hedef {
        Hedef { tur: tur.into(), kim: kim.into() }
    }
    /// Saklanan bir yazışmaysa (tür, kimlik); kişinin kimliği tek biçime getirilir
    fn yazisma(&self) -> Result<(&str, String), String> {
        match self.tur.as_str() {
            "hat" => mokoko::hat::no_oku(&self.kim).map(|n| ("hat", mokoko::hat::no_yaz(&n))).ok_or_else(|| "Bu bir GOS kimliği değil.".into()),
            "ekip" => Ok(("ekip", self.kim.clone())),
            _ => Err("Görüşme yok".into()),
        }
    }
}

/// Arayüzde gösterilen mesaj
#[derive(Serialize, Clone)]
pub struct Goster {
    #[serde(flatten)]
    s: Satir,
    /// Ekip sohbetinden; değilse bir görüşmenin sohbetinden
    ekip: bool,
}

impl From<Satir> for Goster {
    fn from(mut s: Satir) -> Goster {
        let ekip = s.paket.take().is_some();
        Goster { s, ekip }
    }
}

/// Arayüze haber: açık yazışmada ne değişti
#[derive(Serialize, Clone, Default)]
struct Haber<'a> {
    tur: &'a str,
    kim: &'a str,
    satir: Option<Goster>,
    tepki: Option<Tepki>,
    /// İçeriği gelen sesli mesaj ya da çıkartma
    ek: Option<String>,
}

fn haber(app: Option<&AppHandle>, h: Haber) {
    // Gizliyken gerek yok: gösterilince açık yazışmayı yeniden okur
    if let Some(a) = app.filter(|a| ekip::ana_gorunur(a)) {
        let _ = a.emit_to("main", "yazisma", h);
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

// ── Saklama ──────────────────────────────────────────────────────────────────

fn konusma(tur: &str, kim: &str, ad: &str) -> (String, Konusma) {
    (veri::gecmis().kimlik(tur, kim), Konusma { tur: tur.into(), ad: ad.into() })
}

/// Mesajı saklar: geçmiş açıksa diske (şifreli), değilse belleğe.
fn sakla(tur: &str, kim: &str, ad: &str, s: Satir) {
    if veri::gecmis_ayar_al().kaydet(tur) {
        let (id, k) = konusma(tur, kim, ad);
        if let Err(e) = veri::gecmis().mesaj(&id, &k, s) {
            eprintln!("Mesaj saklanamadı: {e}");
        }
    } else {
        let mut b = BELLEK.lock().unwrap();
        let v = b.entry((tur.into(), kim.into())).or_default();
        v.push(s);
        let fazla = v.len().saturating_sub(BELLEK_EN_COK);
        v.drain(..fazla);
    }
}

/// Sesli mesajın ya da çıkartmanın içeriğini mesajıyla birlikte saklar.
fn ek_sakla(tur: &str, kim: &str, ad: &str, ozet: &str, v: &Arc<Vec<u8>>) {
    onbellege(&ozet[..16], v);
    if veri::gecmis_ayar_al().kaydet(tur) {
        let (id, k) = konusma(tur, kim, ad);
        if let Err(e) = veri::gecmis().icerik(&id, &k, &ozet[..16], &mut &v[..]) {
            eprintln!("Mesajın içeriği saklanamadı: {e}");
        }
    }
}

fn tepki_sakla(tur: &str, kim: &str, ad: &str, t: &Tepki) {
    if let Some(m) = BELLEK.lock().unwrap().get_mut(&(tur.to_string(), kim.to_string())).and_then(|v| v.iter_mut().find(|m| m.kimden == t.kimden && m.zaman == t.zaman)) {
        return t.uygula(&mut m.tepkiler);
    }
    if veri::gecmis_ayar_al().kaydet(tur) {
        let (id, k) = konusma(tur, kim, ad);
        if let Err(e) = veri::gecmis().tepki(&id, &k, t) {
            eprintln!("Tepki saklanamadı: {e}");
        }
    }
}

/// Yazışmanın bütün mesajları, eskiden yeniye
fn satirlar(tur: &str, kim: &str) -> Vec<Satir> {
    satirlar_fotolu(tur, kim).0
}

/// `satirlar` gibi; görüşmelerde yazanların saklanan fotoğraflarıyla birlikte (kimden → kopyası)
fn satirlar_fotolu(tur: &str, kim: &str) -> (Vec<Satir>, HashMap<String, String>) {
    let (mut m, fotolar) = veri::gecmis().oku_fotolu(&veri::gecmis().kimlik(tur, kim)).map(|(_, m, f)| (m, f)).unwrap_or_default();
    if let Some(b) = BELLEK.lock().unwrap().get(&(tur.to_string(), kim.to_string())) {
        let sirala = tur == "ekip" || !m.is_empty();
        m.extend(b.iter().cloned());
        if sirala {
            m.sort_by_key(Satir::sira);
        }
    }
    (m, fotolar)
}

fn onbellege(id: &str, v: &Arc<Vec<u8>>) {
    let mut o = ONBELLEK.lock().unwrap();
    o.retain(|x| x.0 != id);
    o.push_front((id.into(), v.clone()));
    let mut boy = 0;
    o.retain(|x| {
        boy += x.1.len();
        boy <= ONBELLEK_BOY
    });
}

fn onbellekten(id: &str) -> Option<Arc<Vec<u8>>> {
    let mut o = ONBELLEK.lock().unwrap();
    let i = o.iter().position(|x| x.0 == id)?;
    let x = o.remove(i)?;
    let v = x.1.clone();
    o.push_front(x);
    Some(v)
}

/// Bu cihazdaki içerik: bellekte, saklananlarda ya da yazışmanın geçmişinde
fn ek_bul(id: &str, yazisma: Option<(&str, &str)>) -> Option<Arc<Vec<u8>>> {
    if let Some(v) = onbellekten(id) {
        return Some(v);
    }
    let v = veri::sakli_oku(id).or_else(|| {
        let (tur, kim) = yazisma?;
        let kopya = satirlar(tur, kim).into_iter().filter(|s| s.dosya.as_ref().is_some_and(|d| d.id == id)).find_map(|s| s.kopya)?;
        let mut b = Vec::new();
        veri::gecmis().dosya_oku(&kopya, &mut b).ok().map(|_| b)
    })?;
    let v = Arc::new(v);
    onbellege(id, &v);
    Some(v)
}

/// Karşı tarafların isteyeceği içerikler
pub fn baglan(ekipler: &mokoko::ekip::Ekipler, hat: &mokoko::hat::Hat) {
    let bul = |ozet: &str, y: Option<(&str, &str)>| ozet.get(..16).and_then(|id| ek_bul(id, y));
    hat.ekler_ayarla(Arc::new(move |ozet| bul(ozet, None)));
    ekipler.ekler_ayarla(Arc::new(move |ekip, ozet| bul(ozet, Some(("ekip", ekip)))));
}

/// Süresi dolan mesajlar bu cihazdan silinir; ekiptekilerden de geri gelmez.
pub fn budandi(ekipler: &mokoko::ekip::Ekipler) {
    if let Some(t) = veri::gecmis_tabani() {
        ekipler.liste().iter().for_each(|e| ekipler.sohbet_sil(&e.id, t));
    }
}

/// Bağlanmadan önce: ekiplerin saklanan sohbeti yüklenir.
pub fn yukle(ekipler: &mokoko::ekip::Ekipler) {
    budandi(ekipler);
    for e in ekipler.liste() {
        let paketler: Vec<String> = veri::gecmis().oku(&veri::gecmis().kimlik("ekip", &e.id)).map(|(_, s)| s).unwrap_or_default().into_iter().filter_map(|s| s.paket).collect();
        ekipler.sohbet_yukle(&e.id, &paketler);
    }
}

// ── Gelenler ─────────────────────────────────────────────────────────────────

/// Gelen doğrudan mesaj
pub fn hat_yazi(app: Option<&AppHandle>, no: &str, ad: &str, i: &Icerik, z: u64, ek: Option<Arc<Vec<u8>>>) -> Satir {
    let s = i.satir(Satir::yeni(no, ad, false, z));
    sakla("hat", no, ad, s.clone());
    if let (Some(e), Some(v)) = (&i.ek, &ek) {
        ek_sakla("hat", no, ad, &e.ozet, v);
    }
    haber(app, Haber { tur: "hat", kim: no, satir: Some(s.clone().into()), ..Default::default() });
    s
}

/// Doğrudan mesajlaşılan kişinin tepkisi. `benim`: mesajı biz yazdık
pub fn hat_tepki(app: Option<&AppHandle>, no: &str, ad: &str, benim: bool, m: u64, e: String, an: u64) {
    if let Some(s) = satirlar("hat", no).into_iter().rfind(|s| s.benim == benim && s.zaman == m) {
        tepkiyi_isle(app, "hat", no, ad, Tepki { kimden: s.kimden, zaman: m, kim: no.into(), ad: ad.into(), benim: false, e, an });
    }
}

fn tepkiyi_isle(app: Option<&AppHandle>, tur: &str, kim: &str, ad: &str, t: Tepki) {
    tepki_sakla(tur, kim, ad, &t);
    haber(app, Haber { tur, kim, tepki: Some(t), ..Default::default() });
}

/// Ekip sohbetine gelen mesaj
pub fn ekip_yazi(app: Option<&AppHandle>, id: &str, ad: &str, s: Satir) {
    sakla("ekip", id, ad, s.clone());
    haber(app, Haber { tur: "ekip", kim: id, satir: Some(s.into()), ..Default::default() });
}

pub fn ekip_tepki(app: Option<&AppHandle>, id: &str, ad: &str, t: Tepki) {
    tepkiyi_isle(app, "ekip", id, ad, t);
}

/// Ekip sohbetindeki bir mesajın içeriği geldi
pub fn ekip_ek(app: Option<&AppHandle>, id: &str, ozet: &str, v: &Arc<Vec<u8>>) {
    ek_sakla("ekip", id, "", ozet, v); // konuşma, mesajıyla birlikte açılmıştı
    haber(app, Haber { tur: "ekip", kim: id, ek: Some(ozet[..16].into()), ..Default::default() });
}

/// Bu yazışma şu an ekranda mı
pub fn gorunuyor(app: &AppHandle, tur: &str, kim: &str) -> bool {
    ekip::ana_gorunur(app) && GORUNEN.lock().unwrap().as_ref() == Some(&Hedef::yeni(tur, kim))
}

/// Ekipten çıkıldı: sohbeti geçmişte (kayıtlıysa) durur, bellekte kalmaz.
pub fn unut(tur: &str, kim: &str) {
    BELLEK.lock().unwrap().remove(&(tur.to_string(), kim.to_string()));
}

/// Geçmişten bir konuşma (`None`: hepsi) silindi: ekip sohbetiyse ekiptekilerden geri gelmesin.
pub fn silindi(app: &AppHandle, id: Option<&str>) {
    let Ok(e) = ekip::ekip_tut(app) else { return };
    for x in e.liste() {
        if id.is_none_or(|i| i == veri::gecmis().kimlik("ekip", &x.id)) {
            e.sohbet_sil(&x.id, unix_ms());
        }
    }
}

// ── Gönderme ─────────────────────────────────────────────────────────────────

/// Bu ekibin görüşmesindeysek onun sohbeti
fn ekip_gorusmesi(app: &AppHandle, id: &str) -> Option<Arc<Chat>> {
    let st = app.state::<AppState>();
    let g = st.inner.lock().unwrap();
    g.chat.clone().filter(|_| g.ekip.as_deref() == Some(id))
}

/// Görüşmenin sohbetine sesli mesaj ya da çıkartma dosyası yollar (geçici kopyası görüşme bitince silinir).
fn gorusmeye(app: &AppHandle, c: &Chat, v: &[u8], mime: &str, ozel: Ozel, ekip: Option<(u64, String)>) -> Result<(), String> {
    let dir = gonderilen(&app.state::<AppState>()).join(mokoko::kasa::hex(&mokoko::keyring::random_bytes::<6>()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let yol = dir.join(ozel.dosya_adi(mime));
    std::fs::write(&yol, v).map_err(|e| e.to_string())?;
    c.send_ozel(&yol, ozel, ekip)
}

/// Yazıyı, çıkartmayı ya da eki gönderir. Ekranda gösterilecek satırı verir (görüşmenin sohbeti kendisi gösterir).
fn gonder(app: &AppHandle, h: &Hedef, i: Icerik, v: Option<Arc<Vec<u8>>>) -> Result<Option<Goster>, String> {
    if h.tur == "gorusme" {
        let c = chat_of(&app.state::<AppState>())?;
        return match (i.ek, v) {
            (Some(e), Some(v)) => gorusmeye(app, &c, &v, &e.mime, e.ozel, None),
            _ => match &i.cikartma {
                Some(ad) => c.send_cikartma(ad, &i.metin),
                None => c.send_text(&i.metin),
            },
        }
        .map(|_| None);
    }
    let (tur, kim) = h.yazisma()?;
    if let (Some(e), Some(v)) = (&i.ek, &v) {
        onbellege(&e.ozet[..16], v); // isteyenlere hemen verilebilsin
    }
    if ekip::ghostta(app) {
        return Err("Ekipler Ghost modunda kullanılamaz.".into());
    }
    let (kim, ad, s) = if tur == "hat" {
        let h = ekip::hat_tut(app)?;
        if let (Some(e), Some(v)) = (&i.ek, &v) {
            veri::sakli_koy(&e.ozet, v, None)?; // GOS kapanıp açılsa da ulaşana dek gönderilir
        }
        let (no, z) = h.yaz(&kim, i.clone())?;
        let ad = h.kisi_adi(&no).unwrap_or_else(|| no.clone());
        let s = i.satir(Satir::yeni("", &h.ben(), true, z));
        (no, ad, s)
    } else {
        let y = ekip::ekip_tut(app)?.sohbet_yaz(&kim, i.clone())?;
        if let Some(c) = ekip_gorusmesi(app, &kim) {
            // Görüşmedekilere doğrudan da gider: ekip sohbetini bilmeyen eski sürümler böyle görür.
            let paket = y.satir.paket.clone().unwrap_or_default();
            match (&i.ek, &v) {
                (Some(e), Some(v)) => gorusmeye(app, &c, v, &e.mime, e.ozel.clone(), Some((y.satir.zaman, paket))).unwrap_or_else(|e| eprintln!("Görüşmeye yollanamadı: {e}")),
                _ => c.ekip_metni(&i.metin, i.cikartma.clone(), y.satir.zaman, paket),
            }
        }
        (kim, y.ekip_ad, y.satir)
    };
    sakla(tur, &kim, &ad, s.clone());
    if let (Some(e), Some(v)) = (&i.ek, &v) {
        ek_sakla(tur, &kim, &ad, &e.ozet, v);
    }
    Ok(Some(s.into()))
}

fn ek_gonder(app: &AppHandle, h: &Hedef, v: Arc<Vec<u8>>, mime: &str, ozel: Ozel) -> Result<Option<Goster>, String> {
    let ek = Ek::yeni(&v, mime, ozel)?;
    gonder(app, h, Icerik::ek(ek), Some(v))
}

/// Giden kutusunda artık beklemeyen eklerin saklanan kopyalarını siler.
pub fn sakli_temizle(hat: &mokoko::hat::Hat) {
    veri::sakli_temizle(&hat.bekleyen_ekler());
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Yazisma {
    mesajlar: Vec<Goster>,
    /// Daha eskileri var
    dahasi: bool,
    /// Ekip görüşmelerinde dosya gönderenlerin saklanan fotoğrafları (kimden → kopyası)
    fotolar: HashMap<String, String>,
}

/// Yazışma, eskiden yeniye. `once`: yalnızca bu mesajdan (yazanı, zamanı) öncekiler
#[tauri::command]
pub async fn yazisma_oku(hedef: Hedef, once: Option<(String, u64)>) -> Result<Yazisma, String> {
    blocking(move || {
        let (tur, kim) = hedef.yazisma()?;
        let (mut m, mut fotolar) = satirlar_fotolu(tur, &kim);
        if let Some((kimden, zaman)) = once {
            let n = m.iter().position(|s| s.kimden == kimden && s.zaman == zaman).unwrap_or(0);
            m.truncate(n);
        }
        let kalan = m.len().saturating_sub(SAYFA);
        let m = m.split_off(kalan);
        fotolar.retain(|kimden, _| m.iter().any(|s| s.kimden == *kimden));
        Ok(Yazisma { mesajlar: m.into_iter().map(Into::into).collect(), dahasi: kalan > 0, fotolar })
    })
    .await
}

#[tauri::command]
pub async fn yazisma_yaz(app: AppHandle, hedef: Hedef, metin: String) -> Result<Option<Goster>, String> {
    blocking(move || {
        if hedef.tur == "gorusme" {
            return chat_of(&app.state::<AppState>())?.send_text(&metin).map(|_| None);
        }
        gonder(&app, &hedef, Icerik::yazi(&metin)?, None)
    })
    .await
}

/// GOS'la gelen çıkartma. `emoji`: çıkartmayı bilmeyen eski sürümde görünecek karşılığı
#[tauri::command]
pub async fn yazisma_cikartma(app: AppHandle, hedef: Hedef, ad: String, emoji: String) -> Result<Option<Goster>, String> {
    blocking(move || gonder(&app, &hedef, Icerik::cikartma(&ad, &emoji)?, None)).await
}

/// Mesaja emoji bırakır (boşsa geri alır). `kimden`, `zaman`: mesajın yazanı ve zamanı; `ekip`: ekip sohbetinin mesajı
#[tauri::command]
pub async fn yazisma_tepki(app: AppHandle, hedef: Hedef, kimden: String, zaman: u64, benim: bool, ekip: bool, e: String) -> Result<(), String> {
    blocking(move || {
        if hedef.tur == "gorusme" {
            return chat_of(&app.state::<AppState>())?.send_tepki(&kimden, zaman, &e);
        }
        let (tur, kim) = hedef.yazisma()?;
        let (ad, t) = if tur == "hat" {
            let h = ekip::hat_tut(&app)?;
            let (no, an) = h.tepki(&kim, benim, zaman, &e)?;
            (h.kisi_adi(&no).unwrap_or(no), Tepki { kimden, zaman, kim: String::new(), ad: h.ben(), benim: true, e, an })
        } else if ekip {
            ekip::ekip_tut(&app)?.sohbet_tepki(&kim, &kimden, zaman, &e)?
        } else {
            // Görüşmede gönderilmiş dosya: yalnızca o görüşmedekiler bilir
            return ekip_gorusmesi(&app, &kim).ok_or("Bu mesaj görüşmede gönderilmiş; tepki yalnızca görüşme sürerken bırakılabilir.")?.send_tepki(&kimden, zaman, &e);
        };
        tepkiyi_isle(Some(&app), tur, &kim, &ad, t);
        Ok(())
    })
    .await
}

/// Ekrandaki yazışma değişti (`None`: hiçbiri açık değil). Okunmuş sayılır.
#[tauri::command]
pub async fn yazisma_gorunen(app: AppHandle, hedef: Option<Hedef>) -> Result<(), String> {
    blocking(move || {
        let h = hedef.map(|h| h.yazisma().map(|(tur, kim)| Hedef::yeni(tur, &kim))).transpose()?;
        *GORUNEN.lock().unwrap() = h.clone();
        if let Some(h) = h {
            okundu(&app, &h.tur, &h.kim)?;
        }
        Ok(())
    })
    .await
}

/// Yazışmada okunmamış mesaj kalmadı.
pub fn okundu(app: &AppHandle, tur: &str, kim: &str) -> Result<(), String> {
    if tur == "hat" {
        ekip::hat_tut(app)?.okundu(kim);
    } else {
        ekip::ekip_tut(app)?.sohbet_okundu(kim);
    }
    #[cfg(target_os = "android")]
    crate::android::mesaj_goruldu(kim);
    Ok(())
}

/// Yazışmayı bu cihazdan siler: geçmişten ve bellekten; ulaşmamış doğrudan mesajlar da gönderilmez.
#[tauri::command]
pub async fn yazisma_sil(app: AppHandle, hedef: Hedef) -> Result<(), String> {
    blocking(move || {
        let (tur, kim) = hedef.yazisma()?;
        if tur == "hat" {
            let h = ekip::hat_tut(&app)?;
            h.sohbet_sil(&kim);
            sakli_temizle(&h);
        } else {
            ekip::ekip_tut(&app)?.sohbet_sil(&kim, unix_ms());
        }
        unut(tur, &kim);
        let id = veri::gecmis().kimlik(tur, &kim);
        if veri::gecmis().oku(&id).is_ok() {
            veri::gecmis().sil(&id)?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_sessiz(app: AppHandle, id: String, acik: bool) -> Result<(), String> {
    ekip::ekip_tut(&app)?.sohbet_sessiz(&id, acik);
    Ok(())
}

// ── İçerikler: sesli mesaj ve çıkartma ───────────────────────────────────────

fn icerik(app: &AppHandle, h: &Hedef, id: &str) -> Result<Arc<Vec<u8>>, String> {
    match h.tur.as_str() {
        "gorusme" => {
            let c = chat_of(&app.state::<AppState>())?;
            let p = c.file_path(parse_id(id)?).ok_or("Dosya henüz hazır değil")?;
            std::fs::read(p).map(Arc::new).map_err(|e| e.to_string())
        }
        "gecmis" => {
            if veri::gecmis().dosya_boyu(&h.kim) > 2 * mokoko::chat::OZEL_EN_COK {
                return Err("Dosya bulunamadı".into());
            }
            let mut b = Vec::new();
            veri::gecmis().dosya_oku(&h.kim, &mut b).map(|_| Arc::new(b))
        }
        "taslak" => KAYIT.lock().unwrap().as_ref().map(|s| Arc::new(s.ogg.clone())).ok_or_else(|| "Kayıt bulunamadı".into()),
        "cikartma" => ek_bul(id, None).ok_or_else(|| "Çıkartma bulunamadı.".into()),
        _ => {
            let (tur, kim) = h.yazisma()?;
            if let Some(v) = ek_bul(id, Some((tur, &kim))) {
                return Ok(v);
            }
            if tur == "ekip" {
                if let Some(p) = satirlar(tur, &kim).into_iter().filter(|s| s.dosya.as_ref().is_some_and(|d| d.id == id)).find_map(|s| s.paket) {
                    ekip::ekip_tut(app)?.sohbet_ek_iste(&kim, &p);
                }
                return Err("BEKLE".into()); // gelince "yazisma" olayıyla haber verilir
            }
            Err("Bu mesajın içeriği artık yok".into())
        }
    }
}

/// Çıkartmanın görüntüsü. İçinden dev bir resim çıkmasın diye önce boyutuna bakılır.
#[tauri::command]
pub async fn cikartma_bayt(app: AppHandle, hedef: Hedef, id: String) -> Result<Response, String> {
    blocking(move || {
        let v = icerik(&app, &hedef, &id)?;
        cikartma::bilgi(&v).ok_or("Bu çıkartma gösterilemiyor")?;
        Ok(Response::new(v.to_vec()))
    })
    .await
}

fn cikis() -> Option<String> {
    crate::sesler::cikis()
}

/// Çıkartmanın sesini çalar. GOS'la gelenlerde `id` çıkartmanın adıdır (`hedef.tur` boş).
#[tauri::command]
pub async fn cikartma_cal(app: AppHandle, hedef: Hedef, id: String) -> Result<bool, String> {
    blocking(move || {
        if hedef.tur.is_empty() {
            let Some(pcm) = cikartma::ses::hazir(&id) else { return Ok(false) };
            crate::sesler::pcm_cal(pcm);
            return Ok(true);
        }
        let v = icerik(&app, &hedef, &id)?;
        let Some(ogg) = cikartma::icindeki_ses(&v) else { return Ok(false) };
        calmaya_basla(&id, ogg, 0, 1.0)?;
        Ok(true)
    })
    .await
}

#[derive(Serialize)]
pub struct Cikartmam {
    id: String,
    sesli: bool,
}

/// Kullanıcının çıkartmaları, en son eklenen başta
#[tauri::command]
pub async fn cikartmalarim() -> Result<Vec<Cikartmam>, String> {
    blocking(|| Ok(veri::cikartmalar().into_iter().map(|(id, sesli)| Cikartmam { id, sesli }).collect())).await
}

/// Yapılan çıkartmanın en büyük boyu (karşıya sunuculardan geçerek gider)
const CIKARTMA_EN_COK: usize = 1536 << 10;

fn cikartma_koy(v: &[u8]) -> Result<Cikartmam, String> {
    let b = cikartma::bilgi(v).ok_or("Bu çıkartma gösterilemiyor")?;
    let ek = Ek::yeni(v, cikartma_mime(v), Ozel::Cikartma)?;
    veri::sakli_koy(&ek.ozet, v, Some(b.sesli))?;
    Ok(Cikartmam { id: ek.ozet[..16].into(), sesli: b.sesli })
}

fn cikartma_mime(v: &[u8]) -> &'static str {
    match v {
        [b'G', b'I', b'F', ..] => "image/gif",
        [0x89, b'P', ..] => "image/png",
        _ => "image/webp",
    }
}

/// Yapılan çıkartmanın ham verisinin başındaki bilgi
#[derive(Deserialize)]
struct Yapim {
    /// Karelerin (WebP) bayt boyu ve gösterilme süresi (ms)
    kareler: Vec<(usize, u32)>,
    /// Ses örneği sayısı (48 kHz, mono, i16)
    ses: usize,
    /// Az önce kaydedilen ses (`KAYIT`) bu çıkartmanın sesi olsun
    #[serde(default)]
    kayit: bool,
}

/// Sayfanın hazırladığı karelerden (ve sesten) çıkartma yapar: `[uzunluk 4][Yapim JSON][kareler…][ses]`.
#[tauri::command]
pub async fn cikartma_yap(request: Request<'_>) -> Result<Cikartmam, String> {
    let b = ham_veri(&request)?;
    blocking(move || {
        let eksik = "Çıkartma hazırlanamadı.";
        let n = u32::from_le_bytes(b.get(..4).ok_or(eksik)?.try_into().unwrap()) as usize;
        let y: Yapim = serde_json::from_slice(b.get(4..4 + n).ok_or(eksik)?).map_err(|_| eksik)?;
        let mut p = 4 + n;
        let mut kareler = Vec::new();
        for (boy, ms) in y.kareler {
            kareler.push((b.get(p..p.checked_add(boy).ok_or(eksik)?).ok_or(eksik)?, ms));
            p += boy;
        }
        let ses = if y.kayit {
            Some(KAYIT.lock().unwrap().as_ref().ok_or("Kayıt bulunamadı")?.ogg.clone())
        } else if y.ses > 0 {
            let pcm: Vec<f32> = b.get(p..p + y.ses * 2).ok_or(eksik)?.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0).collect();
            Some(sesli::kodla(&pcm)?.ogg)
        } else {
            None
        };
        let c = cikartma::birlestir(&kareler, ses.as_deref())?;
        if c.len() > CIKARTMA_EN_COK {
            return Err("Çıkartma çok büyük".into());
        }
        let c = cikartma_koy(&c)?;
        if y.kayit {
            *KAYIT.lock().unwrap() = None;
        }
        Ok(c)
    })
    .await
}

/// Çıkartma yapılan video. Yalnızca Linux: sayfa motorunun `<video>`su istenen ana gidince bozuk kare verdiğinden kareleri
/// `mokoko::video::kareler` çıkarır.
#[cfg(target_os = "linux")]
static VIDEO: Mutex<Option<Arc<mokoko::video::kareler::Video>>> = Mutex::new(None);

/// Videoyu (ham veri) açar: süresi (sn), eni, boyu
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn cikartma_video(request: Request<'_>) -> Result<(f64, u32, u32), String> {
    use mokoko::video::kareler::{bellek_dosyasi, Video};
    let dosya = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => bellek_dosyasi(b), // büyük olabilir: kopyası çıkarılmaz
        _ => bellek_dosyasi(&ham_veri(&request)?),
    }
    .map_err(|e| format!("Video açılamadı: {e}"))?;
    let v = blocking(move || Video::ac(dosya)).await?;
    let r = (v.sure, v.en, v.boy);
    *VIDEO.lock().unwrap() = Some(Arc::new(v));
    Ok(r)
}

/// Açılan videonun `bas`. saniyesinden sonraki kareleri; her biri `[uzunluk 4][JPEG]`
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn cikartma_kareler(bas: f64, uzun: f64, hiz: u32) -> Result<Response, String> {
    let v = VIDEO.lock().unwrap().clone().ok_or("Video açık değil")?;
    blocking(move || {
        let mut b = Vec::new();
        for k in v.kareler(bas, uzun.clamp(0.1, 10.0), hiz.clamp(1, 30), 512)? {
            b.extend((k.len() as u32).to_le_bytes());
            b.extend(k);
        }
        Ok(Response::new(b))
    })
    .await
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub fn cikartma_video_birak() {
    *VIDEO.lock().unwrap() = None;
}

/// Yazışmadaki bir çıkartmayı kendi çıkartmalarına ekler.
#[tauri::command]
pub async fn cikartma_al(app: AppHandle, hedef: Hedef, id: String) -> Result<Cikartmam, String> {
    blocking(move || cikartma_koy(&icerik(&app, &hedef, &id)?)).await
}

#[tauri::command]
pub async fn cikartma_sil(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        veri::cikartma_birak(&id, &ekip::hat_tut(&app)?.bekleyen_ekler());
        Ok(())
    })
    .await
}

/// Kullanıcının kendi çıkartmasını gönderir.
#[tauri::command]
pub async fn yazisma_cikartmam(app: AppHandle, hedef: Hedef, id: String) -> Result<Option<Goster>, String> {
    blocking(move || {
        let v = ek_bul(&id, None).ok_or("Çıkartma bulunamadı.")?;
        let mime = cikartma_mime(&v);
        ek_gonder(&app, &hedef, v, mime, Ozel::Cikartma)
    })
    .await
}

// ── Sesli mesaj ──────────────────────────────────────────────────────────────

/// Biten, henüz gönderilmemiş kayıt: dinlenip gönderilebilir ya da sesli çıkartmaya konur
static KAYIT: Mutex<Option<sesli::Sesli>> = Mutex::new(None);

fn calmaya_basla(id: &str, ogg: &[u8], bas: u32, hiz: f32) -> Result<(), String> {
    muzik::sus(true);
    sesli::cal(id, ogg, bas, hiz, cikis()).inspect_err(|_| muzik::sus(false))
}

/// Görüşme yokken kaydeden motor: hiçbir yere bağlanmaz, yalnızca mikrofonu kullanıcının ses ayarlarıyla işler.
fn kayit_motoru(app: &AppHandle, a: Ayarlar) -> Result<Arc<Engine>, String> {
    #[cfg(target_os = "android")]
    crate::android::mikrofon_izni()?;
    muzik::sus(true);
    muzik::sustu();
    let soket = std::net::UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let cfg = Config { yalniz_mikrofon: true, aec: false, ghost: false, ..crate::call_config(app, a) };
    let oturum = Session { name: String::new(), security: Security::Plain, targets: vec![] };
    Engine::start(soket, oturum, cfg, Arc::new(|_| {})).map(Arc::new).inspect_err(|_| muzik::sus(false))
}

#[tauri::command]
pub async fn sesli_basla(app: AppHandle, ayarlar: Ayarlar) -> Result<(), String> {
    blocking(move || {
        let st = app.state::<AppState>();
        sesli::sus(None);
        *KAYIT.lock().unwrap() = None;
        crate::deneme_bitir(&app);
        let e = st.inner.lock().unwrap().engine.clone();
        let e = match e {
            Some(e) => e,
            None => {
                let e = kayit_motoru(&app, ayarlar)?;
                let eski = st.inner.lock().unwrap().kayit.replace(e.clone());
                if let Some(x) = eski {
                    x.stop();
                }
                e
            }
        };
        e.kayit_basla().inspect_err(|_| kayit_kapat(&app))
    })
    .await
}

/// Kayıt için açılmış motoru kapatır (görüşme de başlıyor olabilir: mikrofon ona geçsin).
pub fn kayit_kapat(app: &AppHandle) {
    let e = app.state::<AppState>().inner.lock().unwrap().kayit.take();
    if let Some(e) = e {
        e.stop();
        muzik::sus(false);
    }
}

fn kaydeden(app: &AppHandle) -> Option<Arc<Engine>> {
    let st = app.state::<AppState>();
    let g = st.inner.lock().unwrap();
    g.kayit.clone().or_else(|| g.engine.clone())
}

#[derive(Serialize)]
pub struct KayitDurum {
    ms: u32,
    seviye: f32,
}

/// Süren kayıt (`None`: kayıt yok; görüşme bitmiş ya da mikrofon kapanmış olabilir)
#[tauri::command]
pub fn sesli_kayit(app: AppHandle) -> Option<KayitDurum> {
    kaydeden(&app)?.kayit_durum().map(|(ms, seviye)| KayitDurum { ms, seviye })
}

#[derive(Serialize)]
pub struct Taslak {
    sure: u32,
    dalga: String,
}

/// Kaydı bitirir. `at` denmemişse gönderilmek (ya da çıkartmaya konmak) üzere bekletir. `None`: kayıt atıldı, çok
/// kısaydı ya da hiç ses alınamadı.
#[tauri::command]
pub async fn sesli_bitir(app: AppHandle, at: Option<bool>) -> Result<Option<Taslak>, String> {
    blocking(move || {
        let at = at == Some(true);
        let e = kaydeden(&app);
        if !at && e.as_ref().is_some_and(|e| e.ai_durum() == mokoko::ai::AiDurum::Hazir) {
            std::thread::sleep(std::time::Duration::from_millis(250)); // AI sesi arkadan gelir: son hece kesilmesin
        }
        let s = e.and_then(|e| e.kayit_bitir()).filter(|_| !at);
        kayit_kapat(&app);
        let t = s.as_ref().map(|s| Taslak { sure: s.sure, dalga: s.dalga.clone() });
        *KAYIT.lock().unwrap() = s;
        Ok(t)
    })
    .await
}

/// Biten kaydı gönderir.
#[tauri::command]
pub async fn sesli_gonder(app: AppHandle, hedef: Hedef) -> Result<Option<Goster>, String> {
    blocking(move || {
        sesli::sus(Some("taslak"));
        let s = KAYIT.lock().unwrap().take().ok_or("Kayıt bulunamadı")?;
        let ozel = Ozel::Ses { sure: s.sure, dalga: s.dalga.clone() };
        // Gidemezse kayıt durur: yeniden denenebilir
        ek_gonder(&app, &hedef, Arc::new(s.ogg.clone()), "audio/ogg", ozel).inspect_err(|_| *KAYIT.lock().unwrap() = Some(s))
    })
    .await
}

/// Sesli mesajı `bas` ms'den başlayarak çalar.
#[tauri::command]
pub async fn sesli_cal(app: AppHandle, hedef: Hedef, id: String, bas: u32, hiz: f32) -> Result<(), String> {
    blocking(move || calmaya_basla(&id, &icerik(&app, &hedef, &id)?, bas, hiz)).await
}

/// Çalan sesli mesaja: "dur" | "sur" | "atla" (`deger`: ms) | "hiz" (`deger`: 0,5–2) | "sus"
#[tauri::command]
pub async fn sesli_kumanda(ne: String, deger: Option<f32>) -> Result<(), String> {
    blocking(move || {
        match ne.as_str() {
            "dur" => sesli::duraklat(true, None),
            "sur" => sesli::duraklat(false, cikis()),
            "atla" => sesli::atla(deger.unwrap_or(0.0).max(0.0) as u32),
            "hiz" => sesli::hiz(deger.unwrap_or(1.0)),
            _ => {
                sesli::sus(None);
                muzik::sus(false);
            }
        }
        Ok(())
    })
    .await
}

/// Çalan sesli mesaj (`None`: bitti)
#[tauri::command]
pub fn sesli_durum() -> Option<sesli::CalarDurum> {
    let d = sesli::durum();
    if d.is_none() {
        muzik::sus(false);
    }
    d
}

// ── Rehber ───────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn hat_kisi_kaydet(app: AppHandle, no: String, ad: String, eski: Option<String>) -> Result<String, String> {
    blocking(move || ekip::hat_tut(&app)?.kisi_kaydet(&no, &ad, eski.as_deref())).await
}

#[tauri::command]
pub fn hat_kisi_sil(app: AppHandle, no: String) -> Result<(), String> {
    ekip::hat_tut(&app)?.kisi_sil(&no);
    Ok(())
}
