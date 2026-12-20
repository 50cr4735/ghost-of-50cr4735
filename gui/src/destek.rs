//! RVC desteği: RVC seslerinin ortak dosyaları (ONNX Runtime, DirectML, HuBERT, RMVPE). Büyük oldukları için uygulamayla
//! gelmez; kullanıcı isterse bu deponun kendi sürümlerinden indirilir. Linux'ta DirectML'in yerini tutan WebGPU eklentisi ve
//! ONNX Runtime doğrudan Microsoft'un yayınlarından gelir. Dosyaların SHA-256 özetleri uygulamaya gömülüdür: başka hiçbir
//! dosya kurulmaz.

use mokoko::rvc;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

struct Paket {
    adres: &'static str,
    boyut: u64,
    ozet: &'static str,
    ac: fn(&[u8], &Path) -> Result<(), String>,
}

const PAKETLER: &[Paket] = &[
    Paket {
        adres: "https://github.com/50cr4735/ghost-of-50cr4735/releases/download/rvc-destek-2/rvc-destek-2.zip",
        boyut: 281_485_282,
        ozet: "7ed95eb6b2ea86da6e5bdbda272effdef26f30d9e930bd33915d0c0e3cff9d66",
        ac: |b, k| mokoko::aimodel::destek_ac(b, "", k),
    },
    #[cfg(not(windows))]
    Paket {
        adres: "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/onnxruntime-linux-x64-1.32.0.tgz",
        boyut: 13_425_244,
        ozet: "bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503",
        ac: mokoko::aimodel::ort_ac,
    },
    #[cfg(not(windows))]
    Paket {
        adres: "https://files.pythonhosted.org/packages/98/57/656e7b4071d754674fc9f749bcd9dc0229efc685b084ca71932a34d7cad4/onnxruntime_ep_webgpu-0.6.0-py3-none-manylinux_2_28_x86_64.whl",
        boyut: 7_244_584,
        ozet: "791d991f2779ae23cdd273d4689413e798080cfa4b736012ec53da8cd14a7c79",
        ac: |b, k| mokoko::aimodel::destek_ac(b, "onnxruntime_ep_webgpu/", k),
    },
];

/// Biten paketlerin toplam boyutu (ilerleme çubuğu için)
static BITEN: AtomicU64 = AtomicU64::new(0);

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
        let inen = if durum == "iniyor" { BITEN.load(Ordering::Relaxed) + std::fs::metadata(inen_dosya(&k)).map(|m| m.len()).unwrap_or(0) } else { 0 };
        Ok(Destek { kurulu: rvc::kurulu(&k), durum, inen, toplam: PAKETLER.iter().map(|p| p.boyut).sum(), hata })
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
        BITEN.store(0, Ordering::Relaxed);
        let mut r = Ok(());
        for (i, p) in PAKETLER.iter().enumerate() {
            r = indir(&k, p).and_then(|b| {
                if i + 1 == PAKETLER.len() {
                    durum("kuruluyor", None);
                }
                (p.ac)(&b, &k)
            });
            let _ = std::fs::remove_file(inen_dosya(&k));
            BITEN.fetch_add(p.boyut, Ordering::Relaxed);
            if r.is_err() {
                break;
            }
        }
        let r = r.and_then(|_| rvc::kurulu(&k).then_some(()).ok_or_else(|| "İndirilen dosya bozuk".to_string()));
        match r {
            Ok(()) => durum("", None),
            Err(e) => durum("hata", Some(e)),
        }
    });
    Ok(())
}

fn indir(k: &Path, p: &Paket) -> Result<Vec<u8>, String> {
    let d = inen_dosya(k);
    std::fs::create_dir_all(k).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    let ok = crate::guncelle::curl()
        .args(["-f", "--max-time", "3600", "--max-filesize", &p.boyut.to_string(), "-o"])
        .arg(&d)
        .arg(p.adres.rsplit('/').next().and_then(crate::guncelle::yerel_deneme).unwrap_or_else(|| p.adres.into()))
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return Err("RVC desteği indirilemedi. İnternetini denetleyip yeniden dene.".into());
    }
    let b = std::fs::read(&d).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
    if mokoko::aimodel::sha256(&b) != p.ozet {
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
