//! Cihaz uyurken de ilerleyen saat.
//!
//! Linux ve Android'de `Instant` cihaz uyurken durur: "son yoklamadan beri iki dakika geçti mi?" sorusunu ona sormak
//! uyuyan telefonda yanlış yanıt verir. `An` uykuda geçen süreyi de sayar. Windows'ta `Instant` zaten böyledir.

use std::ops::{Add, Sub};
use std::time::Duration;

/// Saat bu kadar saniye ileriden başlar: `An::simdi() - süre`, cihaz yeni açılmışken de sıfırda takılmasın.
const ONCE: u64 = 3600;

/// Bir an (cihaz açıldığından beri). Yalnızca süre ölçmek içindir.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct An(Duration);

impl An {
    pub const SIFIR: An = An(Duration::ZERO);

    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub fn simdi() -> An {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // Güvenli: yalnızca `t`ye yazar.
        unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) };
        An(Duration::new(t.tv_sec as u64 + ONCE, t.tv_nsec as u32))
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    pub fn simdi() -> An {
        use std::sync::OnceLock;
        use std::time::Instant;
        static BAS: OnceLock<Instant> = OnceLock::new();
        An(BAS.get_or_init(Instant::now).elapsed() + Duration::from_secs(ONCE))
    }

    pub fn gecen(self) -> Duration {
        An::simdi() - self
    }

    pub fn ms(self) -> u64 {
        self.0.as_millis() as u64
    }
}

/// İki an arasındaki süre; ikincisi daha geçse sıfır.
impl Sub for An {
    type Output = Duration;
    fn sub(self, o: An) -> Duration {
        self.0.saturating_sub(o.0)
    }
}

impl Sub<Duration> for An {
    type Output = An;
    fn sub(self, d: Duration) -> An {
        An(self.0.saturating_sub(d))
    }
}

impl Add<Duration> for An {
    type Output = An;
    fn add(self, d: Duration) -> An {
        An(self.0.saturating_add(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ilerler() {
        let a = An::simdi();
        std::thread::sleep(Duration::from_millis(30));
        let g = a.gecen();
        assert!(g >= Duration::from_millis(29) && g < Duration::from_secs(5), "{g:?}");
        assert_eq!(a - An::simdi(), Duration::ZERO, "geleceğe olan fark sıfır sayılır");
        assert_eq!((a + Duration::from_secs(7)) - a, Duration::from_secs(7));
        assert!(a - Duration::from_secs(2) < a);
    }
}
