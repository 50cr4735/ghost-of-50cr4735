//! `rdrand` kitaplığının yerine geçer (kök Cargo.toml, `[patch.crates-io]`); Arti'nin kullandığı kadarını içerir.
//!
//! Arti kalıcı anahtar üretirken işletim sisteminin rastgele sayılarına başka kaynakları da katar; biri işlemcinin kendi
//! komutudur. Asıl kitaplık ARM'da bu komutun olup olmadığını işlemcinin kimlik yazmacından okur. Çekirdeği 4.11'den eski
//! telefonlar (Android 9 ve 10'da çok) bunu yasaklar: Ghost'ta oda kuran telefonda uygulama kapanıyordu. Burada komut
//! ARM'da hiç denenmez, x86-64'te aslındaki gibi kullanılır. Öbür kaynaklar her sistemde olduğu gibi kalır.
#![no_std]

use rand_core::TryRng;

/// Komut yok ya da şu an sayı veremedi
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorCode;

impl core::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("the processor's random number instruction is not available")
    }
}

impl core::error::Error for ErrorCode {}

#[derive(Clone, Copy, Debug)]
pub struct RdRand(());

impl RdRand {
    pub fn new() -> Result<Self, ErrorCode> {
        islemci::var().then_some(RdRand(())).ok_or(ErrorCode)
    }
}

impl TryRng for RdRand {
    type Error = ErrorCode;

    fn try_next_u32(&mut self) -> Result<u32, ErrorCode> {
        self.try_next_u64().map(|v| v as u32)
    }

    fn try_next_u64(&mut self) -> Result<u64, ErrorCode> {
        islemci::sayi().ok_or(ErrorCode)
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), ErrorCode> {
        for p in dest.chunks_mut(8) {
            p.copy_from_slice(&self.try_next_u64()?.to_ne_bytes()[..p.len()]);
        }
        Ok(())
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)] // bu komutlar yeni Rust'ta güvenli sayılır
mod islemci {
    use core::arch::x86_64::{__cpuid, _rdrand64_step};

    pub fn var() -> bool {
        let (uretici, bilgi) = unsafe { (__cpuid(0), __cpuid(1)) };
        let amd = (uretici.ebx, uretici.edx, uretici.ecx) == (0x6874_7541, 0x6974_6e65, 0x444d_4163); // "AuthenticAMD"
        let aile = match bilgi.eax >> 8 & 0xf {
            0xf => 0xf + (bilgi.eax >> 20 & 0xff),
            a => a,
        };
        // Eski AMD işlemcileri uykudan sonra hep aynı sayıyı "başarılı" diye verebiliyor
        bilgi.ecx & 1 << 30 != 0 && !(amd && aile < 0x17)
    }

    pub fn sayi() -> Option<u64> {
        #[target_feature(enable = "rdrand")]
        unsafe fn oku() -> Option<u64> {
            let mut v = 0;
            // Intel'in önerisi: komut boş dönerse 10 kez daha denenir
            (0..11).any(|_| unsafe { _rdrand64_step(&mut v) } == 1).then_some(v)
        }
        // `RdRand` yalnızca `var()` doğruysa kurulur
        unsafe { oku() }
    }
}

#[cfg(not(target_arch = "x86_64"))]
mod islemci {
    pub fn var() -> bool {
        false
    }

    pub fn sayi() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sayilar_farkli() {
        let Ok(mut r) = RdRand::new() else { return };
        let (mut a, mut b) = ([0u8; 13], [0u8; 13]);
        r.try_fill_bytes(&mut a).unwrap();
        r.try_fill_bytes(&mut b).unwrap();
        assert!(a != b && a[8..] != [0; 5] && a != [0xff; 13]);
        assert_ne!(r.try_next_u64(), r.try_next_u64());
    }
}
