//! Telefonda ekran görüntüsü ve ekran kaydı (yakalama: `gui/android/…/Ekran.kt`, `Kayit.kt`). Tuş yoktur: görüntü, süren
//! görüşmenin bildirimindeki düğmeyle alınır (o an hangi uygulama açıksa onun görüntüsü), kayıt görüşme ekranından
//! başlatılır. Alınanlar "Paylaş / Sil" seçilene kadar bekler: GOS ekrandaysa sayfa sorar, değilse bildirim. Seçilmeyenler
//! görüşme bitince silinir. Paylaşılan dosya telefonda da kalır: İndirilenler\Ghost of 50cr4735\Kayıtlar; Ghost modunda
//! iz kalmasın diye görüşme bitince silinen geçici klasörde durur.

use crate::{android, anlik_ayar, chat_of, metin, AppState, Olay};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

struct Bekleyen {
    no: u32,
    video: bool,
    yol: PathBuf,
    onizleme: Option<PathBuf>,
    sure_ms: u64,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static GORUSMEDE: AtomicBool = AtomicBool::new(false);
static KAYIT: Mutex<Option<Instant>> = Mutex::new(None);
static BEKLEYEN: Mutex<Vec<Bekleyen>> = Mutex::new(Vec::new());
static SIRA: AtomicU32 = AtomicU32::new(1);

pub fn baslat(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Görüşme başladı ya da bitti. Bitince kayıt durur, paylaşılmayanlar silinir (sohbet artık yok).
pub fn gorusme(gorusmede: bool) {
    if GORUSMEDE.swap(gorusmede, Ordering::SeqCst) == gorusmede || gorusmede {
        return;
    }
    if KAYIT.lock().unwrap().take().is_some() {
        let _ = android::cagir("kayit_durdur", json!({}));
    }
    let v = std::mem::take(&mut *BEKLEYEN.lock().unwrap());
    v.iter().for_each(sil);
}

fn sil(b: &Bekleyen) {
    let _ = std::fs::remove_file(&b.yol);
    if let Some(o) = &b.onizleme {
        let _ = std::fs::remove_file(o);
    }
    let _ = android::cagir("anlik_sil", json!({ "no": b.no }));
}

fn soyle(tur: &'static str, mesaj: String) {
    if let Some(a) = APP.get() {
        a.state::<AppState>().events.lock().unwrap().push(Olay { tur, mesaj });
    }
}

/// Sayfa kaydın ve bekleyenlerin son durumunu `anlik_durum` ile sorar.
fn haber() {
    if let Some(a) = APP.get() {
        let _ = a.emit_to("main", "anlik", ());
    }
}

fn ad(video: bool) -> &'static str {
    if video {
        metin(["Ekran kaydı", "Screen recording", "Bildschirmaufnahme", "Запись экрана", "屏幕录制"])
    } else {
        metin(["Ekran görüntüsü", "Screenshot", "Bildschirmfoto", "Снимок экрана", "截图"])
    }
}

/// "Ekran görüntüsü 2026-12-17 14.03.22" (sohbette bu adla görünür)
fn dosya_adi(video: bool) -> Result<String, String> {
    let zaman = android::cagir("simdi", json!({}))?;
    Ok(format!("{} {}", ad(video), zaman.as_str().unwrap_or_default()))
}

fn klasor() -> Result<PathBuf, String> {
    let d = crate::gonderilen(&APP.get().ok_or("Yok")?.state::<AppState>());
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

/// Dosyayı klasöre taşır (aynı ad varsa " (2)" eklenir). Ortak klasör başka bölümde olduğundan kopyalamak gerekebilir.
fn tasi(kaynak: &Path, dir: &Path, ad: &str, uzanti: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let hedef = (1..)
        .map(|n| dir.join(if n == 1 { format!("{ad}.{uzanti}") } else { format!("{ad} ({n}).{uzanti}") }))
        .find(|p| !p.exists())
        .unwrap();
    if std::fs::rename(kaynak, &hedef).is_err() {
        if let Err(e) = std::fs::copy(kaynak, &hedef) {
            let _ = std::fs::remove_file(&hedef);
            return Err(e.to_string());
        }
        let _ = std::fs::remove_file(kaynak);
    }
    Ok(hedef)
}

fn uzantisi(y: &Path) -> String {
    y.extension().unwrap_or_default().to_string_lossy().into_owned()
}

/// Yeni görüntü ya da kayıt: GOS ekrandaysa sayfa sorar, değilse bildirim.
fn ekle(video: bool, yol: PathBuf, onizleme: Option<PathBuf>, sure_ms: u64) {
    let b = Bekleyen { no: SIRA.fetch_add(1, Ordering::Relaxed), video, yol, onizleme, sure_ms };
    if !GORUSMEDE.load(Ordering::SeqCst) {
        return sil(&b);
    }
    let no = b.no;
    BEKLEYEN.lock().unwrap().push(b);
    haber();
    if !android::gorunur() {
        let _ = android::cagir("anlik_bildir", json!({
            "no": no,
            "baslik": ad(video),
            "metin": metin(["Sohbete gönderilsin mi?", "Send it to the chat?", "In den Chat senden?", "Отправить в чат?", "发送到聊天？"]),
        }));
    }
}

/// Bildirimdeki "Ekran görüntüsü" (Kotlin görüntüyü aldı ya da alamadı)
pub fn goruntu_geldi(v: &Value) {
    let sonuc = (|| {
        if let Some(h) = v["hata"].as_str() {
            return Err(h.to_string());
        }
        let y = Path::new(v["yol"].as_str().unwrap_or_default());
        tasi(y, &klasor()?, &dosya_adi(false)?, &uzantisi(y))
    })();
    match sonuc {
        Ok(y) => ekle(false, y.clone(), Some(y), 0),
        Err(e) => soyle("uyari", format!("Ekran görüntüsü alınamadı: {e}")),
    }
}

/// Kayıt durduruldu, sınıra geldi ya da yakalama bitti; dosya tamam.
pub fn kayit_bitti(v: &Value) {
    KAYIT.lock().unwrap().take();
    if let Some(h) = v["hata"].as_str() {
        soyle("uyari", format!("Ekran kaydı durdu: {h}"));
        return haber();
    }
    match v["neden"].as_str() {
        Some("sinir") => soyle("uyari", "Ekran kaydı dosya sınırına (8 GB) geldiği için durdu.".into()),
        Some("yer") => soyle("uyari", "Telefonda yer kalmadığı için ekran kaydı durdu.".into()),
        _ => {}
    }
    let y = |k: &str| PathBuf::from(v[k].as_str().unwrap_or_default());
    ekle(true, y("yol"), Some(y("onizleme")).filter(|p| p.exists()), v["sure_ms"].as_u64().unwrap_or(0));
}

/// GOS öne geldi: bundan sonra sayfa sorar.
pub fn gorundu() {
    let v: Vec<u32> = BEKLEYEN.lock().unwrap().iter().map(|b| b.no).collect();
    for no in v {
        let _ = android::cagir("anlik_sil", json!({ "no": no }));
    }
}

pub fn kayit_durdur() -> Result<(), String> {
    android::cagir("kayit_durdur", json!({})).map(drop)
}

/// "Paylaş" ya da "Sil" (sayfadan ya da bildirimden)
pub fn sec(no: u32, paylas: bool) {
    let b = {
        let mut v = BEKLEYEN.lock().unwrap();
        v.iter().position(|b| b.no == no).map(|i| v.remove(i))
    };
    let _ = android::cagir("anlik_sil", json!({ "no": no }));
    let Some(b) = b else { return };
    haber();
    if !paylas {
        return sil(&b);
    }
    if let (true, Some(o)) = (b.video, &b.onizleme) {
        let _ = std::fs::remove_file(o);
    }
    let Some(app) = APP.get() else { return };
    let st = app.state::<AppState>();
    let mut yol = b.yol.clone();
    if !st.inner.lock().unwrap().ghost {
        let ad = yol.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let sonuc = android::depo_izni().and_then(|_| tasi(&b.yol, &mokoko::chat::default_dir().join("Kayıtlar"), &ad, &uzantisi(&b.yol)));
        match sonuc {
            Ok(y) => {
                let _ = android::cagir("tara", json!({ "yol": y.to_string_lossy() }));
                yol = y;
            }
            Err(e) => soyle("uyari", format!("Dosya kalıcı klasöre taşınamadı ({e}); görüşme bitince silinecek.")),
        }
    }
    match chat_of(&st).and_then(|c| c.send_file(&yol, !st.bilgili.load(Ordering::Relaxed)).map_err(|e| e.to_string())) {
        Ok(()) if yol != b.yol => soyle("bilgi", "Kaydedildi: İndirilenler/Ghost of 50cr4735/Kayıtlar".into()),
        Ok(()) => {}
        Err(e) => soyle("uyari", format!("Paylaşılamadı: {e}")),
    }
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct BekleyenBilgi {
    no: u32,
    video: bool,
    sure_ms: u64,
    boyut: u64,
    onizleme: bool,
}

#[derive(Serialize)]
pub struct AnlikDurum {
    /// Süren kaydın süresi (ms)
    kayit: Option<u64>,
    bekleyen: Vec<BekleyenBilgi>,
}

#[tauri::command]
pub fn anlik_durum() -> AnlikDurum {
    AnlikDurum {
        kayit: KAYIT.lock().unwrap().map(|t| t.elapsed().as_millis() as u64),
        bekleyen: BEKLEYEN.lock().unwrap().iter().map(|b| BekleyenBilgi {
            no: b.no,
            video: b.video,
            sure_ms: b.sure_ms,
            boyut: std::fs::metadata(&b.yol).map_or(0, |m| m.len()),
            onizleme: b.onizleme.is_some(),
        }).collect(),
    }
}

/// Kaydı başlatır (gerekirse Android izin sorar) ya da bitirir.
#[tauri::command]
pub async fn anlik_kayit(ac: bool) -> Result<(), String> {
    crate::blocking(move || {
        if !ac {
            return kayit_durdur();
        }
        if !GORUSMEDE.load(Ordering::SeqCst) {
            return Err("Görüşme yok".into());
        }
        let (dir, ad, ayar) = (klasor()?, dosya_adi(true)?, anlik_ayar::kayit());
        *KAYIT.lock().unwrap() = Some(Instant::now());
        let r = android::cagir("kayit_baslat", json!({
            "yol": dir.join(format!("{ad}.mp4")).to_string_lossy(),
            "onizleme": dir.join(format!("{ad}.onizleme.jpg")).to_string_lossy(),
            "en_cok": mokoko::chat::MAX_FILE - (256 << 20),
            "boy": ayar.boy,
            "fps": ayar.fps,
            "kbps": ayar.kbps,
            "ses": ayar.ses,
        }));
        let mut k = KAYIT.lock().unwrap();
        if let Err(e) = r {
            *k = None;
            return Err(e);
        }
        if k.is_some() {
            *k = Some(Instant::now()); // izin sorusunda geçen süre sayılmaz
        }
        drop(k);
        if !GORUSMEDE.load(Ordering::SeqCst) {
            // İzin sorulurken görüşme bitti
            KAYIT.lock().unwrap().take();
            return kayit_durdur();
        }
        haber();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn anlik_onizleme(no: u32) -> Result<tauri::ipc::Response, String> {
    crate::blocking(move || {
        let yol = BEKLEYEN.lock().unwrap().iter().find(|b| b.no == no).and_then(|b| b.onizleme.clone()).ok_or("Önizleme yok")?;
        std::fs::read(&yol).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn anlik_sec(no: u32, paylas: bool) -> Result<(), String> {
    crate::blocking(move || {
        sec(no, paylas);
        Ok(())
    })
    .await
}

// Bilgisayardaki kısayolların komutları: telefonda tuş yoktur.

#[tauri::command]
pub fn kisayol_ayarla() -> Result<(), String> {
    Err("Kısayollar başlatılamadı".into())
}

#[tauri::command]
pub fn kisayol_tus() {}

#[tauri::command]
pub fn kisayollar() -> [Option<()>; 2] {
    [None; 2]
}
