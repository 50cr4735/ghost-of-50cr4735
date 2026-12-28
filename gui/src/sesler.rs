//! Uygulama sesleri: katılma/ayrılma/mesaj gibi olaylarda ve arayüzden istenince çalar.
//!
//! Görüşme sürerken ses, görüşmenin hoparlör karışımına eklenir (seçili kulaklıktan çıkar ve pencere
//! tepsideyken de duyulur). Görüşme yokken kısa bir hoparlör akışı açılıp kapanır.

use mokoko::chat::Chat;
use mokoko::cue::{self, Cue};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bildirim sesleri açık mı (arayüzdeki ayar)
static ACIK: AtomicBool = AtomicBool::new(true);
/// Sohbet şu an ekranda mı (görünüyorsa mesaj sesi çalmaz)
static SOHBET_GORUNUYOR: AtomicBool = AtomicBool::new(false);
/// Görüşme dışında çalarken kullanılacak çıkış cihazı
static CIKIS: Mutex<Option<String>> = Mutex::new(None);
/// Aynı ses art arda gelince (ör. odaya girince herkes için "katıldı") üst üste binmesin
static SON: Mutex<Vec<(Cue, Instant)>> = Mutex::new(Vec::new());
/// Görüşme dışında aynı anda açık hoparlör akışı sayısı
static TEK_BASINA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_os = "android")]
pub fn acik() -> bool {
    ACIK.load(Ordering::Relaxed)
}

pub fn cal(c: Cue) {
    if !ACIK.load(Ordering::Relaxed) {
        return;
    }
    {
        let mut son = SON.lock().unwrap();
        let now = Instant::now();
        son.retain(|(_, t)| now.duration_since(*t) < Duration::from_millis(400));
        if son.iter().any(|(k, _)| *k == c) {
            return;
        }
        son.push((c, now));
    }
    pcm_cal(cue::samples(c));
}

/// Görüşme dışında kullanılacak çıkış cihazı
pub fn cikis() -> Option<String> {
    CIKIS.lock().unwrap().clone()
}

/// Kısa bir sesi (48 kHz, tek kanal) çalar.
pub fn pcm_cal(pcm: Arc<[f32]>) {
    if cue::enqueue(pcm.clone()) {
        return;
    }
    if TEK_BASINA.fetch_add(1, Ordering::Relaxed) >= 2 {
        TEK_BASINA.fetch_sub(1, Ordering::Relaxed);
        return;
    }
    let cihaz = cikis();
    std::thread::spawn(move || {
        if let Err(e) = cue::play_standalone(&pcm, cihaz.as_deref()) {
            eprintln!("Uygulama sesi çalınamadı: {e}");
        }
        TEK_BASINA.fetch_sub(1, Ordering::Relaxed);
    });
}

/// Motor olayları: odada katılma/ayrılma; bire bir görüşmede bağlanma/kopma.
pub fn katildi(oda: bool) {
    cal(if oda { Cue::Katildi } else { Cue::Baglandi });
}
pub fn ayrildi(oda: bool) {
    cal(if oda { Cue::Ayrildi } else { Cue::Koptu });
}

/// Sohbete "mesaj geldi" sesini bağlar.
pub fn sohbet(c: Chat) -> Chat {
    c.set_on_incoming(Arc::new(|| {
        if !SOHBET_GORUNUYOR.load(Ordering::Relaxed) {
            cal(Cue::Mesaj);
            #[cfg(target_os = "android")]
            crate::android::sohbet_mesaji();
        }
    }));
    c
}

/// Süren zil: (çalınacak ses, iş parçacığı çalışıyor mu)
static ZIL: Mutex<(Option<Cue>, bool)> = Mutex::new((None, false));
/// Zilin bir turu bu kadar sürer (ses + sessizlik).
const ZIL_TUR: Duration = Duration::from_millis(2600);

/// Zili başlatır, değiştirir ya da (None) susturur. Bildirim sesleri kapalıysa çalmaz.
pub fn zil(c: Option<Cue>) {
    let mut z = ZIL.lock().unwrap();
    z.0 = c;
    if c.is_none() || z.1 {
        return;
    }
    z.1 = true;
    std::thread::spawn(|| loop {
        let c = {
            let mut z = ZIL.lock().unwrap();
            match z.0 {
                Some(c) => c,
                None => {
                    z.1 = false;
                    return;
                }
            }
        };
        let bas = Instant::now();
        cal(c);
        while bas.elapsed() < ZIL_TUR && ZIL.lock().unwrap().0 == Some(c) {
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

#[tauri::command]
pub fn ses_cal(ad: String) -> Result<(), String> {
    let c = Cue::from_name(&ad).ok_or_else(|| format!("Bilinmeyen ses: {ad}"))?;
    cal(c);
    Ok(())
}

/// Sayfa olmadan başlarken kayıtlı ayar
#[cfg(target_os = "android")]
pub fn acik_ayarla(acik: bool) {
    ACIK.store(acik, Ordering::Relaxed);
}

#[tauri::command]
pub fn ses_ayar(acik: bool, cikis: Option<String>) {
    ACIK.store(acik, Ordering::Relaxed);
    *CIKIS.lock().unwrap() = cikis.filter(|s| !s.is_empty());
}

#[tauri::command]
pub fn sohbet_gorunuyor(acik: bool) {
    SOHBET_GORUNUYOR.store(acik, Ordering::Relaxed);
}
