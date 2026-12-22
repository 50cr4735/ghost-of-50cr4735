//! "Dosya seç" ve "farklı kaydet" pencereleri. Bilgisayarda sistemin penceresi, Android'de sistemin dosya seçicisi
//! (seçilen dosya uygulamanın geçici klasörüne kopyalanır; Android yol yerine yalnızca okuma hakkı verir).

use std::path::{Path, PathBuf};

pub struct Istek<'a> {
    pub baslik: &'a str,
    /// (ad, uzantılar)
    pub suzgec: Option<(&'a str, &'a [&'a str])>,
    /// Pencerenin açılacağı klasör (Android'de kullanılmaz)
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub klasor: Option<PathBuf>,
}

#[cfg(desktop)]
fn pencere(i: &Istek) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().set_title(i.baslik);
    if let Some((ad, u)) = i.suzgec {
        d = d.add_filter(ad, u);
    }
    if let Some(k) = &i.klasor {
        d = d.set_directory(k);
    }
    d
}

/// Seçilen dosyalar; vazgeçilirse boş. `gecici`: Android'de kopyaların konacağı klasör.
#[cfg(desktop)]
pub fn sec(i: Istek, coklu: bool, _gecici: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(if coklu { pencere(&i).pick_files() } else { pencere(&i).pick_file().map(|p| vec![p]) }.unwrap_or_default())
}

/// Yer seçtirir, `yaz` ile dosyayı oluşturur. Kaydedilen yeri döner; vazgeçilirse `None`.
#[cfg(desktop)]
pub fn kaydet(i: Istek, ad: &str, yaz: impl FnOnce(&Path) -> Result<(), String>) -> Result<Option<String>, String> {
    let Some(mut p) = pencere(&i).set_file_name(ad).save_file() else { return Ok(None) };
    if let (None, Some((_, [u, ..]))) = (p.extension(), i.suzgec) {
        p.set_extension(u);
    }
    yaz(&p)?;
    Ok(Some(p.to_string_lossy().into()))
}

#[cfg(target_os = "android")]
pub fn sec(i: Istek, coklu: bool, gecici: &Path) -> Result<Vec<PathBuf>, String> {
    let r = crate::android::cagir("dosya_sec", serde_json::json!({ "coklu": coklu, "hedef": gecici.to_string_lossy() }))?;
    let v: Vec<PathBuf> = r.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(PathBuf::from).collect()).unwrap_or_default();
    // Android'in seçicisi uzantıya göre süzemez: yanlış seçilen dosya burada geri çevrilir.
    if let Some((_, u)) = i.suzgec {
        let uygun = |p: &PathBuf| p.extension().is_some_and(|e| u.iter().any(|x| e.eq_ignore_ascii_case(x)));
        if let Some(p) = v.iter().find(|p| !uygun(p)) {
            let ad = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            v.iter().for_each(|p| gecici_sil(p));
            let u: Vec<String> = u.iter().map(|x| format!(".{x}")).collect();
            return Err(format!("{}: {ad} ({})", i.baslik, u.join(", ")));
        }
    }
    Ok(v)
}

#[cfg(target_os = "android")]
pub fn kaydet(_: Istek, ad: &str, yaz: impl FnOnce(&Path) -> Result<(), String>) -> Result<Option<String>, String> {
    use serde_json::json;
    let Some(uri) = crate::android::cagir("belge_yeri", json!({ "ad": ad }))?.as_str().map(String::from) else { return Ok(None) };
    let g = std::env::temp_dir().join(format!("kaydet-{:016x}", u64::from_be_bytes(mokoko::keyring::random_bytes::<8>())));
    let r = yaz(&g).and_then(|_| crate::android::cagir("belge_yaz", json!({ "uri": uri, "yol": g.to_string_lossy() })));
    let _ = std::fs::remove_file(&g);
    r.map(|a| Some(a.as_str().unwrap_or(ad).to_string()))
}

/// `sec` ile gelen dosyayla iş bitti: Android'deki geçici kopya silinir. Bilgisayarda kullanıcının dosyasıdır, dokunulmaz.
pub fn gecici_sil(_p: &Path) {
    #[cfg(target_os = "android")]
    if let Some(d) = _p.parent() {
        let _ = std::fs::remove_file(_p);
        let _ = std::fs::remove_dir(d);
    }
}
