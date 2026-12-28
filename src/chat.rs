//! Yazışma (sohbet) ve dosya/görsel paylaşımı.
//!
//! - **Mesajlar** güvenilir gönderilir: her alıcı onay (ACK) verene kadar 600 ms'de bir yeniden gönderilir
//!   (en fazla 30 sn). Uzun metinler parçalara bölünür. Aynı mesaj iki kez gelirse bir kez gösterilir.
//! - **Dosyalar**: gönderen sohbete bir "dosya teklifi" yazar (ad, boyut, SHA-256). İsteyen alıcı dosyayı
//!   1150 baytlık parçalar hâlinde **kendisi ister** (alıcı güdümlü pencere). Kaybolan parça yeniden istenir.
//!   Gecikme artmaya başlayınca pencere küçülür: dosya inerken sesli görüşme takılmaz.
//!   Bitince SHA-256 doğrulanır ve dosya `İndirilenler\Ghost of 50cr4735` klasörüne konur.
//! - Görseller (25 MB'a kadar) kendiliğinden iner ve sohbette görünür; diğer dosyalar "İndir" ile.
//! - İstenirse dosyanın içindeki gizli bilgiler (konum, cihaz, tarih, yazar…) gönderilmeden silinir (`temiz`).
//!
//! Her şey ses motorunun şifreli kanalından (`engine::Net`) geçer; sunucu yok.

use crate::engine::{Net, NetPeer};
use crate::temiz::{self, Dosya, Silinen};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `[mesaj:8][parça:1][parça sayısı:1][veri]`
pub const KIND_CHAT: u8 = 7;
/// `[mesaj:8]`
pub const KIND_CHAT_ACK: u8 = 8;
/// `[dosya:8][n:1][(başlangıç:4, adet:2) × n]`
pub const KIND_FILE_REQ: u8 = 9;
/// `[dosya:8][parça no:4][veri]`
pub const KIND_FILE_DATA: u8 = 10;
/// `[dosya:8]` — bu dosya artık sunulmuyor
pub const KIND_FILE_GONE: u8 = 11;

const PART: usize = 1000;
/// Dosya parçası (UDP paketi ~1200 bayt kalsın: başlık + şifreleme dahil)
pub const CHUNK: usize = 1150;
/// Gönderilen dosyadan bir kerede okunan parça sayısı (~64 KB).
const OKUMA: usize = 56;
pub const MAX_TEXT_CHARS: usize = 4000;
pub const MAX_FILE: u64 = 8 << 30;
/// Bu boyuta kadar görseller sorulmadan indirilir.
pub const AUTO_IMAGE: u64 = 25 << 20;
const RESEND: Duration = Duration::from_millis(600);
const GIVE_UP: Duration = Duration::from_secs(30);
const STALL: Duration = Duration::from_secs(20);
const MAX_CWND: f64 = 4096.0;
const MIN_CWND: f64 = 8.0;

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn rand_u64() -> u64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let x = 0u8;
    let h = Sha256::digest(format!("{t}:{:p}:{}", &x, std::process::id()));
    u64::from_be_bytes(h[..8].try_into().unwrap())
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t")]
enum Wire {
    #[serde(rename = "metin")]
    Text { metin: String, zaman: u64 },
    #[serde(rename = "dosya")]
    File { zaman: u64, id: String, ad: String, boyut: u64, mime: String, sha: String },
}

/// Sohbetteki bir dosya.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DosyaBilgi {
    pub id: String,
    pub ad: String,
    pub boyut: u64,
    pub mime: String,
    pub gorsel: bool,
}

/// Sohbetteki bir mesaj.
#[derive(Serialize, Clone, Debug)]
pub struct Mesaj {
    /// Sıra numarası (1'den başlar)
    pub sira: u64,
    /// Gönderenin kimliği (16 hane)
    pub kimden: String,
    pub ad: String,
    pub benim: bool,
    /// Unix zamanı (ms)
    pub zaman: u64,
    pub metin: Option<String>,
    pub dosya: Option<DosyaBilgi>,
}

/// Bir dosyanın aktarım durumu.
#[derive(Serialize, Clone, Debug)]
pub struct Aktarim {
    pub id: String,
    /// "hazirlaniyor" | "sunuluyor" (bizim dosyamız) | "teklif" | "iniyor" | "dogrulaniyor" | "tamam" | "hata"
    pub durum: &'static str,
    pub alinan: u64,
    pub boyut: u64,
    /// bayt/sn
    pub hiz: f64,
    pub hata: Option<String>,
    /// Bizim dosyamızsa ve bilgileri silindiyse nelerin silindiği
    pub silinen: Option<Silinen>,
}

/// Dosya neden gönderilemedi
pub enum Engel {
    /// Bilgileri silinemiyor (türü tanınmıyor ya da içi açılamadı): olduğu gibi gönderilsin mi diye sorulmalı
    Temizlenemez,
    Hata(String),
}

impl From<String> for Engel {
    fn from(e: String) -> Engel {
        Engel::Hata(e)
    }
}

impl std::fmt::Display for Engel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Engel::Temizlenemez => f.write_str("Dosyanın bilgileri silinemedi, gönderilmedi."),
            Engel::Hata(e) => f.write_str(e),
        }
    }
}

struct Out {
    parts: Vec<Vec<u8>>,
    pending: HashSet<u64>,
    started: Instant,
    last: Instant,
    sira: u64,
}

struct In {
    parts: Vec<Option<Vec<u8>>>,
    got: usize,
    t: Instant,
}

struct Download {
    from: u64,
    size: u64,
    n: u32,
    sha: String,
    tmp: PathBuf,
    dest: PathBuf,
    file: File,
    have: Vec<u64>,
    have_n: u32,
    /// parça → istenme anı
    inflight: HashMap<u32, Instant>,
    retry: VecDeque<u32>,
    next: u32,
    cwnd: f64,
    base_rtt: Duration,
    rtt: Duration,
    last_cut: Instant,
    last_data: Instant,
    started: Instant,
    bytes: u64,
}

impl Download {
    fn has(&self, i: u32) -> bool {
        self.have[(i / 64) as usize] >> (i % 64) & 1 == 1
    }
    fn mark(&mut self, i: u32) {
        self.have[(i / 64) as usize] |= 1 << (i % 64);
        self.have_n += 1;
    }
}

struct FileState {
    from: u64,
    info: DosyaBilgi,
    sha: String,
    durum: &'static str,
    path: Option<PathBuf>,
    alinan: u64,
    hiz: f64,
    hata: Option<String>,
    silinen: Option<Silinen>,
}

#[derive(Default)]
struct State {
    log: Vec<Mesaj>,
    outgoing: HashMap<u64, Out>,
    incoming: HashMap<(u64, u64), In>,
    seen: HashMap<(u64, u64), Instant>,
    offered: HashMap<u64, Arc<Dosya>>,
    files: HashMap<u64, FileState>,
    order: Vec<u64>,
    downloads: HashMap<u64, Download>,
    /// gönderdiğimiz metin mesajlarının teslim durumu: sıra → (bekleyen, toplam)
    delivery: HashMap<u64, (usize, usize)>,
}

enum Job {
    Serve { to: u64, file: u64, ranges: Vec<(u32, u16)> },
}

struct Inner {
    net: Net,
    st: Mutex<State>,
    /// Bakım iş parçacığına yeni iş çıktı (onay bekleyen mesaj, indirme) ya da sohbet kapanıyor
    is_var: Condvar,
    running: AtomicBool,
    dir: PathBuf,
    jobs: Mutex<Option<mpsc::Sender<Job>>>,
    /// Başkasından mesaj ya da dosya gelince çağrılır (bildirim sesi için)
    on_incoming: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Sohbet geçmişini tutan (isteğe bağlı)
    on_log: Mutex<Option<Arc<dyn Fn(Olan) + Send + Sync>>>,
}

/// Sohbette olan biten (geçmişe yazmak için)
pub enum Olan {
    /// Yeni mesaj. Kendi gönderdiğimiz dosyaysa diskteki yeri de.
    Mesaj(Mesaj, Option<PathBuf>),
    /// Dosya indi: (kimliği, yeri)
    Indi(String, PathBuf),
}

pub struct Chat {
    inner: Arc<Inner>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

/// Dosya adından MIME türü (yalnızca gösterim için).
pub fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "txt" | "log" => "text/plain",
        "exe" | "msi" => "application/x-msdownload",
        _ => "application/octet-stream",
    }
}

fn is_image(mime: &str) -> bool {
    matches!(mime, "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp")
}

/// Gelen dosya adını güvenli hâle getirir (klasör ayırıcıları, Windows'un yasak karakterleri…).
pub fn safe_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    s = s.trim().trim_matches('.').to_string();
    if s.is_empty() {
        s = "dosya".into();
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "LPT1", "LPT2", "LPT3"].contains(&stem.as_str()) {
        s = format!("_{s}");
    }
    if s.chars().count() > 120 {
        let ext: String = s.rsplit_once('.').map(|(_, e)| e.chars().take(10).collect()).unwrap_or_default();
        let head: String = s.chars().take(100).collect();
        s = if ext.is_empty() { head } else { format!("{head}.{ext}") };
    }
    s
}

/// Klasörde aynı adlı dosya varsa "ad (1).uzantı" gibi boş bir ad bulur.
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..10_000 {
        let p = dir.join(format!("{stem} ({i}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem}-{}{ext}", rand_u64()))
}

/// İnen dosya Android'e bildirilir ki Galeri ve Dosyalar onu hemen göstersin.
#[cfg(target_os = "android")]
pub static INDI: std::sync::OnceLock<fn(&Path)> = std::sync::OnceLock::new();

/// Varsayılan indirme klasörü: `İndirilenler\Ghost of 50cr4735`.
pub fn default_dir() -> PathBuf {
    // Telefonun ortak İndirilenler klasörü: yolunu uygulama açılırken Android söyler.
    #[cfg(target_os = "android")]
    if let Some(d) = std::env::var_os("GOS_INDIRILENLER") {
        return PathBuf::from(d).join("Ghost of 50cr4735");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    #[cfg(not(windows))]
    if let Some(d) = home.as_deref().and_then(xdg_indirilenler) {
        return d.join("Ghost of 50cr4735");
    }
    home.map(|h| h.join("Downloads")).unwrap_or_else(std::env::temp_dir).join("Ghost of 50cr4735")
}

/// Linux'ta İndirilenler klasörünün asıl adı sistemin diline göre değişir (ör. `~/İndirilenler`):
/// `~/.config/user-dirs.dirs` içindeki `XDG_DOWNLOAD_DIR`.
#[cfg(not(windows))]
fn xdg_indirilenler(home: &Path) -> Option<PathBuf> {
    let ayar = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    let metin = std::fs::read_to_string(ayar.join("user-dirs.dirs")).ok()?;
    xdg_satiri(&metin, home)
}

#[cfg(not(windows))]
fn xdg_satiri(metin: &str, home: &Path) -> Option<PathBuf> {
    let deger = metin.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?.trim().strip_prefix('"')?.strip_suffix('"')?;
    let yol = match deger.strip_prefix("$HOME") {
        Some(kalan) => home.join(kalan.trim_start_matches('/')),
        None => PathBuf::from(deger),
    };
    // "$HOME/" tek başına: klasör ayrılmamış demektir
    (yol.is_absolute() && yol != home).then_some(yol)
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(windows)]
pub(crate) fn read_at(f: &File, buf: &mut [u8], off: u64) -> std::io::Result<usize> {
    use std::os::windows::fs::FileExt;
    f.seek_read(buf, off)
}
#[cfg(not(windows))]
pub(crate) fn read_at(f: &File, buf: &mut [u8], off: u64) -> std::io::Result<usize> {
    use std::os::unix::fs::FileExt;
    f.read_at(buf, off)
}
#[cfg(windows)]
fn write_at(f: &File, buf: &[u8], off: u64) -> std::io::Result<usize> {
    use std::os::windows::fs::FileExt;
    f.seek_write(buf, off)
}
#[cfg(not(windows))]
fn write_at(f: &File, buf: &[u8], off: u64) -> std::io::Result<usize> {
    use std::os::unix::fs::FileExt;
    f.write_at(buf, off)
}

impl Chat {
    /// Sohbeti başlatır. İnen dosyalar `dir` klasörüne konur.
    pub fn start(net: Net, dir: PathBuf) -> Chat {
        let (tx, rx) = mpsc::channel::<Job>();
        let inner = Arc::new(Inner {
            net: net.clone(),
            st: Mutex::new(State::default()),
            is_var: Condvar::new(),
            running: AtomicBool::new(true),
            dir,
            jobs: Mutex::new(Some(tx)),
            on_incoming: Mutex::new(None),
            on_log: Mutex::new(None),
        });
        let w = Arc::downgrade(&inner);
        let h = move |f: fn(&Arc<Inner>, u64, &[u8])| {
            let w = w.clone();
            Arc::new(move |from: u64, body: &[u8]| {
                if let Some(i) = w.upgrade() {
                    f(&i, from, body)
                }
            })
        };
        net.set_handler(KIND_CHAT, h(Inner::on_chat));
        net.set_handler(KIND_CHAT_ACK, h(Inner::on_ack));
        net.set_handler(KIND_FILE_REQ, h(Inner::on_req));
        net.set_handler(KIND_FILE_DATA, h(Inner::on_data));
        net.set_handler(KIND_FILE_GONE, h(Inner::on_gone));
        let mut threads = Vec::new();
        {
            let i = inner.clone();
            threads.push(thread::Builder::new().name("mokoko-sohbet".into()).spawn(move || i.tick_loop()).unwrap());
        }
        {
            let i = inner.clone();
            threads.push(
                thread::Builder::new().name("mokoko-dosya-gonder".into()).spawn(move || i.serve_loop(rx)).unwrap(),
            );
        }
        Chat { inner, threads: Mutex::new(threads) }
    }

    /// Metin mesajı gönderir.
    pub fn send_text(&self, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        if text.chars().count() > MAX_TEXT_CHARS {
            return Err(format!("Mesaj çok uzun (en fazla {MAX_TEXT_CHARS} karakter)."));
        }
        let zaman = unix_ms();
        let wire = Wire::Text { metin: text.to_string(), zaman };
        let i = &self.inner;
        let sira = i.push_log(i.net.my_id(), &i.net.my_name(), true, zaman, Some(text.to_string()), None);
        i.send_wire(&wire, Some(sira));
        Ok(())
    }

    /// Dosya gönderir (sohbete teklif yazar; isteyenler indirir). SHA-256 arka planda hesaplanır.
    /// `temizle`: içindeki bilgiler silinerek gönderilir (diskteki dosya değişmez).
    pub fn send_file(&self, path: &Path, temizle: bool) -> Result<(), Engel> {
        let acilamadi = |e: std::io::Error| format!("Dosya açılamadı: {e}");
        let meta = std::fs::metadata(path).map_err(acilamadi)?;
        if !meta.is_file() {
            return Err("Klasör gönderilemez; önce sıkıştır (zip).".to_string().into());
        }
        if meta.len() > MAX_FILE {
            return Err(format!("Dosya çok büyük (en fazla {} GB).", MAX_FILE >> 30).into());
        }
        let mut ad = safe_name(&path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        let (dosya, silinen) = if temizle {
            let t = temiz::temizle(path, &ad).map_err(acilamadi)?.ok_or(Engel::Temizlenemez)?;
            ad = t.ad;
            (t.dosya, Some(t.silinen))
        } else {
            (File::open(path).and_then(Dosya::oldugu_gibi).map_err(acilamadi)?, None)
        };
        let mime = mime_of(&ad).to_string();
        let id = rand_u64();
        let info = DosyaBilgi { id: format!("{id:016x}"), ad, boyut: dosya.boyut(), mime: mime.clone(), gorsel: is_image(&mime) };
        let i = self.inner.clone();
        {
            let mut st = i.st.lock().unwrap();
            st.files.insert(
                id,
                FileState {
                    from: i.net.my_id(),
                    info: info.clone(),
                    sha: String::new(),
                    durum: "hazirlaniyor",
                    path: Some(path.to_path_buf()),
                    alinan: 0,
                    hiz: 0.0,
                    hata: None,
                    silinen,
                },
            );
            st.order.push(id);
        }
        let zaman = unix_ms();
        i.push_log(i.net.my_id(), &i.net.my_name(), true, zaman, None, Some(info.clone()));
        thread::spawn(move || {
            let res = dosya.ozet();
            let mut st = i.st.lock().unwrap();
            match res {
                Ok(sha) => {
                    st.offered.insert(id, Arc::new(dosya));
                    if let Some(fs) = st.files.get_mut(&id) {
                        fs.durum = "sunuluyor";
                        fs.sha = sha.clone();
                        fs.alinan = fs.info.boyut;
                    }
                    drop(st);
                    let wire = Wire::File { zaman, id: info.id, ad: info.ad, boyut: info.boyut, mime: info.mime, sha };
                    i.send_wire(&wire, None);
                }
                Err(e) => {
                    if let Some(fs) = st.files.get_mut(&id) {
                        fs.durum = "hata";
                        fs.hata = Some(format!("Dosya okunamadı: {e}"));
                    }
                }
            }
        });
        Ok(())
    }

    /// Dosyayı indirmeye başlar (zaten iniyorsa ya da indiyse bir şey yapmaz).
    pub fn download(&self, id: u64) -> Result<(), String> {
        self.inner.start_download(id)
    }

    /// İndirmeyi iptal eder.
    pub fn cancel(&self, id: u64) {
        let mut st = self.inner.st.lock().unwrap();
        if let Some(d) = st.downloads.remove(&id) {
            drop(d.file);
            let _ = std::fs::remove_file(&d.tmp);
        }
        if let Some(f) = st.files.get_mut(&id) {
            if f.durum == "iniyor" {
                f.durum = "teklif";
                f.alinan = 0;
                f.hiz = 0.0;
            }
        }
    }

    /// `sira`dan sonraki mesajlar.
    pub fn messages_since(&self, sira: u64) -> Vec<Mesaj> {
        let st = self.inner.st.lock().unwrap();
        let start = st.log.partition_point(|m| m.sira <= sira);
        st.log[start..].to_vec()
    }

    /// Bilinen tüm dosyaların durumu.
    pub fn transfers(&self) -> Vec<Aktarim> {
        let st = self.inner.st.lock().unwrap();
        st.order
            .iter()
            .filter_map(|id| st.files.get(id).map(|f| (id, f)))
            .map(|(id, f)| Aktarim {
                id: format!("{id:016x}"),
                durum: f.durum,
                alinan: f.alinan,
                boyut: f.info.boyut,
                hiz: f.hiz,
                hata: f.hata.clone(),
                silinen: f.silinen,
            })
            .collect()
    }

    /// Gönderdiğimiz metin mesajlarının teslim durumu: (sıra, "gonderiliyor" | "iletildi" | "kismen" | "iletilemedi").
    pub fn delivery(&self) -> Vec<(u64, &'static str)> {
        let st = self.inner.st.lock().unwrap();
        let mut v: Vec<(u64, &'static str)> = st
            .delivery
            .iter()
            .map(|(s, (pend, tot))| {
                let live = st.outgoing.values().any(|o| o.sira == *s);
                let d = match (*pend, live) {
                    (0, _) => "iletildi",
                    (_, true) => "gonderiliyor",
                    (p, false) if p < *tot => "kismen",
                    _ => "iletilemedi",
                };
                (*s, d)
            })
            .collect();
        v.sort_unstable();
        v
    }

    /// İnmiş ya da bizim gönderdiğimiz dosyanın yolu.
    pub fn file_path(&self, id: u64) -> Option<PathBuf> {
        let st = self.inner.st.lock().unwrap();
        let f = st.files.get(&id)?;
        if f.durum == "tamam" || f.durum == "sunuluyor" || f.durum == "hazirlaniyor" {
            f.path.clone()
        } else {
            None
        }
    }

    /// Başkasından mesaj ya da dosya geldiğinde çağrılacak işlev.
    pub fn set_on_incoming(&self, f: Arc<dyn Fn() + Send + Sync>) {
        *self.inner.on_incoming.lock().unwrap() = Some(f);
    }

    /// Her yeni mesajda ve inen dosyada çağrılır. `None`: bırak (işlevin tuttuğu her şey de bırakılır).
    pub fn set_on_log(&self, f: Option<Arc<dyn Fn(Olan) + Send + Sync>>) {
        *self.inner.on_log.lock().unwrap() = f;
    }

    pub fn stop(&self) {
        let i = &self.inner;
        if !i.running.swap(false, Ordering::Relaxed) {
            return;
        }
        for k in [KIND_CHAT, KIND_CHAT_ACK, KIND_FILE_REQ, KIND_FILE_DATA, KIND_FILE_GONE] {
            i.net.remove_handler(k);
        }
        i.jobs.lock().unwrap().take();
        drop(i.st.lock().unwrap()); // bakım iş parçacığı uyumaya hazırlanıyorsa bildirimi kaçırmasın
        i.is_var.notify_all();
        for h in self.threads.lock().unwrap().drain(..) {
            let _ = h.join();
        }
        let mut st = i.st.lock().unwrap();
        for (_, d) in st.downloads.drain() {
            drop(d.file);
            let _ = std::fs::remove_file(&d.tmp);
        }
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Inner {
    fn push_log(&self, from: u64, ad: &str, benim: bool, zaman: u64, metin: Option<String>, dosya: Option<DosyaBilgi>) -> u64 {
        let mut st = self.st.lock().unwrap();
        let sira = st.log.last().map_or(1, |m| m.sira + 1);
        let m = Mesaj { sira, kimden: format!("{from:016x}"), ad: ad.to_string(), benim, zaman, metin, dosya };
        st.log.push(m.clone());
        let yol = m.dosya.as_ref().filter(|_| benim).and_then(|d| st.files.get(&u64::from_str_radix(&d.id, 16).ok()?)?.path.clone());
        drop(st);
        self.bildir(Olan::Mesaj(m, yol));
        if !benim {
            let f = self.on_incoming.lock().unwrap().clone();
            if let Some(f) = f {
                f();
            }
        }
        sira
    }

    fn bildir(&self, o: Olan) {
        let f = self.on_log.lock().unwrap().clone();
        if let Some(f) = f {
            f(o);
        }
    }

    fn recipients(&self) -> Vec<u64> {
        let me = self.net.my_id();
        let peers: Vec<NetPeer> = self.net.peers();
        // Yankı testinde (yalnızca kendimiz bağlıyken) kendimize gönderilir.
        let others: Vec<u64> = peers.iter().map(|p| p.id).filter(|id| *id != me).collect();
        if others.is_empty() {
            peers.iter().map(|p| p.id).collect()
        } else {
            others
        }
    }

    fn send_wire(&self, wire: &Wire, sira: Option<u64>) {
        let data = serde_json::to_vec(wire).unwrap_or_default();
        let id = rand_u64();
        let n = data.len().div_ceil(PART).max(1);
        let parts: Vec<Vec<u8>> = (0..n)
            .map(|k| {
                let mut p = Vec::with_capacity(10 + PART);
                p.extend_from_slice(&id.to_be_bytes());
                p.push(k as u8);
                p.push(n as u8);
                p.extend_from_slice(&data[k * PART..((k + 1) * PART).min(data.len())]);
                p
            })
            .collect();
        let to = self.recipients();
        for p in &parts {
            self.net.send_many(&to, KIND_CHAT, p);
        }
        let mut st = self.st.lock().unwrap();
        if let Some(s) = sira {
            st.delivery.insert(s, (to.len(), to.len()));
        }
        if !to.is_empty() {
            let now = Instant::now();
            st.outgoing.insert(id, Out { parts, pending: to.into_iter().collect(), started: now, last: now, sira: sira.unwrap_or(0) });
            self.is_var.notify_one();
        }
    }

    fn on_chat(self: &Arc<Self>, from: u64, b: &[u8]) {
        if b.len() < 10 {
            return;
        }
        let id = u64::from_be_bytes(b[..8].try_into().unwrap());
        let (k, n) = (b[8] as usize, b[9] as usize);
        if n == 0 || k >= n {
            return;
        }
        let key = (from, id);
        let mut st = self.st.lock().unwrap();
        // Onay yalnızca mesajın tamamı gelince: tek parça gelince onaylanırsa gönderen kalan (kaybolan)
        // parçaları bir daha göndermiyordu ve uzun mesaj hiç ulaşmıyordu.
        if st.seen.contains_key(&key) {
            drop(st);
            self.net.send(from, KIND_CHAT_ACK, &id.to_be_bytes());
            return;
        }
        let e = st.incoming.entry(key).or_insert_with(|| In { parts: vec![None; n], got: 0, t: Instant::now() });
        if e.parts.len() != n || e.parts[k].is_some() {
            return;
        }
        e.parts[k] = Some(b[10..].to_vec());
        e.got += 1;
        if e.got < n {
            return;
        }
        let e = st.incoming.remove(&key).unwrap();
        st.seen.insert(key, Instant::now());
        drop(st);
        self.net.send(from, KIND_CHAT_ACK, &id.to_be_bytes());
        let data: Vec<u8> = e.parts.into_iter().flatten().flatten().collect();
        let Ok(wire) = serde_json::from_slice::<Wire>(&data) else { return };
        let ad = self.net.peer_name(from).unwrap_or_else(|| "?".into());
        let benim = from == self.net.my_id();
        match wire {
            Wire::Text { metin, zaman } => {
                let metin: String = metin.chars().take(MAX_TEXT_CHARS).collect();
                if !benim {
                    self.push_log(from, &ad, false, zaman, Some(metin), None);
                }
            }
            Wire::File { zaman, id, ad: fad, boyut, mime, sha } => {
                let Ok(fid) = u64::from_str_radix(&id, 16) else { return };
                if benim || boyut > MAX_FILE {
                    return;
                }
                let fad = safe_name(&fad);
                // Gönderenin söylediği türe değil, uzantıya güven.
                let _ = mime;
                let mime = mime_of(&fad).to_string();
                let info = DosyaBilgi { id: format!("{fid:016x}"), ad: fad, boyut, mime: mime.clone(), gorsel: is_image(&mime) };
                {
                    let mut st = self.st.lock().unwrap();
                    st.files.insert(
                        fid,
                        FileState { from, info: info.clone(), sha, durum: "teklif", path: None, alinan: 0, hiz: 0.0, hata: None, silinen: None },
                    );
                    st.order.push(fid);
                }
                self.push_log(from, &ad, false, zaman, None, Some(info.clone()));
                if info.gorsel && boyut <= AUTO_IMAGE {
                    let _ = self.start_download(fid);
                }
            }
        }
    }

    fn on_ack(self: &Arc<Self>, from: u64, b: &[u8]) {
        if b.len() < 8 {
            return;
        }
        let id = u64::from_be_bytes(b[..8].try_into().unwrap());
        let mut st = self.st.lock().unwrap();
        let Some(o) = st.outgoing.get_mut(&id) else { return };
        if !o.pending.remove(&from) {
            return;
        }
        let (sira, left) = (o.sira, o.pending.len());
        if left == 0 {
            st.outgoing.remove(&id);
        }
        if let Some(d) = st.delivery.get_mut(&sira) {
            d.0 = d.0.saturating_sub(1);
        }
    }

    fn on_req(self: &Arc<Self>, from: u64, b: &[u8]) {
        if b.len() < 9 {
            return;
        }
        let file = u64::from_be_bytes(b[..8].try_into().unwrap());
        let n = b[8] as usize;
        if b.len() < 9 + n * 6 {
            return;
        }
        let ranges = b[9..9 + n * 6]
            .chunks_exact(6)
            .map(|c| (u32::from_be_bytes(c[..4].try_into().unwrap()), u16::from_be_bytes([c[4], c[5]])))
            .collect();
        if let Some(tx) = self.jobs.lock().unwrap().as_ref() {
            let _ = tx.send(Job::Serve { to: from, file, ranges });
        }
    }

    fn on_data(self: &Arc<Self>, from: u64, b: &[u8]) {
        if b.len() < 12 {
            return;
        }
        let file = u64::from_be_bytes(b[..8].try_into().unwrap());
        let idx = u32::from_be_bytes(b[8..12].try_into().unwrap());
        let data = &b[12..];
        let now = Instant::now();
        let mut st = self.st.lock().unwrap();
        let Some(d) = st.downloads.get_mut(&file) else { return };
        if d.from != from || idx >= d.n || d.has(idx) {
            return;
        }
        let expect = if idx + 1 == d.n { (d.size - idx as u64 * CHUNK as u64) as usize } else { CHUNK };
        if data.len() != expect {
            return;
        }
        if write_at(&d.file, data, idx as u64 * CHUNK as u64).is_err() {
            return;
        }
        d.mark(idx);
        d.bytes += data.len() as u64;
        d.last_data = now;
        // Gecikme temelli pencere (LEDBAT benzeri): kuyruk dolmaya başlayınca büyümeyi kes.
        if let Some(t) = d.inflight.remove(&idx) {
            let rtt = now - t;
            d.rtt = (d.rtt * 7 + rtt) / 8;
            if rtt < d.base_rtt {
                d.base_rtt = rtt;
            }
            if rtt > d.base_rtt + Duration::from_millis(60) {
                d.cwnd = (d.cwnd * 0.995).max(MIN_CWND);
            } else if d.cwnd < 64.0 {
                d.cwnd = (d.cwnd + 1.0).min(MAX_CWND);
            } else {
                d.cwnd = (d.cwnd + 4.0 / d.cwnd).min(MAX_CWND);
            }
        }
        let bytes = d.bytes;
        let el = d.started.elapsed().as_secs_f64().max(0.001);
        if let Some(f) = st.files.get_mut(&file) {
            f.alinan = bytes;
            f.hiz = bytes as f64 / el;
        }
    }

    fn on_gone(self: &Arc<Self>, from: u64, b: &[u8]) {
        if b.len() < 8 {
            return;
        }
        let file = u64::from_be_bytes(b[..8].try_into().unwrap());
        let mut st = self.st.lock().unwrap();
        if st.downloads.get(&file).is_some_and(|d| d.from == from) {
            let d = st.downloads.remove(&file).unwrap();
            drop(d.file);
            let _ = std::fs::remove_file(&d.tmp);
            if let Some(f) = st.files.get_mut(&file) {
                f.durum = "hata";
                f.hata = Some("Gönderen dosyayı artık paylaşmıyor.".into());
            }
        }
    }

    fn start_download(self: &Arc<Self>, id: u64) -> Result<(), String> {
        let mut st = self.st.lock().unwrap();
        let f = st.files.get(&id).ok_or("Dosya bulunamadı")?;
        if f.durum != "teklif" && f.durum != "hata" {
            return Ok(());
        }
        if f.from == self.net.my_id() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("İndirme klasörü açılamadı: {e}"))?;
        let dest = free_path(&self.dir, &f.info.ad);
        let tmp = self.dir.join(format!(".{:016x}.mokoko-iniyor", id));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| format!("Dosya oluşturulamadı: {e}"))?;
        let size = f.info.boyut;
        file.set_len(size).map_err(|e| format!("Diskte yer yok: {e}"))?;
        let n = size.div_ceil(CHUNK as u64) as u32;
        let now = Instant::now();
        let d = Download {
            from: f.from,
            size,
            n,
            sha: f.sha.clone(),
            tmp,
            dest,
            file,
            have: vec![0; (n as usize).div_ceil(64).max(1)],
            have_n: 0,
            inflight: HashMap::new(),
            retry: VecDeque::new(),
            next: 0,
            cwnd: 32.0,
            base_rtt: Duration::from_secs(10),
            rtt: Duration::from_millis(150),
            last_cut: now,
            last_data: now,
            started: now,
            bytes: 0,
        };
        st.downloads.insert(id, d);
        self.is_var.notify_one();
        let f = st.files.get_mut(&id).unwrap();
        f.durum = "iniyor";
        f.hata = None;
        f.alinan = 0;
        Ok(())
    }

    /// Sohbet bakımı: mesajları yeniden gönder, indirmeleri yönet. İş varken 10 ms'de bir, yokken uyur.
    fn tick_loop(self: Arc<Self>) {
        let mut last_clean = Instant::now();
        while self.running.load(Ordering::Relaxed) && self.net.is_running() {
            let mut sends: Vec<(Vec<u64>, Vec<Vec<u8>>)> = Vec::new();
            let mut reqs: Vec<(u64, Vec<u8>)> = Vec::new();
            let mut finished: Vec<u64> = Vec::new();
            {
                let st = self.st.lock().unwrap();
                let bos = st.outgoing.is_empty() && st.downloads.is_empty() && self.running.load(Ordering::Relaxed);
                let (mut st, _) = self.is_var.wait_timeout(st, Duration::from_millis(if bos { 10_000 } else { 10 })).unwrap();
                let now = Instant::now();
                // Mesajları yeniden gönder (yalnızca onay vermeyenlere); ayrılanları bekleme.
                let alive: HashSet<u64> = self.net.peers().iter().map(|p| p.id).collect();
                let mut dead = Vec::new();
                for (id, o) in st.outgoing.iter_mut() {
                    o.pending.retain(|p| alive.contains(p));
                    if o.pending.is_empty() || now - o.started > GIVE_UP {
                        dead.push(*id);
                    } else if now - o.last > RESEND {
                        o.last = now;
                        sends.push((o.pending.iter().copied().collect(), o.parts.clone()));
                    }
                }
                for id in dead {
                    st.outgoing.remove(&id);
                }

                // İndirmeler
                let mut failed = Vec::new();
                for (id, d) in st.downloads.iter_mut() {
                    if d.have_n == d.n {
                        finished.push(*id);
                        continue;
                    }
                    if now - d.last_data > STALL {
                        failed.push(*id);
                        continue;
                    }
                    // Süresi dolanları yeniden iste; kayıp = tıkanıklık, pencereyi yarıya indir (RTT'de bir kez).
                    let rto = (d.rtt * 3).max(Duration::from_millis(250));
                    let expired: Vec<u32> = d.inflight.iter().filter(|(_, t)| now - **t > rto).map(|(i, _)| *i).collect();
                    if !expired.is_empty() {
                        for i in &expired {
                            d.inflight.remove(i);
                            d.retry.push_back(*i);
                        }
                        if now - d.last_cut > d.rtt.max(Duration::from_millis(100)) {
                            d.cwnd = (d.cwnd / 2.0).max(MIN_CWND);
                            d.last_cut = now;
                        }
                    }
                    let mut want: Vec<u32> = Vec::new();
                    while d.inflight.len() + want.len() < d.cwnd as usize {
                        let i = if let Some(i) = d.retry.pop_front() {
                            i
                        } else {
                            while d.next < d.n && d.has(d.next) {
                                d.next += 1;
                            }
                            if d.next >= d.n {
                                break;
                            }
                            d.next += 1;
                            d.next - 1
                        };
                        if !d.has(i) {
                            want.push(i);
                        }
                    }
                    for i in &want {
                        d.inflight.insert(*i, now);
                    }
                    want.sort_unstable();
                    // Ardışık parçaları aralık olarak paketle.
                    let mut ranges: Vec<(u32, u16)> = Vec::new();
                    for i in want {
                        match ranges.last_mut() {
                            Some((s, c)) if *s + *c as u32 == i && *c < u16::MAX => *c += 1,
                            _ => ranges.push((i, 1)),
                        }
                    }
                    for chunk in ranges.chunks(150) {
                        let mut p = Vec::with_capacity(9 + chunk.len() * 6);
                        p.extend_from_slice(&id.to_be_bytes());
                        p.push(chunk.len() as u8);
                        for (s, c) in chunk {
                            p.extend_from_slice(&s.to_be_bytes());
                            p.extend_from_slice(&c.to_be_bytes());
                        }
                        reqs.push((d.from, p));
                    }
                }
                for id in failed {
                    let d = st.downloads.remove(&id).unwrap();
                    drop(d.file);
                    let _ = std::fs::remove_file(&d.tmp);
                    if let Some(f) = st.files.get_mut(&id) {
                        f.durum = "hata";
                        f.hata = Some("Gönderen yanıt vermiyor (odadan ayrılmış olabilir).".into());
                    }
                }
                for id in &finished {
                    if let Some(f) = st.files.get_mut(id) {
                        f.durum = "dogrulaniyor";
                    }
                }
                if now - last_clean > Duration::from_secs(10) {
                    last_clean = now;
                    st.seen.retain(|_, t| now - *t < Duration::from_secs(600));
                    st.incoming.retain(|_, e| now - e.t < GIVE_UP * 2);
                }
            }
            for (to, parts) in sends {
                for p in parts {
                    self.net.send_many(&to, KIND_CHAT, &p);
                }
            }
            for (to, p) in reqs {
                self.net.send(to, KIND_FILE_REQ, &p);
            }
            for id in finished {
                self.finish(id);
            }
        }
    }

    /// İndirme bitti: SHA-256'yı doğrula, dosyayı yerine koy (arka planda).
    fn finish(self: &Arc<Self>, id: u64) {
        let Some(d) = self.st.lock().unwrap().downloads.remove(&id) else { return };
        let me = self.clone();
        thread::spawn(move || {
            let Download { file, tmp, dest, sha, .. } = d;
            let res = file.sync_all().map_err(|e| e.to_string()).and_then(|_| {
                drop(file);
                let got = sha256_file(&tmp).map_err(|e| e.to_string())?;
                if got != sha {
                    return Err("Dosya bozuk geldi (doğrulama tutmadı). Yeniden indirmeyi dene.".to_string());
                }
                // Hedef ad bu arada alınmış olabilir.
                let dest = if dest.exists() {
                    free_path(dest.parent().unwrap_or(Path::new(".")), &dest.file_name().unwrap_or_default().to_string_lossy())
                } else {
                    dest
                };
                std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
                Ok(dest)
            });
            if let Ok(p) = &res {
                #[cfg(target_os = "android")]
                if let Some(f) = INDI.get() {
                    f(p);
                }
                me.bildir(Olan::Indi(format!("{id:016x}"), p.clone()));
            }
            let mut st = me.st.lock().unwrap();
            if let Some(f) = st.files.get_mut(&id) {
                match res {
                    Ok(p) => {
                        f.durum = "tamam";
                        f.path = Some(p);
                        f.alinan = f.info.boyut;
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp);
                        f.durum = "hata";
                        f.hata = Some(e);
                    }
                }
            }
        });
    }

    /// Dosya parçası isteklerine yanıt verir (ayrı iş parçacığı: disk okuma alıcıyı bekletmesin).
    fn serve_loop(self: Arc<Self>, rx: mpsc::Receiver<Job>) {
        let mut buf = vec![0u8; 12 + CHUNK];
        let mut blok = vec![0u8; OKUMA * CHUNK];
        while let Ok(job) = rx.recv() {
            let Job::Serve { to, file, ranges } = job;
            let (f, size) = {
                let st = self.st.lock().unwrap();
                match st.offered.get(&file) {
                    Some(d) => (d.clone(), d.boyut()),
                    None => {
                        drop(st);
                        self.net.send(to, KIND_FILE_GONE, &file.to_be_bytes());
                        continue;
                    }
                }
            };
            let n = size.div_ceil(CHUNK as u64);
            buf[..8].copy_from_slice(&file.to_be_bytes());
            for (s, c) in ranges {
                let son = (s as u64 + c as u64).min(n);
                for ilk in (s as u64..son).step_by(OKUMA) {
                    let off = ilk * CHUNK as u64;
                    let len = (size - off).min((son - ilk).min(OKUMA as u64) * CHUNK as u64) as usize;
                    if f.oku(&mut blok[..len], off).is_err() {
                        continue;
                    }
                    for (i, p) in (ilk as u32..).zip(blok[..len].chunks(CHUNK)) {
                        buf[8..12].copy_from_slice(&i.to_be_bytes());
                        buf[12..12 + p.len()].copy_from_slice(p);
                        self.net.send(to, KIND_FILE_DATA, &buf[..12 + p.len()]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, Config, Engine, Security, Session, VirtualIo};
    use std::net::SocketAddr;

    #[cfg(not(windows))]
    #[test]
    fn xdg_indirilenler_satiri() {
        let h = Path::new("/home/ayla");
        let m = "# yorum\nXDG_DESKTOP_DIR=\"$HOME/Masaüstü\"\nXDG_DOWNLOAD_DIR=\"$HOME/İndirilenler\"\n";
        assert_eq!(xdg_satiri(m, h), Some(PathBuf::from("/home/ayla/İndirilenler")));
        assert_eq!(xdg_satiri("XDG_DOWNLOAD_DIR=\"/veri/inen\"", h), Some(PathBuf::from("/veri/inen")));
        assert_eq!(xdg_satiri("XDG_DOWNLOAD_DIR=\"$HOME/\"", h), None);
        assert_eq!(xdg_satiri("XDG_MUSIC_DIR=\"$HOME/Müzik\"", h), None);
    }

    fn kisi(ad: &str, key: [u8; 32], targets: Vec<SocketAddr>, kayip: u8) -> (Engine, u16) {
        let sock = engine::bind_socket(Some(0), false).unwrap();
        let port = sock.local_addr().unwrap().port();
        let cfg = Config {
            denoise: false,
            agc: false,
            loss_pct: kayip,
            virtual_io: Some(VirtualIo {
                input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))),
                output: Arc::new(Mutex::new(Vec::new())),
            }),
            ..Config::default()
        };
        let sess = Session { name: ad.into(), security: Security::RoomKey(key), targets };
        (Engine::start(sock, sess, cfg, Arc::new(|_| {})).unwrap(), port)
    }

    fn bekle(f: impl Fn() -> bool, sn: u64) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(sn) {
            if f() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// İki kişi, %10 paket kaybıyla: mesajlar eksiksiz ve bir kez gelir; 3 MB'lık dosya doğrulanarak iner.
    #[test]
    fn mesaj_ve_dosya_kayipla() {
        let key = [3u8; 32];
        let lo = |p: u16| SocketAddr::from(([127, 0, 0, 1], p));
        let (a, pa) = kisi("Ayşe", key, vec![], 10);
        let (b, _) = kisi("Bora", key, vec![lo(pa)], 10);
        let dir = std::env::temp_dir().join(format!("mokoko-sohbet-{}", rand_u64()));
        let ca = Chat::start(a.net(), dir.join("a"));
        let cb = Chat::start(b.net(), dir.join("b"));
        assert!(bekle(|| !a.net().peers().is_empty() && !b.net().peers().is_empty(), 15));

        let uzun = "çok uzun bir mesaj ".repeat(150); // birden çok parça
        ca.send_text("merhaba Bora").unwrap();
        ca.send_text(&uzun).unwrap();
        cb.send_text("selam Ayşe 👋").unwrap();
        assert!(bekle(|| cb.messages_since(0).len() == 3 && ca.messages_since(0).len() == 3, 10));
        let mb = cb.messages_since(0);
        let metinler: Vec<_> = mb.iter().filter_map(|m| m.metin.clone()).collect();
        assert!(metinler.contains(&"merhaba Bora".to_string()));
        assert!(metinler.contains(&uzun.trim().to_string()));
        assert!(bekle(|| ca.delivery().iter().all(|d| d.1 == "iletildi"), 10), "{:?}", ca.delivery());

        // 3 MB rastgele içerikli dosya
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("deneme verisi.bin");
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        std::fs::write(&src, &data).unwrap();
        let t = Instant::now();
        assert!(ca.send_file(&src, false).is_ok());
        assert!(bekle(|| cb.transfers().iter().any(|t| t.durum == "teklif"), 10));
        let id = u64::from_str_radix(&cb.transfers()[0].id, 16).unwrap();
        cb.download(id).unwrap();
        assert!(bekle(|| cb.transfers()[0].durum == "tamam" || cb.transfers()[0].durum == "hata", 60));
        let tr = &cb.transfers()[0];
        println!("3 MB, %10 kayıpla: {:?} ({:?})", t.elapsed(), tr);
        assert_eq!(tr.durum, "tamam", "{:?}", tr.hata);
        let p = cb.file_path(id).unwrap();
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "deneme verisi.bin");
        assert_eq!(std::fs::read(&p).unwrap(), data);

        // Görsel: kendiliğinden iner
        let png = dir.join("resim.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n sahte").unwrap();
        assert!(ca.send_file(&png, false).is_ok());
        assert!(bekle(|| cb.transfers().iter().filter(|t| t.durum == "tamam").count() == 2, 20));

        // Bilgileri silinerek: karşıya temizlenmişi, genel bir adla gider. Temizlenemeyen gönderilmez.
        let gif = dir.join("IMG_20261227_193045.gif");
        let bas = b"GIF89a\x01\0\x01\0\0\0\0";
        std::fs::write(&gif, [&bas[..], b"\x21\xfe\x05Ankar\0;"].concat()).unwrap();
        assert!(ca.send_file(&gif, true).is_ok());
        assert!(matches!(ca.send_file(&png, true), Err(Engel::Temizlenemez)) && matches!(ca.send_file(&src, true), Err(Engel::Temizlenemez)));
        assert!(bekle(|| cb.transfers().iter().filter(|t| t.durum == "tamam").count() == 3, 20));
        let p = cb.file_path(u64::from_str_radix(&cb.transfers()[2].id, 16).unwrap()).unwrap();
        assert!(p.file_name().unwrap().to_string_lossy().starts_with("image-"), "{p:?}");
        assert_eq!(std::fs::read(&p).unwrap(), [&bas[..], b";"].concat());
        assert!(ca.transfers()[2].silinen.is_some_and(|s| s.diger) && std::fs::read(&gif).unwrap().len() == 23);

        ca.stop();
        cb.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guvenli_ad() {
        assert_eq!(safe_name("..\\..\\windows\\a.exe"), "_.._windows_a.exe");
        assert_eq!(safe_name("con.txt"), "_con.txt");
        assert_eq!(safe_name("  "), "dosya");
        assert_eq!(safe_name("ödev: son.pdf"), "ödev_ son.pdf");
    }
}
