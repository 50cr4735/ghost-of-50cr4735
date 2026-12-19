//! Paylaşılabilecek pencereler (X11) ve seslerinin hangi işlemden geldiği. Wayland'da liste boştur: seçimi masaüstü sorar.

use super::gpu::Monitor;
use super::{portal, x11};
use std::collections::HashMap;

/// Paylaşılabilecek bir pencere.
#[derive(Clone, Debug)]
pub struct Pencere {
    /// X11 pencere numarası
    pub hwnd: isize,
    /// Pencerenin sahibi. Pencere kapanıp aynı numara başka programa verilirse yanlış pencere paylaşılmasın diye tutulur.
    pub pid: u32,
    pub baslik: String,
    pub program: String,
    /// Simge durumunda: bu hâldeyken görüntü alınamaz
    pub simge: bool,
    pub monitor: Monitor,
}

/// Ne yayınlanacak
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kaynak {
    /// Ekran numarası
    Ekran(usize),
    Pencere { hwnd: isize, pid: u32 },
}

pub fn program_adi(pid: u32) -> Option<String> {
    let yol = std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    let ad = yol.and_then(|y| Some(y.file_name()?.to_string_lossy().trim_end_matches(" (deleted)").to_string()));
    ad.or_else(|| Some(std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_string()))
}

/// Açık pencereler (en üstteki önce). Kendi pencerelerimiz listeye girmez.
pub fn pencereler() -> Result<Vec<Pencere>, String> {
    if portal::wayland() { Ok(Vec::new()) } else { x11::pencereler() }
}

/// Her işlemin ebeveyni
pub fn ebeveynler() -> HashMap<u32, u32> {
    let mut v = HashMap::new();
    for d in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = d.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        // "pid (ad) durum ebeveyn …": ad boşluk ve parantez içerebilir
        let Ok(s) = std::fs::read_to_string(d.path().join("stat")) else { continue };
        if let Some(e) = s.rfind(')').and_then(|i| s[i + 1..].split_whitespace().nth(1)).and_then(|s| s.parse().ok()) {
            v.insert(pid, e);
        }
    }
    v
}

/// `pid`, `ata`nın kendisi ya da (dolaylı) alt işlemi mi?
pub fn altinda(ebeveyn: &HashMap<u32, u32>, mut pid: u32, ata: u32) -> bool {
    for _ in 0..64 {
        if pid == ata {
            return true;
        }
        match ebeveyn.get(&pid) {
            Some(&e) if e > 0 => pid = e,
            _ => return false,
        }
    }
    false
}

/// Pencerenin sesi hangi işlemden (ve alt işlemlerinden) yakalanmalı? Bizi başlatan programın sesi ayrı paylaşılmaz:
/// yoksa görüşme de giderdi.
pub fn ses_pid(hwnd: isize) -> Result<u32, String> {
    let pid = x11::pencere_pid(hwnd).unwrap_or(0);
    if pid == 0 || altinda(&ebeveynler(), std::process::id(), pid) {
        return Err("Bu programın sesi ayrı alınamıyor".into());
    }
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn islem_agaci() {
        let mut c = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        let e = ebeveynler();
        let (ben, cocuk) = (std::process::id(), c.id());
        assert!(altinda(&e, cocuk, ben) && altinda(&e, ben, ben) && !altinda(&e, ben, cocuk));
        let _ = c.kill();
        let _ = c.wait();
    }
}
