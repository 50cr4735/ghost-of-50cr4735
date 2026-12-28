//! Oda: buluşma (MQTT, `signal`) + ses motoru (`engine`).
//!
//! Katılınca: oda adı ve paroladan anahtarlar türetilir, buluşma sunucularına bağlanılır, odadakilerin
//! kalıcı duyuruları okunur (oda doluysa katılınmaz), ses motoru başlar ve her 5 saniyede bir kendi
//! adreslerimizi (internet, yerel ağ) şifreli olarak duyururuz. Motor bu adreslere aynı anda delme
//! paketleri gönderir; bağlantılar kendiliğinden kurulur.
//!
//! İki tür oda var: **Buluşma Noktası**nda aynı ad ve parolayı yazan herkes buluşur, kimsenin ayrıcalığı yoktur.
//! **Kurulan odada** (`yonet`) yeni gelenleri odayı kuran kişi alır; oda yokken ya da kilitliyken katılan kapıda bekler.

use crate::crypto::{kurulan_keys, room_keys, Crypto, RoomKeys};
use crate::engine::{self, clip_name, Config, Engine, EventSink, Security, Session, MAX_PEOPLE};
use crate::kasa::{hex, unhex};
use crate::signal::Signal;
use crate::yonet::{self, Yonet};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Duyuru en fazla bu kadar eski olabilir (saat farklarına pay bırakılır).
const FRESH_MS: u64 = 120_000;
const ANNOUNCE_EVERY: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize, Clone)]
struct Ann {
    v: u8,
    id: String,
    ad: String,
    adres: Vec<String>,
    zaman: u64,
    /// Odadan çıkıyor
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    cikti: bool,
    /// Kurulan oda: görüşmeye özel geçici açık anahtarı (kuran kişi onu bununla içeri alır)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dh: Option<String>,
    /// Kurulan oda: kuranın imzaladığı durum
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kur: Option<String>,
    /// Kurulan oda: katılanın kimin odasında olduğu
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oda: Option<String>,
}

fn unhex_hepsi(s: &str) -> Option<Vec<u8>> {
    s.is_ascii().then(|| s.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect())?
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

#[derive(Default)]
struct HintState {
    engine: Option<Arc<Engine>>,
    /// Motor başlamadan gelen duyurular (kurulan odada hepsi: kapı açılınca yeniden bakılır)
    pending: HashMap<u64, (String, Vec<SocketAddr>)>,
    /// Motor başlamadan çıktığını bildiren (en sonuncusu)
    cikan: Option<u64>,
}

/// Odaya katılırken bilinmesi gerekenler.
pub struct JoinParams<'a> {
    pub room: &'a str,
    pub password: &'a str,
    /// Diğerlerine görünen ad
    pub name: &'a str,
    /// STUN ile bulunan internet adresi
    pub public: Option<SocketAddr>,
    /// Modem eşlemesini canlı tutmak için STUN sunucusu
    pub keepalive_server: Option<SocketAddr>,
    /// Ekip odası: anahtarlar ekipten gelir, parola kullanılmaz
    pub keys: Option<RoomKeys>,
    /// Kurulan oda. İşlev, görüşme kendiliğinden bitmeliyse çağrılır.
    pub yonet: Option<(Arc<Yonet>, yonet::Bitti)>,
}

pub struct Room {
    engine: Arc<Engine>,
    signal: Arc<Signal>,
    running: Arc<AtomicBool>,
    announcer: Mutex<Option<JoinHandle<()>>>,
    yonet: Option<Arc<Yonet>>,
    my_sub: String,
    /// Oda adı (kullanıcının yazdığı gibi)
    pub name: String,
}

impl Room {
    /// Odaya katılır. Buluşma sunucularına ulaşılamazsa ya da oda doluysa hata döner.
    pub fn join(socket: UdpSocket, p: JoinParams, mut cfg: Config, events: EventSink) -> Result<Room, String> {
        let room = p.room.trim();
        if room.is_empty() {
            return Err("Oda adını yaz.".into());
        }
        if room.chars().count() > 64 {
            return Err("Oda adı en fazla 64 karakter olabilir.".into());
        }
        let name = match clip_name(p.name, 40) {
            n if n.is_empty() => "Misafir".to_string(),
            n => n,
        };
        let (yonet, bitti) = p.yonet.unzip();
        cfg.yonet = yonet.clone();
        let keys = p.keys.unwrap_or_else(|| if yonet.is_some() { kurulan_keys(room, p.password) } else { room_keys(room, p.password, cfg.ghost) });
        let sig_crypto = Arc::new(Mutex::new(Crypto::from_key(&keys.signal)));
        let state = Arc::new(Mutex::new(HintState::default()));

        let on_msg = {
            let (state, sig_crypto, yonet) = (state.clone(), sig_crypto.clone(), yonet.clone());
            Arc::new(move |sub: &str, payload: &[u8]| {
                let Ok(id) = u64::from_str_radix(sub, 16) else { return };
                if payload.is_empty() {
                    // Kişi odadan çıkarken duyurusunu sildi.
                    let mut st = state.lock().unwrap();
                    st.pending.remove(&id);
                    if let Some(e) = &st.engine {
                        e.drop_hint(id);
                    }
                    return;
                }
                let Some(plain) = sig_crypto.lock().unwrap().open(payload) else { return };
                let Ok(a) = serde_json::from_slice::<Ann>(&plain) else { return };
                if a.v != 1 || u64::from_str_radix(&a.id, 16) != Ok(id) || unix_ms().abs_diff(a.zaman) > FRESH_MS {
                    return;
                }
                let addrs: Vec<SocketAddr> = a.adres.iter().filter_map(|s| s.parse().ok()).take(6).collect();
                let mut st = state.lock().unwrap();
                if a.cikti {
                    st.pending.remove(&id);
                    match &st.engine {
                        Some(e) => e.cikti(id),
                        None => st.cikan = Some(id),
                    }
                    return;
                }
                if let Some(y) = &yonet {
                    let kapi = a.kur.as_deref().and_then(unhex_hepsi).is_some_and(|b| y.geldi(&b, true));
                    if let Some(dh) = a.dh.as_deref().and_then(unhex::<32>) {
                        y.duyurdu(id, &dh, a.kur.is_some(), a.oda.as_deref().and_then(unhex));
                    }
                    st.pending.insert(id, (a.ad, addrs));
                    if let Some(e) = &st.engine {
                        if kapi {
                            e.kapi_uygula();
                        }
                        for (i, (ad, addrs)) in st.pending.iter().filter(|(i, _)| kapi || **i == id) {
                            e.add_hint(*i, ad, addrs);
                        }
                    }
                    return;
                }
                match &st.engine {
                    Some(e) => e.add_hint(id, &a.ad, &addrs),
                    None => {
                        st.pending.insert(id, (a.ad, addrs));
                    }
                }
            })
        };
        let signal = Arc::new(Signal::start(keys.topic.clone(), on_msg));

        // Sunuculara bağlan ve odadakilerin kalıcı duyurularını topla.
        let t0 = Instant::now();
        while signal.connected() == 0 && t0.elapsed() < Duration::from_secs(8) {
            thread::sleep(Duration::from_millis(50));
        }
        if signal.connected() == 0 {
            signal.stop();
            return Err("Oda sunucularına ulaşılamadı. İnternet bağlantını ya da güvenlik duvarını kontrol et \
                        (TCP 1883 portu açık olmalı)."
                .into());
        }
        thread::sleep(Duration::from_millis(1200));
        let others = state.lock().unwrap().pending.len();
        if yonet.is_none() && others + 1 > MAX_PEOPLE {
            signal.stop();
            return Err(format!("Oda dolu ({MAX_PEOPLE}/{MAX_PEOPLE} kişi)."));
        }
        if yonet.as_ref().is_some_and(|y| y.baskasi_kurmus()) {
            signal.stop();
            return Err("Bu ad ve parolayla kurulmuş bir oda zaten var. Girmek için \"Odaya katıl\"a bas.".into());
        }

        let local_port = socket.local_addr().map(|a| a.port()).unwrap_or(0);

        let session = Session { name: name.clone(), security: Security::RoomKey(keys.audio), targets: vec![] };
        let engine = match Engine::start(socket, session, cfg, events) {
            Ok(e) => Arc::new(e),
            Err(e) => {
                signal.stop();
                return Err(e);
            }
        };
        if let Some(s) = p.keepalive_server {
            engine.dis_adres_izle(s, p.public);
        }
        {
            let mut st = state.lock().unwrap();
            for (id, (ad, addrs)) in &st.pending {
                engine.add_hint(*id, ad, addrs);
            }
            if yonet.is_none() {
                st.pending.clear();
            }
            if let Some(id) = st.cikan.take() {
                engine.cikti(id);
            }
            st.engine = Some(engine.clone());
        }

        let my_sub = format!("{:016x}", engine.my_id());
        let running = Arc::new(AtomicBool::new(true));
        let acele = Arc::new(AtomicBool::new(false));
        let announcer = {
            let (signal, running, acele, sub, engine, yonet) = (signal.clone(), running.clone(), acele.clone(), my_sub.clone(), engine.clone(), yonet.clone());
            let dh = yonet.as_ref().and_then(|_| engine.dh_pub()).map(|k| hex(&k));
            let ann = Ann { v: 1, id: my_sub.clone(), ad: name, adres: vec![], zaman: 0, cikti: false, dh, kur: None, oda: None };
            let ilk = p.public;
            thread::Builder::new()
                .name("mokoko-duyuru".into())
                .spawn(move || {
                    let mut c = Crypto::from_key(&keys.signal);
                    let mut duyur = |a: &Ann, kalici: bool| {
                        let mut pkt = Vec::new();
                        c.seal(&serde_json::to_vec(a).unwrap_or_default(), &mut pkt);
                        signal.publish(&sub, &pkt, kalici);
                    };
                    let durum = || yonet.as_ref().and_then(|y| y.muhurlu()).map(|b| hex(&b));
                    while running.load(Ordering::Relaxed) {
                        let mut a = ann.clone();
                        a.zaman = unix_ms();
                        a.kur = durum();
                        a.oda = yonet.as_ref().and_then(|y| y.odam()).map(|o| hex(&o));
                        // Adresler her seferinde yeniden bakılır: ağ değişince (Wi-Fi ↔ mobil veri) yenileri duyurulur.
                        let yerel = engine::local_ip().map(|ip| SocketAddr::new(ip, local_port));
                        let kendi = SocketAddr::from(([127, 0, 0, 1], local_port));
                        a.adres = [engine.dis_adres().or(ilk), yerel, Some(kendi)].iter().flatten().map(|a| a.to_string()).collect();
                        duyur(&a, true);
                        engine::uyu(ANNOUNCE_EVERY, || running.load(Ordering::Relaxed) && !acele.swap(false, Ordering::SeqCst));
                    }
                    if let Some(kur) = durum() {
                        duyur(&Ann { zaman: unix_ms(), kur: Some(kur), ..ann.clone() }, false); // oda kapandı
                    }
                    // Kimseyle bağlanamadan çıkıyoruz (ör. çağrıyı açıp hemen kapatmak): karşı taraf boşuna beklemesin
                    if engine.stats().never_connected {
                        duyur(&Ann { zaman: unix_ms(), cikti: true, ..ann }, false);
                    }
                })
                .map_err(|e| e.to_string())?
        };
        if let Some((y, bitti)) = yonet.as_ref().zip(bitti) {
            let t = announcer.thread().clone();
            let duyur = move || {
                acele.store(true, Ordering::SeqCst);
                t.unpark();
            };
            y.calistir(engine.clone(), Some(Box::new(duyur)), bitti);
        }
        Ok(Room {
            engine,
            signal,
            running,
            announcer: Mutex::new(Some(announcer)),
            yonet,
            my_sub,
            name: room.to_string(),
        })
    }

    pub fn engine(&self) -> &Arc<Engine> {
        &self.engine
    }

    /// Bağlı buluşma sunucusu sayısı (0 ise yeni gelenler bizi bulamaz).
    pub fn servers(&self) -> usize {
        self.signal.connected()
    }

    /// Odadan çıkar: duyuruyu siler, herkese "ayrıldım" der, her şeyi kapatır.
    pub fn leave(&self) {
        if let Some(y) = &self.yonet {
            y.bitir();
        }
        if !self.running.swap(false, Ordering::Relaxed) {
            return;
        }
        if let Some(h) = self.announcer.lock().unwrap().take() {
            h.thread().unpark();
            let _ = h.join();
        }
        self.signal.publish(&self.my_sub, &[], true);
        self.engine.stop();
        thread::sleep(Duration::from_millis(150)); // silme mesajı yola çıksın
        self.signal.stop();
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{PeerState, VirtualIo};

    fn sanal() -> Config {
        Config {
            denoise: false,
            agc: false,
            virtual_io: Some(VirtualIo {
                input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))),
                output: Arc::new(Mutex::new(Vec::new())),
            }),
            ..Config::default()
        }
    }

    /// Girer girmez çıkan da fark edilir (yerel sunucularla).
    #[test]
    fn girip_hemen_cikan() {
        crate::signal::sahte::baslat();
        fn katil(oda: &str, ad: &str) -> Room {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let p = JoinParams { room: oda, password: "p", name: ad, public: None, keepalive_server: None, keys: None, yonet: None };
            Room::join(sock, p, sanal(), Arc::new(|_| {})).unwrap()
        }
        // Biz daha girerken gelip gitti
        let b = thread::spawn(|| katil("kısacık ziyaret", "Barış").leave());
        thread::sleep(Duration::from_millis(600));
        let a = katil("kısacık ziyaret", "Ayla");
        b.join().unwrap();
        let s = a.engine().stats();
        assert!(s.peers.is_empty() && s.biri_cikti);
        a.leave();
        // Biz odadayken
        let a = katil("kısa ziyaret", "Ayla");
        katil("kısa ziyaret", "Barış").leave();
        let bildi = || {
            let s = a.engine().stats();
            s.peers.is_empty() && (s.biri_cikti || !s.never_connected)
        };
        let t = Instant::now();
        while !bildi() && t.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(bildi());
        a.leave();
    }

    /// 8 kişi dolunca 9. kişi kabul edilmez. İnternet gerekir.
    #[test]
    #[ignore]
    fn oda_dolu() {
        let oda = format!("dolu-{}", unix_ms());
        let katil = |ad: String| {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            Room::join(
                sock,
                JoinParams { room: &oda, password: "p", name: &ad, public: None, keepalive_server: None, keys: None, yonet: None },
                sanal(),
                Arc::new(|_| {}),
            )
        };
        let rooms: Vec<Room> = (0..MAX_PEOPLE).map(|i| katil(format!("K{i}")).unwrap()).collect();
        thread::sleep(Duration::from_secs(2));
        let r = katil("Fazla".into());
        println!("9. kişi: {:?}", r.as_ref().err());
        assert!(matches!(&r, Err(e) if e.contains("dolu")));
        for r in &rooms {
            assert_eq!(r.engine().peer_count(), MAX_PEOPLE - 1);
        }
        for r in &rooms {
            r.leave();
        }
    }

    /// Gerçek MQTT sunucularıyla üç kişilik oda (aynı bilgisayarda). İnternet gerekir.
    #[test]
    #[ignore]
    fn gercek_oda() {
        let oda = format!("deneme-{}", unix_ms());
        let mut rooms = Vec::new();
        for (i, ad) in ["Ayşe", "Bora", "Cem"].iter().enumerate() {
            let sock = engine::bind_socket(Some(0), false).unwrap();
            let cfg = Config {
                denoise: false,
                agc: false,
                virtual_io: Some(VirtualIo {
                    input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))),
                    output: Arc::new(Mutex::new(Vec::new())),
                }),
                ..Config::default()
            };
            let t = Instant::now();
            let r = Room::join(
                sock,
                JoinParams { room: &oda, password: "parola", name: ad, public: None, keepalive_server: None, keys: None, yonet: None },
                cfg,
                Arc::new(|_| {}),
            )
            .unwrap();
            println!("{i}: {ad} katıldı ({:?}, {} sunucu)", t.elapsed(), r.servers());
            rooms.push(r);
        }
        let t = Instant::now();
        loop {
            let ok = rooms.iter().all(|r| {
                let st = r.engine().stats();
                st.peers.len() == 2 && st.peers.iter().all(|p| p.state == PeerState::Direct)
            });
            if ok || t.elapsed() > Duration::from_secs(20) {
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }
        for r in &rooms {
            let st = r.engine().stats();
            println!("{:?}", st.peers.iter().map(|p| (p.name.clone(), p.state)).collect::<Vec<_>>());
            assert_eq!(st.peers.len(), 2);
        }
        println!("herkes bağlandı: {:?}", t.elapsed());
        for r in &rooms {
            r.leave();
        }
    }
}
