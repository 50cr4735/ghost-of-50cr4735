//! Direct3D 11: ekranlar ve ekran kartları, aygıt oluşturma, BGRA → NV12 dönüştürme ve ölçekleme
//! (ekran kartının video işlemcisiyle; işlemciye yük bindirmez).

use std::mem::ManuallyDrop;
use windows::core::{Interface, BOOL};
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW, ENUM_CURRENT_SETTINGS, HMONITOR, MONITORINFO};

pub fn err(ctx: &str, e: windows::core::Error) -> String {
    format!("{ctx}: {} (0x{:08X})", e.message(), e.code().0 as u32)
}

/// Bir ekran (monitör).
#[derive(Clone, Debug)]
pub struct Monitor {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub primary: bool,
    pub hmonitor: isize,
    pub adapter_luid: (u32, i32),
    pub adapter_name: String,
    pub vendor: u32,
}

fn wide(s: &[u16]) -> String {
    let n = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

fn adapters() -> Result<Vec<IDXGIAdapter1>, String> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| err("DXGI", e))?;
        let mut v = Vec::new();
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            i += 1;
            let d = a.GetDesc1().map_err(|e| err("Ekran kartı", e))?;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            v.push(a);
        }
        Ok(v)
    }
}

/// Donanım ekran kartlarının kimlikleri (LUID).
pub fn adapter_luids() -> Vec<(u32, i32)> {
    adapters()
        .unwrap_or_default()
        .iter()
        .filter_map(|a| unsafe { a.GetDesc1() }.ok().map(|d| (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart)))
        .collect()
}

/// Masaüstüne bağlı ekranlar (birincil ekran önce).
pub fn monitors() -> Result<Vec<Monitor>, String> {
    let mut out = Vec::new();
    unsafe {
        for a in adapters()? {
            let d = a.GetDesc1().map_err(|e| err("Ekran kartı", e))?;
            let mut j = 0;
            while let Ok(o) = a.EnumOutputs(j) {
                j += 1;
                let Ok(od) = o.GetDesc() else { continue };
                if !od.AttachedToDesktop.as_bool() {
                    continue;
                }
                let r: RECT = od.DesktopCoordinates;
                let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
                let refresh = if EnumDisplaySettingsW(windows::core::PCWSTR(od.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
                    dm.dmDisplayFrequency
                } else {
                    60
                };
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let primary = GetMonitorInfoW(od.Monitor, &mut mi).as_bool() && mi.dwFlags & 1 != 0;
                out.push(Monitor {
                    index: 0,
                    name: String::new(),
                    width: (r.right - r.left) as u32,
                    height: (r.bottom - r.top) as u32,
                    refresh,
                    primary,
                    hmonitor: od.Monitor.0 as isize,
                    adapter_luid: (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart),
                    adapter_name: wide(&d.Description),
                    vendor: d.VendorId,
                });
            }
        }
    }
    out.sort_by_key(|m| !m.primary);
    for (i, m) in out.iter_mut().enumerate() {
        m.index = i;
        m.name = format!(
            "Ekran {}{} — {}×{}, {} Hz",
            i + 1,
            if m.primary { " (ana)" } else { "" },
            m.width,
            m.height,
            m.refresh
        );
    }
    Ok(out)
}

pub fn hmonitor(m: &Monitor) -> HMONITOR {
    HMONITOR(m.hmonitor as *mut _)
}

/// Bir ekran kartı üzerinde Direct3D 11 aygıtı.
pub struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub vendor: u32,
    pub adapter_name: String,
}

// Aygıt çoklu iş parçacığı korumalı açılır; arayüzler iş parçacıkları arasında taşınabilir.
unsafe impl Send for Gpu {}

impl Gpu {
    /// `luid` ekran kartında aygıt açar (yoksa ilk donanım kartında).
    pub fn new(luid: Option<(u32, i32)>) -> Result<Gpu, String> {
        unsafe {
            let list = adapters()?;
            let adapter = list
                .iter()
                .find(|a| {
                    let d = a.GetDesc1().unwrap_or_default();
                    luid.is_none_or(|l| (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart) == l)
                })
                .or(list.first())
                .ok_or("Ekran kartı bulunamadı")?
                .clone();
            let desc = adapter.GetDesc1().map_err(|e| err("Ekran kartı", e))?;
            let mut device = None;
            let mut context = None;
            let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
            let mut got = D3D_FEATURE_LEVEL::default();
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut got),
                Some(&mut context),
            )
            .map_err(|e| err("Direct3D 11 aygıtı açılamadı", e))?;
            let device: ID3D11Device = device.ok_or("Direct3D 11 aygıtı yok")?;
            let context = context.ok_or("Direct3D 11 bağlamı yok")?;
            // Yakalama, dönüştürme ve kodlayıcı aynı aygıtı farklı iş parçacıklarından kullanır.
            if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                let _ = mt.SetMultithreadProtected(true);
            }
            Ok(Gpu { device, context, vendor: desc.VendorId, adapter_name: wide(&desc.Description) })
        }
    }
}

fn texture(dev: &ID3D11Device, w: u32, h: u32, fmt: DXGI_FORMAT, bind: D3D11_BIND_FLAG) -> windows::core::Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: fmt,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut t = None;
    unsafe { dev.CreateTexture2D(&desc, None, Some(&mut t))? };
    Ok(t.unwrap())
}

/// BGRA (herhangi bir boyut) → NV12 (hedef boyut), BT.709 sınırlı aralık. Çıkış dokuları halka hâlinde
/// döner: kodlayıcı bir kareyi kodlarken sonraki kareler başka dokuya yazılır.
pub struct Converter {
    vdev: ID3D11VideoDevice,
    vctx: ID3D11VideoContext,
    en: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
    ctx: ID3D11DeviceContext,
    input: ID3D11Texture2D,
    input_view: ID3D11VideoProcessorInputView,
    outputs: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
    next: usize,
    pub in_w: u32,
    pub in_h: u32,
    pub out_w: u32,
    pub out_h: u32,
}

unsafe impl Send for Converter {}

impl Converter {
    pub fn new(gpu: &Gpu, in_w: u32, in_h: u32, out_w: u32, out_h: u32, fps: u32, pool: usize) -> Result<Converter, String> {
        unsafe {
            let vdev: ID3D11VideoDevice = gpu.device.cast().map_err(|e| err("Video işlemcisi yok", e))?;
            let vctx: ID3D11VideoContext = gpu.context.cast().map_err(|e| err("Video bağlamı yok", e))?;
            let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: DXGI_RATIONAL { Numerator: fps, Denominator: 1 },
                InputWidth: in_w,
                InputHeight: in_h,
                OutputFrameRate: DXGI_RATIONAL { Numerator: fps, Denominator: 1 },
                OutputWidth: out_w,
                OutputHeight: out_h,
                Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
            };
            let en = vdev.CreateVideoProcessorEnumerator(&desc).map_err(|e| err("Video işlemcisi", e))?;
            let vp = vdev.CreateVideoProcessor(&en, 0).map_err(|e| err("Video işlemcisi", e))?;

            let input = texture(&gpu.device, in_w, in_h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)
                .map_err(|e| err("Doku", e))?;
            let ivd = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } },
            };
            let mut input_view = None;
            vdev.CreateVideoProcessorInputView(&input, &en, &ivd, Some(&mut input_view)).map_err(|e| err("Giriş görünümü", e))?;

            let ovd = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
            };
            let mut outputs = Vec::new();
            for _ in 0..pool {
                // Bazı kodlayıcılar "video kodlayıcı" bağlamasını ister; desteklenmiyorsa onsuz dene.
                let t = texture(&gpu.device, out_w, out_h, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET | D3D11_BIND_VIDEO_ENCODER)
                    .or_else(|_| texture(&gpu.device, out_w, out_h, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET))
                    .map_err(|e| err("NV12 dokusu", e))?;
                let mut v = None;
                vdev.CreateVideoProcessorOutputView(&t, &en, &ovd, Some(&mut v)).map_err(|e| err("Çıkış görünümü", e))?;
                outputs.push((t, v.unwrap()));
            }

            // Renk uzayı: tam aralık sRGB → BT.709 sınırlı aralık (H.264'ün varsayılanı).
            if let Ok(v1) = vctx.cast::<ID3D11VideoContext1>() {
                v1.VideoProcessorSetStreamColorSpace1(&vp, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
                v1.VideoProcessorSetOutputColorSpace1(&vp, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
            } else {
                let rgb = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 };
                let yuv = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: (1 << 2) | (1 << 4) };
                vctx.VideoProcessorSetStreamColorSpace(&vp, 0, &rgb);
                vctx.VideoProcessorSetOutputColorSpace(&vp, &yuv);
            }
            vctx.VideoProcessorSetStreamFrameFormat(&vp, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            vctx.VideoProcessorSetStreamAutoProcessingMode(&vp, 0, false);
            let full_out = RECT { left: 0, top: 0, right: out_w as i32, bottom: out_h as i32 };
            vctx.VideoProcessorSetOutputTargetRect(&vp, true, Some(&full_out));

            Ok(Converter {
                vdev,
                vctx,
                en,
                vp,
                ctx: gpu.context.clone(),
                input,
                input_view: input_view.unwrap(),
                outputs,
                next: 0,
                in_w,
                in_h,
                out_w,
                out_h,
            })
        }
    }

    /// Yakalanan kareyi kopyalar (yakalama tamponu hemen geri verilebilsin).
    pub fn load(&self, src: &ID3D11Texture2D) {
        unsafe { self.ctx.CopyResource(&self.input, src) };
    }

    /// Son yüklenen kareyi dönüştürür, NV12 dokusunu döner.
    pub fn convert(&mut self) -> Result<ID3D11Texture2D, String> {
        let (tex, view) = &self.outputs[self.next];
        self.next = (self.next + 1) % self.outputs.len();
        let stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: BOOL(1),
            OutputIndex: 0,
            InputFrameOrField: 0,
            PastFrames: 0,
            FutureFrames: 0,
            ppPastSurfaces: std::ptr::null_mut(),
            pInputSurface: ManuallyDrop::new(Some(self.input_view.clone())),
            ppFutureSurfaces: std::ptr::null_mut(),
            ppPastSurfacesRight: std::ptr::null_mut(),
            pInputSurfaceRight: ManuallyDrop::new(None),
            ppFutureSurfacesRight: std::ptr::null_mut(),
        };
        let streams = [stream];
        let r = unsafe { self.vctx.VideoProcessorBlt(&self.vp, view, 0, &streams) };
        let [mut s] = streams;
        unsafe { ManuallyDrop::drop(&mut s.pInputSurface) };
        r.map_err(|e| err("Dönüştürme", e))?;
        let _ = (&self.vdev, &self.en);
        Ok(tex.clone())
    }
}

/// Kaynak boyutundan, en fazla `max_h` yükseklikte, en-boy oranı korunmuş çift sayılı hedef boyut.
pub fn target_size(src_w: u32, src_h: u32, max_h: u32) -> (u32, u32) {
    let even = |x: f64| ((x / 2.0).round() as u32 * 2).max(2);
    if src_h <= max_h {
        (even(src_w as f64), even(src_h as f64))
    } else {
        let h = max_h as f64;
        (even(src_w as f64 * h / src_h as f64), even(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hedef_boyut() {
        assert_eq!(target_size(1920, 1080, 720), (1280, 720));
        assert_eq!(target_size(1920, 1080, 2160), (1920, 1080));
        assert_eq!(target_size(3840, 2160, 1440), (2560, 1440));
        assert_eq!(target_size(2560, 1080, 1080), (2560, 1080));
        assert_eq!(target_size(1366, 768, 720), (1280, 720));
    }

    #[test]
    fn ekranlar() {
        let m = monitors().unwrap();
        println!("{m:#?}");
        assert!(!m.is_empty());
    }
}
