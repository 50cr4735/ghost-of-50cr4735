//! Anlık ekran görüntüsü (varsayılan F12) ve ekran kaydı (varsayılan F10). Görüşmedeyken (sohbet kullanılabilirken)
//! çalışan genel kısayollardır: GOS arka planda ya da bir oyun öndeyken de basılabilir. Görüntü alınınca ya da kayıt
//! bitince o ekranın sağ altında kısa süre "Paylaş / Sil" penceresi çıkar. Seçim yapılmazsa ya da "Sil"e basılırsa dosya
//! silinir; "Paylaş"ta görüşmenin sohbetine gönderilir ve bilgisayarda kalır: programın bulunduğu klasördeki
//! "Kayıtlar" klasöründe (oraya yazılamazsa Resimler / Videolar\Ghost of 50cr4735). Ghost modunda iz kalmasın diye
//! görüşme bitince silinen geçici klasörde durur. Kayıt sürerken ekranın sağ üstünde bir işaret durur. Bu
//! pencereler Windows'ta ekran görüntüsüne, kayda ve yayına girmez.
//!
//! Kısayollar yalnızca görüşme sürerken alınır; görüşme dışında tuşlar başka programlarındır. Nasıl alındıkları
//! sisteme özgüdür (`sistem`: kisayol_win.rs, kisayol_linux.rs). GOS'un kendi penceresi öndeyken gelmeyen tuşları
//! pencereler yakalayıp `kisayol_tus` ile bildirir (app.js, izle.js); iki yol birden tetiklenirse tekrar süzgeci
//! birini yok sayar.

use crate::{chat_of, AppState, Olay};
use mokoko::chat;
use mokoko::video::anlik;
use mokoko::video::gpu::Monitor;
use mokoko::video::kayit::{Kayit, KayitSonuc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Sisteme özgü bölüm
#[cfg(windows)]
#[path = "kisayol_win.rs"]
mod sistem;
#[cfg(target_os = "linux")]
#[path = "kisayol_linux.rs"]
mod sistem;

pub(crate) use sistem::yerel_saat;

/// Bir kısayol: Windows sanal tuş kodu ve değiştiriciler (1 Alt, 2 Ctrl, 4 Shift, 8 Win).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tus {
    pub vk: u32,
    #[serde(rename = "mod")]
    pub degistirici: u32,
}

const GORUNTU: usize = 0;
const KAYIT: usize = 1;
/// Paylaş / Sil penceresinin açık kalma süresi (sn); fare üstündeyken süre işlemez (anlik.js).
const SURE_GORUNTU: u32 = 10;
const SURE_VIDEO: u32 = 15;
/// Paylaş / Sil penceresi ve kayıt işareti (mantıksal piksel)
const PENCERE: (f64, f64) = (320.0, 252.0);
const ISARET: (f64, f64) = (132.0, 36.0);
const KENAR: i32 = 14;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tur {
    Goruntu,
    Video,
}

/// Paylaşılmayı bekleyen görüntü ya da kayıt
struct Bekleyen {
    tur: Tur,
    yol: PathBuf,
    /// Önizleme resmi (görüntüde dosyanın kendisi)
    onizleme: Option<PathBuf>,
    sure_ms: u64,
    boyut: u64,
    etiket: String,
}

struct Durum {
    app: AppHandle,
    tuslar: Mutex<[Option<Tus>; 2]>,
    gorusmede: AtomicBool,
    /// Süren kayıt (sırası: bitince yalnızca kendini temizlesin)
    kayit: Mutex<Option<(u32, Kayit)>>,
    kayit_sira: AtomicU32,
    bekleyen: Mutex<Option<Bekleyen>>,
    /// Ekran görüntüsü alınıyor (art arda basışlar birikmesin)
    cekiliyor: AtomicBool,
}

static DURUM: OnceLock<Durum> = OnceLock::new();
/// Her kısayolun son basılışı (ms, `BASLANGIC`tan beri): kanca ile pencere aynı basışı iki kez bildirmesin
static SON_BASIS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static BASLANGIC: OnceLock<Instant> = OnceLock::new();
const TEKRAR_MS: u64 = 400;
static SIRA: AtomicU32 = AtomicU32::new(0);

fn durum() -> Option<&'static Durum> {
    DURUM.get()
}

/// Uygulama açılırken: kısayol iş parçacığını başlatır (tuşlar görüşme başlayınca alınır).
pub fn baslat(app: &AppHandle) {
    if !sistem::baslat() {
        return;
    }
    let varsayilan = [Some(Tus { vk: 0x7B, degistirici: 0 }), Some(Tus { vk: 0x79, degistirici: 0 })]; // F12, F10
    let _ = DURUM.set(Durum {
        app: app.clone(),
        tuslar: Mutex::new(varsayilan),
        gorusmede: AtomicBool::new(false),
        kayit: Mutex::new(None),
        kayit_sira: AtomicU32::new(0),
        bekleyen: Mutex::new(None),
        cekiliyor: AtomicBool::new(false),
    });
}

/// Tuşları (görüşmedeyken) yeniden alır; hangilerinin alınabildiğini döner.
fn yeniden_kaydet(d: &Durum) -> [bool; 2] {
    let tuslar = *d.tuslar.lock().unwrap();
    sistem::kaydet(if d.gorusmede.load(Ordering::SeqCst) { tuslar } else { [None; 2] })
}

/// Kısayola basıldı (kısayol iş parçacığında): iş ayrı bir iş parçacığında yapılır, tuşlar beklemesin.
fn basildi(id: usize) {
    let Some(d) = durum() else { return };
    if !d.gorusmede.load(Ordering::SeqCst) {
        return;
    }
    let i = id.wrapping_sub(1);
    if i < 2 {
        let simdi = BASLANGIC.get_or_init(Instant::now).elapsed().as_millis() as u64 + TEKRAR_MS;
        if simdi.saturating_sub(SON_BASIS[i].swap(simdi, Ordering::SeqCst)) < TEKRAR_MS {
            return;
        }
    }
    match i {
        GORUNTU => {
            if !d.cekiliyor.swap(true, Ordering::SeqCst) {
                std::thread::spawn(move || {
                    goruntu_al(d);
                    d.cekiliyor.store(false, Ordering::SeqCst);
                });
            }
        }
        KAYIT => {
            std::thread::spawn(move || kayit_degistir(d));
        }
        _ => {}
    }
}

/// GOS'un bir penceresinde tuşa basıldı. Yalnızca pencerelerin bildirmesi gereken kısayolları tetikler: sistemin
/// doğrudan verdiği tuş pencereye zaten ulaşmaz.
#[tauri::command]
pub fn kisayol_tus(vk: u32, degistirici: u32) {
    for (i, t) in sistem::pencereden().into_iter().enumerate() {
        if t == Some(Tus { vk, degistirici }) {
            basildi(i + 1);
        }
    }
}

/// Pencerelerin bildirmesi gereken kısayollar (izleyici penceresi bunlara basılınca `kisayol_tus` çağırır)
#[tauri::command]
pub fn kisayollar() -> [Option<Tus>; 2] {
    sistem::pencereden()
}

// ── Ayarlar ve görüşme ───────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct KisayolDurum {
    /// Tuş alınabildi (ya da kapalı); false: başka bir program kullanıyor
    goruntu: bool,
    kayit: bool,
    /// GOS arka plandayken de çalışıyor
    genel: bool,
}

/// Arayüz açılışta ve ayar değişince bildirir. `None`: o kısayol kapalı.
#[tauri::command]
pub async fn kisayol_ayarla(goruntu: Option<Tus>, kayit: Option<Tus>) -> Result<KisayolDurum, String> {
    crate::blocking(move || {
        let d = durum().ok_or("Kısayollar başlatılamadı")?;
        if goruntu.is_some() && goruntu == kayit {
            return Err("İki kısayol aynı tuş olamaz.".into());
        }
        *d.tuslar.lock().unwrap() = [goruntu, kayit];
        let [g, k] = yeniden_kaydet(d);
        Ok(KisayolDurum { goruntu: g, kayit: k, genel: sistem::genel() })
    })
    .await
}

/// Görüşme başladı ya da bitti. Bitince süren kayıt ve paylaşılmamış görüntü silinir (sohbet artık yok).
pub fn gorusme(gorusmede: bool) {
    let Some(d) = durum() else { return };
    if d.gorusmede.swap(gorusmede, Ordering::SeqCst) == gorusmede {
        return;
    }
    let alinan = yeniden_kaydet(d);
    if gorusmede {
        let mesaj = [
            "Ekran görüntüsü kısayolu başka bir program tarafından kullanılıyor; ayarlardan başka bir tuş seç.",
            "Ekran kaydı kısayolu başka bir program tarafından kullanılıyor; ayarlardan başka bir tuş seç.",
        ];
        let tuslar = *d.tuslar.lock().unwrap();
        for i in 0..2 {
            if tuslar[i].is_some() && !alinan[i] {
                uyari(d, mesaj[i].into());
            }
        }
        return;
    }
    let k = d.kayit.lock().unwrap().take();
    if let Some((_, k)) = k {
        isaret_kapat(d);
        k.durdur(); // bitince işlevi görüşme bittiği için dosyayı siler
    }
    let b = d.bekleyen.lock().unwrap().take();
    if let Some(b) = b {
        pencereyi_kapat(d, &b.etiket);
        sil(&b);
    }
}

fn uyari(d: &Durum, mesaj: String) {
    d.app.state::<AppState>().events.lock().unwrap().push(Olay { tur: "uyari", mesaj });
}

fn bilgi(d: &Durum, mesaj: String) {
    d.app.state::<AppState>().events.lock().unwrap().push(Olay { tur: "bilgi", mesaj });
}

/// Paylaşılanların kalıcı yeri: programın (GOS.exe) bulunduğu klasörde "Kayıtlar".
fn program_klasoru() -> Result<PathBuf, String> {
    let exe = crate::guncelle::kendi_yolum().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("Programın klasörü bulunamadı")?.join("Kayıtlar");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Programın klasörüne yazılamazsa (örneğin Program Files): ekran görüntüleri Resimler'e, kayıtlar Videolar'a
/// (sistemdeki gerçek yerleri), "Ghost of 50cr4735" alt klasörüne.
fn kalici_klasor(tur: Tur) -> Result<PathBuf, String> {
    let dir = sistem::kullanici_klasoru(tur)?.join("Ghost of 50cr4735");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Dosyayı klasöre taşır (aynı ad varsa " (2)" eklenir); başka sürücüdeyse kopyalayıp siler.
fn tasi(kaynak: &std::path::Path, dir: &std::path::Path) -> Result<PathBuf, String> {
    let ad = kaynak.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let uzanti = kaynak.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    let mut hedef = dir.join(format!("{ad}{uzanti}"));
    let mut n = 2;
    while hedef.exists() {
        hedef = dir.join(format!("{ad} ({n}){uzanti}"));
        n += 1;
    }
    if std::fs::rename(kaynak, &hedef).is_err() {
        std::fs::copy(kaynak, &hedef).map_err(|e| {
            let _ = std::fs::remove_file(&hedef);
            e.to_string()
        })?;
        let _ = std::fs::remove_file(kaynak);
    }
    Ok(hedef)
}

// ── Görüntü ve kayıt ─────────────────────────────────────────────────────────

/// Dosyalar, yapıştırılan görsellerle aynı geçici klasöre konur (görüşme bitince silinir).
fn klasor(d: &Durum) -> Result<PathBuf, String> {
    let st = d.app.state::<AppState>();
    let ghost = st.inner.lock().unwrap().ghost_dir.clone();
    let dir = match ghost {
        Some(g) => g.join("gonderilen"),
        None => std::env::temp_dir().join("Ghost50cr4735").join("gonderilen"),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn ad(tur: Tur) -> &'static str {
    match tur {
        Tur::Goruntu => crate::metin(["Ekran görüntüsü", "Screenshot", "Bildschirmfoto", "Снимок экрана", "截图"]),
        Tur::Video => crate::metin(["Ekran kaydı", "Screen recording", "Bildschirmaufnahme", "Запись экрана", "屏幕录制"]),
    }
}

/// "Ekran görüntüsü 2026-12-17 14.03.22" (yerel saat; sohbette bu adla görünür)
fn dosya_adi(tur: Tur) -> String {
    let [yil, ay, gun, saat, dk, sn] = sistem::yerel_saat();
    format!("{} {yil:04}-{ay:02}-{gun:02} {saat:02}.{dk:02}.{sn:02}", ad(tur))
}

fn goruntu_al(d: &'static Durum) {
    let sonuc = (|| -> Result<(), String> {
        let ekran = sistem::on_ekran();
        let yol = klasor(d)?.join(format!("{}.jpg", dosya_adi(Tur::Goruntu)));
        anlik::ekran_goruntusu(&yol)?;
        let boyut = std::fs::metadata(&yol).map(|m| m.len()).unwrap_or(0);
        let etiket = format!("anlik-{}", SIRA.fetch_add(1, Ordering::Relaxed));
        let b = Bekleyen { tur: Tur::Goruntu, onizleme: Some(yol.clone()), yol, sure_ms: 0, boyut, etiket };
        if let Err(b) = goster(d, b, &ekran) {
            sil(&b); // görüşme bu arada bitti
        }
        Ok(())
    })();
    if let Err(e) = sonuc {
        uyari(d, format!("Ekran görüntüsü alınamadı: {e}"));
    }
}

fn kayit_degistir(d: &'static Durum) {
    let mut k = d.kayit.lock().unwrap();
    if let Some((_, eski)) = k.take() {
        drop(k);
        isaret_kapat(d);
        eski.durdur(); // dosya tamamlanınca `kayit_bitti` paylaş penceresini açar
        return;
    }
    if !d.gorusmede.load(Ordering::SeqCst) {
        return;
    }
    let ad = dosya_adi(Tur::Video);
    let dir = match klasor(d) {
        Ok(x) => x,
        Err(e) => return uyari(d, format!("Kayıt başlatılamadı: {e}")),
    };
    let sira = d.kayit_sira.fetch_add(1, Ordering::Relaxed);
    let (yol, on) = (dir.join(format!("{ad}.mp4")), dir.join(format!("{ad}.onizleme.jpg")));
    // Sohbetin dosya sınırının biraz altında kendiliğinden biter
    match Kayit::baslat(yol, on, chat::MAX_FILE - (256 << 20), Box::new(move |s| kayit_bitti(d, sira, s))) {
        Ok(kayit) => {
            let ekran = kayit.ekran.clone();
            *k = Some((sira, kayit));
            drop(k);
            isaret_ac(d, &ekran);
        }
        Err(e) => {
            drop(k);
            uyari(d, format!("Kayıt başlatılamadı: {e}"));
        }
    }
}

/// Kayıt iş parçacığından çağrılır; o iş parçacığı beklemesin diye iş başka yerde yapılır.
fn kayit_bitti(d: &'static Durum, sira: u32, s: Result<KayitSonuc, String>) {
    std::thread::spawn(move || {
        // Kendiliğinden bittiyse (boyut sınırı, hata) hâlâ kayıtlı görünür: temizle.
        let kendi = {
            let mut k = d.kayit.lock().unwrap();
            if k.as_ref().is_some_and(|(n, _)| *n == sira) {
                k.take()
            } else {
                None
            }
        };
        if kendi.is_some() {
            isaret_kapat(d);
        }
        drop(kendi); // iş parçacığı zaten bitiyor
        let s = match s {
            Ok(s) => s,
            Err(e) => return uyari(d, format!("Ekran kaydı durdu: {e}")),
        };
        let b = Bekleyen {
            tur: Tur::Video,
            yol: s.yol.clone(),
            onizleme: s.onizleme.clone(),
            sure_ms: s.sure.as_millis() as u64,
            boyut: s.boyut,
            etiket: format!("anlik-{}", SIRA.fetch_add(1, Ordering::Relaxed)),
        };
        if !d.gorusmede.load(Ordering::SeqCst) {
            return sil(&b);
        }
        if s.sinirda {
            uyari(d, "Ekran kaydı dosya sınırına (8 GB) geldiği için durdu.".into());
        }
        if let Err(b) = goster(d, b, &sistem::on_ekran()) {
            sil(&b);
        }
    });
}

fn sil(b: &Bekleyen) {
    let _ = std::fs::remove_file(&b.yol);
    if let Some(o) = &b.onizleme {
        let _ = std::fs::remove_file(o);
    }
}

// ── Pencereler ───────────────────────────────────────────────────────────────

fn pencere(d: &Durum, etiket: &str, sayfa_bilgisi: String, boyut: (f64, f64)) -> Result<WebviewWindow, String> {
    let mut b = WebviewWindowBuilder::new(&d.app, etiket, WebviewUrl::App("anlik.html".into()))
        .title("Ghost of 50cr4735")
        .inner_size(boyut.0, boyut.1)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .shadow(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(12, 18, 30, 255))
        .initialization_script(format!("window.GOS_DIL='{}';window.ANLIK={sayfa_bilgisi};", crate::dil_kodu()));
    // Ana pencereyle aynı WebView2 süreci (Windows)
    if let Some(a) = d.app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        b = b.additional_browser_args(&a);
    }
    b.build().map_err(|e| e.to_string())
}

/// Paylaş / Sil penceresini açar; önceki bekleyen varsa (seçim yapılmadan yenisi alındı) o silinir.
/// Görüşme bittiyse bekleyeni geri verir (çağıran siler).
fn goster(d: &Durum, b: Bekleyen, ekran: &sistem::Ekran) -> Result<(), Bekleyen> {
    if !d.gorusmede.load(Ordering::SeqCst) {
        return Err(b);
    }
    let bilgi = serde_json::json!({
        "tur": b.tur,
        "sure_ms": b.sure_ms,
        "boyut": b.boyut,
        "sn": if b.tur == Tur::Video { SURE_VIDEO } else { SURE_GORUNTU },
        "onizleme": b.onizleme.is_some(),
    });
    let etiket = b.etiket.clone();
    let eski = d.bekleyen.lock().unwrap().replace(b);
    if let Some(e) = eski {
        pencereyi_kapat(d, &e.etiket);
        sil(&e);
    }
    match pencere(d, &etiket, bilgi.to_string(), PENCERE) {
        Ok(w) => sistem::yerlestir_goster(&w, ekran, true),
        Err(e) => {
            if let Some(b) = d.bekleyen.lock().unwrap().take() {
                sil(&b);
            }
            uyari(d, format!("Paylaşma penceresi açılamadı: {e}"));
        }
    }
    Ok(())
}

fn pencereyi_kapat(d: &Durum, etiket: &str) {
    if let Some(w) = d.app.get_webview_window(etiket) {
        let _ = w.destroy();
    }
}

const ISARET_ETIKET: &str = "kayit-isaret";

fn isaret_ac(d: &Durum, kaydedilen: &Monitor) {
    let yer = sistem::isaret_yeri(kaydedilen);
    if yer.is_none() {
        return bilgi(d, "Ekran kaydı başladı. Bitirmek için kısayola yeniden bas.".into());
    }
    match pencere(d, ISARET_ETIKET, r#"{"tur":"kayit"}"#.into(), ISARET) {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
            sistem::yerlestir_goster(&w, &yer, false);
        }
        Err(e) => eprintln!("Kayıt işareti açılamadı: {e}"),
    }
}

fn isaret_kapat(d: &Durum) {
    pencereyi_kapat(d, ISARET_ETIKET);
}

// ── Paylaş / Sil penceresinin komutları ──────────────────────────────────────

/// Bekleyen görüntünün ya da kaydın önizleme resmi (JPEG)
#[tauri::command]
pub async fn anlik_onizleme(window: WebviewWindow) -> Result<tauri::ipc::Response, String> {
    crate::blocking(move || {
        let d = durum().ok_or("Yok")?;
        let yol = {
            let b = d.bekleyen.lock().unwrap();
            b.as_ref().filter(|b| b.etiket == window.label()).and_then(|b| b.onizleme.clone()).ok_or("Önizleme yok")?
        };
        std::fs::read(&yol).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
    })
    .await
}

/// "Paylaş" (`paylas` = true) ya da "Sil" / süre doldu (false)
#[tauri::command]
pub async fn anlik_sec(window: WebviewWindow, paylas: bool) -> Result<(), String> {
    crate::blocking(move || {
        let d = durum().ok_or("Yok")?;
        let b = {
            let mut g = d.bekleyen.lock().unwrap();
            if g.as_ref().is_some_and(|b| b.etiket == window.label()) {
                g.take()
            } else {
                None
            }
        };
        let _ = window.destroy();
        let Some(b) = b else { return Ok(()) };
        if !paylas {
            sil(&b);
            return Ok(());
        }
        if b.tur == Tur::Video {
            if let Some(o) = &b.onizleme {
                let _ = std::fs::remove_file(o);
            }
        }
        // Paylaşılan dosya kalıcı klasöre taşınır (sohbet onu oradan sunar). Ghost'ta geçici klasörde kalır.
        let st = d.app.state::<AppState>();
        let ghost = st.inner.lock().unwrap().ghost_dir.is_some();
        let mut yol = b.yol.clone();
        if !ghost {
            let sonuc = program_klasoru()
                .and_then(|dir| tasi(&b.yol, &dir))
                .or_else(|_| kalici_klasor(b.tur).and_then(|dir| tasi(&b.yol, &dir)));
            match sonuc {
                Ok(y) => yol = y,
                Err(e) => uyari(d, format!("Dosya kalıcı klasöre taşınamadı ({e}); görüşme bitince silinecek.")),
            }
        }
        match chat_of(&st).and_then(|c| c.send_file(&yol, !st.bilgili.load(Ordering::Relaxed)).map_err(|e| e.to_string())) {
            Ok(()) if yol != b.yol => {
                let klasor = yol.parent().map(|p| p.display().to_string()).unwrap_or_default();
                bilgi(d, format!("Kaydedildi: {klasor}"));
            }
            Ok(()) => {}
            Err(e) => {
                if yol == b.yol {
                    let _ = std::fs::remove_file(&yol);
                }
                uyari(d, format!("Paylaşılamadı: {e}"));
            }
        }
        Ok(())
    })
    .await
}

