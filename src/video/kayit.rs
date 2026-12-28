//! Ekran kaydı: kayıt başlarken öndeki pencerenin bulunduğu ekran → ekran kartında NV12'ye çevirme → Media Foundation
//! "sink writer" (donanım H.264 + bilgisayar sesi AAC) → MP4. Dosya her oynatıcıda açılsın diye H.264 kullanılır.
//! Bilgisayar sesi yayındaki gibi GOS'un kendi sesleri hariç yakalanır: görüşmedekilerin sesleri kayda girmez.

use super::anlik::{dokuyu_yaz, on_ekran};
use super::capture::{init_thread, Bosaltma, Capture};
use super::boyut::{GoruntuAyari, KayitAyari};
use super::gpu::{err, Converter, Gpu, Monitor};
use super::loopback;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::*;

/// Kaydın önizleme resmi küçük bir pencerede görünür
const ONIZLEME: GoruntuAyari = GoruntuAyari { boy: 720, jpeg: Some(90) };
const SES_HIZ: u32 = 48_000;
/// Ses kayda bu kadar geriden yazılır: sessizlikte gelmeyen ses yerine boşluk konur.
const SES_GECIKME: f64 = 0.3;

pub struct KayitSonuc {
    pub yol: PathBuf,
    pub sure: Duration,
    pub boyut: u64,
    /// Kaydın ilk karesi (JPEG)
    pub onizleme: Option<PathBuf>,
    /// Dosya boyutu sınırına gelindiği için kendiliğinden durdu
    pub sinirda: bool,
}

/// Kayıt bitince (durdurulunca, boyut sınırına gelince ya da hata verince) bir kez, kayıt iş parçacığından çağrılır.
pub type BitinceFn = Box<dyn FnOnce(Result<KayitSonuc, String>) + Send>;

pub struct Kayit {
    calisiyor: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    pub baslangic: Instant,
    /// Kaydedilen ekran
    pub ekran: Monitor,
}

impl Kayit {
    /// Öndeki pencerenin ekranını `yol`'a (MP4) kaydetmeye başlar. Dosya `en_cok` bayta yaklaşınca kayıt kendiliğinden biter.
    pub fn baslat(yol: PathBuf, onizleme: PathBuf, ayar: KayitAyari, en_cok: u64, bitince: BitinceFn) -> Result<Kayit, String> {
        let calisiyor = Arc::new(AtomicBool::new(true));
        let c = calisiyor.clone();
        let (tx, rx) = mpsc::channel::<Result<Monitor, String>>();
        let t = thread::Builder::new()
            .name("mokoko-kayit".into())
            .spawn(move || {
                init_thread();
                let _oncelik = crate::oncelik::yayin();
                let hazir = match Hazirlik::kur(&yol, ayar) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let _ = tx.send(Ok(hazir.ekran.clone()));
                let sonuc = calis(hazir, &c, &yol, &onizleme, en_cok);
                if sonuc.is_err() {
                    let _ = std::fs::remove_file(&yol);
                    let _ = std::fs::remove_file(&onizleme);
                }
                bitince(sonuc);
            })
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(ekran)) => Ok(Kayit { calisiyor, thread: Mutex::new(Some(t)), baslangic: Instant::now(), ekran }),
            Ok(Err(e)) => {
                let _ = t.join();
                Err(e)
            }
            Err(_) => Err("Kayıt başlatılamadı".into()),
        }
    }

    /// Kaydı bitirir ve dosyanın tamamlanmasını bekler (bitince işlevi bu sırada çağrılır).
    pub fn durdur(&self) {
        self.calisiyor.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

impl Drop for Kayit {
    fn drop(&mut self) {
        self.durdur();
    }
}

fn paket(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | lo as u64
}

struct Hazirlik {
    ekran: Monitor,
    gpu: Gpu,
    cap: Capture,
    conv: Converter,
    yazici: IMFSinkWriter,
    _devmgr: IMFDXGIDeviceManager,
    video: u32,
    /// Ses akışı ve yakalanan (henüz yazılmamış) ses
    ses: Option<(u32, Arc<Mutex<Vec<f32>>>, Arc<AtomicBool>, JoinHandle<()>)>,
    fps: u32,
}

impl Hazirlik {
    fn kur(yol: &Path, ayar: KayitAyari) -> Result<Hazirlik, String> {
        let ekran = on_ekran()?;
        let gpu = Gpu::new(Some(ekran.adapter_luid)).or_else(|_| Gpu::new(None))?;
        let cap = Capture::new(&gpu, &ekran, None)?;
        let (sw, sh) = cap.size();
        let (w, h) = ayar.boyut(sw, sh);
        let fps = ekran.refresh.clamp(30, ayar.fps);
        let kbps = ayar.hiz((w, h), fps);
        let conv = Converter::new(&gpu, sw, sh, w, h, fps, 8)?;
        let e = |ad: &'static str| move |x: windows::core::Error| err(ad, x);
        unsafe {
            let mut token = 0u32;
            let mut devmgr = None;
            MFCreateDXGIDeviceManager(&mut token, &mut devmgr).map_err(e("DXGI aygıt yöneticisi"))?;
            let devmgr = devmgr.ok_or("DXGI aygıt yöneticisi")?;
            devmgr.ResetDevice(&gpu.device, token).map_err(e("DXGI aygıt yöneticisi"))?;
            let mut a = None;
            MFCreateAttributes(&mut a, 4).map_err(e("Kayıt"))?;
            let a = a.ok_or("Kayıt")?;
            a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &devmgr).map_err(e("Kayıt"))?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(e("Kayıt"))?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4).map_err(e("Kayıt"))?;
            let yazici = MFCreateSinkWriterFromURL(&HSTRING::from(yol.as_os_str()), None, &a).map_err(e("Kayıt dosyası açılamadı"))?;

            let tur = |alt: &windows::core::GUID| -> Result<IMFMediaType, String> {
                let t = MFCreateMediaType().map_err(e("Ortam türü"))?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e("Ortam türü"))?;
                t.SetGUID(&MF_MT_SUBTYPE, alt).map_err(e("Ortam türü"))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(e("Ortam türü"))?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, paket(w, h)).map_err(e("Ortam türü"))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, paket(fps, 1)).map_err(e("Ortam türü"))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, paket(1, 1)).map_err(e("Ortam türü"))?;
                Ok(t)
            };
            let cikis = tur(&MFVideoFormat_H264)?;
            cikis.SetUINT32(&MF_MT_AVG_BITRATE, kbps * 1000).map_err(e("Ortam türü"))?;
            cikis.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32).map_err(e("Ortam türü"))?;
            let video = yazici.AddStream(&cikis).map_err(e("Video kodlayıcı"))?;
            yazici.SetInputMediaType(video, &tur(&MFVideoFormat_NV12)?, None).map_err(e("Video kodlayıcı"))?;

            // Bilgisayar sesi: olmazsa kayıt sessiz sürer.
            let ses = ayar.ses.then(|| ses_akisi(&yazici).ok()).flatten().and_then(|akis| {
                let tampon = Arc::new(Mutex::new(Vec::<f32>::new()));
                let tb = tampon.clone();
                let (bayrak, t) = loopback::yakala(
                    "mokoko-kayit-ses",
                    None,
                    Box::new(move |pcm: &[f32]| {
                        let mut b = tb.lock().unwrap();
                        // Kayıt bir sebeple ses yazamıyorsa sınırsız birikmesin (10 sn)
                        if b.len() < SES_HIZ as usize * 2 * 10 {
                            b.extend_from_slice(pcm);
                        }
                    }),
                )
                .ok()?;
                Some((akis, tampon, bayrak, t))
            });
            yazici.BeginWriting().map_err(e("Kayıt başlatılamadı"))?;
            Ok(Hazirlik { ekran, gpu, cap, conv, yazici, _devmgr: devmgr, video, ses, fps })
        }
    }
}

/// AAC 192 kbps, 48 kHz stereo; giriş 16 bit PCM.
unsafe fn ses_akisi(y: &IMFSinkWriter) -> windows::core::Result<u32> {
    let tur = |alt: &windows::core::GUID| -> windows::core::Result<IMFMediaType> {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, alt)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SES_HIZ)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        Ok(t)
    };
    let cikis = tur(&MFAudioFormat_AAC)?;
    cikis.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192_000 / 8)?;
    let akis = y.AddStream(&cikis)?;
    let giris = tur(&MFAudioFormat_PCM)?;
    giris.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
    giris.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, SES_HIZ * 4)?;
    y.SetInputMediaType(akis, &giris, None)?;
    Ok(akis)
}

/// 100 ns birimi
fn birim(d: Duration) -> i64 {
    (d.as_nanos() / 100) as i64
}

fn calis(mut h: Hazirlik, calisiyor: &AtomicBool, yol: &Path, onizleme: &Path, en_cok: u64) -> Result<KayitSonuc, String> {
    let e = |ad: &'static str| move |x: windows::core::Error| err(ad, x);
    let aralik = Duration::from_micros(1_000_000 / h.fps as u64);
    let t0 = Instant::now();
    let bosaltma = Bosaltma::new(h.ekran.refresh, aralik);
    let mut sonraki = t0;
    // Henüz yazılmamış en yeni kare ve ekran kartının okumakta olabileceği son kare (hemen geri verilmez)
    let (mut yeni, mut _okunan) = (None, None);
    let mut son_kare: Option<u64> = None;
    let mut onizleme_var = false;
    let mut ses_yazilan: u64 = 0; // kare (sol+sağ bir kare)
    let mut boyut_bak = t0;
    let mut sinirda = false;
    let (en, boy) = (h.conv.out_w, h.conv.out_h);
    while calisiyor.load(Ordering::Relaxed) {
        let kalan = sonraki.saturating_duration_since(Instant::now());
        if let Some(k) = bosaltma.zamani(kalan).then(|| h.cap.latest()).flatten() {
            if (k.width, k.height) != (h.conv.in_w, h.conv.in_h) {
                // Ekran çözünürlüğü değişti: kayıt aynı boyutta sürer.
                h.conv = Converter::new(&h.gpu, k.width, k.height, en, boy, h.fps, 8)?;
            }
            if !onizleme_var {
                onizleme_var = dokuyu_yaz(&h.gpu, &k.texture, k.width, k.height, onizleme, ONIZLEME).is_ok();
            }
            yeni = Some(k);
        }
        let simdi = Instant::now();
        // Ekran değişmediyse son kare yinelenir (dosyada kare hızı sabit kalsın).
        let tex = if simdi < sonraki {
            None
        } else if let Some(k) = yeni.take() {
            let t = h.conv.convert(&k.texture)?;
            _okunan = Some(k);
            Some(t)
        } else {
            h.conv.son()
        };
        if let Some(tex) = tex {
            // Zaman damgası kare ızgarasında: geride kalınsa da iki kare aynı zamanı almaz.
            let n = ((simdi - t0).as_nanos() / aralik.as_nanos()) as u64;
            let n = son_kare.map_or(n, |s| n.max(s + 1));
            son_kare = Some(n);
            unsafe { video_yaz(&h.yazici, h.video, &tex, birim(aralik) * n as i64, birim(aralik)) }.map_err(e("Video yazılamadı"))?;
            sonraki += aralik;
            if sonraki < simdi {
                sonraki = simdi + aralik / 2;
            }
        }
        if let Some((akis, tampon, _, _)) = &h.ses {
            let mut pcm = std::mem::take(&mut *tampon.lock().unwrap());
            // Sessizlikte Windows ses vermeyebilir: kaydın süresine yetişmek için boşluk eklenir.
            let hedef = ((simdi - t0).as_secs_f64() - SES_GECIKME).max(0.0) * SES_HIZ as f64;
            let eksik = hedef as u64 as i64 - ses_yazilan as i64 - (pcm.len() / 2) as i64;
            if eksik > 0 {
                pcm.splice(0..0, std::iter::repeat_n(0.0, eksik as usize * 2));
            }
            if !pcm.is_empty() {
                let n = (pcm.len() / 2) as u64;
                let zaman = birim(Duration::from_secs_f64(ses_yazilan as f64 / SES_HIZ as f64));
                let sure = birim(Duration::from_secs_f64(n as f64 / SES_HIZ as f64));
                unsafe { ses_yaz(&h.yazici, *akis, &pcm, zaman, sure) }.map_err(e("Ses yazılamadı"))?;
                ses_yazilan += n;
            }
        }
        if boyut_bak.elapsed() > Duration::from_secs(2) {
            boyut_bak = Instant::now();
            if std::fs::metadata(yol).map(|m| m.len()).unwrap_or(0) > en_cok {
                sinirda = true;
                break;
            }
        }
        thread::sleep(bosaltma.uyku(sonraki.saturating_duration_since(Instant::now())).max(Duration::from_millis(1)));
    }
    let sure = t0.elapsed();
    if let Some((_, _, bayrak, t)) = h.ses.take() {
        bayrak.store(false, Ordering::Relaxed);
        let _ = t.join();
    }
    unsafe { h.yazici.Finalize() }.map_err(e("Kayıt dosyası tamamlanamadı"))?;
    if son_kare.is_none() {
        return Err("Ekran görüntüsü gelmedi; kayıt boş".into());
    }
    let boyut = std::fs::metadata(yol).map(|m| m.len()).unwrap_or(0);
    Ok(KayitSonuc { yol: yol.to_path_buf(), sure, boyut, onizleme: onizleme_var.then(|| onizleme.to_path_buf()), sinirda })
}

unsafe fn video_yaz(y: &IMFSinkWriter, akis: u32, tex: &ID3D11Texture2D, zaman: i64, sure: i64) -> windows::core::Result<()> {
    let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false)?;
    let b2: IMF2DBuffer = buf.cast()?;
    buf.SetCurrentLength(b2.GetContiguousLength()?)?;
    let s = MFCreateSample()?;
    s.AddBuffer(&buf)?;
    s.SetSampleTime(zaman)?;
    s.SetSampleDuration(sure)?;
    y.WriteSample(akis, &s)
}

unsafe fn ses_yaz(y: &IMFSinkWriter, akis: u32, pcm: &[f32], zaman: i64, sure: i64) -> windows::core::Result<()> {
    let bayt = (pcm.len() * 2) as u32;
    let buf = MFCreateMemoryBuffer(bayt)?;
    let mut p = std::ptr::null_mut();
    buf.Lock(&mut p, None, None)?;
    let hedef = std::slice::from_raw_parts_mut(p as *mut i16, pcm.len());
    for (h, x) in hedef.iter_mut().zip(pcm) {
        *h = (x.clamp(-1.0, 1.0) * 32767.0) as i16;
    }
    buf.Unlock()?;
    buf.SetCurrentLength(bayt)?;
    let s = MFCreateSample()?;
    s.AddBuffer(&buf)?;
    s.SetSampleTime(zaman)?;
    s.SetSampleDuration(sure)?;
    y.WriteSample(akis, &s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4 sn'lik kayıt: geçerli bir MP4 ("ftyp" kutusuyla başlar), önizleme resmi ve süresi doğru. `GOS_KAYIT`: "boy,fps,kbps,ses"
    #[test]
    #[ignore]
    fn ekran_kaydedilir() {
        let d = std::env::temp_dir();
        let (yol, on) = (d.join("mokoko-kayit-testi.mp4"), d.join("mokoko-kayit-testi.jpg"));
        let (tx, rx) = mpsc::channel();
        let s: Vec<u32> = std::env::var("GOS_KAYIT").unwrap_or("1080,60,12000,1".into()).split(',').map(|x| x.parse().unwrap()).collect();
        let ayar = KayitAyari { boy: s[0], fps: s[1], kbps: s[2], ses: s[3] == 1 };
        let k = Kayit::baslat(yol.clone(), on.clone(), ayar, 8 << 30, Box::new(move |s| tx.send(s.map(|s| (s.sure, s.boyut, s.onizleme.is_some()))).unwrap())).unwrap();
        println!("ekran: {}", k.ekran.name);
        thread::sleep(Duration::from_secs(4));
        k.durdur();
        let (sure, boyut, onizleme) = rx.recv().unwrap().unwrap();
        let b = std::fs::read(&yol).unwrap();
        println!("{sure:?}, {} KB, önizleme {onizleme}", boyut / 1024);
        assert_eq!(&b[4..8], b"ftyp", "MP4 değil");
        assert!(sure >= Duration::from_secs(4) && boyut > 10_000 && onizleme);
        if std::env::var_os("MOKOKO_KAYIT_SAKLA").is_some() {
            return; // dosyayı başka araçla incelemek için
        }
        let _ = std::fs::remove_file(&yol);
        let _ = std::fs::remove_file(&on);
    }
}
