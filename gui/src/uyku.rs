//! Pencere tepsideyken ya da simge durumundayken WebView2'yi uyutma: sayfa çizilmez, işlemleri durur, bellek
//! hedefi "düşük"e iner (Windows belleği geri alabilir). WebView2 simge durumunu kendisi fark etmez: sayfa görünür
//! sanıp çizmeye devam eder. Görüşme, sesler, dosya aktarımı ve yayın Rust tarafındadır; uykudan etkilenmez.
//! `MOKOKO_UYKU=0` kapatır.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2_19, ICoreWebView2_3, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use webview2_com::TrySuspendCompletedHandler;
use windows::core::Interface;

/// Her gizleme/gösterme bunu artırır: araya gösterme girdiyse bekleyen uyutma vazgeçer.
static SIRA: AtomicU32 = AtomicU32::new(0);
/// Bellek hedefi "düşük"e indirildi: gösterilirken yalnızca o zaman "normal"e döndürülür (açılışta WebView2'ye dokunulmaz).
static DUSUK: AtomicBool = AtomicBool::new(false);
/// Sayfa gizlendiğini öğrenip müziği ve yoklamayı durdursun; pencereyi hemen geri açan beklemesin.
const GECIKME: Duration = Duration::from_secs(2);

/// Açılışta gizli başlayan sayfa önce yüklenip ayarlarını uygulasın.
const ACILIS: Duration = Duration::from_secs(20);

/// Pencere gizlendi: kısa süre sonra hâlâ gizliyse uyut.
pub fn gizlendi(app: &AppHandle) {
    uyut(app, GECIKME);
}

/// Ana pencere simge durumuna küçültüldü (`true`) ya da geri açıldı. Yalnızca durum değişince iş yapar.
pub fn kucultuldu(w: &WebviewWindow, kucuk: bool) {
    static KUCUK: AtomicBool = AtomicBool::new(false);
    if KUCUK.swap(kucuk, Ordering::SeqCst) == kucuk {
        return;
    }
    if kucuk {
        uyut(w.app_handle(), GECIKME);
    } else {
        gosteriliyor(w);
    }
}

/// Yayın izleme penceresi simge durumuna küçültüldü ya da geri açıldı: küçükken kareler çizilmez (çözücü sürer,
/// açılınca görüntü hemen gelir). Uyutulmaz: kareleri çeken döngü durursa çözücü geride kalır.
pub fn izleyici_kucultuldu(w: &WebviewWindow, kucuk: bool) {
    let _ = w.with_webview(move |p| unsafe {
        let _ = p.controller().SetIsVisible(!kucuk);
    });
}

/// Bellek hedefi (WebView2 1.0.2210+; eskisinde bir şey yapmaz)
unsafe fn bellek(c: &ICoreWebView2Controller, d: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
    if let Ok(v) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>()) {
        let _ = v.SetMemoryUsageTargetLevel(d);
    }
}

/// Uygulama Windows ile birlikte, pencere göstermeden başladı.
pub fn arkada_basladi(app: &AppHandle) {
    uyut(app, ACILIS);
}

fn uyut(app: &AppHandle, gecikme: Duration) {
    let sira = SIRA.fetch_add(1, Ordering::SeqCst) + 1;
    if std::env::var_os("MOKOKO_UYKU").is_some_and(|v| v == "0") {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(gecikme);
        let Some(w) = app.get_webview_window("main") else { return };
        let _ = w.with_webview(move |p| {
            // Ana iş parçacığı: gösterme de burada çalıştığından araya giremez.
            if SIRA.load(Ordering::SeqCst) != sira {
                return;
            }
            let c = p.controller();
            unsafe {
                // Uyutmak için önce görünmez olmalı. Olmazsa (eski WebView2 sürümü) uygulama eskisi gibi çalışır.
                let _ = c.SetIsVisible(false);
                bellek(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                DUSUK.store(true, Ordering::SeqCst);
                if let Ok(v) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_3>()) {
                    let _ = v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
                }
            }
        });
    });
}

/// Pencere gösterilecek: uyandır.
pub fn gosteriliyor(w: &WebviewWindow) {
    SIRA.fetch_add(1, Ordering::SeqCst);
    let _ = w.with_webview(|p| {
        let c = p.controller();
        unsafe {
            if let Ok(v) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_3>()) {
                let _ = v.Resume();
            }
            if DUSUK.swap(false, Ordering::SeqCst) {
                bellek(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
            let _ = c.SetIsVisible(true);
        }
    });
}
