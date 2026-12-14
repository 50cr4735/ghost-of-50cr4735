//! Windows ile başlama: kullanıcının "Run" kayıt anahtarı. Uygulama `--arka` ile, pencere göstermeden tepside açılır.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Hal {
    Acik,
    Kapali,
    /// Kullanıcı Görev Yöneticisi'nden ya da Windows ayarlarından kapatmış
    Windows,
    /// Bu kopya için kullanılamaz (deneme kopyası, geçici klasörden çalışma)
    Yok,
}

/// `acik`: istenen ayar. `kullanici`: düğmeye şimdi mi basıldı, yoksa açılışta kayıtlı ayar mı uygulanıyor?
/// Açılışta Windows'un kendi "başlangıç uygulamaları" ayarına dokunulmaz; yalnızca düğme onu yeniden açar.
#[tauri::command]
pub fn otomatik_baslat(acik: bool, kullanici: bool) -> Result<Hal, String> {
    #[cfg(windows)]
    return win::uygula(acik, kullanici);
    #[cfg(not(windows))]
    {
        let _ = (acik, kullanici);
        Ok(Hal::Yok)
    }
}

/// Kayıt defterindeki her iki değeri de siler ("Varlığını Yok Et").
pub fn kaldir() {
    #[cfg(windows)]
    win::kaldir();
}

#[cfg(windows)]
mod win {
    use super::Hal;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    };

    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const ONAY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    const AD: PCWSTR = w!("GOS");

    fn oku() -> Option<String> {
        let mut b = [0u16; 1024];
        let mut n = std::mem::size_of_val(&b) as u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, AD, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
    }

    fn sil(anahtar: PCWSTR) -> Result<(), String> {
        sonuc(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, anahtar, AD) })
    }

    fn sonuc(r: WIN32_ERROR) -> Result<(), String> {
        match r {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
            e => Err(format!("Windows ile başlama ayarı yazılamadı ({})", e.0)),
        }
    }

    /// Görev Yöneticisi'nde kapatılınca ilk bayt tek sayı olur.
    fn windows_kapatmis() -> bool {
        let mut b = [0u8; 64];
        let mut n = b.len() as u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, ONAY, AD, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
        r == ERROR_SUCCESS && n > 0 && b[0] & 1 == 1
    }

    pub fn kaldir() {
        if !std::env::args().any(|a| a == "--coklu") {
            let _ = sil(RUN);
            let _ = sil(ONAY);
        }
    }

    pub fn uygula(acik: bool, kullanici: bool) -> Result<Hal, String> {
        if std::env::args().any(|a| a == "--coklu") {
            return Ok(Hal::Yok);
        }
        let exe = crate::guncelle::kendi_yolum().map_err(|e| e.to_string())?;
        // Zip'in içinden çalıştırılınca Windows uygulamayı geçici klasöre açar; orası kalıcı değildir.
        if exe.starts_with(std::env::temp_dir()) {
            return Ok(Hal::Yok);
        }
        if !acik {
            sil(RUN)?;
            return Ok(Hal::Kapali);
        }
        let komut = format!("\"{}\" --arka", exe.display());
        if oku().as_deref() != Some(&komut) {
            let v: Vec<u16> = komut.encode_utf16().chain([0]).collect();
            let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, AD, REG_SZ.0, Some(v.as_ptr().cast()), (v.len() * 2) as u32) };
            if r != ERROR_SUCCESS {
                return sonuc(r).and(Err("Windows ile başlama ayarı yazılamadı".into()));
            }
        }
        if kullanici {
            sil(ONAY)?;
        }
        Ok(if windows_kapatmis() { Hal::Windows } else { Hal::Acik })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Gerçek kayıt defterine yazar, sonra siler.
        #[test]
        #[ignore]
        fn yaz_oku_sil() {
            assert!(oku().is_none(), "bu hesapta ayar var; test onu silerdi");
            assert_eq!(uygula(true, false), Ok(Hal::Acik));
            let v = oku().unwrap();
            println!("{v}");
            assert!(v.starts_with('"') && v.ends_with(".exe\" --arka"), "{v}");
            let kapali = [3u8, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
            let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ONAY, AD, 3, Some(kapali.as_ptr().cast()), 12) };
            assert_eq!(r, ERROR_SUCCESS);
            assert_eq!(uygula(true, false), Ok(Hal::Windows), "Windows'un ayarına saygı");
            assert_eq!(uygula(true, true), Ok(Hal::Acik), "düğme yeniden açar");
            assert_eq!(uygula(false, true), Ok(Hal::Kapali));
            assert_eq!(oku(), None);
            assert_eq!(uygula(false, true), Ok(Hal::Kapali));
        }
    }
}
