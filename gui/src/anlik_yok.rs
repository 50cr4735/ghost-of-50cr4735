//! Ekran görüntüsü ve video kaydı kısayolları Windows dışında henüz yok (genel kısayol ve ekran yakalama
//! Windows'a özgü). Arayüz bu ayarları göstermez; komutlar çağrılırsa zararsızdır.

use tauri::AppHandle;

pub fn baslat(_: &AppHandle) {}

pub fn gorusme(_: bool) {}

#[tauri::command]
pub async fn kisayol_ayarla() -> Result<(), String> {
    Err("Kısayollar bu sistemde henüz yok".into())
}

#[tauri::command]
pub fn kisayol_tus() {}

#[tauri::command]
pub fn kisayollar() -> [Option<()>; 2] {
    [None, None]
}

#[tauri::command]
pub async fn anlik_onizleme() -> Result<(), String> {
    Err("Yok".into())
}

#[tauri::command]
pub async fn anlik_sec() -> Result<(), String> {
    Ok(())
}
