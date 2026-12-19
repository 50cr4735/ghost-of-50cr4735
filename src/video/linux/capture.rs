//! Ekran ya da pencere yakalama: X11'de doğrudan, Wayland'da masaüstünün portalıyla. Kareler BGRx'tir.

use super::gpu::Monitor;
use super::{portal, x11};
use std::time::{Duration, Instant};

pub struct Capture {
    ic: Ic,
    bakis: Instant,
}

enum Ic {
    X11(x11::Yakalama),
    Portal(portal::Yakalama),
}

impl Capture {
    /// `pencere` (numarası ve sahibi) verilmezse `mon` ekranı. Wayland'da ikisi de kullanılmaz, masaüstü sorar;
    /// `hatirla`: kayıt ve ekran görüntüsünde izin hatırlansın.
    pub fn new(mon: &Monitor, pencere: Option<(isize, u32)>, hatirla: bool) -> Result<Capture, String> {
        let ic = if portal::wayland() { Ic::Portal(portal::Yakalama::yeni(hatirla)?) } else { Ic::X11(x11::Yakalama::yeni(mon, pencere)?) };
        Ok(Capture { ic, bakis: Instant::now() })
    }

    /// Son alıştan beri görüntü değiştiyse yeni boyutuyla döner; içerik `piksel`dedir.
    pub fn latest(&mut self) -> Result<Option<(u32, u32)>, String> {
        match &mut self.ic {
            Ic::X11(y) => {
                if self.bakis.elapsed() > Duration::from_secs(1) {
                    self.bakis = Instant::now();
                    if !y.acik() {
                        return Err("Paylaşılan pencere kapandı".into());
                    }
                    y.ekrani_tazele();
                }
                y.al()
            }
            Ic::Portal(y) => y.al(),
        }
    }

    /// İlk kareyi bekler; boyutunu döner.
    pub fn ilk(&mut self) -> Result<(u32, u32), String> {
        if let Ic::Portal(y) = &self.ic {
            return Ok(y.boyut()); // ilk kare açılırken alındı
        }
        let son = Instant::now() + Duration::from_millis(1500);
        loop {
            if let Some(b) = self.latest()? {
                return Ok(b);
            }
            if Instant::now() > son {
                return Err("Ekran görüntüsü alınamadı".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn piksel(&self) -> &[u8] {
        match &self.ic {
            Ic::X11(y) => y.piksel(),
            Ic::Portal(y) => y.piksel(),
        }
    }

    /// İzleyici kalmadı ya da yeniden geldi.
    pub fn duraklat(&self, dur: bool) -> Result<(), String> {
        match &self.ic {
            Ic::X11(_) => Ok(()),
            Ic::Portal(y) => y.duraklat(dur),
        }
    }
}
