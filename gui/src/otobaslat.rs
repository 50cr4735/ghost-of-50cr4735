//! Windows ile başlama: kullanıcının "Run" kayıt anahtarı. Uygulama `--arka` ile, pencere göstermeden tepside açılır.
//! Android'de telefon açılınca (ayrıntısı `android::ekransiz`). Linux'ta oturum açılınca başlama: `~/.config/autostart` klasöründeki masaüstü dosyası (freedesktop).

use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(target_os = "android", allow(dead_code))]
pub enum Hal {
    Acik,
    Kapali,
    /// Kullanıcı Görev Yöneticisi'nden ya da Windows ayarlarından kapatmış (Linux'ta: masaüstünün başlangıç ayarlarından)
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
    #[cfg(target_os = "linux")]
    return lin::uygula(acik, kullanici);
    #[cfg(target_os = "android")]
    {
        // Ayarın kendisi yeter: Android GOS'u hep uyandırır, bağlanıp bağlanmayacağına `android::ekransiz` bakar.
        let _ = kullanici;
        Ok(if acik { Hal::Acik } else { Hal::Kapali })
    }
}

/// Kayıt defterindeki her iki değeri de siler ("Varlığını Yok Et"). Linux'ta başlangıç dosyasını.
pub fn kaldir() {
    #[cfg(windows)]
    win::kaldir();
    #[cfg(target_os = "linux")]
    lin::kaldir();
}

/// Wayland: masaüstü genel kısayolları yalnızca tanıdığı uygulamaya verir. Bunun için `<kimlik>.desktop` dosyası gerekir
/// (menüde görünmez).
#[cfg(target_os = "linux")]
pub fn kimlik_dosyasi(kimlik: &str) -> std::io::Result<()> {
    lin::kimlik_dosyasi(kimlik)
}

#[cfg(target_os = "linux")]
mod lin {
    use super::Hal;
    use std::path::{Path, PathBuf};

    fn dosya() -> Option<PathBuf> {
        let kok = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(kok.join("autostart").join("ghost-of-50cr4735.desktop"))
    }

    fn uygulamalar() -> Option<PathBuf> {
        let kok = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(kok.join("applications"))
    }

    pub fn kimlik_dosyasi(kimlik: &str) -> std::io::Result<()> {
        let dir = uygulamalar().ok_or(std::io::ErrorKind::NotFound)?;
        let exe = crate::guncelle::kendi_yolum()?;
        let metin = format!("[Desktop Entry]\nType=Application\nName=Ghost of 50cr4735\nExec={}\nTerminal=false\nNoDisplay=true\n", arguman(&exe.to_string_lossy()));
        let yol = dir.join(format!("{kimlik}.desktop"));
        if std::fs::read_to_string(&yol).ok().as_deref() == Some(&metin) {
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        std::fs::write(yol, metin)
    }

    /// Masaüstü dosyasının `Exec` satırı için tek argüman (freedesktop Desktop Entry kuralları).
    fn arguman(s: &str) -> String {
        let mut o = String::from("\"");
        for c in s.chars() {
            match c {
                '"' | '`' | '$' => {
                    o.push('\\');
                    o.push(c);
                }
                // Tırnak içinde \\ ve dosya düzeyinde yine kaçış: dört ters bölü
                '\\' => o.push_str("\\\\\\\\"),
                '%' => o.push_str("%%"),
                c => o.push(c),
            }
        }
        o.push('"');
        o
    }

    pub fn icerik(exe: &Path) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName=Ghost of 50cr4735\nComment=GOS\nExec={} --arka\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            arguman(&exe.to_string_lossy())
        )
    }

    /// Kullanıcı masaüstünün başlangıç uygulamaları ayarından kapatmış
    fn kapatilmis(metin: &str) -> bool {
        metin.lines().any(|l| matches!(l.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false"))
    }

    pub fn kaldir() {
        if !std::env::args().any(|a| a == "--coklu") {
            let kimlik = uygulamalar().map(|d| d.join("com.mokoko.app.desktop"));
            for d in [dosya(), kimlik].into_iter().flatten() {
                let _ = std::fs::remove_file(d);
            }
        }
    }

    pub fn uygula(acik: bool, kullanici: bool) -> Result<Hal, String> {
        const HATA: &str = "Oturum açılınca başlama ayarı yazılamadı";
        if std::env::args().any(|a| a == "--coklu") {
            return Ok(Hal::Yok);
        }
        let exe = crate::guncelle::kendi_yolum().map_err(|e| e.to_string())?;
        // AppImage'ın geçici bağlama noktası ya da geçici klasör kalıcı değildir.
        if exe.starts_with(std::env::temp_dir()) {
            return Ok(Hal::Yok);
        }
        let yol = dosya().ok_or(HATA)?;
        if !acik {
            return match std::fs::remove_file(&yol) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(HATA.into()),
                _ => Ok(Hal::Kapali),
            };
        }
        let simdiki = std::fs::read_to_string(&yol).ok();
        if !kullanici && simdiki.as_deref().is_some_and(kapatilmis) {
            return Ok(Hal::Windows);
        }
        let yeni = icerik(&exe);
        if simdiki.as_deref() != Some(&yeni) {
            std::fs::create_dir_all(yol.parent().ok_or(HATA)?).map_err(|_| HATA)?;
            std::fs::write(&yol, yeni).map_err(|_| HATA)?;
        }
        Ok(Hal::Acik)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn exec_satiri() {
            let m = icerik(Path::new("/home/a b/GOS \"x\" $1 %u.AppImage"));
            assert!(m.contains("Exec=\"/home/a b/GOS \\\"x\\\" \\$1 %%u.AppImage\" --arka\n"), "{m}");
            assert!(kapatilmis("[Desktop Entry]\nHidden=true\n"));
            assert!(!kapatilmis(&m));
        }
    }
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
