//! Paylaşılabilecek pencereler: listeleme, pencerenin ekranı ve sesinin hangi işlemden geldiği.

use super::gpu::{monitors, wide, Monitor};
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetShellWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Paylaşılabilecek bir pencere.
#[derive(Clone, Debug)]
pub struct Pencere {
    pub hwnd: isize,
    /// Pencerenin sahibi. Pencere kapanıp aynı numara başka programa verilirse yanlış pencere paylaşılmasın diye tutulur.
    pub pid: u32,
    pub baslik: String,
    /// Program dosyasının adı (".exe"siz)
    pub program: String,
    /// Simge durumunda: Windows bu hâldeyken görüntü vermez
    pub simge: bool,
    pub monitor: Monitor,
}

/// Ne yayınlanacak
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kaynak {
    /// Ekran numarası
    Ekran(usize),
    Pencere { hwnd: isize, pid: u32 },
}

fn h(hwnd: isize) -> HWND {
    HWND(hwnd as *mut _)
}

fn pid_of(w: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
    pid
}

fn sinif(w: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(w, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}

unsafe extern "system" fn topla(w: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HWND>)).push(w);
    BOOL(1)
}

/// Mağaza uygulamalarının penceresi Windows'un "ApplicationFrameHost" işlemine aittir; asıl program içteki penceredir.
fn asil_pid(w: HWND) -> u32 {
    let pid = pid_of(w);
    if sinif(w) == "ApplicationFrameWindow" {
        let mut v: Vec<HWND> = Vec::new();
        let _ = unsafe { EnumChildWindows(Some(w), Some(topla), LPARAM(&mut v as *mut _ as isize)) };
        if let Some(p) = v.into_iter().map(pid_of).find(|p| *p != 0 && *p != pid) {
            return p;
        }
    }
    pid
}

fn program_adi(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        let yol = String::from_utf16_lossy(&b[..n as usize]);
        std::path::Path::new(&yol).file_stem().map(|s| s.to_string_lossy().into_owned())
    }
}

/// Bu pencere paylaşma listesine girer mi?
fn uygun(w: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(w).as_bool() || w == GetShellWindow() || pid_of(w) == GetCurrentProcessId() {
            return false;
        }
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        // "Gizlenmiş" (cloaked): başka sanal masaüstünde ya da arka planda bekleyen mağaza uygulaması.
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut gizli as *mut _ as *mut _, 4);
        if gizli != 0 {
            return false;
        }
    }
    boyut(w.0 as isize).is_none_or(|(en, boy)| en >= 64 && boy >= 64)
}

/// Pencerenin ekrandaki boyutu (gölgesi hariç); simge durumundaysa yok.
pub fn boyut(hwnd: isize) -> Option<(i32, i32)> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(h(hwnd)).as_bool() {
            return None;
        }
        let _ = DwmGetWindowAttribute(h(hwnd), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
    }
    Some((r.right - r.left, r.bottom - r.top))
}

/// Açık pencereler (en üstteki önce). Kendi pencerelerimiz listeye girmez.
pub fn pencereler() -> Result<Vec<Pencere>, String> {
    let ekranlar = monitors()?;
    let mut v: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(topla), LPARAM(&mut v as *mut _ as isize)) };
    let mut out = Vec::new();
    for w in v {
        if !uygun(w) {
            continue;
        }
        let mut b = [0u16; 256];
        let n = unsafe { GetWindowTextW(w, &mut b) }.max(0) as usize;
        let baslik = wide(&b[..n]).trim().to_string();
        if baslik.is_empty() {
            continue;
        }
        let hm = unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
        let Some(monitor) = ekranlar.iter().find(|m| m.hmonitor == hm).or(ekranlar.first()).cloned() else { continue };
        out.push(Pencere {
            hwnd: w.0 as isize,
            pid: pid_of(w),
            baslik,
            program: program_adi(asil_pid(w)).unwrap_or_default(),
            simge: unsafe { IsIconic(w) }.as_bool(),
            monitor,
        });
    }
    Ok(out)
}

/// Pencere hâlâ açık ve aynı programa mı ait?
pub fn acik(hwnd: isize, pid: u32) -> bool {
    unsafe { IsWindow(Some(h(hwnd))) }.as_bool() && pid_of(h(hwnd)) == pid
}

fn baslangic(pid: u32) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let r = GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u);
        let _ = CloseHandle(p);
        r.ok()?;
        Some((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
    }
}

/// `pid`, bu uygulamayı (doğrudan ya da dolaylı) başlatan işlem mi?
fn bizi_baslatan(pid: u32) -> bool {
    let mut ebeveyn = std::collections::HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            ebeveyn.insert(e.th32ProcessID, e.th32ParentProcessID);
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    let mut p = unsafe { GetCurrentProcessId() };
    for _ in 0..32 {
        let Some(&ust) = ebeveyn.get(&p) else { return false };
        // Kapanan işlemin numarası başkasına verilmiş olabilir: gerçek ebeveyn çocuğundan önce başlamıştır.
        if ust == 0 || matches!((baslangic(ust), baslangic(p)), (Some(a), Some(b)) if a > b) {
            return false;
        }
        if ust == pid {
            return true;
        }
        p = ust;
    }
    false
}

/// Pencerenin sesi hangi işlemden (ve alt işlemlerinden) yakalanmalı?
/// Windows sesi "işlem ve altındakiler" olarak verir. Dosya Gezgini'nin altında hemen her program (bizimki de)
/// çalıştığından onun ve bizi başlatan programın sesi paylaşılmaz: yoksa ilgisiz sesler ve görüşme de giderdi.
pub fn ses_pid(hwnd: isize) -> Result<u32, String> {
    let pid = asil_pid(h(hwnd));
    if pid == 0 || program_adi(pid).is_some_and(|a| a.eq_ignore_ascii_case("explorer")) || bizi_baslatan(pid) {
        return Err("Bu programın sesi ayrı alınamıyor".into());
    }
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn listele() {
        for p in pencereler().unwrap() {
            println!("{:>8x} pid {} {} simge={} ses={:?} {} Hz", p.hwnd, p.pid, p.program, p.simge, ses_pid(p.hwnd), p.monitor.refresh);
            assert!(acik(p.hwnd, p.pid) && !acik(p.hwnd, p.pid + 1));
        }
    }

    #[test]
    fn bizi_baslatan_bulunur() {
        // cargo test → test exe'si: kendimiz değil, ama ebeveynimiz "başlatan"dır.
        assert!(!bizi_baslatan(unsafe { GetCurrentProcessId() }));
        assert!(!bizi_baslatan(0xFFFF_FFF0));
    }
}
