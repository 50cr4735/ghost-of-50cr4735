//! Yayın karelerini izleme penceresinin sayfasına paylaşılan bellekten verme (WebView2 111+). Sayfanın her kare için
//! istek yapması beş süreçten geçiyor ve karenin çözülüp çizilmesinden çok işlemci harcıyordu (ölçüldü). Burada kare
//! sayfanın da gördüğü tampona yazılır ve sayfaya kısa bir haber gönderilir; sayfa okuduğunu aynı belleğe işler.
//!
//! Bellek (u32, küçük uçlu): `[0]` yazılan ve `[1]` okunan kare sayısı, `[2]` yer kalmadığı için kare atlandı, sonra
//! kare başına `[yer, boy, anahtar, zaman]` çizelgesi, `VERI`den sonra karelerin kendisi.

use mokoko::video::EncodedFrame;
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Environment12, ICoreWebView2SharedBuffer, ICoreWebView2_17, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_WRITE,
};
use windows::core::{w, Interface, HSTRING};

/// 4K yayında birkaç saniyelik kare. Sayfa yetişirken her kare başa yazıldığından belleğin yalnızca başı kullanılır.
const BOY: usize = 8 << 20;
const KAYIT: usize = 256;
const VERI: usize = 8192;

/// Tampondaki okunmamış kare
struct Yolda {
    no: u32,
    yer: usize,
    boy: usize,
}

struct Yazici {
    bellek: *mut u8,
    yazilan: u32,
    yolda: VecDeque<Yolda>,
}

impl Yazici {
    fn sayac(&self, i: usize) -> &AtomicU32 {
        unsafe { AtomicU32::from_ptr(self.bellek.cast::<u32>().add(i)) }
    }

    /// `n` baytlık kare nereye yazılabilir? Okunmamış kareler bir halka oluşturur.
    fn yer(&self, n: usize) -> Option<usize> {
        let alan = BOY - VERI;
        let (Some(ilk), Some(son)) = (self.yolda.front(), self.yolda.back()) else {
            return (n <= alan).then_some(0);
        };
        let bos = son.yer + son.boy;
        if self.yolda.len() == KAYIT {
            None
        } else if son.yer < ilk.yer {
            (bos + n <= ilk.yer).then_some(bos)
        } else if bos + n <= alan {
            Some(bos)
        } else {
            (n <= ilk.yer).then_some(0)
        }
    }

    /// Kareyi yazar; yer yoksa (sayfa okumuyor) yazmaz, `false` döner.
    fn yaz(&mut self, f: &EncodedFrame) -> bool {
        let okunan = self.sayac(1).load(Ordering::Acquire);
        while self.yolda.front().is_some_and(|k| okunan.wrapping_sub(k.no) as i32 > 0) {
            self.yolda.pop_front();
        }
        let Some(yer) = self.yer(f.data.len()) else {
            self.sayac(2).store(1, Ordering::Release);
            return false;
        };
        unsafe { std::ptr::copy_nonoverlapping(f.data.as_ptr(), self.bellek.add(VERI + yer), f.data.len()) };
        let k = 4 + self.yazilan as usize % KAYIT * 4;
        for (i, v) in [yer as u32, f.data.len() as u32, f.key as u32, f.ts_ms].into_iter().enumerate() {
            self.sayac(k + i).store(v, Ordering::Relaxed);
        }
        self.yolda.push_back(Yolda { no: self.yazilan, yer, boy: f.data.len() });
        self.yazilan = self.yazilan.wrapping_add(1);
        self.sayac(0).store(self.yazilan, Ordering::Release);
        true
    }
}

pub struct Halka {
    app: AppHandle,
    yazici: Mutex<Yazici>,
    /// Sayfaya haber gönderilmek üzere
    haber: AtomicBool,
    /// Yalnızca ana iş parçacığında kullanılır ve bırakılır. Bellek tamponla birlikte yaşar.
    web: ManuallyDrop<(ICoreWebView2, ICoreWebView2SharedBuffer)>,
}

// WebView2 nesneleri (`web`) ana iş parçacığından başka yerde kullanılmaz; bellek kilit altında yazılır.
unsafe impl Send for Halka {}
unsafe impl Sync for Halka {}

impl Halka {
    /// Tamponu kurup sayfaya verir. Ana iş parçacığını bekler: oradan ya da kilit tutarken çağrılmaz.
    /// Eski WebView2 sürümlerinde `None` döner (kareler istekle alınır).
    pub fn kur(w: &WebviewWindow) -> Option<Arc<Halka>> {
        let (tx, rx) = mpsc::channel();
        let app = w.app_handle().clone();
        w.with_webview(move |p| {
            let kur = || unsafe {
                let web = p.controller().CoreWebView2()?;
                let tampon = p.environment().cast::<ICoreWebView2Environment12>()?.CreateSharedBuffer(BOY as u64)?;
                let mut bellek = std::ptr::null_mut();
                tampon.Buffer(&mut bellek)?;
                let bilgi = HSTRING::from(format!("{{\"kayit\":{KAYIT},\"veri\":{VERI}}}"));
                web.cast::<ICoreWebView2_17>()?.PostSharedBufferToScript(&tampon, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_WRITE, &bilgi)?;
                Ok::<_, windows::core::Error>(Halka {
                    app,
                    yazici: Mutex::new(Yazici { bellek, yazilan: 0, yolda: VecDeque::new() }),
                    haber: AtomicBool::new(false),
                    web: ManuallyDrop::new((web, tampon)),
                })
            };
            let _ = tx.send(kur().ok().map(Arc::new));
        })
        .ok()?;
        rx.recv_timeout(Duration::from_secs(5)).ok().flatten()
    }

    /// Kareyi sayfaya verir; sayfa yetişemediği için yer yoksa `false` döner.
    pub fn ver(self: &Arc<Self>, f: &EncodedFrame) -> bool {
        let oldu = self.yazici.lock().unwrap().yaz(f);
        if !self.haber.swap(true, Ordering::AcqRel) {
            let h = self.clone();
            let _ = self.app.run_on_main_thread(move || {
                h.haber.store(false, Ordering::Release);
                let _ = unsafe { h.web.0.PostWebMessageAsString(w!("k")) };
            });
        }
        oldu
    }
}

impl Drop for Halka {
    fn drop(&mut self) {
        struct Ana(ManuallyDrop<(ICoreWebView2, ICoreWebView2SharedBuffer)>);
        unsafe impl Send for Ana {}
        let web = Ana(ManuallyDrop::new(unsafe { ManuallyDrop::take(&mut self.web) }));
        // Uygulama kapanıyorsa çalışmaz; o zaman da başka iş parçacığında bırakılmaz (ManuallyDrop).
        let _ = self.app.run_on_main_thread(move || {
            let ana = web; // bütünü taşınır (yalnızca alanı alınsaydı `Send` olmazdı)
            let (_, tampon) = ManuallyDrop::into_inner(ana.0);
            let _ = unsafe { tampon.Close() };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sayfanın yaptığını yapar: sıradaki kareyi okur, okuduğunu işler.
    fn oku(y: &Yazici, okunan: &mut u32) -> Option<EncodedFrame> {
        if *okunan == y.sayac(0).load(Ordering::Acquire) {
            return None;
        }
        let k = 4 + *okunan as usize % KAYIT * 4;
        let [yer, boy, anahtar, zaman] = [0, 1, 2, 3].map(|i| y.sayac(k + i).load(Ordering::Relaxed));
        let data = unsafe { std::slice::from_raw_parts(y.bellek.add(VERI + yer as usize), boy as usize) }.to_vec();
        *okunan = okunan.wrapping_add(1);
        y.sayac(1).store(*okunan, Ordering::Release);
        Some(EncodedFrame { data, key: anahtar == 1, ts_ms: zaman })
    }

    #[test]
    fn kareler_sirayla_ve_bozulmadan() {
        let mut bellek = vec![0u32; BOY / 4];
        let mut y = Yazici { bellek: bellek.as_mut_ptr().cast(), yazilan: 0, yolda: VecDeque::new() };
        let kare = |n: u32| {
            let boy = 1 + (n.wrapping_mul(2_654_435_761) >> 14) as usize; // 1 bayt – 256 KB
            EncodedFrame { data: (0..boy).map(|i| (i as u32 ^ n) as u8).collect(), key: n % 7 == 0, ts_ms: n * 16 }
        };
        let (mut okunan, mut beklenen, mut dolu) = (0, VecDeque::new(), 0);
        for n in 0..6000u32 {
            let f = kare(n);
            if y.yaz(&f) {
                beklenen.push_back(n);
            } else {
                dolu += 1;
            }
            // Okuyucu bazen yetişir, bazen uzun süre geride kalır.
            let kac = if n / 400 % 3 == 2 { 0 } else { 3 };
            for _ in 0..kac {
                let Some(o) = oku(&y, &mut okunan) else { break };
                let b = kare(beklenen.pop_front().unwrap());
                assert!(o.data == b.data && o.key == b.key && o.ts_ms == b.ts_ms);
            }
        }
        assert!(dolu > 100, "tampon hiç dolmadı");
        while let Some(o) = oku(&y, &mut okunan) {
            assert!(o.data == kare(beklenen.pop_front().unwrap()).data);
        }
        assert!(beklenen.is_empty());
        // Sayfa yetişiyorken hep başa yazılır: belleğin kalanına dokunulmaz.
        assert!(y.yaz(&kare(1)) && y.yolda.len() == 1 && y.yolda[0].yer == 0);
        // Tampondan büyük kare yazılmaz.
        oku(&y, &mut okunan);
        assert!(!y.yaz(&EncodedFrame { data: vec![0; BOY], key: true, ts_ms: 0 }) && y.sayac(2).load(Ordering::Relaxed) == 1);
    }
}
