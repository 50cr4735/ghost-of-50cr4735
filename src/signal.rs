//! Oda buluşması (sinyal): herkese açık, ücretsiz MQTT sunucuları üzerinden adres paylaşımı.
//!
//! Aynı oda adını ve parolayı yazan herkes aynı **konuya** (topic) abone olur. Konu adı, oda adı ve
//! paroladan türetilen anahtarın özetidir; sunucu oda adını göremez. Her kişi kendi alt konusuna
//! (`<konu>/<kimlik>`) **kalıcı** (retained) bir duyuru bırakır: sonradan katılan biri abone olur olmaz
//! odadakilerin hepsini görür. Duyurular oda anahtarıyla şifrelidir (adresler sunucuya açık gitmez).
//! **Ses bu sunuculardan geçmez**; yalnızca kimin hangi adreste olduğu paylaşılır.
//!
//! MQTT 3.1.1'in yalnızca gereken kısmı burada elle yazıldı (CONNECT, SUBSCRIBE, UNSUBSCRIBE, PUBLISH QoS 0,
//! PINGREQ). Aynı anda birkaç sunucuya bağlanılır; biri çökse de buluşma çalışır.
//!
//! **Canlı tutma:** bağlantılar kendi başlarına uyanmaz; tek bir iş parçacığı hepsini aynı anda yoklar (`nabiz`) ve yanıt
//! vermeyenleri kapatıp yeniden kurdurur. Çağrı bekleyen telefonda nabzı Android'in alarmı vurur (`arkada`): iki nabız
//! arasında işlemci ve radyo uyuyabilir. Aralık, ağın sessiz bağlantıları ne kadar tuttuğuna göre uzar (`Uyum`).

use crate::saat::An;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread;
use std::time::Duration;

/// Herkese açık, ücretsiz MQTT sunucuları (TCP 1883). Yalnızca şifreli duyurular gider.
pub const BROKERS: &[&str] = &["broker.emqx.io:1883", "broker.hivemq.com:1883", "test.mosquitto.org:1883"];

/// MQTT'de söylenen canlı tutma süresi (sn): sunucu bunun bir buçuk katı ses duymazsa bağlantıyı keser.
const CANLI: u16 = if cfg!(target_os = "android") { 600 } else { 60 };
/// Bilgisayarda ve ekrandaki telefonda nabzın aralığı
const ARALIK: Duration = Duration::from_secs(if cfg!(target_os = "android") { 55 } else { 25 });
/// Yoklamaya bu sürede yanıt vermeyen bağlantı kopmuştur.
const YANIT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
const PINGREQ: [u8; 2] = [0xC0, 0];
const PINGRESP: [u8; 2] = [0xD0, 0];

/// Ağ kaç kez değişti (Wi-Fi ↔ mobil veri) ve o sırada uyandırılacak bağlantılar
static AG: AtomicUsize = AtomicUsize::new(0);
static HEPSI: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

fn canlilar() -> Vec<Arc<Shared>> {
    HEPSI.lock().unwrap().iter().filter_map(Weak::upgrade).filter(|s| s.running.load(Ordering::SeqCst)).collect()
}

/// Ağ değişti: eski ağdaki bağlantılar kapatılıp beklemeden yeniden kurulur.
pub fn ag_degisti() {
    uyanik(Duration::from_secs(15));
    AG.fetch_add(1, Ordering::SeqCst);
    *UYUM.lock().unwrap() = Uyum::YENI;
    for c in canlilar().iter().flat_map(|s| &s.conns) {
        c.kapat();
        c.uyandir();
    }
}

// ── Nabız ──────────────────────────────────────────────────────────────────

/// Telefon arkada beklerken nabzın aralığı (ms). 0: ekranda ya da bilgisayarda
static ARKA: AtomicU64 = AtomicU64::new(0);
/// Nabzı Android'in alarmı vuruyor (`nabiz`'i o çağırtır)
static ALARMLI: AtomicBool = AtomicBool::new(false);
static SON_NABIZ: Mutex<An> = Mutex::new(An::SIFIR);
static KALP: Mutex<Option<thread::Thread>> = Mutex::new(None);
/// Bir bağlantıda bir şey oldu (veri geldi, kuruldu, koptu): nabız bunu bekler
static HABER: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());
static UYANIK: OnceLock<fn(Duration)> = OnceLock::new();
static NABIZDA: Mutex<Vec<Box<dyn Fn() -> bool + Send>>> = Mutex::new(Vec::new());

/// Telefon arkada beklerken her nabızda çağrılır: aralıklı işler (durum duyurusu, bekleyen mesajlar) nabza denk gelsin.
/// Yanlış dönerse bir daha çağrılmaz.
pub fn nabizda(f: impl Fn() -> bool + Send + 'static) {
    NABIZDA.lock().unwrap().push(Box::new(f));
}

/// Alarmla beklerken gelen veri için: `f` işlemciyi o süre uyanık tutar.
pub fn uyanik_tutan(f: fn(Duration)) {
    let _ = UYANIK.set(f);
}

fn uyanik(sure: Duration) {
    if let Some(f) = UYANIK.get().filter(|_| ALARMLI.load(Ordering::SeqCst)) {
        f(sure);
    }
}

/// Telefon arkada bekliyor: nabız `aralik`ta bir vurur, kopuk sunucular seyrek denenir. `alarmli`: nabzı dışarıdan bir
/// alarm vuruyor, işlemci arada uyuyabilir. `None`: ekrana dönüldü, bağlantılar hemen yoklanır.
pub fn arkada(aralik: Option<Duration>, alarmli: bool) {
    let yeni = aralik.map_or(0, |a| a.as_millis() as u64);
    let eski = ARKA.swap(yeni, Ordering::SeqCst);
    ALARMLI.store(alarmli && yeni > 0, Ordering::SeqCst);
    if yeni == 0 && eski != 0 {
        *SON_NABIZ.lock().unwrap() = An::SIFIR;
        for c in canlilar().iter().flat_map(|s| &s.conns) {
            c.sonraki.store(0, Ordering::SeqCst); // kopuk olanlar beklemeden denensin
            c.uyandir();
        }
    }
    if let Some(t) = &*KALP.lock().unwrap() {
        t.unpark();
    }
}

/// Nabzı alarm vuruyorsa aralığı
pub fn alarm_araligi() -> Option<Duration> {
    arka().filter(|_| ALARMLI.load(Ordering::SeqCst))
}

fn arka() -> Option<Duration> {
    Some(ARKA.load(Ordering::SeqCst)).filter(|a| *a > 0).map(Duration::from_millis)
}

/// Bağlantıların bu ağda ne kadar sessiz durabildiği. Yönlendiriciler ve telefon şebekeleri bir süre veri geçmeyen
/// bağlantıyı unutur; arama o zaman gelemez. İki dakikayla başlanır; ayrı bir deneme bağlantısı dört dakika sessiz kalıp
/// yaşıyorsa dört dakikaya çıkılır, bağlantılar kopuyorsa inilir.
#[derive(Debug, PartialEq)]
struct Uyum {
    basamak: usize,
    /// Daha uzunu denenmez: olmadı ya da kopmalar oldu
    denenmez: bool,
    kotu: u8,
}

const BASAMAK: [Duration; 3] = [Duration::from_secs(60), Duration::from_secs(120), Duration::from_secs(240)];
static UYUM: Mutex<Uyum> = Mutex::new(Uyum::YENI);
/// Sessiz bekletilen deneme bağlantısı, kurulduğu an ve ağ
static DENEME: Mutex<Option<(TcpStream, An, usize)>> = Mutex::new(None);

impl Uyum {
    const YENI: Uyum = Uyum { basamak: 1, denenmez: false, kotu: 0 };

    fn nabiz(&mut self, yoklanan: usize, olen: usize) {
        if olen == 0 {
            self.kotu = 0;
        } else if yoklanan >= 2 && olen * 2 >= yoklanan {
            // Biri ölmüşse sunucudandır; yarısı ölmüşse ağdan. Kısa aralıkta tek kötü nabız rastlantı sayılır.
            self.kotu += 1;
            if self.kotu >= if self.basamak == 2 { 1 } else { 2 } {
                *self = Uyum { basamak: self.basamak.saturating_sub(1), denenmez: true, kotu: 0 };
            }
        }
    }

    fn deneme(&mut self, yasadi: bool) {
        if yasadi {
            self.basamak = 2;
        } else {
            self.denenmez = true;
        }
    }
}

/// Arkada bekleyen telefon için bu ağda uygun nabız aralığı
pub fn uygun_aralik() -> Duration {
    BASAMAK[UYUM.lock().unwrap().basamak]
}

fn haber() {
    drop(HABER.0.lock().unwrap());
    HABER.1.notify_all();
}

/// `f` doğru olana ya da `son` gelene dek bekler.
fn haber_bekle(son: An, f: impl Fn() -> bool) {
    let mut g = HABER.0.lock().unwrap();
    while !f() {
        let kalan = son - An::simdi();
        if kalan.is_zero() {
            return;
        }
        g = HABER.1.wait_timeout(g, kalan).unwrap().0;
    }
}

/// Bütün bağlantıları aynı anda yoklar; yanıt vermeyenleri kapatır (hemen yeniden kurulurlar), kopuk olanlardan vakti
/// geleni denetir. Bitince (en çok `en_cok` sonra) döner.
pub fn nabiz(en_cok: Duration) {
    static TEK: Mutex<()> = Mutex::new(());
    let _tek = TEK.lock().unwrap_or_else(|e| e.into_inner());
    let bas = An::simdi();
    *SON_NABIZ.lock().unwrap() = bas;
    if arka().is_some() {
        NABIZDA.lock().unwrap().retain(|f| f());
    }
    let mut yoklanan = Vec::new();
    for s in canlilar() {
        for c in &s.conns {
            let once = (c.nesil.load(Ordering::SeqCst), c.gelen.load(Ordering::SeqCst));
            let bagli = c.stream.lock().unwrap().as_mut().map(|st| st.write_all(&PINGREQ).is_ok());
            match bagli {
                Some(yazildi) => {
                    if !yazildi {
                        c.kapat();
                    }
                    yoklanan.push((s.clone(), c.clone(), once));
                }
                None => c.uyandir(),
            }
        }
    }
    let yanitsiz = |c: &Conn, once: (u32, u32)| (c.nesil.load(Ordering::SeqCst), c.gelen.load(Ordering::SeqCst)) == once;
    haber_bekle(bas + YANIT.min(en_cok), || !yoklanan.iter().any(|(_, c, o)| yanitsiz(c, *o)));
    let mut olen = 0;
    for (_, c, o) in &yoklanan {
        if yanitsiz(c, *o) {
            c.kapat();
        }
        olen += (yanitsiz(c, *o) || c.nesil.load(Ordering::SeqCst) != o.0) as usize;
    }
    if let Some(aralik) = arka() {
        UYUM.lock().unwrap().nabiz(yoklanan.len(), olen);
        if olen > 0 {
            // Uyanıkken yeniden kurulsunlar
            haber_bekle(bas + en_cok, || yoklanan.iter().all(|(s, c, _)| c.stream.lock().unwrap().is_some() || !s.running.load(Ordering::SeqCst)));
        } else if aralik == BASAMAK[1] && !yoklanan.is_empty() {
            uzun_dene(&yoklanan[0].1.name);
        }
    }
}

/// Deneme bağlantısı: kurulur, `BASAMAK[2]` kadar hiç kullanılmaz, sonra hâlâ yaşayıp yaşamadığına bakılır.
fn uzun_dene(sunucu: &str) {
    let mut d = DENEME.lock().unwrap();
    let ag = AG.load(Ordering::SeqCst);
    match d.take().filter(|d| d.2 == ag) {
        _ if UYUM.lock().unwrap().denenmez => {}
        None => *d = baglan(sunucu, || true).map(|(st, _)| (st, An::simdi(), ag)),
        Some((mut st, bas, _)) if bas.gecen() + Duration::from_secs(5) >= BASAMAK[2] => {
            let _ = st.set_read_timeout(Some(YANIT));
            let mut b = [0u8; 2];
            let yasadi = st.write_all(&PINGREQ).is_ok() && st.read_exact(&mut b).is_ok() && b == PINGRESP;
            if AG.load(Ordering::SeqCst) == ag {
                UYUM.lock().unwrap().deneme(yasadi);
            }
        }
        bekleyen => *d = bekleyen,
    }
}

/// Alarm yokken nabzı bu iş parçacığı vurur. Alarm varken yalnızca yedektir: alarm gecikirse telefon uyanıkken devreye girer.
fn kalp() {
    loop {
        let aralik = arka().unwrap_or(ARALIK);
        let aralik = if ALARMLI.load(Ordering::SeqCst) { aralik * 3 / 2 } else { aralik };
        let gecen = SON_NABIZ.lock().unwrap().gecen();
        if gecen < aralik {
            thread::park_timeout(aralik - gecen);
        } else {
            nabiz(YANIT);
        }
        let mut k = KALP.lock().unwrap();
        if canlilar().is_empty() {
            *k = None;
            return;
        }
    }
}

// ── Bağlantılar ────────────────────────────────────────────────────────────

/// Gelen mesaj: (alt konu = gönderenin kimliği, içerik). İçerik boşsa duyuru silinmiştir.
pub type OnMessage = Arc<dyn Fn(&str, &[u8]) + Send + Sync>;
/// Birden çok konuda: (konunun sırası, alt konu, içerik)
pub type OnMessageCoklu = Arc<dyn Fn(usize, &str, &[u8]) + Send + Sync>;
/// Büyük veri tek sunucudan gider: önce art arda gelen mesajları eksiksiz ileten sunucular
const SIRA: [usize; 3] = [1, 2, 0];

thread_local! {
    static GELEN_YOL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `OnMessage` içindeyken: mesaj hangi sunucudan geldi (bkz. `Signal::yayinla_yol`)
pub fn gelen_yol() -> usize {
    GELEN_YOL.get()
}

/// Bağlı sunucu sayısı değişti
pub type OnBaglanti = Arc<dyn Fn() + Send + Sync>;

struct Conn {
    name: String,
    stream: Mutex<Option<TcpStream>>,
    is: Mutex<Option<thread::Thread>>,
    /// Kaçıncı bağlantı ve kaç kez veri geldi: yoklamaya yanıt bundan anlaşılır
    nesil: AtomicU32,
    gelen: AtomicU32,
    /// Kopuksa yeniden denenecek an (ms)
    sonraki: AtomicU64,
}

/// Bağlantıyı kapatır ve onu okuyan iş parçacığını uyandırır. Windows'ta `shutdown` bekleyen okumayı uyandırmaz: karşı taraf
/// da kapatana dek sürerdi, ölü bir bağlantıda ise çok sonra.
fn kes(st: &TcpStream) {
    let _ = st.shutdown(Shutdown::Both);
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows::Win32::{Foundation::HANDLE, System::IO::CancelIoEx};
        let _ = unsafe { CancelIoEx(HANDLE(st.as_raw_socket() as _), None) };
    }
}

impl Conn {
    fn kapat(&self) {
        if let Some(st) = self.stream.lock().unwrap().as_ref() {
            kes(st);
        }
    }
    fn uyandir(&self) {
        if let Some(t) = self.is.lock().unwrap().as_ref() {
            t.unpark();
        }
    }
}

struct Shared {
    bases: Vec<String>,
    /// Abone olunan konular (MQTT süzgeçleri). Abone olurken ve değişirken kilitli tutulur.
    suzgec: Mutex<Vec<String>>,
    running: AtomicBool,
    conns: Vec<Arc<Conn>>,
    connected: AtomicUsize,
    on_msg: OnMessageCoklu,
    on_bag: OnBaglanti,
}

pub struct Signal {
    s: Arc<Shared>,
    handles: Mutex<Vec<thread::JoinHandle<()>>>,
}

fn rand_hex(n: usize) -> String {
    use sha2::{Digest, Sha256};
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let h = Sha256::digest(format!("{t}:{}:{:p}", std::process::id(), &t));
    h.iter().take(n.div_ceil(2)).map(|b| format!("{b:02x}")).collect::<String>()[..n].to_string()
}

fn put_str(v: &mut Vec<u8>, s: &[u8]) {
    v.extend_from_slice(&(s.len() as u16).to_be_bytes());
    v.extend_from_slice(s);
}

/// MQTT paketi: [tür][kalan uzunluk (değişken)][gövde]
fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![kind];
    let mut n = body.len();
    loop {
        let mut b = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            b |= 0x80;
        }
        v.push(b);
        if n == 0 {
            break;
        }
    }
    v.extend_from_slice(body);
    v
}

fn connect_packet(client_id: &str) -> Vec<u8> {
    let mut b = Vec::new();
    put_str(&mut b, b"MQTT");
    b.push(4); // 3.1.1
    b.push(0x02); // temiz oturum
    b.extend_from_slice(&CANLI.to_be_bytes());
    put_str(&mut b, client_id.as_bytes());
    packet(0x10, &b)
}

/// SUBSCRIBE (`abone`) ya da UNSUBSCRIBE paketleri; paket başına en çok 8 konu (bazı sunucular fazlasını almaz)
fn abone_paketleri(abone: bool, konular: &[String]) -> Vec<u8> {
    static NO: AtomicU32 = AtomicU32::new(0);
    let mut v = Vec::new();
    for parca in konular.chunks(8) {
        let no = (NO.fetch_add(1, Ordering::Relaxed) % 0xffff) as u16 + 1;
        let mut b = no.to_be_bytes().to_vec();
        for k in parca {
            put_str(&mut b, k.as_bytes());
            if abone {
                b.push(0); // QoS 0
            }
        }
        v.extend(packet(if abone { 0x82 } else { 0xA2 }, &b));
    }
    v
}

fn publish_packet(topic: &str, payload: &[u8], retain: bool) -> Vec<u8> {
    let mut b = Vec::with_capacity(topic.len() + payload.len() + 2);
    put_str(&mut b, topic.as_bytes());
    b.extend_from_slice(payload);
    packet(if retain { 0x31 } else { 0x30 }, &b)
}

/// Tampondan bir tam MQTT paketi çıkarır: (tür baytı, gövde). Eksikse None.
fn take_packet(buf: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    if buf.len() < 2 {
        return None;
    }
    let (mut len, mut mul, mut i) = (0usize, 1usize, 1usize);
    loop {
        let b = *buf.get(i)?;
        len += (b & 0x7f) as usize * mul;
        mul *= 128;
        i += 1;
        if b & 0x80 == 0 {
            break;
        }
        if i > 4 {
            buf.clear(); // bozuk akış
            return None;
        }
    }
    if buf.len() < i + len {
        return None;
    }
    let kind = buf[0];
    let body = buf[i..i + len].to_vec();
    buf.drain(..i + len);
    Some((kind, body))
}

fn sunucular() -> Vec<String> {
    #[cfg(test)]
    if let Some(s) = sahte::ADRESLER.get() {
        return s.clone();
    }
    BROKERS.iter().map(|b| b.to_string()).collect()
}

impl Signal {
    /// `base`: oda konusu (ör. "mokoko/v1/ab12…"). Abonelik `base/+`.
    pub fn start(base: String, on_msg: OnMessage) -> Signal {
        Self::coklu(vec![base], Arc::new(move |_, sub, p| on_msg(sub, p)))
    }

    /// Tek bağlantıdan birden çok konu (ekipler). Yayın `yayinla` ile.
    pub fn coklu(bases: Vec<String>, on_msg: OnMessageCoklu) -> Signal {
        Self::izlenen(bases, on_msg, Arc::new(|| {}))
    }

    /// `on_bag`: bağlı sunucu sayısı değişince çağrılır.
    pub fn izlenen(bases: Vec<String>, on_msg: OnMessageCoklu, on_bag: OnBaglanti) -> Signal {
        let conns: Vec<Arc<Conn>> = sunucular()
            .into_iter()
            .map(|name| {
                Arc::new(Conn {
                    name,
                    stream: Mutex::new(None),
                    is: Mutex::new(None),
                    nesil: AtomicU32::new(0),
                    gelen: AtomicU32::new(0),
                    sonraki: AtomicU64::new(0),
                })
            })
            .collect();
        let suzgec = Mutex::new(bases.iter().map(|b| format!("{b}/+")).collect());
        let s = Arc::new(Shared { bases, suzgec, running: AtomicBool::new(true), conns, connected: AtomicUsize::new(0), on_msg, on_bag });
        {
            let mut h = HEPSI.lock().unwrap();
            h.retain(|w| w.strong_count() > 0);
            h.push(Arc::downgrade(&s));
        }
        let mut handles = Vec::new();
        for c in &s.conns {
            let (s2, c2) = (s.clone(), c.clone());
            handles.push(
                thread::Builder::new()
                    .name("mokoko-sinyal".into())
                    .spawn(move || broker_loop(s2, c2))
                    .expect("iş parçacığı açılamadı"),
            );
        }
        let mut k = KALP.lock().unwrap();
        if k.is_none() {
            *SON_NABIZ.lock().unwrap() = An::simdi();
            *k = thread::Builder::new().name("gos-nabiz".into()).spawn(kalp).ok().map(|h| h.thread().clone());
        }
        Signal { s, handles: Mutex::new(handles) }
    }

    /// Bağlı sunucu sayısı.
    pub fn connected(&self) -> usize {
        self.s.connected.load(Ordering::SeqCst)
    }

    /// Dinlenen konuları (MQTT süzgeçleri) değiştirir; yalnızca farkı sunuculara gider. Yeni eklenen konuların kalıcı
    /// duyuruları yeniden gelir.
    pub fn dinle(&self, yeni: Vec<String>) {
        let mut eski = self.s.suzgec.lock().unwrap();
        let fark = |a: &[String], b: &[String]| a.iter().filter(|x| !b.contains(x)).cloned().collect::<Vec<_>>();
        let mut pkt = abone_paketleri(true, &fark(&yeni, &eski));
        pkt.extend(abone_paketleri(false, &fark(&eski, &yeni)));
        *eski = yeni;
        self.gonder(&pkt);
    }

    /// `konular`ın kalıcı duyurularını tek bir sunucudan yeniden ister. `birak`: aboneliği geri al.
    pub fn yeniden_iste(&self, konular: &[String], birak: bool) {
        let suzgec = self.s.suzgec.lock().unwrap();
        let konular: Vec<String> = konular.iter().filter(|k| !suzgec.contains(k)).cloned().collect();
        let pkt = abone_paketleri(!birak, &konular);
        for c in &self.s.conns {
            if c.stream.lock().unwrap().as_mut().is_some_and(|st| st.write_all(&pkt).is_ok()) && !birak {
                return;
            }
        }
    }

    /// `base/<sub>` konusuna yayınlar (bağlı tüm sunuculara).
    pub fn publish(&self, sub: &str, payload: &[u8], retain: bool) {
        self.yayinla(&format!("{}/{sub}", self.s.bases[0]), payload, retain);
    }

    /// Tam konuya yayınlar (bağlı tüm sunuculara).
    pub fn yayinla(&self, konu: &str, payload: &[u8], retain: bool) {
        self.gonder(&publish_packet(konu, payload, retain));
    }

    /// Bağlı sunuculardan `n`. sıradaki (sondan sonra başa döner)
    pub fn yol(&self, n: usize) -> Option<usize> {
        let bagli: Vec<usize> = SIRA.into_iter().filter(|i| self.s.conns.get(*i).is_some_and(|c| c.stream.lock().unwrap().is_some())).collect();
        bagli.get(n % bagli.len().max(1)).copied()
    }

    /// Yalnızca bir sunucuya yayınlar. Ona bağlı değilsek yanlış döner.
    pub fn yayinla_yol(&self, yol: usize, konu: &str, payload: &[u8]) -> bool {
        let Some(c) = self.s.conns.get(yol) else { return false };
        let pkt = publish_packet(konu, payload, false);
        c.stream.lock().unwrap().as_mut().is_some_and(|st| st.write_all(&pkt).is_ok())
    }

    fn gonder(&self, pkt: &[u8]) {
        if pkt.is_empty() {
            return;
        }
        for c in &self.s.conns {
            if let Some(st) = c.stream.lock().unwrap().as_mut() {
                let _ = st.write_all(pkt);
            }
        }
    }

    /// Bağlantıları kapatır. Önce kalıcı duyuruyu silmek için `publish(…, &[], true)` çağırın.
    pub fn stop(&self) {
        self.s.running.store(false, Ordering::SeqCst);
        let hs: Vec<_> = self.handles.lock().unwrap().drain(..).collect();
        for (c, h) in self.s.conns.iter().zip(hs) {
            let bagli = c.stream.lock().unwrap().as_mut().map(|st| {
                let _ = st.write_all(&[0xE0, 0x00]); // DISCONNECT
                kes(st);
            });
            h.thread().unpark();
            // Henüz bağlanmaya çalışan (ör. çökmüş bir sunucuya) birkaç saniye takılabilir: beklenmez, kendisi biter.
            if bagli.is_some() {
                let _ = h.join();
            }
        }
        if let Some(t) = &*KALP.lock().unwrap() {
            t.unpark(); // son bağlantıysa o da bitsin
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Art arda `n` boşa çıkan denemeden sonraki bekleme. Arkada bekleyen telefonda ilk üçünden sonra nabızlara kalır
/// (en çok dört nabızda bir): açılmayan bir sunucu pili harcamasın.
fn geri_cekil(n: u32, arka: Option<Duration>) -> Duration {
    match arka {
        Some(aralik) if n > 3 => (aralik * (1 << (n - 4).min(2))).saturating_sub(Duration::from_secs(20)),
        _ => Duration::from_secs((1 << (n - 1).min(5)).min(30)),
    }
}

/// Bir sunucuya bağlanır, abone olur, mesajları okur; koparsa artan aralıklarla yeniden dener.
fn broker_loop(s: Arc<Shared>, c: Arc<Conn>) {
    let mut bosa = 0;
    *c.is.lock().unwrap() = Some(thread::current());
    let surer = || s.running.load(Ordering::SeqCst);
    while surer() {
        let ag = AG.load(Ordering::SeqCst);
        if session(&s, &c) {
            bosa = 0;
        }
        bosa += 1;
        c.sonraki.store((An::simdi() + geri_cekil(bosa, arka())).ms(), Ordering::SeqCst);
        haber();
        while surer() {
            let kalan = c.sonraki.load(Ordering::SeqCst).saturating_sub(An::simdi().ms());
            if AG.load(Ordering::SeqCst) != ag {
                bosa = 0; // ağ değiştiyse beklenmez
                break;
            }
            if kalan == 0 {
                break;
            }
            thread::park_timeout(Duration::from_millis(kalan));
        }
    }
}

/// Sunucuya bağlanıp MQTT oturumunu açar. Bağlantıyı ve onaydan sonra gelmiş baytları verir.
fn baglan(sunucu: &str, surer: impl Fn() -> bool) -> Option<(TcpStream, Vec<u8>)> {
    let addr = sunucu.to_socket_addrs().ok()?.find(|x| x.is_ipv4())?;
    let mut st = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok()?;
    let _ = st.set_nodelay(true);
    let _ = st.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = st.set_write_timeout(Some(Duration::from_secs(5)));
    st.write_all(&connect_packet(&format!("mokoko-{}", rand_hex(12)))).ok()?;
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 1024];
    let bas = An::simdi();
    // CONNACK bekle
    while bas.gecen() < Duration::from_secs(6) && surer() {
        match st.read(&mut tmp) {
            Ok(0) => return None,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => return None,
        }
        if let Some((k, body)) = take_packet(&mut buf) {
            return (k == 0x20 && body.len() >= 2 && body[1] == 0).then_some((st, buf));
        }
    }
    None
}

/// Tek bir bağlantı oturumu. Bağlantı kurulduysa true (koptuğunda döner).
fn session(s: &Shared, c: &Conn) -> bool {
    let surer = || s.running.load(Ordering::SeqCst);
    let Some((mut asil, mut buf)) = baglan(&c.name, surer) else { return false };
    // Kopya yalnızca okur. Windows'ta yeni kurulmuş bağlantının kopyası kimi zaman kapatılamıyor (WSAENOTCONN).
    let Ok(mut st) = asil.try_clone() else { return false };
    let _ = st.set_read_timeout(None); // canlı tutma ve kopukluk denetimi: `nabiz`
    {
        // Abonelikler bu sırada değişmesin: `dinle` ya bizden önce biter ya da bağlantıyı görür.
        let suzgec = s.suzgec.lock().unwrap();
        if asil.write_all(&abone_paketleri(true, &suzgec)).is_err() {
            return false;
        }
        c.nesil.fetch_add(1, Ordering::SeqCst);
        *c.stream.lock().unwrap() = Some(asil);
        if !surer() {
            *c.stream.lock().unwrap() = None;
            return false; // `stop` bağlantıyı görmeden geçmiş olabilir
        }
    }
    GELEN_YOL.set(s.conns.iter().position(|x| x.name == c.name).unwrap_or(0));
    s.connected.fetch_add(1, Ordering::SeqCst);
    (s.on_bag)();
    haber();
    let mut tmp = [0u8; 4096];
    loop {
        while let Some((k, body)) = take_packet(&mut buf) {
            if surer() {
                mesaj(s, k, &body);
            }
        }
        match st.read(&mut tmp) {
            Ok(n) if n > 0 => {
                buf.extend_from_slice(&tmp[..n]);
                c.gelen.fetch_add(1, Ordering::SeqCst);
                haber();
                if tmp[..n] != PINGRESP {
                    uyanik(Duration::from_secs(5)); // gelen çağrı işlenip bildirilene dek
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            _ => break,
        }
    }
    if surer() {
        uyanik(Duration::from_secs(12)); // yeniden bağlanana dek
    }
    *c.stream.lock().unwrap() = None;
    s.connected.fetch_sub(1, Ordering::SeqCst);
    if surer() {
        (s.on_bag)();
    }
    true
}

/// Gelen bir paket; yayın (PUBLISH) değilse önemsizdir.
fn mesaj(s: &Shared, k: u8, body: &[u8]) {
    if k & 0xF0 != 0x30 || body.len() < 2 {
        return;
    }
    let tl = u16::from_be_bytes([body[0], body[1]]) as usize;
    let Some(topic) = body.get(2..2 + tl).and_then(|t| std::str::from_utf8(t).ok()) else { return };
    let p = 2 + tl + if (k >> 1) & 3 > 0 { 2 } else { 0 }; // QoS > 0: paket kimliği
    let sub = s.bases.iter().enumerate().find_map(|(i, b)| Some((i, topic.strip_prefix(b.as_str())?.strip_prefix('/')?)));
    if let (Some((i, sub)), Some(payload)) = (sub, body.get(p..)) {
        (s.on_msg)(i, sub, payload);
    }
}

/// Testler için bu süreçte çalışan küçük MQTT sunucuları. `baslat`tan sonra bütün `Signal`ler bunlara bağlanır.
#[cfg(test)]
pub(crate) mod sahte {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;

    pub static ADRESLER: OnceLock<Vec<String>> = OnceLock::new();
    static SUNUCULAR: OnceLock<Vec<Arc<Sunucu>>> = OnceLock::new();

    #[derive(Default)]
    pub struct Sunucu {
        istemciler: Mutex<Vec<Istemci>>,
        sira: AtomicUsize,
        kalici: Mutex<HashMap<String, Vec<u8>>>,
        pub ping: AtomicUsize,
        /// İstemcilere iletilen yayınlar
        pub iletilen: AtomicUsize,
    }

    struct Istemci {
        /// Adresiyle aranmaz: sıfırlanan bağlantının adresi Linux'ta sorulamaz
        kim: usize,
        st: TcpStream,
        abone: Vec<String>,
        /// Yönlendirici bu bağlantıyı unutmuş gibi: iki yönde de hiçbir şey geçmez
        unutuldu: bool,
    }

    pub fn baslat() -> &'static [Arc<Sunucu>] {
        SUNUCULAR.get_or_init(|| {
            let mut adresler = vec![];
            let sunucular = (0..3)
                .map(|_| {
                    let l = TcpListener::bind("127.0.0.1:0").unwrap();
                    adresler.push(l.local_addr().unwrap().to_string());
                    let s = Arc::new(Sunucu::default());
                    let s2 = s.clone();
                    thread::spawn(move || {
                        for st in l.incoming().flatten() {
                            let s = s2.clone();
                            thread::spawn(move || s.istemci(st));
                        }
                    });
                    s
                })
                .collect();
            ADRESLER.set(adresler).unwrap();
            sunucular
        })
    }

    fn uyar(suzgec: &str, konu: &str) -> bool {
        match suzgec.strip_suffix('+') {
            Some(bas) => konu.strip_prefix(bas).is_some_and(|k| !k.contains('/')),
            None => suzgec == konu,
        }
    }

    impl Sunucu {
        /// `konu`yu dinleyen bağlantılar unutulur.
        pub fn unut(&self, konu: &str) {
            for i in self.istemciler.lock().unwrap().iter_mut().filter(|i| i.abone.iter().any(|a| uyar(a, konu))) {
                i.unutuldu = true;
            }
        }

        pub fn dinleyen(&self, konu: &str) -> usize {
            self.istemciler.lock().unwrap().iter().filter(|i| !i.unutuldu && i.abone.iter().any(|a| uyar(a, konu))).count()
        }

        fn istemci(&self, mut st: TcpStream) {
            let yeni = Istemci { kim: self.sira.fetch_add(1, Ordering::SeqCst), st: st.try_clone().unwrap(), abone: vec![], unutuldu: false };
            let kendi = yeni.kim;
            self.istemciler.lock().unwrap().push(yeni);
            let (mut buf, mut tmp) = (vec![], [0u8; 4096]);
            while let Ok(n @ 1..) = st.read(&mut tmp) {
                buf.extend_from_slice(&tmp[..n]);
                while let Some((k, b)) = take_packet(&mut buf) {
                    let mut hepsi = self.istemciler.lock().unwrap();
                    let i = hepsi.iter_mut().find(|i| i.kim == kendi).unwrap();
                    if i.unutuldu {
                        continue;
                    }
                    let konular = |b: &[u8], ek: usize| {
                        let (mut p, mut v) = (2, vec![]);
                        while p + 2 <= b.len() {
                            let n = u16::from_be_bytes([b[p], b[p + 1]]) as usize;
                            v.push(String::from_utf8(b[p + 2..p + 2 + n].to_vec()).unwrap());
                            p += 2 + n + ek;
                        }
                        v
                    };
                    match k & 0xF0 {
                        // Karşı uç kapanmış olabilir: yazılamaması hata değildir
                        0x10 => drop(i.st.write_all(&[0x20, 2, 0, 0])),
                        0xC0 => {
                            self.ping.fetch_add(1, Ordering::SeqCst);
                            let _ = i.st.write_all(&PINGRESP);
                        }
                        0x80 => {
                            for a in konular(&b, 1) {
                                for (konu, v) in self.kalici.lock().unwrap().iter().filter(|(k, _)| uyar(&a, k)) {
                                    self.iletilen.fetch_add(1, Ordering::SeqCst);
                                    let _ = i.st.write_all(&publish_packet(konu, v, true));
                                }
                                i.abone.push(a);
                            }
                        }
                        0xA0 => {
                            let birakilan = konular(&b, 0);
                            i.abone.retain(|a| !birakilan.contains(a));
                        }
                        0x30 => {
                            let n = u16::from_be_bytes([b[0], b[1]]) as usize;
                            let (konu, v) = (std::str::from_utf8(&b[2..2 + n]).unwrap(), &b[2 + n..]);
                            if k & 1 == 1 {
                                let mut kalici = self.kalici.lock().unwrap();
                                if v.is_empty() { kalici.remove(konu) } else { kalici.insert(konu.into(), v.into()) };
                            }
                            for i in hepsi.iter_mut().filter(|i| !i.unutuldu && i.abone.iter().any(|a| uyar(a, konu))) {
                                self.iletilen.fetch_add(1, Ordering::SeqCst);
                                let _ = i.st.write_all(&publish_packet(konu, v, false));
                            }
                        }
                        _ => {}
                    }
                }
            }
            self.istemciler.lock().unwrap().retain(|i| i.kim != kendi);
        }
    }

    pub fn bekle(ne: &str, sn: u64, f: impl Fn() -> bool) {
        let bas = An::simdi();
        while !f() {
            assert!(bas.gecen() < Duration::from_secs(sn), "olmadı: {ne}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn uyum() {
        let mut u = Uyum::YENI;
        // Tek sunucunun ölmesi ağdan sayılmaz; yarısı iki nabız üst üste ölürse aralık kısalır ve uzunu denenmez
        for _ in 0..5 {
            u.nabiz(3, 1);
        }
        assert_eq!(u, Uyum::YENI);
        u.nabiz(6, 4);
        u.nabiz(6, 0);
        u.nabiz(6, 4);
        assert_eq!((u.basamak, u.denenmez), (1, false));
        u.nabiz(6, 3);
        assert_eq!((u.basamak, u.denenmez), (0, true));
        u.nabiz(6, 6);
        u.nabiz(6, 6);
        assert_eq!(u.basamak, 0);
        // Deneme yaşadıysa uzar; uzunken ilk kopmada geri inilir
        let mut u = Uyum::YENI;
        u.deneme(true);
        assert_eq!((u.basamak, u.denenmez), (2, false));
        u.nabiz(3, 2);
        assert_eq!((u.basamak, u.denenmez), (1, true));
        let mut u = Uyum::YENI;
        u.deneme(false);
        assert_eq!((u.basamak, u.denenmez), (1, true));
    }

    #[test]
    fn geri_cekilme() {
        let sn = |n, a| geri_cekil(n, a).as_secs();
        assert_eq!([1, 2, 3, 4, 5, 6, 40].map(|n| sn(n, None)), [1, 2, 4, 8, 16, 30, 30]);
        let a = Some(Duration::from_secs(120));
        assert_eq!([1, 2, 3, 4, 5, 6, 40].map(|n| sn(n, a)), [1, 2, 4, 100, 220, 460, 460]);
    }

    /// Yayınlar, kalıcı duyurular, dinlenen konuların değişmesi; yönlendiricinin unuttuğu bağlantının nabızla fark
    /// edilip yeniden kurulması. Yerel sunucularla.
    /// Karşı taraf hiç kapatmasa da okuma hemen uyanır (internet sessizce kopunca odadan çıkmak beklemesin).
    #[test]
    fn kapatma_okumayi_uyandirir() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        for i in 0..40 {
            let asil = TcpStream::connect_timeout(&l.local_addr().unwrap(), Duration::from_secs(5)).unwrap();
            let mut okuyan = asil.try_clone().unwrap();
            let _karsi = l.accept().unwrap();
            let h = thread::spawn(move || okuyan.read(&mut [0u8; 8]));
            thread::sleep(Duration::from_millis(i % 4));
            let bas = Instant::now();
            kes(&asil);
            sahte::bekle("okuma bitsin", 2, || h.is_finished());
            assert!(bas.elapsed() < Duration::from_millis(500), "{:?}", bas.elapsed());
        }
    }

    #[test]
    fn yerel_sunucu() {
        let sunucular = sahte::baslat();
        let gelen = Arc::new(Mutex::new(Vec::<String>::new()));
        let (g2, bag) = (gelen.clone(), Arc::new(AtomicUsize::new(0)));
        let b2 = bag.clone();
        let base = format!("t/{}", rand_hex(16));
        let a = Signal::start(base.clone(), Arc::new(|_, _| {}));
        sahte::bekle("A bağlansın", 5, || a.connected() == 3);
        a.publish("aaaa", b"merhaba", true);
        let b = Signal::izlenen(
            vec!["t/baska".into(), base.clone()],
            Arc::new(move |i, sub, p| g2.lock().unwrap().push(format!("{i} {sub} {}", String::from_utf8_lossy(p)))),
            Arc::new(move || {
                b2.fetch_add(1, Ordering::SeqCst);
            }),
        );
        let kac = |x: &str| gelen.lock().unwrap().iter().filter(|g| *g == x).count();
        sahte::bekle("kalıcı duyuru üç sunucudan", 5, || kac("1 aaaa merhaba") == 3);
        assert_eq!((b.connected(), bag.load(Ordering::SeqCst)), (3, 3));

        // Yalnızca "m-x": durum duyuruları gelmez, çağrı gelir
        b.dinle(vec![format!("{base}/m-x")]);
        sahte::bekle("abonelik değişsin", 5, || sunucular.iter().all(|s| s.dinleyen(&format!("{base}/aaaa")) == 1));
        a.publish("aaaa", b"sessiz", true);
        a.publish("m-x", b"cal", false);
        sahte::bekle("çağrı", 5, || kac("1 m-x cal") == 3);
        assert_eq!(kac("1 aaaa sessiz"), 0);
        // Tek sunucudan bir kez istenir, sonra bırakılır
        b.yeniden_iste(&[format!("{base}/+")], false);
        sahte::bekle("yenileme", 5, || kac("1 aaaa sessiz") == 1);
        b.yeniden_iste(&[format!("{base}/+")], true);
        sahte::bekle("yenileme bitsin", 5, || sunucular.iter().all(|s| s.dinleyen(&format!("{base}/aaaa")) == 1));
        // Yeniden hepsi: kalıcı duyuru yine üç sunucudan gelir
        b.dinle(vec![format!("{base}/+")]);
        sahte::bekle("hepsi", 5, || kac("1 aaaa sessiz") == 4);

        // İki sunucudaki bağlantı sessizce ölür: nabız fark eder, yenisi kurulur ve aboneliği taşır
        sunucular[0].unut(&format!("{base}/m-x"));
        sunucular[1].unut(&format!("{base}/m-x"));
        a.publish("m-x", b"kayip", false);
        nabiz(Duration::from_secs(5));
        sahte::bekle("yeniden bağlansın", 5, || a.connected() == 3 && b.connected() == 3 && sunucular.iter().all(|s| s.dinleyen(&format!("{base}/m-x")) == 2));
        a.publish("m-x", b"yeni", false);
        sahte::bekle("yeni bağlantıdan", 5, || kac("1 m-x yeni") == 3);

        // Ağ değişince hemen yeniden kurulur
        let once = bag.load(Ordering::SeqCst);
        ag_degisti();
        sahte::bekle("ağ değişti", 5, || bag.load(Ordering::SeqCst) >= once + 6 && b.connected() == 3);
        b.stop();
        a.stop();
        assert_eq!(a.connected(), 0);
    }

    #[test]
    fn kalan_uzunluk() {
        for n in [0usize, 1, 127, 128, 300, 16383, 16384, 70000] {
            let p = packet(0x30, &vec![7u8; n]);
            let mut b = p.clone();
            b.extend_from_slice(&[1, 2, 3]);
            let (k, body) = take_packet(&mut b).unwrap();
            assert_eq!((k, body.len()), (0x30, n));
            assert_eq!(b, vec![1, 2, 3]);
        }
        let mut eksik = packet(0x30, &[1, 2, 3, 4]);
        eksik.pop();
        assert!(take_packet(&mut eksik).is_none());
    }

    /// Gerçek sunucularla: iki istemci aynı konuda birbirinin kalıcı duyurusunu görür. (İnternet gerekir.)
    #[test]
    #[ignore]
    fn gercek_sunucu() {
        let base = format!("mokoko/test/{}", rand_hex(16));
        let got = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
        let g2 = got.clone();
        let a = Signal::start(base.clone(), Arc::new(|_, _| {}));
        let t0 = Instant::now();
        while a.connected() == 0 && t0.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(100));
        }
        println!("A: {} sunucu", a.connected());
        a.publish("aaaa", b"merhaba", true);
        thread::sleep(Duration::from_millis(500));
        let b = Signal::start(base, Arc::new(move |sub, p| g2.lock().unwrap().push((sub.to_string(), p.to_vec()))));
        let t0 = Instant::now();
        while got.lock().unwrap().is_empty() && t0.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(100));
        }
        println!("B: {} sunucu, {:?} sonra {} mesaj", b.connected(), t0.elapsed(), got.lock().unwrap().len());
        assert!(got.lock().unwrap().iter().any(|(s, p)| s == "aaaa" && p == b"merhaba"));
        a.publish("aaaa", &[], true); // kalıcı duyuruyu sil
        thread::sleep(Duration::from_millis(300));
    }
}
