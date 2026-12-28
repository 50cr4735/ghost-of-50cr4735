//! Telefonun mikrofonu ve hoparlörü (AAudio, Android 9+). Sesin nereden çıkacağını (hoparlör, ahize, kulaklık,
//! Bluetooth) uygulama kabuğu seçer; burada aygıt seçilmez.

use super::{Giris, Kaynak, Koptu, Uc, UNDERRUNS};
use ndk::audio::{
    AudioCallbackResult, AudioContentType, AudioDirection, AudioError, AudioFormat, AudioInputPreset, AudioPerformanceMode, AudioStream, AudioStreamBuilder,
    AudioUsage,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

const HIZ: u32 = 48_000;

/// Görüşme sürüyor: sesler "arama" yolundan çıkar (ahize ve Bluetooth kulaklık kullanılabilir, ses tuşları arama sesini
/// değiştirir). Görüşme dışında (müzik, uyarı sesleri) "medya" yolu kullanılır.
pub static GORUSME: AtomicBool = AtomicBool::new(false);

/// Açık ses akışı; bırakılınca kapanır.
pub struct Akis(AudioStream);

impl Akis {
    pub fn play(&self) -> Result<(), String> {
        self.0.request_start().map_err(hata)
    }
}

fn hata(e: AudioError) -> String {
    match e {
        AudioError::Disconnected | AudioError::Unavailable | AudioError::NoFreeHandles => {
            "Ses cihazı kullanılamıyor: çıkarılmış ya da başka bir programda açık olabilir".into()
        }
        e => e.to_string(),
    }
}

/// Aygıt seçimi yok
pub fn device_names(_input: bool) -> (Vec<String>, Option<String>) {
    (vec![], None)
}

fn yol() -> AudioUsage {
    if GORUSME.load(Ordering::Relaxed) { AudioUsage::VoiceCommunication } else { AudioUsage::Media }
}

fn ac(b: AudioStreamBuilder, koptu: Arc<Koptu>) -> Result<Akis, String> {
    let s = b
        .format(AudioFormat::PCM_Float)
        .sample_rate(HIZ as i32)
        .error_callback(Box::new(move |_, e| {
            eprintln!("Ses akışı koptu: {e}");
            koptu.ver();
        }))
        .open_stream()
        .map_err(hata)?;
    if s.sample_rate() != HIZ as i32 || s.format() != AudioFormat::PCM_Float {
        return Err(format!("Ses cihazı 48 kHz ile açılamadı ({} Hz, {:?})", s.sample_rate(), s.format()));
    }
    Ok(Akis(s))
}

/// Mikrofonu açar; mono örnekleri `giris`e yazar. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_input(_name: Option<&str>, giris: Uc<Giris>, koptu: Arc<Koptu>) -> Result<(Akis, u32, String), String> {
    let b = AudioStreamBuilder::new()
        .map_err(hata)?
        .direction(AudioDirection::Input)
        .channel_count(1)
        // Görüşmede telefonun kendi yankı engellemesi devreye girsin: hoparlör mikrofona çok yakındır.
        .input_preset(if GORUSME.load(Ordering::Relaxed) { AudioInputPreset::VoiceCommunication } else { AudioInputPreset::VoiceRecognition })
        .performance_mode(AudioPerformanceMode::LowLatency)
        .data_callback(Box::new(move |_, veri, n| {
            let simdi = Instant::now();
            // SAFETY: AAudio `n` kare (tek kanal, f32) verir; veri çağrı süresince geçerlidir.
            let x = unsafe { std::slice::from_raw_parts(veri as *const f32, n.max(0) as usize) };
            if let Ok(mut g) = giris.lock() {
                g.ver(x, simdi);
            }
            AudioCallbackResult::Continue
        }));
    Ok((ac(b, koptu)?, HIZ, String::new()))
}

/// Hoparlörü açar; stereo örnekleri `cikis`tan okur. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_output<K: Kaynak>(_name: Option<&str>, cikis: Uc<K>, koptu: Arc<Koptu>) -> Result<(Akis, u32, String), String> {
    // Uzun tamponla yetinen (müzik) işlemciyi sık uyandırmaz.
    let sakin = K::GECIKME.0 > 100;
    let yol = yol();
    let mut takilma = 0;
    let mut b = AudioStreamBuilder::new().map_err(hata)?;
    if sakin {
        b = b.buffer_capacity_in_frames((K::GECIKME.0 * HIZ / 1000) as i32).frames_per_data_callback((K::GECIKME.1 * HIZ / 1000) as i32);
    }
    let b = b
        .direction(AudioDirection::Output)
        .channel_count(2)
        .usage(yol)
        .content_type(if yol == AudioUsage::VoiceCommunication { AudioContentType::Speech } else { AudioContentType::Music })
        .performance_mode(if sakin { AudioPerformanceMode::PowerSaving } else { AudioPerformanceMode::LowLatency })
        .data_callback(Box::new(move |s, veri, n| {
            // SAFETY: AAudio `n` kare (iki kanal, f32) yer verir; çağrı süresince yalnızca biz yazarız.
            let x = unsafe { std::slice::from_raw_parts_mut(veri as *mut f32, n.max(0) as usize * 2) };
            match cikis.lock() {
                Ok(mut c) => {
                    if !c.al(x) {
                        UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Err(_) => x.fill(0.0),
            }
            // Ses kesildiyse tampon bir parça büyür: telefonun yetişebildiği en kısa gecikme böyle bulunur.
            let t = s.x_run_count();
            if !sakin && t > takilma {
                takilma = t;
                let _ = s.set_buffer_size_in_frames(s.buffer_size_in_frames() + s.frames_per_burst());
            }
            AudioCallbackResult::Continue
        }));
    let a = ac(b, koptu)?;
    if !sakin {
        // 20 ms: iki parçayla (4-10 ms) başlayınca görüşmenin ilk anlarında ses kesiliyor, her kesilme duyuluyordu.
        let _ = a.0.set_buffer_size_in_frames((a.0.frames_per_burst() * 2).max(HIZ as i32 / 50));
    }
    Ok((a, HIZ, String::new()))
}
