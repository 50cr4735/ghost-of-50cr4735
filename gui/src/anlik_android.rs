//! Ekran görüntüsü ve kayıt kısayolları telefonda yoktur (tuş yok; telefonun kendi ekran görüntüsü var). Arayüzün
//! komutları burada boş yanıtlanır.

use tauri::AppHandle;

pub fn baslat(_: &AppHandle) {}

pub fn gorusme(_: bool) {}

#[tauri::command]
pub fn kisayol_ayarla() -> Result<(), String> {
    Err("Kısayollar başlatılamadı".into())
}

#[tauri::command]
pub fn kisayol_tus() {}

#[tauri::command]
pub fn kisayollar() -> [Option<()>; 2] {
    [None; 2]
}

#[tauri::command]
pub fn anlik_onizleme() -> Result<(), String> {
    Err("Yok".into())
}

#[tauri::command]
pub fn anlik_sec() {}
