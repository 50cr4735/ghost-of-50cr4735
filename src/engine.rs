//! Ses motoru: oda (en fazla 8 kişi) ya da bire bir görüşme.
//!
//! Mikrofon → Opus → herkese UDP (mesh); her kişiden gelen UDP → kişiye özel jitter tamponu ve çözücü →
//! karıştırma → hoparlör. Doğrudan bağlanamayan iki kişi arasındaki paketleri, ikisine de bağlı başka
//! bir üye aktarır (otomatik).
//!
//! Hem komut satırı hem de grafik arayüz (Tauri) bu motoru kullanır. Motor konsola yazmaz; olayları
//! geri çağırma (callback) ile bildirir, anlık durumu `stats()` ile verir.
//!
//! **Paket biçimi** (şifrelemenin içinde): `[tür: 1][gönderen kimliği: 8][türe özgü…]`.
//! Türler "kanal" gibidir; ileride sohbet ve görüntü yeni türler olarak eklenir.

use crate::agc::{self, Agc};
use crate::audio;
use crate::codec::{Decoder, Encoder, FRAME, SAMPLE_RATE};
use crate::keyring::{Keyring, WRAP_LEN};
use crate::esnek::Esnek;
use crate::jitter::{Frame, JitterBuffer};
use crate::plc::Concealer;
use crate::resample::Resampler;
use crate::stun;
use crate::yanki;
use crate::ai::{AiDurum, AiGosterge, AiSes, AiStream};
use crate::voice::{VoiceChanger, VoiceSettings};
use crate::sesli::{Kaydedici, Sesli};
use crate::yonet::Yonet;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Bir odadaki en fazla kişi sayısı (sen dahil).
pub const MAX_PEOPLE: usize = 8;

/// `[1][kimlik][sıra:4][asıl uzunluk:2][asıl kare][önceki karenin yedeği]`
const KIND_AUDIO: u8 = 1;
/// `[2][kimlik][zaman:8][n:1][doğrudan ulaştığı n kimlik × 8][ad (UTF-8)]`
const KIND_PING: u8 = 2;
/// `[3][kimlik][zaman:8]`
const KIND_PONG: u8 = 3;
/// Aktarıcıya: `[4][kimlik][hedef:8][iç paket]` — iç paketi hedefe ilet
const KIND_RELAY: u8 = 4;
/// Aktarıcıdan: `[5][aktarıcı kimliği][iç paket]` — iç paket kendi gönderen kimliğini taşır
const KIND_RELAYED: u8 = 5;
/// `[6][kimlik]` — odadan ayrıldım
const KIND_BYE: u8 = 6;
/// Yayın sesi (bilgisayar sesi): `[21][kimlik][sıra:4][uzunluk:2][kare][önceki kare]` — yalnızca izleyicilere
pub const KIND_STREAM_AUDIO: u8 = 21;
/// Bu ve sonraki türler modüllere aittir (`Net::set_handler`): 7–12 sohbet/dosya, 16–20 görüntü, 28 kullanıcı görselleri.
pub const KIND_EXT_MIN: u8 = 7;
/// Ekran görüntüsü parçaları (video::transport): başkası üzerinden aktarılmaz.
pub const KIND_VIDEO_DATA: u8 = 24;
pub const KIND_KAMERA_DATA: u8 = 32;
/// `[bayrak:1][sustuğum sıra:4]` b0 = bana sesin yedek kopyasını da yolla, b1 = yedek yetmiyor: aynı sesi başka üye
/// üzerinden ve biraz sonra bir daha da yolla, b2 = uzun sessizlikte ses paketi yollaman gerekmez. Sıra yalnızca
/// susarken vardır: bu ve sonraki kareleri yollamıyorum. Saniyede bir ve durum değişince hemen gönderilir.
const KIND_SES_RAPOR: u8 = 27;
/// Ek kopya bu kadar kare sonra gider (yedeğiyle birlikte 3 paketlik patlamaları örter)
const EK_KOPYA: usize = 3;
const RAPOR_YEDEK: u8 = 1;
const RAPOR_EK: u8 = 2;
const RAPOR_SUS: u8 = 4;
/// Bu kadar kare (10 sn) sessizlikten sonra ses paketi yollanmaz: işlemci ve radyo dinlenir. Konuşmanın içindeki kısa
/// aralarda akış sürer; telefonun radyosu uyuyup sıradaki sözü geciktirmesin.
const SUS_SONRA: u32 = if cfg!(test) { 25 } else { 500 };
/// Bu kadar süre kayıp görülmezse yedek kopya istenmez
const YEDEK_SURE_MS: u64 = if cfg!(test) { 3_000 } else { 30_000 };

/// Bir ek kanal paketini işleyen fonksiyon: (gönderen kimliği, başlıktan sonraki gövde).
/// Alıcı iş parçacığında çağrılır: hızlı olmalı, beklememeli.
pub type PacketHandler = Arc<dyn Fn(u64, &[u8]) + Send + Sync>;

const TAG_PLAIN: u8 = b'P';
const TAG_ENC: u8 = b'E';
/// Görüşmeye özel (gönderici) anahtarla şifreli
const TAG_SK: u8 = b'K';
const HDR: usize = 9;

/// Doğrudan yoldan bu kadar süre paket gelmezse aktarıcı aranır.
const DIRECT_TIMEOUT_MS: u64 = 4000;
/// Bu kadar süre hiç paket gelmezse (ve buluşma duyurusu da kesildiyse) kişi ayrılmış sayılır.
const LEFT_TIMEOUT_MS: u64 = 20_000;
const HINT_TIMEOUT_MS: u64 = 30_000;
/// Hiç ulaşılamayan kişiye bu kadar süre sık (250 ms) delme paketi gönderilir.
const PUNCH_FAST_MS: u64 = 60_000;

/// Görüşme ayarları.
#[derive(Clone, Debug)]
pub struct Config {
    pub bitrate_kbps: i32,
    pub jitter_ms: u32,
    pub denoise: bool,
    pub agc: bool,
    /// Yankı engelleme: hoparlörle konuşurken karşı taraf kendini duymasın
    pub aec: bool,
    /// Hoparlör ses çarpanı (1.0 = %100)
    pub volume: f32,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    /// Test için yapay paket kaybı (%)
    pub loss_pct: u8,
    /// Yankı testi: kendi paketlerimizi kabul et
    pub echo_test: bool,
    /// Hoparlör hiç açılmaz (görüşme dışında sesli mesaj kaydı)
    pub yalniz_mikrofon: bool,
    /// Ses değiştirici efekti (görüşme sırasında `Engine::set_voice` ile değiştirilebilir)
    pub voice: VoiceSettings,
    /// Yapay zekâ sesi: seçiliyse `voice` yerine kullanılır (`Engine::set_ai`)
    pub ai: Option<AiSes>,
    /// Testler için: ses kartı yerine sanal giriş/çıkış
    pub virtual_io: Option<VirtualIo>,
    /// Testler için: sanal hoparlöre giden stereo ses (sol, sağ…). `VirtualIo::output` bunun tek kanala inmişidir.
    pub virtual_stereo: Option<Arc<Mutex<Vec<f32>>>>,
    /// Testler için: yavaş yükleme hattı benzetimi (kbps, 0 = yok) ve modemin tamponu (ms).
    /// Ev modemleri paketi atmadan önce uzun süre biriktirir ("bufferbloat"); bu onu taklit eder.
    pub shaper_kbps: u32,
    pub shaper_queue_ms: u32,
    /// Testler için: giden her paketin başına ne geleceği (bkz. `SanalAg`)
    pub virtual_net: Option<SanalAg>,
    /// Ghost modu: anahtarlar 2 dakikada bir yenilenir, parola daha ağır türetilir.
    pub ghost: bool,
    /// Testler için: uzun sessizliği anlamayan eski sürüm gibi davran
    pub surekli: bool,
    /// Kurulan oda ("Oda Kur"): yalnızca odayı kuranın içeri aldıkları kabul edilir
    pub yonet: Option<Arc<Yonet>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            bitrate_kbps: 40,
            jitter_ms: 60,
            denoise: true,
            agc: true,
            aec: true,
            volume: 1.0,
            input_device: None,
            output_device: None,
            loss_pct: 0,
            echo_test: false,
            yalniz_mikrofon: false,
            voice: VoiceSettings::default(),
            ai: None,
            virtual_io: None,
            virtual_stereo: None,
            shaper_kbps: 0,
            shaper_queue_ms: 0,
            virtual_net: None,
            ghost: false,
            surekli: false,
            yonet: None,
        }
    }
}

/// Ses kartı yerine kullanılan sanal giriş/çıkış (48 kHz, 10 ms'de bir 480 örnek).
#[derive(Clone)]
pub struct VirtualIo {
    pub input: Arc<Mutex<dyn FnMut(&mut [f32]) + Send>>,
    pub output: Arc<Mutex<Vec<f32>>>,
}

/// Test ağı: (hedef, boy) → yolda geçen süre ya da None (kayıp).
#[derive(Clone)]
pub struct SanalAg(pub Arc<Mutex<dyn FnMut(SocketAddr, usize) -> Option<Duration> + Send>>);

impl std::fmt::Debug for SanalAg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SanalAg")
    }
}

impl std::fmt::Debug for VirtualIo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VirtualIo")
    }
}

/// Şifreleme.
#[derive(Clone)]
pub enum Security {
    Plain,
    /// Bire bir görüşmenin ortak parolası
    Password(String),
    /// Oda anahtarı (`crypto::room_keys`)
    RoomKey([u8; 32]),
}

/// Kim olduğumuz ve kime bağlanacağımız.
#[derive(Clone)]
pub struct Session {
    /// Diğerlerine görünen ad
    pub name: String,
    pub security: Security,
    /// Kimliği bilinmeyen doğrudan hedefler (bağlantı kodu). Boşsa ve şifre yoksa ilk gelen kabul edilir.
    pub targets: Vec<SocketAddr>,
}

/// Motorun bildirdiği olaylar.
#[derive(Clone, Debug)]
pub enum Event {
    /// Biri bağlandı (ya da bağlantısı geri geldi).
    PeerJoined { id: u64, name: String, addr: Option<SocketAddr> },
    /// Biri ayrıldı ya da bağlantısı tamamen koptu.
    PeerLeft { id: u64, name: String },
    /// Kullanıcıya gösterilecek uyarı.
    Warning(String),
}

pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// Açılan ses cihazları hakkında bilgi.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub input_name: String,
    pub input_rate: u32,
    pub output_name: String,
    pub output_rate: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerState {
    /// Henüz paket gelmedi (delme sürüyor)
    Connecting,
    /// Doğrudan bağlı
    Direct,
    /// Başka bir üye üzerinden bağlı
    Relayed,
    /// Bağlıydı, şu an paket gelmiyor
    Lost,
}

/// Bir katılımcının durumu.
#[derive(Clone, Debug)]
pub struct PeerStats {
    pub id: u64,
    pub name: String,
    pub state: PeerState,
    /// Aktarmalıysa aktaranın adı
    pub via: Option<String>,
    pub addr: Option<SocketAddr>,
    pub rtt_ms: u32,
    pub loss_pct: f64,
    /// Anlık ses seviyesi (RMS 0..1)
    pub level: f32,
    /// Bu kişinin ses çarpanı
    pub volume: f32,
    /// Bu kişiyle aramızdaki güvenlik kodu (iki tarafta aynı olmalı); şifresiz görüşmede yok
    pub safety: Option<String>,
    /// Odayı kuran onu herkes için susturdu
    pub susturuldu: bool,
}

/// Anlık durum.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// En az bir kişiyle bağlı mı
    pub connected: bool,
    /// Hiç kimseden paket gelmedi mi?
    pub never_connected: bool,
    /// Başka biri geldi mi (daha bağlanmamış ya da çoktan çıkmış olabilir)
    pub biri_geldi: bool,
    /// Biri, bağlanamadan çıktığını bildirdi mi
    pub biri_cikti: bool,
    /// İlk bağlı kişinin adresi (bire bir görüşme için)
    pub peer: Option<SocketAddr>,
    /// Bağlı kişilerin ortalama gidiş-dönüş süresi
    pub rtt_ms: u32,
    /// Bağlı kişilerin ortalama kaybı
    pub loss_pct: f64,
    pub recovered: u64,
    pub concealed: u64,
    pub late: u64,
    pub buffer_ms: u32,
    pub target_ms: u32,
    pub underruns: u64,
    /// Kazanç öncesi konuşma seviyesi (dBFS), henüz konuşma yoksa None
    pub mic_level_db: Option<f32>,
    pub agc_gain_db: f32,
    pub volume: f32,
    pub muted: bool,
    /// Anlık mikrofon seviyesi (gönderilen ses, RMS 0..1)
    pub mic_now: f32,
    /// Anlık hoparlör seviyesi (çalınan ses, RMS 0..1)
    pub speaker_now: f32,
    pub encrypted: bool,
    /// Motor başlayalı geçen süre (ms)
    pub uptime_ms: u64,
    /// İlk bağlantıdan beri geçen süre (ms), bağlanılmadıysa 0
    pub connected_ms: u64,
    /// Odadaki diğer kişiler
    pub peers: Vec<PeerStats>,
}

struct Peer {
    id: u64,
    name: String,
    /// Delme için denenecek adresler (buluşma duyurusundan)
    candidates: Vec<SocketAddr>,
    /// Doğrudan paket gelen adres
    addr: Option<SocketAddr>,
    last_direct: u64,
    last_any: u64,
    created: u64,
    /// Buluşma sunucusunda en son görüldüğü an
    hint: u64,
    rtt: u32,
    /// Doğrudan ulaşabildiği kişiler (kendi PING'inde bildirir)
    reach: Vec<u64>,
    /// Doğrudan yol yoksa paketleri aktaracak kişi
    relay: Option<u64>,
    jitter: JitterBuffer,
    level: f32,
    volume: f32,
    /// "Katıldı" olayı bildirildi mi
    joined: bool,
    /// Yayın sesi (izliyorsak)
    stream_jitter: Option<JitterBuffer>,
    stream_last: u64,
    stream_volume: f32,
    /// Aldığımız son ses sırası: konuşma, yayın sesi
    son_sira: [Option<u32>; 2],
    /// Bu kişiden gelen seste son kaybı gördüğümüz an
    kayip_an: u64,
    /// Bu kişinin son raporu: (an, bayraklar). Eski sürümler rapor yollamaz: hep yedekli gönderilir.
    rapor: Option<(u64, u8)>,
    /// Bu kişiye yolladığımız son rapor
    raporum: u8,
    /// Uzun sessizlikte paket beklemiyor (raporundan; eski sürümler kesintisiz akış bekler)
    susulur: bool,
    /// Bu kişiye ses yollamıyoruz: yollanmayan ilk kare ve o andan beri geçen kare sayısı
    sustum: Option<(u32, u32)>,
    /// Bu kişi sustu: bu kare ve sonrasını yollamıyor
    sustu: Option<u32>,
    /// Bize ulaşamadığını (doğrudan paketlerimizin ona varmadığını) bildiren ardışık ping sayısı
    ulasmayan: u8,
    /// Geçici X25519 açık anahtarı (ping'den) ve güvenlik kodu
    dh_pub: Option<[u8; 32]>,
    safety: Option<String>,
    /// Odayı kuran onu herkes için susturdu
    susturuldu: bool,
}

impl Peer {
    fn new(id: u64, now: u64, jitter_ms: u32) -> Peer {
        Peer {
            id,
            name: String::new(),
            candidates: Vec::new(),
            addr: None,
            last_direct: 0,
            last_any: 0,
            created: now,
            hint: 0,
            rtt: 0,
            reach: Vec::new(),
            relay: None,
            jitter: JitterBuffer::new(jitter_ms),
            level: 0.0,
            volume: 1.0,
            joined: false,
            stream_jitter: None,
            stream_last: 0,
            stream_volume: 1.0,
            son_sira: [None; 2],
            kayip_an: now,
            rapor: None,
            raporum: 0,
            susulur: false,
            sustum: None,
            sustu: None,
            ulasmayan: 0,
            dh_pub: None,
            safety: None,
            susturuldu: false,
        }
    }
    /// Ondan doğrudan paket geliyor mu?
    fn direct_ok(&self, now: u64) -> bool {
        self.addr.is_some() && self.last_direct != 0 && now.saturating_sub(self.last_direct) < DIRECT_TIMEOUT_MS
    }
    /// Doğrudan yol iki yönde de çalışıyor mu? (Bazı modemlerde yol tek yönlü açılıyor: o bizi duyuramaz ama biz onu
    /// duyarız; yalnızca kendi aldığımıza bakarsak ona hiç ses gitmez.)
    fn yol_ok(&self, now: u64) -> bool {
        self.direct_ok(now) && self.ulasmayan < 3
    }
    /// Gelen ses sırasını izler; arada boşluk varsa (kayıp) true.
    fn sira_geldi(&mut self, akis: usize, seq: u32) -> bool {
        let susmus = akis == 0 && self.sustu.is_some_and(|s| seq >= s);
        if susmus {
            self.sustu = None;
        }
        let son = &mut self.son_sira[akis];
        let bosluk = !susmus && son.is_some_and(|s| seq > s + 1 && seq - s < 500);
        if son.is_none_or(|s| seq > s || s - seq > 500) {
            *son = Some(seq);
        }
        bosluk
    }
    /// Bu kişiden yedek kopya istiyor muyuz?
    fn yedek_iste(&self, now: u64) -> bool {
        now.saturating_sub(self.kayip_an) < YEDEK_SURE_MS
    }
    /// Bu kişiye sesin yedek kopyası da gitmeli mi? (son raporu eskiyse ya da hiç yoksa: evet)
    fn yedek_gerek(&self, now: u64) -> bool {
        self.rapor.is_none_or(|(an, r)| r & RAPOR_YEDEK != 0 || now.saturating_sub(an) > 3500)
    }
    /// Yedek kopyaya rağmen ses bozuluyor: ek kopyalar da gitmeli mi?
    fn ek_gerek(&self, now: u64) -> bool {
        self.rapor.is_some_and(|(an, r)| r & RAPOR_EK != 0 && now.saturating_sub(an) <= 3500)
    }
    fn rapor_yaz(&self, now: u64) -> u8 {
        let duyulan = self.jitter.duyulan_kayip();
        let ek = self.alive(now) && now as f64 - duyulan < YEDEK_SURE_MS as f64;
        if ek { RAPOR_YEDEK | RAPOR_EK } else { self.yedek_iste(now) as u8 * RAPOR_YEDEK }
    }
    fn alive(&self, now: u64) -> bool {
        self.last_any != 0 && now.saturating_sub(self.last_any) <= 3000
    }
    fn display(&self) -> String {
        if self.name.is_empty() {
            format!("Kişi {:04X}", (self.id >> 48) as u16)
        } else {
            self.name.clone()
        }
    }
}

struct DisAdres {
    sunucu: SocketAddr,
    /// Son isteğin kimliği: yalnızca onun yanıtı kabul edilir
    istek: [u8; 12],
    adres: Option<SocketAddr>,
}

struct Shared {
    socket: UdpSocket,
    my_id: u64,
    my_name: String,
    crypto: Option<Mutex<Keyring>>,
    /// Şifre doğrulandığı için kimliği bilinmeyenlerden de paket kabul edilir
    room_mode: bool,
    echo_test: bool,
    yalniz_mikrofon: bool,
    /// Ghost: ses paketleri hep aynı boyda ve aralıkta olmalı; yedek kopya hiç kesilmez, rapor da yollanmaz
    ghost: bool,
    /// Test: uzun sessizliği anlamayan eski sürüm gibi davran
    surekli: bool,
    jitter_ms: u32,
    peers: Mutex<Vec<Peer>>,
    /// Henüz yanıt vermemiş doğrudan hedefler (ping gönderilir)
    targets: Mutex<Vec<SocketAddr>>,
    /// Şifresiz modda paket kabul edilen adresler (boşsa herkes: "gelen bağlantıyı bekle")
    allowed: Vec<SocketAddr>,
    /// Az önce "ayrıldım" diyenler (kimlik, an): geciken paketleri onları geri eklemesin
    departed: Mutex<Vec<(u64, u64)>>,
    /// Oda: internetten görünen adresimiz (ağ değişince de güncel kalır)
    dis_adres: Mutex<Option<DisAdres>>,
    /// Ağ değişti: dış adres hemen yeniden sorulsun
    ag_degisti: AtomicBool,
    full_warned: AtomicBool,
    muted: AtomicBool,
    /// Susturulduğu an (ms)
    muted_an: AtomicU64,
    /// Odayı kuran bizi susturdu
    oda_sustur: AtomicBool,
    yonet: Option<Arc<Yonet>>,
    /// Görüşmede en son ne zaman ses olduğu (ms): gelen ses paketi, uygulama sesi ya da kendi konuşmamız
    ses_an: AtomicU64,
    /// En son ne zaman görüntü yolladığımız (ms)
    goruntu_an: AtomicU64,
    /// Telefonda uzun süre işi olmayan ses cihazı ([MIK, HOP]) tümüyle kapanır: istenen ve şu anki durum
    uyusun: [AtomicBool; 2],
    uyuyor: [AtomicBool; 2],
    /// Ses cihazlarını tutan iş parçacığı: yapılacak iş çıkınca uyandırılır
    cihaz_is: std::sync::OnceLock<thread::Thread>,
    running: AtomicBool,
    /// Başka biri geldi: hemen çıksa da, hiç bağlanamasa da geri alınmaz
    biri_geldi: AtomicBool,
    /// Biri, bağlanamadan çıktığını bildirdi
    biri_cikti: AtomicBool,
    first_rx_ms: AtomicU64,
    loss_pct: u8,
    rng: AtomicU64,
    start: Instant,
    volume: AtomicU32,
    mic_level_db: AtomicU32,
    agc_gain_db: AtomicU32,
    mic_now: AtomicU32,
    speaker_now: AtomicU32,
    underruns_base: u64,
    events: EventSink,
    handlers: std::sync::RwLock<HashMap<u8, PacketHandler>>,
    /// Başkaları için aktardığımız (ses dışı) veri: hedef başına kova (bayt, son ms)
    relay_budget: Mutex<HashMap<u64, (f64, u64)>>,
    /// Mikrofon ve hoparlörün örnekleme hızı (cihaz kopup başkası açılırsa değişebilir)
    hizlar: [AtomicU32; 2],
    /// Hoparlör kaç kez açıldı
    hop_acilis: AtomicU32,
    /// Test: yavaş hat benzetimi
    shaper: Option<Arc<Shaper>>,
    /// Kaydedilen sesli mesaj
    kayit: Mutex<Option<Kaydedici>>,
    /// Kayıt sürüyor: mikrofon görüşmeye değil, kayda gider
    kayitta: AtomicBool,
    voice: Mutex<VoiceSettings>,
    voice_dirty: AtomicBool,
    ai: Mutex<Option<AiSes>>,
    ai_dirty: AtomicBool,
    ai_gosterge: Arc<AiGosterge>,
    /// Görüşme sırasında değiştirilebilen ses ayarları (`Engine::set_ses`)
    ses: Mutex<CanliSes>,
    ses_dirty: AtomicBool,
    /// İstenen yeni mikrofon / hoparlör (`None`: değişmedi; `Some(None)`: Windows varsayılanı)
    cihaz_iste: Mutex<(Option<Option<String>>, Option<Option<String>>)>,
    /// Son seçilen mikrofon / hoparlör (`None`: Windows varsayılanı)
    cihaz_secili: Mutex<(Option<String>, Option<String>)>,
    /// Şu an açık mikrofon ve hoparlörün adı
    cihaz_adlari: Mutex<(String, String)>,
}

/// Görüşme sürerken değiştirilebilen ses işleme ayarları
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanliSes {
    pub bitrate_kbps: i32,
    pub denoise: bool,
    pub agc: bool,
}

fn header(kind: u8, id: u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(64);
    v.push(kind);
    v.extend_from_slice(&id.to_be_bytes());
    v
}

fn read_u64(b: &[u8]) -> u64 {
    u64::from_be_bytes(b[..8].try_into().unwrap())
}

/// UTF-8'i bozmadan en fazla `max` bayta kısaltır.
pub fn clip_name(s: &str, max: usize) -> String {
    let s = s.trim();
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

impl Shared {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Basit xorshift — yalnızca yapay kayıp testi için.
    fn rand_pct(&self) -> u8 {
        let mut x = self.rng.load(Ordering::Relaxed);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng.store(x, Ordering::Relaxed);
        (x % 100) as u8
    }

    fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(plain.len() + 32);
        match &self.crypto {
            // El sıkışma oda anahtarıyla, geri kalan her şey görüşmeye özel anahtarla.
            Some(c) if handshake_kind(plain[0]) => {
                pkt.push(TAG_ENC);
                c.lock().unwrap().seal_room(plain, &mut pkt);
            }
            Some(c) => {
                pkt.push(TAG_SK);
                c.lock().unwrap().seal(plain, &mut pkt);
            }
            None => {
                pkt.push(TAG_PLAIN);
                pkt.extend_from_slice(plain);
            }
        }
        pkt
    }

    fn send_to(&self, plain: &[u8], addr: SocketAddr) {
        self.raw_send(&self.seal(plain), addr);
    }

    /// Şifrelenmiş paketi ağa verir (testte yavaş hat benzetiminden geçirerek).
    fn raw_send(&self, pkt: &[u8], addr: SocketAddr) {
        match &self.shaper {
            Some(sh) => sh.push(pkt.to_vec(), addr),
            None => {
                let _ = self.socket.send_to(pkt, addr);
            }
        }
    }

    /// Bir pakete giden yol: doğrudan adres ya da (aktarıcı adresi, hedef kimliği).
    fn route(peers: &[Peer], p: &Peer, now: u64) -> Option<(SocketAddr, Option<u64>)> {
        if p.yol_ok(now) {
            return p.addr.map(|a| (a, None));
        }
        if let Some(r) = p.relay {
            if let Some(rp) = peers.iter().find(|q| q.id == r && q.direct_ok(now)) {
                return rp.addr.map(|a| (a, Some(p.id)));
            }
        }
        // Yol bilinmiyor: son bilinen adrese dene (tek yönlü de olsa çalışabilir).
        p.addr.map(|a| (a, None))
    }

    /// `p`'ye ulaşan, ikimize de doğrudan bağlı en hızlı üye (kimliği, adresi).
    fn ara_uye(peers: &[Peer], p: &Peer, now: u64) -> Option<(u64, SocketAddr)> {
        peers
            .iter()
            .filter(|q| q.id != p.id && q.yol_ok(now) && q.reach.contains(&p.id))
            .min_by_key(|q| q.rtt)
            .and_then(|q| q.addr.map(|a| (q.id, a)))
    }

    fn cihaz_uyandir(&self) {
        if let Some(t) = self.cihaz_is.get() {
            t.unpark();
        }
    }

    fn uyusun(&self, cihaz: usize, uyusun: bool) {
        if cihaz == HOP && self.yalniz_mikrofon {
            return;
        }
        if self.uyusun[cihaz].swap(uyusun, Ordering::SeqCst) != uyusun {
            self.cihaz_uyandir();
        }
    }

    /// Hoparlöre iş düştü (ses paketi, uygulama sesi): uyuyorsa uyansın.
    fn hoparlor_gerek(&self) {
        self.ses_an.store(self.now_ms(), Ordering::Relaxed);
        if self.uyusun[HOP].load(Ordering::Relaxed) {
            self.uyusun(HOP, false);
        }
    }

    /// Uzun sessizlikte ses paketi yollanmasa olur mu? Ghost'ta paket akışı hiç değişmez. Yayın yaparken de sürer: yayının
    /// hızı, sesimizin karşıya bozulmadan ulaşıp ulaşmadığına da bakılarak ayarlanır.
    fn susulabilir(&self, now: u64) -> bool {
        let g = self.goruntu_an.load(Ordering::Relaxed);
        !self.ghost && (g == 0 || now.saturating_sub(g) > 10_000)
    }

    /// Hangi ses cihazı uyuyabilir? İkisi birden uyumaz: ne çalan ne kaydeden uygulamanın arama modunu (sesin yolu, ses
    /// tuşları) Android birkaç saniyede kaldırır.
    fn uyku_denetimi(&self, peers: &[Peer], now: u64) {
        let mik = self.muted.load(Ordering::Relaxed)
            && !self.kayitta.load(Ordering::Relaxed)
            && now.saturating_sub(self.muted_an.load(Ordering::Relaxed)) >= MIK_UYKU_MS
            && self.susulabilir(now)
            // Eski sürüm kullanan biri kesintisiz akış bekler (yeni gelenin sürümü birkaç saniyede anlaşılır).
            && peers.iter().all(|p| p.sustum.is_some() || p.susulur || now.saturating_sub(p.created) < 5000);
        let hop = !mik && !self.echo_test && now.saturating_sub(self.ses_an.load(Ordering::Relaxed)) >= HOP_UYKU_MS && !crate::cue::caliyor();
        self.uyusun(HOP, hop);
        self.uyusun(MIK, mik);
    }

    /// Aktarıcıya verilecek paket
    fn aktarma(&self, to: u64, plain: &[u8]) -> Vec<u8> {
        let mut w = header(KIND_RELAY, self.my_id);
        w.extend_from_slice(&to.to_be_bytes());
        w.extend_from_slice(plain);
        w
    }

    /// Paketi tek bir kişiye (gerekirse aktarıcı üzerinden) gönderir.
    fn send_peer(&self, peers: &[Peer], p: &Peer, plain: &[u8], now: u64) {
        match Self::route(peers, p, now) {
            Some((a, None)) => self.send_to(plain, a),
            Some((a, Some(to))) => self.send_to(&self.aktarma(to, plain), a),
            None => {}
        }
    }

    /// Bu andan sonra ses kaybı görülürse: yedek kopyayı hemen iste (saniyelik raporu bekleme).
    fn kayip_gorundu(&self, peers: &mut [Peer], i: usize, now: u64) {
        let yeni = !peers[i].yedek_iste(now);
        peers[i].kayip_an = now;
        if yeni && !self.ghost {
            self.rapor_yolla(peers, i, now);
        }
    }

    /// Bu kişiden gelen sesin durumunu ona bildirir. Ses bozuluyorsa doğrudan yol da bozuk olabilir: rapor başka bir
    /// üye üzerinden de gider.
    fn rapor_yolla(&self, peers: &mut [Peer], i: usize, now: u64) {
        let r = peers[i].rapor_yaz(now);
        peers[i].raporum = r;
        let mut v = header(KIND_SES_RAPOR, self.my_id);
        v.push(if self.surekli { r } else { r | RAPOR_SUS });
        let p = &peers[i];
        if let Some((ilk, _)) = p.sustum {
            v.extend_from_slice(&ilk.to_be_bytes());
        }
        self.send_peer(peers, p, &v, now);
        if r & RAPOR_EK != 0 {
            if let Some((_, a)) = Self::ara_uye(peers, p, now) {
                self.send_to(&self.aktarma(p.id, &v), a);
            }
        }
    }

    /// `seq` numaralı ses karesi birine gidecek mi? `sus`: uzun süredir ses yok. Sessizlikte paket beklemeyenlere
    /// sustuğumuz bildirilir (kayba karşı ilk karelerde birkaç kez, sonra saniyelik raporla).
    fn kare_gerek(&self, seq: u32, sus: bool) -> bool {
        let now = self.now_ms();
        let mut peers = self.peers.lock().unwrap();
        let mut gerek = false;
        for i in 0..peers.len() {
            let p = &mut peers[i];
            if !(sus && p.susulur) {
                p.sustum = None;
                gerek = true;
                continue;
            }
            let (_, n) = p.sustum.get_or_insert((seq, 0));
            *n += 1;
            if matches!(*n, 1 | 2 | 4) {
                self.rapor_yolla(&mut peers, i, now);
            }
        }
        gerek
    }

    /// Ses paketini odadaki herkese (susulanlar dışında) yollar; doğrudan gidenler için tek şifreleme yeterlidir. Yedek
    /// kopya istemeyenlere yalnızca ilk `kisa` bayt gider. Sesi yedeğe rağmen bozulanlara aynı paket başka bir üye
    /// üzerinden, `eski` (birkaç kare önceki paket) de doğrudan bir kez daha gider: kablosuz ağdaki toplu kayıplar ve
    /// yalnızca iki kişi arasındaki bozuk yol böyle örtülür.
    fn broadcast(&self, plain: &[u8], kisa: usize, eski: Option<&[u8]>) {
        if self.loss_pct > 0 && self.rand_pct() < self.loss_pct {
            return; // yapay kayıp
        }
        let now = self.now_ms();
        let mut direct = Vec::new();
        let mut relayed = Vec::new();
        let mut ek = Vec::new();
        {
            let peers = self.peers.lock().unwrap();
            for p in peers.iter().filter(|p| p.sustum.is_none()) {
                let yol = Self::route(&peers, p, now);
                if !self.ghost && p.ek_gerek(now) {
                    let ara = Self::ara_uye(&peers, p, now).map(|(_, a)| (a, p.id));
                    ek.push((yol.filter(|y| y.1.is_none()).map(|y| y.0), ara));
                }
                match yol {
                    Some((a, None)) => direct.push((a, self.ghost || p.yedek_gerek(now))),
                    Some((a, Some(to))) => relayed.push((a, to, self.ghost || p.yedek_gerek(now))),
                    None => {}
                }
            }
        }
        let icerik = |yedek: bool| if yedek { plain } else { &plain[..kisa] };
        for yedek in [false, true] {
            if direct.iter().any(|d| d.1 == yedek) {
                let pkt = self.seal(icerik(yedek));
                for (a, _) in direct.iter().filter(|d| d.1 == yedek) {
                    self.raw_send(&pkt, *a);
                }
            }
        }
        for (a, to, yedek) in &relayed {
            self.send_to(&self.aktarma(*to, icerik(*yedek)), *a);
        }
        for (dogrudan, ara) in ek {
            if let Some((a, to)) = ara.filter(|x| !relayed.iter().any(|r| r.1 == x.1)) {
                self.send_to(&self.aktarma(to, plain), a);
            }
            if let (Some(a), Some(e)) = (dogrudan, eski) {
                self.send_to(e, a);
            }
        }
    }

    /// STUN sunucusunun yanıtı mı? Öyleyse dış adresi günceller.
    fn stun_yaniti(&self, b: &[u8], src: SocketAddr) -> bool {
        if b[..2] != [1, 1] {
            return false;
        }
        if let Some(d) = self.dis_adres.lock().unwrap().as_mut().filter(|d| d.sunucu == src) {
            if let Some(a) = stun::parse_response(b, &d.istek) {
                d.adres = Some(a);
            }
        }
        true
    }

    fn yeni_kisi(&self, id: u64, now: u64) -> Peer {
        let mut p = Peer::new(id, now, self.jitter_ms);
        p.susturuldu = self.yonet.as_ref().is_some_and(|y| y.kapi().sustu(id));
        p
    }

    /// Kişiyi bulur ya da (izin varsa) ekler. Dizini döner.
    fn find_or_add(&self, peers: &mut Vec<Peer>, id: u64, src: SocketAddr, direct: bool, now: u64) -> Option<usize> {
        if let Some(i) = peers.iter().position(|p| p.id == id) {
            return Some(i);
        }
        {
            let mut d = self.departed.lock().unwrap();
            d.retain(|(_, t)| now.saturating_sub(*t) < 10_000);
            if d.iter().any(|(x, _)| *x == id) {
                return None;
            }
        }
        let allowed = self.room_mode || self.echo_test || self.allowed.is_empty() || self.allowed.contains(&src);
        if !allowed {
            return None;
        }
        let others = peers.iter().filter(|p| p.id != self.my_id).count();
        if id != self.my_id && others + 1 >= MAX_PEOPLE {
            if !self.full_warned.swap(true, Ordering::Relaxed) {
                (self.events)(Event::Warning(format!("Oda dolu ({MAX_PEOPLE} kişi); yeni gelen kabul edilmedi.")));
            }
            return None;
        }
        let mut p = self.yeni_kisi(id, now);
        if direct {
            p.candidates.push(src);
        }
        peers.push(p);
        if id != self.my_id {
            self.biri_geldi.store(true, Ordering::Relaxed);
        }
        if direct {
            self.targets.lock().unwrap().retain(|a| *a != src);
        }
        Some(peers.len() - 1)
    }

    /// Paket geldi: kişiyi güncelle, ilk temasta "katıldı" bildir.
    fn touch(&self, p: &mut Peer, src: SocketAddr, via: Option<u64>, now: u64) {
        match via {
            None => {
                p.addr = Some(src);
                p.last_direct = now;
            }
            Some(r) => {
                if !p.direct_ok(now) {
                    p.relay = Some(r);
                }
            }
        }
        let was_alive = p.alive(now);
        p.last_any = now;
        if self.first_rx_ms.load(Ordering::Relaxed) == 0 {
            self.first_rx_ms.store(now.max(1), Ordering::Relaxed);
        }
        if (!p.joined || !was_alive) && !p.name.is_empty() {
            p.joined = true;
            (self.events)(Event::PeerJoined { id: p.id, name: p.name.clone(), addr: p.addr });
        }
    }

    /// `sahip`: paketi şifreleyen gönderici anahtarının sahibi (geçici açık anahtarı)
    fn handle(&self, plain: &[u8], src: SocketAddr, via: Option<u64>, sahip: Option<[u8; 32]>) {
        if plain.len() < HDR {
            return;
        }
        let kind = plain[0];
        let from = read_u64(&plain[1..]);
        if from == self.my_id && !self.echo_test {
            return;
        }
        if let Some(y) = &self.yonet {
            let anahtar = if kind == KIND_PING { ping_anahtari(plain) } else { sahip };
            if !y.girebilir(from, anahtar.as_ref()) {
                return;
            }
        }
        let now = self.now_ms().max(1);
        let mut peers = self.peers.lock().unwrap();

        if via.is_none() && (kind == KIND_RELAY || kind == KIND_RELAYED) {
            // Aktarma paketini getiren kişiyle doğrudan bağlıyız.
            let Some(i) = self.find_or_add(&mut peers, from, src, true, now) else { return };
            self.touch(&mut peers[i], src, None, now);
            if kind == KIND_RELAY {
                if plain.len() < HDR + 8 + HDR {
                    return;
                }
                let to = read_u64(&plain[HDR..]);
                let inner = &plain[HDR + 8..];
                // Yalnızca gönderenin kendi paketleri aktarılır; aktarma zinciri kurulmaz.
                if read_u64(&inner[1..]) != from || inner[0] == KIND_RELAY || inner[0] == KIND_RELAYED {
                    return;
                }
                // Görüntü hiç aktarılmaz; ses dışındaki veri (dosya vb.) sınırlı aktarılır:
                // başkalarının aktarımı bizim yükleme hattımızı doldurup kendi sesimizi bozmasın.
                let k = inner[0];
                if matches!(k, KIND_VIDEO_DATA | KIND_KAMERA_DATA)
                    || (k >= KIND_EXT_MIN && k != KIND_STREAM_AUDIO && !self.relay_allow(to, inner.len(), now))
                {
                    return;
                }
                if let Some(t) = peers.iter().find(|p| p.id == to && p.direct_ok(now)) {
                    let mut w = header(KIND_RELAYED, self.my_id);
                    w.extend_from_slice(inner);
                    self.send_to(&w, t.addr.unwrap());
                }
            } else {
                let inner = plain[HDR..].to_vec();
                drop(peers);
                if inner.len() >= HDR && inner[0] != KIND_RELAY && inner[0] != KIND_RELAYED {
                    self.handle(&inner, src, Some(from), None);
                }
            }
            return;
        }

        let Some(i) = self.find_or_add(&mut peers, from, src, via.is_none(), now) else { return };
        match kind {
            KIND_AUDIO if plain.len() > HDR + 6 => {
                self.hoparlor_gerek();
                self.touch(&mut peers[i], src, via, now);
                let seq = u32::from_be_bytes(plain[HDR..HDR + 4].try_into().unwrap());
                let len = u16::from_be_bytes([plain[HDR + 4], plain[HDR + 5]]) as usize;
                let body = &plain[HDR + 6..];
                if len == 0 || len > body.len() {
                    return;
                }
                if peers[i].sira_geldi(0, seq) {
                    self.kayip_gorundu(&mut peers, i, now);
                }
                let an = self.start.elapsed().as_secs_f64() * 1000.0;
                let j = &mut peers[i].jitter;
                j.insert(seq, body[..len].to_vec(), an);
                if body.len() > len && seq > 0 {
                    j.insert_redundant(seq - 1, body[len..].to_vec(), an);
                }
            }
            KIND_PING if plain.len() >= HDR + 9 => {
                let t = &plain[HDR..HDR + 8];
                let n = plain[HDR + 8] as usize;
                let mut ids_end = HDR + 9 + n * 8;
                if plain.len() < ids_end {
                    return;
                }
                let mut new_key = false;
                if let Some(c) = &self.crypto {
                    if plain.len() < ids_end + 33 {
                        return;
                    }
                    let pubk: [u8; 32] = plain[ids_end..ids_end + 32].try_into().unwrap();
                    let w = plain[ids_end + 32] as usize;
                    let end = ids_end + 33 + w * WRAP_LEN;
                    if plain.len() < end {
                        return;
                    }
                    let mut c = c.lock().unwrap();
                    for chunk in plain[ids_end + 33..end].chunks_exact(WRAP_LEN) {
                        c.learn(self.my_id, &pubk, chunk);
                    }
                    let p = &mut peers[i];
                    if p.dh_pub != Some(pubk) {
                        p.dh_pub = Some(pubk);
                        p.safety = Some(c.safety_code(&pubk));
                        new_key = true;
                    }
                    ids_end = end;
                }
                {
                    let p = &mut peers[i];
                    p.reach = plain[HDR + 9..HDR + 9 + n * 8].chunks_exact(8).map(read_u64).collect();
                    // (Yeni tanışırken birkaç saniye eksik görünmesi doğaldır.)
                    p.ulasmayan = if p.reach.contains(&self.my_id) || now.saturating_sub(p.created) < 6000 { 0 } else { p.ulasmayan.saturating_add(1) };
                    if let Ok(name) = std::str::from_utf8(&plain[ids_end..]) {
                        let name = clip_name(name, 40);
                        if !name.is_empty() {
                            p.name = name;
                        }
                    }
                }
                self.touch(&mut peers[i], src, via, now);
                let mut pong = header(KIND_PONG, self.my_id);
                pong.extend_from_slice(t);
                // Yeni geçici anahtar geldi: kendi anahtarımızı beklemeden hemen gönder (yoksa karşı taraf
                // bir sonraki ping'e kadar ~1 sn bizim paketlerimizi çözemez).
                let ping = new_key.then(|| self.ping_packet(&peers, now));
                match via {
                    None => {
                        self.send_to(&pong, src);
                        if let Some(pg) = &ping {
                            self.send_to(pg, src);
                        }
                    }
                    Some(_) => {
                        let p = &peers[i];
                        self.send_peer(&peers, p, &pong, now);
                        if let Some(pg) = &ping {
                            self.send_peer(&peers, p, pg, now);
                        }
                    }
                }
            }
            KIND_PONG if plain.len() == HDR + 8 => {
                self.touch(&mut peers[i], src, via, now);
                let t = read_u64(&plain[HDR..]);
                if t <= now {
                    peers[i].rtt = (now - t) as u32;
                }
            }
            // Kurulan odada, çıkarılmış biri başkasının ağzından "ayrıldım" diyemesin
            KIND_BYE if self.yonet.is_some() && via.is_none() && peers[i].addr != Some(src) => {}
            KIND_BYE => {
                self.departed.lock().unwrap().push((from, now));
                let p = peers.remove(i);
                if p.joined {
                    (self.events)(Event::PeerLeft { id: p.id, name: p.display() });
                }
            }
            KIND_STREAM_AUDIO if plain.len() > HDR + 6 => {
                self.hoparlor_gerek();
                self.touch(&mut peers[i], src, via, now);
                let seq = u32::from_be_bytes(plain[HDR..HDR + 4].try_into().unwrap());
                let len = u16::from_be_bytes([plain[HDR + 4], plain[HDR + 5]]) as usize;
                let body = &plain[HDR + 6..];
                if len == 0 || len > body.len() {
                    return;
                }
                if peers[i].sira_geldi(1, seq) {
                    self.kayip_gorundu(&mut peers, i, now);
                }
                let an = self.start.elapsed().as_secs_f64() * 1000.0;
                let jitter_ms = self.jitter_ms;
                let p = &mut peers[i];
                p.stream_last = now;
                let j = p.stream_jitter.get_or_insert_with(|| JitterBuffer::new(jitter_ms));
                j.insert(seq, body[..len].to_vec(), an);
                if body.len() > len && seq > 0 {
                    j.insert_redundant(seq - 1, body[len..].to_vec(), an);
                }
            }
            KIND_SES_RAPOR if plain.len() > HDR => {
                self.touch(&mut peers[i], src, via, now);
                let p = &mut peers[i];
                p.rapor = Some((now, plain[HDR]));
                p.susulur = plain[HDR] & RAPOR_SUS != 0;
                if let Some(ilk) = plain.get(HDR + 1..HDR + 5) {
                    let ilk = u32::from_be_bytes(ilk.try_into().unwrap());
                    if p.jitter.sus(ilk) {
                        p.sustu = Some(ilk);
                    }
                }
            }
            k if k >= KIND_EXT_MIN => {
                self.touch(&mut peers[i], src, via, now);
                let h = self.handlers.read().unwrap().get(&k).cloned();
                drop(peers);
                if let Some(h) = h {
                    h(from, &plain[HDR..]);
                }
            }
            _ => {}
        }
    }

    /// Paketi verilen kişilere gönderir; doğrudan gidenler için tek şifreleme. Gönderilebilen kişi sayısını döner.
    fn send_ids(&self, ids: &[u64], plain: &[u8], direct_only: bool) -> usize {
        if self.loss_pct > 0 && self.rand_pct() < self.loss_pct {
            return ids.len(); // yapay kayıp
        }
        let now = self.now_ms();
        let mut direct = Vec::with_capacity(ids.len());
        let mut relayed = Vec::new();
        {
            let peers = self.peers.lock().unwrap();
            for id in ids {
                let Some(p) = peers.iter().find(|p| p.id == *id) else { continue };
                match Self::route(&peers, p, now) {
                    Some((a, None)) => direct.push(a),
                    Some((a, Some(to))) => relayed.push((a, to)),
                    None => {}
                }
            }
        }
        let n = direct.len() + relayed.len();
        if !direct.is_empty() {
            let pkt = self.seal(plain);
            for a in direct {
                self.raw_send(&pkt, a);
            }
        }
        if direct_only {
            return n - relayed.len();
        }
        for (a, to) in relayed {
            self.send_to(&self.aktarma(to, plain), a);
        }
        n
    }

    /// Aktarma kovası: hedef başına ~1,5 Mbps, 64 KB birikme.
    fn relay_allow(&self, to: u64, len: usize, now: u64) -> bool {
        const RATE: f64 = 1_500_000.0 / 8.0 / 1000.0; // bayt/ms
        const CAP: f64 = 64_000.0;
        let mut b = self.relay_budget.lock().unwrap();
        let e = b.entry(to).or_insert((CAP, now));
        e.0 = (e.0 + now.saturating_sub(e.1) as f64 * RATE).min(CAP);
        e.1 = now;
        if e.0 >= len as f64 {
            e.0 -= len as f64;
            true
        } else {
            false
        }
    }

    fn ping_packet(&self, peers: &[Peer], now: u64) -> Vec<u8> {
        let mut ping = header(KIND_PING, self.my_id);
        ping.extend_from_slice(&now.to_be_bytes());
        let reach: Vec<u64> = peers.iter().filter(|p| p.direct_ok(now)).map(|p| p.id).take(255).collect();
        ping.push(reach.len() as u8);
        for id in reach {
            ping.extend_from_slice(&id.to_be_bytes());
        }
        // Şifreli görüşmede: geçici açık anahtarımız + her kişiye sarılmış gönderici anahtarımız
        if let Some(c) = &self.crypto {
            let mut c = c.lock().unwrap();
            ping.extend_from_slice(&c.public());
            let wraps: Vec<[u8; WRAP_LEN]> =
                peers.iter().filter_map(|p| p.dh_pub.and_then(|k| c.wrap_for(p.id, &k))).take(16).collect();
            ping.push(wraps.len() as u8);
            for w in wraps {
                ping.extend_from_slice(&w);
            }
        }
        ping.extend_from_slice(self.my_name.as_bytes());
        ping
    }
}

/// Test için yavaş yükleme hattı: paketler sabit hızla çıkar, tampon dolarsa sondakiler atılır.
struct Shaper {
    /// Çıkış anına göre sıralı paketler, hattın boşalacağı an, paket sayacı
    q: Mutex<(std::collections::BTreeMap<(Instant, u64), (Vec<u8>, SocketAddr)>, Instant, u64)>,
    cv: std::sync::Condvar,
    kbps: u32,
    ag: Option<SanalAg>,
    max_queue: Duration,
}

impl Shaper {
    fn start(sock: &UdpSocket, kbps: u32, queue_ms: u32, ag: Option<SanalAg>) -> Arc<Shaper> {
        let sh = Arc::new(Shaper {
            q: Mutex::new((std::collections::BTreeMap::new(), Instant::now(), 0)),
            cv: std::sync::Condvar::new(),
            kbps,
            ag,
            max_queue: Duration::from_millis(queue_ms.max(5) as u64),
        });
        let s2 = sh.clone();
        let sock = sock.try_clone().expect("soket");
        thread::spawn(move || loop {
            let item = {
                let mut g = s2.q.lock().unwrap();
                loop {
                    if Arc::strong_count(&s2) == 1 {
                        return;
                    }
                    let now = Instant::now();
                    match g.0.first_key_value() {
                        Some(((due, _), _)) if *due <= now => break g.0.pop_first(),
                        Some(((due, _), _)) => {
                            let d = *due - now;
                            g = s2.cv.wait_timeout(g, d).unwrap().0;
                        }
                        None => g = s2.cv.wait_timeout(g, Duration::from_millis(50)).unwrap().0,
                    }
                }
            };
            if let Some((_, (p, a))) = item {
                let _ = sock.send_to(&p, a);
            }
        });
        sh
    }

    fn push(&self, pkt: Vec<u8>, addr: SocketAddr) {
        let now = Instant::now();
        let mut g = self.q.lock().unwrap();
        let start = g.1.max(now);
        if start - now > self.max_queue {
            return; // modemin tamponu dolu: paket düşer
        }
        if self.kbps > 0 {
            g.1 = start + Duration::from_nanos((pkt.len() as u64 + 28) * 8 * 1_000_000 / self.kbps as u64);
        }
        let yol = match &self.ag {
            Some(ag) => match (ag.0.lock().unwrap())(addr, pkt.len()) {
                Some(d) => d,
                None => return,
            },
            None => Duration::ZERO,
        };
        g.2 += 1;
        let k = (g.1.max(now) + yol, g.2);
        g.0.insert(k, (pkt, addr));
        drop(g);
        self.cv.notify_one();
    }
}

/// PING'i yollayanın geçici açık anahtarı
fn ping_anahtari(plain: &[u8]) -> Option<[u8; 32]> {
    let n = *plain.get(HDR + 8)? as usize;
    plain.get(HDR + 9 + n * 8..)?.get(..32)?.try_into().ok()
}

/// Oda anahtarıyla şifrelenen el sıkışma paketleri
fn handshake_kind(k: u8) -> bool {
    k == KIND_PING || k == KIND_PONG || k == KIND_BYE
}

fn store_f32(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}
fn load_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// Her oturumda farklı, rastgele 64 bit kimlik.
fn random_id(sock: &UdpSocket) -> u64 {
    use sha2::{Digest, Sha256};
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let h = Sha256::digest(format!("{t}:{}:{:?}:{:p}", std::process::id(), sock.local_addr().ok(), &t));
    u64::from_be_bytes(h[..8].try_into().unwrap()) | 1
}

/// UDP soketini açar: `port` verilmezse 5000, doluysa rastgele port.
pub fn bind_socket(port: Option<u16>, ipv6: bool) -> Result<UdpSocket, String> {
    let bind_to = |p: u16| -> std::io::Result<UdpSocket> {
        if ipv6 {
            UdpSocket::bind(format!("[::]:{p}"))
        } else {
            UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], p)))
        }
    };
    let socket = match port {
        Some(p) => bind_to(p).map_err(|e| format!("Port {p} açılamadı: {e}"))?,
        None => bind_to(5000)
            .or_else(|_| bind_to(0))
            .map_err(|e| format!("UDP portu açılamadı: {e}"))?,
    };
    socket.set_read_timeout(Some(Duration::from_millis(200))).ok();
    Ok(socket)
}

/// Bu bilgisayarın yerel ağ (LAN) adresi: aynı evdeki kişiler birbirine bununla bağlanır.
/// (UDP'de `connect` paket göndermez; yalnızca hangi arayüzün kullanılacağını öğrenmeye yarar.)
pub fn local_ip() -> Option<std::net::IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

/// Kullanıcı arkadaşının kodunu girerken (ya da odada beklerken) modemdeki eşlemeyi canlı tutar.
/// Bırakıldığında (drop) durur.
pub struct Keepalive {
    stop: Arc<AtomicBool>,
    is: thread::JoinHandle<()>,
}

impl Keepalive {
    pub fn start(socket: &UdpSocket, server: SocketAddr) -> Option<Keepalive> {
        let sock = socket.try_clone().ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let is = thread::spawn(move || {
            while uyu(Duration::from_secs(10), || !stop2.load(Ordering::Relaxed)) {
                stun::send_keepalive(&sock, server);
            }
        });
        Some(Keepalive { stop, is })
    }
}

impl Drop for Keepalive {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.is.thread().unpark();
    }
}

/// `sure` boyunca ya da `surer` yanlış olana kadar uyur (onu değiştiren `unpark` ile uyandırır). `surer`in sonucunu döner.
pub(crate) fn uyu(sure: Duration, surer: impl Fn() -> bool) -> bool {
    let bas = Instant::now();
    while surer() {
        let kalan = sure.saturating_sub(bas.elapsed());
        if kalan.is_zero() {
            return true;
        }
        thread::park_timeout(kalan);
    }
    false
}

/// Bağlantı kodunu adrese çevirir (boşlukları yok sayar).
pub fn parse_code(code: &str) -> Option<SocketAddr> {
    use std::net::ToSocketAddrs;
    let cleaned: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    cleaned.to_socket_addrs().ok()?.find(|a| a.is_ipv4())
}

/// Modüllerin (sohbet, dosya, görüntü) ağ erişimi: ek paket türlerini gönderir ve alır.
#[derive(Clone)]
pub struct Net(Arc<Shared>);

/// Bağlı bir kişi (modüller için).
#[derive(Clone, Debug)]
pub struct NetPeer {
    pub id: u64,
    pub name: String,
    pub rtt_ms: u32,
}

impl Net {
    pub fn my_id(&self) -> u64 {
        self.0.my_id
    }
    pub fn my_name(&self) -> String {
        self.0.my_name.clone()
    }
    pub fn is_running(&self) -> bool {
        self.0.running.load(Ordering::Relaxed)
    }
    /// Ghost görüşmesi mi (Tor)?
    pub fn ghost(&self) -> bool {
        self.0.ghost
    }
    /// Bu kişiye sesin yedek kopyası da gitmeli mi? (ses kaybı bildirdiyse ya da durumunu bilmiyorsak)
    pub fn yedek_gerek(&self, id: u64) -> bool {
        let now = self.0.now_ms();
        self.0.ghost || self.0.peers.lock().unwrap().iter().find(|p| p.id == id).is_none_or(|p| p.yedek_gerek(now))
    }
    /// `kind` (≥ `KIND_EXT_MIN`) türündeki paketler bu fonksiyona gelir.
    pub fn set_handler(&self, kind: u8, h: PacketHandler) {
        assert!(kind >= KIND_EXT_MIN && kind != KIND_STREAM_AUDIO);
        self.0.handlers.write().unwrap().insert(kind, h);
    }
    pub fn remove_handler(&self, kind: u8) {
        self.0.handlers.write().unwrap().remove(&kind);
    }
    fn packet(&self, kind: u8, body: &[u8]) -> Vec<u8> {
        let mut v = Vec::with_capacity(HDR + body.len());
        v.push(kind);
        v.extend_from_slice(&self.0.my_id.to_be_bytes());
        v.extend_from_slice(body);
        v
    }
    /// Tek kişiye gönderir (yol yoksa false).
    pub fn send(&self, to: u64, kind: u8, body: &[u8]) -> bool {
        self.0.send_ids(&[to], &self.packet(kind, body), false) > 0
    }
    /// Birden çok kişiye gönderir; gönderilebilen kişi sayısını döner.
    pub fn send_many(&self, to: &[u64], kind: u8, body: &[u8]) -> usize {
        if to.is_empty() {
            return 0;
        }
        self.0.send_ids(to, &self.packet(kind, body), false)
    }
    /// Görüntüyü yalnızca doğrudan yolu olan kişilere gönderir (aktarıcı üzerinden değil). Gönderilen kişi sayısı.
    pub fn send_many_direct(&self, to: &[u64], kind: u8, body: &[u8]) -> usize {
        if to.is_empty() {
            return 0;
        }
        self.0.goruntu_an.store(self.0.now_ms().max(1), Ordering::Relaxed);
        self.0.send_ids(to, &self.packet(kind, body), true)
    }
    /// Bu kişiyle doğrudan (aktarıcısız) bağlı mıyız?
    pub fn is_direct(&self, id: u64) -> bool {
        let now = self.0.now_ms();
        self.0.peers.lock().unwrap().iter().any(|p| p.id == id && p.yol_ok(now))
    }
    /// Sesimiz birine (yedek kopyaya rağmen) bozuk ulaşıyor mu? Yayın bu sırada hattı zorlamamalı.
    pub fn sesim_bozuk(&self) -> bool {
        let now = self.0.now_ms();
        self.0.peers.lock().unwrap().iter().any(|p| p.ek_gerek(now))
    }
    /// Şu an bağlı (son 3 saniyede paket gelmiş) kişiler. Yankı testinde kendimiz de dahil.
    pub fn peers(&self) -> Vec<NetPeer> {
        let now = self.0.now_ms();
        self.0
            .peers
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.alive(now))
            .map(|p| NetPeer { id: p.id, name: p.display(), rtt_ms: p.rtt })
            .collect()
    }
    pub fn peer_name(&self, id: u64) -> Option<String> {
        self.0.peers.lock().unwrap().iter().find(|p| p.id == id).map(|p| p.display())
    }
    pub fn rtt_ms(&self, id: u64) -> Option<u32> {
        self.0.peers.lock().unwrap().iter().find(|p| p.id == id).map(|p| p.rtt)
    }
}

pub struct Engine {
    shared: Arc<Shared>,
    handles: Mutex<Vec<JoinHandle<()>>>,
    pub devices: DeviceInfo,
    pub local_port: u16,
}

impl Engine {
    /// Görüşmeyi başlatır.
    pub fn start(socket: UdpSocket, session: Session, cfg: Config, events: EventSink) -> Result<Engine, String> {
        let local_port = socket.local_addr().map(|a| a.port()).unwrap_or(0);
        drain_socket(&socket);
        // Görüntü ve dosya aktarımında saniyede binlerce paket gelir: alma tamponunu büyüt.
        // Gönderme tamponu ise küçük kalmalı: ses paketleri görüntü paketlerinin arkasında
        // işletim sisteminin kuyruğunda beklemesin (görüntü zaten uygulamada hızı ayarlanarak gönderilir).
        {
            let s = socket2::SockRef::from(&socket);
            let _ = s.set_recv_buffer_size(8 << 20);
            let _ = s.set_send_buffer_size(256 << 10);
        }
        let my_id = random_id(&socket);
        let socket_clone = socket.try_clone().map_err(|e| e.to_string())?;
        let room_key: Option<[u8; 32]> = match &session.security {
            Security::Plain => None,
            Security::Password(p) if p.is_empty() => None,
            Security::Password(p) => Some(crate::crypto::stretch(p, if cfg.ghost { "g50-kod-v2:ghost" } else { "g50-kod-v2:normal" }, cfg.ghost)),
            Security::RoomKey(k) => Some(*k),
        };
        let crypto = room_key.map(|k| Mutex::new(Keyring::new(&k, cfg.ghost, cfg.echo_test)));
        let room_mode = matches!(session.security, Security::RoomKey(_)) || crypto.is_some();
        if let (Some(y), Some(c)) = (&cfg.yonet, &crypto) {
            y.basla(my_id, c.lock().unwrap().public());
        }
        let shared = Arc::new(Shared {
            socket,
            my_id,
            my_name: clip_name(&session.name, 40),
            crypto,
            room_mode,
            echo_test: cfg.echo_test,
            ghost: cfg.ghost,
            surekli: cfg.surekli,
            jitter_ms: cfg.jitter_ms,
            peers: Mutex::new(Vec::new()),
            targets: Mutex::new(session.targets.clone()),
            allowed: session.targets.clone(),
            departed: Mutex::new(Vec::new()),
            dis_adres: Mutex::new(None),
            ag_degisti: AtomicBool::new(false),
            full_warned: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            muted_an: AtomicU64::new(0),
            oda_sustur: AtomicBool::new(false),
            yonet: cfg.yonet.clone(),
            ses_an: AtomicU64::new(0),
            goruntu_an: AtomicU64::new(0),
            yalniz_mikrofon: cfg.yalniz_mikrofon,
            uyusun: [AtomicBool::new(false), AtomicBool::new(cfg.yalniz_mikrofon)],
            uyuyor: [AtomicBool::new(false), AtomicBool::new(cfg.yalniz_mikrofon)],
            cihaz_is: Default::default(),
            running: AtomicBool::new(true),
            biri_geldi: AtomicBool::new(false),
            biri_cikti: AtomicBool::new(false),
            first_rx_ms: AtomicU64::new(0),
            loss_pct: cfg.loss_pct.min(90),
            rng: AtomicU64::new(0x9E37_79B9_7F4A_7C15 ^ my_id),
            start: Instant::now(),
            volume: AtomicU32::new(cfg.volume.clamp(0.0, 8.0).to_bits()),
            mic_level_db: AtomicU32::new(f32::NAN.to_bits()),
            agc_gain_db: AtomicU32::new(0f32.to_bits()),
            mic_now: AtomicU32::new(0f32.to_bits()),
            speaker_now: AtomicU32::new(0f32.to_bits()),
            underruns_base: audio::UNDERRUNS.load(Ordering::Relaxed),
            events,
            kayit: Mutex::new(None),
            kayitta: AtomicBool::new(false),
            voice: Mutex::new(cfg.voice),
            voice_dirty: AtomicBool::new(false),
            ai: Mutex::new(cfg.ai.clone()),
            ai_dirty: AtomicBool::new(false),
            ai_gosterge: Default::default(),
            ses: Mutex::new(CanliSes { bitrate_kbps: cfg.bitrate_kbps, denoise: cfg.denoise, agc: cfg.agc }),
            ses_dirty: AtomicBool::new(false),
            cihaz_iste: Mutex::new((None, None)),
            cihaz_secili: Mutex::new((cfg.input_device.clone(), cfg.output_device.clone())),
            cihaz_adlari: Mutex::new((String::new(), String::new())),
            handlers: std::sync::RwLock::new(HashMap::new()),
            relay_budget: Mutex::new(HashMap::new()),
            hizlar: [AtomicU32::new(0), AtomicU32::new(0)],
            hop_acilis: AtomicU32::new(0),
            shaper: (cfg.shaper_kbps > 0 || cfg.virtual_net.is_some())
                .then(|| Shaper::start(&socket_clone, cfg.shaper_kbps, cfg.shaper_queue_ms, cfg.virtual_net.clone())),
        });

        let mut enc = Encoder::new(if cfg.ghost { cfg.bitrate_kbps.min(48) } else { cfg.bitrate_kbps })?;
        if cfg.ghost {
            // Ghost: her ses paketi aynı boyutta (bit hızı 48 kbps ile sınırlı: Tor hattı ve sabit hızlı dolgu için)
            enc.set_cbr();
        }

        // Ses akışları her platformda iş parçacıkları arası taşınamadığı için
        // kendi iş parçacığında açılır ve motor durana kadar orada yaşar.
        let (in_prod, in_cons) = HeapRb::<f32>::new(192_000).split();
        let (out_prod, out_cons) = HeapRb::<f32>::new(384_000).split(); // stereo
        // Yankı engelleme için: hoparlöre verilen ses (4 sn) ve iki cihazın geri çağırma zamanları (~10 sn).
        // Yankı testinde kendi sesimiz hoparlörden gelir, onu silmek istemeyiz.
        let aec = cfg.aec && !cfg.echo_test;
        let (ref_prod, ref_cons) = HeapRb::<f32>::new(if aec { 384_000 } else { 2 }).split();
        let (hd_prod, hd_cons) = HeapRb::<yanki::Damga>::new(1024).split();
        let (md_prod, md_cons) = HeapRb::<yanki::Damga>::new(1024).split();
        let zil: [Arc<audio::Zil>; 2] = Default::default();
        let giris = audio::Giris { ses: in_prod, damga: aec.then_some(md_prod), zil: zil[0].clone() };
        let cikis = audio::Cikis { ses: out_cons, dinleme: aec.then_some(audio::Dinleme { ses: ref_prod, damga: hd_prod }), zil: zil[1].clone() };
        let [mik_zil, hop_zil] = zil;
        let (tx, rx) = mpsc::sync_channel::<Result<DeviceInfo, String>>(1);
        let mut handles = Vec::new();
        {
            let s = shared.clone();
            let (inp, outp) = (cfg.input_device.clone(), cfg.output_device.clone());
            let (vio, vst) = (cfg.virtual_io.clone(), cfg.virtual_stereo.clone());
            handles.push(spawn_named("mokoko-cihaz", move || match vio {
                Some(v) => virtual_device_loop(s, v, vst, giris, cikis, tx),
                None => device_loop(s, inp, outp, giris, cikis, tx),
            }));
        }
        let devices = match rx.recv() {
            Ok(Ok(info)) => info,
            Ok(Err(e)) => {
                shared.running.store(false, Ordering::Relaxed);
                return Err(e);
            }
            Err(_) => return Err("Ses cihazları açılamadı".into()),
        };
        *shared.cihaz_adlari.lock().unwrap() = (devices.input_name.clone(), devices.output_name.clone());

        {
            let s = shared.clone();
            handles.push(spawn_named("mokoko-alici", move || receiver_loop(s)));
        }
        {
            let s = shared.clone();
            let (rate, dn, ag) = (devices.input_rate, cfg.denoise, cfg.agc);
            let es = aec.then(|| yanki::Esitleyici::new(ref_cons, hd_cons, devices.output_rate, md_cons, rate));
            handles.push(spawn_named("mokoko-mikrofon", move || capture_loop(s, in_cons, mik_zil, rate, enc, dn, ag, es)));
        }
        if !cfg.yalniz_mikrofon {
            let s = shared.clone();
            let rate = devices.output_rate;
            handles.push(spawn_named("mokoko-hoparlor", move || playout_loop(s, out_prod, hop_zil, rate)));
        }
        {
            let s = shared.clone();
            handles.push(spawn_named("mokoko-ping", move || ping_loop(s)));
        }

        Ok(Engine { shared, handles: Mutex::new(handles), devices, local_port })
    }

    /// Modüller için ağ erişimi.
    pub fn net(&self) -> Net {
        Net(self.shared.clone())
    }

    /// Bir kişinin yayın sesinin düzeyi (0..3).
    pub fn set_stream_volume(&self, id: u64, v: f32) {
        if let Some(p) = self.shared.peers.lock().unwrap().iter_mut().find(|p| p.id == id) {
            p.stream_volume = v.clamp(0.0, 3.0);
        }
    }

    /// Bu oturumun kimliği (buluşma duyurularında kullanılır).
    pub fn my_id(&self) -> u64 {
        self.shared.my_id
    }

    /// Görüşmeye özel geçici açık anahtarımız
    pub fn dh_pub(&self) -> Option<[u8; 32]> {
        Some(self.shared.crypto.as_ref()?.lock().unwrap().public())
    }

    /// Bağlı olan ya da bağlanılmaya çalışılan herkes
    pub(crate) fn kimler(&self) -> Vec<u64> {
        self.shared.peers.lock().unwrap().iter().map(|p| p.id).collect()
    }

    /// Bu adresteki kişi görüşmede mi? (Ghost: Tor köprüsünün yerel adresleri)
    pub fn adres_var(&self, a: SocketAddr) -> bool {
        self.shared.peers.lock().unwrap().iter().any(|p| p.addr == Some(a))
    }

    /// Odayı kuranın susturdukları (biz de olabiliriz)
    pub(crate) fn sustur_uygula(&self) {
        let s = &self.shared;
        let Some(k) = s.yonet.as_ref().map(|y| y.kapi()) else { return };
        s.oda_sustur.store(k.sustu(s.my_id), Ordering::Relaxed);
        s.peers.lock().unwrap().iter_mut().for_each(|p| p.susturuldu = k.sustu(p.id));
    }

    /// Kurulan odanın durumu değişti: içeride olmayanlar bırakılır, anahtarları unutulur.
    pub(crate) fn kapi_uygula(&self) {
        let s = &self.shared;
        let Some(k) = s.yonet.as_ref().map(|y| y.kapi()) else { return };
        self.sustur_uygula();
        let mut disari = Vec::new();
        s.peers.lock().unwrap().retain_mut(|p| {
            let kalir = k.icerde(p.id);
            if !kalir {
                disari.push((p.id, p.display(), p.joined, p.dh_pub));
            }
            kalir
        });
        if disari.is_empty() {
            return;
        }
        if let Some(c) = &s.crypto {
            let mut c = c.lock().unwrap();
            disari.iter().filter_map(|d| d.3).for_each(|pk| c.unut(&pk));
            c.yenile();
        }
        for (id, name, ..) in disari.into_iter().filter(|d| d.2) {
            (s.events)(Event::PeerLeft { id, name });
        }
    }

    /// Buluşma sunucusundan gelen bilgi: `id` kimlikli kişi şu adreslerde olabilir.
    pub fn add_hint(&self, id: u64, name: &str, addrs: &[SocketAddr]) {
        let s = &self.shared;
        if id == s.my_id || s.yonet.as_ref().is_some_and(|y| !y.girebilir(id, None)) {
            return;
        }
        let now = s.now_ms().max(1);
        let mut peers = s.peers.lock().unwrap();
        let i = match peers.iter().position(|p| p.id == id) {
            Some(i) => i,
            None => {
                if peers.len() + 1 >= MAX_PEOPLE {
                    return;
                }
                peers.push(s.yeni_kisi(id, now));
                s.biri_geldi.store(true, Ordering::Relaxed);
                peers.len() - 1
            }
        };
        let p = &mut peers[i];
        p.hint = now;
        let name = clip_name(name, 40);
        if !name.is_empty() {
            p.name = name;
        }
        for a in addrs {
            if !p.candidates.contains(a) {
                if p.candidates.len() >= 8 {
                    p.candidates.remove(0); // ağ değiştirdikçe adresleri birikir: en eskisi gider
                }
                p.candidates.push(*a);
            }
        }
    }

    /// Modemdeki eşlemeyi canlı tutar ve internetten görünen adresi izler (oda duyurusu için).
    pub fn dis_adres_izle(&self, sunucu: SocketAddr, adres: Option<SocketAddr>) {
        *self.shared.dis_adres.lock().unwrap() = Some(DisAdres { sunucu, istek: [0; 12], adres });
    }

    /// Bilinen son dış adres
    pub fn dis_adres(&self) -> Option<SocketAddr> {
        self.shared.dis_adres.lock().unwrap().as_ref()?.adres
    }

    /// Ağ değişti (Wi-Fi ↔ mobil veri): dış adres hemen yeniden sorulur.
    pub fn ag_degisti(&self) {
        self.shared.ag_degisti.store(true, Ordering::Relaxed);
    }

    /// Bu adrese de ping at (Ghost modunda Tor köprüsünün yerel adresleri). Yanıt gelince kişi bulunur.
    pub fn add_target(&self, addr: SocketAddr) {
        let mut t = self.shared.targets.lock().unwrap();
        if !t.contains(&addr) {
            t.push(addr);
        }
    }

    /// Artık geçersiz yerel adres (köprüdeki kişi ayrıldı).
    pub fn remove_target(&self, addr: SocketAddr) {
        self.shared.targets.lock().unwrap().retain(|a| *a != addr);
    }

    /// Kişi çıktığını kendisi bildirdi (şifreli duyurusuyla; `drop_hint`'i buluşma sunucusu uydurabilir).
    pub fn cikti(&self, id: u64) {
        let s = &self.shared;
        if id != s.my_id {
            s.biri_cikti.store(true, Ordering::Relaxed);
            s.departed.lock().unwrap().push((id, s.now_ms()));
            self.cikar(id, true);
        }
    }

    /// Buluşma sunucusu kişinin ayrıldığını bildirdi.
    pub fn drop_hint(&self, id: u64) {
        self.cikar(id, false);
    }

    /// `kesin` değilse bağlı olan kişi kalır.
    fn cikar(&self, id: u64, kesin: bool) {
        let s = &self.shared;
        let mut peers = s.peers.lock().unwrap();
        if let Some(i) = peers.iter().position(|p| p.id == id && (kesin || !p.alive(s.now_ms()))) {
            let p = peers.remove(i);
            if p.joined {
                (s.events)(Event::PeerLeft { id: p.id, name: p.display() });
            }
        }
    }

    /// Odadaki (bilinen) diğer kişi sayısı.
    #[cfg(test)]
    pub(crate) fn peer_count(&self) -> usize {
        self.shared.peers.lock().unwrap().iter().filter(|p| p.id != self.shared.my_id).count()
    }

    /// Tek bir kişinin ses düzeyi (0 = sustur, 1 = normal, en fazla 3).
    pub fn set_peer_volume(&self, id: u64, v: f32) {
        if let Some(p) = self.shared.peers.lock().unwrap().iter_mut().find(|p| p.id == id) {
            p.volume = v.clamp(0.0, 3.0);
        }
    }

    pub fn set_muted(&self, m: bool) {
        let s = &self.shared;
        if s.muted.swap(m, Ordering::Relaxed) != m {
            s.muted_an.store(s.now_ms(), Ordering::Relaxed);
            if !m {
                s.uyusun(MIK, false);
            }
        }
    }
    pub fn muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    // ── Sesli mesaj ─────────────────────────────────────────────────────────

    /// Sesli mesaj kaydına başlar. Kayıt sürdükçe görüşmedekiler bizi duymaz.
    pub fn kayit_basla(&self) -> Result<(), String> {
        let s = &self.shared;
        *s.kayit.lock().unwrap() = Some(Kaydedici::new()?);
        s.kayitta.store(true, Ordering::Relaxed);
        s.uyusun(MIK, false);
        Ok(())
    }
    /// Kaydın süresi (ms) ve ses düzeyi
    pub fn kayit_durum(&self) -> Option<(u32, f32)> {
        self.shared.kayit.lock().unwrap().as_ref().map(|k| (k.ms(), k.seviye()))
    }
    /// Kaydı bitirir (`None`: çok kısa ya da kayıt yok).
    pub fn kayit_bitir(&self) -> Option<Sesli> {
        let k = self.shared.kayit.lock().unwrap().take();
        self.shared.kayitta.store(false, Ordering::Relaxed);
        k?.bitir()
    }

    pub fn set_volume(&self, v: f32) {
        store_f32(&self.shared.volume, v.clamp(0.0, 8.0));
    }
    pub fn volume(&self) -> f32 {
        load_f32(&self.shared.volume)
    }
    /// Mikrofonu ve hoparlörü görüşmeyi kesmeden değiştirir (`None`: Windows varsayılanı). Yalnızca öncekinden
    /// farklı olan yeniden açılır; açılamazsa eskisi kalır ve uyarı gelir.
    pub fn set_cihaz(&self, giris: Option<String>, cikis: Option<String>) {
        let mut secili = self.shared.cihaz_secili.lock().unwrap();
        let mut c = self.shared.cihaz_iste.lock().unwrap();
        if secili.0 != giris {
            c.0 = Some(giris.clone());
        }
        if secili.1 != cikis {
            c.1 = Some(cikis.clone());
        }
        *secili = (giris, cikis);
        self.shared.cihaz_uyandir();
    }
    /// Açık mikrofon ve hoparlörün adı
    pub fn cihaz_adlari(&self) -> (String, String) {
        self.shared.cihaz_adlari.lock().unwrap().clone()
    }
    /// Ses kalitesi, gürültü bastırma ve otomatik yükseltme; bir sonraki karede uygulanır.
    /// Ghost'ta bit hızı değişmez (her paket aynı boyutta kalmalı).
    pub fn set_ses(&self, mut v: CanliSes) {
        let mut s = self.shared.ses.lock().unwrap();
        if self.shared.ghost {
            v.bitrate_kbps = s.bitrate_kbps;
        }
        v.bitrate_kbps = v.bitrate_kbps.clamp(6, 256);
        if *s != v {
            *s = v;
            self.shared.ses_dirty.store(true, Ordering::Release);
        }
    }
    /// Ses efektini değiştirir; yumuşak geçişle bir sonraki karede uygulanır.
    pub fn set_voice(&self, v: VoiceSettings) {
        *self.shared.voice.lock().unwrap() = v;
        self.shared.voice_dirty.store(true, Ordering::Release);
    }
    /// Yapay zekâ sesini açar, değiştirir ya da kapatır.
    pub fn set_ai(&self, v: Option<AiSes>) {
        let mut a = self.shared.ai.lock().unwrap();
        // Açılamamış ses yeniden seçilirse bir daha denenir.
        if *a != v || self.ai_durum() == AiDurum::Hata {
            *a = v;
            self.shared.ai_dirty.store(true, Ordering::Release);
        }
    }
    pub fn ai_durum(&self) -> AiDurum {
        self.shared.ai_gosterge.durum()
    }
    pub fn voice(&self) -> VoiceSettings {
        *self.shared.voice.lock().unwrap()
    }
    pub fn is_running(&self) -> bool {
        self.shared.running.load(Ordering::Relaxed)
    }
    pub fn encrypted(&self) -> bool {
        self.shared.crypto.is_some()
    }

    pub fn stats(&self) -> Stats {
        let s = &self.shared;
        let now = s.now_ms();
        let mic = load_f32(&s.mic_level_db);
        let first = s.first_rx_ms.load(Ordering::Relaxed);
        let peers = s.peers.lock().unwrap();
        let mut st = Stats {
            never_connected: first == 0,
            biri_geldi: s.biri_geldi.load(Ordering::Relaxed),
            biri_cikti: s.biri_cikti.load(Ordering::Relaxed),
            underruns: audio::UNDERRUNS.load(Ordering::Relaxed).saturating_sub(s.underruns_base),
            mic_level_db: (!mic.is_nan()).then_some(mic),
            agc_gain_db: load_f32(&s.agc_gain_db),
            volume: load_f32(&s.volume),
            muted: s.muted.load(Ordering::Relaxed),
            mic_now: load_f32(&s.mic_now),
            speaker_now: load_f32(&s.speaker_now),
            encrypted: s.crypto.is_some(),
            uptime_ms: now,
            connected_ms: if first == 0 { 0 } else { now.saturating_sub(first) },
            ..Default::default()
        };
        let (mut n, mut rtt, mut loss) = (0u32, 0u32, 0f64);
        for p in peers.iter() {
            let alive = p.alive(now);
            let state = if !alive {
                if p.last_any == 0 { PeerState::Connecting } else { PeerState::Lost }
            } else if p.yol_ok(now) {
                PeerState::Direct
            } else {
                PeerState::Relayed
            };
            let via = (state == PeerState::Relayed)
                .then(|| p.relay.and_then(|r| peers.iter().find(|q| q.id == r)).map(|q| q.display()))
                .flatten();
            if alive {
                n += 1;
                rtt += p.rtt;
                loss += p.jitter.loss_pct();
                st.recovered += p.jitter.recovered;
                st.concealed += p.jitter.concealed();
                st.late += p.jitter.late;
                st.buffer_ms = st.buffer_ms.max(p.jitter.depth_ms());
                st.target_ms = st.target_ms.max(p.jitter.target_ms());
                if st.peer.is_none() {
                    st.peer = p.addr;
                }
            }
            st.peers.push(PeerStats {
                id: p.id,
                name: p.display(),
                state,
                via,
                addr: p.addr,
                rtt_ms: p.rtt,
                loss_pct: p.jitter.loss_pct(),
                level: p.level,
                volume: p.volume,
                safety: p.safety.clone(),
                susturuldu: p.susturuldu,
            });
        }
        if st.peer.is_none() {
            st.peer = peers.first().and_then(|p| p.addr.or(p.candidates.first().copied()));
        }
        if st.peer.is_none() {
            st.peer = s.targets.lock().unwrap().first().copied();
        }
        st.connected = n > 0;
        if n > 0 {
            st.rtt_ms = rtt / n;
            st.loss_pct = loss / n as f64;
        }
        st
    }

    /// Görüşmeyi bitirir: tüm iş parçacıklarını ve ses cihazlarını kapatır, sonra herkese "ayrıldım" der
    /// (önce durdurulur ki "ayrıldım"dan sonra yola çıkan bir ses paketi bizi geri eklemesin).
    pub fn stop(&self) {
        let s = &self.shared;
        let was_running = s.running.swap(false, Ordering::Relaxed);
        let handles: Vec<_> = self.handles.lock().unwrap().drain(..).collect();
        for h in &handles {
            h.thread().unpark();
        }
        // Paket bekleyen iş parçacığı da hemen çıksın.
        if let Ok(mut a) = self.shared.socket.local_addr() {
            a.set_ip(if a.is_ipv4() { std::net::Ipv4Addr::LOCALHOST.into() } else { std::net::Ipv6Addr::LOCALHOST.into() });
            let _ = self.shared.socket.send_to(&[0], a);
        }
        for h in handles {
            let _ = h.join();
        }
        if was_running {
            let now = s.now_ms();
            let bye = header(KIND_BYE, s.my_id);
            let peers = s.peers.lock().unwrap();
            for _ in 0..2 {
                for p in peers.iter().filter(|p| p.id != s.my_id) {
                    s.send_peer(&peers, p, &bye, now);
                }
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Görüşme başlamadan önce sokette birikmiş paketleri atar. Aksi halde, aynı porta önceki bir
/// görüşmeden kalan (aynı parolayla şifrelenmiş, dolayısıyla geçerli görünen) paketler eski kişiyi
/// yeni görüşmeye katabiliyordu. Karşı taraf sürekli paket gönderdiği için yeni görüşmede kaybolan olmaz.
fn drain_socket(socket: &UdpSocket) {
    if socket.set_nonblocking(true).is_err() {
        return;
    }
    let mut junk = [0u8; 2048];
    for _ in 0..10_000 {
        match socket.recv_from(&mut junk) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(_) => {} // ör. Windows'ta ICMP "ulaşılamıyor" bildirimi: atla, devam et
        }
    }
    let _ = socket.set_nonblocking(false);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
}

/// Adlı iş parçacığı (Görev Yöneticisi / hata ayıklayıcıda görünür).
fn spawn_named<F: FnOnce() + Send + 'static>(name: &str, f: F) -> JoinHandle<()> {
    thread::Builder::new().name(name.into()).spawn(f).expect("iş parçacığı açılamadı")
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Kopan ses cihazı bu aralıkla yeniden açılır.
const YENIDEN_AC: Duration = Duration::from_millis(if cfg!(target_os = "android") { 300 } else { 700 });
/// Telefonda bu kadar süre susturulan mikrofon kapatılır (`SUS_SONRA`dan uzun: o ana dek sessizlik yollanır)
const MIK_UYKU_MS: u64 = 12_000;
/// Telefonda bu kadar süre kimse konuşmazsa hoparlör kapatılır. (Karşıdakiler zaten 10 sn sustuktan sonra ses paketi
/// yollamayı bırakır.) Gelen ilk paket onu açar. Biz konuşurken kapanmaz: açılışı kendi sesimizi bölmesin.
const HOP_UYKU_MS: u64 = 5_000;
const MIK: usize = 0;
const HOP: usize = 1;

/// Gerçek ses kartı: akışları aç, motor durana kadar tut.
fn device_loop(
    s: Arc<Shared>,
    inp: Option<String>,
    outp: Option<String>,
    giris: audio::Giris,
    cikis: audio::Cikis,
    tx: mpsc::SyncSender<Result<DeviceInfo, String>>,
) {
    let _ = s.cihaz_is.set(thread::current());
    let ziller = [giris.zil.clone(), cikis.zil.clone()];
    let (giris_uc, cikis_uc) = (audio::uc(giris), audio::uc(cikis));
    let koptu = [audio::Koptu::bekleyen(), audio::Koptu::bekleyen()];
    let giris = |ad: Option<&str>| {
        koptu[0].sil();
        let (is, r, ad) = audio::start_input(ad, giris_uc.clone(), koptu[0].clone())?;
        is.play()?;
        s.hizlar[0].store(r, Ordering::Relaxed);
        Ok::<_, String>((is, r, ad))
    };
    let cikis = |ad: Option<&str>| {
        koptu[1].sil();
        if let Ok(mut c) = cikis_uc.lock() {
            ringbuf::traits::Consumer::clear(&mut c.ses); // önceki akışta çalınamadan kalan parça
        }
        let (os, r, ad) = audio::start_output(ad, cikis_uc.clone(), koptu[1].clone())?;
        os.play()?;
        s.hizlar[1].store(r, Ordering::Relaxed);
        s.hop_acilis.fetch_add(1, Ordering::SeqCst);
        Ok::<_, String>((os, r, ad))
    };
    let opened = (|| {
        let (is, ir, iname) = audio::israrla(|| giris(inp.as_deref()))?;
        if s.yalniz_mikrofon {
            return Ok((is, None, DeviceInfo { input_name: iname, input_rate: ir, output_name: String::new(), output_rate: SAMPLE_RATE }));
        }
        let (os, or, oname) = audio::israrla(|| cikis(outp.as_deref()))?;
        Ok((is, Some(os), DeviceInfo { input_name: iname, input_rate: ir, output_name: oname, output_rate: or }))
    })();
    let (mut inp, mut outp) = (inp, outp);
    match opened {
        Ok((is, os, info)) => {
            let _ = tx.send(Ok(info));
            let (mut is, mut os) = (Some(is), os);
            let mut dene = Instant::now();
            loop {
                // İş çıkınca uyandırılır: başka cihaz seçildi, cihaz koptu, uyuyacak ya da uyanacak, görüşme bitti.
                if koptu.iter().any(|k| k.var()) {
                    thread::park_timeout(YENIDEN_AC.saturating_sub(dene.elapsed()));
                } else {
                    thread::park();
                }
                if !s.running.load(Ordering::Relaxed) {
                    break;
                }
                for i in [HOP, MIK] {
                    let uyusun = s.uyusun[i].load(Ordering::SeqCst);
                    if uyusun == s.uyuyor[i].load(Ordering::SeqCst) {
                        continue;
                    }
                    let akis = if i == MIK { &mut is } else { &mut os };
                    *akis = None;
                    koptu[i].sil();
                    if !uyusun {
                        let ac = || if i == MIK { giris(inp.as_deref()).or_else(|_| giris(None)) } else { cikis(outp.as_deref()).or_else(|_| cikis(None)) };
                        match ac() {
                            Ok(x) => *akis = Some(x.0),
                            Err(e) => {
                                if i == MIK {
                                    (s.events)(Event::Warning(format!("Mikrofon açılamadı: {e}")));
                                }
                                koptu[i].ver(); // birazdan yeniden denenir
                            }
                        }
                    }
                    s.uyuyor[i].store(uyusun, Ordering::SeqCst);
                    ziller[i].uyandir();
                }
                // Kullanıcı görüşmede başka cihaz seçti: yenisi açılırsa eskisi kapanır, açılamazsa eskisi kalır.
                let (yeni_g, yeni_c) = std::mem::take(&mut *s.cihaz_iste.lock().unwrap());
                if let Some(ad) = yeni_g {
                    let eski = is.take();
                    drop(eski); // aynı cihaz bazı sürücülerde iki kez açılamaz
                    match giris(ad.as_deref()) {
                        Ok((x, _, adi)) => {
                            is = Some(x);
                            inp = ad;
                            s.cihaz_adlari.lock().unwrap().0 = adi;
                        }
                        Err(e) => {
                            (s.events)(Event::Warning(format!("Mikrofon açılamadı: {e}")));
                            is = giris(inp.as_deref()).or_else(|_| giris(None)).ok().map(|x| x.0);
                        }
                    }
                }
                if let Some(ad) = yeni_c.filter(|_| !s.yalniz_mikrofon) {
                    drop(os.take());
                    match cikis(ad.as_deref()) {
                        Ok((x, _, adi)) => {
                            os = Some(x);
                            outp = ad;
                            s.cihaz_adlari.lock().unwrap().1 = adi;
                        }
                        Err(e) => {
                            (s.events)(Event::Warning(format!("Hoparlör açılamadı: {e}")));
                            os = cikis(outp.as_deref()).or_else(|_| cikis(None)).ok().map(|x| x.0);
                        }
                    }
                }
                // Cihaz koptu (kulaklık çıkarıldı, sürücü yeniden başladı, Bluetooth kesildi): görüşme susup kalmasın.
                // Aynı cihaz dönmediyse Windows'un varsayılanı açılır.
                if koptu.iter().any(|k| k.var()) && dene.elapsed() >= YENIDEN_AC {
                    dene = Instant::now();
                    if koptu[0].var() {
                        is = None;
                        match giris(inp.as_deref()).or_else(|_| giris(None)) {
                            Ok(x) => is = Some(x.0),
                            Err(_) => koptu[0].ver(),
                        }
                    }
                    if koptu[1].var() {
                        os = None;
                        match cikis(outp.as_deref()).or_else(|_| cikis(None)) {
                            Ok(x) => os = Some(x.0),
                            Err(_) => koptu[1].ver(),
                        }
                    }
                }
            }
            drop(is);
            drop(os);
        }
        Err(e) => {
            let _ = tx.send(Err(e));
        }
    }
}

/// Testler için sanal ses kartı: 10 ms'de bir 480 örnek üretir / tüketir.
fn virtual_device_loop(
    s: Arc<Shared>,
    v: VirtualIo,
    stereo: Option<Arc<Mutex<Vec<f32>>>>,
    mut giris: audio::Giris,
    mut cikis: audio::Cikis,
    tx: mpsc::SyncSender<Result<DeviceInfo, String>>,
) {
    let _ = tx.send(Ok(DeviceInfo {
        input_name: "sanal".into(),
        input_rate: SAMPLE_RATE,
        output_name: "sanal".into(),
        output_rate: SAMPLE_RATE,
    }));
    let mut buf = [0f32; 480];
    let mut cift = [0f32; 960];
    let t0 = Instant::now();
    let mut k = 0u64;
    while s.running.load(Ordering::Relaxed) {
        (v.input.lock().unwrap())(&mut buf);
        giris.ver(&buf, Instant::now());
        audio::Kaynak::al(&mut cikis, &mut cift);
        v.output.lock().unwrap().extend(cift.chunks(2).map(|c| (c[0] + c[1]) * 0.5));
        if let Some(s) = &stereo {
            s.lock().unwrap().extend_from_slice(&cift);
        }
        k += 1;
        if let Some(d) = (t0 + Duration::from_millis(10 * k)).checked_duration_since(Instant::now()) {
            thread::sleep(d);
        }
    }
}

/// Gürültünün en fazla kısılacağı miktar (dB). Sonsuz bastırma sessizlikte "vakum" hissi verir.
const NOISE_ATTEN_DB: f32 = 60.0;

/// Mikrofon → 48 kHz → yankı engelleme → gürültü bastırma (DeepFilterNet3) → AGC → Opus → herkese
fn capture_loop(
    s: Arc<Shared>,
    mut cons: ringbuf::HeapCons<f32>,
    zil: Arc<audio::Zil>,
    in_rate: u32,
    mut enc: Encoder,
    denoise: bool,
    use_agc: bool,
    mut es: Option<yanki::Esitleyici>,
) {
    let _oncelik = crate::oncelik::ses();
    let mut agc = use_agc.then(Agc::new);
    let mut voice = VoiceChanger::new(*s.voice.lock().unwrap());
    let ai_ac = || s.ai.lock().unwrap().clone().map(|v| AiStream::start(v, s.ai_gosterge.clone()));
    let mut ai = ai_ac();
    let mut rs = Resampler::new(in_rate, SAMPLE_RATE);
    let mut raw = vec![0f32; 4096];
    let mut pcm48: Vec<f32> = Vec::with_capacity(FRAME * 4);
    let mut dfn = denoise.then(|| crate::denoise::Uyuyan::new(NOISE_ATTEN_DB));
    // Gürültü bastırma kapalıyken AGC'nin konuşma algılaması için (açıkken modelin kendi tahmini kullanılır)
    let mut rnnoise = None;
    let mut aec = yanki::Yanki::new();
    let mut hop = [[0f32; yanki::ADIM]; 2];
    let mut frame = [0f32; FRAME];
    let mut opus_buf = [0u8; 1500];
    let mut seq: u32 = 0;
    let mut prev: Vec<u8> = Vec::with_capacity(1500);
    // Son birkaç paket (ek kopya için)
    let mut eskiler: std::collections::VecDeque<Vec<u8>> = Default::default();
    // Art arda sessiz kare sayısı
    let mut sessiz = 0u32;
    // Mikrofon ya da hoparlör kapalıydı: yankı için ikisinin zamanı baştan eşlenmeli
    let mut uyudu = false;
    let mut hizlar = [in_rate, 0];

    while s.running.load(Ordering::Relaxed) {
        let h = [0, 1].map(|i| s.hizlar[i].load(Ordering::Relaxed));
        if h != hizlar && h[0] > 0 && h[1] > 0 {
            if h[0] != hizlar[0] {
                rs = Resampler::new(h[0], SAMPLE_RATE);
            }
            if let Some(es) = es.as_mut() {
                es.hizlar(h[1], h[0]);
            }
            hizlar = h;
        }
        let n = cons.pop_slice(&mut raw);
        if n == 0 {
            if s.uyuyor[MIK].load(Ordering::SeqCst) {
                uyudu = true;
                thread::park(); // mikrofon yeniden açılınca ya da görüşme bitince uyandırılır
                continue;
            }
            // Bir kareyi tamamlayacak kadar ses birikene dek uyu.
            let eksik = ((FRAME - pcm48.len()) * hizlar[0] as usize).div_ceil(SAMPLE_RATE as usize);
            zil.bekle(eksik, || cons.occupied_len() >= eksik);
            continue;
        }
        rs.process(&raw[..n], &mut pcm48);

        while pcm48.len() >= FRAME {
            frame.copy_from_slice(&pcm48[..FRAME]);
            pcm48.drain(..FRAME);

            // Mikrofon kapalıyken de sürer: açılınca yankı yolu öğrenilmiş olsun.
            let mut yankili = [false; FRAME / yanki::ADIM];
            if let Some(es) = es.as_mut() {
                let kapali = s.uyuyor[HOP].load(Ordering::SeqCst);
                if kapali {
                    hop = [[0.0; yanki::ADIM]; 2];
                } else if uyudu {
                    es.yeniden();
                }
                uyudu = kapali;
                for (b, y) in frame.chunks_exact_mut(yanki::ADIM).zip(yankili.iter_mut()) {
                    if !kapali {
                        es.al(&mut hop);
                        if !es.belli() && sessiz > SUS_SONRA {
                            b.fill(0.0); // hoparlör yeni açıldı, yankının yeri 0,2 sn'de bulunur: o ana dek sızmasın
                        }
                    }
                    aec.isle(b.try_into().unwrap(), &hop);
                    *y = aec.yanki_baskin();
                }
            }

            // Önce AI: kapanırken ondan önce ayarlanmış efekt aynı karede devreye girer, gerçek ses sızmaz.
            if s.ai_dirty.swap(false, Ordering::Acquire) {
                let yeni = s.ai.lock().unwrap().clone();
                if !ai.as_mut().zip(yeni.as_ref()).is_some_and(|(a, v)| a.ayarla(v)) {
                    drop(ai.take()); // göstergeyi yenisinden önce kapatsın
                    ai = ai_ac();
                }
            }
            if s.voice_dirty.swap(false, Ordering::Acquire) {
                voice.set(*s.voice.lock().unwrap());
            }
            if s.ses_dirty.swap(false, Ordering::Acquire) {
                let v = *s.ses.lock().unwrap();
                if !s.ghost {
                    enc.set_bitrate(v.bitrate_kbps);
                }
                if v.agc != agc.is_some() {
                    agc = v.agc.then(Agc::new);
                }
                if v.denoise != dfn.is_some() {
                    dfn = v.denoise.then(|| crate::denoise::Uyuyan::new(NOISE_ATTEN_DB));
                }
            }

            let kayitta = s.kayitta.load(Ordering::Relaxed);
            if !kayitta && (s.muted.load(Ordering::Relaxed) || s.oda_sustur.load(Ordering::Relaxed)) {
                frame.fill(0.0);
                // Efektin iç durumu (yankı kuyrukları vb.) sessizlikle ilerlesin ama hiçbir şey sızmasın.
                if let Some(a) = ai.as_mut() {
                    a.process(&mut frame);
                    frame.fill(0.0);
                } else if voice.is_active() {
                    voice.process(&mut frame);
                    frame.fill(0.0);
                }
            } else {
                let mut konusma = [false; crate::denoise::ADIM];
                if let Some(d) = dfn.as_mut() {
                    konusma = d.process(&mut frame);
                } else if agc.is_some() {
                    let r = rnnoise.get_or_insert_with(nnnoiseless::DenoiseState::new);
                    for (c, k) in frame.chunks_exact(nnnoiseless::DenoiseState::FRAME_SIZE).zip(&mut konusma) {
                        let (mut x, mut y) = ([0f32; nnnoiseless::DenoiseState::FRAME_SIZE], [0f32; nnnoiseless::DenoiseState::FRAME_SIZE]);
                        x.iter_mut().zip(c).for_each(|(x, c)| *x = c * 32767.0); // 16 bitlik ölçek bekler
                        // Gerçek konuşmada genelde >0,9 verir; arası çoğunlukla klavye/uğultu gibi belirsiz seslerdir.
                        *k = r.process_frame(&mut y, &x) > 0.85;
                    }
                }
                if let Some(a) = agc.as_mut() {
                    for ((c, k), yankili) in frame.chunks_exact_mut(FRAME / konusma.len()).zip(konusma).zip(yankili) {
                        a.process(c, k && !yankili); // kalan yankı konuşma sanılıp yükseltilmesin
                    }
                    store_f32(&s.agc_gain_db, a.gain_db());
                    if let Some(l) = a.level_db() {
                        store_f32(&s.mic_level_db, l);
                    }
                } else {
                    frame.iter_mut().for_each(|x| *x = agc::soft_limit(*x));
                }
                if let Some(a) = ai.as_mut() {
                    a.process(&mut frame);
                    frame.iter_mut().for_each(|x| *x = agc::soft_limit(*x));
                } else if voice.is_active() {
                    voice.process(&mut frame);
                    frame.iter_mut().for_each(|x| *x = agc::soft_limit(*x));
                }
            }
            store_f32(&s.mic_now, rms(&frame));
            if kayitta {
                // Yapay zekâ sesi yüklenirken sessizlik verir: kayıt o hazır olunca başlar.
                if let Some(k) = s.kayit.lock().unwrap().as_mut().filter(|_| s.ai_gosterge.durum() != AiDurum::Yukleniyor) {
                    k.ekle(&frame);
                }
                frame.fill(0.0);
            }

            sessiz = if crate::codec::sessiz(&frame) { sessiz.saturating_add(1) } else { 0 };
            if sessiz == 0 {
                s.ses_an.store(s.now_ms(), Ordering::Relaxed);
            }
            if !s.kare_gerek(seq, sessiz > SUS_SONRA && s.susulabilir(s.now_ms())) {
                // Odada kimse yok ya da herkes sustuğumuzu biliyor.
                prev.clear();
                eskiler.clear();
                seq = seq.wrapping_add(1);
                continue;
            }
            match enc.encode(&frame, &mut opus_buf) {
                Ok(len) => {
                    let mut pkt = header(KIND_AUDIO, s.my_id);
                    pkt.extend_from_slice(&seq.to_be_bytes());
                    pkt.extend_from_slice(&(len as u16).to_be_bytes());
                    pkt.extend_from_slice(&opus_buf[..len]);
                    let kisa = pkt.len();
                    pkt.extend_from_slice(&prev);
                    let eski = (eskiler.len() >= EK_KOPYA).then(|| eskiler.pop_front()).flatten();
                    s.broadcast(&pkt, kisa, eski.as_deref());
                    eskiler.push_back(pkt);
                    prev.clear();
                    prev.extend_from_slice(&opus_buf[..len]);
                    seq = seq.wrapping_add(1);
                }
                Err(e) => (s.events)(Event::Warning(e)),
            }
        }
    }
}

/// Ağ → (şifre çöz) → kişiye özel jitter tamponu; ping/pong, aktarma
fn receiver_loop(s: Arc<Shared>) {
    // Aktarıcı olduğumuzda başkalarının sesi de buradan geçer: tepsideyken bile hemen işlensin.
    let _oncelik = crate::oncelik::ses();
    let _ = s.socket.set_read_timeout(Some(Duration::from_secs(1)));
    let mut buf = [0u8; 2048];
    let mut warned = false;
    while s.running.load(Ordering::Relaxed) {
        let (n, src) = match s.socket.recv_from(&mut buf) {
            Ok(v) => v,
            Err(_) => continue, // zaman aşımı veya ICMP "ulaşılamıyor" — yok say
        };
        if n < 2 || s.stun_yaniti(&buf[..n], src) {
            continue;
        }
        let (plain, sahip): (Vec<u8>, _) = match (buf[0], &s.crypto) {
            // Görüşmeye özel anahtar henüz gelmediyse (ilk saniye) sessizce atılır.
            (TAG_SK, Some(c)) => match c.lock().unwrap().open(&buf[1..n]) {
                Some((p, sahip)) => (p, Some(sahip)),
                None => continue,
            },
            (TAG_ENC, Some(c)) => match c.lock().unwrap().open_room(&buf[1..n]) {
                // Oda anahtarıyla yalnızca el sıkışma kabul edilir: içerik hep görüşmeye özel anahtarla gelmeli.
                Some(p) if !p.is_empty() && handshake_kind(p[0]) => (p, None),
                Some(_) => continue,
                None => {
                    if !warned && !s.room_mode {
                        (s.events)(Event::Warning(format!(
                            "Çözülemeyen paket geldi ({src}) — parolalar farklı olabilir."
                        )));
                        warned = true;
                    }
                    continue;
                }
            },
            (TAG_PLAIN, None) => (buf[1..n].to_vec(), None),
            (TAG_ENC | TAG_SK, None) | (TAG_PLAIN, Some(_)) => {
                if !warned {
                    (s.events)(Event::Warning(format!(
                        "{src}: şifreleme ayarı uyuşmuyor (iki tarafta da parola olmalı ya da hiçbirinde olmamalı)."
                    )));
                    warned = true;
                }
                continue;
            }
            _ => continue, // STUN yanıtları vb.
        };
        s.handle(&plain, src, None, sahip);
    }
}

/// Karıştırma adımı (5 ms): ses kartı tamponu gereğinden fazla dolmasın, gecikme ince ayarlansın.
const BLOK: usize = 240;
/// Ses kartı tamponunda tutulan ses (ms). Windows uykudan geç uyandırır ya da kart büyük parça isterse kendiliğinden büyür.
const KART_MS: usize = 30;
const KART_EN_COK_MS: usize = 80;
/// Telefonda hoparlör yeni açılınca: görüşme başlarken işlemci en meşgul anındadır.
const KART_ACILIS_MS: usize = if cfg!(any(target_os = "android", test)) { 60 } else { KART_MS };
/// Telefonda uygulama sesleri, hoparlör açıldıktan sonra bu kadar bekler (ilk açılış, sonrakiler). Akış yeni açılırken
/// çalınan ses takılıyor, patlıyordu: tampon daha dolmamış, hoparlörün yükselteci daha uyanmamış oluyor.
const SES_ONCESI_MS: [usize; 2] = if cfg!(target_os = "android") { [300, 150] } else { [0, 0] };

/// Ses kartı tamponunun hedefi: her boşalmada 10 ms büyür, uzun süre boşalmazsa küçülür.
struct KartTampon {
    ms: usize,
    bosalma: u64,
    an: Instant,
    /// Hoparlör yeni açıldı: geniş başlayan tampon, boşalmadıkça çabuk küçülür.
    yeni: bool,
}

impl KartTampon {
    fn acildi(&mut self) {
        self.ms = self.ms.max(KART_ACILIS_MS);
        self.an = Instant::now();
        self.yeni = true;
    }

    fn guncelle(&mut self, bosalma: u64) {
        if bosalma > self.bosalma {
            // İlk saniyede tampon zaten boştur; peş peşe boşalmalar tek sayılır.
            if self.an.elapsed() > Duration::from_secs(1) {
                self.ms = (self.ms + 10).min(KART_EN_COK_MS);
                self.an = Instant::now();
                self.yeni = false;
            }
            self.bosalma = bosalma;
        } else if self.ms > KART_MS && self.an.elapsed() > Duration::from_secs(if self.yeni { 2 } else { 300 }) {
            self.ms -= 10;
            self.an = Instant::now();
        }
    }
}

/// Bir kişinin çalınan akışı (konuşması ya da yayınının sesi)
struct Calan {
    dec: Decoder,
    /// Kanal başına kayıp gizleyici
    plc: Vec<Concealer>,
    ses: Esnek,
    /// Son ayarda sesin kısaltıldığı süre (ms)
    uygulanan: f64,
}

/// Her kişinin jitter tamponu → Opus çözme / PLC → hız ayarı → kişi ses düzeyi → karıştır → hoparlör
fn playout_loop(s: Arc<Shared>, mut prod: ringbuf::HeapProd<f32>, zil: Arc<audio::Zil>, mut out_rate: u32) {
    let _oncelik = crate::oncelik::ses();
    // Bu döngü yaşadıkça uygulama sesleri (katılma, mesaj...) bu hoparlöre karışır.
    let zayif = Arc::downgrade(&s);
    let _cues = crate::cue::ActiveGuard::new(move || {
        if let Some(s) = zayif.upgrade() {
            s.hoparlor_gerek();
        }
    });
    let mut rs = [Resampler::new(SAMPLE_RATE, out_rate), Resampler::new(SAMPLE_RATE, out_rate)];
    // Konuşma: kişi → çözücü (mono). Yayın sesi: kişi → çözücü (stereo).
    let mut calanlar: HashMap<(u64, bool), Calan> = HashMap::new();
    let mut vol = load_f32(&s.volume);
    let mut pcm = [0f32; FRAME * 2];
    let mut kanal = [[0f32; FRAME]; 2];
    let mut blok = [[0f32; BLOK]; 2];
    // Sol ve sağ kulak
    let mut mix = [[0f32; BLOK]; 2];
    let mut out: [Vec<f32>; 2] = std::array::from_fn(|_| Vec::with_capacity(FRAME * 2));
    let mut cift: Vec<f32> = Vec::with_capacity(FRAME * 4);
    let mut akislar: Vec<(u64, bool, f32)> = Vec::with_capacity(MAX_PEOPLE * 2);
    // Düzey göstergeleri 20 ms'de bir güncellenir: kişi başına ve toplam kare toplamı
    let mut duzey: HashMap<u64, f32> = HashMap::new();
    let mut toplam = [0f32; 2];
    let mut sayac = 0;
    let mut kart = KartTampon { ms: KART_MS, bosalma: audio::UNDERRUNS.load(Ordering::Relaxed), an: Instant::now(), yeni: false };
    let mut acilis = 0;
    // Uygulama seslerinin beklediği blok sayısı
    let mut bekle = 0;

    while s.running.load(Ordering::Relaxed) {
        if s.uyuyor[HOP].load(Ordering::SeqCst) {
            thread::park(); // hoparlör yeniden açılınca ya da görüşme bitince uyandırılır
            kart.an = Instant::now(); // açılırken boşalırsa sayılmasın
            continue;
        }
        kart.guncelle(audio::UNDERRUNS.load(Ordering::Relaxed));
        let a = s.hop_acilis.load(Ordering::SeqCst);
        if a != acilis {
            bekle = SES_ONCESI_MS[(acilis > 0) as usize] / (BLOK * 1000 / SAMPLE_RATE as usize);
            acilis = a;
            kart.acildi();
            crate::cue::kesildi();
        }
        let h = s.hizlar[1].load(Ordering::Relaxed);
        if h > 0 && h != out_rate {
            out_rate = h;
            rs = [Resampler::new(SAMPLE_RATE, h), Resampler::new(SAMPLE_RATE, h)];
        }
        // Stereo: örnek sayısı iki kat.
        while prod.occupied_len() < out_rate as usize * kart.ms / 1000 * 2 {
            let now = s.start.elapsed().as_secs_f64() * 1000.0;
            akislar.clear();
            {
                let mut peers = s.peers.lock().unwrap();
                for p in peers.iter_mut() {
                    akislar.push((p.id, false, if p.susturuldu { 0.0 } else { p.volume }));
                    if p.stream_jitter.is_some() && (now as u64).saturating_sub(p.stream_last) > 3000 {
                        p.stream_jitter = None; // yayın bitti ya da izlemeyi bıraktık
                    }
                    if p.stream_jitter.is_some() {
                        akislar.push((p.id, true, p.stream_volume * p.volume.min(1.0)));
                    }
                }
            }
            calanlar.retain(|k, _| akislar.iter().any(|f| f.0 == k.0 && f.1 == k.1));
            mix.iter_mut().for_each(|m| m.fill(0.0));
            for &(id, stream, pv) in &akislar {
                let ch = if stream { 2 } else { 1 };
                let c = match calanlar.entry((id, stream)) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => match if stream { Decoder::new_stereo() } else { Decoder::new() } {
                        Ok(dec) => e.insert(Calan { dec, plc: (0..ch).map(|_| Concealer::new()).collect(), ses: Esnek::new(ch), uygulanan: 0.0 }),
                        Err(_) => continue,
                    },
                };
                while c.ses.len() < BLOK {
                    let frame = {
                        let mut peers = s.peers.lock().unwrap();
                        let j = peers.iter_mut().find(|p| p.id == id).and_then(|p| if stream { p.stream_jitter.as_mut() } else { Some(&mut p.jitter) });
                        j.map_or(Frame::Silence, |j| j.pop(now, std::mem::take(&mut c.uygulanan)))
                    };
                    let (n, ayar) = match &frame {
                        Frame::Silence => (BLOK, 0.0),
                        Frame::Lost(ms) => (((ms * SAMPLE_RATE as f64 / 1000.0) as usize).clamp(1, FRAME), 0.0),
                        Frame::Packet { data, ayar, eksik, .. } => {
                            if *eksik {
                                c.dec.kayip(c.plc[0].sinir());
                            }
                            c.dec.decode(data, &mut pcm);
                            (FRAME, *ayar)
                        }
                    };
                    for (i, (x, plc)) in kanal.iter_mut().zip(c.plc.iter_mut()).enumerate() {
                        let x = &mut x[..n];
                        match &frame {
                            Frame::Silence => plc.silence(x),
                            Frame::Packet { jump, .. } => {
                                if *jump {
                                    plc.discontinuity();
                                }
                                x.iter_mut().zip(pcm[i..].iter().step_by(ch)).for_each(|(a, b)| *a = *b);
                                plc.good(x);
                            }
                            Frame::Lost(_) => plc.conceal(x),
                        }
                    }
                    let parca = [&kanal[0][..n], &kanal[1][..n]];
                    c.uygulanan = c.ses.ekle(&parca[..ch], ayar);
                }
                c.ses.al(&mut blok);
                if !stream {
                    *duzey.entry(id).or_default() += blok[0].iter().map(|x| x * x).sum::<f32>();
                }
                for (m, b) in mix.iter_mut().zip(&blok) {
                    for (m, v) in m.iter_mut().zip(b) {
                        *m += v * pv;
                    }
                }
            }
            // Ana ses düzeyi: blok boyunca yumuşak geçiş + sınırlayıcı (birkaç kişi aynı anda konuşsa da kırpmaz).
            let target_vol = vol + (load_f32(&s.volume) - vol).clamp(-0.25, 0.25);
            for m in mix.iter_mut() {
                for (i, x) in m.iter_mut().enumerate() {
                    *x *= vol + (target_vol - vol) * (i as f32 + 1.0) / BLOK as f32;
                }
            }
            // Uygulama sesleri: hoparlör kısıksa onlar da kısık, ama %100'ün üstüne çıkmaz.
            if bekle > 0 {
                bekle -= 1;
            } else {
                let [sol, sag] = &mut mix;
                crate::cue::mix_into(sol, sag, target_vol.min(1.0));
                crate::sesli::karistir(sol, sag, target_vol.min(1.0));
            }
            for x in mix.iter_mut().flatten() {
                *x = agc::soft_limit(*x);
            }
            vol = target_vol;
            for (t, m) in toplam.iter_mut().zip(&mix) {
                *t += m.iter().map(|x| x * x).sum::<f32>();
            }
            sayac += 1;
            if sayac == FRAME / BLOK {
                sayac = 0;
                let t = std::mem::take(&mut toplam);
                store_f32(&s.speaker_now, (t[0].max(t[1]) / FRAME as f32).sqrt());
                let mut peers = s.peers.lock().unwrap();
                for (id, e) in duzey.drain() {
                    if let Some(p) = peers.iter_mut().find(|p| p.id == id) {
                        p.level = (e / FRAME as f32).sqrt();
                    }
                }
            }
            for c in 0..2 {
                out[c].clear();
                rs[c].process(&mix[c], &mut out[c]);
            }
            cift.clear();
            cift.extend(out[0].iter().zip(&out[1]).flat_map(|(l, r)| [*l, *r]));
            if prod.vacant_len() >= cift.len() {
                prod.push_slice(&cift);
            }
        }
        // Tampon üçte birine inene dek uyu: 30 ms'lik tamponla saniyede 50 kez uyanılır.
        let az = out_rate as usize * kart.ms / 1000 * 2 / 3;
        zil.bekle(az, || prod.occupied_len() <= az);
    }
}

/// Ping: NAT delme, gecikme ölçümü, kimin kime ulaştığını paylaşma, aktarıcı seçimi, ayrılanları silme.
/// 250 ms'de bir döner.
fn ping_loop(s: Arc<Shared>) {
    let mut tick: u64 = 0;
    while s.running.load(Ordering::Relaxed) {
        let now = s.now_ms().max(1);
        // Modem eşlemesi 10 sn'de bir yenilenir; yanıtından dış adres de öğrenilir.
        if s.ag_degisti.swap(false, Ordering::Relaxed) || tick % 40 == 39 {
            if let Some(d) = s.dis_adres.lock().unwrap().as_mut() {
                d.istek = stun::send_keepalive(&s.socket, d.sunucu);
            }
        }
        {
            let mut peers = s.peers.lock().unwrap();

            // Ayrılanlar: uzun süredir paket yok ve buluşma sunucusu da artık duyurmuyor.
            let mut i = 0;
            while i < peers.len() {
                let p = &peers[i];
                let seen = p.hint.max(p.created);
                let gone = if p.last_any == 0 {
                    now.saturating_sub(seen) > HINT_TIMEOUT_MS
                } else {
                    now.saturating_sub(p.last_any) > LEFT_TIMEOUT_MS && now.saturating_sub(p.hint) > HINT_TIMEOUT_MS
                };
                if gone && p.id != s.my_id {
                    let p = peers.remove(i);
                    if p.joined {
                        (s.events)(Event::PeerLeft { id: p.id, name: p.display() });
                    }
                } else {
                    i += 1;
                }
            }

            // Doğrudan yolu olmayanlara aktarıcı seç: ikimize de doğrudan bağlı, en hızlı kişi.
            let secim: Vec<Option<u64>> =
                peers.iter().map(|p| if p.yol_ok(now) { None } else { Shared::ara_uye(&peers, p, now).map(|(id, _)| id) }).collect();
            for (p, r) in peers.iter_mut().zip(secim) {
                p.relay = r;
            }

            let ping = s.ping_packet(&peers, now);
            for i in 0..peers.len() {
                // Durum kötüleştiyse saniyeyi bekleme.
                if !s.ghost && peers[i].alive(now) && (tick % 4 == 0 || peers[i].rapor_yaz(now) & !peers[i].raporum != 0) {
                    s.rapor_yolla(&mut peers, i, now);
                }
                let p = &peers[i];
                if p.direct_ok(now) {
                    if tick % 4 == 0 {
                        s.send_to(&ping, p.addr.unwrap());
                        if p.relay.is_some() {
                            s.send_peer(&peers, p, &ping, now);
                        }
                    }
                    continue;
                }
                // Delme: tüm aday adreslere (ilk dakika 250 ms'de bir, sonra saniyede bir).
                let fresh = now.saturating_sub(p.created.max(p.hint)) < PUNCH_FAST_MS || p.last_any != 0;
                if fresh || tick % 4 == 0 {
                    for a in p.candidates.iter().chain(p.addr.iter()) {
                        s.send_to(&ping, *a);
                    }
                }
                // Aktarıcı varsa onun üzerinden de (adını ve gecikmeyi öğrenmek için).
                if p.relay.is_some() && tick % 4 == 0 {
                    s.send_peer(&peers, p, &ping, now);
                }
            }
            if cfg!(target_os = "android") && tick % 4 == 0 {
                s.uyku_denetimi(&peers, now);
            }
            drop(peers);
            for a in s.targets.lock().unwrap().iter() {
                s.send_to(&ping, *a);
            }
        }
        tick += 1;
        if s.running.load(Ordering::Relaxed) {
            thread::park_timeout(Duration::from_millis(250));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hisirti(mut s: u32) -> impl FnMut(&mut [f32]) + Send {
        move |b| {
            for x in b {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *x = (s >> 16) as f32 / 65_536.0 * 0.04 - 0.02;
            }
        }
    }

    /// Yedek kopya: temiz hatta bir süre sonra kesilir; kayıplı hatta ve Ghost'ta hep gider.
    #[test]
    fn yedek_kopya_yalnizca_kayipta() {
        let mk = |targets: Vec<SocketAddr>, kayip: u8, ghost: bool| {
            let sock = bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let cfg = Config {
                denoise: false,
                agc: false,
                loss_pct: kayip,
                ghost,
                // Hışırtı: uzun sessizlikte paket yollanmaz, kayıp da görülmez
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(hisirti(targets.len() as u32 + 1))), output: Arc::new(Mutex::new(Vec::new())) }),
                ..Config::default()
            };
            (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([1; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
        };
        // (a'nın yapay kaybı, Ghost) → a, b'ye yedek yollamalı mı
        for (kayip, ghost, beklenen) in [(0, false, false), (10, false, true), (0, true, true)] {
            let (a, pa) = mk(vec![], kayip, ghost);
            let (b, _) = mk(vec![SocketAddr::from(([127, 0, 0, 1], pa))], 0, ghost);
            thread::sleep(Duration::from_millis(1500));
            assert!(a.net().yedek_gerek(b.my_id()), "başta yedekli olmalı");
            thread::sleep(Duration::from_millis(5500));
            assert_eq!(a.net().yedek_gerek(b.my_id()), beklenen, "kayıp %{kayip}, ghost {ghost}");
            assert!(!b.net().yedek_gerek(a.my_id()) || ghost, "b'nin yolunda kayıp yok");
            a.stop();
            b.stop();
        }
    }

    /// Uzun sessizlikte ses paketi yollanmaz, karşı taraf bunu kayıp saymaz ve yeniden konuşunca ses kesintisiz gelir.
    /// Eski sürüm kullanan (`surekli`) biri kesintisiz akış almayı sürdürür.
    #[test]
    fn sessizlikte_paket_yollanmaz() {
        for eski in [false, true] {
            let konus = Arc::new(AtomicBool::new(true));
            let sayac = Arc::new(AtomicU64::new(0));
            let duyulan = Arc::new(Mutex::new(Vec::new()));
            let mk = |targets: Vec<SocketAddr>, ben: bool| {
                let sock = bind_socket(Some(0), false).unwrap();
                let port = sock.local_addr().unwrap().port();
                let (k, n, mut ses) = (konus.clone(), sayac.clone(), hisirti(7));
                let giris = move |b: &mut [f32]| if ben && k.load(Ordering::Relaxed) { ses(b) } else { b.fill(0.0) };
                let cfg = Config {
                    denoise: false,
                    agc: false,
                    aec: false,
                    surekli: eski && !ben,
                    virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(giris)), output: if ben { Default::default() } else { duyulan.clone() } }),
                    // Yalnızca ses paketleri sayılır: ping ve raporlar daha küçük ya da seyrektir.
                    virtual_net: ben.then(|| SanalAg(Arc::new(Mutex::new(move |_, _| {
                        n.fetch_add(1, Ordering::Relaxed);
                        Some(Duration::ZERO)
                    })))),
                    ..Config::default()
                };
                let e = Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey([3; 32]), targets }, cfg, Arc::new(|_| {})).unwrap();
                (e, SocketAddr::from(([127, 0, 0, 1], port)))
            };
            let (b, pb) = mk(vec![], false);
            let (a, _) = mk(vec![pb], true);
            thread::sleep(Duration::from_millis(2500));
            for tur in 0..2 {
                konus.store(false, Ordering::Relaxed);
                thread::sleep(Duration::from_millis(1000));
                sayac.store(0, Ordering::Relaxed);
                thread::sleep(Duration::from_millis(2000));
                let n = sayac.load(Ordering::Relaxed);
                println!("eski {eski}, tur {tur}: 2 sn sessizlikte {n} paket");
                assert!(if eski { n > 80 } else { n < 20 }, "{n}");
                assert!(a.stats().connected && b.stats().connected);
                duyulan.lock().unwrap().clear();
                konus.store(true, Ordering::Relaxed);
                thread::sleep(Duration::from_millis(1500));
                let d = duyulan.lock().unwrap().clone();
                // İlk sesten sonra 20 ms'lik hiçbir dilim sessiz değil
                let dilim: Vec<f32> = d.chunks_exact(960).map(rms).collect();
                let bas = dilim.iter().position(|r| *r > 0.003).expect("ses gelmedi");
                println!("  {} ms sonra duyuldu", bas * 20);
                assert!(bas < 15 && dilim[bas + 1..].iter().all(|r| *r > 0.003), "{dilim:?}");
            }
            let st = b.stats();
            assert_eq!((st.concealed, st.late), (0, 0));
            assert!(!a.net().sesim_bozuk());
            a.stop();
            b.stop();
        }
    }

    /// Telefonda yeni açılan hoparlörün tamponu geniş başlar, boşalmadıkça çabuk küçülür; boşaldıysa öyle kalır.
    #[test]
    fn hoparlor_acilis_tamponu() {
        let once = |k: &mut KartTampon, sn: u64| k.an = Instant::now().checked_sub(Duration::from_secs(sn)).unwrap();
        let mut k = KartTampon { ms: KART_MS, bosalma: 5, an: Instant::now(), yeni: false };
        k.acildi();
        k.guncelle(9); // açılırken boşalması olağandır
        assert_eq!(k.ms, KART_ACILIS_MS);
        for ms in [50, 40, 30, 30] {
            once(&mut k, 3);
            k.guncelle(9);
            assert_eq!(k.ms, ms);
        }
        k.acildi();
        once(&mut k, 3);
        k.guncelle(10);
        assert_eq!(k.ms, KART_ACILIS_MS + 10);
        once(&mut k, 30);
        k.guncelle(10);
        assert_eq!(k.ms, KART_ACILIS_MS + 10, "boşalan tampon çabuk küçülmez");
        once(&mut k, 301);
        k.guncelle(10);
        assert_eq!(k.ms, KART_ACILIS_MS);
    }

    /// Telefonda kullanılmayan ses cihazı uyur; ikisi birden asla (Android arama modunu kaldırırdı).
    #[test]
    fn ses_cihazi_uykusu() {
        let kur = |ghost: bool| {
            let cfg = Config { ghost, virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Default::default() }), ..Config::default() };
            Engine::start(bind_socket(Some(0), false).unwrap(), Session { name: "x".into(), security: Security::RoomKey([3; 32]), targets: vec![] }, cfg, Arc::new(|_| {})).unwrap()
        };
        const T: u64 = 1_000_000;
        for ghost in [false, true] {
            let e = kur(ghost);
            let s = &e.shared;
            // (susturulalı, son sesten beri geçen ms) → uyuyan (mikrofon, hoparlör)
            let uyuyan = |susturulali: Option<u64>, sessiz: u64| {
                s.muted.store(susturulali.is_some(), Ordering::Relaxed);
                s.muted_an.store(T - susturulali.unwrap_or(0), Ordering::Relaxed);
                s.ses_an.store(T - sessiz, Ordering::Relaxed);
                s.uyku_denetimi(&s.peers.lock().unwrap(), T);
                (s.uyusun[MIK].load(Ordering::SeqCst), s.uyusun[HOP].load(Ordering::SeqCst))
            };
            assert_eq!(uyuyan(None, 0), (false, false), "konuşuluyor");
            assert_eq!(uyuyan(None, HOP_UYKU_MS), (false, true), "herkes susuyor");
            assert_eq!(uyuyan(Some(1000), HOP_UYKU_MS), (false, true), "yeni susturuldu");
            // Ghost'ta paket akışı hiç değişmez: mikrofon uyumaz
            assert_eq!(uyuyan(Some(MIK_UYKU_MS), HOP_UYKU_MS), (!ghost, ghost), "çoktan susturulmuş");
            assert_eq!(uyuyan(Some(MIK_UYKU_MS), 0), (!ghost, false), "susturulmuş, başkası konuşuyor");
            // Ses gelince hoparlör beklemeden uyanır
            assert!(uyuyan(None, HOP_UYKU_MS).1);
            s.hoparlor_gerek();
            assert!(!s.uyusun[HOP].load(Ordering::SeqCst));
            e.stop();
        }
    }

    /// Sanal ses kartlı bir katılımcı: belirli frekansta sinüs "konuşur", duyduğunu biriktirir.
    fn katilimci(
        ad: &str,
        hz: f32,
        key: [u8; 32],
        targets: Vec<SocketAddr>,
    ) -> (Engine, Arc<Mutex<Vec<f32>>>, u16) {
        let sock = bind_socket(Some(0), false).unwrap();
        let port = sock.local_addr().unwrap().port();
        let out = Arc::new(Mutex::new(Vec::new()));
        let mut ph = 0f32;
        let gen = move |b: &mut [f32]| {
            for x in b.iter_mut() {
                *x = 0.2 * (ph * std::f32::consts::TAU).sin();
                ph = (ph + hz / 48_000.0).fract();
            }
        };
        let cfg = Config {
            denoise: false,
            agc: false,
            virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(gen)), output: out.clone() }),
            ..Config::default()
        };
        let sess = Session { name: ad.into(), security: Security::RoomKey(key), targets };
        let e = Engine::start(sock, sess, cfg, Arc::new(|_| {})).unwrap();
        (e, out, port)
    }

    /// Sinyalin belirli frekanstaki gücü. Kısa dilimlerin ortalamasıdır: yüklü bilgisayarda çalma hızı ayarlanırken sesin
    /// evresi kayar, bütün kayıtta ölçülen güç kendi kendini söndürürdü.
    fn duyulan_guc(x: &[f32], hz: f32) -> f32 {
        let d: Vec<f32> = x.chunks_exact(4800).map(|c| guc(c, hz)).collect();
        d.iter().sum::<f32>() / d.len().max(1) as f32
    }

    /// Sinyalin belirli frekanstaki gücü (Goertzel).
    fn guc(x: &[f32], hz: f32) -> f32 {
        let w = std::f32::consts::TAU * hz / 48_000.0;
        let (mut s1, mut s2) = (0f32, 0f32);
        for &v in x {
            let s0 = v + 2.0 * w.cos() * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2).sqrt() / x.len() as f32
    }

    /// Dört kişilik oda (aynı bilgisayarda): herkes diğer üçünü duyar, kendini duymaz.
    #[test]
    fn dort_kisilik_oda() {
        let key = [7u8; 32];
        let hz = [440f32, 660.0, 880.0, 1100.0];
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (a, oa, pa) = katilimci("Ayşe", hz[0], key, vec![]);
        // Diğerleri buluşma sunucusu yerine yalnızca ilk kişinin adresini bilir; geri kalanını
        // birbirlerinin PING'lerindeki "ulaşabildiklerim" listesinden değil, ilk kişi üzerinden
        // aktarmayla ve sonra doğrudan delmeyle bulurlar. Burada basitlik için herkese herkesi veriyoruz.
        let (b, ob, pb) = katilimci("Bora", hz[1], key, vec![lo(pa)]);
        let (c, oc, pc) = katilimci("Cem", hz[2], key, vec![lo(pa), lo(pb)]);
        let (d, od, _pd) = katilimci("Deniz", hz[3], key, vec![lo(pa), lo(pb), lo(pc)]);
        thread::sleep(Duration::from_millis(3000));
        for o in [&oa, &ob, &oc, &od] {
            o.lock().unwrap().clear();
        }
        thread::sleep(Duration::from_millis(1500));
        let outs = [oa, ob, oc, od];
        for (i, e) in [&a, &b, &c, &d].iter().enumerate() {
            let st = e.stats();
            let names: Vec<_> = st.peers.iter().map(|p| format!("{}:{:?}", p.name, p.state)).collect();
            println!("{i}: {names:?}");
            assert_eq!(st.peers.len(), 3, "{i} herkesi görmeli");
            assert!(st.peers.iter().all(|p| p.state == PeerState::Direct), "{i}: {names:?}");
            let x = outs[i].lock().unwrap().clone();
            for (j, h) in hz.iter().enumerate() {
                let g = duyulan_guc(&x, *h);
                println!("  {i} ← {h} Hz: {g:.4}");
                if i == j {
                    assert!(g < 0.005, "{i} kendini duymamalı");
                } else {
                    assert!(g > 0.02, "{i}, {j}'yi duymalı");
                }
            }
        }
        for e in [&b, &c, &d] {
            e.stop();
        }
        thread::sleep(Duration::from_millis(300));
        assert_eq!(a.peer_count(), 0, "BYE ile herkes ayrılmış olmalı");
    }

    /// Hoparlörle konuşan birinin mikrofonu hoparlörünü de duyar: karşı taraf kendi sesini geri duymamalı.
    #[test]
    fn hoparlorden_yanki_donmez() {
        let dene = |aec: bool| {
            let key = [5u8; 32];
            let mk = |input: Box<dyn FnMut(&mut [f32]) + Send>, output: Arc<Mutex<Vec<f32>>>, targets: Vec<SocketAddr>| {
                let sock = bind_socket(Some(0), false).unwrap();
                let port = sock.local_addr().unwrap().port();
                let cfg = Config {
                    denoise: false,
                    agc: false,
                    aec,
                    virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(input)), output }),
                    ..Config::default()
                };
                (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey(key), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
            };
            // Ahmet hoparlörle: mikrofonu, 45 ms önce çalınanın yarısını duyar.
            let hop = Arc::new(Mutex::new(Vec::<f32>::new()));
            let h = hop.clone();
            let mik = move |b: &mut [f32]| {
                let h = h.lock().unwrap();
                let n = h.len();
                for (i, x) in b.iter_mut().enumerate() {
                    *x = if n >= 2400 { 0.5 * h[n - 2160 + i] } else { 0.0 };
                }
            };
            let (a, pa) = mk(Box::new(mik), hop, vec![]);
            // Berna konuşur: kesik kesik, konuşma gibi geniş bandlı ses
            let (mut s, mut lp, mut k) = (77u32, 0f32, 0u32);
            let ses = move |b: &mut [f32]| {
                for x in b.iter_mut() {
                    s ^= s << 13;
                    s ^= s >> 17;
                    s ^= s << 5;
                    lp += 0.2 * (s as f32 / u32::MAX as f32 * 2.0 - 1.0 - lp);
                    k += 1;
                    let zarf = (k as f32 / 48_000.0 * std::f32::consts::TAU * 2.0).sin().max(0.0);
                    *x = 0.5 * lp * zarf;
                }
            };
            let duyulan = Arc::new(Mutex::new(Vec::new()));
            let (b, _) = mk(Box::new(ses), duyulan.clone(), vec![SocketAddr::from(([127, 0, 0, 1], pa))]);
            thread::sleep(Duration::from_millis(6000));
            duyulan.lock().unwrap().clear();
            thread::sleep(Duration::from_millis(2000));
            let r = rms(&duyulan.lock().unwrap());
            a.stop();
            b.stop();
            r
        };
        let (kapali, acik) = (dene(false), dene(true));
        let db = 20.0 * (acik / kapali).log10();
        println!("geri dönen ses: engelleme kapalı {kapali:.4}, açık {acik:.5} ({db:.1} dB)");
        assert!(kapali > 0.01 && db < -25.0);
    }

    /// Yayın sesi izleyicinin hoparlörüne stereo ulaşır; aynı anda süren konuşma iki kulakta da duyulur.
    #[test]
    fn yayin_sesi_stereo() {
        let key = [3u8; 32];
        let mk = |hz: f32, targets: Vec<SocketAddr>, st: Option<Arc<Mutex<Vec<f32>>>>| {
            let sock = bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let mut ph = 0f32;
            let gen = move |b: &mut [f32]| {
                for x in b.iter_mut() {
                    *x = if hz > 0.0 { 0.2 * (ph * std::f32::consts::TAU).sin() } else { 0.0 };
                    ph = (ph + hz / 48_000.0).fract();
                }
            };
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(gen)), output: Arc::new(Mutex::new(Vec::new())) }),
                virtual_stereo: st,
                ..Config::default()
            };
            (Engine::start(sock, Session { name: "x".into(), security: Security::RoomKey(key), targets }, cfg, Arc::new(|_| {})).unwrap(), port)
        };
        let out = Arc::new(Mutex::new(Vec::new()));
        let (b, pb) = mk(0.0, vec![], Some(out.clone()));
        let (a, _) = mk(2000.0, vec![SocketAddr::from(([127, 0, 0, 1], pb))], None);
        thread::sleep(Duration::from_millis(1500));
        // Yayıncının gönderdiği biçimde: solda 440, sağda 1000 Hz
        let mut enc = Encoder::new_music(128).unwrap();
        let mut opus = [0u8; 580];
        let (t0, net) = (Instant::now(), a.net());
        for k in 0..100u32 {
            let s = |i: usize, hz: f32| 0.3 * (std::f32::consts::TAU * hz * (k as usize * FRAME + i) as f32 / 48_000.0).sin();
            let x: Vec<f32> = (0..FRAME).flat_map(|i| [s(i, 440.0), s(i, 1000.0)]).collect();
            let n = enc.encode(&x, &mut opus).unwrap();
            let mut body = k.to_be_bytes().to_vec();
            body.extend_from_slice(&(n as u16).to_be_bytes());
            body.extend_from_slice(&opus[..n]);
            net.send_many(&[b.my_id()], KIND_STREAM_AUDIO, &body);
            if k == 50 {
                out.lock().unwrap().clear();
            }
            if let Some(d) = (t0 + Duration::from_millis(20 * (k as u64 + 1))).checked_duration_since(Instant::now()) {
                thread::sleep(d);
            }
        }
        let x = out.lock().unwrap().clone();
        let [sol, sag]: [Vec<f32>; 2] = std::array::from_fn(|c| x[..48_000].iter().skip(c).step_by(2).copied().collect());
        let g = |x: &[f32]| [440.0, 1000.0, 2000.0].map(|hz| guc(x, hz));
        println!("sol {:.3?} sağ {:.3?}", g(&sol), g(&sag));
        let (l, r) = (g(&sol), g(&sag));
        assert!(l[0] > 0.08 && l[1] < 0.01, "sol: {l:?}");
        assert!(r[1] > 0.08 && r[0] < 0.01, "sağ: {r:?}");
        assert!(l[2] > 0.05 && (l[2] - r[2]).abs() < 0.01, "konuşma iki kulakta da aynı olmalı: {l:?} {r:?}");
    }

    /// Üç kişi; yalnızca A'dan C'ye giden yol bozuk (toplu kayıplar, sonra o yöne hiç paket geçmiyor). C, A'yı yine
    /// düzgün duymalı: ses B üzerinden ve ek kopyalarla da gider. Diğer yollar etkilenmez.
    #[test]
    fn uc_kiside_bozuk_yol() {
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let t0 = Instant::now();
        let mk = |hz: f32, targets: Vec<SocketAddr>, ag: Option<SanalAg>| {
            let sock = bind_socket(Some(0), false).unwrap();
            let port = sock.local_addr().unwrap().port();
            let out = Arc::new(Mutex::new(Vec::new()));
            let mut ph = 0f32;
            let gen = move |b: &mut [f32]| {
                for x in b.iter_mut() {
                    *x = 0.2 * (ph * std::f32::consts::TAU).sin();
                    ph = (ph + hz / 48_000.0).fract();
                }
            };
            let cfg = Config {
                denoise: false,
                agc: false,
                aec: false,
                virtual_net: ag,
                virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(gen)), output: out.clone() }),
                ..Config::default()
            };
            (Engine::start(sock, Session { name: format!("{hz}"), security: Security::RoomKey([4; 32]), targets }, cfg, Arc::new(|_| {})).unwrap(), out, port)
        };
        // C'nin adresi sonradan öğrenilir
        let hedef = Arc::new(Mutex::new(None::<SocketAddr>));
        let (h, mut s, mut son) = (hedef.clone(), 5u64, 0.0);
        let ag = SanalAg(Arc::new(Mutex::new(move |a: SocketAddr, _| {
            let t = t0.elapsed().as_secs_f64();
            if Some(a.port()) == h.lock().unwrap().map(|x| x.port()) {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let r = (s >> 11) as f64 / (1u64 << 53) as f64;
                // ~her 0,6 sn'de 70 ms süren kopma; 16. saniyeden sonra yol tümüyle kapalı
                if r < 0.03 && t > son + 0.2 {
                    son = t + 0.07;
                }
                if t > 4.0 && (t < son || t > 16.0) {
                    return None;
                }
            }
            Some(Duration::from_millis(15))
        })));
        let (a, oa, pa) = mk(440.0, vec![], Some(ag));
        let (b, ob, pb) = mk(700.0, vec![lo(pa)], None);
        let (c, oc, pc) = mk(1000.0, vec![lo(pa), lo(pb)], None);
        *hedef.lock().unwrap() = Some(lo(pc));
        let bekle = |sn: f64| thread::sleep(Duration::from_secs_f64((sn - t0.elapsed().as_secs_f64()).max(0.0)));
        // 20 ms'lik dilimlerden kaçında `hz` duyulmuyor (%)
        let bozuk = |x: &[f32], hz: f32| {
            let d: Vec<f32> = x.chunks_exact(960).map(|c| guc(c, hz)).collect();
            let mut s = d.clone();
            s.sort_by(f32::total_cmp);
            let orta = s[s.len() / 2];
            d.iter().filter(|g| **g < orta * 0.6 || **g < 0.02).count() as f64 * 100.0 / d.len() as f64
        };
        let mut sonuc = vec![];
        for (ad, bas, bit) in [("ilk 2 sn", 4.0, 6.0), ("toplu kayıp", 7.0, 15.5), ("yol kapandı", 16.0, 19.0), ("sonrası", 19.0, 25.0)] {
            bekle(bas);
            [&oa, &ob, &oc].iter().for_each(|o| o.lock().unwrap().clear());
            bekle(bit);
            let x = [&oa, &ob, &oc].map(|o| o.lock().unwrap().clone());
            let r = [bozuk(&x[2], 440.0), bozuk(&x[1], 440.0), bozuk(&x[2], 700.0), bozuk(&x[0], 1000.0)];
            println!("{ad:12}: C←A %{:.1}  B←A %{:.1}  C←B %{:.1}  A←C %{:.1}", r[0], r[1], r[2], r[3]);
            sonuc.push(r);
        }
        let p: Vec<_> = a.stats().peers.iter().map(|p| format!("{} {:?}", p.name, p.state)).collect();
        println!("A'nın gördüğü: {p:?}");
        for e in [&a, &b, &c] {
            e.stop();
        }
        if std::env::var("MOKOKO_OLC").is_err() {
            assert!(sonuc[1][0] < 2.0 && sonuc[2][0] < 25.0 && sonuc[3][0] < 1.0, "C, A'yı bozuk duyuyor");
            assert!(sonuc.iter().all(|r| r[1..].iter().all(|x| *x < 1.5)), "sağlam yollar bozuldu");
        }
    }

    /// Gelip hemen çıkan kişi unutulmaz: doğrudan arama buna bakıp biter.
    #[test]
    fn gelip_cikan_unutulmaz() {
        let key = [9u8; 32];
        let (a, _, pa) = katilimci("Ayşe", 440.0, key, vec![]);
        a.add_hint(7, "Cem", &[]);
        a.drop_hint(7);
        let s = a.stats();
        assert!(s.peers.is_empty() && s.biri_geldi && !s.biri_cikti && s.never_connected);
        a.add_hint(8, "Can", &[]);
        a.cikti(8);
        let s = a.stats();
        assert!(s.peers.is_empty() && s.biri_cikti && s.never_connected);
        // Bağlananlar: biri hemen kapatır; öbürü bizi hiç duyamadan çıktığını bildirir, yoldaki paketleri onu geri getirmez
        let hedef = vec![SocketAddr::from(([127, 0, 0, 1], pa))];
        let (b, c) = (katilimci("Bora", 660.0, key, hedef.clone()).0, katilimci("Cem", 880.0, key, hedef).0);
        let t = Instant::now();
        while a.stats().peers.len() < 2 && t.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
        }
        b.stop();
        a.cikti(c.my_id());
        thread::sleep(Duration::from_millis(400));
        let s = a.stats();
        assert!(s.peers.is_empty() && !s.never_connected);
    }

    /// A ile C arasında doğrudan yol yok (birbirlerinin adresini hiç öğrenmezler ve bilmedikleri
    /// kimlikten paket kabul etmezler); B ikisine de bağlı: ses B üzerinden aktarılır.
    #[test]
    fn aktarmali_baglanti() {
        let key = [9u8; 32];
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (_b, ob, pb) = katilimci("Bora", 660.0, key, vec![]);
        let (a, oa, _pa) = katilimci("Ayşe", 440.0, key, vec![lo(pb)]);
        let (c, oc, _pc) = katilimci("Cem", 880.0, key, vec![lo(pb)]);
        // A ve C'nin birbirinin kimliğini bilmesi için B'nin PING'lerindeki listeyi beklemek yetmez;
        // aktarıcı seçimi kişinin kayıtlı olmasını ister. A'ya C'yi adressiz ipucu olarak ver.
        thread::sleep(Duration::from_millis(1500));
        let ida = a.my_id();
        let idc = c.my_id();
        a.add_hint(idc, "Cem", &[]);
        c.add_hint(ida, "Ayşe", &[]);
        thread::sleep(Duration::from_millis(3000));
        for o in [&oa, &ob, &oc] {
            o.lock().unwrap().clear();
        }
        thread::sleep(Duration::from_millis(1500));
        let sa = a.stats();
        let pc = sa.peers.iter().find(|p| p.id == idc).expect("A, C'yi tanımalı");
        println!("A→C: {:?} via {:?}", pc.state, pc.via);
        assert_eq!(pc.state, PeerState::Relayed);
        assert_eq!(pc.via.as_deref(), Some("Bora"));
        let xa = oa.lock().unwrap().clone();
        let xc = oc.lock().unwrap().clone();
        let (a_c, c_a) = (duyulan_guc(&xa, 880.0), duyulan_guc(&xc, 440.0));
        println!("A ← C {a_c:.4}, C ← A {c_a:.4}");
        assert!(a_c > 0.02, "A, C'yi aktarmayla duymalı");
        assert!(c_a > 0.02, "C, A'yı aktarmayla duymalı");
        let _ = ob;
    }
}
