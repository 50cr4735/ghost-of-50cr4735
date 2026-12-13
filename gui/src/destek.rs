//! RVC desteği: RVC seslerinin ortak dosyaları (ONNX Runtime, DirectML, HuBERT, RMVPE). Büyük oldukları için uygulamayla
//! gelmez; kullanıcı isterse bu deponun kendi sürümlerinden indirilir. Paketin SHA-256 özeti uygulamaya gömülüdür:
//! başka hiçbir dosya kurulmaz.

use mokoko::rvc;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const ADRES: &str = "https://github.com/50cr4735/ghost-of-50cr4735/releases/download/rvc-destek-2/rvc-destek-2.zip";
const BOYUT: u64 = 281_485_282;
const OZET: &str = "7ed95eb6b2ea86da6e5bdbda272effdef26f30d9e930bd33915d0c0e3cff9d66";

#[derive(Serialize, Clone)]
pub struct Destek {
    kurulu: bool,
    /// "" | "iniyor" | "kuruluyor" | "hata"
    durum: &'static str,
    inen: u64,
    toplam: u64,
    hata: Option<String>,
}

static DURUM: Mutex<(&str, Option<String>)> = Mutex::new(("", None));

fn durum(d: &'static str, hata: Option<String>) {
    *DURUM.lock().unwrap() = (d, hata);
}

pub fn klasor(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("rvc-destek"))
}

fn inen_dosya(k: &Path) -> PathBuf {
    k.with_extension("zip.yarim")
}

/// Açılışta: yarım kalmış ya da kaldırılırken kullanımda olduğu için kalmış dosyaları siler.
pub fn temizle(app: &AppHandle) {
    let Ok(k) = klasor(app) else { return };
    // İkinci kopya o sırada indiriyor olabilir: bu durumda Windows silmeye izin vermez.
    let _ = std::fs::remove_file(inen_dosya(&k));
    if k.is_dir() && !rvc::kurulu(&k) {
        let _ = std::fs::remove_dir_all(&k);
    }
}

#[tauri::command]
pub async fn rvc_durum(app: AppHandle) -> Result<Destek, String> {
    crate::blocking(move || {
        let k = klasor(&app)?;
        let (durum, hata) = DURUM.lock().unwrap().clone();
        let inen = if durum == "iniyor" { std::fs::metadata(inen_dosya(&k)).map(|m| m.len()).unwrap_or(0) } else { 0 };
        Ok(Destek { kurulu: rvc::kurulu(&k), durum, inen, toplam: BOYUT, hata })
    })
    .await
}

#[tauri::command]
pub fn rvc_kur(app: AppHandle) -> Result<(), String> {
    let k = klasor(&app)?;
    {
        let mut d = DURUM.lock().unwrap();
        if matches!(d.0, "iniyor" | "kuruluyor") {
            return Ok(());
        }
        *d = ("iniyor", None);
    }
    std::thread::spawn(move || {
        let r = indir(&k).and_then(|b| {
            durum("kuruluyor", None);
            mokoko::aimodel::destek_ac(&b, &k)
        });
        let _ = std::fs::remove_file(inen_dosya(&k));
        match r {
            Ok(()) => durum("", None),
            Err(e) => durum("hata", Some(e)),
        }
    });
    Ok(())
}

fn indir(k: &Path) -> Result<Vec<u8>, String> {
    let d = inen_dosya(k);
    std::fs::create_dir_all(k).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    let ok = crate::guncelle::curl()
        .args(["-f", "--max-time", "3600", "--max-filesize", &BOYUT.to_string(), "-o"])
        .arg(&d)
        .arg(crate::guncelle::yerel_deneme("rvc-destek-2.zip").unwrap_or_else(|| ADRES.into()))
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return Err("RVC desteği indirilemedi. İnternetini denetleyip yeniden dene.".into());
    }
    let b = std::fs::read(&d).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    if mokoko::aimodel::sha256(&b) != OZET {
        return Err("İndirilen dosya bozuk".into());
    }
    Ok(b)
}

#[tauri::command]
pub async fn rvc_kaldir(app: AppHandle) -> Result<(), String> {
    crate::blocking(move || {
        {
            let st = app.state::<crate::AppState>();
            let g = st.inner.lock().unwrap();
            if g.engine.is_some() || g.deneme.is_some() {
                return Err("Önce başka bir ses seç ya da görüşmeyi bitir.".into());
            }
        }
        let k = klasor(&app)?;
        // Bu açılışta kullanıldıysa kitaplıklar kilitlidir; kalanlar bir sonraki açılışta silinir.
        for (ad, _) in rvc::DESTEK.iter().rev() {
            let _ = std::fs::remove_file(k.join(ad));
        }
        let _ = std::fs::remove_dir_all(&k);
        if rvc::kurulu(&k) {
            return Err("RVC desteği kaldırılamadı".into());
        }
        Ok(())
    })
    .await
}
