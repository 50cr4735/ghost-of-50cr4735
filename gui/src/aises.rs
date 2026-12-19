//! AI sesleri: kullanıcının eklediği Beatrice 2 ve RVC modelleri (`mokoko::aimodel`).
//!
//! Uygulama hiçbir modelle gelmez ve kendiliğinden model indirmez. Tsukuyomi-chan'ın resmî modelinin koşulları
//! dosyanın başkalarınca dağıtılmasına izin vermez; bu yüzden yalnızca resmî sayfası açılır, kullanıcı koşulları
//! orada onaylayıp indirdiği dosyayı seçer.

use mokoko::ai::{AiDurum, AiSes};
use mokoko::aimodel;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const RESMI_SAYFA: &str = "https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html";
/// Topluluğun RVC modelleri
const RVC_SAYFASI: &str = "https://huggingface.co/ailabturkiye/models";

#[derive(Serialize)]
pub struct Ses {
    /// `ai:<model>:<ses sırası>`
    id: String,
    /// Modeli silmek için
    model: String,
    ad: String,
    aciklama: String,
    resim: bool,
    rvc: bool,
    /// RVC sesinin hedef perdesi (Hz)
    perde: f32,
    /// Perdenin sınırları (Hz) ve bunların modelden mi okunduğu
    aralik: [f32; 2],
    bilinen: bool,
}

fn kok(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("ai-modeller"))
}

fn sesler(m: aimodel::Model) -> Vec<Ses> {
    m.sesler
        .into_iter()
        .enumerate()
        .map(|(i, s)| Ses { id: format!("ai:{}:{i}", m.id), model: m.id.clone(), ad: s.ad, aciklama: s.aciklama, resim: s.resim.is_some(), rvc: m.rvc, perde: s.perde, aralik: m.aralik, bilinen: m.aralik_bilinen })
        .collect()
}

/// `ai:<model>:<sıra>` → (model, sıra)
fn coz(id: &str) -> Option<(&str, usize)> {
    let (m, i) = id.strip_prefix("ai:")?.split_once(':')?;
    Some((m, i.parse().ok()?))
}

/// Seçilen efekt bir AI sesiyse ayarı. Model bu arada silinmişse bile `Some` döner: motor onu açamayınca sessizlik
/// gönderir, kullanıcının gerçek sesi habersizce gitmez.
pub fn bul(app: &AppHandle, efekt: Option<&str>) -> Option<AiSes> {
    let id = efekt.filter(|e| e.starts_with("ai:"))?;
    let ses = coz(id).and_then(|(m, i)| {
        let model = aimodel::listele(&kok(app).ok()?).into_iter().find(|x| x.id == m)?;
        let s = model.sesler.get(i)?;
        Some(AiSes { ad: s.ad.clone(), klasor: model.klasor.clone(), konusmaci: i, perde: s.perde, ifade: 1.0, rvc: model.rvc.then(|| crate::destek::klasor(app)).transpose().ok()? })
    });
    Some(ses.unwrap_or_else(|| AiSes { ad: id.into(), klasor: Path::new("").into(), konusmaci: 0, perde: 0.0, ifade: 1.0, rvc: None }))
}

pub fn durum(d: AiDurum) -> &'static str {
    match d {
        AiDurum::Kapali => "",
        AiDurum::Yukleniyor => "yukleniyor",
        AiDurum::Hazir => "hazir",
        AiDurum::Hata => "hata",
        AiDurum::Yavas => "yavas",
    }
}

#[tauri::command]
pub async fn ai_sesler(app: AppHandle) -> Result<Vec<Ses>, String> {
    crate::blocking(move || Ok(aimodel::listele(&kok(&app)?).into_iter().flat_map(sesler).collect())).await
}

/// Model dosyasını seçtirir ve kurar. Vazgeçilirse boş liste döner.
#[tauri::command]
pub async fn ai_ekle(app: AppHandle) -> Result<Vec<Ses>, String> {
    crate::blocking(move || {
        let mut d = rfd::FileDialog::new()
            .set_title(crate::metin(["Ses modelini seç (Beatrice 2: .zip, .toml · RVC: .pth, .zip)", "Choose a voice model (Beatrice 2: .zip, .toml · RVC: .pth, .zip)", "Stimmmodell auswählen (Beatrice 2: .zip, .toml · RVC: .pth, .zip)", "Выберите модель голоса (Beatrice 2: .zip, .toml · RVC: .pth, .zip)", "选择语音模型（Beatrice 2：.zip、.toml · RVC：.pth、.zip）"]))
            .add_filter("Beatrice 2 / RVC", &["zip", "toml", "pth"]);
        if let Ok(i) = app.path().download_dir() {
            d = d.set_directory(i);
        }
        match d.pick_file() {
            Some(p) => {
                let m = aimodel::kur(&p, &kok(&app)?)?;
                // RVC ekran kartında DirectML ile çalışır: Windows dışında henüz yok.
                #[cfg(not(windows))]
                if m.rvc {
                    let _ = aimodel::sil(&kok(&app)?, &m.id);
                    return Err("RVC sesleri bu sistemde henüz yok; Beatrice 2 modelleri çalışır".into());
                }
                Ok(sesler(m))
            }
            None => Ok(vec![]),
        }
    })
    .await
}

#[tauri::command]
pub async fn ai_sil(app: AppHandle, model: String) -> Result<(), String> {
    crate::blocking(move || aimodel::sil(&kok(&app)?, &model)).await
}

/// RVC sesinin perdesini saklar (konuşurken `ses_efekti` ile uygulanır).
#[tauri::command]
pub async fn ai_perde(app: AppHandle, model: String, perde: f32) -> Result<(), String> {
    crate::blocking(move || aimodel::perde_yaz(&kok(&app)?, &model, perde)).await
}

/// Sesin modelle gelen resmi
#[tauri::command]
pub async fn ai_resim(app: AppHandle, id: String) -> Result<tauri::ipc::Response, String> {
    crate::blocking(move || {
        let yok = || "Resim yok".to_string();
        let (m, i) = coz(&id).ok_or_else(yok)?;
        let model = aimodel::listele(&kok(&app)?).into_iter().find(|x| x.id == m).ok_or_else(yok)?;
        let r = model.sesler.get(i).and_then(|s| s.resim.clone()).ok_or_else(yok)?;
        Ok(tauri::ipc::Response::new(std::fs::read(r).map_err(|e| e.to_string())?))
    })
    .await
}

/// Tsukuyomi-chan'ın resmî modelinin koşullar ve indirme sayfası (adres sabittir)
#[tauri::command]
pub fn ai_sayfa(rvc: bool) -> Result<(), String> {
    crate::sistemde_ac(if rvc { RVC_SAYFASI } else { RESMI_SAYFA })
}

#[cfg(test)]
mod tests {
    #[test]
    fn kimlik_cozulur() {
        assert_eq!(super::coz("ai:0123456789abcdef:2"), Some(("0123456789abcdef", 2)));
        for k in ["anime", "ai:", "ai:x", "ai:x:-1", "ai:x:y"] {
            assert_eq!(super::coz(k), None, "{k}");
        }
    }
}
