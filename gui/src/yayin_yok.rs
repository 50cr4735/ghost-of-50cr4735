//! Ekran paylaşımı Windows dışında henüz yok (yakalama ve donanım kodlama Windows'a özgü).
//! Arayüz düğmeyi göstermez; komutlar yine de tanımlı olsun ki çağrılırsa anlaşılır bir hata dönsün.

use crate::AppState;
use mokoko::engine::Engine;
use serde::Serialize;
use tauri::AppHandle;

fn yok<T>() -> Result<T, String> {
    Err(crate::metin([
        "Ekran paylaşımı bu sistemde henüz yok",
        "Screen sharing isn't available on this system yet",
        "Bildschirmfreigabe gibt es auf diesem System noch nicht",
        "Демонстрация экрана пока недоступна в этой системе",
        "此系统暂不支持屏幕共享",
    ])
    .into())
}

#[derive(Default)]
pub struct YayinDurumu;

impl YayinDurumu {
    pub fn baslat(&mut self, _: &Engine) {}
    pub fn bitir(&mut self) {}
}

#[derive(Serialize)]
pub struct Yayinim;

#[derive(Serialize)]
pub struct BaskaYayin;

pub fn durum(_: &AppState) -> (Option<Yayinim>, Vec<BaskaYayin>) {
    (None, Vec::new())
}

pub fn imza(_: &Option<Yayinim>, _: &[BaskaYayin], _: &mut impl std::hash::Hasher) {}

pub fn yayin_pencereleri_kapat(_: &AppHandle) {}

pub fn birak(_: &AppHandle, _: &str) {}

#[tauri::command]
pub async fn ekranlar() -> Result<(), String> {
    yok()
}
#[tauri::command]
pub async fn yayin_baslat() -> Result<(), String> {
    yok()
}
#[tauri::command]
pub async fn yayin_durdur() -> Result<(), String> {
    Ok(())
}
#[tauri::command]
pub async fn yayin_ac() -> Result<(), String> {
    yok()
}
#[tauri::command]
pub async fn yayin_izle() -> Result<(), String> {
    yok()
}
#[tauri::command]
pub async fn yayin_kare() -> Result<(), String> {
    yok()
}
#[tauri::command]
pub async fn yayin_anahtar() -> Result<(), String> {
    Ok(())
}
#[tauri::command]
pub async fn yayin_cozer() -> Result<(), String> {
    Ok(())
}
#[tauri::command]
pub fn yayin_bilgi() -> Result<Option<()>, String> {
    Ok(None)
}
#[tauri::command]
pub async fn yayin_ses() -> Result<(), String> {
    Ok(())
}
