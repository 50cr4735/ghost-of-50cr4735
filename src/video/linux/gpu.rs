//! Ekran listesi (adı Windows'taki karşılığından; burada ekran kartına dokunulmaz).

use super::{portal, x11};

/// Bir ekran (monitör)
#[derive(Clone, Debug)]
pub struct Monitor {
    pub index: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub primary: bool,
}

impl Monitor {
    pub fn icinde(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width as i32 && y < self.y + self.height as i32
    }
}

/// Wayland'da programlar ekranları ve pencereleri göremez: tek seçenek vardır, neyin paylaşılacağını masaüstünün
/// kendi penceresi sorar. Boyut, seçilebilecek en büyük kaliteyi belirler (asıl boyut görüntü gelince öğrenilir).
pub fn monitors() -> Result<Vec<Monitor>, String> {
    if !portal::wayland() {
        return x11::ekranlar();
    }
    let x = x11::ekranlar().unwrap_or_default();
    let en = |f: fn(&Monitor) -> u32, yok: u32| x.iter().map(f).max().unwrap_or(yok);
    Ok(vec![Monitor {
        index: 0,
        name: "Ekran ya da pencere (masaüstün soracak)".into(),
        x: 0,
        y: 0,
        width: en(|m| m.width, 3840),
        height: en(|m| m.height, 2160),
        refresh: en(|m| m.refresh, 60),
        primary: true,
    }])
}
