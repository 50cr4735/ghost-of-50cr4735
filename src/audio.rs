//! Mikrofon ve hoparlör. Aygıtları açan bölüm sisteme özgüdür (`aygit`: bilgisayarda audio_pc.rs, Android'de
//! audio_android.rs). Geri çağırmalar kilitsiz halka tamponlarla çalışır; ses iş parçacıkları sık sık bakmak
//! yerine uyur, iş birikince onları geri çağırma uyandırır (`Zil`).

use ringbuf::traits::{Consumer, Observer, Producer};
use ringbuf::{HeapCons, HeapProd};
use crate::yanki::Damga;
use std::sync::atomic::{fence, AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

#[cfg_attr(target_os = "android", path = "audio_android.rs")]
#[cfg_attr(not(target_os = "android"), path = "audio_pc.rs")]
mod aygit;
pub use aygit::*;

/// Ses kartı geri çağırmasının kullandığı uç. Cihaz kopup yeniden açılınca yeni akış aynı uçla sürer; kilit yalnızca
/// o an el değiştirir, çalışırken hep boştur.
pub type Uc<T> = Arc<Mutex<T>>;

pub fn uc<T>(x: T) -> Uc<T> {
    Arc::new(Mutex::new(x))
}

/// Telefonda görüşme başlarken ve biterken ses yolu değişir; o anda açılan akış daha başlamadan kopabilir. Kısa aralarla
/// yeniden denenir. Bilgisayarda denenmez: hata beklemeden söylenir.
pub fn israrla<T>(ac: impl Fn() -> Result<T, String>) -> Result<T, String> {
    const ARALAR: &[u64] = if cfg!(target_os = "android") { &[100, 200, 300, 400, 500] } else { &[] };
    for ms in ARALAR {
        if let Ok(x) = ac() {
            return Ok(x);
        }
        thread::sleep(Duration::from_millis(*ms));
    }
    ac()
}

/// Ses akışının koptuğu haberi (kulaklık çıkarıldı, sürücü yeniden başladı…). Bekleyen iş parçacığı uyandırılır.
#[derive(Default)]
pub struct Koptu {
    oldu: AtomicBool,
    bekleyen: OnceLock<Thread>,
}

impl Koptu {
    /// Haberi çağıran iş parçacığı bekler (`park`).
    pub fn bekleyen() -> Arc<Koptu> {
        Arc::new(Koptu { oldu: AtomicBool::new(false), bekleyen: thread::current().into() })
    }
    pub fn ver(&self) {
        self.oldu.store(true, Ordering::SeqCst);
        if let Some(t) = self.bekleyen.get() {
            t.unpark();
        }
    }
    pub fn var(&self) -> bool {
        self.oldu.load(Ordering::SeqCst)
    }
    pub fn sil(&self) {
        self.oldu.store(false, Ordering::SeqCst);
    }
}

/// Ses iş parçacığını uyandıran zil: tampondaki örnek sayısı eşiği geçince geri çağırma çalar.
#[derive(Default)]
pub struct Zil {
    kim: OnceLock<Thread>,
    esik: AtomicUsize,
}

impl Zil {
    /// Çağıran iş parçacığı zil çalana dek uyur; `hazir` ise hiç uyumaz. Cihaz susarsa en çok 50 ms sürer.
    pub fn bekle(&self, esik: usize, hazir: impl Fn() -> bool) {
        self.kim.get_or_init(thread::current);
        self.esik.store(esik, Ordering::Relaxed);
        fence(Ordering::SeqCst); // eşik yazılırken gelen ses gözden kaçmasın
        if !hazir() {
            thread::park_timeout(Duration::from_millis(50));
        }
    }
    /// Tampona bakılmaksızın uyandırır.
    pub fn uyandir(&self) {
        if let Some(t) = self.kim.get() {
            t.unpark();
        }
    }
    fn cal(&self, gerek: impl Fn(usize) -> bool) {
        fence(Ordering::SeqCst);
        if let Some(t) = self.kim.get().filter(|_| gerek(self.esik.load(Ordering::Relaxed))) {
            t.unpark();
        }
    }
}

/// Mikrofon geri çağırmasının yazdığı uç (tek kanal)
pub struct Giris {
    pub ses: HeapProd<f32>,
    /// Yankı engelleme için geri çağırma zamanları
    pub damga: Option<HeapProd<Damga>>,
    /// En az eşik kadar örnek birikince çalar
    pub zil: Arc<Zil>,
}

impl Giris {
    pub fn ver(&mut self, x: &[f32], an: Instant) {
        let n = self.ses.push_slice(x);
        if let Some(d) = self.damga.as_mut() {
            let _ = d.try_push((an, n as u32));
        }
        let var = self.ses.occupied_len();
        self.zil.cal(|esik| var >= esik);
    }
}

/// Hoparlör geri çağırmasına ses veren
pub trait Kaynak: Send + 'static {
    /// Linux'ta ses sunucusunun önden tutacağı ses ve isteme aralığı (ms)
    const GECIKME: (u32, u32) = (40, 10);
    /// Sıradaki sesi (sol, sağ, sol, sağ…) `x`e yazar. Dönen: hepsi hazır mıydı?
    fn al(&mut self, x: &mut [f32]) -> bool;
}

/// Hoparlör geri çağırmasının okuduğu uç (sol, sağ, sol, sağ…)
pub struct Cikis {
    pub ses: HeapCons<f32>,
    pub dinleme: Option<Dinleme>,
    /// Eşik kadar örnek (en az bir sonraki geri çağırmalık) kalınca çalar
    pub zil: Arc<Zil>,
}

impl Kaynak for Cikis {
    /// Yetişmeyen yer sessizliktir.
    fn al(&mut self, x: &mut [f32]) -> bool {
        // Üretici hep çift sayıda örnek yazar: kanallar yer değiştirmez.
        let n = self.ses.pop_slice(x);
        x[n..].fill(0.0);
        x.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
        if let Some(d) = self.dinleme.as_mut() {
            d.ekle(x);
        }
        let kalan = self.ses.occupied_len();
        self.zil.cal(|esik| kalan <= esik.max(x.len()));
        n == x.len()
    }
}

/// Yankı engelleme için hoparlöre gerçekten verilen ses (sol, sağ…) ve geri çağırma zamanları.
pub struct Dinleme {
    pub ses: HeapProd<f32>,
    pub damga: HeapProd<Damga>,
}

impl Dinleme {
    fn ekle(&mut self, cift: &[f32]) {
        let n = cift.len().min(self.ses.vacant_len()) / 2 * 2;
        self.ses.push_slice(&cift[..n]);
        if n > 0 {
            let _ = self.damga.try_push((Instant::now(), (n / 2) as u32));
        }
    }
}

/// Hoparlör geri çağırmasında veri yetişmediği (sıfır basıldığı) olay sayısı.
pub static UNDERRUNS: AtomicU64 = AtomicU64::new(0);
