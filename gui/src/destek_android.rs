//! RVC sesleri telefonda yoktur (ekran kartı ister). Arayüzün komutları burada boş yanıtlanır.

use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::AppHandle;

const YOK: &str = "RVC sesleri telefonda çalışmaz. Beatrice 2 modeli ekle.";

pub fn klasor(_: &AppHandle) -> Result<PathBuf, String> {
    Err(YOK.into())
}

pub fn temizle(_: &AppHandle) {}

#[tauri::command]
pub fn rvc_durum() -> Value {
    json!({})
}

#[tauri::command]
pub fn rvc_kur() -> Result<(), String> {
    Err(YOK.into())
}

#[tauri::command]
pub fn rvc_kaldir() {}
