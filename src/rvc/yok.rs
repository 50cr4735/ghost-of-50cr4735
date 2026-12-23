//! Android: RVC sesleri yok (ekran kartı ister). `rvc` modülünün yerine geçer; RVC modeli eklenemez.

use std::path::{Path, PathBuf};

pub const DESTEK: [(&str, u64); 0] = [];

pub fn kurulu(_: &Path) -> bool {
    false
}

pub struct Ses {
    pub destek: PathBuf,
    pub model: PathBuf,
    pub perde: f32,
}

#[allow(dead_code)]
pub enum Durum {
    Yukleniyor,
    Hazir,
    Hata,
}

pub struct Akis {
    pub kesinti: u32,
}

impl Akis {
    pub fn start(_: Ses) -> Akis {
        Akis { kesinti: 0 }
    }
    pub fn durum(&self) -> Durum {
        Durum::Hata
    }
    pub fn set_perde(&self, _: f32) {}
    pub fn process(&mut self, x: &mut [f32]) {
        x.fill(0.0); // gerçek ses sızmaz
    }
}

pub mod pth {
    pub struct Pth;
    pub fn oku(_: &[u8]) -> Result<Pth, String> {
        Err("RVC sesleri telefonda çalışmaz. Beatrice 2 modeli ekle.".into())
    }
}

pub mod perde {
    pub struct Aralik {
        pub alt: f32,
        pub ust: f32,
        pub orta: f32,
    }
    pub fn aralik(_: &super::pth::Pth) -> Option<Aralik> {
        None
    }
}
