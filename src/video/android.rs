//! Android: telefonun kendi ekranını paylaşma henüz yok; başkalarının yayınları izlenir (kareleri arayüzdeki WebCodecs
//! çözer). Yayın komutları bütün sistemlerde aynı kalsın diye paylaşan tarafın modülleri burada boş durur.

use super::{Bicim, StreamOut};
use crate::engine::Net;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

const YOK: &str = "Telefonun ekranı henüz paylaşılamıyor. Yayınları izleyebilirsin.";

pub mod gpu {
    #[derive(Clone, Debug)]
    pub struct Monitor {
        pub index: usize,
        pub name: String,
        pub width: u32,
        pub height: u32,
        pub refresh: u32,
    }

    pub fn monitors() -> Result<Vec<Monitor>, String> {
        Err(super::YOK.into())
    }
}

pub mod pencere {
    use super::gpu::Monitor;

    #[derive(Clone, Debug)]
    pub struct Pencere {
        pub hwnd: isize,
        pub pid: u32,
        pub baslik: String,
        pub program: String,
        pub simge: bool,
        pub monitor: Monitor,
    }

    /// Ne yayınlanacak
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kaynak {
        Ekran(usize),
        Pencere { hwnd: isize, pid: u32 },
    }

    pub fn pencereler() -> Result<Vec<Pencere>, String> {
        Ok(vec![])
    }

    pub fn ses_pid(_: isize) -> Result<u32, String> {
        Err(super::YOK.into())
    }
}

pub mod encoder {
    use super::Bicim;

    pub fn list_encoders() -> Vec<(String, String)> {
        vec![]
    }

    pub fn kodlanabilen() -> Vec<Bicim> {
        vec![]
    }
}

pub mod pipeline {
    use super::*;

    #[derive(Clone)]
    pub struct PipeInfo {
        pub width: u32,
        pub height: u32,
        pub fps: u32,
        pub encoder: String,
        pub adapter: String,
    }

    pub struct Pipeline {
        pub info: PipeInfo,
        pub kodlayici: Arc<Mutex<(String, Bicim)>>,
        pub error: Arc<Mutex<Option<String>>>,
        pub fps_now: Arc<AtomicU32>,
    }

    impl Pipeline {
        pub fn start(_: Arc<StreamOut>, _: super::pencere::Kaynak, _: u32, _: u32, _: u32, _: Bicim) -> Result<Pipeline, String> {
            Err(YOK.into())
        }

        pub fn stop(&self) {}
    }
}

pub mod loopback {
    use super::*;

    pub const KBPS: i32 = 128;
    pub const KBPS_TOR: i32 = 96;

    pub struct Loopback {
        pub level: Arc<AtomicU32>,
    }

    impl Loopback {
        pub fn start(_: Net, _: Arc<StreamOut>, _: Option<u32>, _: i32) -> Result<Loopback, String> {
            Err(YOK.into())
        }

        pub fn stop(&self) {}
    }
}
