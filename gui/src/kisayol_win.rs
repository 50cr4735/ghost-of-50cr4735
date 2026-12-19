//! `anlik.rs`in Windows'a özgü bölümü: genel kısayollar, pencerenin yeri, klasörler.
//!
//! Önce `RegisterHotKey` denenir (tuş yalnızca GOS'a gelir). Alınamayan tuş (F12'yi Windows hata ayıklayıcılara
//! ayırır; ya da başka bir program almıştır) alt düzey klavye kancasıyla dinlenir: tuş yutulmaz, öndeki program da
//! görür. Windows, GOS'un kendi penceresi öndeyken bu kancayı çağırmıyor; o durumda tuşu GOS'un pencereleri bildirir.

use super::{basildi, Tur, Tus, KENAR};
use mokoko::video::anlik;
use mokoko::video::gpu::Monitor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::WebviewWindow;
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

/// Kısayol iş parçacığı ve tuşları yeniden kaydetme istekleri (yanıt: hangi tuşlar alınabildi)
static TID: AtomicU32 = AtomicU32::new(0);
static ISTEKLER: Mutex<Vec<([Option<Tus>; 2], mpsc::Sender<[bool; 2]>)>> = Mutex::new(Vec::new());
/// Kancayla dinlenen tuşlar: `vk | değiştirici << 16`, 0 = yok (kanca işlevi kilitsiz okusun)
static KANCA_TUS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// Basılı tutulan kanca tuşları (bit i): tuş tekrarı yeniden tetiklemesin
static BASILI: AtomicU32 = AtomicU32::new(0);
/// Kurulu kanca (yalnızca kısayol iş parçacığı dokunur)
static KANCA: AtomicIsize = AtomicIsize::new(0);

/// Kısayol iş parçacığını başlatır.
pub fn baslat() -> bool {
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
    let Ok(tid) = t.map_err(|e| e.to_string()).and_then(|_| rx.recv().map_err(|e| e.to_string())) else { return false };
    TID.store(tid, Ordering::SeqCst);
    true
}

/// Verilen tuşları alır (görüşme dışında hepsi `None`); hangileri alınabildi?
pub fn kaydet(tuslar: [Option<Tus>; 2]) -> [bool; 2] {
    let (tx, rx) = mpsc::channel();
    ISTEKLER.lock().unwrap().push((tuslar, tx));
    unsafe {
        let _ = PostThreadMessageW(TID.load(Ordering::SeqCst), WM_APP, Default::default(), Default::default());
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or([false; 2])
}

/// Kancayla dinlenen kısayollar: GOS'un penceresi öndeyken kanca çağrılmadığı için pencere bildirir.
pub fn pencereden() -> [Option<Tus>; 2] {
    std::array::from_fn(|i| {
        let t = KANCA_TUS[i].load(Ordering::SeqCst);
        (t != 0).then_some(Tus { vk: t & 0xFF, degistirici: t >> 16 })
    })
}

/// Kısayollar GOS arka plandayken de çalışıyor mu?
pub fn genel() -> bool {
    true
}

/// Kısayol iş parçacığında: tuşları bırakıp son istenenleri alır; `RegisterHotKey` ile alınamayanlar için klavye
/// kancası kurulur. Dönen değer: tuş dinlenebiliyor mu (kanca kurulamazsa false).
fn tuslari_kaydet() {
    let istekler: Vec<_> = ISTEKLER.lock().unwrap().drain(..).collect();
    let Some((tuslar, _)) = istekler.last() else { return };
    let mut sonuc = [true; 2];
    let mut kanca_gerek = false;
    for (i, t) in tuslar.iter().enumerate() {
        let id = i as i32 + 1;
        KANCA_TUS[i].store(0, Ordering::SeqCst);
        unsafe {
            let _ = UnregisterHotKey(None, id);
        }
        let Some(t) = t else { continue };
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
    for (_, tx) in &istekler {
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

pub fn yerel_saat() -> [u32; 6] {
    let t = unsafe { GetLocalTime() };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond].map(u32::from)
}

/// Resimler ya da Videolar (Windows'un bilinen klasörleri; OneDrive'a ya da başka sürücüye taşınmış olabilir)
pub fn kullanici_klasoru(tur: Tur) -> Result<PathBuf, String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT};
    let id = if tur == Tur::Video { &FOLDERID_Videos } else { &FOLDERID_Pictures };
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.message())?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(PathBuf::from(s.map_err(|e| e.to_string())?))
    }
}

/// Ekranın kimliği (`HMONITOR`; 0: bilinmiyor)
pub type Ekran = Option<isize>;

pub fn on_ekran() -> Ekran {
    anlik::on_ekran().ok().map(|m| m.hmonitor)
}

/// Kayıt işaretinin ekranı (kayda girmez: `WDA_EXCLUDEFROMCAPTURE`)
pub fn isaret_yeri(kaydedilen: &Monitor) -> Ekran {
    Some(kaydedilen.hmonitor)
}

/// Ekranın çalışma alanı (görev çubuğu hariç, fiziksel piksel)
fn calisma_alani(hm: isize) -> Option<RECT> {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(hm as *mut _), &mut mi).as_bool() }.then_some(mi.rcWork)
}

/// Pencereyi oyunun odağını almadan gösterir; ekran görüntüsüne, kayda ve yayına girmez.
pub fn yerlestir_goster(w: &WebviewWindow, ekran: &Ekran, sag_alt: bool) {
    let hm = ekran.unwrap_or(0);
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
