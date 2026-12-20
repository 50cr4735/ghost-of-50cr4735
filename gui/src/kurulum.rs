//! GOS-Setup.exe ile kurulmuş kopya (bkz. `kurulum/gos.nsi`). Taşınabilir GOS.exe'de buradakilerin hiçbiri bir şey yapmaz.

use crate::guncelle;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

const KAYIT: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\GOS");

/// Kurulu kopyanın kaldırıcısı
pub fn kaldirici() -> Option<PathBuf> {
    let k = guncelle::kendi_yolum().ok()?.with_file_name("Uninstall.exe");
    (k.is_file() && kurulu_yer().is_some_and(|y| k.parent() == Some(Path::new(&y)))).then_some(k)
}

fn kurulu_yer() -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = std::mem::size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, KAYIT, w!("InstallLocation"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

/// Uygulama kendini güncelleyince "Yüklü uygulamalar"daki sürüm eski kalmasın.
pub fn surumu_yaz() {
    if kaldirici().is_some() {
        let v: Vec<u16> = guncelle::SURUM.encode_utf16().chain([0]).collect();
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KAYIT, w!("DisplayVersion"), REG_SZ.0, Some(v.as_ptr().cast()), (v.len() * 2) as u32) };
    }
}
