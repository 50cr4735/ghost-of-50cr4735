//! Windows'ta kamera: Media Foundation kareyi BGRX olarak verir; ekran kartı küçültüp kodlar, kodlayıcısı yoksa
//! Windows'un yazılım kodlayıcısı kullanılır.

use super::capture::init_thread;
use super::encoder::{pack, HwEncoder, Yazilim};
use super::gpu::{adapter_luids, err, texture, Converter, Gpu};
use super::kamera::KameraBilgi;
use super::transport::{Bicim, EncodedFrame};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, HRESULT, HSTRING, PWSTR};
use windows::Win32::Graphics::Direct3D11::{ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8X8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;

pub(super) fn basla() {
    init_thread();
}

// ───────────────────────────── Kamera ─────────────────────────────

/// BGRX görüntü, satırlar bitişik
pub(super) struct Kare {
    pub en: u32,
    pub boy: u32,
    pub piksel: Vec<u8>,
}

/// Kameranın iş parçacığı en yeni kareyi buraya koyar; alınmadıysa üstüne yazar.
#[derive(Default)]
struct Yuva {
    ic: Mutex<YuvaIc>,
    geldi: Condvar,
}

#[derive(Default)]
struct YuvaIc {
    kare: Option<Kare>,
    /// Kullanılıp geri verilen bellek
    bos: Option<Vec<u8>>,
    hata: Option<String>,
    aygit: Option<Aygit>,
}

/// Açık kameranın kendisi. Media Foundation nesneleri her iş parçacığından kullanılabilir.
#[derive(Clone)]
struct Aygit(IMFActivate, IMFMediaSource);

unsafe impl Send for Aygit {}

impl Aygit {
    fn kapat(&self) {
        unsafe {
            let _ = self.1.Shutdown();
            let _ = self.0.ShutdownObject();
        }
    }
}

impl Yuva {
    fn bellek(&self, n: usize) -> Vec<u8> {
        let mut v = self.ic.lock().unwrap().bos.take().unwrap_or_default();
        v.resize(n, 0);
        v
    }
    fn koy(&self, kare: Kare) {
        let mut ic = self.ic.lock().unwrap();
        if let Some(eski) = ic.kare.replace(kare) {
            ic.bos = Some(eski.piksel);
        }
        self.geldi.notify_one();
    }
}

pub(super) struct Kaynak {
    yuva: Arc<Yuva>,
    calisiyor: Arc<AtomicBool>,
    bitti: mpsc::Receiver<()>,
}

impl Kaynak {
    pub fn ac(id: Option<&str>, deneme: Option<&str>) -> Result<Kaynak, String> {
        let yuva = Arc::new(Yuva::default());
        let calisiyor = Arc::new(AtomicBool::new(true));
        let (hazir, acildi) = mpsc::channel();
        let (biter, bitti) = mpsc::channel();
        let (y, c) = (yuva.clone(), calisiyor.clone());
        let (id, deneme) = (id.map(String::from), deneme.map(String::from));
        std::thread::Builder::new()
            .name("mokoko-kamera-oku".into())
            .spawn(move || {
                let _oncelik = crate::oncelik::yayin();
                init_thread();
                let r = match deneme.as_deref() {
                    Some(d) if d.starts_with("desen") => desen(d, &y, &c, &hazir),
                    Some(dosya) => oku(Acik::dosya(dosya), &y, &c, &hazir),
                    None => oku(Acik::kamera(id.as_deref()), &y, &c, &hazir),
                };
                if let Err(e) = r {
                    let _ = hazir.send(Err(e.clone()));
                    y.ic.lock().unwrap().hata = Some(e);
                    y.geldi.notify_one();
                }
                let _ = biter.send(());
            })
            .map_err(|e| e.to_string())?;
        acildi.recv().map_err(|_| "Kamera açılamadı")??;
        Ok(Kaynak { yuva, calisiyor, bitti })
    }

    /// En yeni kare; yoksa en çok `sure` beklenir.
    pub fn al(&mut self, sure: Duration) -> Result<Option<Kare>, String> {
        let mut ic = self.yuva.ic.lock().unwrap();
        if ic.kare.is_none() && ic.hata.is_none() {
            ic = self.yuva.geldi.wait_timeout(ic, sure).unwrap().0;
        }
        match ic.hata.take() {
            Some(e) => Err(e),
            None => Ok(ic.kare.take()),
        }
    }

    /// Kullanılan karenin belleği yeniden kullanılır.
    pub fn geri(&mut self, kare: Kare) {
        self.yuva.ic.lock().unwrap().bos = Some(kare.piksel);
    }
}

impl Drop for Kaynak {
    fn drop(&mut self) {
        self.calisiyor.store(false, Ordering::Relaxed);
        if self.bitti.recv_timeout(Duration::from_millis(1500)).is_ok() {
            return;
        }
        // Kamera dondu, okuyan iş parçacığı kare bekliyor: aygıt dışarıdan kapatılır ki kapatılan kamera açık kalmasın.
        if let Some(a) = self.yuva.ic.lock().unwrap().aygit.take() {
            std::thread::spawn(move || {
                init_thread();
                a.kapat();
            });
        }
        let _ = self.bitti.recv_timeout(Duration::from_millis(500));
    }
}

/// Kameranın adını ve kimliğini okur.
unsafe fn yazi(a: &IMFActivate, anahtar: &windows::core::GUID) -> String {
    let (mut p, mut n) = (PWSTR::null(), 0);
    if a.GetAllocatedString(anahtar, &mut p, &mut n).is_err() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

fn aygitlar() -> windows::core::Result<Vec<IMFActivate>> {
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 1)?;
        let a = a.unwrap();
        a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut dizi, mut n) = (std::ptr::null_mut(), 0);
        MFEnumDeviceSources(&a, &mut dizi, &mut n)?;
        if dizi.is_null() {
            return Ok(Vec::new());
        }
        let v = std::slice::from_raw_parts_mut(dizi, n as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(dizi as *const _));
        Ok(v)
    }
}

fn kimlik(a: &IMFActivate) -> String {
    unsafe { yazi(a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK) }
}

/// Takılı kameralar (hiçbiri açılmaz)
pub(super) fn kameralar() -> Vec<KameraBilgi> {
    // Ayrı iş parçacığında: COM ve Media Foundation çağıranın iş parçacığında başlatılmasın.
    let is = std::thread::spawn(|| {
        init_thread();
        let bilgi = |a: &IMFActivate| KameraBilgi { id: kimlik(a), ad: unsafe { yazi(a, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME) } };
        aygitlar().unwrap_or_default().iter().map(bilgi).collect()
    });
    is.join().unwrap_or_default()
}

fn acilamadi(e: windows::core::Error) -> String {
    match e.code() {
        HRESULT(c) if c as u32 == 0x8007_0005 => {
            "Windows kameraya izin vermiyor. Ayarlar › Gizlilik ve güvenlik › Kamera bölümünde masaüstü uygulamalarına izin ver.".into()
        }
        MF_E_HW_MFT_FAILED_START_STREAMING | MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED => "Kamera şu an başka bir programda açık. Onu kapatıp yeniden dene.".into(),
        _ => err("Kamera açılamadı", e),
    }
}

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// Açık kamera ya da (denemede) video dosyası
struct Acik {
    okur: IMFSourceReader,
    aygit: Option<Aygit>,
}

impl Drop for Acik {
    fn drop(&mut self) {
        if let Some(a) = &self.aygit {
            a.kapat();
        }
    }
}

fn ayarlar() -> windows::core::Result<IMFAttributes> {
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 2)?;
        let a = a.unwrap();
        // Her kameranın biçimini (YUY2, NV12, MJPG…) BGRX'e çevirir.
        a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        a.SetUINT32(&MF_LOW_LATENCY, 1)?;
        Ok(a)
    }
}

impl Acik {
    fn kamera(id: Option<&str>) -> Result<Acik, String> {
        let liste = aygitlar().map_err(acilamadi)?;
        let a = liste.iter().find(|a| id.is_some_and(|i| kimlik(a) == i)).or(liste.first()).ok_or("Kamera bulunamadı")?;
        unsafe {
            let aygit = Aygit(a.clone(), a.ActivateObject().map_err(acilamadi)?);
            match ayarlar().and_then(|x| MFCreateSourceReaderFromMediaSource(&aygit.1, &x)) {
                Ok(okur) => Ok(Acik { okur, aygit: Some(aygit) }),
                Err(e) => {
                    aygit.kapat();
                    Err(acilamadi(e))
                }
            }
        }
    }

    fn dosya(yol: &str) -> Result<Acik, String> {
        let okur = ayarlar().and_then(|a| unsafe { MFCreateSourceReaderFromURL(&HSTRING::from(yol), &a) }).map_err(acilamadi)?;
        Ok(Acik { okur, aygit: None })
    }

    /// 720p'ye en yakın biçimi seçer, çıktıyı BGRX yapar.
    fn hazirla(&self) -> windows::core::Result<()> {
        unsafe {
            self.okur.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            self.okur.SetStreamSelection(VIDEO, true)?;
            let mut en_iyi: Option<(i64, IMFMediaType)> = None;
            for i in 0.. {
                let Ok(t) = self.okur.GetNativeMediaType(VIDEO, i) else { break };
                let boyut = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                let hiz = t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
                let fps = (hiz >> 32) as f64 / (hiz as u32).max(1) as f64;
                let p = puan((boyut >> 32) as u32, boyut as u32, fps, t.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default());
                if en_iyi.as_ref().is_none_or(|e| p > e.0) {
                    en_iyi = Some((p, t));
                }
            }
            let (_, t) = en_iyi.ok_or(MF_E_INVALIDMEDIATYPE)?;
            self.okur.SetCurrentMediaType(VIDEO, None, &t)?;
            let c = MFCreateMediaType()?;
            c.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            c.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            c.SetUINT64(&MF_MT_FRAME_SIZE, t.GetUINT64(&MF_MT_FRAME_SIZE)?)?;
            c.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            c.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            self.okur.SetCurrentMediaType(VIDEO, None, &c)
        }
    }

    /// Karenin boyu ve satırlarının (negatifse alttan üste) uzunluğu
    fn bicim(&self) -> windows::core::Result<(u32, u32, i32)> {
        unsafe {
            let t = self.okur.GetCurrentMediaType(VIDEO)?;
            let b = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (en, boy) = ((b >> 32) as u32, b as u32);
            Ok((en, boy, t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(en as i32 * 4, |s| s as i32)))
        }
    }
}

/// Kameranın sunduğu biçimlerden hangisi uygun: 720p'yi geçmeyen en büyük boy, en az 24 kare; sıkıştırılmamış olan yeğdir.
fn puan(en: u32, boy: u32, fps: f64, tur: windows::core::GUID) -> i64 {
    let kisa = en.min(boy) as i64;
    let boyut = if kisa <= 720 { kisa } else { 720 - (kisa - 720) / 4 };
    // Işık azken kamera zaten yavaşlar; 15'in altı kesik kesik görünür.
    let hiz = if fps >= 23.9 { 400 } else if fps >= 14.9 { 150 } else { 0 };
    let hizli = if fps > 31.0 { -30 } else { 0 };
    let genis = if en as f64 / boy.max(1) as f64 > 1.5 { 60 } else { 0 };
    let bicim = [
        (MFVideoFormat_NV12, 40),
        (MFVideoFormat_YUY2, 30),
        (MFVideoFormat_UYVY, 30),
        (MFVideoFormat_MJPG, 15),
        // Çözücüleri gecikme ekler
        (MFVideoFormat_H264, -200),
        (MFVideoFormat_HEVC, -200),
    ];
    let bicim = bicim.iter().find(|b| b.0 == tur).map_or(0, |b| b.1);
    boyut + hiz + hizli + genis + bicim
}

type Hazir = mpsc::Sender<Result<(), String>>;

/// Kareleri okuyup yuvaya koyar.
fn oku(acik: Result<Acik, String>, yuva: &Yuva, calisiyor: &AtomicBool, hazir: &Hazir) -> Result<(), String> {
    let acik = acik?;
    yuva.ic.lock().unwrap().aygit = acik.aygit.clone();
    acik.hazirla().map_err(acilamadi)?;
    let mut bicim = acik.bicim().map_err(acilamadi)?;
    let _ = hazir.send(Ok(()));
    let bas = Instant::now();
    let mut kayma = Duration::ZERO;
    while calisiyor.load(Ordering::Relaxed) {
        let (mut bayrak, mut zaman, mut ornek) = (0u32, 0i64, None);
        unsafe { acik.okur.ReadSample(VIDEO, 0, None, Some(&mut bayrak), Some(&mut zaman), Some(&mut ornek)) }.map_err(|e| match e.code() {
            MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED | MF_E_SHUTDOWN => "Kameranın bağlantısı kesildi".to_string(),
            _ => acilamadi(e),
        })?;
        if bayrak & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            bicim = acik.bicim().map_err(acilamadi)?;
        }
        if bayrak & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            if acik.aygit.is_some() {
                return Err("Kameranın bağlantısı kesildi".into());
            }
            // Deneme dosyası baştan
            let bastan = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(0i64);
            unsafe { acik.okur.SetCurrentPosition(&windows::core::GUID::zeroed(), &bastan) }.map_err(acilamadi)?;
            kayma = bas.elapsed();
            continue;
        }
        let Some(ornek) = ornek else { continue };
        if acik.aygit.is_none() {
            // Dosya hızlı okunur: karenin zamanı beklenir
            std::thread::sleep((kayma + Duration::from_micros(zaman.max(0) as u64 / 10)).saturating_sub(bas.elapsed()));
        }
        let (en, boy, satir) = bicim;
        let mut piksel = yuva.bellek(en as usize * boy as usize * 4);
        kopyala(&ornek, en, boy, satir, &mut piksel).map_err(acilamadi)?;
        yuva.koy(Kare { en, boy, piksel });
    }
    Ok(())
}

fn kopyala(ornek: &IMFSample, en: u32, boy: u32, satir: i32, hedef: &mut [u8]) -> windows::core::Result<()> {
    let n = en as usize * 4;
    unsafe {
        let t = ornek.ConvertToContiguousBuffer()?;
        let mut satirlar = |ust: *const u8, adim: isize| {
            for (y, h) in hedef.chunks_exact_mut(n).enumerate() {
                std::ptr::copy_nonoverlapping(ust.offset(y as isize * adim), h.as_mut_ptr(), n);
            }
        };
        if let Ok(t2) = t.cast::<IMF2DBuffer>() {
            let (mut ust, mut adim) = (std::ptr::null_mut(), 0);
            t2.Lock2D(&mut ust, &mut adim)?;
            satirlar(ust, adim as isize);
            return t2.Unlock2D();
        }
        let (mut p, mut dolu) = (std::ptr::null_mut(), 0);
        t.Lock(&mut p, None, Some(&mut dolu))?;
        let adim = satir.unsigned_abs() as usize;
        let yeter = adim >= n && dolu as usize >= adim * (boy as usize - 1) + n;
        if yeter {
            // Alttan üste yazılmışsa ilk satır tamponun sonundadır.
            let ust = if satir < 0 { p.add(adim * (boy as usize - 1)) } else { p };
            satirlar(ust, satir as isize);
        }
        t.Unlock()?;
        if yeter { Ok(()) } else { Err(MF_E_BUFFERTOOSMALL.into()) }
    }
}

/// Kamerasız deneme: kayan renk çubukları ve ortada dönen bir kare. "desen:2" renkleri değiştirir.
fn desen(ad: &str, yuva: &Yuva, calisiyor: &AtomicBool, hazir: &Hazir) -> Result<(), String> {
    const RENK: [[u8; 4]; 6] = [[200, 120, 40, 0], [60, 180, 75, 0], [40, 90, 220, 0], [160, 60, 170, 0], [40, 190, 230, 0], [150, 150, 150, 0]];
    let kay = ad.split_once(':').and_then(|(_, n)| n.parse::<usize>().ok()).unwrap_or(0);
    let _ = hazir.send(Ok(()));
    let bas = Instant::now();
    for i in 0u64.. {
        if !calisiyor.load(Ordering::Relaxed) {
            break;
        }
        std::thread::sleep((Duration::from_millis(1000) * i as u32 / 30).saturating_sub(bas.elapsed()));
        let mut p = yuva.bellek(1280 * 720 * 4);
        let ust = |x: usize| RENK[((x + i as usize * 4) / 160 + kay) % 6];
        let satir: Vec<u8> = (0..1280).flat_map(ust).collect();
        let a = i as f32 / 20.0;
        let (mx, my) = (640.0 + a.cos() * 220.0, 360.0 + a.sin() * 140.0);
        for (y, s) in p.chunks_exact_mut(1280 * 4).enumerate() {
            s.copy_from_slice(&satir);
            if (y as f32 - my).abs() < 70.0 {
                let x = mx as usize - 70;
                s[x * 4..(x + 140) * 4].fill(255);
            }
        }
        yuva.koy(Kare { en: 1280, boy: 720, piksel: p });
    }
    Ok(())
}

// ───────────────────────────── Kodlayıcı ─────────────────────────────

/// Kameranın kodlayıcısı: ekran kartı, yoksa işlemci. Boyut değişince yeniden kurulur, ekran kartı aygıtı kalır.
#[derive(Default)]
pub(super) struct Kodlayici {
    kart: Option<Gpu>,
    /// Ekran kartı denendi, kodlayamıyor
    islemci: bool,
    hat: Option<Hat>,
}

struct Hat {
    giris: (u32, u32),
    cikis: (u32, u32),
    /// Verilip henüz çıkmayan kareler
    bekleyen: u32,
    kod: Kod,
}

enum Kod {
    Kart { doku: ID3D11Texture2D, conv: Converter, enc: HwEncoder },
    Islemci { enc: Yazilim, nv12: Vec<u8> },
}

impl Kodlayici {
    pub fn bicim(&self) -> Option<((u32, u32), (u32, u32))> {
        self.hat.as_ref().map(|h| (h.giris, h.cikis))
    }

    pub fn birak(&mut self) {
        self.hat = None;
        self.kart = None;
    }

    pub fn kur(&mut self, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Result<(), String> {
        self.hat = None;
        let kod = match self.kartta(giris, cikis, fps, kbps) {
            Some(k) => k,
            None => Kod::Islemci { enc: Yazilim::yeni(cikis.0, cikis.1, fps, kbps)?, nv12: Vec::new() },
        };
        self.hat = Some(Hat { giris, cikis, bekleyen: 0, kod });
        Ok(())
    }

    fn kartta(&mut self, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Option<Kod> {
        if self.islemci {
            return None;
        }
        let dene = |g: &Gpu| -> Result<Kod, String> {
            let bag = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
            let doku = texture(&g.device, giris.0, giris.1, DXGI_FORMAT_B8G8R8X8_UNORM, bag).map_err(|e| err("Doku", e))?;
            let conv = Converter::new(g, giris.0, giris.1, cikis.0, cikis.1, fps, 6)?;
            Ok(Kod::Kart { doku, conv, enc: HwEncoder::new(g, Bicim::H264, cikis.0, cikis.1, fps, kbps)? })
        };
        if let Some(k) = self.kart.as_ref().and_then(|g| dene(g).ok()) {
            return Some(k);
        }
        for luid in adapter_luids() {
            let Ok(g) = Gpu::new(Some(luid)) else { continue };
            if let Ok(k) = dene(&g) {
                self.kart = Some(g);
                return Some(k);
            }
        }
        self.islemci = true;
        None
    }

    pub fn kbps(&self) -> u32 {
        self.hat.as_ref().map_or(0, |h| match &h.kod {
            Kod::Kart { enc, .. } => enc.bitrate(),
            Kod::Islemci { enc, .. } => enc.kbps,
        })
    }

    pub fn hiz(&mut self, kbps: u32) -> Result<(), String> {
        let Some(h) = &mut self.hat else { return Ok(()) };
        if let Kod::Islemci { enc, .. } = &mut h.kod {
            enc.hiz(kbps);
            return Ok(());
        }
        let Kod::Kart { enc, .. } = &mut h.kod else { return Ok(()) };
        enc.set_bitrate(kbps);
        if enc.fixed_rate && enc.bitrate().abs_diff(kbps) * 5 > kbps {
            // Kodlayıcı hızını çalışırken değiştiremiyor: yenisi kurulur (fark büyükse).
            let (g, c, fps) = (h.giris, h.cikis, enc.fps);
            return self.kur(g, c, fps, kbps);
        }
        Ok(())
    }

    /// Yeni kare alabilir mi?
    pub fn ister(&self) -> bool {
        self.hat.as_ref().is_some_and(|h| match &h.kod {
            Kod::Kart { enc, .. } => enc.wants_input() && h.bekleyen < 4,
            Kod::Islemci { .. } => true,
        })
    }

    pub fn bekleyen(&self) -> bool {
        self.hat.as_ref().is_some_and(|h| h.bekleyen > 0)
    }

    pub fn ver(&mut self, kare: &Kare, ts_ms: u64, anahtar: bool) -> Result<(), String> {
        let Some(h) = &mut self.hat else { return Ok(()) };
        match &mut h.kod {
            Kod::Kart { doku, conv, enc } => {
                let ctx = &self.kart.as_ref().ok_or("Ekran kartı yok")?.context;
                unsafe { ctx.UpdateSubresource(&*doku, 0, None, kare.piksel.as_ptr() as *const _, kare.en * 4, 0) };
                enc.encode(&conv.convert(doku)?, ts_ms, anahtar)?;
            }
            Kod::Islemci { enc, nv12 } => {
                bgrx_nv12(&kare.piksel, h.giris, h.cikis, nv12);
                enc.ver(nv12, ts_ms, anahtar)?;
            }
        }
        h.bekleyen += 1;
        Ok(())
    }

    /// Kodlanmış kareler
    pub fn al(&mut self) -> Result<Vec<EncodedFrame>, String> {
        let Some(h) = &mut self.hat else { return Ok(Vec::new()) };
        let v = match &mut h.kod {
            Kod::Kart { enc, .. } => enc.poll()?,
            Kod::Islemci { enc, .. } => enc.al()?,
        };
        h.bekleyen = h.bekleyen.saturating_sub(v.len() as u32);
        Ok(v)
    }
}

/// BGRX → NV12 (BT.709, sınırlı aralık), gerekirse küçülterek (dört komşunun ağırlıklı ortalaması).
fn bgrx_nv12(p: &[u8], (en, boy): (u32, u32), (w, h): (u32, u32), cikti: &mut Vec<u8>) {
    let (en, boy, w, h) = (en as usize, boy as usize, w as usize, h as usize);
    cikti.resize(w * h * 3 / 2, 0);
    // Hedef noktanın ortasının kaynaktaki yeri: (indis, 256'da kaçı sonrakinin)
    let yer = |n: usize, m: usize| -> Vec<(usize, u32)> {
        (0..n)
            .map(|i| {
                let k = (((2 * i + 1) * m * 128 / n) as i64 - 128).max(0) as usize;
                ((k / 256).min(m - 1), if k / 256 + 1 < m { (k % 256) as u32 } else { 0 })
            })
            .collect()
    };
    let (sutun, satir) = (yer(w, en), yer(h, boy));
    let (parlaklik, renk) = cikti.split_at_mut(w * h);
    // Son iki satırın renkleri (2×2 noktanın rengi ortaktır)
    let mut rgb = vec![[0u32; 3]; w * 2];
    for (y, (sy, fy)) in satir.iter().enumerate() {
        let a = &p[sy * en * 4..];
        let b = &p[(sy + (*fy > 0) as usize) * en * 4..];
        let s = &mut rgb[(y % 2) * w..][..w];
        for (d, (sx, fx)) in s.iter_mut().zip(&sutun) {
            let (i, j) = (sx * 4, (sx + (*fx > 0) as usize) * 4);
            for k in 0..3 {
                let ust = a[i + k] as u32 * (256 - fx) + a[j + k] as u32 * fx;
                let alt = b[i + k] as u32 * (256 - fx) + b[j + k] as u32 * fx;
                d[k] = (ust * (256 - fy) + alt * fy + 32768) >> 16;
            }
        }
        for (d, c) in parlaklik[y * w..][..w].iter_mut().zip(s.iter()) {
            *d = ((16 * c[0] + 157 * c[1] + 47 * c[2] + 128) / 256 + 16) as u8;
        }
        if y % 2 == 1 {
            for (x, d) in renk[y / 2 * w..][..w].chunks_exact_mut(2).enumerate() {
                let t = |k: usize| (rgb[x * 2][k] + rgb[x * 2 + 1][k] + rgb[w + x * 2][k] + rgb[w + x * 2 + 1][k]) as i32;
                let (b, g, r) = (t(0), t(1), t(2));
                d[0] = ((112 * b - 87 * g - 25 * r) / 1024 + 128).clamp(16, 240) as u8;
                d[1] = ((112 * r - 102 * g - 10 * b) / 1024 + 128).clamp(16, 240) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nv12_renkleri() {
        let duz = |c: [u8; 3]| [c[0], c[1], c[2], 0].repeat(64 * 32);
        let mut v = Vec::new();
        for (c, y, u, r) in [([255, 255, 255], 235, 128, 128), ([0, 0, 0], 16, 128, 128), ([0, 0, 255], 63, 102, 240), ([255, 0, 0], 32, 240, 118)] {
            for hedef in [(64, 32), (48, 24), (32, 16)] {
                bgrx_nv12(&duz(c), (64, 32), hedef, &mut v);
                let n = (hedef.0 * hedef.1) as usize;
                assert_eq!(v.len(), n * 3 / 2);
                let yakin = |a: u8, b: i32| (a as i32 - b).abs() <= 2;
                assert!(v[..n].iter().all(|x| yakin(*x, y)), "{c:?}: {}", v[0]);
                assert!(v[n..].chunks(2).all(|x| yakin(x[0], u) && yakin(x[1], r)), "{c:?}: {:?}", &v[n..n + 2]);
            }
        }
    }

    /// Ekran kartı kodlayamıyorsa kullanılan yol: kareler beklemeden çıkar, istenince anahtar kare verir, hızı çalışırken
    /// değişir. `GOS_CIKIS` verilirse görüntü dosyaya yazılır.
    #[test]
    fn islemciyle_kodlama() {
        init_thread();
        let mut kaynak = Kaynak::ac(None, Some("desen")).unwrap();
        let mut kod = Kodlayici { islemci: true, ..Default::default() };
        kod.kur((1280, 720), (848, 480), 30, 700).unwrap();
        assert!(matches!(kod.hat.as_ref().unwrap().kod, Kod::Islemci { .. }));
        let (mut cikan, mut sure) = (Vec::new(), Duration::ZERO);
        for i in 0..90u64 {
            let kare = kaynak.al(Duration::from_secs(2)).unwrap().unwrap();
            if i == 45 {
                kod.hiz(300).unwrap();
            }
            let t = Instant::now();
            kod.ver(&kare, i * 33, i == 60).unwrap();
            sure += t.elapsed();
            kaynak.geri(kare);
            let v = kod.al().unwrap();
            assert!(v.len() == 1, "{i}. kare: {} çıktı", v.len());
            cikan.extend(v);
        }
        let (kare, mut nv12, t) = (vec![90u8; 1280 * 720 * 4], Vec::new(), Instant::now());
        (0..20).for_each(|_| bgrx_nv12(&kare, (1280, 720), (848, 480), &mut nv12));
        println!("kare başına {:.1} ms ({:.1} ms'si renk çevirisi)", sure.as_secs_f64() * 1000.0 / 90.0, t.elapsed().as_secs_f64() * 1000.0 / 20.0);
        let anahtarlar: Vec<usize> = (0..90).filter(|i| cikan[*i].key).collect();
        assert_eq!(anahtarlar, [0, 60]);
        for i in anahtarlar {
            assert!(cikan[i].data[..40].windows(4).any(|w| w == [0, 0, 1, 0x67]), "anahtar kare ayar bilgisiyle başlar");
        }
        assert_eq!((kod.kbps(), kod.bekleyen()), (300, false));
        if let Some(yol) = std::env::var_os("GOS_CIKIS") {
            std::fs::write(yol, cikan.iter().flat_map(|f| f.data.iter().copied()).collect::<Vec<u8>>()).unwrap();
        }
    }

    #[test]
    fn bicim_secimi() {
        use windows::Win32::Media::MediaFoundation::{MFVideoFormat_MJPG as M, MFVideoFormat_NV12 as N, MFVideoFormat_YUY2 as Y};
        let sec = |l: &[(u32, u32, f64, windows::core::GUID)]| l.iter().copied().max_by_key(|x| puan(x.0, x.1, x.2, x.3)).unwrap();
        // Çoğu USB kamera 720p'yi sıkıştırılmamış yalnızca 10 karede verir
        assert_eq!(sec(&[(640, 480, 30.0, Y), (1280, 720, 10.0, Y), (1280, 720, 30.0, M), (1920, 1080, 30.0, M)]), (1280, 720, 30.0, M));
        assert_eq!(sec(&[(1280, 720, 30.0, N), (1280, 720, 30.0, M), (1920, 1080, 30.0, N), (1280, 720, 60.0, M)]), (1280, 720, 30.0, N));
        assert_eq!(sec(&[(640, 480, 30.0, Y), (320, 240, 30.0, Y), (1280, 720, 5.0, Y)]), (640, 480, 30.0, Y));
        assert_eq!(sec(&[(1920, 1080, 30.0, N), (3840, 2160, 30.0, N)]), (1920, 1080, 30.0, N));
    }
}
