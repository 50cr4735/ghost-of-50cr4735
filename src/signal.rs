//! Oda buluşması (sinyal): herkese açık, ücretsiz MQTT sunucuları üzerinden adres paylaşımı.
//!
//! Aynı oda adını ve parolayı yazan herkes aynı **konuya** (topic) abone olur. Konu adı, oda adı ve
//! paroladan türetilen anahtarın özetidir; sunucu oda adını göremez. Her kişi kendi alt konusuna
//! (`<konu>/<kimlik>`) **kalıcı** (retained) bir duyuru bırakır: sonradan katılan biri abone olur olmaz
//! odadakilerin hepsini görür. Duyurular oda anahtarıyla şifrelidir (adresler sunucuya açık gitmez).
//! **Ses bu sunuculardan geçmez**; yalnızca kimin hangi adreste olduğu paylaşılır.
//!
//! MQTT 3.1.1'in yalnızca gereken kısmı burada elle yazıldı (CONNECT, SUBSCRIBE, PUBLISH QoS 0,
//! PINGREQ). Aynı anda birkaç sunucuya bağlanılır; biri çökse de buluşma çalışır.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// Herkese açık, ücretsiz MQTT sunucuları (TCP 1883). Yalnızca şifreli duyurular gider.
pub const BROKERS: &[&str] = &["broker.emqx.io:1883", "broker.hivemq.com:1883", "test.mosquitto.org:1883"];

/// Okuma en çok bu sürede bir uyanır: canlı tutma ve kopan bağlantı denetimi için. (`stop` bağlantıyı kapatıp hemen uyandırır.)
/// Telefonda daha seyrek: her uyanış pil harcar.
const UYANMA: Duration = Duration::from_secs(if cfg!(target_os = "android") { 20 } else { 5 });

/// Ağ kaç kez değişti (Wi-Fi ↔ mobil veri) ve o sırada uyandırılacak bağlantılar
static AG: AtomicUsize = AtomicUsize::new(0);
static HEPSI: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

/// Ağ değişti: eski ağdaki bağlantılar kapatılıp beklemeden yeniden kurulur.
pub fn ag_degisti() {
    AG.fetch_add(1, Ordering::SeqCst);
    let hepsi: Vec<_> = HEPSI.lock().unwrap().iter().filter_map(Weak::upgrade).collect();
    for c in hepsi.iter().flat_map(|s| &s.conns) {
        if let Some(st) = c.stream.lock().unwrap().as_ref() {
            let _ = st.shutdown(std::net::Shutdown::Both);
        }
        if let Some(t) = c.is.lock().unwrap().as_ref() {
            t.unpark();
        }
    }
}

/// Gelen mesaj: (alt konu = gönderenin kimliği, içerik). İçerik boşsa duyuru silinmiştir.
pub type OnMessage = Arc<dyn Fn(&str, &[u8]) + Send + Sync>;
/// Birden çok konuda: (konunun sırası, alt konu, içerik)
pub type OnMessageCoklu = Arc<dyn Fn(usize, &str, &[u8]) + Send + Sync>;

struct Conn {
    name: String,
    stream: Mutex<Option<TcpStream>>,
    is: Mutex<Option<thread::Thread>>,
}

struct Shared {
    bases: Vec<String>,
    running: AtomicBool,
    conns: Vec<Arc<Conn>>,
    connected: AtomicUsize,
    on_msg: OnMessageCoklu,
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
    b.extend_from_slice(&60u16.to_be_bytes()); // canlı tutma: 60 sn
    put_str(&mut b, client_id.as_bytes());
    packet(0x10, &b)
}

fn subscribe_packet(no: u16, filter: &str) -> Vec<u8> {
    let mut b = no.to_be_bytes().to_vec();
    put_str(&mut b, filter.as_bytes());
    b.push(0); // QoS 0
    packet(0x82, &b)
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

impl Signal {
    /// `base`: oda konusu (ör. "mokoko/v1/ab12…"). Abonelik `base/+`.
    pub fn start(base: String, on_msg: OnMessage) -> Signal {
        Self::coklu(vec![base], Arc::new(move |_, sub, p| on_msg(sub, p)))
    }

    /// Tek bağlantıdan birden çok konu (ekipler). Yayın `yayinla` ile.
    pub fn coklu(bases: Vec<String>, on_msg: OnMessageCoklu) -> Signal {
        let conns: Vec<Arc<Conn>> =
            BROKERS.iter().map(|b| Arc::new(Conn { name: b.to_string(), stream: Mutex::new(None), is: Mutex::new(None) })).collect();
        let s = Arc::new(Shared { bases, running: AtomicBool::new(true), conns, connected: AtomicUsize::new(0), on_msg });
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
        Signal { s, handles: Mutex::new(handles) }
    }

    /// Bağlı sunucu sayısı.
    pub fn connected(&self) -> usize {
        self.s.connected.load(Ordering::Relaxed)
    }

    /// `base/<sub>` konusuna yayınlar (bağlı tüm sunuculara).
    pub fn publish(&self, sub: &str, payload: &[u8], retain: bool) {
        self.yayinla(&format!("{}/{sub}", self.s.bases[0]), payload, retain);
    }

    /// Tam konuya yayınlar (bağlı tüm sunuculara).
    pub fn yayinla(&self, konu: &str, payload: &[u8], retain: bool) {
        let pkt = publish_packet(konu, payload, retain);
        for c in &self.s.conns {
            if let Some(st) = c.stream.lock().unwrap().as_mut() {
                let _ = st.write_all(&pkt);
            }
        }
    }

    /// Bağlantıları kapatır. Önce kalıcı duyuruyu silmek için `publish(…, &[], true)` çağırın.
    pub fn stop(&self) {
        self.s.running.store(false, Ordering::Relaxed);
        for c in &self.s.conns {
            if let Some(st) = c.stream.lock().unwrap().as_mut() {
                let _ = st.write_all(&[0xE0, 0x00]); // DISCONNECT
                let _ = st.shutdown(std::net::Shutdown::Both);
            }
        }
        let hs: Vec<_> = self.handles.lock().unwrap().drain(..).collect();
        for h in hs {
            h.thread().unpark();
            let _ = h.join();
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Bir sunucuya bağlanır, abone olur, mesajları okur; koparsa artan aralıklarla yeniden dener.
fn broker_loop(s: Arc<Shared>, c: Arc<Conn>) {
    let mut backoff = 1u64;
    *c.is.lock().unwrap() = Some(thread::current());
    while s.running.load(Ordering::Relaxed) {
        let ag = AG.load(Ordering::SeqCst);
        let ok = session(&s, &c);
        *c.stream.lock().unwrap() = None;
        if ok {
            s.connected.fetch_sub(1, Ordering::Relaxed);
            backoff = 1;
        }
        // Ağ değiştiyse beklenmez
        let ayni = crate::engine::uyu(Duration::from_secs(backoff), || s.running.load(Ordering::Relaxed) && AG.load(Ordering::SeqCst) == ag);
        backoff = if ayni { (backoff * 2).min(30) } else { 1 };
    }
}

/// Tek bir bağlantı oturumu. Bağlantı kurulduysa true (koptuğunda döner).
fn session(s: &Shared, c: &Conn) -> bool {
    let Some(addr) = c.name.to_socket_addrs().ok().and_then(|mut a| a.find(|x| x.is_ipv4())) else {
        return false;
    };
    let Ok(mut st) = TcpStream::connect_timeout(&addr, Duration::from_secs(5)) else { return false };
    let _ = st.set_nodelay(true);
    let _ = st.set_read_timeout(Some(Duration::from_millis(500)));
    if st.write_all(&connect_packet(&format!("mokoko-{}", rand_hex(12)))).is_err() {
        return false;
    }
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let start = Instant::now();
    // CONNACK bekle
    let accepted = loop {
        if start.elapsed() > Duration::from_secs(6) || !s.running.load(Ordering::Relaxed) {
            break false;
        }
        match st.read(&mut tmp) {
            Ok(0) => break false,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break false,
        }
        if let Some((k, body)) = take_packet(&mut buf) {
            break k == 0x20 && body.len() >= 2 && body[1] == 0;
        }
    };
    let abone: Vec<u8> = s.bases.iter().enumerate().flat_map(|(i, b)| subscribe_packet(i as u16 + 1, &format!("{b}/+"))).collect();
    if !accepted || st.write_all(&abone).is_err() {
        return false;
    }
    let _ = st.set_write_timeout(Some(Duration::from_secs(5)));
    let Ok(w) = st.try_clone() else { return false };
    *c.stream.lock().unwrap() = Some(w);
    s.connected.fetch_add(1, Ordering::Relaxed);
    let _ = st.set_read_timeout(Some(UYANMA));
    let mut last_ping = Instant::now();
    let mut last_rx = Instant::now();
    while s.running.load(Ordering::Relaxed) {
        match st.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                last_rx = Instant::now();
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        while let Some((k, body)) = take_packet(&mut buf) {
            if k & 0xF0 != 0x30 || body.len() < 2 {
                continue; // SUBACK, PINGRESP vb.
            }
            let tl = u16::from_be_bytes([body[0], body[1]]) as usize;
            let Some(topic) = body.get(2..2 + tl).and_then(|t| std::str::from_utf8(t).ok()) else { continue };
            let mut p = 2 + tl;
            if (k >> 1) & 3 > 0 {
                p += 2; // QoS > 0: paket kimliği
            }
            let sub = s.bases.iter().enumerate().find_map(|(i, b)| Some((i, topic.strip_prefix(b.as_str())?.strip_prefix('/')?)));
            if let (Some((i, sub)), Some(payload)) = (sub, body.get(p..)) {
                (s.on_msg)(i, sub, payload);
            }
        }
        if last_ping.elapsed() > Duration::from_secs(25) {
            let mut g = c.stream.lock().unwrap();
            if let Some(w) = g.as_mut() {
                if w.write_all(&[0xC0, 0x00]).is_err() {
                    break;
                }
            }
            last_ping = Instant::now();
        }
        if last_rx.elapsed() > Duration::from_secs(70) {
            break; // sunucu yanıt vermiyor
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
