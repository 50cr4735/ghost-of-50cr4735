//! Ekran görüntüsünün ve ekran kaydının ayarları (giriş ekranındaki Ayarlar, ui/app.js)

use crate::veri::{ayar, ayar_sayi};
use mokoko::video::boyut::{GoruntuAyari, KayitAyari};
use serde_json::Value;

fn secilen(ad: &str) -> String {
    ayar(ad).and_then(|v| Some(v.as_str()?.to_string())).unwrap_or_default()
}

pub fn goruntu() -> GoruntuAyari {
    GoruntuAyari {
        boy: ayar_sayi("goruntu_boy").unwrap_or(0.0) as u32,
        jpeg: match secilen("goruntu_kalite").as_str() {
            "kayipsiz" => None,
            "kucuk" => Some(75),
            _ => Some(92),
        },
    }
}

#[cfg(not(target_os = "android"))]
pub fn uzanti(a: GoruntuAyari) -> &'static str {
    if a.jpeg.is_some() { "jpg" } else { "png" }
}

pub fn kayit() -> KayitAyari {
    KayitAyari {
        boy: ayar_sayi("kayit_boy").unwrap_or(1080.0) as u32,
        fps: if ayar_sayi("kayit_fps") == Some(30.0) { 30 } else { 60 },
        kbps: match secilen("kayit_kalite").as_str() {
            "en_iyi" => 24_000,
            "kucuk" => 5_000,
            _ => 12_000,
        },
        ses: ayar("kayit_ses") != Some(Value::Bool(false)),
    }
}
