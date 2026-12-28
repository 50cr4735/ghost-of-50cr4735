//! Donanım H.264 / HEVC / AV1 kodlayıcı (Media Foundation): Intel Quick Sync, NVIDIA NVENC ya da AMD AMF.
//! AV1'i yalnızca yeni kartlar kodlar (NVIDIA RTX 40, AMD RX 7000, Intel Arc ve Core Ultra).
//! Girdi ekran kartındaki NV12 dokusudur; görüntü işlemciye hiç inmez.
//!
//! Donanım kodlayıcılar eşzamansızdır: "girdi istiyorum" ve "çıktı hazır" olaylarıyla çalışır.
//! Bu sınıf olayları beklemeden (yoklayarak) işler; çağıran döngü her turda `poll` çağırır.

use super::gpu::{err, Gpu};
use super::transport::{Bicim, EncodedFrame};
use std::mem::ManuallyDrop;
use windows::core::{Interface, GUID, PWSTR};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;

pub struct HwEncoder {
    activate: IMFActivate,
    mft: IMFTransform,
    events: IMFMediaEventGenerator,
    codec: Option<ICodecAPI>,
    _devmgr: IMFDXGIDeviceManager,
    provides_samples: bool,
    out_size: u32,
    /// Kodlayıcının istediği girdi sayısı
    need: u32,
    seq_header: Vec<u8>,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bicim: Bicim,
    kbps: u32,
    frame_dur: i64,
    /// Bit hızı kodlama sürerken değiştirilemiyor (değişince kodlayıcı yeniden kurulmalı)
    pub fixed_rate: bool,
    /// Tepe sınırlı değişken bit hızı kipinde miyiz (en yüksek hız da ayarlanır)
    vbr: bool,
}

unsafe impl Send for HwEncoder {}

/// Ayar değeri; ölçüm testlerinde ortam değişkeniyle değiştirilebilir (bkz. `kalite.rs`).
fn deney(ad: &str, varsayilan: u32) -> u32 {
    if !cfg!(test) {
        return varsayilan;
    }
    std::env::var(ad).ok().and_then(|x| x.parse().ok()).unwrap_or(varsayilan)
}

pub(super) fn pack(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | lo as u64
}

unsafe fn attr_string(a: &IMFActivate, key: &GUID) -> Option<String> {
    let mut p = PWSTR::null();
    let mut n = 0u32;
    a.GetAllocatedString(key, &mut p, &mut n).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    // Bazı sürücüler adı yanlış kodlamayla kaydeder ("IntelÂ®").
    s.map(|x| x.replace("Â®", "®").replace("Â", ""))
}

/// Donanım H.264 kodlayıcıları: (ad, satıcı kimliği "VEN_8086" gibi).
pub fn list_encoders() -> Vec<(String, String)> {
    unsafe {
        enum_hw(Bicim::H264, None)
            .into_iter()
            .map(|a| (attr_string(&a, &MFT_FRIENDLY_NAME_Attribute).unwrap_or_default(), attr_string(&a, &MFT_ENUM_HARDWARE_VENDOR_ID_Attribute).unwrap_or_default()))
            .collect()
    }
}

fn altbicim(b: Bicim) -> GUID {
    match b {
        Bicim::H264 => MFVideoFormat_H264,
        Bicim::Hevc => MFVideoFormat_HEVC,
        Bicim::Av1 => MFVideoFormat_AV1,
    }
}

/// Bu bilgisayarda donanım kodlayıcısı gerçekten açılabilen biçimler (ilk çağrıda denenir, sonra saklanır). Kayıtlı
/// olması yetmez: Intel sürücüsü AV1 kodlayamayan Iris Xe'de de AV1 kodlayıcı kaydediyor (açılıyor, başlatılamıyor).
pub fn kodlanabilen() -> Vec<Bicim> {
    static SONUC: std::sync::OnceLock<Vec<Bicim>> = std::sync::OnceLock::new();
    SONUC
        .get_or_init(|| {
            // Ayrı iş parçacığında: COM ve Media Foundation çağıranın iş parçacığında başlatılmasın.
            std::thread::spawn(|| {
                super::capture::init_thread();
                let kartlar = super::gpu::adapter_luids();
                Bicim::HEPSI
                    .into_iter()
                    .filter(|&b| {
                        !unsafe { enum_hw(b, None) }.is_empty()
                            && kartlar.iter().any(|&l| Gpu::new(Some(l)).is_ok_and(|g| HwEncoder::new(&g, b, 1280, 720, 30, 3000).is_ok()))
                    })
                    .collect()
            })
            .join()
            .unwrap_or_else(|_| vec![Bicim::H264])
        })
        .clone()
}

/// `kart` verilirse yalnızca o ekran kartının kodlayıcıları.
unsafe fn enum_hw(bicim: Bicim, kart: Option<(u32, i32)>) -> Vec<IMFActivate> {
    let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: altbicim(bicim) };
    let mut arr: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut n = 0u32;
    let bayrak = MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER;
    let r = match kart {
        Some((alt, ust)) => {
            let mut a = None;
            if MFCreateAttributes(&mut a, 1).is_err() {
                return Vec::new();
            }
            let a = a.unwrap();
            let luid: Vec<u8> = alt.to_le_bytes().into_iter().chain(ust.to_le_bytes()).collect();
            let _ = a.SetBlob(&MFT_ENUM_ADAPTER_LUID, &luid);
            MFTEnum2(MFT_CATEGORY_VIDEO_ENCODER, bayrak, Some(&input), Some(&output), &a, &mut arr, &mut n)
        }
        None => MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, bayrak, Some(&input), Some(&output), &mut arr, &mut n),
    };
    if r.is_err() || arr.is_null() {
        return Vec::new();
    }
    let list: Vec<IMFActivate> = std::slice::from_raw_parts_mut(arr, n as usize).iter_mut().filter_map(|x| x.take()).collect();
    CoTaskMemFree(Some(arr as *const _));
    list
}

const OBU_DIZI_BASLIGI: u8 = 1;
const OBU_ZAMAN_AYIRICI: u8 = 2;

/// AV1 OBU dizisindeki OBU'lar: (tür, başlangıç, bitiş). Boyut alanı olmayan OBU dizinin sonuna kadar sürer.
fn obular(d: &[u8]) -> Vec<(u8, usize, usize)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < d.len() {
        let h = d[i];
        let mut j = i + 1 + (h >> 2 & 1) as usize;
        let son = if h & 2 != 0 {
            let mut n = 0usize;
            let mut tamam = false;
            for k in 0..8 {
                let Some(&b) = d.get(j) else { break };
                j += 1;
                n |= ((b & 0x7f) as usize) << (7 * k);
                if b & 0x80 == 0 {
                    tamam = true;
                    break;
                }
            }
            if !tamam {
                break;
            }
            j.saturating_add(n)
        } else {
            d.len()
        };
        if son > d.len() {
            break;
        }
        v.push((h >> 3 & 0xf, i, son));
        i = son;
    }
    v
}

/// Kodlayıcının verdiği dizi başlığı AV1'de "av1C" kaydı da olabilir: içindeki OBU'lar alınır.
fn av1_basligi(b: Vec<u8>) -> Vec<u8> {
    if b.len() > 4 && b[0] == 0x81 {
        b[4..].to_vec()
    } else {
        b
    }
}

/// Anahtar karede dizi başlığı yoksa ekler (yeni izleyici ve çözücü yeniden kurulumu onunla başlar).
/// AV1'de başlık zaman ayırıcıdan sonra gelmeli.
fn baslik_ekle(bytes: &[u8], bicim: Bicim, baslik: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(bytes.len() + baslik.len());
    if baslik.is_empty() || has_sps(bytes, bicim) {
        data.extend_from_slice(bytes);
        return data;
    }
    let yer = match bicim {
        Bicim::Av1 => obular(bytes).first().filter(|o| o.0 == OBU_ZAMAN_AYIRICI).map_or(0, |o| o.2),
        _ => 0,
    };
    data.extend_from_slice(&bytes[..yer]);
    data.extend_from_slice(baslik);
    data.extend_from_slice(&bytes[yer..]);
    data
}

/// Akışta dizi başlığı (H.264: NAL tür 7, HEVC: 33, AV1: dizi başlığı OBU'su) var mı?
fn has_sps(d: &[u8], bicim: Bicim) -> bool {
    if bicim == Bicim::Av1 {
        return obular(d).iter().any(|o| o.0 == OBU_DIZI_BASLIGI);
    }
    let mut i = 0;
    while i + 3 < d.len() {
        if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 {
            let sps = match bicim {
                Bicim::H264 => d[i + 3] & 0x1f == 7,
                Bicim::Hevc => d[i + 3] >> 1 & 0x3f == 33,
                Bicim::Av1 => false,
            };
            if sps {
                return true;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    false
}

impl HwEncoder {
    /// `gpu` ekran kartının donanım kodlayıcısını açar.
    pub fn new(gpu: &Gpu, bicim: Bicim, width: u32, height: u32, fps: u32, kbps: u32) -> Result<HwEncoder, String> {
        let bad = bicim.ad();
        unsafe {
            let ven = format!("VEN_{:04X}", gpu.vendor);
            let mut all = enum_hw(bicim, Some(gpu.luid));
            if all.is_empty() {
                all = enum_hw(bicim, None);
            }
            if all.is_empty() && bicim == Bicim::H264 {
                return Err("Bu bilgisayarda donanım H.264 kodlayıcı bulunamadı (ekran kartı sürücüsünü güncellemeyi dene).".into());
            }
            let activate = all
                .iter()
                .find(|a| attr_string(a, &MFT_ENUM_HARDWARE_VENDOR_ID_Attribute).is_some_and(|v| v.eq_ignore_ascii_case(&ven)))
                .ok_or_else(|| format!("{} için donanım {bad} kodlayıcı yok", gpu.adapter_name))?
                .clone();
            let name = attr_string(&activate, &MFT_FRIENDLY_NAME_Attribute).unwrap_or_else(|| format!("Donanım {bad}"));
            let mft: IMFTransform = activate.ActivateObject().map_err(|e| err("Kodlayıcı açılamadı", e))?;

            let attrs = mft.GetAttributes().map_err(|e| err("Kodlayıcı", e))?;
            if attrs.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) == 0 {
                return Err("Kodlayıcı eşzamansız değil (beklenmeyen sürücü)".into());
            }
            attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1).map_err(|e| err("Kodlayıcı kilidi", e))?;
            let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);

            let mut token = 0u32;
            let mut devmgr = None;
            MFCreateDXGIDeviceManager(&mut token, &mut devmgr).map_err(|e| err("DXGI aygıt yöneticisi", e))?;
            let devmgr = devmgr.unwrap();
            devmgr.ResetDevice(&gpu.device, token).map_err(|e| err("DXGI aygıt yöneticisi", e))?;
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, devmgr.as_raw() as usize).map_err(|e| err("Kodlayıcıya ekran kartı bağlanamadı", e))?;

            let codec: Option<ICodecAPI> = mft.cast().ok();
            let mut vbr = false;
            let fixed_rate = codec.is_none();
            if let Some(c) = &codec {
                // Ağ için sabit bit hızı, B kare yok, düşük gecikme, anahtar kare yalnızca istenince.
                let forced: Option<u32> = if cfg!(test) { std::env::var("MOKOKO_RC").ok().and_then(|x| x.parse().ok()) } else { None };
                // Intel Quick Sync sabit bit hızı kipinde hızı sonradan değiştirmeyi kabul eder görünür ama
                // uygulamaz (ölçüldü). Tepe sınırlı değişken kipte (tepe = ortalama) değişiklik hemen uygulanır.
                vbr = forced.map_or(gpu.vendor == 0x8086, |m| m == eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32);
                let rc = forced.unwrap_or(if vbr { eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32 } else { eAVEncCommonRateControlMode_CBR.0 as u32 });
                if c.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(rc)).is_err() {
                    vbr = false;
                }
                let _ = c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(kbps * 1000));
                if vbr {
                    let _ = c.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &VARIANT::from(kbps * 1000));
                }
                let _ = c.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                // Düzenli anahtar kare yok denecek kadar seyrek (5 dk): yeni izleyici, kayıp ve çözücü hatası zaten
                // anahtar kare istiyor. 10 sn'de birken her seferinde bütçeyi yiyip görüntüyü bulanıklaştırıyordu
                // (ölçüldü: yazıda ortalama 3,2 dB, en kötü karelerde 8 dB kayıp; oyunda 1,9 / 6,9 dB).
                if c.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps * deney("MOKOKO_GOP", 300))).is_err() {
                    let _ = c.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps * 10));
                }
                let _ = c.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                // Kare başına tampon: anahtar kareler bile ağı uzun süre tıkamasın.
                let _ = c.SetValue(&CODECAPI_AVEncCommonBufferSize, &VARIANT::from(kbps * 1000 / fps.max(1) * 4));
                // Intel'de 1080p60'a kadar daha özenli kodlama: aynı hız sınırında ~1–1,8 dB daha iyi, kare başına
                // ~2,5 ms daha uzun (ölçüldü). Daha büyük yayınlarda kare yetişmesi daha önemli.
                let kalite = if gpu.vendor == 0x8086 && width * height * fps <= 1920 * 1080 * 60 { 75 } else { 50 };
                let _ = c.SetValue(&CODECAPI_AVEncCommonQualityVsSpeed, &VARIANT::from(deney("MOKOKO_KALITE", kalite)));
            }

            let out = cikis_turu(bicim, width, height, fps, kbps).map_err(|e| err("Ortam türü", e))?;
            mft.SetOutputType(0, &out, 0)
                .map_err(|e| err(&format!("Kodlayıcı {width}×{height} {fps} FPS'yi desteklemiyor"), e))?;

            let mut set_in = false;
            for i in 0..32 {
                let Ok(t) = mft.GetInputAvailableType(0, i) else { break };
                if t.GetGUID(&MF_MT_SUBTYPE).ok() != Some(MFVideoFormat_NV12) {
                    continue;
                }
                t.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height)).map_err(|e| err("Girdi türü", e))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1)).map_err(|e| err("Girdi türü", e))?;
                let _ = t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32);
                mft.SetInputType(0, &t, 0).map_err(|e| err("Girdi türü (NV12)", e))?;
                set_in = true;
                break;
            }
            if !set_in {
                return Err("Kodlayıcı NV12 girdiyi kabul etmiyor".into());
            }

            let info = mft.GetOutputStreamInfo(0).map_err(|e| err("Kodlayıcı", e))?;
            let provides_samples = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
            let seq_header = out_seq_header(&mft, bicim);

            let events: IMFMediaEventGenerator = mft.cast().map_err(|e| err("Kodlayıcı olayları", e))?;
            mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0).ok();
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(|e| err("Kodlayıcı başlatılamadı", e))?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(|e| err("Kodlayıcı başlatılamadı", e))?;

            Ok(HwEncoder {
                activate,
                mft,
                events,
                codec,
                _devmgr: devmgr,
                provides_samples,
                out_size: info.cbSize.max(1 << 20),
                need: 0,
                seq_header,
                name,
                width,
                height,
                fps,
                bicim,
                kbps,
                frame_dur: 10_000_000 / fps.max(1) as i64,
                fixed_rate,
                vbr,
            })
        }
    }

    /// Kodlayıcı yeni girdi kabul ediyor mu?
    pub fn wants_input(&self) -> bool {
        self.need > 0
    }

    /// Bekleyen olayları işler; hazır kodlanmış kareleri döner.
    pub fn poll(&mut self) -> Result<Vec<EncodedFrame>, String> {
        let mut out = Vec::new();
        loop {
            let ev = match unsafe { self.events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(e) => e,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => break,
                Err(e) => return Err(err("Kodlayıcı olayı", e)),
            };
            let t = unsafe { ev.GetType() }.unwrap_or(0);
            if t == METransformNeedInput.0 as u32 {
                self.need += 1;
            } else if t == METransformHaveOutput.0 as u32 {
                if let Some(f) = self.take_output()? {
                    out.push(f);
                }
            } else if t == MEError.0 as u32 {
                let st = unsafe { ev.GetStatus() }.unwrap_or_default();
                return Err(format!("Kodlayıcı hatası (0x{:08X})", st.0 as u32));
            }
        }
        Ok(out)
    }

    fn take_output(&mut self) -> Result<Option<EncodedFrame>, String> {
        let kendi = (!self.provides_samples).then_some(self.out_size);
        cikti_al(&self.mft, kendi, self.bicim, &mut self.seq_header)
    }

    /// NV12 dokusunu kodlamaya verir. `wants_input()` doğruyken çağrılmalı.
    pub fn encode(&mut self, tex: &ID3D11Texture2D, ts_ms: u64, force_key: bool) -> Result<(), String> {
        unsafe {
            if force_key {
                if let Some(c) = &self.codec {
                    let _ = c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32));
                }
            }
            let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false).map_err(|e| err("Doku tamponu", e))?;
            if let Ok(b2) = buf.cast::<IMF2DBuffer>() {
                if let Ok(n) = b2.GetContiguousLength() {
                    let _ = buf.SetCurrentLength(n);
                }
            }
            let s = MFCreateSample().map_err(|e| err("Örnek", e))?;
            s.AddBuffer(&buf).map_err(|e| err("Örnek", e))?;
            s.SetSampleTime(ts_ms as i64 * 10_000).ok();
            s.SetSampleDuration(self.frame_dur).ok();
            self.mft.ProcessInput(0, &s, 0).map_err(|e| err("Kodlayıcıya kare verilemedi", e))?;
            self.need = self.need.saturating_sub(1);
            Ok(())
        }
    }

    /// Bit hızını kodlama sırasında değiştirir (%5'ten küçük değişiklikler yok sayılır).
    pub fn set_bitrate(&mut self, kbps: u32) {
        if (kbps as i64 - self.kbps as i64).unsigned_abs() * 20 < self.kbps as u64 {
            return;
        }
        if let Some(c) = &self.codec {
            if self.fixed_rate {
                return;
            }
            if self.vbr {
                // Önce tepe, sonra ortalama (ortalama tepeyi aşamaz)
                if kbps > self.kbps {
                    let _ = unsafe { c.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &VARIANT::from(kbps * 1000)) };
                }
            }
            let r = unsafe { c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(kbps * 1000)) };
            if self.vbr && kbps < self.kbps {
                let _ = unsafe { c.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &VARIANT::from(kbps * 1000)) };
            }
            // Gerçekten uygulandı mı? Uygulanmadıysa kodlayıcı yeniden kurularak değiştirilecek.
            let back = unsafe { c.GetValue(&CODECAPI_AVEncCommonMeanBitRate) }.ok().and_then(|v| u32::try_from(&v).ok());
            // (Sürücü değeri yuvarlayabilir; küçük fark uygulanmadığı anlamına gelmez.)
            if r.is_err() || back.is_some_and(|b| b.abs_diff(kbps * 1000) > kbps * 100) {
                self.fixed_rate = true;
                return;
            }
            self.kbps = kbps;
        }
    }

    pub fn bitrate(&self) -> u32 {
        self.kbps
    }
}

/// Kodlanmış akışın türü
fn cikis_turu(bicim: Bicim, width: u32, height: u32, fps: u32, kbps: u32) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let out = MFCreateMediaType()?;
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        out.SetGUID(&MF_MT_SUBTYPE, &altbicim(bicim))?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, kbps * 1000)?;
        out.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
        out.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
        out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
        out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        let profil = match bicim {
            Bicim::H264 => eAVEncH264VProfile_High.0 as u32,
            Bicim::Hevc => eAVEncH265VProfile_Main_420_8.0 as u32,
            Bicim::Av1 => eAVEncAV1VProfile_Main_420_8.0 as u32,
        };
        out.SetUINT32(&MF_MT_MPEG2_PROFILE, profil)?;
        let _ = out.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32);
        let _ = out.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32);
        let _ = out.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32);
        let _ = out.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32);
        Ok(out)
    }
}

/// Kodlayıcının hazır karesi (yoksa `None`). `kendi`: çıktının belleğini biz veriyoruz (boyu).
fn cikti_al(mft: &IMFTransform, kendi: Option<u32>, bicim: Bicim, baslik: &mut Vec<u8>) -> Result<Option<EncodedFrame>, String> {
    unsafe {
        let sample = match kendi {
            None => None,
            Some(n) => {
                let s = MFCreateSample().map_err(|e| err("Örnek", e))?;
                let b = MFCreateMemoryBuffer(n).map_err(|e| err("Tampon", e))?;
                s.AddBuffer(&b).map_err(|e| err("Tampon", e))?;
                Some(s)
            }
        };
        let mut buf = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(sample), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
        let mut status = 0u32;
        let r = mft.ProcessOutput(0, &mut buf, &mut status);
        let [mut b] = buf;
        let sample = ManuallyDrop::take(&mut b.pSample);
        ManuallyDrop::drop(&mut b.pEvents);
        match r {
            Ok(()) => {}
            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                // Çıkış türü yeniden anlaşılmalı (bazı sürücüler başta yapar).
                if let Ok(t) = mft.GetOutputAvailableType(0, 0) {
                    let _ = mft.SetOutputType(0, &t, 0);
                }
                *baslik = out_seq_header(mft, bicim);
                return Ok(None);
            }
            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
            Err(e) => return Err(err("Kodlama", e)),
        }
        let Some(sample) = sample else { return Ok(None) };
        let key = sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0;
        let time = sample.GetSampleTime().unwrap_or(0);
        let buffer = sample.ConvertToContiguousBuffer().map_err(|e| err("Çıktı", e))?;
        let mut p = std::ptr::null_mut();
        let mut len = 0u32;
        buffer.Lock(&mut p, None, Some(&mut len)).map_err(|e| err("Çıktı", e))?;
        let bytes = std::slice::from_raw_parts(p, len as usize);
        let data = if key { baslik_ekle(bytes, bicim, baslik) } else { bytes.to_vec() };
        let _ = buffer.Unlock();
        Ok(Some(EncodedFrame { data, key, ts_ms: (time / 10_000).max(0) as u32 }))
    }
}

/// Windows'un işlemciyle çalışan H.264 kodlayıcısı: ekran kartı kodlayamayan bilgisayarlarda kamera için.
pub struct Yazilim {
    mft: IMFTransform,
    codec: Option<ICodecAPI>,
    baslik: Vec<u8>,
    en_buyuk: u32,
    kare_suresi: i64,
    hazir: Vec<EncodedFrame>,
    pub kbps: u32,
}

unsafe impl Send for Yazilim {}

impl Yazilim {
    pub fn yeni(w: u32, h: u32, fps: u32, kbps: u32) -> Result<Yazilim, String> {
        let kur = || -> windows::core::Result<Yazilim> {
            unsafe {
                let mft: IMFTransform = CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER)?;
                let codec: Option<ICodecAPI> = mft.cast().ok();
                if let Some(c) = &codec {
                    let _ = c.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32));
                    let _ = c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(kbps * 1000));
                    let _ = c.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                    let _ = c.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps * 300));
                    let _ = c.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                }
                mft.SetOutputType(0, &cikis_turu(Bicim::H264, w, h, fps, kbps)?, 0)?;
                let g = MFCreateMediaType()?;
                g.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                g.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
                g.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
                g.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
                g.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
                g.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                mft.SetInputType(0, &g, 0)?;
                let en_buyuk = mft.GetOutputStreamInfo(0)?.cbSize.max(w * h * 3 / 2);
                let baslik = out_seq_header(&mft, Bicim::H264);
                mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
                mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
                Ok(Yazilim { mft, codec, baslik, en_buyuk, kare_suresi: 10_000_000 / fps.max(1) as i64, hazir: Vec::new(), kbps })
            }
        };
        kur().map_err(|e| err("H.264 kodlayıcı açılamadı", e))
    }

    /// NV12 kareyi kodlar.
    pub fn ver(&mut self, nv12: &[u8], ts_ms: u64, anahtar: bool) -> Result<(), String> {
        let ornek = || -> windows::core::Result<IMFSample> {
            unsafe {
                let b = MFCreateMemoryBuffer(nv12.len() as u32)?;
                let mut p = std::ptr::null_mut();
                b.Lock(&mut p, None, None)?;
                std::ptr::copy_nonoverlapping(nv12.as_ptr(), p, nv12.len());
                b.Unlock()?;
                b.SetCurrentLength(nv12.len() as u32)?;
                let s = MFCreateSample()?;
                s.AddBuffer(&b)?;
                s.SetSampleTime(ts_ms as i64 * 10_000)?;
                s.SetSampleDuration(self.kare_suresi)?;
                Ok(s)
            }
        };
        let ornek = ornek().map_err(|e| err("Örnek", e))?;
        if let Some(c) = self.codec.as_ref().filter(|_| anahtar) {
            let _ = unsafe { c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32)) };
        }
        unsafe { self.mft.ProcessInput(0, &ornek, 0) }.map_err(|e| err("Kodlayıcıya kare verilemedi", e))?;
        while let Some(f) = cikti_al(&self.mft, Some(self.en_buyuk), Bicim::H264, &mut self.baslik)? {
            self.hazir.push(f);
        }
        Ok(())
    }

    pub fn al(&mut self) -> Result<Vec<EncodedFrame>, String> {
        Ok(std::mem::take(&mut self.hazir))
    }

    pub fn hiz(&mut self, kbps: u32) {
        if let Some(c) = &self.codec {
            let _ = unsafe { c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(kbps * 1000)) };
        }
        self.kbps = kbps;
    }
}

fn out_seq_header(mft: &IMFTransform, bicim: Bicim) -> Vec<u8> {
    let v = unsafe {
        let Ok(t) = mft.GetOutputCurrentType(0) else { return Vec::new() };
        let Ok(n) = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) else { return Vec::new() };
        let mut v = vec![0u8; n as usize];
        if t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut v, None).is_err() {
            return Vec::new();
        }
        v
    };
    if bicim == Bicim::Av1 {
        av1_basligi(v)
    } else {
        v
    }
}

impl Drop for HwEncoder {
    fn drop(&mut self) {
        unsafe {
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            let _ = self.activate.ShutdownObject();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AV1 anahtar karesinde dizi başlığı yoksa zaman ayırıcıdan sonra eklenir; varsa dokunulmaz.
    #[test]
    fn av1_dizi_basligi() {
        let ayirici = [0x12, 0x00];
        let baslik = [0x0a, 0x03, 0xaa, 0xbb, 0xcc];
        let kare = [0x32, 0x02, 0x11, 0x22];
        let tu: Vec<u8> = ayirici.iter().chain(&kare).copied().collect();
        assert_eq!(obular(&tu).iter().map(|o| o.0).collect::<Vec<_>>(), [2, 6]);
        assert!(!has_sps(&tu, Bicim::Av1));
        let ekli = baslik_ekle(&tu, Bicim::Av1, &baslik);
        assert_eq!(ekli, [&ayirici[..], &baslik, &kare].concat());
        assert!(has_sps(&ekli, Bicim::Av1));
        assert_eq!(baslik_ekle(&ekli, Bicim::Av1, &baslik), ekli);
        // av1C kaydı: 4 baytlık başlıktan sonra OBU'lar
        assert_eq!(av1_basligi([&[0x81, 0x00, 0x0c, 0x00][..], &baslik].concat()), baslik);
        // Zaman ayırıcısız dizi ve bozuk boyut
        assert_eq!(baslik_ekle(&kare, Bicim::Av1, &baslik), [&baslik[..], &kare].concat());
        assert_eq!(obular(&[0x32, 0x09, 0x00]).len(), 0);
        // H.264'te SPS yoksa başa eklenir
        let idr = [0, 0, 0, 1, 0x65, 0x88];
        let sps = [0, 0, 0, 1, 0x67, 0x64];
        assert_eq!(baslik_ekle(&idr, Bicim::H264, &sps), [&sps[..], &idr].concat());
        assert_eq!(baslik_ekle(&[&sps[..], &idr].concat(), Bicim::H264, &sps), [&sps[..], &idr].concat());
    }

    /// Intel'in HEVC kodlayıcısı kapanınca donanım oturumunu geri vermiyor; oturum D3D aygıtına bağlı (aynı
    /// aygıtta 8. açılış başarısız). Her açılışta aygıt da yenilenince sınır yok (`pipeline::kodlayici_yenile`).
    #[test]
    #[ignore]
    fn tekrar_tekrar_acilir() {
        super::super::capture::init_thread();
        let luid = super::super::gpu::adapter_luids()[0];
        let mut gpu = Gpu::new(Some(luid)).unwrap();
        for b in [Bicim::H264, Bicim::Hevc] {
            for i in 0..30u32 {
                if gpu.vendor == 0x8086 {
                    gpu = Gpu::new(Some(luid)).unwrap();
                }
                HwEncoder::new(&gpu, b, 1280 + i * 16, 720, 30, 3000).unwrap_or_else(|e| panic!("{} {i}. açılış: {e}", b.ad()));
            }
        }
    }

    /// Her ekran kartında her biçimin açılıp açılmadığı ve hızının değişip değişmediği.
    #[test]
    #[ignore]
    fn kartlar() {
        super::super::capture::init_thread();
        println!("kodlanabilen: {:?}", kodlanabilen());
        for luid in super::super::gpu::adapter_luids() {
            for b in Bicim::HEPSI {
                let gpu = Gpu::new(Some(luid)).unwrap();
                println!("{} {}: {:?}", gpu.adapter_name, b.ad(), unsafe { enum_hw(b, Some(luid)) }.iter().map(|a| unsafe { attr_string(a, &MFT_FRIENDLY_NAME_Attribute) }).collect::<Vec<_>>());
                for (w, h, f) in [(1920, 1080, 60), (2560, 1440, 60), (2560, 1440, 120), (3840, 2160, 120)] {
                    match HwEncoder::new(&gpu, b, w, h, f, 16_000) {
                        Ok(mut e) => {
                            e.set_bitrate(8000);
                            println!("  {w}x{h}@{f} açıldı, 8000 -> {} sabit {}", e.kbps, e.fixed_rate);
                        }
                        Err(x) => println!("  {w}x{h}@{f}: {x}"),
                    }
                }
            }
        }
    }

    /// Hangi hız denetimi kipinde bit hızı kodlama sırasında değiştirilebiliyor? (her ekran kartında)
    #[test]
    #[ignore]
    fn bit_hizi_degisebilir_mi() {
        super::super::capture::init_thread();
        for luid in super::super::gpu::adapter_luids() {
            let Ok(gpu) = Gpu::new(Some(luid)) else { continue };
            for rc in [0u32, 1, 2, 4, 5, 6] {
                std::env::set_var("MOKOKO_RC", rc.to_string());
                match HwEncoder::new(&gpu, Bicim::H264, 1920, 1080, 60, 8000) {
                    Ok(e) => {
                        let c = e.codec.as_ref().unwrap();
                        let m = unsafe { c.IsModifiable(&CODECAPI_AVEncCommonMeanBitRate) };
                        let set = unsafe { c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(3_000_000u32)) };
                        let g = unsafe { c.GetValue(&CODECAPI_AVEncCommonMeanBitRate) }.ok().and_then(|v| u32::try_from(&v).ok());
                        let rcg = unsafe { c.GetValue(&CODECAPI_AVEncCommonRateControlMode) }.ok().and_then(|v| u32::try_from(&v).ok());
                        println!("{} | kip {rc} (okunan {rcg:?}): değiştirilebilir {:?}, ayar {:?}, okunan {:?}", e.name, m, set.is_ok(), g);
                    }
                    Err(x) => println!("{} | kip {rc}: açılamadı {x}", gpu.adapter_name),
                }
            }
            std::env::remove_var("MOKOKO_RC");
            match HwEncoder::new(&gpu, Bicim::H264, 1920, 1080, 60, 8000) {
                Ok(mut e) => {
                    e.set_bitrate(3000);
                    let c = e.codec.as_ref().unwrap();
                    let g = unsafe { c.GetValue(&CODECAPI_AVEncCommonMeanBitRate) }.ok().and_then(|v| u32::try_from(&v).ok());
                    let rcg = unsafe { c.GetValue(&CODECAPI_AVEncCommonRateControlMode) }.ok().and_then(|v| u32::try_from(&v).ok());
                    println!("{} | kendi seçimi: kip {rcg:?}, sabit {}, 3000'e ayarlanınca okunan {g:?}", e.name, e.fixed_rate);
                }
                Err(x) => println!("{} | kendi seçimi: açılamadı {x}", gpu.adapter_name),
            }
            for (w, h, fps) in [(2560, 1440, 120), (3840, 2160, 60), (3840, 2160, 120)] {
                let r = HwEncoder::new(&gpu, Bicim::H264, w, h, fps, 30_000).map(|e| e.name.clone());
                println!("{} | {w}×{h} {fps} FPS: {:?}", gpu.adapter_name, r);
            }
        }
    }
}
