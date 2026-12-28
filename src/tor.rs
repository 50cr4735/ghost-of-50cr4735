//! Ghost modu: oda **Tor** üzerinden (Tor Projesi'nin Rust uygulaması Arti ile).
//!
//! - Oda adı + paroladan bir ed25519 anahtarı, ondan da odanın gizli **.onion adresi** türetilir. Adresi yalnızca
//!   oda adını ve parolayı bilenler bulabilir.
//! - Odayı **kuran** kişi bu adreste bir Tor gizli hizmeti açar; **katılanlar** Tor üzerinden bu adrese bağlanır.
//!   Kimse (odayı kuran dahil) başka birinin IP adresini görmez: her bağlantı Tor düğümlerinden geçer ve iki uç
//!   birbirinin adresini hiç öğrenmez. Buluşma sunucusu (MQTT) ve STUN hiç kullanılmaz.
//! - Görüşme motoru (ses, sohbet, dosya, ekran) aynen çalışır: her uzak kişi için bilgisayarın içinde
//!   (127.0.0.1) bir UDP adresi açılır, motor oraya gönderir; bu köprü paketi Tor akışına çevirir. Motorun kendi
//!   şifrelemesi (görüşmeye özel anahtarlar) Tor şifrelemesinin içinde aynen durur. Motorun soketi de 127.0.0.1'e
//!   bağlıdır: internete doğrudan tek bir paket bile gönderemez.
//! - Kuran kişi paketleri diğerlerine iletir (yıldız). İçeriği zaten odanın üyesi olarak görebilir.
//! - Tor'un dizin önbelleği ve anahtarları geçici bir klasörde tutulur, anahtarlar yalnızca bellekte; oda kapanınca
//!   klasör silinir.
//!
//! - **Trafik gizleme:** Tor'un ağa çıkan her paketi zaten aynı boyuttadır (514 baytlık hücre). Üstüne her Tor
//!   akışı **sabit hızda** gönderir: her 20 ms'de tam olarak `düzey × 488` bayt (tam hücre) gider; gerçek veri
//!   azsa geri kalanı dolgudur. Böylece konuşup konuşmadığın, yazıp yazmadığın trafikten okunamaz. Düzey
//!   (1, 2, 4 … 32 hücre) yalnızca ekran paylaşımı/dosya gibi büyük işlerde yükselir ve en az 10 sn aynı kalır.
//!
//! - **Odayı kuranın yetkileri** (`yonet`): yeni bağlanan yalnızca kurana ulaşır; motorun kapısı onu içeri alınca
//!   diğerlerine duyurulur. Çıkarılanın akışı kapanır; oda kilitli ya da doluysa gelene nedeni söylenir.
//!
//! Akış çerçevesi: `[uzunluk:2][tür:1][kişi:4][veri]` (uzunluk = tür + kişi + veri).
//! Türler: 1 VERİ (kurana giderken "kime", kurandan gelirken "kimden"), 2 HOŞGELDİN (senin numaran ve kuranın imza
//! anahtarı), 3 ÜYELER (numara listesi, 4'er bayt), 4 DOLGU, 5 RED (neden). Uzunluğu 5'ten küçük çerçeve de dolgudur.
//! Eski sürümler bilmedikleri türü ve HOŞGELDİN'in verisini yok sayar.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use arti_client::config::{BoolOrAuto, CfgPath};
use tor_hsservice::config::OnionServiceConfigBuilder;
use arti_client::{DataStream, ErrorKind, HasKind, StreamPrefs, TorClient, TorClientConfig};
use futures::future::{select, select_ok, Either};
use futures::io::{AsyncReadExt, AsyncWriteExt};
use futures::StreamExt;
use safelog::DisplayRedacted;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;
use tor_cell::relaycell::msg::Connected;
use tor_hscrypto::pk::{HsId, HsIdKey, HsIdKeypair};
use tor_llcrypto::pk::ed25519;

use crate::yonet::{Neden, Yonet, KAPANDI};

/// Gizli hizmetteki sanal kapı
const PORT: u16 = 7;
const T_DATA: u8 = 1;
const T_WELCOME: u8 = 2;
const T_MEMBERS: u8 = 3;
const T_PAD: u8 = 4;
const T_RED: u8 = 5;
/// RED nedenleri
const KILITLI: u8 = 1;
const DOLU: u8 = 2;
/// Tek Tor hücresine sığan veri (Arti hücre biçimine göre 488 ya da 498 bayt; 488 ikisinde de tek hücre)
const CELL: usize = 488;
/// Sabit hızlı gönderimin aralığı
const TICK: Duration = Duration::from_millis(20);
/// En yüksek düzey: 32 hücre / 20 ms ≈ 6,2 Mbit/s
const MAX_LEVEL: usize = 32;
/// Düzey düşmeden önce en az bu kadar aynı kalır: kısa işler (bir mesaj, bir görsel) trafikten okunamasın.
const HOLD: Duration = Duration::from_secs(10);
/// Odada en fazla 8 kişi (kuran + 7)
const MAX_CLIENTS: usize = 7;
/// Oda açılmadan önce, aynı adreste açık bir oda var mı diye en çok bu kadar bakılır.
const BAK: Duration = Duration::from_secs(20);
/// Takılan bir devre var olan odayı gizlemesin: yanıt gecikirse bu saniyelerde başka devrelerden yeniden sorulur.
const SOR: [u64; 3] = [0, 6, 12];
/// Kitaplık, oda "açık" demeden önce bütün dizin sunucularını bekler. Biri yanıt vermezse bu dakikalarca sürer, adres ise
/// çoktan çalışıyordur: bu kadar sürede denmediyse kendi adresimize biz bakarız.
const YAYIN_BEKLE: Duration = Duration::from_secs(25);
const ACIK: &str = "Oda Tor'da açık. Arkadaşların aynı oda adı ve parolayla Ghost'ta katılabilir.";
/// Aynı anda kurulmuş ikinci bir oda için, oda açıldıktan bu kadar (sn) sonra yeniden bakılır. Adresin Tor'da yayılması
/// zaman alır; tek bakış yetmeyebilir.
const CIFT_BAK: [u64; 5] = [10, 30, 60, 100, 150];
/// Kapıda aynı anda en çok bu kadar kişi bekler; içeri alınmayan bu sürelerden sonra geri çevrilir.
const KAPIDA: usize = 4;
const KAPI_BEKLE: Duration = Duration::from_secs(30);
/// Oda kilitliyken kısa: bağlantısı kopup dönen tanınan biri ilk paketiyle içeri alınır.
const KILIT_BEKLE: Duration = Duration::from_secs(10);
/// Tor akışına yazılmayı bekleyen paket sınırı: aşılırsa (hat yetişmiyor) paket atılır, gecikme birikmez.
/// Küçük paketler (ses, ping) öncelikli şeritten gider; büyükler (ekran, dosya) sıra beklerken sesi geciktirmez.
const QUEUE_HI: usize = 64;
const QUEUE_LO: usize = 96;
/// Bundan küçük çerçeveler öncelikli (ses paketleri ~100–300 bayt, ekran parçaları ~1200)
const SMALL: usize = 480;

/// Uzak bir kişi için yerel adres açıldı (`true`) ya da kapandı (`false`): motor bu adrese ping atar.
pub type MemberFn = Arc<dyn Fn(SocketAddr, bool) + Send + Sync>;
/// Motor bu yerel adresteki kişiyi görüşmeye aldı mı (`Engine::adres_var`)?
pub type OnayFn = Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>;

/// Oda tohumundan .onion anahtarı ve adresi.
pub fn onion_of(seed: &[u8; 32]) -> (HsIdKeypair, String) {
    let sk = ed25519::Keypair::from_bytes(seed);
    let hsid = HsId::from(HsIdKey::from(sk.verifying_key()));
    let addr = hsid.display_unredacted().to_string();
    (HsIdKeypair::from(ed25519::ExpandedKeypair::from(&sk)), addr)
}

fn frame(t: u8, id: u32, data: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(7 + data.len());
    f.extend_from_slice(&((5 + data.len()) as u16).to_be_bytes());
    f.push(t);
    f.extend_from_slice(&id.to_be_bytes());
    f.extend_from_slice(data);
    f
}

/// Sıradaki gerçek çerçeve (dolgular atlanır).
async fn read_frame(r: &mut (impl futures::io::AsyncRead + Unpin)) -> Option<(u8, u32, Vec<u8>)> {
    loop {
        let mut h = [0u8; 2];
        r.read_exact(&mut h).await.ok()?;
        let n = u16::from_be_bytes(h) as usize;
        let mut b = vec![0u8; n];
        r.read_exact(&mut b).await.ok()?;
        if n < 5 || b[0] == T_PAD {
            continue;
        }
        let id = u32::from_be_bytes(b[1..5].try_into().unwrap());
        return Some((b[0], id, b.split_off(5)));
    }
}

/// `buf`'a tam `n` bayt dolgu ekler (n = 1 ise 2 bayt: fazlası sonraki gönderime kalır).
fn pad(buf: &mut Vec<u8>, n: usize) {
    let n = n.max(2);
    let body = n - 2;
    buf.extend_from_slice(&(body as u16).to_be_bytes());
    let at = buf.len();
    buf.resize(at + body, 0);
    if body >= 5 {
        buf[at] = T_PAD;
    }
}

/// Tor akışına giden iki şeritli kuyruk.
#[derive(Clone)]
struct Out {
    hi: mpsc::Sender<Vec<u8>>,
    lo: mpsc::Sender<Vec<u8>>,
}

impl Out {
    /// Kuyruk doluysa paket atılır (beklemek gecikme biriktirirdi).
    fn send(&self, f: Vec<u8>) {
        let _ = if f.len() <= SMALL { self.hi.try_send(f) } else { self.lo.try_send(f) };
    }
}

/// Akışa yazan görev: **sabit hızlı**. Her 20 ms'de tam `düzey × CELL` bayt yazar: önce öncelikli şerit (ses),
/// sonra büyük paketler; yer kalırsa dolgu. Dışarıdan bakan biri konuşma, yazma ya da sessizlik ayırt edemez.
/// Gerçek veri sürekli sığmıyorsa düzey iki katına çıkar; en az `HOLD` süre sonra, gerek kalmadıysa yarıya iner.
fn spawn_writer(mut w: arti_client::DataWriter, sent: Arc<AtomicU64>) -> (Out, JoinHandle<()>) {
    let (hi, mut rx_hi) = mpsc::channel::<Vec<u8>>(QUEUE_HI);
    let (lo, mut rx_lo) = mpsc::channel::<Vec<u8>>(QUEUE_LO);
    let h = tokio::spawn(async move {
        let mut iv = tokio::time::interval(TICK);
        // Zamanlayıcı bir an geciktiyse kaçan gönderimler hemen yapılır: ortalama hız hep aynı kalır.
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Burst);
        let (mut hq, mut lq) = (VecDeque::<Vec<u8>>::new(), VecDeque::<Vec<u8>>::new());
        let mut buf: Vec<u8> = Vec::new();
        let mut level = 1usize;
        let mut behind = 0u32;
        let (mut avg, mut peak) = (0f64, 0f64);
        let mut since = Instant::now();
        loop {
            iv.tick().await;
            let mut arrived = 0usize;
            loop {
                match rx_hi.try_recv() {
                    Ok(f) => {
                        arrived += f.len();
                        hq.push_back(f);
                        if hq.len() > QUEUE_HI {
                            hq.pop_front(); // eski ses paketi artık işe yaramaz
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            loop {
                match rx_lo.try_recv() {
                    Ok(f) => {
                        arrived += f.len();
                        if lq.len() < QUEUE_LO {
                            lq.push_back(f);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let budget = level * CELL;
            while buf.len() < budget {
                match hq.pop_front().or_else(|| lq.pop_front()) {
                    Some(f) => buf.extend_from_slice(&f),
                    None => break,
                }
            }
            if buf.len() < budget {
                let n = budget - buf.len();
                pad(&mut buf, n);
            }
            let rest = buf.split_off(budget);
            if w.write_all(&buf).await.is_err() || w.flush().await.is_err() {
                return;
            }
            sent.fetch_add(budget as u64, Ordering::Relaxed);
            buf = rest;

            // Düzey: ihtiyaç kadar, ama yavaş değişen basamaklarla.
            avg = avg * 0.95 + arrived as f64 * 0.05;
            peak = peak.max(avg);
            let backlog = buf.len() + hq.iter().chain(lq.iter()).map(|f| f.len()).sum::<usize>();
            behind = if backlog > budget { behind + 1 } else { 0 };
            if (behind >= 3 || avg > budget as f64 * 0.85) && level < MAX_LEVEL {
                level *= 2;
                behind = 0;
                since = Instant::now();
                peak = avg;
            } else if since.elapsed() >= HOLD {
                if level > 1 && peak * 1.3 < (level / 2 * CELL) as f64 {
                    level /= 2;
                }
                since = Instant::now();
                peak = avg;
            }
        }
    });
    (Out { hi, lo }, h)
}

/// Bir uzak kişinin yerel UDP adresi: motor buraya gönderir, buradan alır.
struct Local {
    sock: Arc<UdpSocket>,
    addr: SocketAddr,
    task: JoinHandle<()>,
}

impl Local {
    /// Motordan gelen her paket `out` ile Tor'a gider.
    async fn open(engine: SocketAddr, out: impl Fn(&[u8]) + Send + 'static) -> std::io::Result<Local> {
        let sock = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
        let addr = sock.local_addr()?;
        let s = sock.clone();
        let task = tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            loop {
                match s.recv_from(&mut buf).await {
                    Ok((n, src)) if src == engine => out(&buf[..n]),
                    Ok(_) => {} // yalnızca kendi motorumuzdan
                    Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
                }
            }
        });
        Ok(Local { sock, addr, task })
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Clone)]
struct Ctx {
    engine: SocketAddr,
    /// Tor akışlarına yazılan toplam bayt (dolgu dahil)
    sent: Arc<AtomicU64>,
    on_member: MemberFn,
    onay: OnayFn,
    yonet: Arc<Yonet>,
    status: Arc<Mutex<String>>,
}

impl Ctx {
    fn set(&self, s: impl Into<String>) {
        *self.status.lock().unwrap() = s.into();
    }
}

/// Tor üzerindeki bir Ghost odası. Bırakılınca (drop) Tor kapanır ve geçici klasör silinir.
pub struct TorRoom {
    rt: Option<tokio::runtime::Runtime>,
    dir: PathBuf,
    status: Arc<Mutex<String>>,
    sent: Arc<AtomicU64>,
    /// Odanın .onion adresi
    pub address: String,
    /// Odayı biz mi kurduk
    pub host: bool,
}

impl TorRoom {
    /// `seed`: `crypto::room_keys(..).onion`. `engine`: görüşme motorunun (127.0.0.1) adresi.
    pub fn start(seed: &[u8; 32], yonet: Arc<Yonet>, engine: SocketAddr, on_member: MemberFn, onay: OnayFn) -> Result<TorRoom, String> {
        let host = yonet.kurdum();
        let (kp, address) = onion_of(seed);
        let dir = std::env::temp_dir().join(format!("g50-tor-{:016x}", u64::from_be_bytes(crate::keyring::random_bytes::<8>())));
        std::fs::create_dir_all(&dir).map_err(|e| format!("Geçici Tor klasörü: {e}"))?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("g50-tor")
            .enable_all()
            .build()
            .map_err(|e| format!("Tor iş parçacıkları: {e}"))?;
        let status = Arc::new(Mutex::new("Tor ağına bağlanılıyor…".to_string()));
        let sent = Arc::new(AtomicU64::new(0));
        let ctx = Ctx { engine, sent: sent.clone(), on_member, onay, yonet, status: status.clone() };
        let (d, a) = (dir.clone(), address.clone());
        rt.spawn(async move {
            if let Err(e) = run(ctx.clone(), &d, host, kp, &a).await {
                ctx.set(format!("Tor hatası: {e}"));
            }
        });
        Ok(TorRoom { rt: Some(rt), dir, status, sent, address, host })
    }

    /// Tor'a yazılan toplam bayt (dolgu dahil)
    pub fn sent_bytes(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    /// Kullanıcıya gösterilecek durum
    pub fn status(&self) -> String {
        self.status.lock().unwrap().clone()
    }

    pub fn stop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_secs(2));
            // Tor'un dizin önbelleği ve durum dosyaları: iz kalmasın.
            for _ in 0..10 {
                if std::fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

impl Drop for TorRoom {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn make_client(dir: &Path, ctx: &Ctx) -> Result<Arc<TorClient<tor_rtcompat::PreferredRuntime>>, String> {
    let mut b = TorClientConfig::builder();
    b.storage()
        .cache_dir(CfgPath::new_literal(dir.join("onbellek")))
        .state_dir(CfgPath::new_literal(dir.join("durum")));
    // Anahtarlar (odanın .onion anahtarı dahil) yalnızca bellekte.
    b.storage()
        .keystore()
        .primary()
        .kind(tor_config::ExplicitOrAuto::Explicit(tor_keymgr::config::ArtiKeystoreKind::Ephemeral));
    let cfg = b.build().map_err(|e| format!("Tor ayarı: {e}"))?;
    // Bilgisayarda sistemin TLS'i kullanılır; Android'de rustls (şifreleme: ring).
    #[cfg(target_os = "android")]
    #[allow(deprecated)] // ring'de kuantum sonrası anahtar değişimi yok; Tor devrelerinin kendi şifrelemesi bundan ayrıdır
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = TorClient::builder().config(cfg).create_unbootstrapped().map_err(|e| format!("Tor: {e}"))?;
    let mut ev = client.bootstrap_events();
    let c2 = ctx.clone();
    let watcher = tokio::spawn(async move {
        while let Some(s) = ev.next().await {
            c2.set(format!("Tor ağına bağlanılıyor… %{:.0}", s.as_frac() * 100.0));
        }
    });
    let r = client.bootstrap().await;
    watcher.abort();
    r.map_err(|e| format!("Tor ağına bağlanılamadı ({e}). Bu ağda Tor engelli olabilir."))?;
    Ok(client)
}

async fn run(ctx: Ctx, dir: &Path, host: bool, kp: HsIdKeypair, address: &str) -> Result<(), String> {
    let client = make_client(dir, &ctx).await?;
    if host {
        ctx.set("Bu ad ve parolayla açık bir oda var mı diye bakılıyor…");
        if kapidaki(&client, address).await.is_some() {
            ctx.yonet.vazgec(Neden::OdaVar);
            return Ok(());
        }
        let acik = Arc::new(watch::Sender::new(false));
        tokio::spawn(cift_bak(ctx.clone(), client.clone(), address.to_string(), acik.clone()));
        serve(ctx, client, kp, acik).await
    } else {
        drop(kp);
        join(ctx, client, address).await
    }
}

// ───────────────────────────── Odayı kuran ─────────────────────────────

/// Odanın adresinde açık bir oda varsa onu kuranın imza anahtarı (eski sürümler ve dolu oda söylemez: `Some(None)`).
async fn kapidaki(client: &Arc<TorClient<tor_rtcompat::PreferredRuntime>>, address: &str) -> Option<Option<[u8; 32]>> {
    let sor = |gec: u64| {
        let client = client.isolated_client(); // adres her seferinde yeniden, başka devrelerden sorulur
        Box::pin(async move {
            tokio::time::sleep(Duration::from_secs(gec)).await;
            let mut prefs = StreamPrefs::new();
            prefs.connect_to_onion_services(BoolOrAuto::Explicit(true));
            let mut s = match client.connect_with_prefs((address, PORT), &prefs).await {
                Ok(s) => s,
                // Kesin: böyle bir adres yok ya da odası kapanmış
                Err(e) if matches!(e.kind(), ErrorKind::OnionServiceNotFound | ErrorKind::OnionServiceConnectionFailed) => return Ok(None),
                Err(_) => return Err(()),
            };
            loop {
                match read_frame(&mut s).await.ok_or(())? {
                    (T_WELCOME, _, pk) => return Ok(Some(pk.try_into().ok())),
                    (T_RED, ..) => return Ok(Some(None)),
                    _ => {}
                }
            }
        })
    };
    tokio::time::timeout(BAK, select_ok(SOR.map(sor))).await.ok()?.ok()?.0
}

/// İki kişi aynı anda kurarsa ikisi de önceden bir oda bulamaz. Adres, onu en son yayınlayana götürür: gelenler hep oraya
/// gider. Bu yüzden kendi adresinde başkasını bulan vazgeçer. Kendisini bulan ise odasının açıldığını öğrenmiş olur.
async fn cift_bak(ctx: Ctx, client: Arc<TorClient<tor_rtcompat::PreferredRuntime>>, address: String, acik: Arc<watch::Sender<bool>>) {
    #[cfg(test)]
    let basla = Instant::now();
    let bak = || async {
        let k = kapidaki(&client, &address).await;
        let kendisi = k.is_some_and(|k| k == ctx.yonet.pk());
        #[cfg(test)]
        println!("adreste: {} ({:.0?})", k.map_or("kimse yok", |_| if kendisi { "kendisi" } else { "başkası" }), basla.elapsed());
        if kendisi {
            acik.send_replace(true);
            ctx.set(ACIK);
        }
        k
    };
    let mut haber = acik.subscribe();
    while tokio::time::timeout(YAYIN_BEKLE, haber.wait_for(|a| *a)).await.is_err() {
        if bak().await.is_some() {
            break;
        }
    }
    let baskasi = || async { bak().await.flatten().is_some_and(|pk| Some(pk) != ctx.yonet.pk()) };
    let acildi = tokio::time::Instant::now();
    for sn in CIFT_BAK {
        tokio::time::sleep_until(acildi + Duration::from_secs(sn)).await;
        if baskasi().await && baskasi().await {
            return ctx.yonet.vazgec(Neden::IkiOda);
        }
    }
}

struct Member {
    tx: Out,
    local: Local,
    /// Motorun kapısı içeri aldı mı? Almadan yalnızca kuran kişiye ulaşır, kimseye duyurulmaz.
    icerde: bool,
    /// Kapıya geldiği ya da görüşmeden düştüğü an
    an: Instant,
    kapat: Arc<Notify>,
}

type Members = Arc<Mutex<HashMap<u32, Member>>>;

fn broadcast_members(m: &HashMap<u32, Member>) {
    let mut list = 0u32.to_be_bytes().to_vec();
    for (id, _) in m.iter().filter(|(_, c)| c.icerde) {
        list.extend_from_slice(&id.to_be_bytes());
    }
    let f = frame(T_MEMBERS, 0, &list);
    for c in m.values().filter(|c| c.icerde) {
        let _ = c.tx.hi.try_send(f.clone());
    }
}

/// Kapı: motorun içeri aldıkları diğerlerine duyurulur; çıkarılanların ve kapıda kalanların akışı kapanır.
async fn kapici(ctx: Ctx, members: Members) {
    loop {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let adresler: Vec<(u32, SocketAddr)> = members.lock().unwrap().iter().map(|(id, c)| (*id, c.local.addr)).collect();
        if adresler.is_empty() {
            continue;
        }
        // Motora kendi kilidimizi tutmadan sorulur.
        let var: HashMap<u32, bool> = adresler.into_iter().map(|(id, a)| (id, (ctx.onay)(a))).collect();
        let kilitli = ctx.yonet.bilgi().kilitli;
        let mut m = members.lock().unwrap();
        let mut degisti = false;
        for (id, c) in m.iter_mut() {
            match (c.icerde, var.get(id)) {
                (false, Some(true)) => {
                    c.icerde = true;
                    degisti = true;
                }
                (true, Some(false)) => {
                    c.icerde = false;
                    c.an = Instant::now();
                    c.kapat.notify_one();
                    degisti = true;
                }
                (false, Some(false)) if c.an.elapsed() > if kilitli { KILIT_BEKLE } else { KAPI_BEKLE } => {
                    if kilitli {
                        let _ = c.tx.hi.try_send(frame(T_RED, 0, &[KILITLI]));
                    }
                    c.kapat.notify_one();
                }
                _ => {}
            }
        }
        if degisti {
            broadcast_members(&m);
        }
    }
}

/// Kapıda yer yok: nedeni söylenir, akış kapanır.
async fn geri_cevir(ctx: Ctx, stream: DataStream) {
    let (_r, w) = stream.split();
    let (tx, writer) = spawn_writer(w, ctx.sent);
    let _ = tx.hi.try_send(frame(T_RED, 0, &[DOLU]));
    tokio::time::sleep(Duration::from_secs(3)).await;
    writer.abort();
}

async fn serve(ctx: Ctx, client: Arc<TorClient<tor_rtcompat::PreferredRuntime>>, kp: HsIdKeypair, acik: Arc<watch::Sender<bool>>) -> Result<(), String> {
    ctx.set("Oda Tor'da açılıyor (gizli adres yayınlanıyor)…");
    let cfg = OnionServiceConfigBuilder::default()
        .nickname("g50oda".parse().map_err(|e| format!("{e}"))?)
        .build()
        .map_err(|e| format!("Gizli hizmet ayarı: {e}"))?;
    let (svc, rend) = client
        .launch_onion_service_with_hsid(cfg, kp)
        .map_err(|e| format!("Gizli hizmet açılamadı: {e}"))?
        .ok_or("Gizli hizmet kapalı")?;
    // Hizmetin durumunu kullanıcıya yansıt
    {
        let c2 = ctx.clone();
        let mut ev = svc.status_events();
        tokio::spawn(async move {
            while let Some(s) = ev.next().await {
                use tor_hsservice::status::State;
                match s.state() {
                    State::Running | State::DegradedReachable => _ = acik.send_replace(true),
                    State::Bootstrapping => {}
                    _ => _ = acik.send_replace(false),
                }
                let t = match s.state() {
                    State::Running => ACIK,
                    State::Bootstrapping if *acik.borrow() => ACIK, // çalışan adres yeniden yayınlanıyor
                    State::DegradedReachable => "Oda Tor'da açık (bağlantı zayıf).",
                    State::Bootstrapping => "Oda Tor'da açılıyor (gizli adres yayınlanıyor)…",
                    State::Recovering | State::DegradedUnreachable => "Tor bağlantısı toparlanıyor…",
                    State::Broken => "Oda Tor'da açılamadı. İnternetini kontrol et.",
                    _ => "Oda Tor'da açılıyor…",
                };
                c2.set(t);
            }
        });
    }
    let members: Members = Arc::new(Mutex::new(HashMap::new()));
    tokio::spawn(kapici(ctx.clone(), members.clone()));
    let mut next_id = 1u32;
    let mut reqs = tor_hsservice::handle_rend_requests(rend);
    while let Some(req) = reqs.next().await {
        let (icerde, kapida) = {
            let m = members.lock().unwrap();
            let i = m.values().filter(|c| c.icerde).count();
            (i, m.len() - i)
        };
        if kapida >= KAPIDA {
            drop(req);
            continue;
        }
        let Ok(stream) = req.accept(Connected::new_empty()).await else { continue };
        if icerde >= MAX_CLIENTS {
            tokio::spawn(geri_cevir(ctx.clone(), stream));
            continue;
        }
        let id = next_id;
        next_id += 1;
        tokio::spawn(host_client(ctx.clone(), members.clone(), id, stream));
    }
    drop(svc);
    Ok(())
}

async fn host_client(ctx: Ctx, members: Members, id: u32, stream: DataStream) {
    let (mut r, w) = stream.split();
    let (tx, writer) = spawn_writer(w, ctx.sent.clone());
    let t2 = tx.clone();
    let local = match Local::open(ctx.engine, move |p| {
        t2.send(frame(T_DATA, 0, p));
    })
    .await
    {
        Ok(l) => l,
        Err(_) => return,
    };
    let (addr, sock) = (local.addr, local.sock.clone());
    let _ = tx.hi.try_send(frame(T_WELCOME, id, &ctx.yonet.pk().unwrap_or_default()));
    let _ = tx.hi.try_send(frame(T_MEMBERS, 0, &0u32.to_be_bytes()));
    let kapat = Arc::new(Notify::new());
    members.lock().unwrap().insert(id, Member { tx, local, icerde: false, an: Instant::now(), kapat: kapat.clone() });
    (ctx.on_member)(addr, true);

    loop {
        let (t, to, data) = match select(std::pin::pin!(read_frame(&mut r)), std::pin::pin!(kapat.notified())).await {
            Either::Left((Some(c), _)) => c,
            Either::Left(_) => break,
            Either::Right(_) => {
                tokio::time::sleep(Duration::from_secs(1)).await; // son paketler (neden) yola çıksın
                break;
            }
        };
        if t != T_DATA || data.is_empty() || data.len() > 1600 {
            continue;
        }
        if to == 0 {
            let _ = sock.send_to(&data, ctx.engine).await;
        } else if to != id {
            let m = members.lock().unwrap();
            if let (Some(_), Some(m)) = (m.get(&id).filter(|c| c.icerde), m.get(&to).filter(|c| c.icerde)) {
                m.tx.send(frame(T_DATA, id, &data));
            }
        }
    }
    writer.abort();
    (ctx.on_member)(addr, false);
    let mut m = members.lock().unwrap();
    if m.remove(&id).is_some_and(|c| c.icerde) {
        broadcast_members(&m);
    }
}

// ───────────────────────────── Katılan ─────────────────────────────

async fn join(ctx: Ctx, client: Arc<TorClient<tor_rtcompat::PreferredRuntime>>, address: &str) -> Result<(), String> {
    let mut prefs = StreamPrefs::new();
    prefs.connect_to_onion_services(BoolOrAuto::Explicit(true));
    let mut ever = false;
    loop {
        ctx.set(match ever {
            _ if ctx.yonet.kapandi() => KAPANDI,
            true => "Odaya yeniden bağlanılıyor (Tor)…",
            false => "Odaya Tor üzerinden bağlanılıyor…",
        });
        let r = tokio::time::timeout(Duration::from_secs(120), client.connect_with_prefs((address, PORT), &prefs)).await;
        match r {
            Ok(Ok(stream)) => {
                let red = client_session(&ctx, stream, &mut ever).await;
                ctx.yonet.tor_koptu();
                let (yazi, bekle) = match red {
                    Some(KILITLI) => ("Oda kilitli: odayı kuran kişi yeni gelenleri almıyor. 15 sn sonra yeniden denenecek…", 15),
                    Some(DOLU) => ("Oda dolu (8/8 kişi). 15 sn sonra yeniden denenecek…", 15),
                    _ if ctx.yonet.kapandi() => (KAPANDI, 3),
                    _ if !ever => ("Odaya girilemedi. 15 sn sonra yeniden denenecek…", 15),
                    _ => ("Odayı kuran kişiyle bağlantı koptu. Yeniden deneniyor…", 3),
                };
                ctx.set(yazi);
                tokio::time::sleep(Duration::from_secs(bekle)).await;
            }
            _ => {
                ctx.set(if ctx.yonet.kapandi() { KAPANDI } else { "Oda bulunamadı: odayı kuran kişi henüz açmamış olabilir (ya da ad/parola farklı). 15 sn sonra yeniden denenecek…" });
                tokio::time::sleep(Duration::from_secs(15)).await;
            }
        }
    }
}

/// `girdi`: içeri alındık mı? Dönen: geri çevrildiysek nedeni.
async fn client_session(ctx: &Ctx, stream: DataStream, girdi: &mut bool) -> Option<u8> {
    let (mut r, w) = stream.split();
    let (tx, writer) = spawn_writer(w, ctx.sent.clone());
    let mut locals: HashMap<u32, Local> = HashMap::new();
    let mut me: Option<u32> = None;
    let mut red = None;
    while let Some((t, id, data)) = read_frame(&mut r).await {
        match t {
            T_WELCOME => {
                me = Some(id);
                ctx.yonet.sabitle(data.as_slice().try_into().ok());
                ctx.set("Odaya giriliyor…");
            }
            T_RED => red = data.first().copied(),
            T_MEMBERS => {
                let list: Vec<u32> = data.chunks_exact(4).map(|c| u32::from_be_bytes(c.try_into().unwrap())).collect();
                if me.is_some_and(|m| list.contains(&m)) {
                    *girdi = true;
                    ctx.set("Odaya Tor üzerinden bağlandın. IP adresin kimseye görünmüyor.");
                }
                let gone: Vec<u32> = locals.keys().copied().filter(|k| !list.contains(k)).collect();
                for k in gone {
                    if let Some(l) = locals.remove(&k) {
                        (ctx.on_member)(l.addr, false);
                    }
                }
                for m in list {
                    if Some(m) == me || locals.contains_key(&m) {
                        continue;
                    }
                    let t2 = tx.clone();
                    if let Ok(l) = Local::open(ctx.engine, move |p| {
                        t2.send(frame(T_DATA, m, p));
                    })
                    .await
                    {
                        (ctx.on_member)(l.addr, true);
                        locals.insert(m, l);
                    }
                }
            }
            T_DATA => {
                if let Some(l) = locals.get(&id) {
                    let _ = l.sock.send_to(&data, ctx.engine).await;
                }
            }
            _ => {}
        }
    }
    writer.abort();
    for (_, l) in locals.drain() {
        (ctx.on_member)(l.addr, false);
    }
    red
}

/// Testler için: motoru `y`nin odasına Tor üzerinden bağlar.
#[cfg(test)]
pub(crate) fn dene_baslat(seed: &[u8; 32], y: &Arc<Yonet>, e: &Arc<crate::engine::Engine>, adres: SocketAddr) -> TorRoom {
    let (e1, e2) = (e.clone(), e.clone());
    let uye: MemberFn = Arc::new(move |a, on| if on { e1.add_target(a) } else { e1.remove_target(a) });
    let tor = TorRoom::start(seed, y.clone(), adres, uye, Arc::new(move |a| e2.adres_var(a))).unwrap();
    y.calistir(e.clone(), None, Box::new(|n| println!("görüşme bitti: {n:?}")));
    tor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onion_adresi_tohumdan() {
        let (_, a) = onion_of(&[3u8; 32]);
        let (_, b) = onion_of(&[3u8; 32]);
        let (_, c) = onion_of(&[4u8; 32]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.ends_with(".onion") && a.len() == 62, "{a}");
    }

    /// Gerçek Tor ağı: açık bir odaya 24 kez bakılır; kaçı, ne kadar sürede bulur? İnternet ister.
    #[test]
    #[ignore]
    fn tor_bakis() {
        let y = Yonet::new(true, true);
        let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let motor = sock.local_addr().unwrap();
        let t0 = Instant::now();
        let oda = TorRoom::start(&crate::keyring::random_bytes::<32>(), y.clone(), motor, Arc::new(|_, _| {}), Arc::new(|_| false)).unwrap();
        while !oda.status().contains("Tor'da açık") {
            assert!(t0.elapsed() < Duration::from_secs(150), "{}", oda.status());
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("açıldı: {:.0?}", t0.elapsed());
        let dir = std::env::temp_dir().join(format!("g50-tor-bakis-{}", std::process::id()));
        let ctx = Ctx { engine: motor, sent: Arc::default(), on_member: Arc::new(|_, _| {}), onay: Arc::new(|_| false), yonet: y.clone(), status: Arc::default() };
        let mut l = tokio::runtime::Runtime::new().unwrap().block_on(async {
            let c = make_client(&dir, &ctx).await.unwrap();
            let bak = || async {
                let t = Instant::now();
                (kapidaki(&c, &oda.address).await == Some(y.pk()), t.elapsed().as_secs_f32())
            };
            let mut l = vec![];
            for _ in 0..8 {
                let (a, b, c) = futures::future::join3(bak(), bak(), bak()).await;
                l.extend([a, b, c]);
            }
            l
        });
        let _ = std::fs::remove_dir_all(&dir);
        l.sort_by(|a, b| a.1.total_cmp(&b.1));
        println!("bulan {}/{}: {}", l.iter().filter(|x| x.0).count(), l.len(), l.iter().map(|x| format!("{:.1}{}", x.1, if x.0 { "" } else { "!" })).collect::<Vec<_>>().join(" "));
        assert!(l.iter().filter(|x| x.0).count() >= 22);
    }

    /// Gerçek Tor ağı üzerinden: biri odayı kurar, diğeri katılır; ses karşıya ulaşmalı.
    /// (İnternet ister, birkaç dakika sürebilir.)
    #[test]
    #[ignore]
    fn tor_uzerinden_oda() {
        use crate::engine::{Config, Engine, Security, Session, VirtualIo};
        use std::time::Instant;
        let seed = crate::keyring::random_bytes::<32>();
        let mk = |ad: &str, tone: bool| {
            let y = Yonet::new(tone, true);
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
        let (ea, aa, _, ya) = mk("Kuran", true);
        let (eb, ab, out_b, yb) = mk("Katılan", false);
        let t0 = Instant::now();
        let host = dene_baslat(&seed, &ya, &ea, aa);
        let cli = dene_baslat(&seed, &yb, &eb, ab);
        println!("oda adresi: {}", host.address);
        let ok = |e: &Engine| e.stats().peers.first().is_some_and(|p| p.rtt_ms > 0);
        let mut last = String::new();
        while !(ok(&ea) && ok(&eb)) && t0.elapsed() < Duration::from_secs(480) {
            let s = format!("kuran: {} | katılan: {}", host.status(), cli.status());
            if s != last {
                println!("{:5.0} sn  {s}", t0.elapsed().as_secs_f64());
                last = s;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(ok(&ea) && ok(&eb), "Tor üzerinden bağlanılamadı");
        println!("{:5.0} sn  bağlandı", t0.elapsed().as_secs_f64());
        out_b.lock().unwrap().clear();
        std::thread::sleep(Duration::from_secs(10));
        let rtt: Vec<u32> = [&ea, &eb].iter().map(|e| e.stats().peers[0].rtt_ms).collect();
        let pb = &eb.stats().peers[0];
        let o = out_b.lock().unwrap();
        let rms = (o.iter().map(|x| x * x).sum::<f32>() / o.len().max(1) as f32).sqrt();
        println!("gidiş-dönüş: {rtt:?} ms; katılanın duyduğu ses düzeyi {rms:.3}; kayıp %{:.1}; güvenlik kodu {:?}", pb.loss_pct, pb.safety);
        assert!(rms > 0.05, "ses ulaşmadı");
        drop(cli);
        drop(host);
    }

    #[test]
    fn dolgu_atlanir() {
        // Her boyutta dolgu (1 bayt dahil: 2 bayta yuvarlanır) gerçek çerçevelerin arasından atlanmalı.
        let mut b = Vec::new();
        for n in 1..40 {
            b.extend_from_slice(&frame(T_DATA, n as u32, &vec![n as u8; n]));
            pad(&mut b, n);
        }
        let mut r = futures::io::Cursor::new(b);
        for n in 1..40 {
            let got = futures::executor::block_on(read_frame(&mut r)).unwrap();
            assert_eq!(got, (T_DATA, n as u32, vec![n as u8; n]));
        }
        assert!(futures::executor::block_on(read_frame(&mut r)).is_none());
    }

    /// Gerçek Tor ağı: katılan kişi 3 saniyede bir konuşup susarken Tor'a yazılan bayt sayısı her saniye aynı
    /// kalmalı (sabit hız + dolgu). İnternet ister.
    #[test]
    #[ignore]
    fn tor_trafik_sabit() {
        use crate::engine::{Config, Engine, Security, Session, VirtualIo};
        use std::sync::atomic::AtomicBool;
        let seed = crate::keyring::random_bytes::<32>();
        let talk = Arc::new(AtomicBool::new(false));
        let mk = |ad: &str, talk: Option<Arc<AtomicBool>>| {
            let y = Yonet::new(talk.is_none(), true);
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
                        let on = talk.as_ref().is_some_and(|t| t.load(Ordering::Relaxed));
                        for (i, x) in b.iter_mut().enumerate() {
                            ph += (300.0 + 200.0 * (i as f32 / 480.0)) * std::f32::consts::TAU / 48_000.0;
                            *x = if on { 0.4 * ph.sin() * (1.0 + (ph * 0.013).sin()) * 0.5 } else { 0.0 };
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
        let (a, aa, out_a, ya) = mk("Kuran", None);
        let (b, ab, _, yb) = mk("Konuşan", Some(talk.clone()));
        let t0 = Instant::now();
        let ta = dene_baslat(&seed, &ya, &a, aa);
        let tb = dene_baslat(&seed, &yb, &b, ab);
        let ok = |e: &Engine| e.stats().peers.first().is_some_and(|p| p.rtt_ms > 0);
        while !(ok(&a) && ok(&b)) && t0.elapsed() < Duration::from_secs(480) {
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(ok(&a) && ok(&b), "Tor üzerinden bağlanılamadı");
        println!("{:.0} sn: bağlandı; düzey otursun diye 12 sn bekleniyor", t0.elapsed().as_secs_f64());
        std::thread::sleep(Duration::from_secs(12));
        out_a.lock().unwrap().clear();
        let (mut sb, mut sa) = (tb.sent_bytes(), ta.sent_bytes());
        let mut per_sec: Vec<(bool, u64, u64)> = Vec::new();
        for i in 0..24 {
            let on = (i / 3) % 2 == 1;
            talk.store(on, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(1));
            let (nb, na) = (tb.sent_bytes(), ta.sent_bytes());
            per_sec.push((on, nb - sb, na - sa));
            println!("{:2}. sn {}: katılan→Tor {} B, kuran→Tor {} B", i + 1, if on { "KONUŞUYOR" } else { "susuyor  " }, nb - sb, na - sa);
            (sb, sa) = (nb, na);
        }
        let o = out_a.lock().unwrap().clone();
        let rms = (o.iter().map(|x| x * x).sum::<f32>() / o.len().max(1) as f32).sqrt();
        let spread = |v: Vec<u64>| (*v.iter().min().unwrap(), *v.iter().max().unwrap());
        let (bmin, bmax) = spread(per_sec.iter().map(|x| x.1).collect());
        let mean = |on: bool| {
            let v: Vec<u64> = per_sec.iter().filter(|x| x.0 == on).map(|x| x.1).collect();
            v.iter().sum::<u64>() as f64 / v.len() as f64
        };
        println!(
            "katılan: saniyede {bmin}–{bmax} B; konuşurken ort. {:.0}, susarken ort. {:.0}; kuranın duyduğu ses {rms:.3}",
            mean(true),
            mean(false)
        );
        assert!(rms > 0.02, "ses ulaşmadı");
        assert!((bmax - bmin) as f64 <= bmax as f64 * 0.06, "trafik sabit değil: {bmin}–{bmax}");
        assert!((mean(true) - mean(false)).abs() <= mean(false) * 0.02, "konuşma trafikten okunabiliyor");
        drop((ta, tb));
    }

    #[test]
    fn cerceve() {
        let f = frame(T_DATA, 9, b"abc");
        let mut r = futures::io::Cursor::new(f);
        let got = futures::executor::block_on(read_frame(&mut r)).unwrap();
        assert_eq!(got, (T_DATA, 9, b"abc".to_vec()));
    }
}
