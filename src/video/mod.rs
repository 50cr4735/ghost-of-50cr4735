//! Ekran yayını: yakalama → NV12'ye dönüştürme → H.264 / HEVC / AV1 kodlayıcı → `transport` ile izleyicilere.
//! Windows: Windows Graphics Capture, Direct3D 11 ve Media Foundation (donanım kodlayıcı; Intel Quick Sync, NVIDIA
//! NVENC, AMD AMF). Linux (`linux/`): X11 ya da masaüstü portalı (Wayland) ve GStreamer. İzleyici tarafında kareler
//! Windows'ta arayüze (WebView2'nin WebCodecs çözücüsüne) verilir, Linux'ta `cozucu` ile çözülür.

pub mod transport;

pub mod boyut;
#[cfg(target_os = "linux")]
#[path = "linux/cozucu.rs"]
pub mod cozucu;
#[cfg(target_os = "linux")]
#[path = "linux/gst.rs"]
pub mod gst;
#[cfg(target_os = "linux")]
#[path = "linux/kareler.rs"]
pub mod kareler;
#[cfg(all(test, windows))]
mod kalite;
#[cfg(target_os = "linux")]
#[path = "linux/portal.rs"]
pub mod portal;
#[cfg(target_os = "linux")]
#[path = "linux/renk.rs"]
mod renk;
#[cfg(target_os = "linux")]
#[path = "linux/x11.rs"]
pub mod x11;

/// Aynı arayüzün iki sistemdeki karşılığı: Windows'ta `<ad>.rs`, Linux'ta `linux/<ad>.rs`
macro_rules! sisteme_ozgu {
    ($($(#[$m:meta])* $v:vis mod $ad:ident = $win:literal, $linux:literal;)*) => {$(
        $(#[$m])*
        #[cfg(any(windows, target_os = "linux"))]
        #[cfg_attr(windows, path = $win)]
        #[cfg_attr(target_os = "linux", path = $linux)]
        $v mod $ad;
    )*};
}
sisteme_ozgu! {
    /// Anlık ekran görüntüsü (JPEG, PNG)
    pub mod anlik = "anlik.rs", "linux/anlik.rs";
    pub mod capture = "capture.rs", "linux/capture.rs";
    pub mod encoder = "encoder.rs", "linux/encoder.rs";
    pub mod gpu = "gpu.rs", "linux/gpu.rs";
    /// Ekran kaydı (MP4)
    pub mod kayit = "kayit.rs", "linux/kayit.rs";
    pub mod pencere = "pencere.rs", "linux/pencere.rs";
    pub mod pipeline = "pipeline.rs", "linux/pipeline.rs";
    pub(crate) mod ses = "ses_win.rs", "linux/ses.rs";
}
#[cfg(windows)]
mod kamera_win;
#[cfg(target_os = "linux")]
#[path = "linux/kamera.rs"]
mod kamera_linux;
/// Görüntülü arama
pub mod kamera;
pub mod loopback;
#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub use android::{encoder, gpu, pencere, pipeline, ses};

use crate::engine::Net;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
pub use transport::{Bicim, Cozebilen, EncodedFrame, FrameSink, StreamIn, StreamInfo, StreamOut};
use transport::{Kanal, EKRAN, KAMERA};

/// Yayın kalitesi seçenekleri: (kimlik, ad, yükseklik, fps, en yüksek kbps).
/// Bit hızları ekran/oyun görüntüsü için H.264'te iyi kaliteye göre; ağ elvermezse kendiliğinden düşer.
pub const QUALITIES: &[(&str, &str, u16, u8, u32)] = &[
    ("720p30", "720p · 30 FPS", 720, 30, 3_000),
    ("720p60", "720p · 60 FPS", 720, 60, 4_500),
    ("720p120", "720p · 120 FPS", 720, 120, 7_000),
    ("1080p30", "1080p · 30 FPS", 1080, 30, 6_000),
    ("1080p60", "1080p · 60 FPS", 1080, 60, 9_000),
    ("1080p120", "1080p · 120 FPS", 1080, 120, 14_000),
    ("1440p30", "2K (1440p) · 30 FPS", 1440, 30, 10_000),
    ("1440p60", "2K (1440p) · 60 FPS", 1440, 60, 16_000),
    ("1440p120", "2K (1440p) · 120 FPS", 1440, 120, 25_000),
    ("2160p30", "4K · 30 FPS", 2160, 30, 18_000),
    ("2160p60", "4K · 60 FPS", 2160, 60, 28_000),
    ("2160p120", "4K · 120 FPS", 2160, 120, 45_000),
];

/// Bir görüşmedeki yayınlar: bizimki (varsa) ve izlediklerimiz. Ekran paylaşımı ve kameralar için birer tane vardır.
pub struct VideoHub {
    net: Net,
    kanal: &'static Kanal,
    remote: Mutex<HashMap<u64, (StreamInfo, Instant)>>,
    out: Mutex<Option<Arc<StreamOut>>>,
    ins: Mutex<HashMap<u64, Arc<StreamIn>>>,
}

impl VideoHub {
    /// Ekran paylaşımları
    pub fn start(net: Net) -> Arc<VideoHub> {
        VideoHub::kanalda(&EKRAN, net)
    }

    pub fn kameralar(net: Net) -> Arc<VideoHub> {
        VideoHub::kanalda(&KAMERA, net)
    }

    fn kanalda(kanal: &'static Kanal, net: Net) -> Arc<VideoHub> {
        let hub = Arc::new(VideoHub {
            net: net.clone(),
            kanal,
            remote: Mutex::new(HashMap::new()),
            out: Mutex::new(None),
            ins: Mutex::new(HashMap::new()),
        });
        let w = Arc::downgrade(&hub);
        let h = |f: fn(&VideoHub, u64, &[u8])| {
            let w: Weak<VideoHub> = w.clone();
            Arc::new(move |from: u64, b: &[u8]| {
                if let Some(h) = w.upgrade() {
                    f(&h, from, b)
                }
            })
        };
        net.set_handler(kanal.bilgi, h(VideoHub::on_info));
        net.set_handler(kanal.izle, h(|s, f, b| s.with_out(|o| o.on_watch(f, b))));
        net.set_handler(kanal.eksik, h(|s, f, b| s.with_out(|o| o.on_nack(f, b))));
        net.set_handler(kanal.bildirim, h(|s, f, b| s.with_out(|o| o.on_feedback(f, b))));
        net.set_handler(kanal.goruntu, h(|s, f, b| {
            let i = s.ins.lock().unwrap().get(&f).cloned();
            if let Some(i) = i {
                i.on_video(b);
            }
        }));
        hub
    }

    pub fn net(&self) -> Net {
        self.net.clone()
    }

    fn with_out(&self, f: impl FnOnce(&StreamOut)) {
        let o = self.out.lock().unwrap().clone();
        if let Some(o) = o {
            f(&o);
        }
    }

    fn on_info(&self, from: u64, b: &[u8]) {
        let Some(info) = StreamInfo::decode(b) else { return };
        let mut r = self.remote.lock().unwrap();
        if info.ended {
            // Yenisi başladıysa (kamera değiştirildi, hemen yeniden açıldı) geç gelen bu haber eskisinindir
            if r.get(&from).is_some_and(|(i, _)| i.id == info.id) {
                r.remove(&from);
            }
        } else {
            if let Some(i) = self.ins.lock().unwrap().get(&from) {
                i.set_stream(info.id);
            }
            r.insert(from, (info, Instant::now()));
        }
    }

    /// Şu an yayın yapan kişiler.
    pub fn streams(&self) -> Vec<(u64, StreamInfo)> {
        let mut r = self.remote.lock().unwrap();
        r.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(4));
        r.iter().map(|(k, (i, _))| (*k, i.clone())).collect()
    }

    pub fn stream_of(&self, from: u64) -> Option<StreamInfo> {
        self.streams().into_iter().find(|(f, _)| *f == from).map(|(_, i)| i)
    }

    /// Kendi yayınımızın taşıma katmanını bağlar ya da (None) çözer.
    pub fn set_out(&self, o: Option<Arc<StreamOut>>) {
        let old = std::mem::replace(&mut *self.out.lock().unwrap(), o);
        if let Some(old) = old {
            old.stop();
        }
    }

    /// `o`yu durdurur; yerine yenisi bağlandıysa ona dokunmaz.
    pub fn birak(&self, o: &Arc<StreamOut>) {
        self.out.lock().unwrap().take_if(|e| Arc::ptr_eq(e, o));
        o.stop();
    }

    pub fn out(&self) -> Option<Arc<StreamOut>> {
        self.out.lock().unwrap().clone()
    }

    /// `from` kişisinin yayınını izlemeye başlar; kareler sırayla `sink`'e gelir.
    /// `cozer`: bu bilgisayarın çözebildiği biçimler (yayıncıya bildirilir; çözemeyenler ona gösterilir).
    pub fn watch(&self, from: u64, cozer: Cozebilen, sink: FrameSink) -> Arc<StreamIn> {
        let i = Arc::new(StreamIn::start(self.kanal, self.net.clone(), from, cozer, sink));
        if let Some(info) = self.stream_of(from) {
            i.set_stream(info.id);
        }
        let old = self.ins.lock().unwrap().insert(from, i.clone());
        if let Some(o) = old {
            o.stop();
        }
        i
    }

    pub fn stop(&self) {
        let k = self.kanal;
        for t in [k.bilgi, k.izle, k.eksik, k.bildirim, k.goruntu] {
            self.net.remove_handler(t);
        }
        self.set_out(None);
        let ins: Vec<_> = self.ins.lock().unwrap().drain().map(|(_, v)| v).collect();
        for i in ins {
            i.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kamera::Olcu;
    use transport::{Istek, KAMERA};
    use crate::engine::{self, Config, Engine, Security, Session, VirtualIo};
    use std::net::SocketAddr;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    fn kisi(ad: &str, targets: Vec<SocketAddr>, kayip: u8) -> (Engine, u16) {
        kisi_hat(ad, targets, kayip, 0, 0)
    }

    fn kisi_hat(ad: &str, targets: Vec<SocketAddr>, kayip: u8, hat_kbps: u32, tampon_ms: u32) -> (Engine, u16) {
        let sock = engine::bind_socket(Some(0), false).unwrap();
        let port = sock.local_addr().unwrap().port();
        let cfg = Config {
            denoise: false,
            agc: false,
            loss_pct: kayip,
            shaper_kbps: hat_kbps,
            shaper_queue_ms: tampon_ms,
            virtual_io: Some(VirtualIo {
                input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))),
                output: Arc::new(Mutex::new(Vec::new())),
            }),
            ..Config::default()
        };
        let sess = Session { name: ad.into(), security: Security::RoomKey([5; 32]), targets };
        (Engine::start(sock, sess, cfg, Arc::new(|_| {})).unwrap(), port)
    }

    fn bekle(f: &dyn Fn() -> bool, ad: &str) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "{ad}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Ekran paylaşımıyla kamera aynı anda sürer, kareleri birbirine karışmaz.
    #[test]
    fn ekran_ve_kamera() {
        let (a, pa) = kisi("a", vec![], 0);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        bekle(&|| a.net().peers().len() == 1 && b.net().peers().len() == 1, "bağlanamadı");
        let mut izler = Vec::new();
        for (kanal, no) in [(&EKRAN, 100u32), (&KAMERA, 900)] {
            let (ha, hb) = (VideoHub::kanalda(kanal, a.net()), VideoHub::kanalda(kanal, b.net()));
            let info = StreamInfo { id: no, width: 640, height: 360, fps: 30, kbps: 1000, audio: false, ended: false };
            let out = Arc::new(StreamOut::kanalda(kanal, a.net(), info));
            ha.set_out(Some(out.clone()));
            bekle(&|| hb.stream_of(a.net().my_id()).is_some_and(|i| i.id == no), "duyurulmadı");
            let gelen = Arc::new(Mutex::new(Vec::new()));
            let g = gelen.clone();
            hb.watch(a.net().my_id(), Cozebilen::default(), Box::new(move |f| g.lock().unwrap().push(u32::from_be_bytes(f.data[..4].try_into().unwrap()))));
            bekle(&|| out.watchers() == 1, "izlenmiyor");
            izler.push((ha, hb, out, gelen, no));
        }
        for i in 0..30 {
            for (_, _, out, _, no) in &izler {
                out.push(sahte(no + i, i == 0, 2000));
            }
            thread::sleep(Duration::from_millis(15));
        }
        for (ha, hb, out, gelen, no) in izler {
            bekle(&|| gelen.lock().unwrap().len() == 30, "kareler gelmedi");
            assert_eq!(*gelen.lock().unwrap(), (no..no + 30).collect::<Vec<_>>());
            // Kalabalıkta en yüksek hız hemen iner, kameranınki ekran paylaşımının alt sınırının altına inebilir
            out.set_en_cok(150);
            assert_eq!(out.target_kbps(), if no == 900 { 150 } else { 400 });
            ha.stop();
            hb.stop();
        }
        a.stop();
        b.stop();
    }

    /// Hızla kapatılıp açılan kameranın geç biten kapanışı yenisini durdurmaz.
    #[test]
    fn eskisi_yenisini_durdurmaz() {
        let (a, pa) = kisi("a", vec![], 0);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        bekle(&|| a.net().peers().len() == 1 && b.net().peers().len() == 1, "bağlanamadı");
        let (ha, hb) = (VideoHub::kameralar(a.net()), VideoHub::kameralar(b.net()));
        let gorunen = || hb.stream_of(a.net().my_id()).map(|i| i.id);
        let ac = |id| {
            let info = StreamInfo { id, width: 640, height: 360, fps: 30, kbps: 1000, audio: false, ended: false };
            let o = Arc::new(StreamOut::kanalda(&KAMERA, a.net(), info));
            bekle(&|| gorunen() == Some(id), "duyurulmadı");
            ha.set_out(Some(o.clone()));
            o
        };
        let (eski, yeni) = (ac(1), ac(2));
        ha.birak(&eski);
        for _ in 0..40 {
            assert_eq!(gorunen(), Some(2));
            thread::sleep(Duration::from_millis(10));
        }
        assert!(ha.out().is_some_and(|o| Arc::ptr_eq(&o, &yeni)));
        ha.birak(&yeni);
        assert!(ha.out().is_none());
        bekle(&|| gorunen().is_none(), "bitmedi");
        a.stop();
        b.stop();
    }

    /// Kameradan en büyük görüntüyü isteyen izleyicininki gönderilir; yetişemeyenin sınırı aşılmaz, gizlenen ve
    /// giden sayılmaz. İsteğini bildirmeyen (eski sürüm) 720p 30 ile yetinir.
    #[test]
    fn izleyenin_istedigi() {
        let (a, pa) = kisi("a", vec![], 0);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        let (c, _) = kisi("c", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        bekle(&|| a.net().peers().len() == 2 && !b.net().peers().is_empty() && !c.net().peers().is_empty(), "bağlanamadı");
        let (ha, hb) = (VideoHub::kameralar(a.net()), VideoHub::kameralar(b.net()));
        let info = StreamInfo { id: 7, width: 1920, height: 1080, fps: 60, kbps: 6000, audio: false, ended: false };
        let out = Arc::new(StreamOut::kanalda(&KAMERA, a.net(), info));
        ha.set_out(Some(out.clone()));
        let o = |kisa, fps| Olcu { kisa, fps };
        assert_eq!(out.istenen(), Olcu::EN_BUYUK);
        out.onizleme_iste(Istek { olcu: o(360, 30), yetmiyor: false });
        assert_eq!(out.istenen(), o(360, 30));

        let rx = hb.watch(a.net().my_id(), Cozebilen::default(), Box::new(|_| {}));
        bekle(&|| out.istenen() == Olcu::EN_BUYUK, "izleyenin isteği gelmedi");
        rx.iste(Istek { olcu: o(480, 30), yetmiyor: false });
        bekle(&|| out.istenen() == o(480, 30), "küçülen istek gelmedi");
        // Eski sürüm: ölçü yok
        c.net().send(a.net().my_id(), KAMERA.izle, &[0, 0, 0, 7, 1, 0]);
        bekle(&|| out.watchers() == 2, "eski izleyici gelmedi");
        assert_eq!(out.istenen(), Olcu::ORTA);
        rx.iste(Istek { olcu: o(480, 30), yetmiyor: true });
        bekle(&|| out.istenen() == o(480, 30), "yetişemeyenin sınırı aşıldı");
        rx.iste(Istek { olcu: o(1080, 60), yetmiyor: false });
        bekle(&|| out.istenen() == Olcu::EN_BUYUK, "büyüyen istek gelmedi");
        rx.set_gizli(true);
        bekle(&|| out.istenen() == Olcu::ORTA, "gizlenen sayılıyor");
        rx.stop();
        c.net().send(a.net().my_id(), KAMERA.izle, &[0, 0, 0, 7, 0]);
        bekle(&|| out.istenen() == o(360, 30), "giden sayılıyor");
        ha.stop();
        hb.stop();
        for x in [a, b, c] {
            x.stop();
        }
    }

    /// Deneme kamerası yerel ağda uçtan uca. `SN`: süre, `GOS_HAT`: yükleme hattı (kbps), `GOS_OLCU`: "720p30" gibi üst
    /// sınır, `GOS_CIKIS`: gelen akış dosyası
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    #[ignore]
    fn kamera_uctan_uca() {
        let sayi = |ad: &str, yoksa: u32| std::env::var(ad).ok().and_then(|x| x.parse().ok()).unwrap_or(yoksa);
        if std::env::var_os("GOS_KAMERA").is_none() {
            std::env::set_var("GOS_KAMERA", "desen:0:1080p60");
        }
        let ust = std::env::var("GOS_OLCU").ok().and_then(|s| Olcu::oku(&s)).unwrap_or(Olcu::EN_BUYUK);
        let (a, pa) = kisi_hat("a", vec![], 0, sayi("GOS_HAT", 0), 300);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        bekle(&|| a.net().peers().len() == 1 && b.net().peers().len() == 1, "bağlanamadı");
        let (ha, hb) = (VideoHub::kameralar(a.net()), VideoHub::kameralar(b.net()));
        let info = StreamInfo { id: 5, width: 0, height: 0, fps: 30, kbps: kamera::EN_COK, audio: false, ended: false };
        let out = Arc::new(StreamOut::kanalda(&KAMERA, a.net(), info));
        let t = Instant::now();
        let k = kamera::Kamera::ac(out.clone(), None, ust, false).unwrap();
        println!("kameralar: {:?}, açılış {:?}", kamera::kameralar(), t.elapsed());
        ha.set_out(Some(out.clone()));
        let gelen = Arc::new(Mutex::new(Vec::<(Instant, EncodedFrame)>::new()));
        let g = gelen.clone();
        hb.watch(a.net().my_id(), Cozebilen::default(), Box::new(move |f| g.lock().unwrap().push((Instant::now(), f))));
        let mut once = 0;
        for i in 0..sayi("SN", 12) {
            thread::sleep(Duration::from_secs(1));
            let g = gelen.lock().unwrap();
            let bayt: usize = g[once..].iter().map(|f| f.1.data.len()).sum();
            let (info, anahtar) = (out.info(), g[once..].iter().filter(|f| f.1.key).count());
            println!("{i:2}. sn: {}×{}@{} hedef {} kbps, giden {} kbps, {} kare ({anahtar} anahtar), kuyruk {:.0} ms", info.width, info.height, info.fps, out.target_kbps(), bayt * 8 / 1000, g.len() - once, out.queue_ms());
            once = g.len();
        }
        let g = gelen.lock().unwrap();
        if let Some(yol) = std::env::var_os("GOS_CIKIS") {
            std::fs::write(yol, g.iter().flat_map(|f| f.1.data.iter().copied()).collect::<Vec<u8>>()).unwrap();
        }
        assert!(g[0].1.key && k.hata.lock().unwrap().is_none(), "{:?}", k.hata.lock().unwrap());
        assert!(g.len() as u32 > sayi("SN", 12) * 20, "yalnızca {} kare", g.len());
        let t = Instant::now();
        k.kapat();
        println!("kapanış {:?}", t.elapsed());
    }

    /// Sahte kare: ilk 4 bayt kare numarası, gerisi numaradan türetilen desen. Boyut, gerçek kodlayıcı gibi
    /// hedef bit hızına göre (anahtar kare 4 kat).
    fn sahte(n: u32, key: bool, len: usize) -> EncodedFrame {
        let mut d = n.to_be_bytes().to_vec();
        d.extend((0..len).map(|i| (i as u32 ^ n.wrapping_mul(31)) as u8));
        EncodedFrame { data: d, key, ts_ms: n * 16 }
    }

    /// Telefonun kodlayıcısının ayar bilgisi her anahtar karenin başında olmalı, iki kez olmamalı.
    #[test]
    fn ayar_bilgisi_anahtar_karede() {
        use transport::ayar_ekle;
        let (sps, idr) = ([0, 0, 0, 1, 0x67, 100, 0, 40, 0, 0, 0, 1, 0x68, 9], [0, 0, 0, 1, 0x65, 1, 2, 3]);
        let tam = ayar_ekle(&sps, &idr);
        assert_eq!(tam, [&sps[..], &idr[..]].concat());
        assert_eq!(ayar_ekle(&sps, &tam), tam);
        assert_eq!((ayar_ekle(&[], &idr), Bicim::kareden(&tam)), (idr.to_vec(), Bicim::H264));
        let (vps, irap) = ([0, 0, 0, 1, 0x40, 1, 0, 0, 0, 1, 0x42, 1, 0, 0, 0, 1, 0x44, 1], [0, 0, 0, 1, 0x26, 1, 7]);
        let tam = ayar_ekle(&vps, &irap);
        assert_eq!((Bicim::kareden(&tam), ayar_ekle(&vps, &tam)), (Bicim::Hevc, tam));
        // AV1: av1C kutusunun içindeki dizi başlığı zaman ayırıcıdan sonra gelir
        let (av1c, kare) = ([0x81, 0, 0, 0, 0x0a, 1, 5], [0x12, 0, 0x32, 1, 9]);
        let tam = ayar_ekle(&av1c, &kare);
        assert_eq!(tam, [0x12, 0, 0x0a, 1, 5, 0x32, 1, 9]);
        assert_eq!(ayar_ekle(&av1c, &tam), tam);
        assert_eq!(ayar_ekle(&av1c, &kare[2..]), tam[2..]);
    }

    /// Biçimi çözemeyen izleyiciler sayılır; kendi önizlememiz izleyici sayılmaz, kareyi ağa uğramadan alır ve
    /// yalnızken en yüksek hızla kodlanır.
    #[test]
    fn bicim_kurali_ve_onizleme() {
        let (a, pa) = kisi("a", vec![], 0);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        let (ha, hb) = (VideoHub::start(a.net()), VideoHub::start(b.net()));
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 3, width: 2560, height: 1440, fps: 60, kbps: 16000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        let ag = out.target_kbps();
        assert!(!out.izleniyor());

        // Yalnızca önizleme
        let n = Arc::new(AtomicU32::new(0));
        let k = n.clone();
        out.onizle(Some(Box::new(move |_| { k.fetch_add(1, Ordering::Relaxed); })));
        assert!(out.izleniyor() && out.watchers() == 0 && out.take_key_request());
        for i in 0..5 {
            out.push(sahte(i, i == 0, 2000));
        }
        assert_eq!(n.load(Ordering::Relaxed), 5);
        bekle(&|| out.target_kbps() == 16000, "önizleme en yüksek hızda değil");

        // Gerçek izleyici: hız ağa göre. Biçim yayıncının seçimi; çözemeyen izleyici yalnızca sayılır.
        let rx = hb.watch(a.my_id(), Cozebilen { hevc: true, av1: false }, Box::new(|_| {}));
        bekle(&|| out.watchers() == 1, "izleyici gelmedi");
        assert_eq!(out.target_kbps(), ag);
        for b in Bicim::HEPSI {
            assert_eq!(Bicim::kimlikten(b.kimlik()), Some(b));
        }
        assert_eq!(Bicim::kimlikten("vp9"), None);
        out.set_bicim(Bicim::Hevc);
        assert_eq!(out.cozemeyen(), 0);
        out.set_bicim(Bicim::Av1);
        bekle(&|| out.cozemeyen() == 1, "AV1 çözemeyen izleyici sayılmadı");
        rx.set_cozer(Cozebilen { hevc: false, av1: true });
        bekle(&|| out.cozemeyen() == 0, "AV1 çözebilen izleyici sayıldı");
        out.set_bicim(Bicim::Hevc);
        assert_eq!(out.cozemeyen(), 1, "HEVC çözemeyen izleyici sayılmadı");
        out.set_bicim(Bicim::H264);
        assert_eq!(out.cozemeyen(), 0);
        out.onizle(None);
        assert!(out.izleniyor());
        hb.stop();
        ha.stop();
    }

    /// Penceresi gizlenen izleyiciye görüntü gitmez (bakan kalmadıysa ekran da yakalanmaz) ama izleyici sayılır;
    /// yeniden görününce görüntü anahtar kareden sürer.
    #[test]
    fn gizli_izleyiciye_goruntu_gitmez() {
        let (a, pa) = kisi("a", vec![], 0);
        let (b, _) = kisi("b", vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0);
        let (ha, hb) = (VideoHub::start(a.net()), VideoHub::start(b.net()));
        let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 4, width: 1280, height: 720, fps: 60, kbps: 8000, audio: false, ended: false }));
        ha.set_out(Some(out.clone()));
        let gelen = Arc::new(Mutex::new(Vec::new()));
        let g = gelen.clone();
        let rx = hb.watch(a.my_id(), Cozebilen::default(), Box::new(move |f| g.lock().unwrap().push(f.key)));
        bekle(&|| out.izleniyor(), "izleyici gelmedi");
        let mut n = 0;
        let mut yayinla = |kac| {
            for _ in 0..kac {
                out.push(sahte(n, out.take_key_request(), 5000));
                n += 1;
                thread::sleep(Duration::from_millis(16));
            }
        };
        yayinla(20);
        bekle(&|| gelen.lock().unwrap().len() > 10, "görüntü gelmedi");
        rx.set_gizli(true);
        bekle(&|| !out.izleniyor(), "gizli izleyici için yakalama sürüyor");
        let once = gelen.lock().unwrap().len();
        yayinla(20);
        assert_eq!((out.watchers(), gelen.lock().unwrap().len()), (1, once));
        rx.set_gizli(false);
        bekle(&|| out.izleniyor(), "izleyici yeniden görünmedi");
        yayinla(20);
        bekle(&|| gelen.lock().unwrap().len() > once + 10, "görüntü sürmedi");
        assert!(gelen.lock().unwrap()[once], "anahtar kareyle başlamalı");

        // Önizleme de öyle
        let k = gelen.clone();
        rx.stop();
        bekle(&|| !out.izleniyor(), "izleyici ayrılmadı");
        out.onizle(Some(Box::new(move |f| k.lock().unwrap().push(f.key))));
        out.onizleme_gizle(true);
        assert!(!out.izleniyor());
        out.take_key_request();
        out.onizleme_gizle(false);
        assert!(out.izleniyor() && out.take_key_request());
        hb.stop();
        ha.stop();
    }

    /// Gerçek Tor ağı: üç kişi (kuran + iki katılan). Katılanlar birbirini kuran üzerinden bulmalı; kuran ekran
    /// paylaşırken izleyenin duyduğu ses kesilmemeli ve gecikmesi patlamamalı. İnternet ister.
    #[test]
    #[ignore]
    fn tor_uc_kisi_ve_yayin() {
        use crate::tor::dene_baslat;
        let seed = crate::keyring::random_bytes::<32>();
        let mk = |ad: &str, tone: bool| {
            let y = crate::yonet::Yonet::new(tone, true);
            let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            let addr = sock.local_addr().unwrap();
            let out = Arc::new(Mutex::new(Vec::new()));
            let mut ph = 0f32;
            let cfg = Config {
                denoise: false,
                agc: false,
                ghost: true,
                jitter_ms: 250,
                virtual_io: Some(VirtualIo {
                    input: Arc::new(Mutex::new(move |b: &mut [f32]| {
                        for x in b.iter_mut() {
                            ph += 440.0 * std::f32::consts::TAU / 48_000.0;
                            *x = if tone { 0.3 * ph.sin() } else { 0.0 };
                        }
                    })),
                    output: out.clone(),
                }),
                yonet: Some(y.clone()),
                ..Config::default()
            };
            let sess = Session { name: ad.into(), security: Security::RoomKey([9; 32]), targets: vec![] };
            (Arc::new(Engine::start(sock, sess, cfg, Arc::new(|_| {})).unwrap()), addr, out, y)
        };
        let (a, aa, _, ya) = mk("Kuran", true);
        let (b, ab, _, yb) = mk("Bir", false);
        let (c, ac, out_c, yc) = mk("İki", false);
        let t0 = Instant::now();
        let ta = dene_baslat(&seed, &ya, &a, aa);
        let tb = dene_baslat(&seed, &yb, &b, ab);
        let tc = dene_baslat(&seed, &yc, &c, ac);
        let full = |e: &Engine| {
            let p = e.stats().peers;
            p.len() == 2 && p.iter().all(|p| p.rtt_ms > 0)
        };
        while !(full(&a) && full(&b) && full(&c)) && t0.elapsed() < Duration::from_secs(480) {
            thread::sleep(Duration::from_millis(500));
        }
        println!("{:.0} sn: {} | {} | {}", t0.elapsed().as_secs_f64(), ta.status(), tb.status(), tc.status());
        assert!(full(&a) && full(&b) && full(&c), "üç kişi birbirini bulamadı");
        let rtts = |e: &Engine| e.stats().peers.iter().map(|p| format!("{} {} ms", p.name, p.rtt_ms)).collect::<Vec<_>>().join(", ");
        println!("Bir → [{}]   İki → [{}]", rtts(&b), rtts(&c));

        // Ekran paylaşımı: kuran yayınlar, "İki" izler
        let ha = VideoHub::start(a.net());
        let hc = VideoHub::start(c.net());
        let so = Arc::new(StreamOut::start(
            a.net(),
            StreamInfo { id: 5, width: 1280, height: 720, fps: 30, kbps: 1500, audio: false, ended: false },
        ));
        ha.set_out(Some(so.clone()));
        let w0 = Instant::now();
        while !hc.streams().iter().any(|(_, i)| i.id == 5) && w0.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(100));
        }
        let got = Arc::new(Mutex::new(0u32));
        let g = got.clone();
        let rx = hc.watch(a.my_id(), Cozebilen::default(), Box::new(move |_f: EncodedFrame| *g.lock().unwrap() += 1));
        out_c.lock().unwrap().clear();
        let total = 30 * 20u32; // 20 sn
        let start = Instant::now();
        let mut max_rtt = 0;
        for n in 0..total {
            let key = so.take_key_request() || n % 300 == 0;
            let len = so.target_kbps() as usize * 1000 / 8 / 30 * if key { 4 } else { 1 };
            so.push(sahte(n, key, len.max(200)));
            if n % 30 == 0 {
                let r = c.stats().peers.iter().find(|p| p.name == "Kuran").map_or(0, |p| p.rtt_ms);
                max_rtt = max_rtt.max(r);
                println!("{:2} sn: hedef {} kbps, İki↔Kuran ses gidiş-dönüş {} ms", n / 30, so.target_kbps(), r);
            }
            let due = start + Duration::from_micros(33_333 * (n as u64 + 1));
            if let Some(d) = due.checked_duration_since(Instant::now()) {
                thread::sleep(d);
            }
        }
        let o = out_c.lock().unwrap().clone();
        // Sesin kesildiği 20 ms'lik dilimler
        let gaps = o.chunks(960).filter(|ch| ch.iter().map(|x| x * x).sum::<f32>() / (ch.len() as f32) < 0.001).count();
        let frames = *got.lock().unwrap();
        println!(
            "yayın: {frames}/{total} kare, son hedef {} kbps, atlanan {}; ses: {} dilimden {} sessiz; en yüksek gidiş-dönüş {max_rtt} ms",
            so.target_kbps(),
            rx.stats().dropped,
            o.len() / 960,
            gaps
        );
        ha.stop();
        hc.stop();
        assert!(frames > total / 5, "yayın neredeyse hiç ulaşmadı");
        assert!(gaps * 10 < o.len() / 960, "ses çok kesildi");
        drop((ta, tb, tc));
    }

    /// %3 kayıplı ağda 60 FPS, ~15 Mbps yayın: kareler sırayla, bozulmadan ve neredeyse eksiksiz gelir.
    #[test]
    fn yayin_kayipla() {
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (a, pa) = kisi("Yayıncı", vec![], 3);
        let (b, _) = kisi("İzleyici", vec![lo(pa)], 3);
        let ha = VideoHub::start(a.net());
        let hb = VideoHub::start(b.net());
        let t = Instant::now();
        while (a.net().peers().is_empty() || b.net().peers().is_empty()) && t.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
        }
        let out = Arc::new(StreamOut::start(
            a.net(),
            StreamInfo { id: 77, width: 1920, height: 1080, fps: 60, kbps: 20_000, audio: false, ended: false },
        ));
        ha.set_out(Some(out.clone()));
        thread::sleep(Duration::from_millis(1200)); // bilgi paketi gelsin

        let got: Arc<Mutex<Vec<(u32, bool, bool)>>> = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        assert!(hb.streams().iter().any(|(_, i)| i.id == 77), "yayın duyurusu gelmeli");
        let a_id = a.my_id();
        let rx = hb.watch(
            a_id,
            Cozebilen::default(),
            Box::new(move |f: EncodedFrame| {
                let n = u32::from_be_bytes(f.data[..4].try_into().unwrap());
                let ok = f.data == sahte(n, f.key, f.data.len() - 4).data;
                g.lock().unwrap().push((n, f.key, ok));
            }),
        );
        let total = 300u32; // 5 sn
        let start = Instant::now();
        for n in 0..total {
            let key = out.take_key_request() || n % 240 == 0;
            let len = out.target_kbps() as usize * 1000 / 8 / 60 * if key { 4 } else { 1 } + (n as usize * 7919) % 3000;
            out.push(sahte(n, key, len));
            if n % 60 == 0 {
                println!("{} sn: hedef {} kbps", n / 60, out.target_kbps());
            }
            let due = start + Duration::from_micros(16_667 * (n as u64 + 1));
            if let Some(d) = due.checked_duration_since(Instant::now()) {
                thread::sleep(d);
            }
        }
        thread::sleep(Duration::from_millis(800));
        let v = got.lock().unwrap().clone();
        let st = rx.stats();
        println!(
            "teslim {} / {}, atlanan {}, izleyici {}, hedef {} kbps, gönderilen {:.1} MB",
            v.len(),
            total,
            st.dropped,
            out.watchers(),
            out.target_kbps(),
            out.inner.sent_bytes.load(Ordering::Relaxed) as f64 / 1e6
        );
        assert!(v.iter().all(|x| x.2), "bozuk kare");
        assert!(v.windows(2).all(|w| w[1].0 > w[0].0), "sıra bozuk");
        assert!(v.first().is_some_and(|x| x.1), "ilk kare anahtar kare olmalı");
        let first = v[0].0;
        assert!(v.len() as f64 >= (total - first) as f64 * 0.9, "çok kare kayboldu: {}", v.len());
        hb.stop();
        ha.stop();
    }

    /// İki taraf aynı güvenlik kodunu görür (geçici anahtarlar ping'le değişildi).
    #[test]
    fn guvenlik_kodu_iki_tarafta_ayni() {
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (a, pa) = kisi("A", vec![], 0);
        let (b, _) = kisi("B", vec![lo(pa)], 0);
        let t = Instant::now();
        let code = |e: &Engine| e.stats().peers.first().and_then(|p| p.safety.clone());
        while (code(&a).is_none() || code(&b).is_none()) && t.elapsed() < Duration::from_secs(6) {
            thread::sleep(Duration::from_millis(50));
        }
        let (ca, cb) = (code(&a), code(&b));
        println!("A: {ca:?}, B: {cb:?}");
        assert!(ca.is_some());
        assert_eq!(ca, cb);
    }

    /// 2K 60 FPS yayın, gerçek hayattaki gibi aksayan hatlarda: görüntü donmamalı, hız dibe inip orada kalmamalı.
    /// Her hat iki yönde 15 ms; `kural(sn, r, boy)` ek gecikme ya da kayıp verir.
    #[test]
    fn iki_k_yayin_donmaz() {
        use crate::engine::SanalAg;
        type Kural = fn(f64, &mut dyn FnMut() -> f64, &mut f64) -> Option<f64>;
        // (ad, hat kbps, tampon ms, kural, en uzun donma ms, en az ortalama hedef kbps)
        let sen: Vec<(&str, u32, u32, Kural, u64, u32)> = vec![
            ("4 sn'de bir 300 ms takılma", 0, 0, |t, _, _| Some(if t > 3.0 && t % 4.0 < 0.3 { (0.3 - t % 4.0) * 1000.0 } else { 0.0 }), 600, 9_000),
            ("%2 rastgele kayıp", 0, 0, |_, r, _| (r() > 0.02).then_some(0.0), 400, 9_000),
            ("%7 rastgele kayıp", 0, 0, |_, r, _| (r() > 0.07).then_some(0.0), 600, 7_000),
            // Kablosuz ağ: saniyede ~1 kez 30 ms süren toplu kayıp, 0-12 ms titreme
            ("toplu kayıplar", 0, 0, |t, r, son| {
                if r() < 0.0005 { *son = t + 0.03 }
                (t >= *son).then(|| r() * 12.0)
            }, 500, 9_000),
            ("12 Mbps hat, 60 ms tampon", 12_000, 60, |_, _, _| Some(0.0), 700, 5_500),
        ];
        let sec = std::env::var("MOKOKO_SEN").ok();
        for (ad, hat, tampon, kural, en_donma, en_az) in sen {
            if sec.as_ref().is_some_and(|s| !ad.contains(s.as_str())) {
                continue;
            }
            let mk = |targets: Vec<SocketAddr>, yayinci: bool| {
                let sock = engine::bind_socket(Some(0), false).unwrap();
                let port = sock.local_addr().unwrap().port();
                let (t0, mut s, mut son) = (Instant::now(), 99u64, 0.0);
                let ag = SanalAg(Arc::new(Mutex::new(move |_, _| {
                    let mut r = || {
                        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        (s >> 11) as f64 / (1u64 << 53) as f64
                    };
                    let ek = if yayinci { kural(t0.elapsed().as_secs_f64(), &mut r, &mut son)? } else { 0.0 };
                    Some(Duration::from_secs_f64((15.0 + ek) / 1000.0))
                })));
                let cfg = Config {
                    denoise: false,
                    agc: false,
                    shaper_kbps: if yayinci { hat } else { 0 },
                    shaper_queue_ms: tampon,
                    virtual_net: Some(ag),
                    virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
                    ..Config::default()
                };
                (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([5; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
            };
            let (a, pa) = mk(vec![], true);
            let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))], false);
            let (ha, hb) = (VideoHub::start(a.net()), VideoHub::start(b.net()));
            let t = Instant::now();
            while (a.net().peers().is_empty() || b.net().peers().is_empty()) && t.elapsed() < Duration::from_secs(5) {
                thread::sleep(Duration::from_millis(20));
            }
            let out = Arc::new(StreamOut::start(a.net(), StreamInfo { id: 3, width: 2560, height: 1440, fps: 60, kbps: 16_000, audio: false, ended: false }));
            ha.set_out(Some(out.clone()));
            thread::sleep(Duration::from_millis(1200));
            let gelen: Arc<Mutex<Vec<f64>>> = Arc::default();
            let start = Instant::now();
            let g = gelen.clone();
            let _rx = hb.watch(a.my_id(), Cozebilen::default(), Box::new(move |_: EncodedFrame| g.lock().unwrap().push(start.elapsed().as_secs_f64())));
            let (mut kodlanan, mut anahtar, mut hedefler, mut key) = (0, 0, vec![], false);
            let ms: u64 = 24_000;
            for k in 0..ms * 60 / 1000 {
                key |= out.take_key_request();
                // Gerçek hat gibi: kuyruk doluysa kare kodlanmaz
                if out.queue_ms() < transport::ENCODE_HOLD_MS && out.watchers() > 0 {
                    let len = out.target_kbps() as usize * 1000 / 8 / 60 * if key { 5 } else { 1 };
                    out.push(sahte(k as u32, key, len));
                    kodlanan += 1;
                    anahtar += key as u32;
                    key = false;
                }
                if k % 6 == 0 && k > 480 {
                    hedefler.push(out.target_kbps());
                }
                if let Some(d) = (start + Duration::from_micros(16_667 * (k + 1))).checked_duration_since(Instant::now()) {
                    thread::sleep(d);
                }
            }
            thread::sleep(Duration::from_millis(400));
            let v: Vec<f64> = gelen.lock().unwrap().iter().copied().filter(|t| *t > 4.0).collect();
            let donma: Vec<u64> = v.windows(2).map(|w| ((w[1] - w[0]) * 1000.0) as u64).collect();
            let en_uzun = donma.iter().copied().max().unwrap_or(99_999);
            let uzunlar = donma.iter().filter(|d| **d > 200).count();
            let ort = hedefler.iter().sum::<u32>() / hedefler.len() as u32;
            println!(
                "{ad:28}: en uzun donma {en_uzun} ms, 200 ms'yi geçen {uzunlar}, 4. sn'den sonra {} kare/sn, hedef ortalama {ort} en az {} kbps, kodlanan {kodlanan}, anahtar {anahtar}",
                v.len() as u64 * 1000 / (ms - 4000), hedefler.iter().min().unwrap()
            );
            hb.stop();
            ha.stop();
            if std::env::var("MOKOKO_OLC").is_err() {
                assert!(en_uzun < en_donma && ort > en_az, "{ad}");
            }
        }
    }

    /// Arkadaşın durumu: yayıncının yükleme hattı 12 Mbps, modemi 1 saniyeye kadar biriktiriyor ("bufferbloat"),
    /// yayın 28 Mbps'ye (4K60) kadar çıkmak istiyor. Bit hızı hattı doldurmamalı: yayıncının sesi
    /// (aynı hattan gider) gecikmemeli. Kodlayıcı benzetimi her karede hedef bit hızı kadar veri üretir.
    #[test]
    fn darbogazda_ses_gecikmez() {
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (a, pa) = kisi_hat("Yayıncı", vec![], 0, 12_000, 1000);
        let (b, _) = kisi("İzleyici", vec![lo(pa)], 0);
        let ha = VideoHub::start(a.net());
        let hb = VideoHub::start(b.net());
        let t = Instant::now();
        while (a.net().peers().is_empty() || b.net().peers().is_empty()) && t.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
        }
        let out = Arc::new(StreamOut::start(
            a.net(),
            StreamInfo { id: 9, width: 3840, height: 2160, fps: 60, kbps: 28_000, audio: false, ended: false },
        ));
        ha.set_out(Some(out.clone()));
        thread::sleep(Duration::from_millis(1200));
        let got = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let g = got.clone();
        let _rx = hb.watch(a.my_id(), Cozebilen::default(), Box::new(move |_f: EncodedFrame| {
            g.fetch_add(1, Ordering::Relaxed);
        }));
        let secs = 14u32;
        let start = Instant::now();
        let mut rtts: Vec<(f64, u32, u32)> = Vec::new();
        let mut n = 0u32;
        while start.elapsed() < Duration::from_secs(secs as u64) {
            let kbps = out.target_kbps();
            let key = out.take_key_request();
            let len = (kbps as usize * 1000 / 8 / 60) * if key { 4 } else { 1 };
            let mut d = n.to_be_bytes().to_vec();
            d.resize(len.max(8), 7);
            out.push(EncodedFrame { data: d, key, ts_ms: n * 16 });
            n += 1;
            if n % 15 == 0 {
                let r = b.stats().peers.first().map_or(0, |p| p.rtt_ms);
                rtts.push((start.elapsed().as_secs_f64(), r, kbps));
            }
            let due = start + Duration::from_micros(16_667 * n as u64);
            if let Some(d) = due.checked_duration_since(Instant::now()) {
                thread::sleep(d);
            }
        }
        for (t, r, k) in &rtts {
            if (*t * 4.0).round() as u32 % 4 == 0 {
                println!("{t:5.1} sn: ses gidiş-dönüş {r:4} ms, yayın hedefi {k:5} kbps");
            }
        }
        let late: Vec<&(f64, u32, u32)> = rtts.iter().filter(|x| x.0 > 6.0).collect();
        let mut r: Vec<u32> = late.iter().map(|x| x.1).collect();
        r.sort();
        let med = r[r.len() / 2];
        let max = *r.last().unwrap();
        let ks: Vec<u32> = late.iter().map(|x| x.2).collect();
        let kavg = ks.iter().sum::<u32>() as f64 / ks.len() as f64;
        let frames = got.load(Ordering::Relaxed);
        println!("6. sn'den sonra: gidiş-dönüş ortanca {med} ms, en kötü {max} ms; ortalama hedef {kavg:.0} kbps; teslim {frames}/{n} kare");
        assert!(med < 120, "ses gecikmesi yüksek: {med} ms");
        assert!(max < 350, "ses gecikmesi sıçradı: {max} ms");
        assert!(kavg > 5_000.0 && kavg < 12_000.0, "bit hızı hatta uymadı: {kavg}");
        assert!(frames as f64 > n as f64 * 0.8, "çok kare kayboldu: {frames}/{n}");
        hb.stop();
        ha.stop();
    }
}
