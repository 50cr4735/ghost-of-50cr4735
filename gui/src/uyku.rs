//! Pencere tepsideyken WebView2'yi uyutma: sayfanın işlemleri durur, Windows belleğini geri alabilir.
//! Görüşme, sesler, dosya aktarımı ve yayın Rust tarafındadır; uykudan etkilenmez.
//! `MOKOKO_UYKU=0` kapatır.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
use webview2_com::TrySuspendCompletedHandler;
use windows::core::Interface;

/// Her gizleme/gösterme bunu artırır: araya gösterme girdiyse bekleyen uyutma vazgeçer.
static SIRA: AtomicU32 = AtomicU32::new(0);
/// Sayfa gizlendiğini öğrenip müziği ve yoklamayı durdursun; pencereyi hemen geri açan beklemesin.
const GECIKME: Duration = Duration::from_secs(2);

/// Açılışta gizli başlayan sayfa önce yüklenip ayarlarını uygulasın.
const ACILIS: Duration = Duration::from_secs(20);

/// Pencere gizlendi: kısa süre sonra hâlâ gizliyse uyut.
pub fn gizlendi(app: &AppHandle) {
    uyut(app, GECIKME);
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
            let _ = c.SetIsVisible(true);
        }
    });
}
