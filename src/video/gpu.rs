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

pub(super) fn wide(s: &[u16]) -> String {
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
    pub luid: (u32, i32),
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
            crate::oncelik::ekran_karti(&device);
            Ok(Gpu { device, context, vendor: desc.VendorId, luid: (desc.AdapterLuid.LowPart, desc.AdapterLuid.HighPart), adapter_name: wide(&desc.Description) })
        }
    }
}

pub(super) fn texture(dev: &ID3D11Device, w: u32, h: u32, fmt: DXGI_FORMAT, bind: D3D11_BIND_FLAG) -> windows::core::Result<ID3D11Texture2D> {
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

/// BGRA (herhangi bir boyut) → NV12 (hedef boyut), BT.709 sınırlı aralık. Yakalanan doku araya kopya girmeden okunur.
/// Çıkış dokuları halka hâlinde döner: kodlayıcı bir kareyi kodlarken sonraki kareler başka dokuya yazılır.
pub struct Converter {
    vdev: ID3D11VideoDevice,
    vctx: ID3D11VideoContext,
    en: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    /// Yakalama havuzundaki dokular ve giriş görünümleri
    girisler: Vec<(ID3D11Texture2D, ID3D11VideoProcessorInputView)>,
    /// Sürücü yakalanan dokuyu doğrudan okuyamıyorsa kareler önce buraya kopyalanır
    kopya: Option<(ID3D11Texture2D, ID3D11VideoProcessorInputView)>,
    outputs: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
    /// Rengi önce ayrı bir adımda çevrilecekse (`giris_rengi`)
    renk: Option<Box<Converter>>,
    next: usize,
    son: Option<ID3D11Texture2D>,
    pub in_w: u32,
    pub in_h: u32,
    pub out_w: u32,
    pub out_h: u32,
}

/// Yakalama havuzundaki doku sayısından çok görünüm saklanmaz (yeniden açılan yakalama yeni dokularla gelir).
const GIRIS_EN_COK: usize = 4;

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
                // "Kalite" kipi Intel ve NVIDIA'da birebir aynı görüntüyü veriyor (ölçüldü).
                Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
            };
            let en = vdev.CreateVideoProcessorEnumerator(&desc).map_err(|e| err("Video işlemcisi", e))?;
            let vp = vdev.CreateVideoProcessor(&en, 0).map_err(|e| err("Video işlemcisi", e))?;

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
            let kaynak = RECT { left: 0, top: 0, right: in_w as i32, bottom: in_h as i32 };
            vctx.VideoProcessorSetStreamSourceRect(&vp, 0, true, Some(&kaynak));

            Ok(Converter {
                vdev,
                vctx,
                en,
                vp,
                device: gpu.device.clone(),
                ctx: gpu.context.clone(),
                girisler: Vec::new(),
                kopya: None,
                outputs,
                renk: None,
                next: 0,
                son: None,
                in_w,
                in_h,
                out_w,
                out_h,
            })
        }
    }

    /// Girişin renkleri. `None`: sRGB. `Some((tam, hd))`: YCbCr (NV12); `tam`: 0–255 (yoksa 16–235), `hd`: BT.709 (yoksa
    /// BT.601)
    pub fn giris_rengi(&mut self, gpu: &Gpu, mut ycbcr: Option<(bool, bool)>) -> Result<(), String> {
        self.renk = None;
        if ycbcr.is_some_and(|(_, hd)| !hd) && (self.in_w, self.in_h) != (self.out_w, self.out_h) {
            // NVIDIA, BT.601'i tek adımda hem çevirip hem küçültünce kontrastı bozuyor (beyaz 235 yerine 199 çıkıyor).
            let mut c = Converter::new(gpu, self.in_w, self.in_h, self.in_w, self.in_h, 60, 1)?;
            c.giris_rengi(gpu, ycbcr)?;
            self.renk = Some(Box::new(c));
            ycbcr = Some((false, true));
        }
        let (uzay, eski) = match ycbcr {
            None => (DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, 0),
            Some((true, false)) => (DXGI_COLOR_SPACE_YCBCR_FULL_G22_NONE_P709_X601, 2 << 4),
            Some((true, true)) => (DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709, 1 << 2 | 2 << 4),
            Some((false, false)) => (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601, 1 << 4),
            Some((false, true)) => (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, 1 << 2 | 1 << 4),
        };
        unsafe {
            match self.vctx.cast::<ID3D11VideoContext1>() {
                Ok(v1) => v1.VideoProcessorSetStreamColorSpace1(&self.vp, 0, uzay),
                Err(_) => self.vctx.VideoProcessorSetStreamColorSpace(&self.vp, 0, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: eski }),
            }
        }
        Ok(())
    }

    fn gorunum(&self, t: &ID3D11Texture2D) -> windows::core::Result<ID3D11VideoProcessorInputView> {
        let d = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } },
        };
        let mut v = None;
        unsafe { self.vdev.CreateVideoProcessorInputView(t, &self.en, &d, Some(&mut v))? };
        Ok(v.unwrap())
    }

    /// `src`nin okunacağı görünüm
    fn giris(&mut self, src: &ID3D11Texture2D) -> Result<ID3D11VideoProcessorInputView, String> {
        if self.kopya.is_none() {
            if let Some((_, v)) = self.girisler.iter().find(|(t, _)| t == src) {
                return Ok(v.clone());
            }
            if let Ok(v) = self.gorunum(src) {
                if self.girisler.len() == GIRIS_EN_COK {
                    self.girisler.remove(0);
                }
                self.girisler.push((src.clone(), v.clone()));
                return Ok(v);
            }
            let t = texture(&self.device, self.in_w, self.in_h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)
                .map_err(|e| err("Doku", e))?;
            let v = self.gorunum(&t).map_err(|e| err("Giriş görünümü", e))?;
            self.kopya = Some((t, v));
        }
        let (t, v) = self.kopya.as_ref().unwrap();
        let b = D3D11_BOX { left: 0, top: 0, front: 0, right: self.in_w, bottom: self.in_h, back: 1 };
        unsafe { self.ctx.CopySubresourceRegion(t, 0, 0, 0, 0, src, 0, Some(&b)) };
        Ok(v.clone())
    }

    /// Yakalanan karenin sol üstteki `in_w`×`in_h` bölümünü dönüştürür, NV12 dokusunu döner. (Pencere küçülürken yakalama
    /// dokusu görüntüden büyük olabilir; kalanı eski/boş içeriktir.) Ekran kartı `src`yi bu işlev döndükten sonra okur:
    /// yakalama tamponu hemen geri verilmemeli.
    pub fn convert(&mut self, src: &ID3D11Texture2D) -> Result<ID3D11Texture2D, String> {
        let cevrilen = self.renk.as_mut().map(|c| c.convert(src)).transpose()?;
        let giris = self.giris(cevrilen.as_ref().unwrap_or(src))?;
        let (tex, view) = &self.outputs[self.next];
        self.next = (self.next + 1) % self.outputs.len();
        let stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: BOOL(1),
            OutputIndex: 0,
            InputFrameOrField: 0,
            PastFrames: 0,
            FutureFrames: 0,
            ppPastSurfaces: std::ptr::null_mut(),
            pInputSurface: ManuallyDrop::new(Some(giris)),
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
        self.son = Some(tex.clone());
        Ok(tex.clone())
    }

    /// Son dönüştürülen kare (ekran değişmediyse yeniden kodlamak için)
    pub fn son(&self) -> Option<ID3D11Texture2D> {
        self.son.clone()
    }

    /// Yakalama kapandı: eski görüntü gönderilmesin, yakalama dokuları bellekte kalmasın.
    pub fn unut(&mut self) {
        self.son = None;
        self.girisler.clear();
        self.renk.iter_mut().for_each(|c| c.unut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ekranlar() {
        let m = monitors().unwrap();
        println!("{m:#?}");
        assert!(!m.is_empty());
    }
}

#[cfg(test)]
mod yuk {
    use super::*;

    /// Ölçüm aracı: tam ekran bir oyunu taklit eder. Ekranın üstünü kaplayan pencere, takas zinciriyle
    /// (flip, sınırsız kare hızı, `MOKOKO_TAM=1` ile özel tam ekran) her karede ağır ve hızlı değişen,
    /// sıkıştırılması zor bir görüntü çizer. Süre: `MOKOKO_YUK_SN`. Esc kapatır. Yayın testiyle (`gercek_ekran`)
    /// birlikte ayrı süreçte çalıştırılır; ekran kartı önceliği karşılaştırılacaksa `MOKOKO_ONCELIK=0` ile.
    #[test]
    #[ignore]
    fn oyun_benzetimi() {
        use windows::core::{s, w, PCSTR};
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_KEYDOWN && w.0 == 0x1B {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, w, l)
        }
        let secs: u64 = std::env::var("MOKOKO_YUK_SN").ok().and_then(|x| x.parse().ok()).unwrap_or(10);
        let mon = monitors().unwrap().into_iter().next().unwrap();
        let gpu = Gpu::new(Some(mon.adapter_luid)).unwrap();
        unsafe {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(hmonitor(&mon), &mut mi);
            let r = mi.rcMonitor;
            let (w_, h_) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
            let inst = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW { lpfnWndProc: Some(wp), hInstance: inst.into(), lpszClassName: w!("MokokoOyun"), ..Default::default() };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(WS_EX_TOPMOST, w!("MokokoOyun"), w!("Mokoko oyun benzetimi"), WS_POPUP | WS_VISIBLE, r.left, r.top, w_ as i32, h_ as i32, None, None, Some(inst.into()), None).unwrap();
            let factory: IDXGIFactory2 = CreateDXGIFactory1().unwrap();
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w_,
                Height: h_,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32,
                ..Default::default()
            };
            let sc = factory.CreateSwapChainForHwnd(&gpu.device, hwnd, &desc, None, None).unwrap();
            let tam = std::env::var("MOKOKO_TAM").is_ok();
            if tam {
                sc.SetFullscreenState(true, None).unwrap();
                sc.ResizeBuffers(3, w_, h_, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING).unwrap();
            }
            // `MOKOKO_GERCEKCI=1`: hızlı kaydırılan ayrıntılı sahne + hafif kumlanma (oyun gibi; hareket tahmin
            // edilebilir). Yoksa her karede yenilenen gürültü: sıkıştırılamayan en kötü durum.
            let gercekci = std::env::var("MOKOKO_GERCEKCI").is_ok();
            let hlsl = b"cbuffer C : register(b0) { float t; float mode; float2 pad; };
float4 vs(uint i : SV_VertexID) : SV_Position { float2 q = float2((i << 1) & 2, i & 2); return float4(q * float2(2, -2) + float2(-1, 1), 0, 1); }
float h(float2 p) { return frac(sin(dot(p, float2(12.9898, 78.233))) * 43758.5453); }
float4 ps(float4 p : SV_Position) : SV_Target {
  float x = p.x * 0.002 + t; [loop] for (int k = 0; k < 24; k++) { x = sin(x) * 1.0001 + cos(x * 1.3 + t); }
  float2 c = floor(p.xy / 4 + float2(t * 300, t * 170));
  float n = h(c + floor(t * 60));
  if (mode > 0.5) { n = h(floor((p.xy + float2(t * 900, t * 500)) / 6)) * 0.8 + h(p.xy + frac(t) * 937) * 0.06; }
  return float4(0.5 + 0.5 * sin(x + n * 3), n, 0.5 + 0.5 * cos(t * 3 + p.y * 0.01), 1);
}";
            let compile = |entry: PCSTR, target: PCSTR| -> Vec<u8> {
                let mut code = None;
                D3DCompile(hlsl.as_ptr() as _, hlsl.len(), None, None, None, entry, target, 0, 0, &mut code, None).unwrap();
                let c = code.unwrap();
                std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec()
            };
            let (vsb, psb) = (compile(s!("vs"), s!("vs_5_0")), compile(s!("ps"), s!("ps_5_0")));
            let (mut vs, mut ps, mut cb) = (None, None, None);
            gpu.device.CreateVertexShader(&vsb, None, Some(&mut vs)).unwrap();
            gpu.device.CreatePixelShader(&psb, None, Some(&mut ps)).unwrap();
            let bd = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            gpu.device.CreateBuffer(&bd, None, Some(&mut cb)).unwrap();
            let cb = cb.unwrap();
            let c = &gpu.context;
            let t0 = std::time::Instant::now();
            let mut n = 0u64;
            let mut msg = MSG::default();
            'dongu: while t0.elapsed().as_secs() < secs {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        break 'dongu;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let back: ID3D11Texture2D = sc.GetBuffer(0).unwrap();
                let mut rtv = None;
                gpu.device.CreateRenderTargetView(&back, None, Some(&mut rtv)).unwrap();
                let tt = [t0.elapsed().as_secs_f32(), gercekci as u8 as f32, 0.0, 0.0];
                c.UpdateSubresource(&cb, 0, None, tt.as_ptr() as _, 0, 0);
                c.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                c.VSSetShader(vs.as_ref(), None);
                c.PSSetShader(ps.as_ref(), None);
                c.PSSetConstantBuffers(0, Some(&[Some(cb.clone())]));
                c.OMSetRenderTargets(Some(&[rtv]), None);
                c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w_ as f32, Height: h_ as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
                c.Draw(3, 0);
                let _ = sc.Present(0, if tam { DXGI_PRESENT(0) } else { DXGI_PRESENT_ALLOW_TEARING });
                n += 1;
            }
            if tam {
                let _ = sc.SetFullscreenState(false, None);
            }
            let _ = DestroyWindow(hwnd);
            println!("oyun bitti ({}): {n} kare, {:.0} kare/sn", if tam { "özel tam ekran" } else { "kenarlıksız tam ekran" }, n as f64 / t0.elapsed().as_secs_f64());
        }
    }
}
