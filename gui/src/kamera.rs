//! Görüntülü arama: kendi kameramız ve görüşmedekilerin kameralarını birlikte gösteren pencere (`kamera`, kamera.html).
//!
//! Pencere açıkken kamerası açık olan herkesin görüntüsü istenir; kapanınca kendi kameramız da kapanır, ses sürer.
//! Kareler (kendi önizlememiz dahil) sayfaya `kamera_kare` ile gider, WebCodecs ile çözülür; Linux'ta `duvar` çözüp çizer.

use crate::yayin::Alici;
use crate::{blocking, parse_id, AppState};
use mokoko::ekip::AramaDurum;
use mokoko::engine::{Engine, PeerState};
use mokoko::video::kamera::{kameralar, Kamera, KameraBilgi, Olcu, EN_COK};
use mokoko::video::transport::{Istek, KAMERA};
use mokoko::video::{Cozebilen, EncodedFrame, StreamInfo, StreamOut, VideoHub};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const ETIKET: &str = "kamera";
/// Telefonun arka kamerasının kimliği
const ARKA: &str = "arka";

/// Pencereye gidecek kareler: herkesinki tek sırada
#[derive(Default)]
pub(crate) struct Kuyruk {
    ic: Mutex<KuyrukIc>,
    geldi: Condvar,
}

#[derive(Default)]
struct KuyrukIc {
    kareler: VecDeque<(u64, EncodedFrame)>,
    bayt: usize,
    /// Görüntüsü anahtar kareden başlayacak kişiler (öteki kareler atılır)
    anahtar: HashSet<u64>,
    /// Pencere kareleri almadı (donmuş), hepsi atıldı
    tasti: bool,
}

const EN_FAZLA: usize = 8 << 20;

impl Kuyruk {
    fn ekle(&self, kim: u64, f: EncodedFrame) {
        let mut q = self.ic.lock().unwrap();
        if f.key {
            q.anahtar.remove(&kim);
        } else if q.anahtar.contains(&kim) {
            return;
        }
        if q.bayt + f.data.len() > EN_FAZLA {
            let atilan: Vec<u64> = q.kareler.drain(..).map(|k| k.0).collect();
            q.anahtar.extend(atilan);
            q.anahtar.insert(kim);
            (q.bayt, q.tasti) = (0, true);
            return;
        }
        q.bayt += f.data.len();
        q.kareler.push_back((kim, f));
        self.geldi.notify_all();
    }

    /// Bekleyen kareler; `true`: birikenler atılmış, anahtar kare istenmeli
    pub(crate) fn al(&self, sure: Duration) -> (VecDeque<(u64, EncodedFrame)>, bool) {
        let mut q = self.ic.lock().unwrap();
        if q.kareler.is_empty() {
            q = self.geldi.wait_timeout(q, sure).unwrap().0;
        }
        q.bayt = 0;
        (std::mem::take(&mut q.kareler), std::mem::take(&mut q.tasti))
    }

    fn anahtar_bekle(&self, kim: u64) {
        let mut q = self.ic.lock().unwrap();
        q.kareler.retain(|k| k.0 != kim);
        q.bayt = q.kareler.iter().map(|k| k.1.data.len()).sum();
        q.anahtar.insert(kim);
    }

    /// Bir kişinin karelerini buraya koyan alıcı (pencere kapanınca bir şey yapmaz)
    fn giris(self: &Arc<Self>, kim: u64) -> Box<dyn FnMut(EncodedFrame) + Send> {
        self.ic.lock().unwrap().anahtar.insert(kim);
        let k = Arc::downgrade(self);
        Box::new(move |f| {
            if let Some(k) = k.upgrade() {
                k.ekle(kim, f);
            }
        })
    }
}

/// Yetişilemeyen bir ölçü yeniden denenmeden önce beklenen süre; boşuna her denemede iki katına çıkar.
const DENE_ILK: Duration = Duration::from_secs(30);
const DENE_EN_COK: Duration = Duration::from_secs(600);

/// Bu cihazın bir kişinin görüntüsünde yetişebildiği en büyük ölçü. Anlık bir takılma (ör. görüşme açılırken) kaliteyi
/// sonuna dek düşürmesin diye bir üst ölçü yeniden denenir.
struct Yetisme {
    sinir: Olcu,
    /// Sınırın son değiştiği an
    an: Instant,
    /// Son değişiklik inişti (değilse bir üst ölçü deneniyor)
    indi: bool,
    bekle: Duration,
}

impl Yetisme {
    /// `simdiki` görüntüye yetişilemiyor: önce kare hızı, sonra boyu iner.
    fn indir(once: Option<&Yetisme>, simdiki: Olcu, simdi: Instant) -> Option<Yetisme> {
        let bekle = match once {
            // İstek karşıya ulaşıp görüntü küçülene dek yeniden inilmez
            Some(y) if y.indi && simdi - y.an < Duration::from_secs(6) => return None,
            Some(y) if y.indi => y.bekle,
            Some(y) if simdi - y.an < Duration::from_secs(180) => (y.bekle * 2).min(DENE_EN_COK),
            _ => DENE_ILK,
        };
        let sinir = match simdiki {
            Olcu { kisa, fps } if fps > 30 => Olcu { kisa, fps: 30 },
            Olcu { kisa, fps } => Olcu { kisa: if kisa > 720 { 720 } else if kisa > 480 { 480 } else { 360 }, fps },
        };
        Some(Yetisme { sinir, an: simdi, indi: true, bekle })
    }

    /// Süresi dolduysa bir üst ölçüye çıkar; sınır değiştiyse `true`.
    fn yukselt(&mut self, simdi: Instant) -> bool {
        // Denenen ölçü bu kadar süre sorunsuz gittiyse sıradakine geçilir
        let sure = if self.indi { self.bekle } else { Duration::from_secs(15) };
        if self.sinir == Olcu::EN_BUYUK || simdi - self.an < sure {
            return false;
        }
        self.sinir = match self.sinir.kisa {
            ..480 => Olcu { kisa: 480, fps: 30 },
            480..720 => Olcu { kisa: 720, fps: 30 },
            720..1080 => Olcu { kisa: 1080, fps: 30 },
            _ => Olcu::EN_BUYUK,
        };
        (self.an, self.indi) = (simdi, false);
        true
    }
}

/// Açık görüntülü görüşme penceresi
struct Pencere {
    kuyruk: Arc<Kuyruk>,
    izlenen: HashMap<u64, Alici>,
    /// Kutuların gerektirdiği görüntüler
    istenen: HashMap<u64, Olcu>,
    yetisme: HashMap<u64, Yetisme>,
    gizli: bool,
    #[cfg(target_os = "linux")]
    duvar: Arc<crate::duvar::Duvar>,
}

impl Pencere {
    /// Bu kişiden istenecek görüntü
    fn istek(&self, kim: u64) -> Istek {
        let olcu = self.istenen.get(&kim).copied().unwrap_or(Olcu::EN_BUYUK);
        let sinir = self.yetisme.get(&kim).map_or(Olcu::EN_BUYUK, |y| y.sinir);
        Istek { olcu: olcu.ortak(sinir), yetmiyor: sinir != Olcu::EN_BUYUK }
    }

    fn iste(&self, kim: u64) {
        if let Some(a) = self.izlenen.get(&kim) {
            a.iste(self.istek(kim));
        }
    }

    /// `simdiki` görüntüye yetişilemiyor.
    fn yetmiyor(&mut self, kim: u64, simdiki: Olcu) {
        if let Some(y) = Yetisme::indir(self.yetisme.get(&kim), simdiki, Instant::now()) {
            self.yetisme.insert(kim, y);
            self.iste(kim);
        }
    }

    /// Küçültülen görüntülerden süresi dolanların bir büyüğü istenir.
    fn toparla(&mut self) {
        let simdi = Instant::now();
        let cikan: Vec<u64> = self.yetisme.iter_mut().filter_map(|(kim, y)| y.yukselt(simdi).then_some(*kim)).collect();
        cikan.into_iter().for_each(|kim| self.iste(kim));
    }

    /// Bu kişinin görüntüsü izleniyor. Görüntüyü arka uç çiziyorsa ve geldiyse boyutu döner.
    #[cfg(target_os = "linux")]
    fn yerel(&self, kim: u64, i: &StreamInfo) -> Option<(u16, u16)> {
        self.duvar.izle(kim, (i.width as u32, i.height as u32)).then_some((i.width, i.height))
    }
    #[cfg(not(target_os = "linux"))]
    fn yerel(&self, _kim: u64, _i: &StreamInfo) -> Option<(u16, u16)> {
        None
    }
}

struct Benim {
    out: Arc<StreamOut>,
    kamera: Kamera,
    /// Seçilen kameranın kimliği
    id: Option<String>,
}

impl Benim {
    fn kapat(self, hub: Option<&VideoHub>) {
        self.kamera.kapat();
        match hub {
            Some(h) => h.birak(&self.out),
            None => self.out.stop(),
        }
    }
}

#[derive(Default)]
pub struct KameraDurumu {
    hub: Option<Arc<VideoHub>>,
    ghost: bool,
    benim: Option<Benim>,
    /// Açılmakta olan kameranın isteği (`istek`): o arada vazgeçildiyse numara tutmaz, açılan kamera kapatılır.
    aciliyor: Option<u32>,
    /// Her aç/kapat isteğinde artar
    istek: u32,
    /// Kamera açılamadı ya da kendiliğinden kapandı: nedeni
    hata: Option<String>,
    /// Bu görüşmede son açılan kamera
    secilen: Option<String>,
    /// Telefon: görüşme ekranından ayrılınca kapanan kamera dönünce yeniden açılacak
    ara: bool,
    /// Pencere kapandığında kameram açıktı ya da dönünce açılacaktı
    acikti: bool,
    /// Açık kameranın kendiliğinden kapandığı ya da kameranın açılamadığı an
    kesildi: Option<Instant>,
    pencere: Option<Pencere>,
}

/// Görüşme başlarken
pub fn baslat(durum: &Mutex<KameraDurumu>, eng: &Engine, ghost: bool) {
    bitir(durum);
    let mut k = durum.lock().unwrap();
    (k.hub, k.ghost) = (Some(VideoHub::kameralar(eng.net())), ghost);
}

/// Görüşme biterken
pub fn bitir(durum: &Mutex<KameraDurumu>) {
    let (hub, benim, pencere) = {
        let mut k = durum.lock().unwrap();
        k.istek += 1;
        (k.hata, k.secilen, k.ara, k.acikti) = (None, None, false, false);
        (k.hub.take(), k.benim.take(), k.pencere.take())
    };
    if let Some(b) = benim {
        b.kapat(hub.as_deref());
    }
    for (_, a) in pencere.into_iter().flat_map(|p| p.izlenen) {
        a.birak();
    }
    if let Some(h) = hub {
        h.stop();
    }
}

impl KameraDurumu {
    fn aciliyor(&self) -> bool {
        self.aciliyor == Some(self.istek)
    }

    /// Kendiliğinden kapanan kameramızı kaldırır; penceresi açıksa yeni açılan kameraları istemeye, kapananları
    /// bırakmaya başlar.
    fn uydur(&mut self) {
        let Some(hub) = &self.hub else { return };
        let hata = self.benim.as_ref().and_then(|b| b.kamera.hata.lock().unwrap().clone());
        if let (Some(_), Some(b)) = (&hata, self.benim.take_if(|_| hata.is_some())) {
            b.kapat(Some(hub));
            (self.hata, self.kesildi) = (hata, Some(Instant::now()));
        }
        let Some(p) = &mut self.pencere else { return };
        let ben = hub.net().my_id();
        let acik: HashMap<u64, StreamInfo> = hub.streams().into_iter().collect();
        let surer = |kim: &u64, a: &Alici| match a {
            Alici::Ag(_) => acik.contains_key(kim),
            Alici::Ben(o) => self.benim.as_ref().is_some_and(|b| Arc::ptr_eq(&b.out, o)), // kamera değiştiyse yenisine geçilir
        };
        let biten: Vec<u64> = p.izlenen.iter().filter(|(kim, a)| !surer(kim, a)).map(|(kim, _)| *kim).collect();
        #[cfg(target_os = "linux")]
        biten.iter().for_each(|k| p.duvar.sil(*k));
        for a in biten.iter().filter_map(|k| p.izlenen.remove(k)) {
            std::thread::spawn(move || a.birak()); // ağ iş parçacığını bekler
        }
        let mut yeni: Vec<(u64, Alici)> = Vec::new();
        for (kim, i) in acik {
            p.yerel(kim, &i);
            if !p.izlenen.contains_key(&kim) {
                yeni.push((kim, Alici::Ag(hub.watch(kim, Cozebilen::default(), p.kuyruk.giris(kim)))));
            }
        }
        if let Some(b) = &self.benim {
            p.yerel(ben, &b.out.info());
            if !p.izlenen.contains_key(&ben) {
                b.out.onizle(Some(p.kuyruk.giris(ben)));
                yeni.push((ben, Alici::Ben(b.out.clone())));
            }
        }
        for (kim, a) in yeni {
            a.gizli(p.gizli);
            a.iste(p.istek(kim));
            p.izlenen.insert(kim, a);
        }
    }
}

/// Ana sayfaya: kameram, pencerem ve kamerası açık olanlar
#[derive(Serialize, Default, Hash)]
pub struct Ozet {
    acik: bool,
    pencere: bool,
    kisiler: Vec<String>,
}

pub fn ozet(st: &AppState) -> Ozet {
    let mut k = st.kamera.lock().unwrap();
    k.uydur();
    let mut kisiler: Vec<String> = k.hub.iter().flat_map(|h| h.streams()).filter(|(_, i)| i.width > 0).map(|(kim, _)| format!("{kim:016x}")).collect();
    kisiler.sort();
    Ozet { acik: k.benim.is_some() || k.aciliyor(), pencere: k.pencere.is_some(), kisiler }
}

// ───────────────────────────── Kendi kameramız ─────────────────────────────

#[tauri::command]
pub async fn kamera_listesi() -> Result<Vec<KameraBilgi>, String> {
    blocking(|| Ok(kameralar())).await
}

/// Kameramızı açar (`kamera` verilmezse son seçileni ya da ilkini; açıksa ona geçer) ya da kapatır.
#[tauri::command]
pub async fn kamera_ac(app: AppHandle, acik: bool, kamera: Option<String>) -> Result<(), String> {
    blocking(move || {
        if acik {
            return ac(&app, kamera);
        }
        kapat(&app);
        Ok(())
    })
    .await
}

fn ac(app: &AppHandle, kamera: Option<String>) -> Result<(), String> {
    ac_dene(app, kamera, false)
}

/// `yine`: olmazsa yeniden denenecek, hata pencerede gösterilmez
fn ac_dene(app: &AppHandle, kamera: Option<String>, yine: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (hub, ghost, eski, istek, id) = {
        let mut k = st.kamera.lock().unwrap();
        if k.aciliyor() {
            return Ok(());
        }
        let hub = k.hub.clone().ok_or("Görüşme yok")?;
        // Telefonda her görüşme ön kamerayla başlar, bilgisayarda en son seçilenle.
        let kayitli = || crate::veri::ayar("kamera").filter(|_| cfg!(desktop))?.as_str().map(String::from);
        let id = kamera.or_else(|| k.secilen.clone()).or_else(kayitli);
        k.secilen = id.clone();
        // Android arkadaki uygulamaya kamera vermez: ekrana dönünce açılır
        #[cfg(target_os = "android")]
        if !crate::android::kamera_gorunur() {
            k.ara = true;
            return Ok(());
        }
        k.istek += 1;
        (k.aciliyor, k.hata, k.ara, k.kesildi) = (Some(k.istek), None, false, None);
        (hub, k.ghost, k.benim.take(), k.istek, id)
    };
    if let Some(b) = eski {
        b.kapat(Some(&hub));
    }
    let info = StreamInfo { id: crate::yayin::yeni_kimlik(), width: 0, height: 0, fps: 30, kbps: EN_COK, audio: false, ended: false };
    let out = Arc::new(StreamOut::kanalda(&KAMERA, hub.net(), info));
    // Ayarlardaki "Görüntülü arama kalitesi"
    let ust = crate::veri::ayar("kamera_kalite").and_then(|v| Olcu::oku(v.as_str()?)).unwrap_or(Olcu::EN_BUYUK);
    let r = Kamera::ac(out.clone(), id.clone(), ust, ghost);
    let mut k = st.kamera.lock().unwrap();
    k.aciliyor.take_if(|i| *i == istek);
    let vazgecildi = k.istek != istek;
    match r {
        Ok(kamera) if vazgecildi => {
            drop(k);
            Benim { out, kamera, id }.kapat(None);
            Ok(())
        }
        Ok(kamera) => {
            hub.set_out(Some(out.clone()));
            k.benim = Some(Benim { out, kamera, id });
            k.uydur();
            Ok(())
        }
        Err(e) => {
            out.stop();
            if !vazgecildi {
                k.kesildi = Some(Instant::now());
                k.hata = (!yine).then(|| e.clone());
            }
            Err(e)
        }
    }
}

fn kapat(app: &AppHandle) {
    ara_ver(app, false)
}

/// Kameramızı kapatır; `ara`: ekrana dönünce yeniden açılacak
fn ara_ver(app: &AppHandle, ara: bool) {
    let st = app.state::<AppState>();
    let (b, hub) = {
        let mut k = st.kamera.lock().unwrap();
        k.istek += 1;
        (k.hata, k.ara) = (None, ara);
        (k.benim.take(), k.hub.clone())
    };
    if let Some(b) = b {
        b.kapat(hub.as_deref());
    }
}

// ───────────────────────────── Pencere ─────────────────────────────

/// Görüntülü görüşme penceresini açar, açıksa öne getirir. `ac`: kamera da açılsın (düğmeye basıldı ya da görüntülü
/// arama yapıldı).
#[tauri::command]
pub async fn kamera_pencere(app: AppHandle, ac: bool) -> Result<(), String> {
    blocking(move || pencere_ac(&app, ac)).await
}

fn pencere_ac(app: &AppHandle, ac: bool) -> Result<(), String> {
    // Düğmeye üst üste basılırsa ikinci istek, birincinin açtığı pencereyi bulur
    static SIRA: Mutex<()> = Mutex::new(());
    let _sira = SIRA.lock().unwrap();
    #[cfg(target_os = "android")]
    crate::android::eskisi_gitsin(app, ETIKET);
    let ghost = {
        let st = app.state::<AppState>();
        let k = st.kamera.lock().unwrap();
        k.hub.as_ref().ok_or("Görüşme yok")?;
        k.ghost
    };
    if let Some(w) = app.get_webview_window(ETIKET) {
        #[cfg(desktop)]
        let _ = w.unminimize();
        let _ = w.set_focus();
        if ac {
            let _ = w.emit_to(ETIKET, "kamera-ac", ());
        }
        return Ok(());
    }
    let pencere = WebviewWindowBuilder::new(app, ETIKET, WebviewUrl::App("kamera.html".into()))
        .initialization_script(format!("window.GOS_DIL='{}';window.GOS_KAMERA={{ac:{ac},ghost:{ghost},yerel:{}}};", crate::dil_kodu(), cfg!(target_os = "linux")));
    #[cfg(target_os = "android")]
    let pencere = pencere.activity_name("KameraActivity");
    #[cfg(desktop)]
    let pencere = pencere
        .title(format!("{} · Ghost of 50cr4735", crate::metin(["Görüntülü görüşme", "Video call", "Videoanruf", "Видеозвонок", "视频通话"])))
        .inner_size(960.0, 640.0)
        .min_inner_size(340.0, 300.0)
        .background_color(tauri::window::Color(8, 12, 20, 255))
        .theme(Some(tauri::Theme::Dark));
    // Ekran paylaşımını izleme pencereleriyle aynı WebView2 ortamı: ekran kartı açık
    #[cfg(windows)]
    let pencere = pencere
        .data_directory(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("izleyici"))
        .additional_browser_args(crate::yayin::TARAYICI);
    pencere.build().map_err(|e| e.to_string())?;
    #[cfg(target_os = "android")]
    crate::android::kulaktan_al();
    Ok(())
}

/// Telefon: görüşme ekranı göründü ya da ondan ayrılındı. Android kamerayı arkadaki uygulamaya vermez: kameramız kapanır
/// (karşı taraf kapalı görür), dönünce yeniden açılır.
#[cfg(target_os = "android")]
pub fn gorunur(app: &AppHandle, gorunur: bool) {
    let st = app.state::<AppState>();
    let (acik, ara) = {
        let mut k = st.kamera.lock().unwrap();
        k.uydur();
        // Ekrandan ayrılırken Android kamerayı bizden önce kesebilir, açılmakta olanı reddedebilir
        let kesildi = k.kesildi.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        (k.benim.is_some() || k.aciliyor() || kesildi, k.ara)
    };
    if !gorunur && acik {
        ara_ver(app, true);
    } else if gorunur && ara {
        // Ekran yeni göründüğünde kamerayı bir an daha vermeyebilir
        for deneme in 0..4 {
            if ac_dene(app, None, deneme < 3).is_ok() {
                return;
            }
            let istek = st.kamera.lock().unwrap().istek;
            std::thread::sleep(Duration::from_millis(400));
            if istek != st.kamera.lock().unwrap().istek || !crate::android::kamera_gorunur() {
                return;
            }
        }
    }
}

/// Telefon: uygulamaya simgesinden ya da görüşme bildiriminden dönülürken Android görüşme ekranını kapattı. Yeniden
/// açılır, kameramız açıksa o da.
#[cfg(target_os = "android")]
pub fn don(app: &AppHandle) {
    crate::android::eskisi_gitsin(app, ETIKET);
    let st = app.state::<AppState>();
    let mut acikti = false;
    for _ in 0..20 {
        let k = st.kamera.lock().unwrap();
        acikti = k.acikti;
        if k.pencere.is_none() {
            break; // `birak` işini bitirdi
        }
        drop(k);
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = pencere_ac(app, acikti); // görüşme bu arada bitmiş olabilir
}

/// Penceredeki "kapat" (telefonda geri)
#[tauri::command]
pub async fn kamera_kapat(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        pencere_kapat(&app);
        Ok(())
    })
    .await
}

pub fn pencere_kapat(app: &AppHandle) {
    #[cfg(target_os = "android")]
    let _ = crate::android::cagir("kamera_ekrani_kapat", serde_json::json!({}));
    if let Some(w) = app.get_webview_window(ETIKET) {
        let _ = w.destroy();
    }
}

/// Sayfa hazır: görüntüler istenmeye başlar.
#[tauri::command]
pub async fn kamera_basla(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    blocking(move || {
        let kuyruk = Arc::new(Kuyruk::default());
        // Ana iş parçacığını bekler: kilitten önce
        #[cfg(target_os = "linux")]
        let duvar = crate::duvar::Duvar::kur(&window)?;
        #[cfg(not(target_os = "linux"))]
        let _ = window;
        let st = app.state::<AppState>();
        let mut k = st.kamera.lock().unwrap();
        k.hub.as_ref().ok_or("Görüşme yok")?;
        for (_, a) in k.pencere.take().into_iter().flat_map(|p| p.izlenen) {
            std::thread::spawn(move || a.birak());
        }
        #[cfg(target_os = "linux")]
        crate::duvar::baslat(duvar.clone(), Arc::downgrade(&kuyruk), app.clone());
        k.pencere = Some(Pencere {
            kuyruk,
            izlenen: HashMap::new(),
            istenen: HashMap::new(),
            yetisme: HashMap::new(),
            gizli: false,
            #[cfg(target_os = "linux")]
            duvar,
        });
        k.uydur();
        Ok(())
    })
    .await
}

/// Linux: sayfadaki kutuların ve görüntülerin üstüne gelen bölümlerin yeri değişti.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn kamera_yerler(app: AppHandle, yerler: Vec<crate::duvar::Yer>, ustler: Vec<[f64; 5]>) {
    if let Some(p) = &app.state::<AppState>().kamera.lock().unwrap().pencere {
        p.duvar.yerlestir(yerler, ustler);
    }
}

/// Pencere kapandı: kameramız da kapanır.
pub fn birak(app: &AppHandle) {
    // Kamera hemen bırakılır: pencere bu arada yeniden açılırsa onunkine dokunulmaz
    let (p, b, hub) = {
        let st = app.state::<AppState>();
        let mut k = st.kamera.lock().unwrap();
        k.acikti = k.ara || k.aciliyor() || k.benim.is_some();
        k.istek += 1;
        (k.hata, k.ara) = (None, false);
        (k.pencere.take(), k.benim.take(), k.hub.clone())
    };
    std::thread::spawn(move || {
        if let Some(b) = b {
            b.kapat(hub.as_deref());
        }
        for (_, a) in p.into_iter().flat_map(|p| p.izlenen) {
            a.birak();
        }
    });
}

#[derive(Serialize)]
pub struct Kisi {
    id: String,
    ad: String,
    /// Görselinin özeti (`kisi_gorsel` ile alınır)
    gorsel: Option<String>,
    seviye: f32,
    /// Görüşmeye bağlı (değilse bağlanıyor ya da koptu)
    bagli: bool,
    /// Kamerası açık
    kamera: bool,
    /// Aramızda doğrudan bağlantı var (yoksa görüntü gelmez)
    dogrudan: bool,
    /// Görüntüsünü arka uç çiziyor (Linux): boyutu
    yerel: Option<(u16, u16)>,
}

#[derive(Serialize, Default)]
pub struct Durum {
    /// Görüşme sürüyor
    aktif: bool,
    kisiler: Vec<Kisi>,
    ben: String,
    kamera: bool,
    /// Kendi görüntümüz (bkz. `Kisi::yerel`)
    yerel: Option<(u16, u16)>,
    /// Görüntüleri çözecek çözücü yok (Linux)
    cozulemez: bool,
    aciliyor: bool,
    /// Açık kameramızın kimliği (bilinmiyorsa ilki açıktır)
    secili: Option<String>,
    /// Kendi görüntümüz ayna gibi gösterilir (telefonun arka kamerası değilse)
    ayna: bool,
    /// Doğrudan aramada karşı taraf henüz açmadı
    araniyor: bool,
    hata: Option<String>,
    sessiz: bool,
    seviye: f32,
    sure_ms: u64,
    imza: u32,
}

fn durum(app: &AppHandle) -> Durum {
    let st = app.state::<AppState>();
    let araniyor = matches!(crate::ekip::hat_arama(app), Some(AramaDurum::Araniyor | AramaDurum::Caliyor));
    let (eng, mut gorseller) = {
        let g = st.inner.lock().unwrap();
        (g.engine.clone(), g.portre.as_ref().map(|p| p.hazir()).unwrap_or_default())
    };
    let mut k = st.kamera.lock().unwrap();
    k.uydur();
    if let Some(p) = &mut k.pencere {
        p.toparla();
    }
    let (Some(eng), Some(hub)) = (eng, &k.hub) else { return Durum::default() };
    let s = eng.stats();
    let acik: HashMap<u64, StreamInfo> = hub.streams().into_iter().filter(|(_, i)| i.width > 0).collect();
    let yerel = |kim: u64, i: Option<StreamInfo>| k.pencere.as_ref().zip(i).and_then(|(p, i)| p.yerel(kim, &i));
    let kisiler = s
        .peers
        .iter()
        .map(|p| Kisi {
            id: format!("{:016x}", p.id),
            ad: p.name.clone(),
            gorsel: gorseller.remove(&p.id),
            seviye: p.level,
            bagli: matches!(p.state, PeerState::Direct | PeerState::Relayed),
            kamera: acik.contains_key(&p.id),
            dogrudan: matches!(p.state, PeerState::Direct),
            yerel: yerel(p.id, acik.get(&p.id).cloned()),
        })
        .collect();
    let mut d = Durum {
        aktif: true,
        kisiler,
        ben: format!("{:016x}", hub.net().my_id()),
        kamera: k.benim.is_some(),
        yerel: yerel(hub.net().my_id(), k.benim.as_ref().map(|b| b.out.info())),
        #[cfg(target_os = "linux")]
        cozulemez: k.pencere.as_ref().is_some_and(|p| p.duvar.cozulemez.load(std::sync::atomic::Ordering::Relaxed)),
        #[cfg(not(target_os = "linux"))]
        cozulemez: false,
        aciliyor: k.aciliyor(),
        secili: k.benim.as_ref().and_then(|b| b.id.clone()),
        ayna: k.benim.as_ref().is_none_or(|b| b.id.as_deref() != Some(ARKA)),
        araniyor,
        hata: k.hata.clone(),
        sessiz: s.muted,
        seviye: s.mic_now,
        sure_ms: s.connected_ms,
        imza: 0,
    };
    d.imza = crate::ozet(|h| {
        use std::hash::Hash;
        (d.kamera, d.yerel, d.cozulemez, d.aciliyor, &d.secili, d.araniyor, &d.hata, d.sessiz, crate::basamak(d.seviye)).hash(h);
        for k in &d.kisiler {
            (&k.id, &k.ad, &k.gorsel, k.bagli, k.kamera, k.dogrudan, k.yerel, crate::basamak(k.seviye)).hash(h);
        }
    });
    d
}

/// Pencerede görünenler. `imza` verilirse bir şey değişene kadar (en çok bir saniye) bekler.
#[tauri::command]
pub async fn kamera_durum(app: AppHandle, imza: Option<u32>) -> Result<Durum, String> {
    blocking(move || {
        let bas = Instant::now();
        loop {
            let d = durum(&app);
            if !d.aktif || imza != Some(d.imza) || bas.elapsed() > Duration::from_secs(1) {
                return Ok(d);
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    })
    .await
}

/// Bekleyen kareler (yoksa 250 ms'ye kadar bekler). Her kare: [kişi u64][uzunluk u32][anahtar u8][zaman ms u32][veri]
#[tauri::command]
pub async fn kamera_kare(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let kuyruk = st.kamera.lock().unwrap().pencere.as_ref().map(|p| p.kuyruk.clone()).ok_or("Pencere kapalı")?;
        let (kareler, tasti) = kuyruk.al(Duration::from_millis(250));
        if tasti {
            anahtar_iste(&app, None);
        }
        let mut v = Vec::with_capacity(kareler.iter().map(|k| 17 + k.1.data.len()).sum());
        for (kim, f) in kareler {
            v.extend_from_slice(&kim.to_be_bytes());
            v.extend_from_slice(&(f.data.len() as u32).to_be_bytes());
            v.push(f.key as u8);
            v.extend_from_slice(&f.ts_ms.to_be_bytes());
            v.extend_from_slice(&f.data);
        }
        Ok(tauri::ipc::Response::new(v))
    })
    .await
}

/// Bir kişinin görüntüsü çözülemedi ya da geride kalındı: anahtar kareden yeniden başlar.
#[tauri::command]
pub async fn kamera_anahtar(app: AppHandle, id: String) -> Result<(), String> {
    anahtar_iste(&app, Some(parse_id(&id)?));
    Ok(())
}

/// Anahtar kare ister: `kim`in karelerini kuyruk o gelene dek atar (`None`: herkesten; kuyruk zaten atıyor).
pub(crate) fn anahtar_iste(app: &AppHandle, kim: Option<u64>) {
    let st = app.state::<AppState>();
    let k = st.kamera.lock().unwrap();
    let Some(p) = &k.pencere else { return };
    kim.iter().for_each(|k| p.kuyruk.anahtar_bekle(*k));
    p.izlenen.iter().filter(|i| kim.is_none_or(|k| k == *i.0)).for_each(|i| i.1.anahtar());
}

/// Bir kişinin kutusunun boyu değişti: `kisa` noktadan ve `fps` kareden büyüğü gerekmez.
#[tauri::command]
pub async fn kamera_iste(app: AppHandle, id: String, kisa: u32, fps: u32) -> Result<(), String> {
    let kim = parse_id(&id)?;
    if let Some(p) = &mut app.state::<AppState>().kamera.lock().unwrap().pencere {
        p.istenen.insert(kim, Olcu { kisa, fps });
        p.iste(kim);
    }
    Ok(())
}

/// Bir kişinin görüntüsüne bu cihaz yetişemiyor: daha küçüğü istenir.
#[tauri::command]
pub async fn kamera_yetmiyor(app: AppHandle, id: String) -> Result<(), String> {
    yetmiyor(&app, parse_id(&id)?);
    Ok(())
}

pub(crate) fn yetmiyor(app: &AppHandle, kim: u64) {
    let st = app.state::<AppState>();
    let mut k = st.kamera.lock().unwrap();
    let k = &mut *k;
    let (Some(p), Some(hub)) = (&mut k.pencere, &k.hub) else { return };
    let info = if kim == hub.net().my_id() { k.benim.as_ref().map(|b| b.out.info()) } else { hub.stream_of(kim) };
    if let Some(i) = info.filter(|i| i.width > 0) {
        p.yetmiyor(kim, Olcu { kisa: i.width.min(i.height) as u32, fps: i.fps as u32 });
    }
}

/// Pencere görünmez oldu ya da yeniden göründü: gizliyken kimsenin görüntüsü istenmez.
#[tauri::command]
pub async fn kamera_gizli(app: AppHandle, gizli: bool) -> Result<(), String> {
    let st = app.state::<AppState>();
    if let Some(p) = &mut st.kamera.lock().unwrap().pencere {
        p.gizli = gizli;
        p.izlenen.values().for_each(|a| a.gizli(gizli));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kuyruk() {
        let kare = |key, n| EncodedFrame { data: vec![0; n], key, ts_ms: 0 };
        let q = Arc::new(Kuyruk::default());
        let (mut a, mut b) = (q.giris(1), q.giris(2));
        let al = |q: &Kuyruk| {
            let (k, tasti) = q.al(Duration::ZERO);
            (k.iter().map(|k| (k.0, k.1.key)).collect::<Vec<_>>(), tasti)
        };
        // Herkesin görüntüsü kendi anahtar karesinden başlar
        a(kare(false, 10));
        a(kare(true, 10));
        b(kare(false, 10));
        a(kare(false, 10));
        assert_eq!(al(&q), (vec![(1, true), (1, false)], false));
        b(kare(true, 10));
        a(kare(false, 10));
        q.anahtar_bekle(1);
        a(kare(false, 10));
        assert_eq!(al(&q), (vec![(2, true)], false));
        // Pencere donmuşsa birikmez; sonra iki görüntü de anahtar kareden sürer
        a(kare(true, 10));
        b(kare(false, EN_FAZLA));
        a(kare(false, 10));
        assert_eq!(al(&q), (vec![], true));
        b(kare(true, 10));
        assert_eq!(al(&q), (vec![(2, true)], false));
    }

    #[test]
    fn yetisme() {
        let bas = Instant::now();
        let sn = |s: u64| bas + Duration::from_secs(s);
        let olcu = |kisa, fps| Olcu { kisa, fps };
        // Görüşme açılırken takıldı: iner, sonra adım adım geri çıkar
        let mut y = Yetisme::indir(None, olcu(480, 30), sn(0)).unwrap();
        assert_eq!(y.sinir, olcu(360, 30));
        assert!(Yetisme::indir(Some(&y), olcu(480, 30), sn(3)).is_none());
        assert!(!y.yukselt(sn(29)));
        for (t, o) in [(30, olcu(480, 30)), (45, olcu(720, 30)), (60, olcu(1080, 30)), (75, Olcu::EN_BUYUK)] {
            assert!(!y.yukselt(sn(t - 1)) && y.yukselt(sn(t)));
            assert_eq!(y.sinir, o);
        }
        assert!(!y.yukselt(sn(5000)));
        // 60 kareye hiç yetişemeyen cihazda denemeler seyrekleşir
        let (mut t, mut aralar) = (200, vec![]);
        for _ in 0..7 {
            y = Yetisme::indir(Some(&y), olcu(1080, 60), sn(t)).unwrap();
            assert_eq!(y.sinir, olcu(1080, 30));
            let once = t;
            while !y.yukselt(sn(t)) {
                t += 1;
            }
            assert_eq!(y.sinir, Olcu::EN_BUYUK);
            aralar.push(t - once);
            t += 4;
        }
        assert_eq!(aralar, [60, 120, 240, 480, 600, 600, 600]);
        // Üst üste inişler denemeyi geciktirmez; uzun süre sorunsuz gittikten sonraki takılma yeni sayılır
        y = Yetisme::indir(Some(&y), olcu(1080, 60), sn(t + 1000)).unwrap();
        assert_eq!(y.bekle, DENE_ILK);
        y = Yetisme::indir(Some(&y), olcu(1080, 30), sn(t + 1007)).unwrap();
        assert_eq!((y.sinir, y.bekle), (olcu(720, 30), DENE_ILK));
    }
}
