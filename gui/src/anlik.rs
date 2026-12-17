//! Anlık ekran görüntüsü (varsayılan F12) ve ekran kaydı (varsayılan F10). Görüşmedeyken (sohbet kullanılabilirken)
//! çalışan genel kısayollardır: GOS arka planda ya da bir oyun öndeyken de basılabilir. Görüntü alınınca ya da kayıt
//! bitince o ekranın sağ altında kısa süre "Paylaş / Sil" penceresi çıkar. Seçim yapılmazsa ya da "Sil"e basılırsa dosya
//! silinir; "Paylaş"ta görüşmenin sohbetine gönderilir ve bilgisayarda kalır: programın bulunduğu klasördeki
//! "Kayıtlar" klasöründe (oraya yazılamazsa Resimler / Videolar\Ghost of 50cr4735). Ghost modunda iz kalmasın diye
//! görüşme bitince silinen geçici klasörde durur. Kayıt sürerken ekranın sağ üstünde bir işaret durur. Bu
//! pencereler ekran görüntüsüne, kayda ve yayına girmez.
//!
//! Kısayollar yalnızca görüşme sürerken alınır; görüşme dışında tuşlar başka programlarındır. Önce Windows'un
//! `RegisterHotKey`'i denenir (tuş yalnızca GOS'a gelir). Alınamayan tuş (F12'yi Windows hata ayıklayıcılara ayırır;
//! ya da başka bir program almıştır) alt düzey klavye kancasıyla dinlenir: tuş yutulmaz, öndeki program da görür.
//! Windows, GOS'un kendi penceresi öndeyken bu kancayı çağırmıyor; o durumda tuşu GOS'un pencereleri yakalayıp
//! `kisayol_tus` ile bildirir (app.js, izle.js). İki yol birden tetiklenirse tekrar süzgeci birini yok sayar.

use crate::{chat_of, AppState, Olay};
use mokoko::chat;
use mokoko::video::anlik;
use mokoko::video::kayit::{Kayit, KayitSonuc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowDisplayAffinity, SetWindowPos, SetWindowsHookExW, ShowWindow,
    UnhookWindowsHookEx, HHOOK, HWND_TOPMOST, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE, SWP_NOACTIVATE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
    WDA_EXCLUDEFROMCAPTURE, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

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
    /// Kısayol iş parçacığı ve tuşları yeniden kaydetme istekleri (yanıt: hangi tuşlar alınabildi)
    tid: u32,
    istekler: Mutex<Vec<mpsc::Sender<[bool; 2]>>>,
}

static DURUM: OnceLock<Durum> = OnceLock::new();
/// Kancayla dinlenen tuşlar: `vk | değiştirici << 16`, 0 = yok (kanca işlevi kilitsiz okusun)
static KANCA_TUS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// Basılı tutulan kanca tuşları (bit i): tuş tekrarı yeniden tetiklemesin
static BASILI: AtomicU32 = AtomicU32::new(0);
/// Kurulu kanca (yalnızca kısayol iş parçacığı dokunur)
static KANCA: AtomicIsize = AtomicIsize::new(0);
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
    let (tx, rx) = mpsc::channel();
    let t = std::thread::Builder::new().name("gos-kisayol".into()).spawn(move || unsafe {
        let mut m = MSG::default();
        // İletim kuyruğu ilk Peek'te oluşur: ondan önce gönderilen istek kaybolurdu.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = tx.send(GetCurrentThreadId());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                WM_HOTKEY => basildi(m.wParam.0),
                WM_APP => tuslari_kaydet(),
                _ => {}
            }
        }
    });
    let Ok(tid) = t.map_err(|e| e.to_string()).and_then(|_| rx.recv().map_err(|e| e.to_string())) else { return };
    let varsayilan = [Some(Tus { vk: 0x7B, degistirici: 0 }), Some(Tus { vk: 0x79, degistirici: 0 })]; // F12, F10
    let _ = DURUM.set(Durum {
        app: app.clone(),
        tuslar: Mutex::new(varsayilan),
        gorusmede: AtomicBool::new(false),
        kayit: Mutex::new(None),
        kayit_sira: AtomicU32::new(0),
        bekleyen: Mutex::new(None),
        cekiliyor: AtomicBool::new(false),
        tid,
        istekler: Mutex::new(Vec::new()),
    });
}

/// Kısayol iş parçacığında: tuşları bırakıp görüşmedeyse yeniden alır; `RegisterHotKey` ile alınamayanlar için klavye
/// kancası kurulur. Dönen değer: tuş dinlenebiliyor mu (kanca kurulamazsa false).
fn tuslari_kaydet() {
    let Some(d) = durum() else { return };
    let tuslar = *d.tuslar.lock().unwrap();
    let gorusmede = d.gorusmede.load(Ordering::SeqCst);
    let mut sonuc = [true; 2];
    let mut kanca_gerek = false;
    for (i, t) in tuslar.iter().enumerate() {
        let id = i as i32 + 1;
        KANCA_TUS[i].store(0, Ordering::SeqCst);
        unsafe {
            let _ = UnregisterHotKey(None, id);
        }
        let Some(t) = t else { continue };
        if !gorusmede {
            continue;
        }
        let alindi = unsafe { RegisterHotKey(None, id, HOT_KEY_MODIFIERS(t.degistirici & 0xF) | MOD_NOREPEAT, t.vk).is_ok() };
        if !alindi {
            KANCA_TUS[i].store(t.vk & 0xFF | (t.degistirici & 0xF) << 16, Ordering::SeqCst);
            kanca_gerek = true;
        }
    }
    BASILI.store(0, Ordering::SeqCst);
    let kurulu = KANCA.load(Ordering::SeqCst);
    if kanca_gerek && kurulu == 0 {
        let k = unsafe { GetModuleHandleW(None).and_then(|m| SetWindowsHookExW(WH_KEYBOARD_LL, Some(kanca), Some(m.into()), 0)) };
        match k {
            Ok(h) => KANCA.store(h.0 as isize, Ordering::SeqCst),
            Err(_) => {
                for i in 0..2 {
                    if KANCA_TUS[i].swap(0, Ordering::SeqCst) != 0 {
                        sonuc[i] = false;
                    }
                }
            }
        }
    } else if !kanca_gerek && kurulu != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(kurulu as *mut _));
        }
        KANCA.store(0, Ordering::SeqCst);
    }
    for tx in d.istekler.lock().unwrap().drain(..) {
        let _ = tx.send(sonuc);
    }
}

/// Alt düzey klavye kancası (kısayol iş parçacığının ileti döngüsünde çalışır; hızlı dönmeli). Tuşu yutmaz.
unsafe extern "system" fn kanca(kod: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if kod >= 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let ileti = w.0 as u32;
        let asagi = ileti == WM_KEYDOWN || ileti == WM_SYSKEYDOWN;
        let yukari = ileti == WM_KEYUP || ileti == WM_SYSKEYUP;
        for i in 0..2 {
            let t = KANCA_TUS[i].load(Ordering::Relaxed);
            if t == 0 || t & 0xFF != k.vkCode {
                continue;
            }
            let bit = 1 << i;
            if yukari {
                BASILI.fetch_and(!bit, Ordering::Relaxed);
            } else if asagi && BASILI.fetch_or(bit, Ordering::Relaxed) & bit == 0 && degistiriciler() == t >> 16 {
                basildi(i + 1);
            }
        }
    }
    CallNextHookEx(None, kod, w, l)
}

/// Şu an basılı değiştiriciler (1 Alt, 2 Ctrl, 4 Shift, 8 Win)
fn degistiriciler() -> u32 {
    let b = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) } < 0;
    (b(VK_MENU.0) as u32) | (b(VK_CONTROL.0) as u32) << 1 | (b(VK_SHIFT.0) as u32) << 2 | ((b(VK_LWIN.0) || b(VK_RWIN.0)) as u32) << 3
}

/// Tuşları kısayol iş parçacığında yeniden kaydettirir; hangilerinin alınabildiğini döner.
fn yeniden_kaydet(d: &Durum) -> [bool; 2] {
    let (tx, rx) = mpsc::channel();
    d.istekler.lock().unwrap().push(tx);
    unsafe {
        let _ = PostThreadMessageW(d.tid, WM_APP, Default::default(), Default::default());
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or([false; 2])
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

/// GOS'un bir penceresinde tuşa basıldı (pencere öndeyken kanca çağrılmadığı için). Yalnızca kancayla dinlenen
/// kısayolları tetikler: `RegisterHotKey` ile alınan tuş zaten pencereye ulaşmaz.
#[tauri::command]
pub fn kisayol_tus(vk: u32, degistirici: u32) {
    let t = vk & 0xFF | (degistirici & 0xF) << 16;
    for i in 0..2 {
        if vk != 0 && KANCA_TUS[i].load(Ordering::SeqCst) == t {
            basildi(i + 1);
        }
    }
}

/// Kancayla dinlenen kısayollar (izleyici penceresi bunlara basılınca `kisayol_tus` çağırır)
#[tauri::command]
pub fn kisayollar() -> [Option<Tus>; 2] {
    std::array::from_fn(|i| {
        let t = KANCA_TUS[i].load(Ordering::SeqCst);
        (t != 0).then_some(Tus { vk: t & 0xFF, degistirici: t >> 16 })
    })
}

// ── Ayarlar ve görüşme ───────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct KisayolDurum {
    /// Tuş alınabildi (ya da kapalı); false: başka bir program kullanıyor
    goruntu: bool,
    kayit: bool,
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
        Ok(KisayolDurum { goruntu: g, kayit: k })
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
/// (Windows'un bilinen klasörleri; OneDrive'a ya da başka sürücüye taşınmış olabilir), "Ghost of 50cr4735" alt klasörüne.
fn kalici_klasor(tur: Tur) -> Result<PathBuf, String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT};
    let id = if tur == Tur::Video { &FOLDERID_Videos } else { &FOLDERID_Pictures };
    let kok = unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.message())?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        PathBuf::from(s.map_err(|e| e.to_string())?)
    };
    let dir = kok.join("Ghost of 50cr4735");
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

/// "Ekran görüntüsü 2026-12-17 14.03.22" (yerel saat; sohbette bu adla görünür)
fn dosya_adi(tur: Tur) -> String {
    let t = unsafe { GetLocalTime() };
    let ad = match tur {
        Tur::Goruntu => crate::metin(["Ekran görüntüsü", "Screenshot", "Bildschirmfoto", "Снимок экрана", "截图"]),
        Tur::Video => crate::metin(["Ekran kaydı", "Screen recording", "Bildschirmaufnahme", "Запись экрана", "屏幕录制"]),
    };
    format!("{ad} {:04}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn goruntu_al(d: &'static Durum) {
    let sonuc = (|| -> Result<(), String> {
        let ekran = anlik::on_ekran()?;
        let yol = klasor(d)?.join(format!("{}.jpg", dosya_adi(Tur::Goruntu)));
        anlik::ekran_goruntusu(&yol)?;
        let boyut = std::fs::metadata(&yol).map(|m| m.len()).unwrap_or(0);
        let etiket = format!("anlik-{}", SIRA.fetch_add(1, Ordering::Relaxed));
        let b = Bekleyen { tur: Tur::Goruntu, onizleme: Some(yol.clone()), yol, sure_ms: 0, boyut, etiket };
        if let Err(b) = goster(d, b, ekran.hmonitor) {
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
            let hm = kayit.ekran.hmonitor;
            *k = Some((sira, kayit));
            drop(k);
            isaret_ac(d, hm);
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
        let hm = anlik::on_ekran().map(|m| m.hmonitor).unwrap_or(0);
        if let Err(b) = goster(d, b, hm) {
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

/// Ekranın çalışma alanı (görev çubuğu hariç, fiziksel piksel)
fn calisma_alani(hm: isize) -> Option<RECT> {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(hm as *mut _), &mut mi).as_bool() }.then_some(mi.rcWork)
}

/// Pencereyi oyunun odağını almadan gösterir; ekran görüntüsüne, kayda ve yayına girmez.
fn yerlestir_goster(w: &WebviewWindow, hm: isize, sag_alt: bool) {
    let Ok(h) = w.hwnd() else { return };
    let hwnd = HWND(h.0);
    let boyut = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((300, 200));
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        if let Some(r) = calisma_alani(hm) {
            let x = r.right - boyut.0 - KENAR;
            let y = if sag_alt { r.bottom - boyut.1 - KENAR } else { r.top + KENAR };
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            // Farklı ölçekli ekrana taşınınca boyut değişebilir: bir kez daha yerine otur.
            if let Ok(s) = w.outer_size() {
                let (bw, bh) = (s.width as i32, s.height as i32);
                if (bw, bh) != boyut {
                    let y = if sag_alt { r.bottom - bh - KENAR } else { r.top + KENAR };
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), r.right - bw - KENAR, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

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
    // Ana pencereyle aynı WebView2 süreci
    if let Some(a) = d.app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        b = b.additional_browser_args(&a);
    }
    b.build().map_err(|e| e.to_string())
}

/// Paylaş / Sil penceresini açar; önceki bekleyen varsa (seçim yapılmadan yenisi alındı) o silinir.
/// Görüşme bittiyse bekleyeni geri verir (çağıran siler).
fn goster(d: &Durum, b: Bekleyen, hm: isize) -> Result<(), Bekleyen> {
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
        Ok(w) => yerlestir_goster(&w, hm, true),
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

fn isaret_ac(d: &Durum, hm: isize) {
    match pencere(d, ISARET_ETIKET, r#"{"tur":"kayit"}"#.into(), ISARET) {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
            yerlestir_goster(&w, hm, false);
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
        match chat_of(&st).and_then(|c| c.send_file(&yol)) {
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

