//! Ekipler, uygulama tarafı: bilgilerin şifreli saklanması, çalma penceresi ve zil, arayüz komutları.
//!
//! Her şey Rust'ta yürür: pencere tepsideyken sayfa uyur ama çağrı yine çalar. Arayüze yalnızca "bir şey değişti"
//! denir (`ekip` olayı); o da `ekip_durum` ile son durumu alır.

use crate::{blocking, metin};
use mokoko::cue::Cue;
use mokoko::ekip::{AramaDurum, EkipDurum, Ekipler, GelenBilgi, Kayit, Olay};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[derive(Serialize, Deserialize, Default)]
struct Dosya {
    #[serde(default)]
    ad: String,
    #[serde(default)]
    rahatsiz: bool,
    /// Ekipte görünen küçük görsel (WebP)
    #[serde(default)]
    gorsel: Vec<u8>,
    #[serde(default)]
    ekipler: Vec<Kayit>,
}

#[derive(Serialize, Clone)]
struct Bildirim {
    /// "katildi" | "ayrildi" | "cevapsiz"
    tur: &'static str,
    ad: String,
    ekip: String,
}

pub struct Yonetici {
    ekipler: Ekipler,
    yol: PathBuf,
    /// Ad, rahatsız etme ve görsel (ekiplerin kendisi `ekipler`'dedir). Dosya bu kilit altında yazılır.
    tercih: Mutex<Dosya>,
    /// Ghost modu: ekip bağlantısı kapalı kalır
    ghost: AtomicBool,
    baglanti: Mutex<()>,
    /// Kabul edilen çağrının ekibi: arayüz görüşmeye girer
    girilecek: Mutex<Option<String>>,
    bildirim: Mutex<Vec<Bildirim>>,
    /// Açık çalma penceresi
    pencere: Mutex<Option<String>>,
}

fn yonetici(app: &AppHandle) -> Result<Arc<Yonetici>, String> {
    app.try_state::<Arc<Yonetici>>().map(|y| y.inner().clone()).ok_or_else(|| "Ekipler açılamadı".into())
}

// ── Saklama: yalnızca bu Windows hesabı açabilir (DPAPI) ─────────────────────

#[cfg(windows)]
fn dpapi(veri: &[u8], sifrele: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let giris = CRYPT_INTEGER_BLOB { cbData: veri.len() as u32, pbData: veri.as_ptr() as *mut u8 };
    let mut cikis = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let r = if sifrele {
            CryptProtectData(&giris, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut cikis)
        } else {
            CryptUnprotectData(&giris, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut cikis)
        };
        r.ok()?;
        let v = std::slice::from_raw_parts(cikis.pbData, cikis.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(cikis.pbData.cast())));
        Some(v)
    }
}

#[cfg(not(windows))]
fn dpapi(_: &[u8], _: bool) -> Option<Vec<u8>> {
    None
}

fn oku(yol: &std::path::Path) -> Dosya {
    let Ok(ham) = std::fs::read(yol) else { return Dosya::default() };
    match dpapi(&ham, false).and_then(|v| serde_json::from_slice(&v).ok()) {
        Some(d) => d,
        None => {
            // Açılamayan dosyanın üstüne yazma (ör. başka Windows hesabından kopyalanmış)
            let _ = std::fs::rename(yol, yol.with_extension("bozuk"));
            Dosya::default()
        }
    }
}

impl Yonetici {
    fn kaydet(&self) {
        let mut t = self.tercih.lock().unwrap();
        t.ekipler = self.ekipler.kayitlar();
        let sonuc = serde_json::to_vec(&*t).ok().and_then(|v| dpapi(&v, true)).ok_or_else(|| "şifrelenemedi".to_string()).and_then(|v| {
            let gecici = self.yol.with_extension("yeni");
            if let Some(d) = self.yol.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            std::fs::write(&gecici, v).and_then(|_| std::fs::rename(&gecici, &self.yol)).map_err(|e| e.to_string())
        });
        if let Err(e) = sonuc {
            eprintln!("Ekipler kaydedilemedi: {e}");
        }
    }

    /// Bağlantıyı seçili moda uydurur: Ghost'ta kapalı, Normal'de açık.
    fn baglantiyi_uydur(&self) {
        let _g = self.baglanti.lock().unwrap();
        if self.ghost.load(Ordering::SeqCst) {
            self.ekipler.kes();
        } else {
            self.ekipler.baglan();
        }
    }

    fn zil(&self) {
        let caldiriyor = || {
            self.ekipler.liste().iter().flat_map(|e| &e.uyeler).any(|u| matches!(u.arama, Some(AramaDurum::Araniyor | AramaDurum::Caliyor)))
        };
        crate::sesler::zil(if self.ekipler.gelen().is_some() {
            Some(Cue::Zil)
        } else if caldiriyor() {
            Some(Cue::Arama)
        } else {
            None
        });
    }
}

/// Uygulama açılırken: kayıtlı ekipler yüklenir ve (Normal modda) bağlanılır.
pub fn baslat(app: &AppHandle) {
    let Ok(dizin) = app.path().app_local_data_dir() else { return };
    let yol = dizin.join("ekipler.bin");
    let mut d = oku(&yol);
    let (tx, rx) = mpsc::channel::<Olay>();
    let ekipler = Ekipler::new(std::mem::take(&mut d.ekipler), Arc::new(move |o| drop(tx.send(o))));
    ekipler.ben(&d.ad, d.rahatsiz);
    ekipler.gorsel((!d.gorsel.is_empty()).then(|| Arc::new(d.gorsel.clone())));
    let y = Arc::new(Yonetici {
        ekipler,
        yol,
        tercih: Mutex::new(d),
        ghost: AtomicBool::new(false),
        baglanti: Mutex::new(()),
        girilecek: Mutex::new(None),
        bildirim: Mutex::new(vec![]),
        pencere: Mutex::new(None),
    });
    app.manage(y.clone());
    let a = app.clone();
    let y2 = y.clone();
    std::thread::spawn(move || {
        for o in rx {
            olay(&a, &y2, o);
        }
    });
    std::thread::spawn(move || y.baglantiyi_uydur());
}

fn olay(app: &AppHandle, y: &Yonetici, o: Olay) {
    let bildir = |tur, ad, ekip| {
        let mut b = y.bildirim.lock().unwrap();
        if b.len() < 20 {
            b.push(Bildirim { tur, ad, ekip });
        }
    };
    match o {
        Olay::Kaydet => return y.kaydet(),
        Olay::Liste => {}
        Olay::Katildi { ekip, ad } => bildir("katildi", ad, ekip),
        Olay::Ayrildi { ekip, ad } => bildir("ayrildi", ad, ekip),
        Olay::Calan(g) => pencere_ac(app, y, &g),
        Olay::CalanBitti { cevapsiz: false } => pencere_kapat(app, y),
        Olay::CalanBitti { cevapsiz: true } => {
            if ana_gorunur(app) {
                // Uygulama zaten ekranda: cevapsız çağrı ekip ekranında görünür
                pencere_kapat(app, y);
            } else if let Some(w) = pencere(app, y) {
                let _ = w.set_always_on_top(false);
                let _ = w.eval("window.CAGRI_BITTI=true;window.cevapsiz&&window.cevapsiz()");
            }
            tepsi_yazisi(app, true);
        }
    }
    y.zil();
    haber_ver(app);
}

fn ana_gorunur(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

/// Arayüze "durumu yeniden al" der. Gizliyken gerek yok: gösterilince kendisi alır.
fn haber_ver(app: &AppHandle) {
    if ana_gorunur(app) {
        let _ = app.emit_to("main", "ekip", ());
    }
}

/// Simgenin üstüne gelince görünen yazı
pub fn tepsi_yazisi(app: &AppHandle, cevapsiz: bool) {
    if let Some(t) = app.tray_by_id("ana") {
        let _ = t.set_tooltip(Some(if cevapsiz {
            metin(["GOS · Cevapsız çağrın var", "GOS · You have a missed call", "GOS · Du hast einen verpassten Anruf", "GOS · Пропущенный вызов"])
        } else {
            "Ghost of 50cr4735"
        }));
    }
}

// ── Çalma penceresi ──────────────────────────────────────────────────────────

const GENISLIK: f64 = 340.0;
const YUKSEKLIK: f64 = 148.0;
const KENAR: f64 = 14.0;

fn pencere(app: &AppHandle, y: &Yonetici) -> Option<WebviewWindow> {
    let l = y.pencere.lock().unwrap().clone()?;
    app.get_webview_window(&l)
}

fn pencere_kapat(app: &AppHandle, y: &Yonetici) {
    let w = pencere(app, y);
    *y.pencere.lock().unwrap() = None;
    if let Some(w) = w {
        let _ = w.destroy();
    }
}

/// Sağ altta, oyunun klavyesini ve odağını almadan açılır.
fn pencere_ac(app: &AppHandle, y: &Yonetici, g: &GelenBilgi) {
    static SIRA: AtomicU32 = AtomicU32::new(0);
    pencere_kapat(app, y);
    let etiket = format!("cagri-{}", SIRA.fetch_add(1, Ordering::Relaxed));
    let bilgi = serde_json::to_string(g).unwrap_or_else(|_| "{}".into());
    let mut b = WebviewWindowBuilder::new(app, &etiket, WebviewUrl::App("cagri.html".into()))
        .title("Ghost of 50cr4735")
        .inner_size(GENISLIK, YUKSEKLIK)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(12, 18, 30, 255))
        .initialization_script(format!("window.CAGRI={bilgi};"));
    // Sonradan `show()` pencereyi etkinleştirip oyunun odağını alırdı: baştan yerinde ve görünür oluşturulur.
    if let Ok(Some(m)) = app.primary_monitor() {
        let (s, a) = (m.scale_factor(), m.work_area());
        b = b.position(
            (a.position.x as f64 + a.size.width as f64) / s - GENISLIK - KENAR,
            (a.position.y as f64 + a.size.height as f64) / s - YUKSEKLIK - KENAR,
        );
    }
    // Aynı tarayıcı seçenekleri: ana pencereyle aynı WebView2 sürecini (ve dil ayarını) paylaşır.
    if let Some(a) = app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        b = b.additional_browser_args(&a);
    }
    match b.build() {
        Ok(_) => *y.pencere.lock().unwrap() = Some(etiket),
        Err(e) => eprintln!("Çalma penceresi açılamadı: {e}"),
    }
}

/// Çalma penceresindeki "Aç" / "Reddet"
#[tauri::command]
pub async fn cagri_yanit(app: AppHandle, cagri: String, ac: bool) -> Result<(), String> {
    blocking(move || {
        let y = yonetici(&app)?;
        if let Some(ekip) = y.ekipler.yanitla(&cagri, ac) {
            *y.girilecek.lock().unwrap() = Some(ekip);
            crate::pencereyi_goster(&app);
            haber_ver(&app);
        }
        Ok(())
    })
    .await
}

/// "Cevapsız çağrı" bildirimi: kapat ya da uygulamayı göster
#[tauri::command]
pub async fn cagri_kapat(app: AppHandle, goster: bool) -> Result<(), String> {
    blocking(move || {
        pencere_kapat(&app, &*yonetici(&app)?);
        if goster {
            crate::pencereyi_goster(&app);
        } else {
            tepsi_yazisi(&app, false);
        }
        Ok(())
    })
    .await
}

// ── Uygulamanın geri kalanından ──────────────────────────────────────────────

/// Görüşme başladı ya da bitti. `oda`: ekibin görüşmesiyse o ekip.
pub fn gorusme(app: &AppHandle, gorusmede: bool, oda: Option<&str>) {
    if let Ok(y) = yonetici(app) {
        y.ekipler.gorusme(gorusmede, oda);
    }
}

pub fn ghost(app: &AppHandle, acik: bool) {
    if let Ok(y) = yonetici(app) {
        y.ghost.store(acik, Ordering::SeqCst);
        y.baglantiyi_uydur();
    }
}

/// Ekibin görüşme odası: adı ve anahtarları
pub fn oda(app: &AppHandle, id: &str) -> Result<(String, mokoko::crypto::RoomKeys), String> {
    let y = yonetici(app)?;
    if y.ghost.load(Ordering::SeqCst) {
        return Err("Ekipler Ghost modunda kullanılamaz.".into());
    }
    y.ekipler.oda(id).ok_or_else(|| "Ekip bulunamadı".into())
}

/// Uygulama kapanıyor: ekiptekilere çevrimdışı görün.
pub fn kapat(app: &AppHandle) {
    if let Ok(y) = yonetici(app) {
        y.ekipler.stop();
    }
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Durum {
    ekipler: Vec<EkipDurum>,
    rahatsiz: bool,
    girilecek: Option<String>,
    bildirimler: Vec<Bildirim>,
}

#[tauri::command]
pub fn ekip_durum(app: AppHandle) -> Result<Durum, String> {
    let y = yonetici(&app)?;
    let rahatsiz = y.tercih.lock().unwrap().rahatsiz;
    let girilecek = y.girilecek.lock().unwrap().take();
    let bildirimler = std::mem::take(&mut *y.bildirim.lock().unwrap());
    Ok(Durum { ekipler: y.ekipler.liste(), rahatsiz, girilecek, bildirimler })
}

#[tauri::command]
pub async fn ekip_kur(app: AppHandle, ad: String) -> Result<String, String> {
    blocking(move || yonetici(&app)?.ekipler.kur(&ad)).await
}

#[tauri::command]
pub async fn ekip_katil(app: AppHandle, kod: String) -> Result<String, String> {
    blocking(move || yonetici(&app)?.ekipler.katil(&kod)).await
}

#[tauri::command]
pub async fn ekip_ayril(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.ekipler.ayril(&id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_kod(app: AppHandle, id: String) -> Result<String, String> {
    yonetici(&app)?.ekipler.kod(&id).ok_or_else(|| "Ekip bulunamadı".into())
}

/// Ekiptekilerin gördüğü ad ve "rahatsız etme" (verilmezse değişmez)
#[tauri::command]
pub async fn ekip_ben(app: AppHandle, ad: Option<String>, rahatsiz: Option<bool>) -> Result<(), String> {
    blocking(move || {
        let y = yonetici(&app)?;
        {
            let mut t = y.tercih.lock().unwrap();
            let (yeni_ad, yeni_r) = (ad.unwrap_or_else(|| t.ad.clone()), rahatsiz.unwrap_or(t.rahatsiz));
            if yeni_ad == t.ad && yeni_r == t.rahatsiz {
                return Ok(());
            }
            (t.ad, t.rahatsiz) = (yeni_ad, yeni_r);
            y.ekipler.ben(&t.ad, t.rahatsiz);
        }
        y.kaydet();
        haber_ver(&app);
        Ok(())
    })
    .await
}

/// Ekipte görünen küçük görsel (ham WebP; boş: kaldır)
#[tauri::command]
pub async fn ekip_gorselim(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(b) = request.body() else { return Err("Görsel verisi gelmedi".into()) };
    if !b.is_empty() && (b.len() > mokoko::ekip::GORSEL_EN_COK || mokoko::portre::webp_boyut(b).is_none()) {
        return Err("Bu görsel kullanılamadı".into());
    }
    let b = b.clone();
    blocking(move || {
        let y = yonetici(&app)?;
        {
            let mut t = y.tercih.lock().unwrap();
            if t.gorsel == b {
                return Ok(());
            }
            t.gorsel = b.clone();
        }
        y.ekipler.gorsel((!b.is_empty()).then(|| Arc::new(b)));
        y.kaydet();
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_gorsel(app: AppHandle, id: String, uye: String) -> Result<Response, String> {
    let g = yonetici(&app)?.ekipler.uye_gorsel(&id, &uye).ok_or("Görsel yok")?;
    Ok(Response::new(g.to_vec()))
}

/// Üyeyi (verilmezse çevrimiçi herkesi) çaldırır
#[tauri::command]
pub async fn ekip_cal(app: AppHandle, id: String, uye: Option<String>) -> Result<usize, String> {
    blocking(move || yonetici(&app)?.ekipler.cal(&id, uye.as_deref())).await
}

#[tauri::command]
pub async fn ekip_iptal(app: AppHandle, id: String, uye: Option<String>) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.ekipler.iptal(Some((&id, uye.as_deref())));
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_cevapsiz_sil(app: AppHandle, id: String) -> Result<(), String> {
    yonetici(&app)?.ekipler.cevapsiz_sil(&id);
    Ok(())
}

/// Mod değişti. Ghost'ta ekip sunucularıyla bağlantı tamamen kesilir.
#[tauri::command]
pub async fn ekip_ghost(app: AppHandle, acik: bool) -> Result<(), String> {
    blocking(move || {
        ghost(&app, acik);
        Ok(())
    })
    .await
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn saklama() {
        let yol = std::env::temp_dir().join(format!("gos-ekip-{}.bin", std::process::id()));
        let d = Dosya { ad: "Ayla".into(), rahatsiz: true, gorsel: vec![1, 2, 3], ekipler: vec![] };
        let sifreli = dpapi(&serde_json::to_vec(&d).unwrap(), true).unwrap();
        assert!(!sifreli.windows(4).any(|w| w == b"Ayla"), "düz metin kaldı");
        std::fs::write(&yol, &sifreli).unwrap();
        let o = oku(&yol);
        assert_eq!((o.ad.as_str(), o.rahatsiz, o.gorsel), ("Ayla", true, vec![1, 2, 3]));
        // Bozuk dosya kenara alınır, silinmez
        std::fs::write(&yol, b"bozuk").unwrap();
        assert!(oku(&yol).ad.is_empty());
        assert!(!yol.exists() && yol.with_extension("bozuk").exists());
        let _ = std::fs::remove_file(yol.with_extension("bozuk"));
    }
}
