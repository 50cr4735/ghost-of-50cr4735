//! Ekran ya da pencere yakalama: X11'de doğrudan, Wayland'da masaüstünün portalıyla. Kareler BGRx'tir.

use super::gpu::Monitor;
use super::gst::Kare;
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

    /// Son alıştan beri görüntü değişti mi? İçerik `kare`dedir.
    pub fn latest(&mut self) -> Result<bool, String> {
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

    /// İlk kareyi bekler; boyutunu döner. (Wayland'da ilk kare açılırken alınır.)
    pub fn ilk(&mut self) -> Result<(u32, u32), String> {
        let son = Instant::now() + Duration::from_millis(1500);
        loop {
            if let Some(k) = self.kare() {
                return Ok((k.en, k.boy));
            }
            self.latest()?;
            if Instant::now() > son {
                return Err("Ekran görüntüsü alınamadı".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Son görüntü
    pub fn kare(&self) -> Option<&Kare> {
        match &self.ic {
            Ic::X11(y) => y.kare(),
            Ic::Portal(y) => y.kare(),
        }
    }

    /// İzleyici kalmadı ya da yeniden geldi.
    pub fn duraklat(&mut self, dur: bool) -> Result<(), String> {
        match &mut self.ic {
            Ic::X11(_) => Ok(()),
            Ic::Portal(y) => y.duraklat(dur),
        }
    }
}
