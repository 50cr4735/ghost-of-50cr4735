//! Windows'ta kamera: kareyi Media Foundation okur; ekran kartı küçültüp kodlar, kodlayıcısı yoksa Windows'un yazılım
//! kodlayıcısı kullanılır.
//!
//! Kareler elden geldiğince kameranın verdiği düzende (NV12) taşınır, MJPG'yi kendimiz çözeriz: Media Foundation'ın hazır
//! çevirisi aynı işe iki kat işlemci harcıyor, kullanılmayacak kareleri de çözüyor, üstelik MJPG'nin renklerini
//! kaydırıyordu (576 satırdan büyük kareyi BT.709 sanıyor, oysa JPEG hep BT.601'dir).

use super::capture::init_thread;
use super::encoder::{pack, HwEncoder, Yazilim};
use super::gpu::{adapter_luids, err, texture, Converter, Gpu};
use super::kamera::{KameraBilgi, Olcu};
use super::transport::{Bicim, EncodedFrame};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};
use windows::core::{Interface, HRESULT, HSTRING, PWSTR};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8X8_UNORM, DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;

pub(super) fn basla() {
    init_thread();
}

// ───────────────────────────── Kamera ─────────────────────────────

/// Karedeki noktaların düzeni
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Renk {
    Bgrx,
    /// Parlaklık, ardından yarı boydaki renkler. `tam`: 0–255 (yoksa 16–235), `hd`: BT.709 (yoksa BT.601)
    Nv12 { tam: bool, hd: bool },
}

pub(super) struct Kare {
    pub en: u32,
    pub boy: u32,
    renk: Renk,
    /// Bir satırın bayt uzunluğu
    satir: usize,
    veri: Veri,
}

enum Veri {
    Bellek(Vec<u8>),
    /// Çözdüğümüz kare
    Cozulen(IMFMediaBuffer),
    /// Kameranın kendi tamponu
    Kamera(IMFMediaBuffer),
}

// Media Foundation tamponları her iş parçacığından kullanılabilir.
unsafe impl Send for Veri {}

impl Kare {
    /// Görüntünün baytlarını `f`ye verir.
    fn oku<R>(&self, f: impl FnOnce(&[u8]) -> R) -> Result<R, String> {
        let gerek = match self.renk {
            Renk::Bgrx => self.satir * self.boy as usize,
            Renk::Nv12 { .. } => self.satir * (self.boy as usize * 3 / 2 - 1) + self.en as usize,
        };
        let dene = |p: &[u8]| if p.len() >= gerek { Ok(f(p)) } else { Err("Kameranın karesi eksik".to_string()) };
        match &self.veri {
            Veri::Bellek(v) => dene(v),
            Veri::Cozulen(t) | Veri::Kamera(t) => unsafe {
                let (mut p, mut n) = (std::ptr::null_mut(), 0);
                t.Lock(&mut p, None, Some(&mut n)).map_err(acilamadi)?;
                let r = dene(std::slice::from_raw_parts(p, n as usize));
                let _ = t.Unlock();
                r
            },
        }
    }
}

/// Kameranın iş parçacığı en yeni kareyi buraya koyar; alınmadıysa üstüne yazar.
#[derive(Default)]
struct Yuva {
    ic: Mutex<YuvaIc>,
    geldi: Condvar,
    /// Kodlayan tarafın saniyede kullanacağı kare sayısı (0: görüntüye bakan yok)
    istenen: AtomicU32,
}

#[derive(Default)]
struct YuvaIc {
    kare: Option<Kare>,
    /// Kullanılıp geri verilen bellekler
    bos: Vec<Veri>,
    hata: Option<String>,
    aygit: Option<Aygit>,
}

/// Bakan yokken de kameranın çalıştığı bilinsin diye saniyede bu kadar kare verilir.
const BOSTA_FPS: u32 = 2;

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

impl YuvaIc {
    fn geri(&mut self, kare: Kare) {
        if self.bos.len() < 3 && !matches!(kare.veri, Veri::Kamera(_)) {
            self.bos.push(kare.veri);
        }
    }
}

impl Yuva {
    fn bellek(&self, n: usize) -> Vec<u8> {
        let mut v = match self.ic.lock().unwrap().bos.pop() {
            Some(Veri::Bellek(v)) => v,
            _ => Vec::new(),
        };
        v.resize(n, 0);
        v
    }
    /// Çözücünün yazacağı en az `n` baytlık tampon
    fn tampon(&self, n: u32) -> windows::core::Result<IMFMediaBuffer> {
        match self.ic.lock().unwrap().bos.pop() {
            Some(Veri::Cozulen(t)) if unsafe { t.GetMaxLength() }.is_ok_and(|m| m >= n) => Ok(t),
            _ => unsafe { MFCreateAlignedMemoryBuffer(n, 31) },
        }
    }
    fn koy(&self, kare: Kare) {
        let mut ic = self.ic.lock().unwrap();
        if let Some(eski) = ic.kare.replace(kare) {
            ic.geri(eski);
        }
        self.geldi.notify_one();
    }
}

pub(super) struct Kaynak {
    yuva: Arc<Yuva>,
    calisiyor: Arc<AtomicBool>,
    bitti: mpsc::Receiver<()>,
    olcu: Olcu,
}

impl Kaynak {
    /// `hedef`: kameranın biçimlerinden buna en yakını seçilir.
    pub fn ac(id: Option<&str>, deneme: Option<&str>, hedef: Olcu) -> Result<Kaynak, String> {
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
                    Some(dosya) => oku(Acik::dosya(dosya), hedef, &y, &c, &hazir),
                    None => oku(Acik::kamera(id.as_deref()), hedef, &y, &c, &hazir),
                };
                if let Err(e) = r {
                    let _ = hazir.send(Err(e.clone()));
                    y.ic.lock().unwrap().hata = Some(e);
                    y.geldi.notify_one();
                }
                let _ = biter.send(());
            })
            .map_err(|e| e.to_string())?;
        let olcu = acildi.recv().map_err(|_| "Kamera açılamadı")??;
        Ok(Kaynak { yuva, calisiyor, bitti, olcu })
    }

    /// Kameranın verdiği görüntü
    pub fn olcu(&self) -> Olcu {
        self.olcu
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
        self.yuva.ic.lock().unwrap().geri(kare);
    }

    /// Bundan sonra saniyede en çok `fps` kare kullanılacak (0: hiç); fazlası çözülmez.
    pub fn iste(&self, fps: u32) {
        self.yuva.istenen.store(fps, Ordering::Relaxed);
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
        // Kendimiz okuyamadığımız biçimleri BGRX'e çevirir.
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

    /// `hedef`e en yakın biçimi seçer. `dogrudan`: kareler elden gelirse kameranın verdiği düzende gelir, gelmezse BGRX.
    fn hazirla(&self, hedef: Olcu, dogrudan: bool) -> windows::core::Result<Olcu> {
        unsafe {
            self.okur.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            self.okur.SetStreamSelection(VIDEO, true)?;
            let mut en_iyi: Option<(i64, IMFMediaType, Olcu)> = None;
            for i in 0.. {
                let Ok(t) = self.okur.GetNativeMediaType(VIDEO, i) else { break };
                let boyut = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                let hiz = t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
                let fps = (hiz >> 32) as f64 / (hiz as u32).max(1) as f64;
                let (en, boy) = ((boyut >> 32) as u32, boyut as u32);
                let p = puan(en, boy, fps, t.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default(), hedef);
                if en_iyi.as_ref().is_none_or(|e| p > e.0) {
                    en_iyi = Some((p, t, Olcu { kisa: en.min(boy), fps: if fps > 40.0 { 60 } else { 30 } }));
                }
            }
            let (_, t, olcu) = en_iyi.ok_or(MF_E_INVALIDMEDIATYPE)?;
            self.okur.SetCurrentMediaType(VIDEO, None, &t)?;
            if dogrudan && dogrudan_okunur(&t) {
                return Ok(olcu);
            }
            let c = MFCreateMediaType()?;
            c.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            c.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            c.SetUINT64(&MF_MT_FRAME_SIZE, t.GetUINT64(&MF_MT_FRAME_SIZE)?)?;
            c.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            c.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            self.okur.SetCurrentMediaType(VIDEO, None, &c)?;
            Ok(olcu)
        }
    }

    /// Okunan karelerin düzeni
    fn duzen(&self) -> windows::core::Result<Duzen> {
        unsafe {
            let t = self.okur.GetCurrentMediaType(VIDEO)?;
            let (en, boy) = boyutu(&t)?;
            let tur = t.GetGUID(&MF_MT_SUBTYPE)?;
            let (yol, bayt) = if tur == MFVideoFormat_MJPG {
                (Yol::Mjpg(Cozucu::yeni(&t)?), en)
            } else if tur == MFVideoFormat_NV12 {
                (Yol::Nv12, en)
            } else if tur == MFVideoFormat_YUY2 {
                (Yol::Yuy2, en * 2)
            } else {
                (Yol::Bgrx, en * 4)
            };
            Ok(Duzen { en, boy, satir: satiri(&t, bayt), renk: ycbcr(&t, boy), yol })
        }
    }
}

struct Duzen {
    en: u32,
    boy: u32,
    /// Satırın bayt uzunluğu (negatifse satırlar alttan üste)
    satir: i32,
    /// (Yalnızca NV12 ve YUY2'de)
    renk: Renk,
    yol: Yol,
}

enum Yol {
    Mjpg(Cozucu),
    Nv12,
    Yuy2,
    Bgrx,
}

fn boyutu(t: &IMFMediaType) -> windows::core::Result<(u32, u32)> {
    let b = unsafe { t.GetUINT64(&MF_MT_FRAME_SIZE)? };
    Ok(((b >> 32) as u32, b as u32))
}

fn satiri(t: &IMFMediaType, bayt: u32) -> i32 {
    unsafe { t.GetUINT32(&MF_MT_DEFAULT_STRIDE) }.map_or(bayt as i32, |s| s as i32)
}

/// YCbCr karenin renk kuralları; kamera söylemediyse Windows'un varsaydığı
fn ycbcr(t: &IMFMediaType, boy: u32) -> Renk {
    let al = |k| unsafe { t.GetUINT32(k) }.unwrap_or(0) as i32;
    let hd = match al(&MF_MT_YUV_MATRIX) {
        m if m == MFVideoTransferMatrix_BT709.0 => true,
        m if m == MFVideoTransferMatrix_BT601.0 => false,
        _ => boy > 576,
    };
    Renk::Nv12 { tam: al(&MF_MT_VIDEO_NOMINAL_RANGE) == MFNominalRange_0_255.0, hd }
}

/// Bu biçimi Media Foundation'a çevirtmeden kullanabilir miyiz? (Döndürülmüş ve satır atlamalı görüntü ona kalır.)
fn dogrudan_okunur(t: &IMFMediaType) -> bool {
    let al = |k| unsafe { t.GetUINT32(k) }.unwrap_or(0) as i32;
    let orgu = al(&MF_MT_INTERLACE_MODE);
    let duz = orgu == 0 || orgu == MFVideoInterlace_Progressive.0 || orgu == MFVideoInterlace_MixedInterlaceOrProgressive.0;
    let tur = unsafe { t.GetGUID(&MF_MT_SUBTYPE) }.unwrap_or_default();
    let bayt = [(MFVideoFormat_MJPG, 0), (MFVideoFormat_NV12, 1), (MFVideoFormat_YUY2, 2)].iter().find(|b| b.0 == tur).map(|b| b.1);
    let (Some(bayt), Ok((en, boy))) = (bayt, boyutu(t)) else { return false };
    duz && al(&MF_MT_VIDEO_ROTATION) == 0 && en % 2 == 0 && boy % 2 == 0 && boy > 0 && (bayt == 0 || satiri(t, en * bayt) >= (en * bayt) as i32)
}

/// Windows'un MJPG çözücüsü: sıkıştırılmış kare → NV12
struct Cozucu {
    mft: IMFTransform,
    en: u32,
    boy: u32,
    satir: i32,
    renk: Renk,
    /// Çıktısının bayt uzunluğu
    uzun: u32,
}

impl Cozucu {
    fn yeni(giris: &IMFMediaType) -> windows::core::Result<Cozucu> {
        unsafe {
            let tur = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_MJPG };
            let (mut dizi, mut n) = (std::ptr::null_mut(), 0);
            // Yalnızca işlemcide çalışan: ekran kartlarınınki kameradan kameraya sorun çıkarabiliyor.
            MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, MFT_ENUM_FLAG_SYNCMFT, Some(&tur), None, &mut dizi, &mut n)?;
            if dizi.is_null() {
                return Err(MF_E_TOPO_CODEC_NOT_FOUND.into());
            }
            let v: Vec<IMFActivate> = std::slice::from_raw_parts_mut(dizi, n as usize).iter_mut().filter_map(Option::take).collect();
            CoTaskMemFree(Some(dizi as *const _));
            let mft: IMFTransform = v.first().ok_or(MF_E_TOPO_CODEC_NOT_FOUND)?.ActivateObject()?;
            mft.SetInputType(0, giris, 0)?;
            let mut c = Cozucu { mft, en: 0, boy: 0, satir: 0, renk: Renk::Bgrx, uzun: 0 };
            c.cikis_sec()?;
            c.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            Ok(c)
        }
    }

    fn cikis_sec(&mut self) -> windows::core::Result<()> {
        unsafe {
            let mut i = 0;
            let t = loop {
                let t = self.mft.GetOutputAvailableType(0, i)?;
                if t.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 {
                    break t;
                }
                i += 1;
            };
            self.mft.SetOutputType(0, &t, 0)?;
            let t = self.mft.GetOutputCurrentType(0)?;
            (self.en, self.boy) = boyutu(&t)?;
            self.satir = satiri(&t, self.en);
            // JPEG'in renkleri hep BT.601'dir; aralığını çözücü bildirir (tam).
            self.renk = Renk::Nv12 { tam: t.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE).map_or(true, |a| a as i32 != MFNominalRange_16_235.0), hd: false };
            let b = self.mft.GetOutputStreamInfo(0)?;
            if b.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0 || self.satir < self.en as i32 || self.en % 2 + self.boy % 2 != 0 {
                return Err(MF_E_INVALIDMEDIATYPE.into());
            }
            self.uzun = b.cbSize.max(self.satir as u32 * self.boy * 3 / 2);
            Ok(())
        }
    }

    /// Bozuk karede (kimi kamera ilkini yarım verir) `None`
    fn coz(&mut self, ornek: &IMFSample, yuva: &Yuva) -> Option<Kare> {
        let coz = |c: &mut Cozucu| -> windows::core::Result<IMFMediaBuffer> {
            unsafe {
                let tampon = yuva.tampon(c.uzun)?;
                tampon.SetCurrentLength(0)?;
                let cikan = MFCreateSample()?;
                cikan.AddBuffer(&tampon)?;
                c.mft.ProcessInput(0, ornek, 0)?;
                let mut d = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(Some(cikan)), ..Default::default() }];
                let r = c.mft.ProcessOutput(0, &mut d, &mut 0);
                ManuallyDrop::drop(&mut d[0].pSample);
                ManuallyDrop::drop(&mut d[0].pEvents);
                r.map(|_| tampon)
            }
        };
        match coz(self) {
            Ok(t) => Some(Kare { en: self.en, boy: self.boy, renk: self.renk, satir: self.satir as usize, veri: Veri::Cozulen(t) }),
            Err(e) => {
                if e.code() == MF_E_TRANSFORM_STREAM_CHANGE {
                    let _ = self.cikis_sec();
                }
                let _ = unsafe { self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0) };
                None
            }
        }
    }
}

/// YUY2 → NV12: iki satırın rengi ortalanır.
fn yuy2_nv12(p: &[u8], satir: usize, (en, boy): (usize, usize), cikti: &mut [u8]) {
    let (parlaklik, renk) = cikti.split_at_mut(en * boy);
    for (y, (cift, r)) in parlaklik.chunks_exact_mut(en * 2).zip(renk.chunks_exact_mut(en)).enumerate() {
        let (a, b) = (&p[y * 2 * satir..][..en * 2], &p[(y * 2 + 1) * satir..][..en * 2]);
        let (ust, alt) = cift.split_at_mut(en);
        for (d, s) in ust.iter_mut().zip(a.chunks_exact(2)) {
            *d = s[0];
        }
        for (d, s) in alt.iter_mut().zip(b.chunks_exact(2)) {
            *d = s[0];
        }
        for ((d, s), t) in r.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) {
            *d = ((s[1] as u16 + t[1] as u16 + 1) / 2) as u8;
        }
    }
}

/// Kameranın sunduğu biçimlerden hangisi uygun: `hedef`i geçmeyen en büyük boy, en az 24 kare; aynı boyda hedefin hızı,
/// sonra sıkıştırılmamış olan yeğdir.
fn puan(en: u32, boy: u32, fps: f64, tur: windows::core::GUID, hedef: Olcu) -> i64 {
    let (kisa, ust) = (en.min(boy) as i64, hedef.kisa as i64);
    let boyut = if kisa <= ust { kisa } else { ust - (kisa - ust) / 4 };
    // Işık azken kamera zaten yavaşlar; 15'in altı kesik kesik görünür.
    let hiz = if fps >= 23.9 { 400 } else if fps >= 14.9 { 150 } else { 0 };
    let hizli = match hedef.fps > 30 {
        false if fps > 31.0 => -30,
        true if fps > 61.0 => 70,
        true if fps > 49.0 => 100,
        _ => 0,
    };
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

type Hazir = mpsc::Sender<Result<Olcu, String>>;

/// Kareleri okuyup yuvaya koyar.
fn oku(acik: Result<Acik, String>, hedef: Olcu, yuva: &Yuva, calisiyor: &AtomicBool, hazir: &Hazir) -> Result<(), String> {
    let acik = acik?;
    yuva.ic.lock().unwrap().aygit = acik.aygit.clone();
    let ac = |dogrudan| Ok((acik.hazirla(hedef, dogrudan)?, acik.duzen()?));
    let (olcu, mut duzen) = ac(true).or_else(|_| ac(false)).map_err(acilamadi)?;
    let _ = hazir.send(Ok(olcu));
    let bas = Instant::now();
    let mut kayma = Duration::ZERO;
    let mut sira = bas;
    while calisiyor.load(Ordering::Relaxed) {
        let (mut bayrak, mut zaman, mut ornek) = (0u32, 0i64, None);
        unsafe { acik.okur.ReadSample(VIDEO, 0, None, Some(&mut bayrak), Some(&mut zaman), Some(&mut ornek)) }.map_err(|e| match e.code() {
            MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED | MF_E_SHUTDOWN => "Kameranın bağlantısı kesildi".to_string(),
            _ => acilamadi(e),
        })?;
        if bayrak & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            duzen = acik.duzen().map_err(acilamadi)?;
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
        let istenen = yuva.istenen.load(Ordering::Relaxed);
        if istenen < olcu.fps {
            let (simdi, aralik) = (Instant::now(), Duration::from_secs(1) / istenen.max(BOSTA_FPS));
            if sira > simdi + aralik * 2 {
                sira = simdi; // görüntüye bakan yeni geldi: bekletilmez
            }
            if simdi + aralik / 4 < sira {
                continue;
            }
            sira = (sira + aralik).max(simdi);
        }
        let Duzen { en, boy, satir, renk, .. } = duzen;
        let kare = match &mut duzen.yol {
            Yol::Mjpg(c) => c.coz(&ornek, yuva),
            Yol::Nv12 => {
                let t = unsafe { ornek.ConvertToContiguousBuffer() }.map_err(acilamadi)?;
                let k = Kare { en, boy, renk, satir: satir as usize, veri: Veri::Kamera(t) };
                k.oku(|_| ()).ok().map(|_| k)
            }
            Yol::Yuy2 => {
                let t = unsafe { ornek.ConvertToContiguousBuffer() }.map_err(acilamadi)?;
                let mut v = yuva.bellek(en as usize * boy as usize * 3 / 2);
                // (Satırları bitişik bir kare gibi okunur, düzeni burada değişir.)
                let ham = Kare { en: en * 2, boy, renk: Renk::Bgrx, satir: satir as usize, veri: Veri::Kamera(t) };
                let r = ham.oku(|p| yuy2_nv12(p, satir as usize, (en as usize, boy as usize), &mut v));
                r.ok().map(|_| Kare { en, boy, renk, satir: en as usize, veri: Veri::Bellek(v) })
            }
            Yol::Bgrx => {
                let mut v = yuva.bellek(en as usize * boy as usize * 4);
                kopyala(&ornek, en, boy, satir, &mut v).map_err(acilamadi)?;
                Some(Kare { en, boy, renk: Renk::Bgrx, satir: en as usize * 4, veri: Veri::Bellek(v) })
            }
        };
        if let Some(k) = kare {
            yuva.koy(k);
        }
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

/// Kamerasız deneme: kayan renk çubukları ve ortada dönen bir kare. "desen:2:1080p60": renkler ve ölçü (yoksa 720p30)
fn desen(ad: &str, yuva: &Yuva, calisiyor: &AtomicBool, hazir: &Hazir) -> Result<(), String> {
    const RENK: [[u8; 4]; 6] = [[200, 120, 40, 0], [60, 180, 75, 0], [40, 90, 220, 0], [160, 60, 170, 0], [40, 190, 230, 0], [150, 150, 150, 0]];
    let mut ayar = ad.split(':').skip(1);
    let kay = ayar.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    let olcu = ayar.next().and_then(Olcu::oku).unwrap_or(Olcu::ORTA);
    let (en, boy) = (olcu.kisa as usize * 16 / 9, olcu.kisa as usize);
    let _ = hazir.send(Ok(olcu));
    let bas = Instant::now();
    for i in 0u64.. {
        if !calisiyor.load(Ordering::Relaxed) {
            break;
        }
        std::thread::sleep((Duration::from_millis(1000) * i as u32 / olcu.fps).saturating_sub(bas.elapsed()));
        let mut p = yuva.bellek(en * boy * 4);
        let ust = |x: usize| RENK[((x + i as usize * 120 / olcu.fps as usize) / 160 + kay) % 6];
        let satir: Vec<u8> = (0..en).flat_map(ust).collect();
        let a = i as f32 / olcu.fps as f32 * 1.5;
        let (mx, my) = (en as f32 / 2.0 + a.cos() * 220.0, boy as f32 / 2.0 + a.sin() * 140.0);
        for (y, s) in p.chunks_exact_mut(en * 4).enumerate() {
            s.copy_from_slice(&satir);
            if (y as f32 - my).abs() < 70.0 {
                let x = mx as usize - 70;
                s[x * 4..(x + 140) * 4].fill(255);
            }
        }
        yuva.koy(Kare { en: en as u32, boy: boy as u32, renk: Renk::Bgrx, satir: en * 4, veri: Veri::Bellek(p) });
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
    fps: u32,
    /// Verilip henüz çıkmayan kareler
    bekleyen: u32,
    kod: Kod,
}

enum Kod {
    /// (`giris`: ilk kareyle kurulur)
    Kart { giris: Option<Giris>, conv: Converter, enc: HwEncoder },
    Islemci { enc: Yazilim, nv12: Vec<u8> },
}

/// Karelerin ekran kartına verildiği dokular
struct Giris {
    renk: Renk,
    doku: ID3D11Texture2D,
    /// NV12: işlemcinin yazdığı dokular, sırayla (kart öncekini okurken beklenmesin)
    yazilan: Vec<ID3D11Texture2D>,
}

impl Giris {
    fn yeni(g: &Gpu, conv: &mut Converter, renk: Renk, (en, boy): (u32, u32)) -> Result<Giris, String> {
        let hata = |e| err("Doku", e);
        let Renk::Nv12 { tam, hd } = renk else {
            conv.giris_rengi(g, None)?;
            let doku = texture(&g.device, en, boy, DXGI_FORMAT_B8G8R8X8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).map_err(hata)?;
            return Ok(Giris { renk, doku, yazilan: Vec::new() });
        };
        conv.giris_rengi(g, Some((tam, hd)))?;
        let doku = texture(&g.device, en, boy, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET).map_err(hata)?;
        let d = D3D11_TEXTURE2D_DESC {
            Width: en,
            Height: boy,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut yazilan = Vec::new();
        for _ in 0..3 {
            let mut t = None;
            unsafe { g.device.CreateTexture2D(&d, None, Some(&mut t)) }.map_err(hata)?;
            yazilan.extend(t);
        }
        Ok(Giris { renk, doku, yazilan })
    }

    fn yukle(&mut self, ctx: &ID3D11DeviceContext, kare: &Kare) -> Result<(), String> {
        let (en, boy) = (kare.en as usize, kare.boy as usize);
        if self.renk == Renk::Bgrx {
            return kare.oku(|p| unsafe { ctx.UpdateSubresource(&self.doku, 0, None, p.as_ptr() as *const _, kare.satir as u32, 0) });
        }
        self.yazilan.rotate_left(1);
        let t = &self.yazilan[0];
        kare.oku(|p| unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(t, 0, D3D11_MAP_WRITE, 0, Some(&mut m))?;
            for y in 0..boy * 3 / 2 {
                std::ptr::copy_nonoverlapping(p[y * kare.satir..].as_ptr(), (m.pData as *mut u8).add(y * m.RowPitch as usize), en);
            }
            ctx.Unmap(t, 0);
            ctx.CopyResource(&self.doku, t);
            Ok(())
        })?
        .map_err(|e| err("Doku", e))
    }
}

impl Kodlayici {
    /// Alınan ve verilen görüntünün boyu, kare hızı
    pub fn bicim(&self) -> Option<((u32, u32), (u32, u32), u32)> {
        self.hat.as_ref().map(|h| (h.giris, h.cikis, h.fps))
    }

    /// Ekran kartı kodlayamıyor
    pub fn islemcide(&self) -> bool {
        self.islemci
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
        self.hat = Some(Hat { giris, cikis, fps, bekleyen: 0, kod });
        Ok(())
    }

    fn kartta(&mut self, giris: (u32, u32), cikis: (u32, u32), fps: u32, kbps: u32) -> Option<Kod> {
        if self.islemci {
            return None;
        }
        let dene = |g: &Gpu| -> Result<Kod, String> {
            let conv = Converter::new(g, giris.0, giris.1, cikis.0, cikis.1, fps, 6)?;
            Ok(Kod::Kart { giris: None, conv, enc: HwEncoder::new(g, Bicim::H264, cikis.0, cikis.1, fps, kbps)? })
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
            let (g, c, fps) = (h.giris, h.cikis, h.fps);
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
            Kod::Kart { giris, conv, enc } => {
                let kart = self.kart.as_ref().ok_or("Ekran kartı yok")?;
                if giris.as_ref().is_none_or(|g| g.renk != kare.renk) {
                    // Olmazsa yeniden kurulunca işlemci kodlar.
                    *giris = Some(Giris::yeni(kart, conv, kare.renk, h.giris).inspect_err(|_| self.islemci = true)?);
                }
                let g = giris.as_mut().unwrap();
                g.yukle(&kart.context, kare)?;
                enc.encode(&conv.convert(&g.doku)?, ts_ms, anahtar)?;
            }
            Kod::Islemci { enc, nv12 } => {
                kare.oku(|p| match kare.renk {
                    Renk::Bgrx => bgrx_nv12(p, h.giris, h.cikis, nv12),
                    Renk::Nv12 { tam, hd } => nv12_nv12(p, kare.satir, h.giris, (tam, hd), h.cikis, nv12),
                })?;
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

/// `m` noktayı `n` noktaya küçültürken hedef noktaların ortasının kaynaktaki yeri: (indis, 256'da kaçı sonrakinin)
fn yer(n: usize, m: usize) -> Vec<(usize, u32)> {
    (0..n)
        .map(|i| {
            let k = (((2 * i + 1) * m * 128 / n) as i64 - 128).max(0) as usize;
            ((k / 256).min(m - 1), if k / 256 + 1 < m { (k % 256) as u32 } else { 0 })
        })
        .collect()
}

/// NV12 → NV12 (BT.709, sınırlı aralık), gerekirse küçülterek (dört komşunun ağırlıklı ortalaması).
fn nv12_nv12(p: &[u8], satir: usize, (en, boy): (u32, u32), (tam, hd): (bool, bool), (w, h): (u32, u32), cikti: &mut Vec<u8>) {
    let (en, boy, w, h) = (en as usize, boy as usize, w as usize, h as usize);
    cikti.resize(w * h * 3 / 2, 0);
    // Y'CbCr → R'G'B' → BT.709 Y'CbCr, tek adımda: gri renkte yalnızca aralık değişir, renkler parlaklıktan bağımsızdır.
    let (kr, kb): (f64, f64) = if hd { (0.2126, 0.0722) } else { (0.299, 0.114) };
    let (y0, ya, ca): (f64, f64, f64) = if tam { (0.0, 255.0, 255.0) } else { (16.0, 219.0, 224.0) };
    let kg = 1.0 - kr - kb;
    // Cb ve Cr'nin kırmızı, yeşil ve maviye katkısı
    let cb = [0.0, -2.0 * kb * (1.0 - kb) / kg, 2.0 * (1.0 - kb)];
    let cr = [2.0 * (1.0 - kr), -2.0 * kr * (1.0 - kr) / kg, 0.0];
    let kat = |c: [f64; 3]| {
        let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        [219.0 * y, 224.0 * (c[2] - y) / 1.8556, 224.0 * (c[0] - y) / 1.5748].map(|k| (k / ca * 65536.0).round() as i32)
    };
    let (cb, cr, ky) = (kat(cb), kat(cr), (219.0 / ya * 65536.0).round() as i32);
    let ekle = 16 * 65536 + 32768 - y0 as i32 * ky;

    let karis = |a: &[u8], b: &[u8], i: usize, j: usize, fx: u32, fy: u32| {
        let ust = a[i] as u32 * (256 - fx) + a[j] as u32 * fx;
        let alt = b[i] as u32 * (256 - fx) + b[j] as u32 * fx;
        ((ust * (256 - fy) + alt * fy + 32768) >> 16) as i32
    };
    let (sutun, satirlar, rsutun, rsatir) = (yer(w, en), yer(h, boy), yer(w / 2, en / 2), yer(h / 2, boy / 2));
    let (py, puv) = p.split_at(satir * boy);
    let (parlaklik, renk) = cikti.split_at_mut(w * h);
    // Rengin parlaklığa katkısı (2×2 noktanın rengi ortaktır)
    let mut ek = vec![0i32; w / 2];
    for (y, (cift, r)) in parlaklik.chunks_exact_mut(w * 2).zip(renk.chunks_exact_mut(w)).enumerate() {
        let (s, f) = rsatir[y];
        let (a, b) = (&puv[s * satir..], &puv[(s + (f > 0) as usize) * satir..]);
        for ((d, e), (sx, fx)) in r.chunks_exact_mut(2).zip(&mut ek).zip(&rsutun) {
            let (i, j) = (sx * 2, (sx + (*fx > 0) as usize) * 2);
            let (u, v) = (karis(a, b, i, j, *fx, f) - 128, karis(a, b, i + 1, j + 1, *fx, f) - 128);
            *e = cb[0] * u + cr[0] * v + ekle;
            d[0] = (((cb[1] * u + cr[1] * v + 32768) >> 16) + 128).clamp(16, 240) as u8;
            d[1] = (((cb[2] * u + cr[2] * v + 32768) >> 16) + 128).clamp(16, 240) as u8;
        }
        for (k, d) in cift.chunks_exact_mut(w).enumerate() {
            let (s, f) = satirlar[y * 2 + k];
            let (a, b) = (&py[s * satir..], &py[(s + (f > 0) as usize) * satir..]);
            for (x, (d, (sx, fx))) in d.iter_mut().zip(&sutun).enumerate() {
                let v = karis(a, b, *sx, sx + (*fx > 0) as usize, *fx, f);
                *d = ((ky * v + ek[x / 2]) >> 16).clamp(16, 235) as u8;
            }
        }
    }
}

/// BGRX → NV12 (BT.709, sınırlı aralık), gerekirse küçülterek.
fn bgrx_nv12(p: &[u8], (en, boy): (u32, u32), (w, h): (u32, u32), cikti: &mut Vec<u8>) {
    let (en, boy, w, h) = (en as usize, boy as usize, w as usize, h as usize);
    cikti.resize(w * h * 3 / 2, 0);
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

    const RENKLER: [[u8; 3]; 7] = [[255, 255, 255], [0, 0, 0], [120, 120, 120], [128, 64, 192], [40, 200, 90], [210, 90, 30], [20, 160, 230]];

    /// Düz renk (mavi, yeşil, kırmızı) → verilen kurallarla parlaklık, Cb, Cr
    fn ycbcr_yap(c: [u8; 3], tam: bool, hd: bool) -> [u8; 3] {
        let [b, g, r] = c.map(|k| k as f64 / 255.0);
        let (kr, kb) = if hd { (0.2126, 0.0722) } else { (0.299, 0.114) };
        let y = kr * r + (1.0 - kr - kb) * g + kb * b;
        let (cb, cr) = ((b - y) / (2.0 * (1.0 - kb)), (r - y) / (2.0 * (1.0 - kr)));
        let (y0, ya, ca) = if tam { (0.0, 255.0, 255.0) } else { (16.0, 219.0, 224.0) };
        [y0 + ya * y, 128.0 + ca * cb, 128.0 + ca * cr].map(|v| v.round().clamp(0.0, 255.0) as u8)
    }

    fn duz_nv12([y, u, v]: [u8; 3], en: usize, boy: usize) -> Vec<u8> {
        let mut p = vec![y; en * boy];
        p.extend([u, v].repeat(en * boy / 4));
        p
    }

    const KURALLAR: [(bool, bool); 4] = [(true, false), (true, true), (false, false), (false, true)];

    /// Kameranın kendi düzenindeki kare de BGRX'ten gelenle aynı renkleri ve ayrıntıları verir.
    #[test]
    fn nv12_kareler() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for c in RENKLER {
            bgrx_nv12(&[c[0], c[1], c[2], 0].repeat(64 * 32), (64, 32), (48, 24), &mut a);
            for (tam, hd) in KURALLAR {
                nv12_nv12(&duz_nv12(ycbcr_yap(c, tam, hd), 64, 32), 64, (64, 32), (tam, hd), (48, 24), &mut b);
                assert!(a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= 3), "{c:?} {tam} {hd}: {:?} {:?}", (a[0], &a[1152..1154]), (b[0], &b[1152..1154]));
            }
        }
        // Gri geçişler: satırların sonundaki dolgu görüntüye karışmaz
        let gri = |x: usize, y: usize| (x * 3 + y * 2) as u8;
        let bgrx: Vec<u8> = (0..32 * 64).flat_map(|i| [gri(i % 64, i / 64); 4]).collect();
        let mut nv12 = vec![255u8; 80 * 48];
        for (i, d) in nv12.iter_mut().enumerate().filter(|(i, _)| i % 80 < 64) {
            *d = if i < 80 * 32 { gri(i % 80, i / 80) } else { 128 };
        }
        for hedef in [(64, 32), (48, 24), (32, 16)] {
            bgrx_nv12(&bgrx, (64, 32), hedef, &mut a);
            nv12_nv12(&nv12, 80, (64, 32), (true, false), hedef, &mut b);
            assert!(a.iter().zip(&b).all(|(x, y)| x.abs_diff(*y) <= 2), "{hedef:?}");
        }
        // YUY2: parlaklıklar yerinde, iki satırın rengi ortak
        let mut c = vec![0; 4 * 2 * 3 / 2];
        yuy2_nv12(&[1, 100, 2, 200, 3, 110, 4, 210, 0, 0, 5, 104, 6, 204, 7, 111, 8, 211, 0, 0], 10, (4, 2), &mut c);
        assert_eq!(c, [1, 2, 3, 4, 5, 6, 7, 8, 102, 202, 111, 211]);
    }

    /// Ekran kartları da her düzendeki kareyi, küçülterek de olduğu gibi de, aynı renklere çevirir (kart yoksa denenmez).
    #[test]
    fn kartta_renkler() {
        init_thread();
        for luid in adapter_luids() {
            let Ok(g) = Gpu::new(Some(luid)) else { continue };
            for (en, boy) in [(640, 480), (320, 240)] {
                let Ok(mut conv) = Converter::new(&g, 640, 480, en as u32, boy as u32, 30, 2) else { continue };
                // Düzen görüşmenin ortasında değişebilir: her biri bir öncekinin ardından da doğru çıkmalı.
                let duzenler = KURALLAR.map(|(tam, hd)| Renk::Nv12 { tam, hd });
                for renk in [Renk::Bgrx].into_iter().chain(duzenler).chain([Renk::Bgrx]) {
                    let mut en_cok = 0;
                    for c in RENKLER {
                        let (veri, satir) = match renk {
                            Renk::Bgrx => ([c[0], c[1], c[2], 0].repeat(640 * 480), 640 * 4),
                            Renk::Nv12 { tam, hd } => (duz_nv12(ycbcr_yap(c, tam, hd), 640, 480), 640),
                        };
                        let mut giris = Giris::yeni(&g, &mut conv, renk, (640, 480)).unwrap();
                        giris.yukle(&g.context, &Kare { en: 640, boy: 480, renk, satir, veri: Veri::Bellek(veri) }).unwrap();
                        let v = crate::video::kalite::nv12_oku(&g, &conv.convert(&giris.doku).unwrap());
                        let (y, uv) = (en * (boy / 2) + en / 2, en * boy + en * (boy / 4) + en / 2);
                        let (v, dogru) = ([v[y], v[uv], v[uv + 1]], ycbcr_yap(c, false, true));
                        let fark = (0..3).map(|k| v[k].abs_diff(dogru[k])).max().unwrap();
                        assert!(fark <= 4, "{} {renk:?} → {en}x{boy}: {c:?} {v:?}, doğrusu {dogru:?}", g.adapter_name);
                        en_cok = en_cok.max(fark);
                    }
                    println!("{} {renk:?} → {en}x{boy}: fark en çok {en_cok}", g.adapter_name);
                }
            }
        }
    }

    /// Ekran kartı kodlayamıyorsa kullanılan yol: kareler beklemeden çıkar, istenince anahtar kare verir, hızı çalışırken
    /// değişir. `GOS_CIKIS` verilirse görüntü dosyaya yazılır.
    #[test]
    fn islemciyle_kodlama() {
        init_thread();
        let mut kaynak = Kaynak::ac(None, Some("desen"), Olcu::ORTA).unwrap();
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
        type Bicimler<'a> = &'a [(u32, u32, f64, windows::core::GUID)];
        let en_iyi = |l: Bicimler, h: Olcu| l.iter().copied().max_by_key(|x| puan(x.0, x.1, x.2, x.3, h)).unwrap();
        let sec = |l: Bicimler| en_iyi(l, Olcu::ORTA);
        // Çoğu USB kamera 720p'yi sıkıştırılmamış yalnızca 10 karede verir
        assert_eq!(sec(&[(640, 480, 30.0, Y), (1280, 720, 10.0, Y), (1280, 720, 30.0, M), (1920, 1080, 30.0, M)]), (1280, 720, 30.0, M));
        assert_eq!(sec(&[(1280, 720, 30.0, N), (1280, 720, 30.0, M), (1920, 1080, 30.0, N), (1280, 720, 60.0, M)]), (1280, 720, 30.0, N));
        assert_eq!(sec(&[(640, 480, 30.0, Y), (320, 240, 30.0, Y), (1280, 720, 5.0, Y)]), (640, 480, 30.0, Y));
        assert_eq!(sec(&[(1920, 1080, 30.0, N), (3840, 2160, 30.0, N)]), (1920, 1080, 30.0, N));
        let sec = |l: Bicimler| en_iyi(l, Olcu::EN_BUYUK);
        assert_eq!(sec(&[(1920, 1080, 30.0, N), (1920, 1080, 60.0, M), (1280, 720, 60.0, N), (3840, 2160, 30.0, M)]), (1920, 1080, 60.0, M));
        assert_eq!(sec(&[(1280, 720, 60.0, M), (1920, 1080, 30.0, M), (1920, 1080, 5.0, Y)]), (1920, 1080, 30.0, M));
        assert_eq!(sec(&[(1280, 720, 60.0, M), (1280, 720, 120.0, M), (1280, 720, 30.0, N)]), (1280, 720, 60.0, M));
    }
}
