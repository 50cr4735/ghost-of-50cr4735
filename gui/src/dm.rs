//! Rehber ve doğrudan mesajlar, uygulama tarafı. Gönderme, giden kutusu ve şifreleme `mokoko::hat`'tadır.
//!
//! Mesajlar kişiyle yapılan görüşmelerin sohbetiyle aynı konuşmada saklanır (sohbet geçmişi, tür "hat"):
//! kişinin ekranında önce yazışmalar, görüşmede de "önceki mesajlar" olarak görünür. Sohbet geçmişi ya da
//! "Doğrudan arama" kaydı kapalıysa mesajlar yalnızca GOS açık kaldıkça bellekte durur.

use crate::{blocking, ekip, veri};
use mokoko::gecmis::{Konusma, Satir};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// Kaydedilmeyen mesajlar (kişinin kimliği → mesajlar)
static BELLEK: Mutex<Option<HashMap<String, Vec<Satir>>>> = Mutex::new(None);
/// Bellekte kişi başına en çok bu kadar mesaj
const BELLEK_EN_COK: usize = 500;
/// Kişi ekranında en çok bu kadar mesaj gösterilir
const GOSTER_EN_COK: usize = 300;

fn konusma_id(no: &str) -> String {
    veri::gecmis().kimlik("hat", no)
}

/// Bir mesajı saklar: geçmiş açıksa diske (şifreli), değilse belleğe.
pub fn sakla(no: &str, ad: &str, s: Satir) {
    if veri::gecmis_ayar_al().kaydet("hat") {
        let k = Konusma { tur: "hat".into(), ad: ad.into() };
        if let Err(e) = veri::gecmis().mesaj(&konusma_id(no), &k, s) {
            eprintln!("Mesaj saklanamadı: {e}");
        }
    } else {
        let mut b = BELLEK.lock().unwrap();
        let v = b.get_or_insert_with(HashMap::new).entry(no.into()).or_default();
        v.push(s);
        let fazla = v.len().saturating_sub(BELLEK_EN_COK);
        v.drain(..fazla);
    }
}

/// Gelen mesaj: saklanır, arayüze haber verilir, ses çalar.
pub fn gelen(app: &AppHandle, no: String, ad: String, metin: String, z: u64) {
    gelen_sakla(&no, &ad, metin, z);
    crate::sesler::cal(mokoko::cue::Cue::Mesaj);
    let _ = app.emit_to("main", "dm", &no);
}

pub fn gelen_sakla(no: &str, ad: &str, metin: String, z: u64) {
    sakla(no, ad, Satir { kimden: no.into(), ad: ad.into(), benim: false, zaman: z, metin: Some(metin), dosya: None, kopya: None });
}

#[derive(Serialize)]
pub struct Yazisma {
    mesajlar: Vec<Satir>,
}

/// Kişiyle yazışmalar ve görüşmelerdeki sohbet, eskiden yeniye (son `GOSTER_EN_COK`).
#[tauri::command]
pub async fn dm_oku(no: String) -> Result<Yazisma, String> {
    blocking(move || {
        let no = mokoko::hat::no_oku(&no).map(|n| mokoko::hat::no_yaz(&n)).ok_or("Bu bir GOS kimliği değil.")?;
        let mut m = veri::gecmis().oku(&konusma_id(&no)).map(|(_, m)| m).unwrap_or_default();
        if let Some(b) = BELLEK.lock().unwrap().as_ref().and_then(|b| b.get(&no)) {
            m.extend(b.iter().cloned());
            m.sort_by_key(|s| s.zaman);
        }
        let fazla = m.len().saturating_sub(GOSTER_EN_COK);
        Ok(Yazisma { mesajlar: m.split_off(fazla) })
    })
    .await
}

/// Mesaj gönderir (giden kutusuna koyar). Ekranda gösterilecek satırı verir.
#[tauri::command]
pub async fn dm_yaz(app: AppHandle, no: String, metin: String) -> Result<Satir, String> {
    blocking(move || {
        let h = ekip::hat_tut(&app)?;
        let (no, z) = h.yaz(&no, &metin)?;
        let metin: String = metin.trim().chars().take(mokoko::hat::YAZI_EN_COK).collect();
        let ben = h.ben();
        let s = Satir { kimden: String::new(), ad: ben, benim: true, zaman: z, metin: Some(metin), dosya: None, kopya: None };
        let ad = h.kisi_adi(&no).unwrap_or_else(|| no.clone());
        sakla(&no, &ad, s.clone());
        Ok(s)
    })
    .await
}

#[tauri::command]
pub fn dm_okundu(app: AppHandle, no: String) -> Result<(), String> {
    ekip::hat_tut(&app)?.okundu(&no);
    Ok(())
}

/// Kişiyle yazışmayı siler: listeden, geçmişten, bellekten; ulaşmamış mesajlar da gönderilmez.
#[tauri::command]
pub async fn dm_sil(app: AppHandle, no: String) -> Result<(), String> {
    blocking(move || {
        let no = mokoko::hat::no_oku(&no).map(|n| mokoko::hat::no_yaz(&n)).ok_or("Bu bir GOS kimliği değil.")?;
        ekip::hat_tut(&app)?.sohbet_sil(&no);
        if let Some(b) = BELLEK.lock().unwrap().as_mut() {
            b.remove(&no);
        }
        let id = konusma_id(&no);
        if veri::gecmis().liste().iter().any(|o| o.id == id) {
            veri::gecmis().sil(&id)?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn hat_kisi_kaydet(app: AppHandle, no: String, ad: String, eski: Option<String>) -> Result<String, String> {
    blocking(move || ekip::hat_tut(&app)?.kisi_kaydet(&no, &ad, eski.as_deref())).await
}

#[tauri::command]
pub fn hat_kisi_sil(app: AppHandle, no: String) -> Result<(), String> {
    ekip::hat_tut(&app)?.kisi_sil(&no);
    Ok(())
}
