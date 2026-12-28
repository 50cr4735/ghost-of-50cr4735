//! Görüntü taşıma: kodlanmış kareleri parçalara böler, hızı ayarlanmış (pacing) gönderir,
//! kayıp parçaları yeniden gönderir, izleyicilerin bildirimlerine göre bit hızını ayarlar.
//!
//! Paketler (şifreli kanalın içinde, `[tür][gönderen]` başlığından sonra):
//! - 22 BİLGİ    `[yayın:4][en:2][boy:2][fps:1][kbps:4][bayrak:1]`        her saniye herkese (bayrak b7 = bitti)
//! - 23 İZLE     `[yayın:4][açık:1][bayrak:1][kısa kenar/8:1][fps:1]`     izleyiciden her saniye (çözebildiği biçimler ve penceresinin gizli olduğu: `COZER_…`, `GIZLI`; sonrası yalnızca kamerada: `Istek`)
//! - 24 GÖRÜNTÜ  `[yayın:4][kare:4][parça:2][adet:2][bayrak:1][zaman:4][gönderim:4][veri]` (bayrak b0 = anahtar kare)
//! - 25 EKSİK    `[yayın:4][n:1]{[kare:4][k:1][parça:2 × k]}`             k = 0: karenin tamamı
//! - 26 BİLDİRİM `[yayın:4][alınan:4][kayıp:4][bayt:4][anahtar iste:1][kuyruk gecikmesi ms:2][süre ms:2]`
//!
//! Ekran paylaşımı ve kamera aynı biçimi ayrı türlerle kullanır (`Kanal`; kamera: 30–34), ikisi aynı anda sürebilir.
//!
//! Bit hızı denetimi kayba ve **gecikmeye** bakar: her parçada gönderim anı vardır; izleyici, yolun en kısa
//! gecikmesine göre ne kadar fazladan beklendiğini (modemde/hatta biriken kuyruk) ölçer. Kuyruk büyümeye
//! başlayınca bit hızı düşürülür; böylece yükleme hattı dolmaz ve aynı hattan giden **ses** takılmaz.
//! (16–20, bu biçimden önceki sürümün türleriydi; eski sürümlerle karışmasın diye kullanılmıyor.)

use super::kamera::Olcu;
use crate::engine::Net;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Bir görüntü kanalının paket türleri ve hız sınırları.
#[derive(Debug, PartialEq)]
pub struct Kanal {
    pub bilgi: u8,
    pub izle: u8,
    pub goruntu: u8,
    pub eksik: u8,
    pub bildirim: u8,
    /// Yayın bu hızla (kbps) başlar, ağ elverdikçe en yüksek hıza çıkar; bundan aşağı inmez.
    pub bas_kbps: u32,
    pub en_az_kbps: u32,
    /// Hat henüz hiç dolmamışken hız her adımda bu katına çıkar
    ilk_artis: f64,
}
pub static EKRAN: Kanal = Kanal { bilgi: 22, izle: 23, goruntu: crate::engine::KIND_VIDEO_DATA, eksik: 25, bildirim: 26, bas_kbps: 8_000, en_az_kbps: 400, ilk_artis: 1.1 };
pub static KAMERA: Kanal = Kanal { bilgi: 30, izle: 31, goruntu: crate::engine::KIND_KAMERA_DATA, eksik: 33, bildirim: 34, bas_kbps: 700, en_az_kbps: 120, ilk_artis: 1.2 };

/// Parça başına görüntü verisi (UDP paketi ~1200 bayt kalsın).
pub const FRAG: usize = 1120;
const VHDR: usize = 21;
/// Gönderim anının başlıktaki yeri
const STAMP_AT: usize = 17;
const FEEDBACK_EVERY: Duration = Duration::from_millis(250);
const INFO_EVERY: Duration = Duration::from_secs(1);
/// Kuyruktaki paketler bu aralıklarla yola çıkar. Telefonda daha seyrek uyanılır: saniyede bin uyanma pili tüketir;
/// birkaç paketin art arda çıkması (WebRTC de 5 ms'de bir yollar) Wi-Fi'da ayrıca hava süresi kazandırır.
const ADIM: Duration = Duration::from_millis(if cfg!(target_os = "android") { 4 } else { 1 });
const WATCH_TIMEOUT: Duration = Duration::from_millis(3500);
/// "İzliyorum" bildirimi bu aralıkla yinelenir.
const WATCH_EVERY: Duration = Duration::from_secs(1);
/// Bu kadar süre paket gelmediyse yayın durağandır (ekranda değişen bir şey yok).
const DURGUN: Duration = Duration::from_millis(100);
/// Kareler yeniden gönderme için bu kadar (ms) saklanır: izleyici eksik kareyi en çok 2,5 sn bekler.
const SAKLA_MS: u32 = 2_700;
/// 2K ve üstünde HEVC bu oranda daha az veriyle H.264 kadar iyi: dar hatlar ve aynı hattan giden ses rahatlasın.
const HEVC_ORAN: f64 = 0.75;
/// AV1 en az HEVC kadar verimli (donanım kodlayıcılarında ölçülmedi; HEVC ile aynı oran kullanılır).
const AV1_ORAN: f64 = 0.75;
/// İZLE paketindeki bayrak: bu izleyici HEVC çözebiliyor (biçimi değiştirmez; yayıncıya çözemeyenler gösterilir)
const COZER_HEVC: u8 = 1;
/// Büyük HEVC görüntünün tamamını gösterebiliyor (1.5.0'ın izleme penceresi yalnızca 1280×720'lik köşesini gösterir)
const COZER_HEVC_BUYUK: u8 = 2;
/// AV1 çözebiliyor (1.14.0'dan önceki izleyiciler bildirmez: AV1 yayını göremezler)
const COZER_AV1: u8 = 4;
/// İzleme penceresi simge durumunda ya da başka pencerelerin arkasında: görüntü istemiyor, yayının sesini dinliyor.
/// (2.2.0 ve öncesinin yayıncıları bilmez, göndermeyi sürdürür; izleyici gelen görüntüyü atar.)
const GIZLI: u8 = 8;
/// Gönderme kuyruğu bundan uzunsa (hedef hızla ms) yeni kare kodlanmaz, bekletilir. Kodlanmış veriyi
/// atmak kare zincirini kırar (izleyici anahtar kare bekler, donar); kodlamadan önce bekletmek yalnızca
/// kare hızını düşürür. Hızlı değişen oyun görüntüsünde kodlayıcı hedefin birkaç katını üretebiliyor.
pub const ENCODE_HOLD_MS: f64 = 100.0;
/// Kuyrukta (yeni kare gelmeden önce) bu kadar birikme varsa artık gecikme demek: kuyruk boşaltılır.
const FLUSH_MS: f64 = 3000.0;

/// Görüntünün sıkıştırma biçimi. Yayıncı paylaşım panelinde seçer (ilk açılışta H.264); seçilen biçim her
/// çözünürlükte kullanılır. Ekran kartı kodlayamıyorsa yayın başlamaz, başka biçime dönülmez; çözemeyen
/// izleyiciler yayıncıya gösterilir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Bicim {
    #[default]
    H264,
    Hevc,
    Av1,
}

impl Bicim {
    pub const HEPSI: [Bicim; 3] = [Bicim::H264, Bicim::Hevc, Bicim::Av1];

    pub fn ad(self) -> &'static str {
        match self {
            Bicim::H264 => "H.264",
            Bicim::Hevc => "HEVC",
            Bicim::Av1 => "AV1",
        }
    }

    /// Ayarlarda saklanan kimlik ("h264", "hevc", "av1").
    pub fn kimlik(self) -> &'static str {
        match self {
            Bicim::H264 => "h264",
            Bicim::Hevc => "hevc",
            Bicim::Av1 => "av1",
        }
    }

    pub fn kimlikten(s: &str) -> Option<Bicim> {
        Bicim::HEPSI.into_iter().find(|b| b.kimlik() == s)
    }

    /// Anahtar karenin biçimi. AV1 karesi zaman ayırıcıyla ya da dizi başlığıyla başlar; diğerlerinde birimler 00 00 01
    /// ile ayrılır, HEVC'nin ilk birimi VPS, SPS ya da AUD'dir (bu değerler H.264'te geçersizdir).
    pub fn kareden(d: &[u8]) -> Bicim {
        if d.starts_with(&[0x12, 0]) || d.first().is_some_and(|b| b & 0xfa == 0x0a) {
            return Bicim::Av1;
        }
        match d.windows(4).find(|w| w.starts_with(&[0, 0, 1])) {
            Some([.., 0x40 | 0x42 | 0x46]) => Bicim::Hevc,
            _ => Bicim::H264,
        }
    }

    /// Aynı görüntü için H.264'e göre gereken veri: yayının en yüksek hızı bununla çarpılır.
    pub fn oran(self) -> f64 {
        match self {
            Bicim::H264 => 1.0,
            Bicim::Hevc => HEVC_ORAN,
            Bicim::Av1 => AV1_ORAN,
        }
    }

    /// İzleyicinin bu biçimi gösterebilmek için bildirmesi gereken `COZER_…` bayrakları.
    fn gerek(self) -> u8 {
        match self {
            Bicim::H264 => 0,
            Bicim::Hevc => COZER_HEVC | COZER_HEVC_BUYUK,
            Bicim::Av1 => COZER_AV1,
        }
    }
}

/// Android'in kodlayıcısı ayar bilgisini (SPS, PPS; AV1'de dizi başlığı) ayrı verir: yeni izleyici çözmeye her anahtar
/// kareden başlayabilsin diye karenin başına eklenir. Kare onu zaten taşıyorsa olduğu gibi kalır.
#[cfg(any(test, target_os = "android"))]
pub(crate) fn ayar_ekle(ayar: &[u8], kare: &[u8]) -> Vec<u8> {
    let dizi = |d: &[u8]| d.first().is_some_and(|b| b & 0xfa == 0x0a);
    // AV1'in ayarı av1C kutusudur (4 bayt, sonra dizi başlığı)
    let av1 = if ayar.first() == Some(&0x81) { ayar.get(4..) } else { Some(ayar).filter(|a| dizi(a)) };
    let (bas, ayar) = match av1 {
        Some(a) => {
            let bas = if kare.starts_with(&[0x12, 0]) { 2 } else { 0 }; // zaman ayırıcı başta kalır
            (bas, if dizi(&kare[bas..]) { &[][..] } else { a })
        }
        None => {
            // H.264'te SPS 7. tür, HEVC'de VPS/SPS 0x40/0x42; önünde yalnızca AUD ve SEI olabilir
            let hevc = Bicim::kareden(ayar) == Bicim::Hevc;
            let var = kare[..kare.len().min(256)].windows(4).any(|w| w.starts_with(&[0, 0, 1]) && if hevc { matches!(w[3], 0x40 | 0x42) } else { w[3] & 31 == 7 });
            (0, if var { &[][..] } else { ayar })
        }
    };
    [&kare[..bas], ayar, &kare[bas..]].concat()
}

/// İzleyicinin çözebildiği biçimler (H.264'ü herkes çözer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Cozebilen {
    pub hevc: bool,
    pub av1: bool,
}

impl Cozebilen {
    fn bayrak(self) -> u8 {
        (if self.hevc { COZER_HEVC | COZER_HEVC_BUYUK } else { 0 }) | if self.av1 { COZER_AV1 } else { 0 }
    }
}

/// Kodlanmış bir kare (H.264 / HEVC: Annex B; AV1: OBU dizisi, "low overhead bitstream format").
#[derive(Clone, Debug)]
pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub key: bool,
    /// Yayın başından beri geçen süre (ms)
    pub ts_ms: u32,
}

/// Bir yayının özellikleri.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamInfo {
    pub id: u32,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    /// Şu anki bit hızı
    pub kbps: u32,
    /// Bilgisayar sesi de var mı
    pub audio: bool,
    pub ended: bool,
}

impl StreamInfo {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(16);
        v.extend_from_slice(&self.id.to_be_bytes());
        v.extend_from_slice(&self.width.to_be_bytes());
        v.extend_from_slice(&self.height.to_be_bytes());
        v.push(self.fps);
        v.extend_from_slice(&self.kbps.to_be_bytes());
        v.push(self.audio as u8 | (self.ended as u8) << 7);
        v
    }
    pub fn decode(b: &[u8]) -> Option<StreamInfo> {
        if b.len() < 14 {
            return None;
        }
        Some(StreamInfo {
            id: u32::from_be_bytes(b[..4].try_into().ok()?),
            width: u16::from_be_bytes([b[4], b[5]]),
            height: u16::from_be_bytes([b[6], b[7]]),
            fps: b[8],
            kbps: u32::from_be_bytes(b[9..13].try_into().ok()?),
            audio: b[13] & 1 != 0,
            ended: b[13] & 0x80 != 0,
        })
    }
}

/// İzleyicinin kameradan istediği görüntü: kutusu küçükse büyüğü boşuna gelmesin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Istek {
    pub olcu: Olcu,
    /// Cihazı daha büyüğünü çözüp göstermeye yetişemiyor: başkaları istese de aşılmaz
    pub yetmiyor: bool,
}

impl Istek {
    const HEPSI: Istek = Istek { olcu: Olcu::EN_BUYUK, yetmiyor: false };

    fn yaz(self) -> [u8; 2] {
        [(self.olcu.kisa / 8).min(255) as u8, self.olcu.fps.min(127) as u8 | (self.yetmiyor as u8) << 7]
    }

    fn oku(b: &[u8]) -> Option<Istek> {
        let [kisa, fps, ..] = *b else { return None };
        (kisa > 0 && fps & 127 > 0).then_some(Istek { olcu: Olcu { kisa: kisa as u32 * 8, fps: (fps & 127) as u32 }, yetmiyor: fps & 128 != 0 })
    }

    /// Tek görüntü herkese gider: isteklerin en büyüğü, yetişemeyenlerin sınırı aşılmadan.
    fn birlestir(l: impl Iterator<Item = Istek> + Clone) -> Option<Olcu> {
        let en_cok = l.clone().map(|i| i.olcu).reduce(|a, b| Olcu { kisa: a.kisa.max(b.kisa), fps: a.fps.max(b.fps) })?;
        Some(l.filter(|i| i.yetmiyor).fold(en_cok, |o, i| o.ortak(i.olcu)))
    }
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes(b[..4].try_into().unwrap())
}

// ───────────────────────────── Gönderen ─────────────────────────────

struct Watcher {
    last: Instant,
    loss: f64,
    fb_at: Instant,
    /// Çözebildiğini bildirdiği biçimler (`COZER_…`) ve `GIZLI`
    cozer: u8,
    /// Yolda biriken kuyruk gecikmesi (ms): son ve bir önceki bildirim
    qdelay: f64,
    once: f64,
    /// İzleyiciye ulaşan veri hızı (kbps)
    recv_kbps: f64,
    /// Kamera: istediği görüntü. 2.8.0'dan öncekiler bildirmez, yetişemediklerini de söyleyemez: `Olcu::ORTA`
    istek: Istek,
}

impl Watcher {
    /// Görüntü istiyor (penceresi gizli değil)
    fn goruyor(&self) -> bool {
        self.cozer & GIZLI == 0
    }
}

enum Pkt {
    All(Arc<Vec<u8>>),
    To(u64, Arc<Vec<u8>>),
}

pub(crate) struct OutState {
    info: StreamInfo,
    watchers: HashMap<u64, Watcher>,
    queue: VecDeque<Pkt>,
    /// yeniden gönderimler önce
    urgent: VecDeque<Pkt>,
    queued_bytes: usize,
    /// Gönderilen kareler: (kare, zamanı, parçaları)
    history: VecDeque<(u32, u32, Vec<Arc<Vec<u8>>>)>,
    /// Yeniden gönderilen parçalar: (kime, kare, parça) → an. Aynı parça yoldayken bir daha gönderilmez.
    yeniden: HashMap<(u64, u32, u16), Instant>,
    pub(crate) next_frame: u32,
    last_key_req: Instant,
    /// Son düşürme ve son artırma
    last_rate_change: Instant,
    last_inc: Instant,
    max_kbps: u32,
    hiz: Hiz,
    bicim: Bicim,
    /// Sesimiz birine bozuk ulaşırken yayına izin verilen hız (kbps) ve son kısılma anı
    ses_tavan: f64,
    ses_kisma: Instant,
    /// Kodlayıcının son denetim aralığında ürettiği bayt
    produced: usize,
    /// Yalnızca kendi önizlememiz varken en yüksek hızla kodlanır; ağ için ayarlanmış hız burada bekler.
    ag_hizi: Option<u32>,
    /// Bilgi paketi sırası beklenmeden gitsin
    duyur: bool,
    onizleme_istek: Istek,
}

/// Yolda bu kadar (ms) kuyruk sürüyorsa hat doluyor demektir
const KUYRUK: f64 = 50.0;

/// Bit hızı denetiminin belleği.
#[derive(Default)]
struct Hiz {
    /// Son tıkanmadan önceki hız: tıkanıklık geçince buraya çabuk dönülür
    iyi: f64,
    /// Yalnızca kayıp yüzünden düşürmeye başlarkenki (hız, kayıp) ve düşürme sayısı
    kayip_bas: Option<(f64, f64, u32)>,
    /// Hız düşürmekle azalmayan kayıp (kablosuz ağın kendi kaybı) ve ölçüldüğü an: tıkanma sayılmaz
    dogal: Option<(f64, Instant)>,
    /// Tıkanıklık hemen geçti diye eski hıza dönüldüğü an
    geri: Option<Instant>,
    /// Hattın gerçekten dar olduğu (dönünce yeniden tıkandığı) son an
    dar: Option<Instant>,
    /// Sakinleşmeden art arda düşürme sayısı
    dusus: u32,
}

/// Bir denetim adımının girdisi
struct Olcum {
    /// En kötü izleyicinin kuyruk gecikmesi (ms); bir önceki bildirime göre azalıyor mu
    qd: f64,
    azaliyor: bool,
    /// İki bildirimdir üst üste yüksek
    suregen: bool,
    loss: f64,
    /// Ulaşan ve üretilen hız (kbps)
    ulasan: f64,
    uretilen: f64,
    /// Son düşürmeden ve artırmadan beri (ms)
    dus_ms: u128,
    art_ms: u128,
    ilk_artis: f64,
}

impl Hiz {
    /// Hat yakın zamanda dolmuş muydu? (tek seferlik takılmalar sayılmaz)
    fn dar_hat(&self, now: Instant) -> bool {
        self.dar.is_some_and(|t| now - t < Duration::from_secs(120))
    }

    /// Yeni hedef hız. Bir adımda en fazla %40 düşer: tek bir takılma yayını dibe indirmesin (eskiden ulaşan hız
    /// takılma anında sıfıra yakın ölçülünce hedef birkaç yüz kbps'ye iniyor, 2K yayın ~15 sn toparlanamıyordu).
    fn yeni(&mut self, cur: f64, o: &Olcum, now: Instant) -> f64 {
        let dogal = self.dogal.filter(|d| now - d.1 < Duration::from_secs(60)).map_or(0.0, |d| d.0);
        let loss = if o.loss <= dogal * 1.6 { 0.0 } else { o.loss };
        let agir = o.qd > 150.0 || loss > 0.15;
        let orta = (o.qd > KUYRUK && o.suregen) || loss > 0.06;
        if (agir && o.dus_ms > 400 || orta && o.dus_ms > 600) && !(o.qd > KUYRUK && o.azaliyor) {
            if o.qd < 40.0 {
                // Kuyruk yok, yalnızca kayıp: sığ tamponlu hat da olabilir, kablosuz ağın kendi kaybı da.
                // Üç kez düşürmek kaybı azaltmadıysa neden hız değildir: eski hıza dön.
                match &mut self.kayip_bas {
                    None => self.kayip_bas = Some((cur, loss, 1)),
                    Some((bas, l, n)) if *n >= 3 => {
                        if loss > *l * 0.6 {
                            let bas = *bas;
                            self.dogal = Some((loss, now));
                            self.kayip_bas = None;
                            return bas;
                        }
                        self.kayip_bas = Some((cur, loss, 1));
                    }
                    Some((_, _, n)) => *n += 1,
                }
            } else {
                self.kayip_bas = None;
            }
            self.dusus += 1;
            if o.qd >= 40.0 && (self.dusus > 1 || self.geri.is_some_and(|t| now - t < Duration::from_secs(3))) {
                self.dar = Some(now);
            }
            self.iyi = if o.dus_ms > 3000 { cur } else { self.iyi.max(cur) };
            // Ulaşan hız ancak hattı doldururken hattın kapasitesini gösterir.
            let dolu = o.ulasan.is_finite() && o.uretilen > cur * 0.6;
            let k = if agir { 0.85 } else { 0.92 };
            return if dolu && o.qd > KUYRUK { (o.ulasan * k).min(cur * k) } else { cur * k.min(0.88) }.max(cur * 0.6);
        }
        if dogal > 0.0 && o.loss > dogal * 0.5 && loss == 0.0 && o.qd < 40.0 {
            self.dogal = Some((dogal, now)); // sürüyor
        }
        if o.qd < 40.0 && loss >= 0.03 && o.dus_ms > 3000 && o.art_ms > 3000 {
            // Orta düzey kayıp, kuyruk yok, hız saniyelerdir sabit: hattın kendi kaybı; yoklayarak artır.
            self.dogal = Some((loss, now));
        }
        if o.qd < 45.0 && loss < 0.03 && o.art_ms > 400 {
            if self.kayip_bas.is_some() && o.dus_ms > 3000 {
                self.kayip_bas = None;
            }
            if cur < self.iyi * 0.95 && o.qd < 30.0 && o.dus_ms < 3000 && !self.dar_hat(now) {
                // Düşürür düşürmez geçti: tek bir takılmaydı. Hat gerçekten darsa hemen yeniden tıkanır ve öğrenilir.
                self.geri = Some(now);
                self.dusus = 0;
                return self.iyi * 0.95;
            }
            if cur < self.iyi * 0.9 && o.dus_ms > 800 {
                return (cur * 1.3).min(self.iyi * 0.9);
            }
            if o.dus_ms > 1500 && o.uretilen > cur * 0.5 {
                self.dusus = 0;
                let dolmak_uzere = self.dar_hat(now) && cur > self.iyi * 0.85;
                let hizli = if self.iyi == 0.0 { o.ilk_artis } else { 1.10 };
                return cur * if dolmak_uzere { if o.qd < 20.0 { 1.02 } else { 1.0 } } else if o.qd < 20.0 { hizli } else { 1.04 };
            }
        }
        cur
    }
}

/// Yayıncının kendi yayınını izlemesi: kodlanan kareler ağa uğramadan buraya gelir.
struct Onizleme {
    sink: FrameSink,
}

pub(crate) struct OutInner {
    net: Net,
    kanal: &'static Kanal,
    pub(crate) st: Mutex<OutState>,
    /// (kilit sırası: önce `st`, sonra bu)
    onizleme: Mutex<Option<Onizleme>>,
    onizleniyor: AtomicBool,
    key_wanted: AtomicBool,
    target_kbps: AtomicU32,
    watcher_count: AtomicUsize,
    /// İzleyicilerden görüntü isteyenler
    goren: AtomicUsize,
    running: AtomicBool,
    /// Gönderme kuyruğuna paket girdi (ya da yayın bitiyor): kuyruk boşken bekleyen gönderme döngüsünü uyandırır.
    uyandir: Condvar,
    pub(crate) sent_bytes: AtomicUsize,
    start: Instant,
}

/// Yayıncı tarafı taşıma.
pub struct StreamOut {
    pub(crate) inner: Arc<OutInner>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl StreamOut {
    /// Ekran paylaşımı. `info.kbps` en yüksek bit hızıdır.
    pub fn start(net: Net, info: StreamInfo) -> StreamOut {
        StreamOut::kanalda(&EKRAN, net, info)
    }

    pub fn kanalda(kanal: &'static Kanal, net: Net, info: StreamInfo) -> StreamOut {
        let now = Instant::now();
        let inner = Arc::new(OutInner {
            net,
            kanal,
            target_kbps: AtomicU32::new(info.kbps.min(kanal.bas_kbps).max(kanal.en_az_kbps)),
            st: Mutex::new(OutState {
                max_kbps: info.kbps,
                info,
                watchers: HashMap::new(),
                queue: VecDeque::new(),
                urgent: VecDeque::new(),
                queued_bytes: 0,
                history: VecDeque::new(),
                next_frame: 0,
                last_key_req: now - Duration::from_secs(10),
                last_rate_change: now,
                last_inc: now,
                hiz: Hiz::default(),
                ses_tavan: f64::INFINITY,
                ses_kisma: now,
                bicim: Bicim::H264,
                yeniden: HashMap::new(),
                produced: 0,
                ag_hizi: None,
                duyur: false,
                onizleme_istek: Istek::HEPSI,
            }),
            onizleme: Mutex::new(None),
            onizleniyor: AtomicBool::new(false),
            key_wanted: AtomicBool::new(true),
            watcher_count: AtomicUsize::new(0),
            goren: AtomicUsize::new(0),
            running: AtomicBool::new(true),
            uyandir: Condvar::new(),
            sent_bytes: AtomicUsize::new(0),
            start: now,
        });
        let i = inner.clone();
        let t = thread::Builder::new()
            .name("mokoko-yayin-gonder".into())
            .spawn(move || {
                let _oncelik = crate::oncelik::yayin();
                i.run()
            })
            .unwrap();
        StreamOut { inner, thread: Mutex::new(Some(t)) }
    }

    pub fn info(&self) -> StreamInfo {
        self.inner.st.lock().unwrap().info.clone()
    }

    /// Kodlayıcı ilk fırsatta anahtar kare üretmeli mi? (okununca sıfırlanır)
    pub fn take_key_request(&self) -> bool {
        self.inner.key_wanted.swap(false, Ordering::AcqRel)
    }

    /// Ağ durumuna göre kodlayıcının hedef bit hızı.
    pub fn target_kbps(&self) -> u32 {
        self.inner.target_kbps.load(Ordering::Relaxed)
    }

    /// Gönderilmeyi bekleyen verinin hedef hızla gönderim süresi (ms). `ENCODE_HOLD_MS`'yi aşarsa
    /// yeni kare kodlanmamalı.
    pub fn queue_ms(&self) -> f64 {
        let q = self.inner.st.lock().unwrap().queued_bytes;
        self.inner.queue_ms(q)
    }

    pub fn watchers(&self) -> usize {
        self.inner.watcher_count.load(Ordering::Relaxed)
    }

    /// Kareler birine (penceresi görünen izleyici ya da kendi önizlememiz) gidiyor mu? Gitmiyorsa ekran yakalanmaz.
    pub fn izleniyor(&self) -> bool {
        self.inner.goren.load(Ordering::Relaxed) > 0 || self.inner.onizleniyor.load(Ordering::Relaxed)
    }

    /// Yayıncının kendi yayınını görmesi: kodlanan her kare `sink`'e de verilir (None: kapat).
    pub fn onizle(&self, sink: Option<FrameSink>) {
        let i = &self.inner;
        let var = sink.is_some();
        *i.onizleme.lock().unwrap() = sink.map(|sink| Onizleme { sink });
        i.onizleniyor.store(var, Ordering::Relaxed);
        if var {
            i.key_wanted.store(true, Ordering::Release);
        }
    }

    /// Önizleme penceresi gizlendi ya da yeniden göründü: gizliyken kare almaz.
    pub fn onizleme_gizle(&self, gizli: bool) {
        let i = &self.inner;
        i.onizleniyor.store(!gizli && i.onizleme.lock().unwrap().is_some(), Ordering::Relaxed);
        if !gizli {
            i.key_wanted.store(true, Ordering::Release);
        }
    }

    /// Önizleme takıldı: anahtar kare üret (izleyicilerin isteğiyle aynı sınırla).
    pub fn anahtar_iste(&self) {
        self.inner.anahtar_iste(&mut self.inner.st.lock().unwrap(), Instant::now());
    }

    /// Yayının biçimini (HEVC, AV1) çözemediğini bildiren izleyici sayısı (bunlar görüntüyü göremez).
    pub fn cozemeyen(&self) -> usize {
        let st = self.inner.st.lock().unwrap();
        let gerek = st.bicim.gerek();
        if gerek == 0 {
            return 0;
        }
        st.watchers.values().filter(|w| w.cozer & gerek != gerek).count()
    }

    /// Kodlayıcının şu an ürettiği biçim.
    pub fn set_bicim(&self, b: Bicim) {
        self.inner.st.lock().unwrap().bicim = b;
    }

    /// Şu an izleyenlerin kimlikleri.
    pub fn watcher_ids(&self) -> Vec<u64> {
        self.inner.st.lock().unwrap().watchers.keys().copied().collect()
    }

    /// Kamera: görüntüyü görenlerin istediği en büyük ölçü; kimse görmüyorsa kendi önizlememizinki
    pub fn istenen(&self) -> Olcu {
        let st = self.inner.st.lock().unwrap();
        let goren = st.watchers.values().filter(|w| w.goruyor()).map(|w| w.istek);
        Istek::birlestir(goren).unwrap_or(st.onizleme_istek.olcu)
    }

    /// Kendi önizlememizin kutusu değişti.
    pub fn onizleme_iste(&self, i: Istek) {
        self.inner.st.lock().unwrap().onizleme_istek = i;
    }

    /// En yüksek hız değişti (kamerada izleyici sayısına göre). Hedef üstündeyse hemen iner.
    pub fn set_en_cok(&self, kbps: u32) {
        let i = &self.inner;
        let mut st = i.st.lock().unwrap();
        st.max_kbps = kbps;
        i.target_kbps.fetch_min(kbps.max(i.kanal.en_az_kbps), Ordering::Relaxed);
        if let Some(k) = &mut st.ag_hizi {
            *k = (*k).min(kbps);
        }
    }

    /// Yayında bilgisayar sesi var mı (duyuruda gösterilir).
    pub fn set_audio(&self, on: bool) {
        self.inner.st.lock().unwrap().info.audio = on;
    }

    /// Çözünürlük ya da kare hızı değişti. İlk kez belli olduysa (yayın yeni başladı) beklemeden duyurulur.
    pub fn set_format(&self, width: u16, height: u16, fps: u8) {
        let mut st = self.inner.st.lock().unwrap();
        st.duyur |= st.info.width == 0;
        st.info.width = width;
        st.info.height = height;
        st.info.fps = fps;
        self.inner.uyandir.notify_one();
    }

    /// Kodlanmış kareyi gönderir (izleyici yoksa atar).
    pub fn push(&self, f: EncodedFrame) {
        let i = &self.inner;
        if i.onizleniyor.load(Ordering::Relaxed) {
            if let Some(o) = i.onizleme.lock().unwrap().as_mut() {
                (o.sink)(f.clone());
            }
        }
        let mut st = i.st.lock().unwrap();
        let frame = st.next_frame;
        st.next_frame = st.next_frame.wrapping_add(1);
        st.produced += f.data.len();
        if !st.watchers.values().any(Watcher::goruyor) {
            return;
        }
        let count = f.data.len().div_ceil(FRAG).max(1);
        if count > u16::MAX as usize {
            return;
        }
        // Bu kare gelmeden önce kuyruk saniyelerce birikmişse (ağ kaldıramıyor ve hız henüz düşmedi):
        // bekletmek yalnızca gecikme demek; kuyruğu boşalt, bit hızını düşür, anahtar kare iste.
        // Tek bir büyük kare (anahtar kare) bunu tetiklemez: yoksa düşük hızda her anahtar kare kuyruğu
        // taşırıp yeni anahtar kare isterdi ve yayın hiç ilerlemezdi (oyun yayınındaki 0 FPS donması).
        if i.queue_ms(st.queued_bytes) > FLUSH_MS {
            st.queue.clear();
            st.queued_bytes = 0;
            let k = (i.target_kbps.load(Ordering::Relaxed) / 2).max(i.kanal.en_az_kbps);
            i.target_kbps.store(k, Ordering::Relaxed);
            st.last_rate_change = Instant::now();
            i.key_wanted.store(true, Ordering::Release);
            if !f.key {
                return; // zincir zaten kırıldı; anahtar kareyi bekle
            }
        }
        let id = st.info.id;
        let mut pkts = Vec::with_capacity(count);
        for k in 0..count {
            let part = &f.data[k * FRAG..((k + 1) * FRAG).min(f.data.len())];
            let mut p = Vec::with_capacity(VHDR + part.len());
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(&frame.to_be_bytes());
            p.extend_from_slice(&(k as u16).to_be_bytes());
            p.extend_from_slice(&(count as u16).to_be_bytes());
            p.push(f.key as u8);
            p.extend_from_slice(&f.ts_ms.to_be_bytes());
            p.extend_from_slice(&[0; 4]); // gönderim anı: gönderirken yazılır
            p.extend_from_slice(part);
            let p = Arc::new(p);
            st.queued_bytes += p.len();
            st.queue.push_back(Pkt::All(p.clone()));
            pkts.push(p);
        }
        i.uyandir.notify_one();
        st.history.push_back((frame, f.ts_ms, pkts));
        while st.history.front().is_some_and(|h| f.ts_ms.saturating_sub(h.1) > SAKLA_MS) {
            st.history.pop_front();
        }
        if st.yeniden.len() > 4000 {
            st.yeniden.retain(|_, t| t.elapsed() < Duration::from_secs(3));
        }
    }

    /// Yayını bitirir: herkese "bitti" duyurur.
    pub fn stop(&self) {
        let i = &self.inner;
        if !i.running.swap(false, Ordering::Relaxed) {
            return;
        }
        {
            // Kuyruk boşken bekleyen gönderme döngüsü hemen çıksın (kilitle: bekleme başlamadan bildirim kaybolmasın)
            let _st = i.st.lock().unwrap();
            i.uyandir.notify_all();
        }
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
        let mut info = i.st.lock().unwrap().info.clone();
        info.ended = true;
        let all: Vec<u64> = i.net.peers().iter().map(|p| p.id).collect();
        for _ in 0..3 {
            i.net.send_many(&all, i.kanal.bilgi, &info.encode());
        }
    }

    pub(crate) fn on_watch(&self, from: u64, b: &[u8]) {
        self.inner.on_watch(from, b)
    }
    pub(crate) fn on_nack(&self, from: u64, b: &[u8]) {
        self.inner.on_nack(from, b)
    }
    pub(crate) fn on_feedback(&self, from: u64, b: &[u8]) {
        self.inner.on_feedback(from, b)
    }
}

impl Drop for StreamOut {
    fn drop(&mut self) {
        self.stop();
    }
}

impl OutInner {
    /// `bytes` verinin izleyici başına gönderim hızıyla (hedefin 1,25 katı) kaç ms'de gideceği.
    fn queue_ms(&self, bytes: usize) -> f64 {
        bytes as f64 * 8.0 / (self.target_kbps.load(Ordering::Relaxed) as f64 * 1.25).max(1.0)
    }

    fn anahtar_iste(&self, st: &mut OutState, now: Instant) {
        if now - st.last_key_req > Duration::from_millis(300) {
            st.last_key_req = now;
            self.key_wanted.store(true, Ordering::Release);
        }
    }

    fn on_watch(&self, from: u64, b: &[u8]) {
        if b.len() < 5 {
            return;
        }
        let mut st = self.st.lock().unwrap();
        if be32(b) != st.info.id {
            return;
        }
        let now = Instant::now();
        let cozer = b.get(5).copied().unwrap_or(0);
        let istek = b.get(6..).and_then(Istek::oku).unwrap_or(Istek { olcu: Olcu::ORTA, yetmiyor: false });
        if b[4] == 0 {
            st.watchers.remove(&from);
        } else if let Some(w) = st.watchers.get_mut(&from) {
            w.last = now;
            let gizliydi = !w.goruyor();
            (w.cozer, w.istek) = (cozer, istek);
            if gizliydi && w.goruyor() {
                self.key_wanted.store(true, Ordering::Release);
            }
        } else {
            st.watchers.insert(from, Watcher { last: now, loss: 0.0, fb_at: now - Duration::from_secs(10), cozer, qdelay: 0.0, once: 0.0, recv_kbps: 0.0, istek });
            self.key_wanted.store(true, Ordering::Release); // yeni izleyici anahtar kareyle başlasın
            if let Some(k) = st.ag_hizi.take() {
                self.target_kbps.store(k, Ordering::Relaxed);
            }
        }
        self.say(&st);
    }

    fn say(&self, st: &OutState) {
        self.watcher_count.store(st.watchers.len(), Ordering::Relaxed);
        self.goren.store(st.watchers.values().filter(|w| w.goruyor()).count(), Ordering::Relaxed);
    }

    fn on_nack(&self, from: u64, b: &[u8]) {
        if b.len() < 5 {
            return;
        }
        // Aynı parça bu süre içinde yeniden istenirse (ör. iki istek üst üste geldi) ilki zaten yoldadır.
        let yolda = Duration::from_millis(self.net.rtt_ms(from).unwrap_or(40) as u64 * 7 / 10 + 10);
        let now = Instant::now();
        let mut st = self.st.lock().unwrap();
        if be32(b) != st.info.id || !st.watchers.contains_key(&from) {
            return;
        }
        let n = b[4] as usize;
        let mut p = 5;
        let mut out = Vec::new();
        for _ in 0..n {
            if b.len() < p + 5 {
                break;
            }
            let frame = be32(&b[p..]);
            let k = b[p + 4] as usize;
            p += 5;
            if b.len() < p + k * 2 {
                break;
            }
            let Some((_, _, pkts)) = st.history.iter().find(|h| h.0 == frame) else {
                p += k * 2;
                continue;
            };
            if k == 0 {
                out.extend(pkts.iter().cloned().enumerate().map(|(i, x)| (frame, i as u16, x)));
            } else {
                for j in 0..k {
                    let idx = u16::from_be_bytes([b[p + j * 2], b[p + j * 2 + 1]]) as usize;
                    if let Some(x) = pkts.get(idx) {
                        out.push((frame, idx as u16, x.clone()));
                    }
                }
            }
            p += k * 2;
        }
        for (kare, parca, x) in out {
            let k = (from, kare, parca);
            if st.yeniden.get(&k).is_some_and(|t| now - *t < yolda) {
                continue;
            }
            st.yeniden.insert(k, now);
            st.queued_bytes += x.len();
            st.urgent.push_back(Pkt::To(from, x));
        }
        if !st.urgent.is_empty() {
            self.uyandir.notify_one();
        }
    }

    fn on_feedback(&self, from: u64, b: &[u8]) {
        if b.len() < 17 {
            return;
        }
        let now = Instant::now();
        let mut st = self.st.lock().unwrap();
        if be32(b) != st.info.id {
            return;
        }
        let (got, lost) = (be32(&b[4..]) as f64, be32(&b[8..]) as f64);
        if let Some(w) = st.watchers.get_mut(&from) {
            w.last = now;
            w.fb_at = now;
            if got + lost > 0.0 {
                w.loss = lost / (got + lost);
            }
            if b.len() >= 21 {
                // Anahtar kare isteğiyle gelen ara bildirim aynı aralığı bir daha anlatır.
                if b[16] == 0 {
                    w.once = w.qdelay;
                }
                w.qdelay = u16::from_be_bytes([b[17], b[18]]) as f64;
                let ms = u16::from_be_bytes([b[19], b[20]]).max(1) as f64;
                w.recv_kbps = be32(&b[12..]) as f64 * 8.0 / ms;
            }
        }
        if b[16] != 0 {
            self.anahtar_iste(&mut st, now);
        }
    }

    /// Hız ayarı (pacing), izleyici bakımı, bit hızı denetimi, duyuru.
    fn run(self: Arc<Self>) {
        let mut tokens: f64 = 0.0;
        let mut last = Instant::now();
        let mut last_info = last - Duration::from_secs(5);
        let mut last_ctl = last;
        while self.running.load(Ordering::Relaxed) && self.net.is_running() {
            let now = Instant::now();
            let dt = (now - last).as_secs_f64();
            last = now;
            if now - last_info >= INFO_EVERY || std::mem::take(&mut self.st.lock().unwrap().duyur) {
                last_info = now;
                let info = {
                    let mut st = self.st.lock().unwrap();
                    st.info.kbps = self.target_kbps.load(Ordering::Relaxed);
                    st.info.encode()
                };
                let all: Vec<u64> = self.net.peers().iter().map(|p| p.id).collect();
                self.net.send_many(&all, self.kanal.bilgi, &info);
            }
            let mut batch: Vec<Pkt> = Vec::new();
            let watchers: Vec<u64>;
            {
                let mut st = self.st.lock().unwrap();
                st.watchers.retain(|_, w| now - w.last < WATCH_TIMEOUT);
                self.say(&st);
                // Görüntü yalnızca doğrudan bağlı izleyicilere gider: başka bir üye üzerinden aktarılırsa
                // onun yükleme hattını doldurur ve onun sesini bozar.
                watchers = st.watchers.iter().filter(|(id, w)| w.goruyor() && self.net.is_direct(**id)).map(|(id, _)| *id).collect();

                // Bit hızı: izleyicilerin en kötüsünün kuyruk gecikmesine ve kaybına göre (çeyrek saniyede bir).
                if now - last_ctl >= FEEDBACK_EVERY {
                    let span = (now - last_ctl).as_secs_f64();
                    last_ctl = now;
                    let produced_kbps = st.produced as f64 * 8.0 / span / 1000.0;
                    st.produced = 0;
                    let tavan = (st.max_kbps as f64 * st.bicim.oran()) as u32;
                    if st.watchers.values().any(Watcher::goruyor) || !self.onizleniyor.load(Ordering::Relaxed) {
                        if let Some(k) = st.ag_hizi.take() {
                            self.target_kbps.store(k, Ordering::Relaxed);
                        }
                    } else {
                        let k = self.target_kbps.swap(tavan.max(self.kanal.en_az_kbps), Ordering::Relaxed);
                        st.ag_hizi.get_or_insert(k);
                    }
                    let fresh: Vec<&Watcher> = st.watchers.values().filter(|w| w.goruyor() && now - w.fb_at < Duration::from_millis(1500)).collect();
                    if !fresh.is_empty() {
                        // Yalnızca yoldaki kuyruk: kodlayıcının hedeften fazla üretmesi ağ tıkanması değildir
                        // (onu kodlamadan önce bekletme çözer). Sayılırsa hız en alta iner ve orada kalırdı.
                        let qd = fresh.iter().map(|w| w.qdelay).fold(0.0, f64::max);
                        let loss = fresh.iter().map(|w| w.loss).fold(0.0, f64::max);
                        let rr = fresh.iter().map(|w| w.recv_kbps).filter(|r| *r > 50.0).fold(f64::INFINITY, f64::min);
                        let cur = self.target_kbps.load(Ordering::Relaxed) as f64;
                        let o = Olcum {
                            qd,
                            azaliyor: fresh.iter().filter(|w| w.qdelay > KUYRUK).all(|w| w.qdelay < w.once * 0.9),
                            suregen: fresh.iter().any(|w| w.qdelay > KUYRUK && w.once > KUYRUK),
                            loss,
                            ulasan: rr,
                            uretilen: produced_kbps,
                            dus_ms: (now - st.last_rate_change).as_millis(),
                            art_ms: (now - st.last_inc).as_millis(),
                            ilk_artis: self.kanal.ilk_artis,
                        };
                        let next = st.hiz.yeni(cur, &o, now);
                        if next < cur {
                            st.last_rate_change = now;
                        } else if next > cur {
                            st.last_inc = now;
                        }
                        // Önce ses: hat darken sesimiz birine bozuk gidiyorsa yayın yarı hıza kadar yer açar.
                        let t = tavan as f64;
                        if st.hiz.dar_hat(now) && self.net.sesim_bozuk() {
                            if now - st.ses_kisma > Duration::from_secs(2) {
                                st.ses_kisma = now;
                                st.ses_tavan = (st.ses_tavan.min(cur) * 0.85).max(t * 0.5);
                            }
                        } else if now - st.ses_kisma > Duration::from_secs(10) {
                            st.ses_tavan = (st.ses_tavan * 1.02).min(t);
                        }
                        let alt = self.kanal.en_az_kbps;
                        let next = (next.min(st.ses_tavan) as u32).clamp(alt, tavan.max(alt));
                        if next != cur as u32 {
                            self.target_kbps.store(next, Ordering::Relaxed);
                        }
                    }
                }

                // Gönderim hızı: hedefin 1,25 katı (anahtar kareler çabuk gitsin), en fazla 5 ms'lik
                // birikme: modemin kuyruğuna ani yığın gitmesin.
                let rate = self.target_kbps.load(Ordering::Relaxed) as f64 * 1000.0 / 8.0 * 1.25 * watchers.len().max(1) as f64;
                tokens = (tokens + rate * dt).min(rate * 0.005 + 12_000.0);
                while tokens > 0.0 {
                    let p = if let Some(p) = st.urgent.pop_front() { p } else if let Some(p) = st.queue.pop_front() { p } else { break };
                    let len = match &p {
                        Pkt::All(x) => x.len() * watchers.len().max(1),
                        Pkt::To(_, x) => x.len(),
                    };
                    st.queued_bytes = st.queued_bytes.saturating_sub(match &p {
                        Pkt::All(x) | Pkt::To(_, x) => x.len(),
                    });
                    tokens -= len as f64;
                    batch.push(p);
                }
                if st.queue.is_empty() && st.urgent.is_empty() {
                    tokens = tokens.min(rate * 0.005 + 12_000.0);
                }
            }
            let stamp = (self.start.elapsed().as_millis() as u32).to_be_bytes();
            for p in batch {
                let n = match &p {
                    Pkt::All(x) => {
                        let mut v = x.as_ref().clone();
                        v[STAMP_AT..STAMP_AT + 4].copy_from_slice(&stamp);
                        self.net.send_many_direct(&watchers, self.kanal.goruntu, &v) * x.len()
                    }
                    Pkt::To(to, x) => {
                        let mut v = x.as_ref().clone();
                        v[STAMP_AT..STAMP_AT + 4].copy_from_slice(&stamp);
                        self.net.send_many_direct(&[*to], self.kanal.goruntu, &v) * x.len()
                    }
                };
                self.sent_bytes.fetch_add(n, Ordering::Relaxed);
            }
            // Kuyrukta paket varken kısa adımlarla gönderilir (hız sınırı: kare ağa yayılarak gider). Kuyruk boşken yeni
            // kare, yeniden gönderme isteği ya da sıradaki denetim beklenir: durağan ekranda ve izleyen yokken boşuna uyanılmaz.
            let st = self.st.lock().unwrap();
            if !self.running.load(Ordering::Relaxed) {
                break;
            }
            if st.duyur {
                continue;
            }
            if st.queue.is_empty() && st.urgent.is_empty() {
                let is = (last_ctl + FEEDBACK_EVERY).min(last_info + INFO_EVERY);
                let _ = self.uyandir.wait_timeout(st, is.saturating_duration_since(Instant::now()));
            } else {
                drop(st);
                thread::sleep(if watchers.is_empty() { Duration::from_millis(20) } else { ADIM });
            }
        }
    }
}

// ───────────────────────────── İzleyici ─────────────────────────────

struct Asm {
    count: u16,
    got: u16,
    /// Gelen parçaların sıraca sonuncusu
    son: u16,
    parts: Vec<Option<Vec<u8>>>,
    key: bool,
    ts: u32,
    first: Instant,
    /// Son parçanın geldiği an (büyük kareler hız sınırıyla onlarca ms'de gelir)
    last_rx: Instant,
    nacks: u8,
    last_nack: Option<Instant>,
}

impl Asm {
    fn complete(&self) -> bool {
        self.got == self.count
    }
}

struct InState {
    stream: Option<u32>,
    frames: BTreeMap<u32, Asm>,
    /// Eksiksiz gelmemiş, hiç parçası görülmemiş kareler için: ilk fark edildiği an ve istek sayısı
    ghosts: HashMap<u32, (Instant, u8, Option<Instant>)>,
    next: Option<u32>,
    need_key: bool,
    last_key_req: Instant,
    got: u32,
    lost: u32,
    bytes: u32,
    delivered: u64,
    dropped: u64,
    /// Tek yön gecikmenin (yerel saat − gönderenin saati) en küçüğü: şimdiki ve önceki 10 sn'lik pencere
    owd_min: [i64; 2],
    owd_rot: Instant,
    /// Bildirim aralığındaki kuyruk gecikmesi örnekleri
    qd_sum: f64,
    qd_n: u32,
    fb_last: Instant,
    /// Son görüntü paketinin geldiği an
    son_paket: Instant,
}

impl InState {
    /// Kayıp olabilir: bir parça, kendinden önceki bir parça (ya da kare) gelmeden geldi
    fn bosluk(&self) -> bool {
        let Some((&son, a)) = self.frames.iter().next_back() else { return false };
        self.next.or_else(|| self.frames.keys().next().copied()) != Some(son) || a.got <= a.son
    }
}

pub type FrameSink = Box<dyn FnMut(EncodedFrame) + Send>;

pub(crate) struct InInner {
    net: Net,
    kanal: &'static Kanal,
    from: u64,
    st: Mutex<InState>,
    sink: Mutex<FrameSink>,
    running: AtomicBool,
    start: Instant,
    /// Bu izleyicinin çözebildiği biçimler (`COZER_…`)
    cozer: AtomicU8,
    /// İzleme penceresi görünmüyor: görüntü alınmaz
    gizli: AtomicBool,
    /// Kamera: istediğimiz görüntü
    istek: Mutex<Istek>,
    /// Denetim döngüsünü (`run`) uyandırır: uzun aradan sonra ya da arada boşluk bırakarak paket geldi, pencere göründü,
    /// izleme bitti
    uyan: Condvar,
}

/// İzleyici tarafı taşıma: bir kişinin yayınını alır, kareleri sırayla `sink`'e verir.
pub struct StreamIn {
    pub(crate) inner: Arc<InInner>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// İzleyici istatistikleri.
#[derive(Clone, Debug, Default)]
pub struct InStats {
    pub delivered: u64,
    pub dropped: u64,
}

impl StreamIn {
    pub fn start(kanal: &'static Kanal, net: Net, from: u64, cozer: Cozebilen, sink: FrameSink) -> StreamIn {
        let inner = Arc::new(InInner {
            net,
            kanal,
            from,
            st: Mutex::new(InState {
                stream: None,
                frames: BTreeMap::new(),
                ghosts: HashMap::new(),
                next: None,
                need_key: true,
                last_key_req: Instant::now() - Duration::from_secs(10),
                got: 0,
                lost: 0,
                bytes: 0,
                delivered: 0,
                dropped: 0,
                owd_min: [i64::MAX; 2],
                owd_rot: Instant::now(),
                qd_sum: 0.0,
                qd_n: 0,
                fb_last: Instant::now(),
                son_paket: Instant::now(),
            }),
            sink: Mutex::new(sink),
            running: AtomicBool::new(true),
            start: Instant::now(),
            cozer: AtomicU8::new(cozer.bayrak()),
            gizli: AtomicBool::new(false),
            istek: Mutex::new(Istek::HEPSI),
            uyan: Condvar::new(),
        });
        let i = inner.clone();
        let t = thread::Builder::new()
            .name("mokoko-yayin-al".into())
            .spawn(move || {
                let _oncelik = crate::oncelik::yayin();
                i.run()
            })
            .unwrap();
        StreamIn { inner, thread: Mutex::new(Some(t)) }
    }

    pub fn stats(&self) -> InStats {
        let st = self.inner.st.lock().unwrap();
        InStats { delivered: st.delivered, dropped: st.dropped }
    }

    /// Çözücü takıldı (ya da izleyici kareleri kaçırdı): sonraki anahtar kareye kadar teslimi durdur
    /// ve yayıncıdan hemen anahtar kare iste.
    pub fn request_key(&self) {
        {
            let mut st = self.inner.st.lock().unwrap();
            st.need_key = true;
            st.last_key_req = Instant::now();
        }
        self.inner.feedback(true);
    }

    /// Çözülebilen biçimler değişti (bir biçim çözülemedi ya da yeniden denenebilir). 1.11.1 ve öncesinin yayıncıları
    /// HEVC çözülemeyince H.264'e döner; yenileri çözemeyenleri yalnızca sayar.
    pub fn set_cozer(&self, c: Cozebilen) {
        self.inner.cozer.store(c.bayrak(), Ordering::Relaxed);
        self.inner.izle();
    }

    /// İzleme penceresi gizlendi ya da yeniden göründü: gizliyken yayıncı görüntü göndermez (kimsenin görmediği görüntü
    /// iki tarafta da işlemciyi, ekran kartını ve hattı doldururdu), yayının sesi sürer.
    pub fn set_gizli(&self, gizli: bool) {
        let i = &self.inner;
        if i.gizli.swap(gizli, Ordering::Relaxed) == gizli {
            return;
        }
        {
            let mut st = i.st.lock().unwrap();
            if let Some(id) = st.stream {
                InInner::reset(&mut st, id);
            }
        }
        i.uyan.notify_all();
        i.izle();
        if !gizli {
            self.request_key();
        }
    }

    /// Kamera: görüntünün gösterildiği kutunun boyu ya da cihazın yetişebildiği değişti.
    pub fn iste(&self, istek: Istek) {
        if std::mem::replace(&mut *self.inner.istek.lock().unwrap(), istek) != istek {
            self.inner.izle();
        }
    }

    pub fn stop(&self) {
        let i = &self.inner;
        if !i.running.swap(false, Ordering::Relaxed) {
            return;
        }
        drop(i.st.lock().unwrap()); // döngü denetimle beklemenin arasındaysa uyandırma kaçmasın
        i.uyan.notify_all();
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
        if let Some(s) = i.st.lock().unwrap().stream {
            let mut b = s.to_be_bytes().to_vec();
            b.push(0);
            i.net.send(i.from, i.kanal.izle, &b);
        }
    }

    pub(crate) fn on_video(&self, b: &[u8]) {
        self.inner.on_video(b)
    }
    pub(crate) fn set_stream(&self, id: u32) {
        let mut st = self.inner.st.lock().unwrap();
        if st.stream != Some(id) {
            InInner::reset(&mut st, id);
        }
    }
}

impl Drop for StreamIn {
    fn drop(&mut self) {
        self.stop();
    }
}

impl InInner {
    fn reset(st: &mut InState, id: u32) {
        st.stream = Some(id);
        st.frames.clear();
        st.ghosts.clear();
        st.next = None;
        st.need_key = true;
        st.owd_min = [i64::MAX; 2];
    }

    fn on_video(&self, b: &[u8]) {
        if b.len() < VHDR || self.gizli.load(Ordering::Relaxed) {
            return;
        }
        let id = be32(b);
        let frame = be32(&b[4..]);
        let idx = u16::from_be_bytes([b[8], b[9]]);
        let count = u16::from_be_bytes([b[10], b[11]]);
        let key = b[12] & 1 != 0;
        let ts = be32(&b[13..]);
        if count == 0 || idx >= count {
            return;
        }
        let mut st = self.st.lock().unwrap();
        match st.stream {
            Some(s) if s == id => {}
            Some(_) | None => InInner::reset(&mut st, id),
        }
        if st.son_paket.elapsed() >= DURGUN {
            self.uyan.notify_all();
        }
        st.son_paket = Instant::now();
        if let Some(n) = st.next {
            if frame.wrapping_sub(n) > u32::MAX / 2 {
                return; // eski kare
            }
        }
        st.ghosts.remove(&frame);
        // Kuyruk gecikmesi: bu paketin tek yön gecikmesi, son ~10-20 sn'nin en kısasından ne kadar uzun?
        // (İki bilgisayarın saat farkı çıkarmada kaybolur.)
        let owd = self.start.elapsed().as_millis() as i64 - be32(&b[STAMP_AT..]) as i64;
        if st.owd_rot.elapsed() > Duration::from_secs(10) {
            st.owd_rot = Instant::now();
            st.owd_min = [i64::MAX, st.owd_min[0]];
        }
        st.owd_min[0] = st.owd_min[0].min(owd);
        let base = st.owd_min[0].min(st.owd_min[1]);
        st.qd_sum += (owd - base).max(0) as f64;
        st.qd_n += 1;
        let a = st.frames.entry(frame).or_insert_with(|| Asm {
            count,
            got: 0,
            son: 0,
            parts: vec![None; count as usize],
            key,
            ts,
            first: Instant::now(),
            last_rx: Instant::now(),
            nacks: 0,
            last_nack: None,
        });
        if a.count != count || a.parts[idx as usize].is_some() {
            return;
        }
        a.parts[idx as usize] = Some(b[VHDR..].to_vec());
        a.got += 1;
        a.son = a.son.max(idx);
        a.last_rx = Instant::now();
        st.got += 1;
        st.bytes = st.bytes.wrapping_add(b.len() as u32);
        let done = st.frames[&frame].complete();
        if st.bosluk() {
            self.uyan.notify_all();
        }
        drop(st);
        if done {
            self.deliver(false);
        }
    }

    /// Sıradaki eksiksiz kareleri teslim eder; `give_up` ise süresi geçen eksik kareleri atlar.
    fn deliver(&self, give_up: bool) {
        let mut out: Vec<EncodedFrame> = Vec::new();
        let mut want_key = false;
        {
            let mut st = self.st.lock().unwrap();
            let rtt = self.net.rtt_ms(self.from).unwrap_or(100) as u64;
            // Uzun yollarda (Tor ~600 ms) eksik parçayı yeniden istemeye zaman kalsın
            // (Anahtar kare istemek bir gidiş-dönüş + büyük bir kare demek: biraz daha beklemek ondan kısa sürer.)
            let budget = Duration::from_millis((rtt * 3 + 150).clamp(250, 2500));
            loop {
                let Some(next) = st.next else {
                    // İlk anahtar kareyi bekle.
                    let k = st.frames.iter().rev().find(|(_, a)| a.key && a.complete()).map(|(f, _)| *f);
                    match k {
                        Some(f) => {
                            st.next = Some(f);
                            st.need_key = false;
                            continue;
                        }
                        None => {
                            want_key = true;
                            break;
                        }
                    }
                };
                if st.frames.get(&next).is_some_and(|a| a.complete()) {
                    let a = st.frames.remove(&next).unwrap();
                    st.next = Some(next.wrapping_add(1));
                    if st.need_key && !a.key {
                        st.dropped += 1;
                        continue;
                    }
                    st.need_key = false;
                    st.delivered += 1;
                    let data = a.parts.iter().flatten().map(Vec::as_slice).collect::<Vec<_>>().concat();
                    out.push(EncodedFrame { data, key: a.key, ts_ms: a.ts });
                    continue;
                }
                // Sıradaki kare eksik. Sonrasında bir kare var ve beklemek için süre doldu mu?
                let later = st.frames.range(next.wrapping_add(1)..).next().map(|(_, a)| a.first);
                let started = st.frames.get(&next).map(|a| a.first).or(later);
                // Parçaları hâlâ geliyorsa (takılma sonrası birikenler boşalıyor) biraz daha bekle.
                let akiyor = st.frames.get(&next).is_some_and(|a| a.last_rx.elapsed() < Duration::from_millis(40));
                let budget = if akiyor { budget * 2 } else { budget };
                let expired = give_up && started.is_some_and(|t| t.elapsed() > budget) && later.is_some();
                // Anahtar kare beklerken daha yeni eksiksiz anahtar kare geldiyse oraya atla.
                let newer_key = st
                    .frames
                    .range(next.wrapping_add(1)..)
                    .find(|(_, a)| a.key && a.complete())
                    .map(|(f, _)| *f);
                if let (true, Some(k)) = (st.need_key || expired, newer_key) {
                    let skipped: Vec<u32> = st.frames.range(..k).map(|(f, _)| *f).collect();
                    st.dropped += k.wrapping_sub(next) as u64;
                    for f in skipped {
                        st.frames.remove(&f);
                    }
                    st.next = Some(k);
                    st.need_key = false;
                    continue;
                }
                if expired {
                    // Kare kayıp: atla, anahtar kare iste (sonraki kareler buna dayanıyor).
                    st.frames.remove(&next);
                    st.ghosts.remove(&next);
                    st.dropped += 1;
                    st.next = Some(next.wrapping_add(1));
                    st.need_key = true;
                    want_key = true;
                    continue;
                }
                if st.need_key {
                    want_key = true;
                }
                break;
            }
            // Teslim edilmiş eski karelerin artıkları
            if let Some(n) = st.next {
                let old: Vec<u32> = st.frames.keys().copied().filter(|f| n.wrapping_sub(*f) < u32::MAX / 2 && *f != n && n.wrapping_sub(*f) != 0).collect();
                for f in old {
                    st.frames.remove(&f);
                }
                st.ghosts.retain(|f, _| f.wrapping_sub(n) < u32::MAX / 2);
            }
            if want_key && st.last_key_req.elapsed() > Duration::from_millis((rtt * 2 + 150).clamp(250, 1500)) {
                st.last_key_req = Instant::now();
            } else {
                want_key = false;
            }
        }
        if want_key {
            self.feedback(true);
        }
        if !out.is_empty() {
            let mut sink = self.sink.lock().unwrap();
            for f in out {
                sink(f);
            }
        }
    }

    fn feedback(&self, want_key: bool) {
        let mut st = self.st.lock().unwrap();
        let Some(id) = st.stream else { return };
        let mut b = Vec::with_capacity(21);
        b.extend_from_slice(&id.to_be_bytes());
        b.extend_from_slice(&st.got.to_be_bytes());
        b.extend_from_slice(&st.lost.to_be_bytes());
        b.extend_from_slice(&st.bytes.to_be_bytes());
        b.push(want_key as u8);
        let qd = if st.qd_n > 0 { st.qd_sum / st.qd_n as f64 } else { 0.0 };
        b.extend_from_slice(&(qd.min(60_000.0) as u16).to_be_bytes());
        let span = st.fb_last.elapsed().as_millis().clamp(1, 60_000) as u16;
        b.extend_from_slice(&span.to_be_bytes());
        if !want_key {
            st.got = 0;
            st.lost = 0;
            st.bytes = 0;
            st.qd_sum = 0.0;
            st.qd_n = 0;
            st.fb_last = Instant::now();
        }
        drop(st);
        self.net.send(self.from, self.kanal.bildirim, &b);
    }

    /// "İzliyorum" bildirimi (yayının kimliğini hub, bilgi paketinden öğrenip `set_stream` ile verir).
    fn izle(&self) {
        let s = self.st.lock().unwrap().stream;
        if let Some(s) = s {
            let mut b = s.to_be_bytes().to_vec();
            b.push(1);
            b.push(self.cozer.load(Ordering::Relaxed) | if self.gizli.load(Ordering::Relaxed) { GIZLI } else { 0 });
            if *self.kanal == KAMERA {
                b.extend(self.istek.lock().unwrap().yaz());
            }
            self.net.send(self.from, self.kanal.izle, &b);
        }
    }

    /// Eksik parçaları iste (NACK), izlemeyi canlı tut, bildirim gönder.
    fn run(self: Arc<Self>) {
        let mut last_watch = Instant::now() - Duration::from_secs(5);
        let mut last_fb = Instant::now();
        while self.running.load(Ordering::Relaxed) && self.net.is_running() {
            let now = Instant::now();
            if now - last_watch >= WATCH_EVERY {
                last_watch = now;
                self.izle();
            }
            let gizli = self.gizli.load(Ordering::Relaxed);
            if gizli {
                self.bekle(gizli, last_watch + WATCH_EVERY);
                continue;
            }
            if now - last_fb >= FEEDBACK_EVERY {
                last_fb = now;
                self.feedback(false);
            }
            let nack = {
                let mut st = self.st.lock().unwrap();
                let rtt = self.net.rtt_ms(self.from).unwrap_or(100) as u64;
                let retry = Duration::from_millis(rtt + 30);
                let wait = Duration::from_millis(8);
                let mut entries: Vec<(u32, Vec<u16>)> = Vec::new();
                let mut newly_lost = 0u32;
                if let (Some(next), Some((&hi, _))) = (st.next.or_else(|| st.frames.keys().next().copied()), st.frames.iter().next_back()) {
                    let span = hi.wrapping_sub(next);
                    if span < 600 {
                        for k in 0..=span {
                            let f = next.wrapping_add(k);
                            if let Some(a) = st.frames.get_mut(&f) {
                                if a.complete() || now - a.first < wait || a.nacks >= 4 {
                                    continue;
                                }
                                if a.last_nack.is_some_and(|t| now - t < retry) {
                                    continue;
                                }
                                // Yalnızca bu karenin son gelen parçasından önceki eksikler kesin kayıp;
                                // gerisi yolda olabilir. Bir süredir parça gelmiyorsa hepsini iste.
                                let last_got = a.parts.iter().rposition(|p| p.is_some()).unwrap_or(0);
                                let old = now - a.last_rx > Duration::from_millis(rtt / 2 + 40);
                                let miss: Vec<u16> = a
                                    .parts
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, p)| p.is_none() && (old || *i < last_got))
                                    .map(|(i, _)| i as u16)
                                    .take(200)
                                    .collect();
                                if miss.is_empty() {
                                    continue;
                                }
                                if a.nacks == 0 {
                                    newly_lost += miss.len() as u32;
                                }
                                a.nacks += 1;
                                a.last_nack = Some(now);
                                entries.push((f, miss));
                            } else if f != hi {
                                // Hiç parçası gelmemiş kare: tamamını iste.
                                let g = st.ghosts.entry(f).or_insert((now, 0, None));
                                if now - g.0 < wait || g.1 >= 4 || g.2.is_some_and(|t| now - t < retry) {
                                    continue;
                                }
                                if g.1 == 0 {
                                    newly_lost += 1;
                                }
                                g.1 += 1;
                                g.2 = Some(now);
                                entries.push((f, Vec::new()));
                            }
                            if entries.len() >= 40 {
                                break;
                            }
                        }
                    }
                }
                st.lost += newly_lost;
                st.stream.map(|id| (id, entries))
            };
            if let Some((id, entries)) = nack {
                // Paket ~1100 baytı geçmesin.
                let mut b = Vec::new();
                let mut n = 0u8;
                let flush = |b: &mut Vec<u8>, n: &mut u8| {
                    if *n > 0 {
                        let mut p = id.to_be_bytes().to_vec();
                        p.push(*n);
                        p.extend_from_slice(b);
                        self.net.send(self.from, self.kanal.eksik, &p);
                    }
                    b.clear();
                    *n = 0;
                };
                for (f, miss) in entries {
                    for chunk in if miss.is_empty() { vec![&miss[..]] } else { miss.chunks(150).collect() } {
                        if b.len() + 5 + chunk.len() * 2 > 1050 || n == 255 {
                            flush(&mut b, &mut n);
                        }
                        b.extend_from_slice(&f.to_be_bytes());
                        b.push(chunk.len() as u8);
                        for i in chunk {
                            b.extend_from_slice(&i.to_be_bytes());
                        }
                        n += 1;
                    }
                }
                flush(&mut b, &mut n);
            }
            self.deliver(true);
            self.bekle(gizli, (last_watch + WATCH_EVERY).min(last_fb + FEEDBACK_EVERY));
        }
    }

    /// Sıradaki işe (`is`) dek bekle. Durağan ekranda ve pencere gizliyken kayıp ancak yeni paket gelince anlaşılır, o da
    /// uyandırır. Görüntü akarken arada boşluk varsa sık bakılır; yoksa Windows dışında seyrek: boşluğu gösteren paket
    /// uyandırır.
    fn bekle(&self, gizli: bool, is: Instant) {
        let st = self.st.lock().unwrap();
        if !self.running.load(Ordering::Relaxed) || self.gizli.load(Ordering::Relaxed) != gizli {
            return;
        }
        let durgun = st.son_paket.elapsed() >= DURGUN;
        if gizli || (durgun && st.frames.is_empty() && !st.need_key) {
            let _ = self.uyan.wait_timeout(st, is.saturating_duration_since(Instant::now()));
            return;
        }
        // Koşul değişkeni Windows'ta 16 ms'ye varan gecikmeyle döner; orada kısa adımlar uyku ile atılır.
        if cfg!(not(windows)) && !st.bosluk() {
            let _ = self.uyan.wait_timeout(st, is.saturating_duration_since(Instant::now()).min(Duration::from_millis(20)));
            return;
        }
        let ms = if !st.frames.is_empty() { 4 } else if durgun { 20 } else { 8 };
        drop(st);
        thread::sleep(Duration::from_millis(ms));
    }
}
