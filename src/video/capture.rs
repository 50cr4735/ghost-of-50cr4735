//! Ekran ve pencere yakalama: Windows Graphics Capture (Windows 10 1903+). Fare imleci dahil; ekran kartı içinde kalır.

use super::gpu::{err, hmonitor, Gpu, Monitor};
use super::pencere;
use std::time::{Duration, Instant};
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

/// Yakalama tamponu sayısı
const HAVUZ: i32 = 3;

/// Yakalanan kareler yalnızca kullanılacakları zaman alınır: alınan her karenin geri verilmesi ~0,1 ms işlemci süresi
/// tutuyor (165 Hz ekranda 60 FPS yayında karelerin çoğu boşa giderdi). Tamponlar doluyken gelen değişiklik kaybolmaz,
/// Windows onu bir tampon boşalınca verir (ölçüldü: 3–11 ms sonra). Ekran iki kare arasında tampon sayısından çok
/// yenileniyorsa tamponlar kareden iki yenileme önce de boşaltılır; yoksa en eski görüntüler kullanılırdı.
#[derive(Clone, Copy)]
pub struct Bosaltma(Duration);

impl Bosaltma {
    pub fn new(hz: u32, aralik: Duration) -> Bosaltma {
        let yenileme = Duration::from_secs(1) / hz.max(30);
        Bosaltma(if aralik > yenileme * HAVUZ as u32 { yenileme * 2 } else { Duration::ZERO })
    }

    /// Sıradaki kareye `kalan` süre varken tamponlar boşaltılmalı mı?
    pub fn zamani(self, kalan: Duration) -> bool {
        kalan <= self.0
    }

    /// Sıradaki kareye `kalan` süre varken bir sonraki iş için ne kadar uyunmalı?
    pub fn uyku(self, kalan: Duration) -> Duration {
        if kalan > self.0 { kalan - self.0 } else { kalan }
    }
}

pub struct Capture {
    d3d: IDirect3DDevice,
    item: GraphicsCaptureItem,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    /// Yakalanan pencere (tüm ekransa yok)
    hwnd: Option<isize>,
    /// Kaynağın son bilinen boyutu ve ona bakılan an
    kaynak: Option<(i32, i32)>,
    bakilan: Instant,
    /// Kaynağın boyutu değişti ama o boyutta, eksiksiz bir kare henüz gelmedi
    boyut_degisti: Option<Instant>,
}

/// Boyutu değişip duran pencerede Windows yeni boyutta kare vermeyebiliyor, değişikliği hiç bildirmediği de oluyor
/// (ölçüldü). Bu kadar beklenir, sonra yakalama baştan açılır: açılışta ilk kare hep gelir.
const BOYUT_BEKLE: Duration = Duration::from_millis(100);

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
        let item = match hwnd {
            Some(w) => Capture::pencere_ogesi(w)?,
            None => unsafe { Capture::interop()?.CreateForMonitor(hmonitor(mon)) }.map_err(|e| err("Ekran seçilemedi", e))?,
        };
        let dxgi: IDXGIDevice = gpu.device.cast().map_err(|e| err("DXGI", e))?;
        let d3d: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }.and_then(|i| i.cast()).map_err(|e| err("WinRT aygıtı", e))?;
        let size = item.Size().map_err(|e| err("Ekran boyutu", e))?;
        let (pool, session) = Capture::ac(&d3d, &item, size)?;
        let mut c = Capture { d3d, item, pool, session, size, hwnd, kaynak: None, bakilan: Instant::now(), boyut_degisti: None };
        c.kaynak = c.kaynak_boyutu();
        Ok(c)
    }

    fn interop() -> Result<IGraphicsCaptureItemInterop, String> {
        windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(|e| err("Ekran yakalama", e))
    }

    fn pencere_ogesi(hwnd: isize) -> Result<GraphicsCaptureItem, String> {
        unsafe { Capture::interop()?.CreateForWindow(HWND(hwnd as *mut _)) }.map_err(|e| err("Pencere seçilemedi", e))
    }

    fn ac(d3d: &IDirect3DDevice, item: &GraphicsCaptureItem, size: SizeInt32) -> Result<(Direct3D11CaptureFramePool, GraphicsCaptureSession), String> {
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, HAVUZ, size)
            .map_err(|e| err("Yakalama tamponu", e))?;
        let session = pool.CreateCaptureSession(item).map_err(|e| err("Yakalama oturumu", e))?;
        let _ = session.SetIsCursorCaptureEnabled(true);
        // Windows 11: yakalanan ekranın etrafında sarı çerçeve çizilmesin.
        let _ = session.SetIsBorderRequired(false);
        // Windows 11 24H2+: kareler en az bu aralıkla gelir. Varsayılan bazı sürümlerde 60 FPS'ye
        // sınırlıyor; 120 FPS yayın için ekranın yenileme hızında gelsin (kare hızını hat kendisi ayarlar).
        let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 10_000 });
        session.StartCapture().map_err(|e| err("Yakalama başlatılamadı", e))?;
        Ok((pool, session))
    }

    fn kaynak_boyutu(&self) -> Option<(i32, i32)> {
        match self.hwnd {
            Some(w) => pencere::boyut(w),
            None => self.item.Size().ok().map(|s| (s.Width, s.Height)),
        }
    }

    /// Kare gelmiyorken: kaynağın boyutu değişmiş ve yeni boyutta kare gelmemişse yakalamayı baştan açar.
    fn boyuta_bak(&mut self) {
        if self.boyut_degisti.is_none() && self.bakilan.elapsed() > BOYUT_BEKLE {
            self.bakilan = Instant::now();
            if self.kaynak_boyutu().is_some_and(|b| Some(b) != self.kaynak) {
                self.boyut_degisti = Some(self.bakilan);
            }
        }
        if self.boyut_degisti.is_some_and(|t| t.elapsed() > BOYUT_BEKLE) {
            self.boyut_degisti = None;
            self.kaynak = self.kaynak_boyutu();
            // Yeni boyutu eski öge bilmeyebilir: pencere için öge de yenilenir.
            let item = self.hwnd.and_then(|w| Capture::pencere_ogesi(w).ok()).unwrap_or_else(|| self.item.clone());
            let Ok(size) = item.Size() else { return };
            if let Ok(yeni) = Capture::ac(&self.d3d, &item, size) {
                self.kapat();
                (self.pool, self.session) = yeni;
                (self.item, self.size) = (item, size);
            }
        }
    }

    fn kapat(&self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }

    /// En yeni kareyi verir (araya birikenleri atlar); yeni kare yoksa None.
    pub fn latest(&mut self) -> Option<Frame> {
        let mut last = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = last.replace(f) {
                let _ = old.Close();
            }
        }
        let Some(f) = last else {
            self.boyuta_bak();
            return None;
        };
        let size = f.ContentSize().ok()?;
        if size.Width != self.size.Width || size.Height != self.size.Height {
            // Ekran çözünürlüğü ya da pencere boyutu değişti: tamponu yeni boyutla yeniden kur.
            self.size = size;
            self.kaynak = self.kaynak_boyutu();
            let _ = self.pool.Recreate(&self.d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, HAVUZ, size);
        }
        let tex: ID3D11Texture2D = unsafe { f.Surface().ok()?.cast::<IDirect3DDxgiInterfaceAccess>().ok()?.GetInterface().ok()? };
        let mut desc = Default::default();
        unsafe { tex.GetDesc(&mut desc) };
        // Büyüyen pencerenin ilk kareleri eski boydaki dokuya kırpılmış gelir: bütünü gelene dek beklenir.
        let kirpik = desc.Width < size.Width as u32 || desc.Height < size.Height as u32;
        self.boyut_degisti = kirpik.then(Instant::now);
        Some(Frame { frame: f, texture: tex, width: desc.Width.min(size.Width.max(2) as u32), height: desc.Height.min(size.Height.max(2) as u32) })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.size.Width.max(2) as u32, self.size.Height.max(2) as u32)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.kapat();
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
