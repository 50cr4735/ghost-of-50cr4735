//! Ekran ve pencere yakalama: Windows Graphics Capture (Windows 10 1903+). Fare imleci dahil; ekran kartı içinde kalır.

use super::gpu::{err, hmonitor, Gpu, Monitor};
use windows::core::Interface;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

pub struct Capture {
    d3d: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
}

/// Yakalanan kare: bırakılınca (drop) yakalama tamponu sisteme geri verilir.
pub struct Frame {
    frame: Direct3D11CaptureFrame,
    pub texture: ID3D11Texture2D,
    /// Görüntünün boyutu (doku daha büyük olabilir: pencere küçülürken)
    pub width: u32,
    pub height: u32,
}

impl Drop for Frame {
    fn drop(&mut self) {
        let _ = self.frame.Close();
    }
}

impl Capture {
    /// `hwnd` verilirse yalnızca o pencere, yoksa `mon` ekranı yakalanır.
    /// Çağıran iş parçacığında COM/WinRT başlatılmış olmalı (`init_thread`).
    pub fn new(gpu: &Gpu, mon: &Monitor, hwnd: Option<isize>) -> Result<Capture, String> {
        if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
            return Err("Bu Windows sürümü ekran yakalamayı desteklemiyor (Windows 10 1903 ya da üstü gerekir).".into());
        }
        unsafe {
            let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(|e| err("Ekran yakalama", e))?;
            let item: GraphicsCaptureItem = match hwnd {
                Some(w) => interop.CreateForWindow(HWND(w as *mut _)).map_err(|e| err("Pencere seçilemedi", e))?,
                None => interop.CreateForMonitor(hmonitor(mon)).map_err(|e| err("Ekran seçilemedi", e))?,
            };
            let dxgi: IDXGIDevice = gpu.device.cast().map_err(|e| err("DXGI", e))?;
            let d3d: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).and_then(|i| i.cast()).map_err(|e| err("WinRT aygıtı", e))?;
            let size = item.Size().map_err(|e| err("Ekran boyutu", e))?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size)
                .map_err(|e| err("Yakalama tamponu", e))?;
            let session = pool.CreateCaptureSession(&item).map_err(|e| err("Yakalama oturumu", e))?;
            let _ = session.SetIsCursorCaptureEnabled(true);
            // Windows 11: yakalanan ekranın etrafında sarı çerçeve çizilmesin.
            let _ = session.SetIsBorderRequired(false);
            // Windows 11 24H2+: kareler en az bu aralıkla gelir. Varsayılan bazı sürümlerde 60 FPS'ye
            // sınırlıyor; 120 FPS yayın için ekranın yenileme hızında gelsin (kare hızını hat kendisi ayarlar).
            let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 10_000 });
            session.StartCapture().map_err(|e| err("Yakalama başlatılamadı", e))?;
            Ok(Capture { d3d, pool, session, size })
        }
    }

    /// En yeni kareyi verir (araya birikenleri atlar); yeni kare yoksa None.
    pub fn latest(&mut self) -> Option<Frame> {
        let mut last = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = last.replace(f) {
                let _ = old.Close();
            }
        }
        let f = last?;
        let size = f.ContentSize().ok()?;
        if size.Width != self.size.Width || size.Height != self.size.Height {
            // Ekran çözünürlüğü ya da pencere boyutu değişti: tamponu yeni boyutla yeniden kur.
            self.size = size;
            let _ = self.pool.Recreate(&self.d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size);
        }
        let tex: ID3D11Texture2D = unsafe { f.Surface().ok()?.cast::<IDirect3DDxgiInterfaceAccess>().ok()?.GetInterface().ok()? };
        let mut desc = Default::default();
        unsafe { tex.GetDesc(&mut desc) };
        Some(Frame { frame: f, texture: tex, width: desc.Width.min(size.Width.max(2) as u32), height: desc.Height.min(size.Height.max(2) as u32) })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.size.Width.max(2) as u32, self.size.Height.max(2) as u32)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// İş parçacığında COM/WinRT'yi (çok iş parçacıklı) ve Media Foundation'ı başlatır.
pub fn init_thread() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
        let _ = windows::Win32::Media::MediaFoundation::MFStartup(
            windows::Win32::Media::MediaFoundation::MF_VERSION,
            windows::Win32::Media::MediaFoundation::MFSTARTUP_FULL,
        );
    }
}
