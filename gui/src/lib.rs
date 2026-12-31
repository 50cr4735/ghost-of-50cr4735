//! Ghost of 50cr4735 — grafik arayüz (Tauri 2).
//!
//! Arayüz düz HTML/CSS/JS'tir (gui/ui). Ses motoru `mokoko` kütüphanesindedir;
//! buradaki komutlar yalnızca motoru başlatır/durdurur ve durumunu aktarır.

use serde::{Deserialize, Serialize};
use mokoko::engine::{self, Config, Engine, Event, EventSink, Keepalive, PeerState, Security, Session, MAX_PEOPLE};
use mokoko::room::{JoinParams, Room};
use mokoko::chat::{self, Aktarim, Chat, Mesaj};
use mokoko::cue::Cue;
use mokoko::hat;
use mokoko::portre::{self, Portre};
use mokoko::saat::An;
use mokoko::voice::{Preset, VoiceSettings};
use mokoko::yonet::{self, Yonet};
use mokoko::{audio, stun};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
#[cfg(desktop)]
use tauri::Emitter;
use tauri::{AppHandle, Manager, State};

mod aises;
#[cfg(target_os = "android")]
mod android;
#[cfg_attr(target_os = "android", path = "anlik_android.rs")]
mod anlik;
mod anlik_ayar;
#[cfg(target_os = "linux")]
mod cizim;
#[cfg(target_os = "linux")]
mod duvar;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[cfg_attr(target_os = "android", path = "sahne_android.rs")]
mod sahne;
#[cfg_attr(target_os = "android", path = "destek_android.rs")]
mod destek;
mod ekip;
mod gecmis;
mod guncelle;
#[cfg(windows)]
mod halka;
mod imza;
#[cfg(windows)]
mod kurulum;
mod kamera;
mod muzik;
mod otobaslat;
mod secici;
mod sesler;
mod sponsor;
mod sponsor_liste;
#[cfg(windows)]
mod uyku;
mod veri;
mod yayin;
mod yazisma;

/// Arayüzün seçili dili (0 Türkçe, 1 English, 2 Deutsch, 3 Русский, 4 中文): pencere ve dosya seçme başlıkları için.
pub(crate) static DIL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Seçili dildeki metni verir: `metin(["Türkçe", "English", "Deutsch", "Русский", "中文"])`.
pub(crate) fn metin(m: [&'static str; 5]) -> &'static str {
    m[(DIL.load(std::sync::atomic::Ordering::Relaxed) as usize).min(4)]
}

pub(crate) fn dil_kodu() -> &'static str {
    metin(["tr", "en", "de", "ru", "zh"])
}

pub(crate) fn dil_sec(dil: &str) {
    let n = match dil {
        "en" => 1,
        "de" => 2,
        "ru" => 3,
        "zh" => 4,
        _ => 0,
    };
    DIL.store(n, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
fn dil_ayarla(app: AppHandle, dil: String) {
    dil_sec(&dil);
    #[cfg(desktop)]
    if let Some(t) = app.try_state::<Tepsi>() {
        let _ = t.goster.set_text(metin(T_GOSTER));
        let _ = t.cikis.set_text(metin(T_CIKIS));
    }
    #[cfg(target_os = "android")]
    {
        let _ = app;
        std::thread::spawn(android::metinler);
    }
}

/// Bağlantı kodu gösterilmiş, kullanıcının arkadaşının kodunu girmesi beklenen durum.
struct Prepared {
    socket: UdpSocket,
    info: HazirBilgi,
    public: Option<std::net::SocketAddr>,
    keepalive_server: Option<std::net::SocketAddr>,
    _keepalive: Option<Keepalive>,
}

#[derive(Default)]
struct Inner {
    prepared: Option<Prepared>,
    engine: Option<Arc<Engine>>,
    /// Odadaysak oda (motoru `engine`'de de durur)
    room: Option<Arc<Room>>,
    /// Kurulan oda ("Oda Kur", Ghost'ta her oda): kuran kişinin yetkileri
    yonet: Option<Arc<Yonet>>,
    /// Görüşmenin yazışması
    chat: Option<Arc<Chat>>,
    /// Görüşmedekilerin görselleri (kendi görselimizi de bu gönderir)
    portre: Option<Arc<Portre>>,
    /// "Sesimi dene": kendi sesini (efektiyle) geri dinleme motoru
    deneme: Option<Arc<Engine>>,
    /// Görüşme dışında sesli mesaj kaydeden motor
    kayit: Option<Arc<Engine>>,
    /// Görüşme bir ekibinse ekibin kimliği
    ekip: Option<String>,
    /// Ghost odası (Tor): oda adı ve Tor köprüsü
    tor: Option<(String, mokoko::tor::TorRoom)>,
    /// Görüşmeye özel geçici klasör (görüşme bitince silinir): gelen sesli mesaj ve çıkartmalar, Ghost'ta inen ve
    /// yapıştırılan dosyalar da
    gecici: Option<std::path::PathBuf>,
    ghost: bool,
    /// Sohbet geçmişine yazan (Ghost'ta yok)
    kayitci: Option<gecmis::Kayitci>,
}

#[derive(Default)]
struct AppState {
    inner: Mutex<Inner>,
    /// Görüşme başlatma ve bitirme sırayla yapılır: kendiliğinden biten aramanın kapanışı yenisine karışmasın
    sira: Mutex<()>,
    /// Son görüşme kendiliğinden bittiyse nedeni
    bitis: Mutex<Option<(std::time::Instant, Bitis)>>,
    /// Aynı anda iki hazırlık (STUN) çalışmasın.
    prep_lock: Mutex<()>,
    events: Arc<Mutex<Vec<Olay>>>,
    /// Ekran paylaşımı (kilit sırası: önce `inner`, sonra bu)
    yayin: Mutex<yayin::YayinDurumu>,
    kamera: Mutex<kamera::KameraDurumu>,
    /// Giriş ekranında seçilen kullanıcı görseli (küçültülmüş WebP)
    gorselim: Mutex<Option<Arc<Vec<u8>>>>,
    /// Sohbete konan dosyaların içindeki bilgiler silinmeden mi gönderilsin? (Arayüz söyleyene dek silinir.)
    bilgili: AtomicBool,
}

#[derive(Serialize, Clone)]
struct HazirBilgi {
    kod: Option<String>,
    /// "uygun" | "simetrik" | "bilinmiyor" | "yok"
    nat: &'static str,
    port: u16,
}

impl AppState {
    fn sirada(&self) -> MutexGuard<'_, ()> {
        self.sira.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize, Clone, Copy)]
#[serde(untagged)]
enum BitisNeden {
    Hat(hat::Bitis),
    Oda(yonet::Neden),
}

/// Kendiliğinden biten görüşme: doğrudan arama kapandı ya da odadan çıkarıldık
#[derive(Serialize, Clone, Copy)]
struct Bitis {
    neden: BitisNeden,
    /// Çoktan bitmiş: pencere yeni gösterildi, artık haber verilmez
    eski: bool,
}

#[derive(Serialize, Clone)]
struct Olay {
    /// "katildi" | "ayrildi" | "uyari" | "bilgi"
    tur: &'static str,
    mesaj: String,
}

#[derive(Deserialize)]
struct Ayarlar {
    giris: Option<String>,
    cikis: Option<String>,
    bitrate: i32,
    gurultu: bool,
    agc: bool,
    /// Yankı engelleme
    #[serde(default = "evet")]
    yanki: bool,
    ses: f32,
    #[serde(default)]
    efekt: Option<String>,
    #[serde(default)]
    perde: f32,
    #[serde(default)]
    tini: f32,
    /// Ghost modu (en üst düzey gizlilik)
    #[serde(default)]
    ghost: bool,
}

fn evet() -> bool {
    true
}

fn ses_ayari(efekt: Option<&str>, perde: f32, tini: f32) -> VoiceSettings {
    VoiceSettings {
        preset: efekt.and_then(Preset::from_id).unwrap_or(Preset::Orijinal),
        pitch_st: perde.clamp(-12.0, 12.0),
        formant_st: tini.clamp(-8.0, 8.0),
    }
}

#[derive(Serialize)]
struct Efekt {
    id: &'static str,
    ad: &'static str,
    simge: &'static str,
}

#[derive(Serialize)]
struct BaglantiBilgi {
    mikrofon: String,
    hoparlor: String,
    sifreli: bool,
    hedef: Option<String>,
    /// Odadaysak oda adı
    oda: Option<String>,
    /// Doğrudan aramadaysak karşıdakinin GOS kimliği
    no: Option<String>,
    en_fazla: usize,
}

/// Odadaki bir kişi.
#[derive(Serialize)]
struct Kisi {
    /// 16 haneli onaltılık kimlik (JavaScript sayıları 64 biti taşıyamaz)
    id: String,
    ad: String,
    /// "baglaniyor" | "bagli" | "aktarmali" | "koptu"
    durum: &'static str,
    uzerinden: Option<String>,
    rtt: u32,
    kayip: f64,
    seviye: f32,
    ses: f32,
    /// Bu kişiyle aramızdaki güvenlik kodu (iki tarafta aynı olmalı)
    guvenlik: Option<String>,
    /// Görselinin özeti (değişince arayüz `kisi_gorsel` ile yeniden alır)
    gorsel: Option<String>,
    /// Odayı kuran kişi
    kuran: bool,
    /// Odayı kuran onu herkes için susturdu
    susturuldu: bool,
}

/// Kurulan oda
#[derive(Serialize, Hash)]
struct KurulanOda {
    /// Odayı biz kurduk
    benim: bool,
    kilitli: bool,
    /// Odayı kuran bizi susturdu
    sustum: bool,
    /// Odanın durumu (Ghost'ta `Durum::tor`)
    yazi: String,
}

#[derive(Serialize)]
struct Cihazlar {
    girisler: Vec<String>,
    cikislar: Vec<String>,
    varsayilan_giris: Option<String>,
    varsayilan_cikis: Option<String>,
}

#[derive(Serialize, Default)]
struct Durum {
    aktif: bool,
    bagli: bool,
    hic_baglanmadi: bool,
    hedef: Option<String>,
    rtt: u32,
    kayip: f64,
    kurtarilan: u64,
    tahmin: u64,
    tampon: u32,
    bosalma: u64,
    mik_db: Option<f32>,
    kazanc_db: f32,
    ses: f32,
    sessiz: bool,
    mik_anlik: f32,
    hop_anlik: f32,
    sifreli: bool,
    sure_ms: u64,
    bekleme_ms: u64,
    /// "Sesimi dene" açık mı
    deneme: bool,
    /// AI sesi: "" (kapalı) | "yukleniyor" | "hazir" | "hata" | "yavas"
    ai: &'static str,
    olaylar: Vec<Olay>,
    /// Odadaysak oda adı
    oda: Option<String>,
    /// Odadaki diğer kişiler
    kisiler: Vec<Kisi>,
    /// Bağlı buluşma sunucusu sayısı (odadaysak)
    sunucu: usize,
    en_fazla: usize,
    /// Kendi ekran paylaşımımız
    yayinim: Option<yayin::Yayinim>,
    /// Başkalarının ekran paylaşımları
    yayinlar: Vec<yayin::BaskaYayin>,
    /// Görüntülü görüşme
    kamera: kamera::Ozet,
    /// Ghost odasıysa Tor bağlantısının durumu
    tor: Option<String>,
    kurulan: Option<KurulanOda>,
    /// Ekranda görünenlerin ve sohbetin özeti (bir sonraki sorguda geri verilir)
    imza: (u32, u32),
    /// Sohbetteki değişiklikler (istenirse ve değiştiyse)
    sohbet: Option<SohbetDurum>,
    /// Görüşme yok ve sonuncusu kendiliğinden bitti
    bitis: Option<Bitis>,
}

fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    let h = tauri::async_runtime::spawn_blocking(f);
    async move { h.await.map_err(|e| e.to_string())? }
}

/// Uygulamanın yerel veri klasörü
pub(crate) fn yerel(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    #[cfg(target_os = "android")]
    return Ok(veri::yerel_klasor(&app.config().identifier));
    #[cfg(desktop)]
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

/// Motoru açan işi çalıştırır. Android'de önce mikrofon izni alınır, ses görüşme yoluna geçer ve arka plan hizmeti
/// başlar; iş başarısız olursa geri alınır.
fn motor_ac<T>(app: &AppHandle, ad: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let st = app.state::<AppState>();
    let _sira = st.sirada();
    *st.bitis.lock().unwrap() = None;
    #[cfg(target_os = "android")]
    {
        let bos = |app: &AppHandle| app.state::<AppState>().inner.lock().unwrap().engine.is_none();
        if bos(app) {
            android::gorusme_basliyor(ad)?;
        }
        let r = f();
        if r.is_err() && bos(app) {
            android::gorusme_bitti();
        }
        r
    }
    #[cfg(desktop)]
    {
        let _ = ad;
        f()
    }
}

/// Soketi açar, dış adresi bulur ve bağlantı kodunu döner.
#[tauri::command]
async fn hazirla(app: AppHandle) -> Result<HazirBilgi, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let _guard = st.prep_lock.lock().unwrap();
        {
            let g = st.inner.lock().unwrap();
            if g.engine.is_some() {
                return Err("Görüşme sürüyor".into());
            }
            if let Some(p) = &g.prepared {
                return Ok(p.info.clone());
            }
        }
        let socket = engine::bind_socket(None, false)?;
        let port = socket.local_addr().map(|a| a.port()).unwrap_or(0);
        let disc = stun::discover(&socket);
        let info = HazirBilgi {
            kod: disc.as_ref().map(|d| d.public.to_string()),
            nat: match disc.as_ref().map(|d| &d.nat) {
                Some(stun::NatKind::Friendly) => "uygun",
                Some(stun::NatKind::Symmetric) => "simetrik",
                Some(stun::NatKind::Unknown) => "bilinmiyor",
                None => "yok",
            },
            port,
        };
        let keepalive = disc.as_ref().and_then(|d| Keepalive::start(&socket, d.keepalive_server));
        st.inner.lock().unwrap().prepared = Some(Prepared {
            socket,
            info: info.clone(),
            public: disc.as_ref().map(|d| d.public),
            keepalive_server: disc.as_ref().map(|d| d.keepalive_server),
            _keepalive: keepalive,
        });
        Ok(info)
    })
    .await
}

#[tauri::command]
async fn cihazlar() -> Result<Cihazlar, String> {
    blocking(|| {
        let (girisler, varsayilan_giris) = audio::device_names(true);
        let (cikislar, varsayilan_cikis) = audio::device_names(false);
        Ok(Cihazlar { girisler, cikislar, varsayilan_giris, varsayilan_cikis })
    })
    .await
}

#[tauri::command]
async fn baglan(app: AppHandle, hedef: String, sifre: String, ayarlar: Ayarlar) -> Result<BaglantiBilgi, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        deneme_bitir(&app);
        let peer = if hedef.trim().is_empty() {
            None
        } else {
            Some(engine::parse_code(&hedef).ok_or("Kod anlaşılamadı. Şuna benzemeli: 85.102.33.4:51234")?)
        };

        // Hazırlanmış soketin bir kopyasıyla başla: hata olursa kod değişmesin.
        let socket = {
            let g = st.inner.lock().unwrap();
            if g.engine.is_some() {
                return Err("Görüşme zaten sürüyor".into());
            }
            match &g.prepared {
                Some(p) => {
                    if peer.is_some() && p.info.kod.as_deref().and_then(engine::parse_code) == peer {
                        return Err("Bu senin kendi kodun; arkadaşınınkini gir.".into());
                    }
                    p.socket.try_clone().map_err(|e| e.to_string())?
                }
                None => engine::bind_socket(None, false)?,
            }
        };

        let sink = event_sink(&st.events, false);
        let cfg = call_config(&app, ayarlar);
        let security = if sifre.is_empty() { Security::Plain } else { Security::Password(sifre) };
        let session = Session { name: String::new(), security, targets: peer.into_iter().collect() };
        let eng = motor_ac(&app, "", || Engine::start(socket, session, cfg, sink))?;
        let bilgi = BaglantiBilgi {
            mikrofon: eng.devices.input_name.clone(),
            hoparlor: eng.devices.output_name.clone(),
            sifreli: eng.encrypted(),
            hedef: peer.map(|p| p.to_string()),
            oda: None,
            no: None,
            en_fazla: 2,
        };
        let mut g = st.inner.lock().unwrap();
        g.prepared = None; // STUN canlı tutma durur; soket motorda yaşamaya devam eder.
        let gecici = gecici_klasor("ozel");
        let c = sesler::sohbet(Chat::start(eng.net(), chat::default_dir(), gecici.clone()));
        g.gecici = Some(gecici);
        let portre = Arc::new(Portre::start(eng.net(), st.gorselim.lock().unwrap().clone()));
        // Kodla görüşmede kişiyi tanıtan kalıcı bir bilgi yok: hepsi tek konuşmada toplanır.
        g.kayitci = gecmis::basla(&c, &portre, "kod", "", "");
        g.chat = Some(Arc::new(c));
        g.portre = Some(portre);
        st.yayin.lock().unwrap().baslat(&eng);
        kamera::baslat(&st.kamera, &eng, false);
        g.engine = Some(Arc::new(eng));
        drop(g);
        ekip::gorusme(&app, true, None);
        #[cfg(target_os = "android")]
        android::girildi(&app, serde_json::json!({ "b": bilgi, "ghost": false, "room": null }));
        Ok(bilgi)
    })
    .await
}

/// `oda`: odada mı (katılma/ayrılma sesi) yoksa bire bir mi (bağlanma/kopma sesi).
fn event_sink(events: &Arc<Mutex<Vec<Olay>>>, oda: bool) -> EventSink {
    let events = events.clone();
    events.lock().unwrap().clear();
    Arc::new(move |e| {
        let o = match e {
            Event::PeerJoined { name, .. } => {
                sesler::katildi(oda);
                Olay { tur: "katildi", mesaj: name }
            }
            Event::PeerLeft { name, .. } => {
                sesler::ayrildi(oda);
                Olay { tur: "ayrildi", mesaj: name }
            }
            Event::Warning(w) => Olay { tur: "uyari", mesaj: w },
        };
        let mut v = events.lock().unwrap();
        if v.len() < 50 {
            v.push(o);
        }
    })
}

fn call_config(app: &AppHandle, a: Ayarlar) -> Config {
    Config {
        bitrate_kbps: a.bitrate.clamp(6, 256),
        denoise: a.gurultu,
        agc: a.agc,
        aec: a.yanki,
        volume: a.ses.clamp(0.0, 4.0),
        input_device: a.giris.filter(|s| !s.is_empty()),
        output_device: a.cikis.filter(|s| !s.is_empty()),
        voice: ses_ayari(a.efekt.as_deref(), a.perde, a.tini),
        ai: aises::bul(app, a.efekt.as_deref()),
        ghost: a.ghost,
        ..Config::default()
    }
}

/// Odaya katılır (oda adı + parola, en fazla 8 kişi). `kur` yoksa Buluşma Noktası: aynı adı ve parolayı yazan herkes
/// aynı odadadır. Varsa "Oda Kur" (Ghost'ta her oda böyledir): `true` odayı kurar, `false` kurulmuş odaya katılır.
#[tauri::command]
async fn odaya_katil(
    app: AppHandle,
    oda: String,
    sifre: String,
    ad: String,
    ayarlar: Ayarlar,
    kur: Option<bool>,
) -> Result<BaglantiBilgi, String> {
    blocking(move || {
        if ayarlar.ghost {
            ekip::ghost(&app, true); // arayüz zaten kapattı; Tor dışında hiçbir bağlantı kalmasın
            deneme_bitir(&app);
            return motor_ac(&app, "Ghost", || ghost_oda(&app, &oda, &sifre, &ad, ayarlar, kur.unwrap_or(false)));
        }
        motor_ac(&app, oda.trim(), || odaya_gir(&app, &oda, &sifre, &ad, ayarlar, None, kur))
    })
    .await
}

/// Odayı kuranın yetkileri. `islem`: "kilit" | "sustur" | "cikar"
#[tauri::command]
async fn oda_yonet(state: State<'_, AppState>, islem: String, id: Option<String>, deger: bool) -> Result<(), String> {
    let y = state.inner.lock().unwrap().yonet.clone().ok_or("Görüşme yok")?;
    let kisi = || parse_id(id.as_deref().unwrap_or_default());
    match islem.as_str() {
        "kilit" => y.kilitle(deger),
        "sustur" => y.sustur(kisi()?, deger),
        "cikar" => y.cikar(kisi()?),
        _ => Err("Bilinmeyen işlem".into()),
    }
}

/// Ekibin görüşmesine girer (oda adı ve parola gerekmez; anahtarlar ekipten gelir).
#[tauri::command]
async fn ekip_gir(app: AppHandle, id: String, ad: String, ayarlar: Ayarlar) -> Result<BaglantiBilgi, String> {
    blocking(move || {
        let (oda, keys) = ekip::oda(&app, &id)?;
        motor_ac(&app, &oda, || odaya_gir(&app, &oda, "", &ad, ayarlar, Some(Ozel { tur: "ekip", id, keys, giden: false }), None))
    })
    .await
}

/// Doğrudan arama: kimliği çaldırır ve görüşmenin odasına girer; açan kişi oraya gelir. `goruntulu`: karşı tarafta
/// görüntülü arama olarak çalar.
#[tauri::command]
async fn hat_ara(app: AppHandle, no: String, ad: String, ayarlar: Ayarlar, goruntulu: Option<bool>) -> Result<BaglantiBilgi, String> {
    blocking(move || {
        let oda = ekip::hat_ara(&app, &no, goruntulu.unwrap_or(false))?;
        let baslik = if oda.ad.is_empty() { oda.no.clone() } else { oda.ad.clone() };
        let sonuc = motor_ac(&app, &baslik, || odaya_gir(&app, &baslik, "", &ad, ayarlar, Some(Ozel { tur: "hat", id: oda.no, keys: oda.keys, giden: true }), None));
        if sonuc.is_err() {
            ekip::hat_iptal(&app);
        }
        sonuc
    })
    .await
}

/// Açılan doğrudan aramanın odasına girer.
#[tauri::command]
async fn hat_gir(app: AppHandle, ad: String, ayarlar: Ayarlar) -> Result<BaglantiBilgi, String> {
    blocking(move || {
        let oda = ekip::hat_oda(&app)?;
        gorusmeyi_bitir(&app); // başka bir görüşmedeysek
        motor_ac(&app, &oda.ad, || odaya_gir(&app, &oda.ad, "", &ad, ayarlar, Some(Ozel { tur: "hat", id: oda.no.clone(), keys: oda.keys, giden: false }), None))
    })
    .await
}

/// Ekibin ya da doğrudan aramanın odası: anahtarlar oradan gelir, sohbet geçmişi o kişiye/ekibe göre tutulur.
struct Ozel {
    /// "ekip" | "hat"
    tur: &'static str,
    /// Ekibin kimliği ya da karşı tarafın GOS kimliği
    id: String,
    keys: mokoko::crypto::RoomKeys,
    /// Doğrudan aramada arayan biziz
    giden: bool,
}

/// Doğrudan arama karşı taraf kapatınca ya da açmayınca kendiliğinden biter. Bunu sayfa yapamaz: pencere gizliyken ve
/// telefon kilitliyken uyur, görüşme (ve mikrofon) açık kalırdı.
fn hat_bekcisi(app: &AppHandle, eng: &Arc<Engine>, giden: bool) {
    let (app, eng) = (app.clone(), Arc::downgrade(eng));
    std::thread::spawn(move || {
        let mut b = hat::Bekci::new(giden);
        let neden = loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let Some(s) = eng.upgrade().map(|e| e.stats()) else { return };
            // Biz odaya girerken arayan kapatmış olabilir
            let temas = if !s.never_connected || s.biri_cikti || (!giden && ekip::hat_vazgecildi(&app)) {
                hat::Temas::Kesin
            } else if s.biri_geldi {
                hat::Temas::Geldi
            } else {
                hat::Temas::Yok
            };
            match b.bak(An::simdi(), s.peers.len(), temas, ekip::hat_arama(&app)) {
                hat::Karar::Surer => {}
                hat::Karar::Sonuclandi => sesler::cal(Cue::Bitti),
                hat::Karar::Bitir(n) => break n,
            }
        };
        if kendiliginden_bitir(&app, |g| ayni(&g.engine, &eng), BitisNeden::Hat(neden)) && matches!(neden, hat::Bitis::Ayrildi | hat::Bitis::Baglanamadi) {
            sesler::cal(Cue::Bitti);
        }
    });
}

fn ayni<T>(a: &Option<Arc<T>>, b: &Weak<T>) -> bool {
    a.as_ref().is_some_and(|a| std::ptr::eq(Arc::as_ptr(a), b.as_ptr()))
}

/// `suruyor`: bitmesi gereken görüşme hâlâ açık mı? (Kullanıcı bu arada kendisi bitirmiş olabilir.)
fn kendiliginden_bitir(app: &AppHandle, suruyor: impl FnOnce(&Inner) -> bool, neden: BitisNeden) -> bool {
    let st = app.state::<AppState>();
    let _sira = st.sirada();
    if !suruyor(&st.inner.lock().unwrap()) {
        return false;
    }
    *st.bitis.lock().unwrap() = Some((std::time::Instant::now(), Bitis { neden, eski: false }));
    gorusmeyi_kapat(app, &st);
    true
}

/// Odadan çıkarılınca (ya da aynı oda iki kez kurulunca) görüşme biter. Sayfa uyuyorken de bitmeli: mikrofon açık kalmasın.
fn oda_bitince(app: &AppHandle, y: &Arc<Yonet>) -> yonet::Bitti {
    let (app, y) = (app.clone(), Arc::downgrade(y));
    Box::new(move |neden| {
        let (app, y) = (app.clone(), y.clone());
        std::thread::spawn(move || {
            if kendiliginden_bitir(&app, |g| ayni(&g.yonet, &y), BitisNeden::Oda(neden)) {
                sesler::cal(Cue::Bitti);
            }
        });
    })
}

fn gecici_klasor(tur: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("g50-{tur}-{}", mokoko::kasa::hex(&mokoko::keyring::random_bytes::<8>())))
}

/// Açıksa "Sesimi dene"yi (ve sesli mesaj kaydını) kapatır: mikrofon ve hoparlör görüşmeye geçsin. Deneme açık mıydı?
fn deneme_bitir(app: &AppHandle) -> bool {
    yazisma::kayit_kapat(app);
    let deneme = app.state::<AppState>().inner.lock().unwrap().deneme.take();
    if let Some(d) = &deneme {
        d.stop();
    }
    deneme.is_some()
}

/// `ozel`: ekibin ya da doğrudan aramanın odası. `kur`: bkz. `odaya_katil`
fn odaya_gir(app: &AppHandle, oda: &str, sifre: &str, ad: &str, ayarlar: Ayarlar, ozel: Option<Ozel>, kur: Option<bool>) -> Result<BaglantiBilgi, String> {
    let st = app.state::<AppState>();
    deneme_bitir(app);
    // Süren bir hazırlık varsa bitsin: soketi ve dış adresi kullanılır.
    let _hazirlik = st.prep_lock.lock().unwrap();
    let (socket, public, ka) = {
        let g = st.inner.lock().unwrap();
        if g.engine.is_some() {
            return Err("Görüşme zaten sürüyor".into());
        }
        match &g.prepared {
            Some(p) => (p.socket.try_clone().map_err(|e| e.to_string())?, p.public, p.keepalive_server),
            None => (engine::bind_socket(None, false)?, None, None),
        }
    };
    let (public, ka) = if public.is_none() {
        match stun::discover(&socket) {
            Some(d) => (Some(d.public), Some(d.keepalive_server)),
            None => (None, None),
        }
    } else {
        (public, ka)
    };
    let sink = event_sink(&st.events, true);
    let giden = ozel.as_ref().is_some_and(|o| o.giden);
    let (ozel, keys) = match ozel {
        Some(o) => (Some((o.tur, o.id)), Some(o.keys)),
        None => (None, None),
    };
    let yonet = kur.map(|k| Yonet::new(k, false));
    let room = Room::join(
        socket,
        JoinParams { room: oda, password: sifre, name: ad, public, keepalive_server: ka, keys, yonet: yonet.as_ref().map(|y| (y.clone(), oda_bitince(app, y))) },
        call_config(app, ayarlar),
        sink,
    )?;
    let eng = room.engine().clone();
    let bilgi = BaglantiBilgi {
        mikrofon: eng.devices.input_name.clone(),
        hoparlor: eng.devices.output_name.clone(),
        sifreli: eng.encrypted(),
        hedef: None,
        oda: Some(room.name.clone()),
        no: ozel.as_ref().filter(|o| o.0 == "hat").map(|o| o.1.clone()),
        en_fazla: if matches!(ozel, Some(("hat", _))) { 2 } else { MAX_PEOPLE },
    };
    let mut g = st.inner.lock().unwrap();
    g.prepared = None;
    let gecici = gecici_klasor("ozel");
    let c = sesler::sohbet(Chat::start(eng.net(), chat::default_dir(), gecici.clone()));
    g.gecici = Some(gecici);
    if let Some(("ekip", id)) = &ozel {
        g.ekip = Some(id.clone());
        let (a, id) = (app.clone(), id.clone());
        c.set_on_ekip(Some(Arc::new(move |p| ekip::ekip_tut(&a).is_ok_and(|e| e.sohbet_paket(&id, p)))));
    }
    let portre = Arc::new(Portre::start(eng.net(), st.gorselim.lock().unwrap().clone()));
    g.kayitci = match &ozel {
        Some((tur, id)) => gecmis::basla(&c, &portre, tur, &room.name, id),
        None => {
            let tur = if yonet.is_some() { "kurulan" } else { "oda" };
            gecmis::basla(&c, &portre, tur, &room.name, &format!("{}\0{sifre}", mokoko::crypto::normalize_room(oda)))
        }
    };
    g.chat = Some(Arc::new(c));
    g.portre = Some(portre);
    st.yayin.lock().unwrap().baslat(&eng);
    kamera::baslat(&st.kamera, &eng, false);
    if matches!(ozel, Some(("hat", _))) {
        hat_bekcisi(app, &eng, giden);
    }
    g.engine = Some(eng);
    g.room = Some(Arc::new(room));
    g.yonet = yonet;
    drop(g);
    let ekip = ozel.as_ref().filter(|o| o.0 == "ekip").map(|o| o.1.as_str());
    ekip::gorusme(app, true, ekip);
    // Sayfanın `room` bilgisi (app.js)
    #[cfg(target_os = "android")]
    android::girildi(app, serde_json::json!({ "b": bilgi, "ghost": false, "room": {
        "ad": bilgi.oda, "sifre": sifre, "en_fazla": bilgi.en_fazla, "benim": ad, "kurulan": kur.is_some(), "kurdum": kur == Some(true),
        "ekip": ekip, "no": bilgi.no, "hat": matches!(ozel, Some(("hat", _))).then_some(if giden { "giden" } else { "gelen" }),
    } }));
    Ok(bilgi)
}

/// Ghost odası: buluşma sunucusu ve STUN yok; motor yalnızca 127.0.0.1'e bağlı, her şey Tor üzerinden.
fn ghost_oda(app: &AppHandle, oda: &str, sifre: &str, ad: &str, ayarlar: Ayarlar, kur: bool) -> Result<BaglantiBilgi, String> {
    let st = app.state::<AppState>();
    let oda = oda.trim();
    if oda.is_empty() {
        return Err("Oda adını yaz.".into());
    }
    if oda.chars().count() > 64 {
        return Err("Oda adı en fazla 64 karakter olabilir.".into());
    }
    if st.inner.lock().unwrap().engine.is_some() {
        return Err("Görüşme zaten sürüyor".into());
    }
    let keys = mokoko::crypto::room_keys(oda, sifre, true);
    // İnternete doğrudan tek paket bile gidemesin: yalnızca bilgisayarın içine bağlı soket.
    let socket = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let local = socket.local_addr().map_err(|e| e.to_string())?;
    let mut cfg = call_config(app, ayarlar);
    // Tor'da gecikme dalgalanır: ses tamponu daha uzun
    cfg.jitter_ms = cfg.jitter_ms.max(250);
    let yonet = Yonet::new(kur, true);
    cfg.yonet = Some(yonet.clone());
    let ad = if ad.trim().is_empty() { "Misafir" } else { ad.trim() };
    let sess = Session { name: ad.into(), security: Security::RoomKey(keys.audio), targets: vec![] };
    let eng = Arc::new(Engine::start(socket, sess, cfg, event_sink(&st.events, true))?);
    let (w, w2) = (Arc::downgrade(&eng), Arc::downgrade(&eng));
    let tor = mokoko::tor::TorRoom::start(
        &keys.onion,
        yonet.clone(),
        local,
        Arc::new(move |a, on| {
            if let Some(e) = w.upgrade() {
                if on {
                    e.add_target(a)
                } else {
                    e.remove_target(a)
                }
            }
        }),
        Arc::new(move |a| w2.upgrade().is_some_and(|e| e.adres_var(a))),
    );
    let tor = match tor {
        Ok(t) => t,
        Err(e) => {
            eng.stop();
            return Err(e);
        }
    };
    yonet.calistir(eng.clone(), None, oda_bitince(app, &yonet));
    let bilgi = BaglantiBilgi {
        mikrofon: eng.devices.input_name.clone(),
        hoparlor: eng.devices.output_name.clone(),
        sifreli: eng.encrypted(),
        hedef: None,
        oda: Some(oda.to_string()),
        no: None,
        en_fazla: MAX_PEOPLE,
    };
    // İnen dosyalar İndirilenler'e değil, görüşme bitince silinen geçici klasöre
    let gd = gecici_klasor("ghost");
    let mut g = st.inner.lock().unwrap();
    g.chat = Some(Arc::new(sesler::sohbet(Chat::start(eng.net(), gd.join("inen"), gd.join("ozel")))));
    g.gecici = Some(gd);
    g.ghost = true;
    g.portre = Some(Arc::new(Portre::start(eng.net(), st.gorselim.lock().unwrap().clone())));
    st.yayin.lock().unwrap().baslat(&eng);
    kamera::baslat(&st.kamera, &eng, true);
    g.engine = Some(eng);
    g.yonet = Some(yonet);
    g.tor = Some((oda.to_string(), tor));
    drop(g);
    // Ekipler Ghost'ta kapalı kalır (ekip::gorusme çağrılmaz); ekran görüntüsü ve kayıt kısayolları yine çalışır.
    anlik::gorusme(true);
    #[cfg(target_os = "android")]
    android::girildi(app, serde_json::json!({ "b": bilgi, "ghost": true, "room": {
        "ad": oda, "sifre": sifre, "en_fazla": bilgi.en_fazla, "benim": ad, "kurulan": true, "kurdum": kur,
    } }));
    Ok(bilgi)
}

/// Tek bir kişinin ses düzeyi (0..3).
#[tauri::command]
async fn kisi_ses(state: State<'_, AppState>, id: String, deger: f32) -> Result<(), String> {
    let id = u64::from_str_radix(&id, 16).map_err(|e| e.to_string())?;
    if let Some(e) = &state.inner.lock().unwrap().engine {
        e.set_peer_volume(id, deger);
    }
    Ok(())
}

/// Arayüzün en uzun ne kadar bekletileceği: süre, ping gibi yavaş değişenler bu aralıkla yenilenir.
const DURUM_BEKLE: std::time::Duration = std::time::Duration::from_millis(750);

/// Görüşmenin durumu. `bekle` yoksa hemen döner. Varsa, `imza`ya (son yanıttaki) göre ekranda görünen bir şey değişene
/// kadar bekler: kimse konuşmuyorken arayüz saniyede 5 kez boşuna sormaz. `sira` verilirse sohbet de (değiştiyse) gelir.
#[tauri::command]
async fn durum(app: AppHandle, bekle: Option<bool>, imza: Option<(u32, u32)>, sira: Option<u64>) -> Result<Durum, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let bas = std::time::Instant::now();
        loop {
            let mut d = durum_al(&state);
            let sohbet = sira.and_then(|s| Some(sohbet_al(&*chat_of(&state).ok()?, s)));
            d.imza = (durum_imzasi(&d), sohbet.as_ref().map_or(0, sohbet_imzasi));
            let ayni = imza == Some(d.imza) && state.events.lock().unwrap().is_empty();
            if ayni && bekle == Some(true) && bas.elapsed() < DURUM_BEKLE {
                std::thread::sleep(std::time::Duration::from_millis(80));
                continue;
            }
            d.olaylar = state.events.lock().unwrap().drain(..).collect();
            d.sohbet = sohbet.filter(|_| imza.is_none_or(|i| i.1 != d.imza.1));
            return Ok(d);
        }
    })
    .await
}

fn ozet(yaz: impl FnOnce(&mut std::collections::hash_map::DefaultHasher)) -> u32 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    yaz(&mut h);
    h.finish() as u32
}

/// Ses düzeyinin kaba basamağı (~5 dB)
fn basamak(rms: f32) -> u8 {
    ((20.0 * (rms + 1e-9).log10() + 60.0) / 5.0).clamp(0.0, 12.0) as u8
}

/// Değişince arayüzün hemen yenilenmesi gerekenler. Ses düzeyleri kaba basamaklarla sayılır.
fn durum_imzasi(d: &Durum) -> u32 {
    use std::hash::Hash;
    ozet(|h| {
        (d.aktif, d.bagli, &d.hedef, d.sessiz, d.sunucu, &d.tor, d.ai, &d.kurulan).hash(h);
        (if d.sessiz { 0 } else { basamak(d.mik_anlik) }, basamak(d.hop_anlik)).hash(h);
        for k in &d.kisiler {
            (&k.id, &k.ad, k.durum, &k.uzerinden, &k.guvenlik, &k.gorsel, k.kuran, k.susturuldu, basamak(k.seviye)).hash(h);
        }
        yayin::imza(&d.yayinim, &d.yayinlar, h);
        d.kamera.hash(h);
    })
}

fn sohbet_imzasi(s: &SohbetDurum) -> u32 {
    use std::hash::Hash;
    ozet(|h| {
        s.mesajlar.len().hash(h);
        s.teslim.hash(h);
        s.tepkiler.iter().map(|t| t.an).sum::<u64>().hash(h);
        s.tepkiler.len().hash(h);
        for a in &s.aktarimlar {
            (&a.id, a.durum, a.alinan, a.hiz as u64, &a.hata).hash(h);
        }
    })
}

/// Kendiliğinden biten görüşmenin haberi bu kadar süre sonra (pencere o zaman gösterildiyse) artık verilmez.
const BITIS_TAZE: std::time::Duration = std::time::Duration::from_secs(120);

fn durum_al(state: &AppState) -> Durum {
    let (eng, deneme, room, tor, yonet) = {
        let g = state.inner.lock().unwrap();
        (g.engine.clone(), g.deneme.clone(), g.room.clone(), g.tor.as_ref().map(|(ad, t)| (ad.clone(), t.status())), g.yonet.clone())
    };
    let Some(eng) = eng else {
        let bitis = state.bitis.lock().unwrap().map(|(t, b)| Bitis { eski: t.elapsed() > BITIS_TAZE, ..b });
        let mut d = Durum { bitis, ..Default::default() };
        if let Some(t) = deneme {
            let s = t.stats();
            d.deneme = true;
            d.mik_anlik = s.mic_now;
            d.hop_anlik = s.speaker_now;
            d.sessiz = s.muted;
            d.ai = aises::durum(t.ai_durum());
        }
        return d;
    };
    let s = eng.stats();
    let (yayinim, yayinlar) = yayin::durum(state);
    let kamera = kamera::ozet(state);
    let mut gorseller = state.inner.lock().unwrap().portre.as_ref().map(|p| p.hazir()).unwrap_or_default();
    let oda = yonet.as_ref().map(|y| y.bilgi());
    let kuran = oda.as_ref().and_then(|o| o.kuran);
    let kisiler = s
        .peers
        .iter()
        .map(|p| Kisi {
            id: format!("{:016x}", p.id),
            ad: p.name.clone(),
            durum: match p.state {
                PeerState::Connecting => "baglaniyor",
                PeerState::Direct => "bagli",
                PeerState::Relayed => "aktarmali",
                PeerState::Lost => "koptu",
            },
            uzerinden: p.via.clone(),
            rtt: p.rtt_ms,
            kayip: p.loss_pct,
            seviye: p.level,
            ses: p.volume,
            guvenlik: p.safety.clone(),
            gorsel: gorseller.remove(&p.id),
            kuran: kuran == Some(p.id),
            susturuldu: p.susturuldu,
        })
        .collect();
    Durum {
        aktif: true,
        bagli: s.connected,
        hic_baglanmadi: s.never_connected,
        hedef: s.peer.map(|p| p.to_string()),
        rtt: s.rtt_ms,
        kayip: s.loss_pct,
        kurtarilan: s.recovered,
        tahmin: s.concealed,
        tampon: s.buffer_ms,
        bosalma: s.underruns,
        mik_db: s.mic_level_db,
        kazanc_db: s.agc_gain_db,
        ses: s.volume,
        sessiz: s.muted,
        mik_anlik: s.mic_now,
        hop_anlik: s.speaker_now,
        sifreli: s.encrypted,
        sure_ms: s.connected_ms,
        bekleme_ms: s.uptime_ms,
        deneme: false,
        ai: aises::durum(eng.ai_durum()),
        olaylar: vec![],
        imza: (0, 0),
        sohbet: None,
        bitis: None,
        oda: room.as_ref().map(|r| r.name.clone()).or(tor.as_ref().map(|t| t.0.clone())),
        kisiler,
        sunucu: room.as_ref().map_or(if tor.is_some() { 1 } else { 0 }, |r| r.servers()),
        en_fazla: if room.is_some() || tor.is_some() { MAX_PEOPLE } else { 2 },
        yayinim,
        yayinlar,
        kamera,
        tor: tor.as_ref().map(|t| match &oda {
            Some(o) if o.benim && o.kilitli && t.1.starts_with("Oda Tor'da açık") => "Oda kilitli: yeni kimse giremez.".into(),
            _ => t.1.clone(),
        }),
        kurulan: oda.map(|o| KurulanOda {
            benim: o.benim,
            kilitli: o.kilitli,
            sustum: o.sustum,
            yazi: yonet.filter(|_| tor.is_none()).map(|y| y.yazi()).unwrap_or_default(),
        }),
    }
}

#[tauri::command]
async fn sustur(state: State<'_, AppState>, sessiz: bool) -> Result<(), String> {
    if let Some(e) = &state.inner.lock().unwrap().engine {
        e.set_muted(sessiz);
    }
    #[cfg(target_os = "android")]
    blocking(move || {
        android::sessiz(sessiz);
        Ok(())
    })
    .await?;
    Ok(())
}

#[tauri::command]
async fn ses_duzeyi(state: State<'_, AppState>, deger: f32) -> Result<(), String> {
    if let Some(e) = &state.inner.lock().unwrap().engine {
        e.set_volume(deger.clamp(0.0, 4.0));
    }
    Ok(())
}

#[tauri::command]
async fn bitir(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        gorusmeyi_bitir(&app);
        Ok(())
    })
    .await
}

/// Görüşmeyi, sohbeti, yayınları ve izleme pencerelerini kapatır.
fn gorusmeyi_bitir(app: &AppHandle) {
    let st = app.state::<AppState>();
    let _sira = st.sirada();
    gorusmeyi_kapat(app, &st);
}

/// `sirada()` tutulurken çağrılır.
fn gorusmeyi_kapat(app: &AppHandle, st: &AppState) {
    ekip::gorusme(app, false, None);
    yayin::yayin_pencereleri_kapat(app);
    kamera::pencere_kapat(app);
    st.yayin.lock().unwrap().bitir();
    kamera::bitir(&st.kamera);
    let Inner { engine: eng, deneme, kayit, room, chat: sohbet, tor, gecici, portre, kayitci, yonet, .. } = {
        let mut g = st.inner.lock().unwrap();
        let prepared = g.prepared.take();
        std::mem::replace(&mut *g, Inner { prepared, ..Default::default() })
    };
    if let Some(p) = portre {
        p.stop();
    }
    if let Some(c) = &sohbet {
        c.stop();
    }
    if let Some(y) = yonet {
        y.bitir(); // odayı biz kurduysak kapandığı bildirilir
    }
    if let Some(r) = room {
        r.leave(); // duyuruyu siler, herkese "ayrıldım" der, motoru durdurur
    }
    for e in [eng, deneme, kayit].into_iter().flatten() {
        e.stop();
    }
    if let Some((_, mut t)) = tor {
        // "Ayrıldım" paketi Tor'dan çıksın, sonra Tor'u kapat ve geçici klasörünü sil.
        std::thread::sleep(std::time::Duration::from_millis(400));
        t.stop();
    }
    // Geçmişe yazılacaklar bitsin: büyük bir dosya kopyalanıyorsa bile herkese "ayrıldım" denmiş oldu.
    if let (Some(c), Some(k)) = (&sohbet, kayitci) {
        k.bitir(c);
    }
    // Yapıştırılıp gönderilen görsellerin geçici kopyaları (iki modda da artık gereksiz)
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join("Ghost50cr4735").join("gonderilen"));
    if let Some(d) = gecici {
        // Açık bir dosya bırakılmışsa biraz bekleyip yeniden dene.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&d).is_ok() || !d.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[cfg(target_os = "android")]
    android::gorusme_bitti();
}

/// Ana pencere kapandı: izleme pencereleri açık kalsa bile program tamamen kapanır. Eskiden izleme penceresi
/// (ör. oyunun arkasında) açık kalınca görüşme, mikrofon, yayın indirme ve ekran kartında çözme sürüyordu.
fn programi_kapat(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let a = app.clone();
        std::thread::spawn(move || {
            gorusmeyi_bitir(&a); // herkese "ayrıldım" der
            ekip::kapat(&a);
            let _ = veri::kaydet_simdi();
            let _ = tx.send(());
        });
        // Ağ yavaşsa bile en fazla 3 sn bekle.
        let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
        #[cfg(target_os = "android")]
        let _ = android::cagir("cik", serde_json::json!({ "ekransiz": !CIKILIYOR.load(std::sync::atomic::Ordering::SeqCst) }));
        #[cfg(desktop)]
        app.exit(0);
    });
}

// ── Sohbet ───────────────────────────────────────────────────

#[derive(Serialize)]
struct SohbetDurum {
    mesajlar: Vec<Mesaj>,
    /// Bu görüşmedeki mesajlara bırakılan bütün tepkiler (boş `e`: geri alınmış)
    tepkiler: Vec<chat::Tepki>,
    aktarimlar: Vec<Aktarim>,
    /// Gönderdiğimiz mesajların teslim durumu: [sıra, durum]
    teslim: Vec<(u64, &'static str)>,
    klasor: String,
}

fn chat_of(state: &AppState) -> Result<Arc<Chat>, String> {
    state.inner.lock().unwrap().chat.clone().ok_or_else(|| "Görüşme yok".to_string())
}

fn parse_id(id: &str) -> Result<u64, String> {
    u64::from_str_radix(id, 16).map_err(|_| "Geçersiz kimlik".to_string())
}

#[tauri::command]
async fn sohbet(state: State<'_, AppState>, sira: u64) -> Result<SohbetDurum, String> {
    Ok(sohbet_al(&*chat_of(&state)?, sira))
}

fn sohbet_al(c: &Chat, sira: u64) -> SohbetDurum {
    SohbetDurum {
        mesajlar: c.messages_since(sira),
        tepkiler: c.tepkiler(0),
        aktarimlar: c.transfers(),
        teslim: c.delivery(),
        klasor: chat::default_dir().to_string_lossy().to_string(),
    }
}

#[tauri::command]
async fn mesaj_gonder(state: State<'_, AppState>, metin: String) -> Result<(), String> {
    chat_of(&state)?.send_text(&metin)
}

/// Bundan sonra gönderilen dosyaların bilgileri silinsin mi?
#[tauri::command]
async fn temizle_ayarla(state: State<'_, AppState>, acik: bool) -> Result<(), String> {
    state.bilgili.store(!acik, Ordering::Relaxed);
    Ok(())
}

#[derive(Serialize, Default)]
struct Gonderilen {
    adet: usize,
    /// Bilgileri silinemediği için gönderilmeyenler: olduğu gibi gönderilip gönderilmeyeceğini arayüz sorar.
    kalan: Vec<Kalan>,
    /// Hiç gönderilemeyen varsa (çok büyük, açılamıyor…) nedeni
    hata: Option<String>,
}

#[derive(Serialize)]
struct Kalan {
    yol: String,
    ad: String,
}

fn dosyalari_gonder(c: &Chat, yollar: &[std::path::PathBuf], temizle: bool) -> Gonderilen {
    let mut g = Gonderilen::default();
    for y in yollar {
        match c.send_file(y, temizle) {
            Ok(()) => g.adet += 1,
            Err(chat::Engel::Temizlenemez) => {
                g.kalan.push(Kalan { yol: y.to_string_lossy().into(), ad: y.file_name().unwrap_or_default().to_string_lossy().into() })
            }
            Err(e) => g.hata = Some(e.to_string()),
        }
    }
    g
}

/// Dosya seçtirir ve gönderir (birden çok seçilebilir).
#[tauri::command]
async fn dosya_sec_gonder(app: AppHandle) -> Result<Gonderilen, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let c = chat_of(&st)?;
        let baslik = metin(["Gönderilecek dosyaları seç", "Choose files to send", "Dateien zum Senden auswählen", "Выбери файлы для отправки", "选择要发送的文件"]);
        let paths = secici::sec(secici::Istek { baslik, suzgec: None, klasor: None }, true, &gonderilen(&st))?;
        Ok(dosyalari_gonder(&c, &paths, !st.bilgili.load(Ordering::Relaxed)))
    })
    .await
}

/// Sürükle-bırak ile gelen dosyaları gönderir. `oldugu_gibi`: bilgileri silinemeyenler için kullanıcı "yine de gönder" dedi.
#[tauri::command]
async fn dosya_gonder(app: AppHandle, yollar: Vec<String>, oldugu_gibi: Option<bool>) -> Result<Gonderilen, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let c = chat_of(&st)?;
        let yollar: Vec<_> = yollar.into_iter().map(std::path::PathBuf::from).collect();
        Ok(dosyalari_gonder(&c, &yollar, oldugu_gibi != Some(true) && !st.bilgili.load(Ordering::Relaxed)))
    })
    .await
}

/// Sayfanın yolladığı görselin baytları. Tauri bunları Android'de ham gövdeyle değil, sayı dizisi olarak taşır.
pub(crate) fn ham_veri(request: &tauri::ipc::Request<'_>) -> Result<Vec<u8>, String> {
    let b = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => Some(b.clone()),
        tauri::ipc::InvokeBody::Json(v) => Vec::deserialize(v).ok(),
    };
    b.ok_or_else(|| "Görsel verisi gelmedi".into())
}

/// Tuvalin pikselleri (düz RGBA) → WebP. Yalnızca Linux: sayfa motoru orada WebP üretemez (ui/app.js, `webpYap`).
#[cfg(target_os = "linux")]
#[tauri::command]
async fn webp_yap(request: tauri::ipc::Request<'_>) -> Result<tauri::ipc::Response, String> {
    let b = ham_veri(&request)?;
    let say = |ad: &str| request.headers().get(ad).and_then(|v| v.to_str().ok()?.parse::<f32>().ok()).unwrap_or(0.0);
    let (en, boy, kalite) = (say("en") as u32, say("boy") as u32, say("kalite"));
    blocking(move || mokoko::webp::kodla(&b, en, boy, kalite * 100.0).map(tauri::ipc::Response::new).ok_or_else(|| "Resim hazırlanamadı".into())).await
}

/// Kullanıcının kendi görseli (ham WebP; boş: kaldır). Görüşme sürüyorsa odadakilere hemen duyurulur.
#[tauri::command]
async fn gorselim(state: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let b = ham_veri(&request)?;
    if !b.is_empty() && portre::webp_boyut(&b).is_none() {
        return Err("Bu görsel kullanılamadı".into());
    }
    let g = (!b.is_empty()).then(|| Arc::new(b));
    *state.gorselim.lock().unwrap() = g.clone();
    let p = state.inner.lock().unwrap().portre.clone();
    if let Some(p) = p {
        p.ayarla(g);
    }
    Ok(())
}

/// Görüşmedeki bir kişinin görseli (WebP)
#[tauri::command]
async fn kisi_gorsel(state: State<'_, AppState>, id: String) -> Result<tauri::ipc::Response, String> {
    let p = state.inner.lock().unwrap().portre.clone().ok_or("Görüşme yok")?;
    let g = p.gorsel(parse_id(&id)?).ok_or("Görsel yok")?;
    Ok(tauri::ipc::Response::new(g.to_vec()))
}

/// Sohbete gönderilen geçici kopyaların klasörü (görüşme bitince silinir)
fn gonderilen(st: &AppState) -> std::path::PathBuf {
    let g = st.inner.lock().unwrap();
    g.gecici.clone().filter(|_| g.ghost).unwrap_or_else(|| std::env::temp_dir().join("Ghost50cr4735")).join("gonderilen")
}

/// Panodan yapıştırılan görsel (ham bayt; "ad" başlığında dosya adı).
#[tauri::command]
async fn gorsel_yapistir(state: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> Result<Gonderilen, String> {
    let c = chat_of(&state)?;
    let bytes = ham_veri(&request)?;
    if bytes.len() as u64 > chat::MAX_FILE {
        return Err("Görsel çok büyük".into());
    }
    let ad = request
        .headers()
        .get("ad")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "yapistirilan.png".into());
    let dir = gonderilen(&state);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let path = dir.join(format!("{t}-{}", chat::safe_name(&ad)));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(dosyalari_gonder(&c, &[path], !state.bilgili.load(Ordering::Relaxed)))
}

/// `encodeURIComponent` ile kodlanmış metni çözer.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[tauri::command]
async fn dosya_indir(state: State<'_, AppState>, id: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    blocking(android::depo_izni).await?;
    chat_of(&state)?.download(parse_id(&id)?)
}

#[tauri::command]
async fn dosya_iptal(state: State<'_, AppState>, id: String) -> Result<(), String> {
    chat_of(&state)?.cancel(parse_id(&id)?);
    Ok(())
}

/// Görselin baytları (sohbette göstermek için).
#[tauri::command]
async fn dosya_bayt(app: AppHandle, id: String) -> Result<tauri::ipc::Response, String> {
    blocking(move || {
        let c = chat_of(&app.state::<AppState>())?;
        let p = c.file_path(parse_id(&id)?).ok_or("Dosya henüz hazır değil")?;
        let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
        if meta.len() > 64 << 20 {
            return Err("Görsel önizleme için çok büyük".into());
        }
        Ok(tauri::ipc::Response::new(std::fs::read(&p).map_err(|e| e.to_string())?))
    })
    .await
}

/// Çalıştırılabilir dosyalar asla doğrudan açılmaz, yalnızca klasörde gösterilir.
fn tehlikeli(p: &std::path::Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    [
        "exe", "msi", "bat", "cmd", "com", "scr", "pif", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta",
        "lnk", "reg", "jar", "cpl", "msc", "dll", "sys", "appx", "msix", "url", "iso", "img", "vhd", "vhdx",
        // Linux
        "sh", "bash", "zsh", "desktop", "appimage", "run", "bin", "deb", "rpm", "py", "pl", "so", "elf", "flatpakref",
        // Android
        "apk", "apks", "xapk", "apkm",
    ]
    .contains(&ext.as_str())
}

/// Dosyayı varsayılan programla açar (`klasor` = true ya da çalıştırılabilirse: klasörde gösterir).
#[tauri::command]
async fn dosya_ac(state: State<'_, AppState>, id: String, klasor: bool) -> Result<(), String> {
    let c = chat_of(&state)?;
    let p = c.file_path(parse_id(&id)?).ok_or("Dosya henüz inmedi")?;
    if klasor || tehlikeli(&p) {
        return klasorde_goster(&p);
    }
    sistemde_ac(&p)
}

/// Dosyayı dosya yöneticisinde seçili gösterir.
#[cfg(windows)]
fn klasorde_goster(p: &std::path::Path) -> Result<(), String> {
    let c = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn().map_err(|e| e.to_string())?;
    bekle_arkada(c);
    Ok(())
}

/// İnen dosyaların klasörünü telefonun dosya uygulamasında açar.
#[cfg(target_os = "android")]
fn klasorde_goster(_: &std::path::Path) -> Result<(), String> {
    android::cagir("klasor_ac", serde_json::json!({})).map(drop)
}

/// Dosyayı dosya yöneticisinde seçili gösterir (freedesktop FileManager1); olmazsa klasörünü açar.
#[cfg(target_os = "linux")]
fn klasorde_goster(p: &std::path::Path) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &b in p.as_os_str().as_bytes() {
        // Virgül dbus-send'de dizi ayırıcısıdır: o da kodlanır.
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    let gosterdi = sistem_komutu("dbus-send")
        .args(["--session", "--print-reply", "--reply-timeout=3000", "--dest=org.freedesktop.FileManager1", "--type=method_call"])
        .args(["/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
        .arg(format!("array:string:{uri}"))
        .arg("string:")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if gosterdi {
        return Ok(());
    }
    sistemde_ac(p.parent().unwrap_or(p))
}

/// Adresi ya da dosyayı telefonun varsayılan uygulamasıyla açar.
#[cfg(target_os = "android")]
pub(crate) fn sistemde_ac(hedef: impl AsRef<std::ffi::OsStr>) -> Result<(), String> {
    let h = hedef.as_ref().to_string_lossy();
    let r = if h.starts_with("https://") { android::cagir("adres_ac", serde_json::json!({ "adres": h })) } else { android::cagir("dosya_ac", serde_json::json!({ "yol": h })) };
    r.map(drop).map_err(|_| "Bunu açabilecek bir uygulama bulunamadı".into())
}

/// Adresi ya da dosyayı sistemin varsayılan programıyla açar.
#[cfg(desktop)]
pub(crate) fn sistemde_ac(hedef: impl AsRef<std::ffi::OsStr>) -> Result<(), String> {
    #[cfg(windows)]
    let mut c = std::process::Command::new("explorer");
    #[cfg(not(windows))]
    let mut c = sistem_komutu("xdg-open");
    bekle_arkada(c.arg(hedef).spawn().map_err(|e| e.to_string())?);
    Ok(())
}

/// Başlatılan programın bitişini arkada bekler (Linux'ta beklenmeyen süreç "zombi" olarak kalır).
#[cfg(desktop)]
fn bekle_arkada(mut c: std::process::Child) {
    std::thread::spawn(move || {
        let _ = c.wait();
    });
}

/// Sistemin bir programı. AppImage içinden çalışırken paketin kendi klasörleri (kütüphaneler, GTK modülleri)
/// o programa geçmesin: yoksa tarayıcı, curl ya da dosya yöneticisi yanlış kütüphaneyle açılıp çökebilir.
/// Windows'ta düz bir `Command::new`'dur.
#[cfg(desktop)]
pub(crate) fn sistem_komutu(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(program);
    #[cfg(target_os = "linux")]
    if let Some(kok) = std::env::var_os("APPDIR").filter(|_| std::env::var_os("APPIMAGE").is_some()) {
        let kok = kok.to_string_lossy().into_owned();
        for (ad, deger) in std::env::vars_os() {
            let deger = deger.to_string_lossy();
            if kok.len() < 2 || !deger.contains(&kok) {
                continue;
            }
            let kalan: Vec<&str> = deger.split(':').filter(|p| !p.is_empty() && !p.starts_with(&kok)).collect();
            if kalan.is_empty() {
                c.env_remove(&ad);
            } else {
                c.env(&ad, kalan.join(":"));
            }
        }
    }
    c
}

#[tauri::command]
fn efektler() -> Vec<Efekt> {
    Preset::ALL.iter().map(|p| Efekt { id: p.id(), ad: p.name(), simge: p.icon() }).collect()
}

/// Ses efektini değiştirir (görüşme ve deneme sırasında anında uygulanır).
#[tauri::command]
async fn ses_efekti(app: AppHandle, efekt: String, perde: f32, tini: f32) -> Result<(), String> {
    blocking(move || {
        let ai = aises::bul(&app, Some(&efekt));
        let st = app.state::<AppState>();
        let g = st.inner.lock().unwrap();
        for e in [&g.engine, &g.deneme].into_iter().flatten() {
            // AI sesi açıkken efekt ayarı kullanılmaz; kapanırken önce yeni efekt hazır olsun (arada gerçek ses sızmasın).
            if ai.is_none() {
                e.set_voice(ses_ayari(Some(&efekt), perde, tini));
            }
            e.set_ai(ai.clone());
        }
        Ok(())
    })
    .await
}

/// Görüşme sürerken ses ayarları: mikrofon, hoparlör, ses kalitesi, gürültü bastırma, otomatik yükseltme.
/// Yalnızca değişen cihaz yeniden açılır. (Yankı engelleme görüşme başında kurulur.)
#[tauri::command]
async fn ses_canli(app: AppHandle, ayarlar: Ayarlar) -> Result<(), String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let g = st.inner.lock().unwrap();
        if let Some(e) = &g.engine {
            let bos = |s: Option<String>| s.filter(|s| !s.is_empty());
            e.set_cihaz(bos(ayarlar.giris), bos(ayarlar.cikis));
            e.set_ses(mokoko::engine::CanliSes { bitrate_kbps: ayarlar.bitrate, denoise: ayarlar.gurultu, agc: ayarlar.agc });
        }
        Ok(())
    })
    .await
}

/// "Sesimi dene": kendi sesini ağ yığınının tamamından (efektiyle birlikte) geçirip geri dinletir.
#[tauri::command]
async fn dene(app: AppHandle, baslat: bool, ayarlar: Option<Ayarlar>) -> Result<bool, String> {
    blocking(move || {
        let st = app.state::<AppState>();
        let eski = st.inner.lock().unwrap().deneme.take();
        if let Some(e) = eski {
            e.stop();
        }
        if !baslat {
            #[cfg(target_os = "android")]
            if st.inner.lock().unwrap().engine.is_none() {
                android::gorusme_bitti();
            }
            return Ok(false);
        }
        if st.inner.lock().unwrap().engine.is_some() {
            return Err("Görüşme sürerken deneme yapılamaz".into());
        }
        let a = ayarlar.ok_or("Ayarlar eksik")?;
        let socket = engine::bind_socket(Some(0), false)?;
        let port = socket.local_addr().map_err(|e| e.to_string())?.port();
        let cfg = Config {
            jitter_ms: 40,
            denoise: a.gurultu,
            agc: a.agc,
            volume: a.ses.clamp(0.0, 4.0),
            input_device: a.giris.clone().filter(|s| !s.is_empty()),
            output_device: a.cikis.clone().filter(|s| !s.is_empty()),
            echo_test: true,
            voice: ses_ayari(a.efekt.as_deref(), a.perde, a.tini),
            ai: aises::bul(&app, a.efekt.as_deref()),
            ..Config::default()
        };
        let peer = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let session = Session { name: String::new(), security: Security::Plain, targets: vec![peer] };
        let eng = motor_ac(&app, metin(["Sesini deniyorsun", "Testing your voice", "Du testest deine Stimme", "Проверка голоса", "正在试听你的声音"]), || {
            Engine::start(socket, session, cfg, Arc::new(|_| {}))
        })?;
        st.inner.lock().unwrap().deneme = Some(Arc::new(eng));
        Ok(true)
    })
    .await
}

#[tauri::command]
async fn panoya_kopyala(metin: String) -> bool {
    #[cfg(target_os = "android")]
    return blocking(move || android::cagir("pano", serde_json::json!({ "metin": metin }))).await.is_ok();
    #[cfg(windows)]
    {
        use std::io::Write;
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(mut child) = Command::new("clip")
            .stdin(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(metin.as_bytes());
            }
            return child.wait().map(|s| s.success()).unwrap_or(false);
        }
        false
    }
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        use std::process::Stdio;
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let adaylar: [(&str, &[&str]); 3] = [("wl-copy", &[]), ("xclip", &["-selection", "clipboard"]), ("xsel", &["--clipboard", "--input"])];
        for (p, a) in adaylar {
            if p == "wl-copy" && !wayland {
                continue;
            }
            let Ok(mut child) = sistem_komutu(p).args(a).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { continue };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(metin.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return true;
            }
        }
        false
    }
}

/// Önceki bir Ghost görüşmesi düzgün kapanmadıysa (çökme, elektrik kesintisi) kalan geçici klasörler.
fn eski_izleri_sil() {
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if ["g50-ghost-", "g50-ozel-", "g50-tor-"].iter().any(|b| n.starts_with(b)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join("Ghost50cr4735").join("gonderilen"));
    #[cfg(target_os = "android")]
    for k in ["secilen", "guncelleme"] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(k));
    }
    guncelle::artiklari_sil();
    #[cfg(windows)]
    kurulum::surumu_yaz();
}

// ── Sistem tepsisi: pencere kapatılınca uygulama arka planda çalışmaya devam eder ──

const GITHUB: &str = "https://github.com/50cr4735/ghost-of-50cr4735";
#[cfg(desktop)]
const T_GOSTER: [&str; 5] = ["Göster", "Show", "Anzeigen", "Показать", "显示"];
#[cfg(desktop)]
const T_CIKIS: [&str; 5] = ["Çıkış", "Quit", "Beenden", "Выход", "退出"];

#[cfg(desktop)]
/// Tepsi simgesi kurulduysa true: ancak o zaman pencereyi kapatmak gizlemek olur
/// (simge yoksa pencere gizlenirse uygulamaya geri dönülemezdi).
static TEPSI_VAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(desktop)]
/// Simge gerçekten görünebilir mi? Linux'ta simge, masaüstünde tepsi alanı olmasa da (ör. eklentisiz GNOME)
/// hatasız kurulur; alanın olup olmadığını StatusNotifierWatcher adı söyler.
fn tepsi_var() -> bool {
    if !TEPSI_VAR.load(std::sync::atomic::Ordering::SeqCst) {
        return false;
    }
    #[cfg(windows)]
    return true;
    #[cfg(not(windows))]
    sistem_komutu("dbus-send")
        .args(["--session", "--print-reply", "--reply-timeout=1000", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus"])
        .args(["org.freedesktop.DBus.NameHasOwner", "string:org.kde.StatusNotifierWatcher"])
        .output()
        .map_or(true, |o| !o.status.success() || String::from_utf8_lossy(&o.stdout).contains("boolean true"))
}

/// "Çıkış" seçildi: artık kapatma isteği engellenmez.
static CIKILIYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tepsi menüsünün öğeleri (dil değişince yazıları güncellenir).
#[cfg(desktop)]
struct Tepsi {
    goster: tauri::menu::MenuItem<tauri::Wry>,
    cikis: tauri::menu::MenuItem<tauri::Wry>,
}

/// Android'de ekranı kullanıcı açar (bildirime ya da simgeye dokunarak): yapılacak bir şey yok.
#[cfg(target_os = "android")]
fn pencereyi_goster(_: &AppHandle) {}

#[cfg(desktop)]
fn pencereyi_goster(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(windows)]
        uyku::gosteriliyor(&w);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        // WebView2 gizlenip gösterilince sayfaya haber vermez: giriş müziği ve yoklama bunu bilsin.
        let _ = w.emit("pencere-gorunur", true);
        ekip::tepsi_yazisi(app, false);
    }
}

fn cik(app: &AppHandle) {
    CIKILIYOR.store(true, std::sync::atomic::Ordering::SeqCst);
    programi_kapat(app);
}

#[cfg(desktop)]
fn tepsi_kur(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let goster = MenuItem::with_id(app, "goster", metin(T_GOSTER), true, None::<&str>)?;
    let cikis = MenuItem::with_id(app, "cikis", metin(T_CIKIS), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&goster, &PredefinedMenuItem::separator(app)?, &cikis])?;
    let mut b = TrayIconBuilder::with_id("ana")
        .tooltip("Ghost of 50cr4735")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "goster" => pencereyi_goster(app),
            "cikis" => cik(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                pencereyi_goster(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    app.manage(Tepsi { goster, cikis });
    TEPSI_VAR.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

/// Giriş ekranındaki GitHub bağlantısı: projenin sayfasını varsayılan tarayıcıda açar (adres sabittir).
#[tauri::command]
fn github_ac() -> Result<(), String> {
    sistemde_ac(GITHUB)
}

/// Sponsor parşömenindeki bağlantılar. Adresler burada sabittir: arayüz yalnızca hangisini açacağını söyler.
const SPONSOR_ADRES: &[(&str, &str)] = &[
    ("altin", "https://www.instagram.com/gul.hali/"),
    ("gumus", "https://steamcommunity.com/profiles/76561198594984961"),
    ("bronz", "https://github.com/50cr4735"),
    ("hepsi", "https://github.com/50cr4735/ghost-of-50cr4735/blob/main/SPONSORS.md"),
    ("iletisim", "https://github.com/50cr4735/ghost-of-50cr4735/issues"),
    ("github", "https://github.com/50cr4735"),
];

/// Sponsor ve iletişim bağlantıları. Kademe bağlantıları imzalı sponsor listesinden gelir (bkz. `sponsor.rs`);
/// liste hiç alınamadıysa buradaki gömülü bağlantılar kullanılır. Arayüz adres veremez, yalnızca hangisi olduğunu söyler.
#[tauri::command]
fn sponsor_ac(hedef: String) -> Result<(), String> {
    let adres = match sponsor::baglanti(&hedef) {
        Some(Some(u)) if sponsor::KADEMELER.contains(&hedef.as_str()) => u,
        Some(None) if sponsor::KADEMELER.contains(&hedef.as_str()) => return Err("Bilinmeyen bağlantı".into()),
        _ => SPONSOR_ADRES.iter().find(|(k, _)| *k == hedef).ok_or("Bilinmeyen bağlantı")?.1.to_string(),
    };
    if sponsor::site(&adres).is_none() {
        return Err("Bilinmeyen bağlantı".into());
    }
    sistemde_ac(adres)
}

/// Tek kopya: aynı anda yalnızca bir uygulama çalışır. İkinci kez açılınca ilkine
/// "pencereni göster" denir ve ikincisi kapanır. `--coklu` ile çalıştırılırsa bu atlanır.
#[cfg(windows)]
mod tek {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};

    pub struct Olay(HANDLE);
    // Olay tutamacı süreç boyunca açık kalır; iş parçacıkları arasında paylaşılabilir.
    unsafe impl Send for Olay {}

    pub enum Durum {
        /// İlk kopya bu: olay gelince pencereyi göster.
        Ilk(Olay),
        /// Başka kopya zaten açık; ona haber verildi.
        Ikinci,
    }

    /// Güncellemeden sonra: eski sürüm kapanana kadar (en fazla 15 sn) bekler.
    pub fn surec_bitsin(pid: u32) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        if let Ok(h) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
            unsafe {
                WaitForSingleObject(h, 15_000);
                let _ = CloseHandle(h);
            }
        }
    }

    /// `goster`: açık olan kopya penceresini göstersin (Windows ile başlarken gerekmez).
    pub fn baslat(goster: bool) -> Option<Durum> {
        // Oturuma özel (Local\) adlı olay: aynı kullanıcının ikinci kopyası bunu açar ve tetikler.
        let h = unsafe { CreateEventW(None, false, false, w!("Local\\Ghost50cr4735-goster")) }.ok()?;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            if goster {
                let _ = unsafe { SetEvent(h) };
            }
            return Some(Durum::Ikinci);
        }
        Some(Durum::Ilk(Olay(h)))
    }

    impl Olay {
        /// Biri uygulamayı yeniden açana kadar bekler.
        pub fn bekle(&self) -> bool {
            let r = unsafe { WaitForSingleObject(self.0, INFINITE) };
            r == WAIT_OBJECT_0
        }
    }
}

/// Tek kopya (Linux): kullanıcıya özel bir Unix soketi. İlk kopya dinler; ikinci kopya bağlanıp "goster" der.
#[cfg(target_os = "linux")]
mod tek {
    use std::io::{Read, Write};
    use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
    use std::time::Duration;

    pub struct Olay(UnixListener);

    pub enum Durum {
        Ilk(Olay),
        Ikinci,
    }

    /// `$XDG_RUNTIME_DIR` yalnızca kullanıcının kendisine açıktır; yoksa kullanıcı numarasıyla adlandırılmış soyut soket.
    fn adres() -> std::io::Result<(SocketAddr, Option<std::path::PathBuf>)> {
        if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).filter(|d| d.is_dir()) {
            let yol = d.join("ghost50cr4735.sock");
            return Ok((SocketAddr::from_pathname(&yol)?, Some(yol)));
        }
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
        Ok((SocketAddr::from_abstract_name(format!("Ghost50cr4735-goster-{uid}"))?, None))
    }

    /// Güncellemeden sonra: eski sürüm kapanana kadar (en fazla 15 sn) bekler.
    pub fn surec_bitsin(pid: u32) {
        let p = std::path::PathBuf::from(format!("/proc/{pid}"));
        for _ in 0..150 {
            if !p.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn haber_ver(a: &SocketAddr, goster: bool) -> bool {
        let Ok(mut s) = UnixStream::connect_addr(a) else { return false };
        if goster {
            let _ = s.write_all(b"goster");
        }
        true
    }

    pub fn baslat(goster: bool) -> Option<Durum> {
        let (a, yol) = adres().ok()?;
        for _ in 0..2 {
            match UnixListener::bind_addr(&a) {
                Ok(l) => return Some(Durum::Ilk(Olay(l))),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                    if haber_ver(&a, goster) {
                        return Some(Durum::Ikinci);
                    }
                    // Önceki kopya çöktü, soket dosyası kaldı: silip yeniden dene.
                    std::fs::remove_file(yol.as_ref()?).ok()?;
                }
                Err(_) => return None,
            }
        }
        None
    }

    impl Olay {
        /// Biri uygulamayı yeniden açana kadar bekler.
        pub fn bekle(&self) -> bool {
            loop {
                let Ok((mut s, _)) = self.0.accept() else { return false };
                let mut b = [0u8; 6];
                let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                if s.read_exact(&mut b).is_ok() && &b == b"goster" {
                    return true;
                }
            }
        }
    }
}

/// Ağ değişti (Wi-Fi ↔ mobil veri): bağlantılar yeni ağdan yeniden kurulur, süren görüşme yeni adresle sürer.
#[cfg(target_os = "android")]
fn ag_degisti(app: &AppHandle) {
    use tauri::Emitter;
    mokoko::signal::ag_degisti();
    let st = app.state::<AppState>();
    let mut g = st.inner.lock().unwrap();
    match &g.engine {
        Some(e) => e.ag_degisti(),
        None => {
            // Hazırlanan bağlantı kodu eski ağın adresiydi: sayfa yenisini ister.
            g.prepared = None;
            drop(g);
            let _ = app.emit_to("main", "ag-degisti", ());
        }
    }
}

fn baglam() -> tauri::Context {
    tauri::generate_context!()
}

/// Uygulama: bilgisayarda `main`, Android'de Kotlin çağırır; kapanana kadar dönmez.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn calis() {
    // Her şeyden önce: RVC kitaplıkları veri göndermesin (henüz başka iş parçacığı yok).
    #[cfg(desktop)]
    mokoko::rvc::telemetri_kapat();
    let baglam = baglam();
    let kimlik = baglam.config().identifier.clone();
    #[cfg(desktop)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|a| a == "--temizle") {
            return veri::temizle_sonra(&kimlik, &args[1..]);
        }
        // Kaldırıcı, kullanıcı "bilgilerim de silinsin" derse çağırır.
        #[cfg(windows)]
        if args.first().is_some_and(|a| a == "--bilgileri-sil") {
            std::process::exit(veri::bilgileri_sil(&kimlik).min(1) as i32);
        }
    }
    // Güncelleme sonrası açılış: önce eski sürümün kapanmasını bekle.
    #[cfg(desktop)]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(pid) = args.iter().position(|a| a == "--bekle").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()) {
            tek::surec_bitsin(pid);
        }
    }
    // Windows ile birlikte başladı: pencere açılmaz, uygulama tepside bekler.
    let arka = cfg!(desktop) && std::env::args().any(|a| a == "--arka");
    // WebKitGTK'nın videoları (açılış, sohbetteki videolar) NVIDIA'nın çözücüsünü seçmesin: pencereler ekran kartı olmadan
    // çizildiğinden görüntüyü ekran kartından geri kopyalaması gerekir. Kullanıcının kendi ayarı sonda: o geçerlidir.
    #[cfg(target_os = "linux")]
    {
        let s = "nvh264dec:32,nvh264sldec:32,nvh265dec:32,nvh265sldec:32,libde265dec:NONE";
        let ek = std::env::var("GST_PLUGIN_FEATURE_RANK").map(|e| format!(",{e}")).unwrap_or_default();
        std::env::set_var("GST_PLUGIN_FEATURE_RANK", format!("{s}{ek}"));
    }
    #[cfg(desktop)]
    let tek = if std::env::args().any(|a| a == "--coklu") { None } else { tek::baslat(!arka) };
    #[cfg(desktop)]
    let tek = match tek {
        Some(tek::Durum::Ikinci) => return, // zaten açık: o pencere öne geldi
        Some(tek::Durum::Ilk(o)) => Some(o),
        None => None,
    };
    #[cfg(desktop)]
    guncelle::eski_adi_duzelt();
    std::thread::spawn(eski_izleri_sil);
    let mut bas = veri::baslat(&kimlik);
    if arka {
        bas += "window.GOS_ARKA=true;";
    }
    // Linux'ta ve Android'de bazı yazılar ve ayarlar başkadır.
    #[cfg(target_os = "linux")]
    {
        bas += "window.GOS_LINUX=true;";
    }
    #[cfg(target_os = "android")]
    {
        bas += "window.GOS_ANDROID=true;document.documentElement?.classList.add('android');"; // ilk çizim de telefona göre olsun
        bas += &android::sayfa_betigi();
    }
    #[cfg(target_os = "linux")]
    cizim::kur();
    tauri::Builder::default()
        .append_invoke_initialization_script(bas)
        .manage(AppState::default())
        .setup(move |app| {
            destek::temizle(app.handle());
            #[cfg(target_os = "android")]
            {
                let h = app.handle().clone();
                std::thread::spawn(move || android::baslat(&h)); // Kotlin'i bekler
                android::sayfa_aciliyor(app.handle());
                ekip::baslat(app.handle());
                anlik::baslat(app.handle());
            }
            #[cfg(desktop)]
            {
                if let Err(e) = tepsi_kur(app.handle()) {
                    eprintln!("Tepsi simgesi kurulamadı: {e}");
                }
                ekip::baslat(app.handle());
                anlik::baslat(app.handle());
                // Tepsi simgesi yoksa gizli pencereye dönülemezdi: o zaman yine gösterilir.
                if arka && TEPSI_VAR.load(std::sync::atomic::Ordering::SeqCst) {
                    #[cfg(windows)]
                    uyku::arkada_basladi(app.handle());
                    // Oturum açılırken tepsi alanı GOS'tan sonra hazır olabilir: bir süre bekle, hiç gelmezse pencereyi göster.
                    #[cfg(not(windows))]
                    {
                        let h = app.handle().clone();
                        std::thread::spawn(move || {
                            for _ in 0..20 {
                                if tepsi_var() {
                                    return;
                                }
                                std::thread::sleep(std::time::Duration::from_secs(1));
                            }
                            pencereyi_goster(&h);
                        });
                    }
                } else {
                    pencereyi_goster(app.handle());
                }
                if let Some(o) = tek {
                    let h = app.handle().clone();
                    std::thread::spawn(move || {
                        while o.bekle() {
                            pencereyi_goster(&h);
                        }
                    });
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            dil_ayarla,
            hazirla,
            cihazlar,
            baglan,
            odaya_katil,
            oda_yonet,
            kisi_ses,
            gorselim,
            #[cfg(target_os = "linux")]
            webp_yap,
            kisi_gorsel,
            sohbet,
            mesaj_gonder,
            temizle_ayarla,
            dosya_sec_gonder,
            dosya_gonder,
            gorsel_yapistir,
            dosya_indir,
            dosya_iptal,
            dosya_bayt,
            dosya_ac,
            durum,
            sustur,
            ses_duzeyi,
            bitir,
            efektler,
            ses_efekti,
            ses_canli,
            yazisma::yazisma_oku,
            yazisma::yazisma_yaz,
            yazisma::yazisma_cikartma,
            yazisma::yazisma_cikartmam,
            yazisma::yazisma_tepki,
            yazisma::yazisma_gorunen,
            yazisma::yazisma_sil,
            yazisma::ekip_sessiz,
            yazisma::cikartma_bayt,
            yazisma::cikartma_cal,
            yazisma::cikartmalarim,
            yazisma::cikartma_yap,
            #[cfg(target_os = "linux")]
            yazisma::cikartma_video,
            #[cfg(target_os = "linux")]
            yazisma::cikartma_kareler,
            #[cfg(target_os = "linux")]
            yazisma::cikartma_video_birak,
            yazisma::cikartma_al,
            yazisma::cikartma_sil,
            yazisma::sesli_basla,
            yazisma::sesli_kayit,
            yazisma::sesli_bitir,
            yazisma::sesli_gonder,
            yazisma::sesli_cal,
            yazisma::sesli_kumanda,
            yazisma::sesli_durum,
            yazisma::hat_kisi_kaydet,
            yazisma::hat_kisi_sil,
            aises::ai_sesler,
            aises::ai_ekle,
            aises::ai_sil,
            aises::ai_resim,
            aises::ai_perde,
            destek::rvc_durum,
            destek::rvc_kur,
            destek::rvc_kaldir,
            aises::ai_sayfa,
            dene,
            panoya_kopyala,
            github_ac,
            muzik::muzik,
            sesler::ses_cal,
            sesler::ses_ayar,
            sesler::sohbet_gorunuyor,
            guncelle::surum,
            guncelle::guncelleme_denetle,
            #[cfg(desktop)]
            guncelle::guncelleme_ilerleme,
            guncelle::guncelleme_sayfasi,
            guncelle::guncelle,
            yayin::ekranlar,
            yayin::yayin_baslat,
            yayin::yayin_durdur,
            yayin::yayin_ac,
            yayin::yayin_izle,
            yayin::yayin_kare,
            yayin::yayin_gizli,
            yayin::yayin_anahtar,
            yayin::yayin_cozer,
            yayin::yayin_ust,
            yayin::yayin_bilgi,
            yayin::yayin_kapat,
            kamera::kamera_listesi,
            kamera::kamera_ac,
            kamera::kamera_pencere,
            kamera::kamera_basla,
            #[cfg(target_os = "linux")]
            kamera::kamera_yerler,
            kamera::kamera_durum,
            kamera::kamera_kare,
            kamera::kamera_anahtar,
            kamera::kamera_iste,
            kamera::kamera_yetmiyor,
            kamera::kamera_gizli,
            kamera::kamera_kapat,
            anlik::kisayol_ayarla,
            anlik::kisayol_tus,
            anlik::kisayollar,
            anlik::anlik_onizleme,
            anlik::anlik_sec,
            #[cfg(target_os = "android")]
            anlik::anlik_durum,
            #[cfg(target_os = "android")]
            anlik::anlik_kayit,
            yayin::yayin_ses,
            ekip_gir,
            hat_ara,
            hat_gir,
            sponsor_ac,
            sponsor::sponsorlar,
            ekip::hat_rahatsiz,
            ekip::hat_al,
            ekip::hat_paylasildi,
            ekip::hat_goruldu,
            ekip::hat_foto,
            ekip::hat_gecmis_sil,
            ekip::ekip_durum,
            ekip::ekip_kur,
            ekip::ekip_katil,
            ekip::ekip_ayril,
            ekip::ekip_kod,
            ekip::ekip_ben,
            ekip::ekip_gorselim,
            ekip::ekip_gorsel,
            ekip::ekip_cal,
            ekip::ekip_iptal,
            ekip::ekip_cevapsiz_sil,
            ekip::ekip_ghost,
            ekip::cagri_yanit,
            ekip::cagri_kapat,
            otobaslat::otomatik_baslat,
            gecmis::gecmis_oku,
            gecmis::gecmis_liste,
            gecmis::gecmis_sil,
            gecmis::gecmis_temizle,
            gecmis::gecmis_dosya_bayt,
            gecmis::gecmis_dosya_kaydet,
            veri::veri_yaz,
            veri::veri_eski,
            veri::veri_durum,
            veri::gecmis_ayar,
            veri::veri_disa_aktar,
            veri::veri_sec,
            veri::veri_ice_aktar,
            veri::veri_yok_et,
            #[cfg(target_os = "android")]
            android::android_hazir,
            #[cfg(target_os = "android")]
            android::android_durum,
            #[cfg(target_os = "android")]
            android::android_gorusme,
            #[cfg(target_os = "android")]
            android::android_yazisma,
            #[cfg(target_os = "android")]
            android::android_arka,
            #[cfg(target_os = "android")]
            android::android_pil,
            #[cfg(target_os = "android")]
            android::android_bir_kez,
            #[cfg(target_os = "android")]
            android::android_ayar,
            #[cfg(target_os = "android")]
            android::android_hoparlor
        ])
        .on_window_event(|w, e| {
            // Ana pencere kapatılınca gizlenir; görüşme ve uygulama tepside sürer ("Çıkış" ile kapanır).
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" && !CIKILIYOR.load(std::sync::atomic::Ordering::SeqCst) && tepsi_var() {
                    api.prevent_close();
                    let _ = w.hide();
                    let _ = w.emit("pencere-gorunur", false);
                    #[cfg(windows)]
                    uyku::gizlendi(w.app_handle());
                }
            }
            // Simge durumundaki ana pencerenin sayfası uyutulur (WebView2 bunu kendisi yapmaz, çizmeyi sürdürür)
            #[cfg(windows)]
            if let tauri::WindowEvent::Resized(_) = e {
                if let Some(ww) = w.app_handle().get_webview_window(w.label()) {
                    let kucuk = w.is_minimized().unwrap_or(false);
                    if w.label() == "main" {
                        uyku::kucultuldu(&ww, kucuk);
                    } else if w.label().starts_with("yayin-") || w.label() == kamera::ETIKET {
                        uyku::izleyici_kucultuldu(&ww, kucuk);
                    }
                }
            }
            if let tauri::WindowEvent::Destroyed = e {
                if w.label().starts_with("yayin-") {
                    yayin::birak(w.app_handle(), w.label());
                } else if w.label() == kamera::ETIKET {
                    kamera::birak(w.app_handle());
                } else if w.label() == "main" {
                    // Android: ekran son uygulamalardan silinse de görüşme ve çağrı bekleme arka plan hizmetiyle sürer.
                    #[cfg(target_os = "android")]
                    if android::yasasin() {
                        return;
                    }
                    programi_kapat(w.app_handle());
                }
            }
        })
        .build(baglam)
        .expect("Ghost of 50cr4735 başlatılamadı")
        .run(|_app, _olay| {
            #[cfg(target_os = "android")]
            match _olay {
                // Süreç hizmetle yaşarken: ekran kapandı diye çıkılmaz, yeniden açılınca sayfa ona bağlanır.
                tauri::RunEvent::ExitRequested { api, code: None, .. } if android::yasasin() => api.prevent_exit(),
                tauri::RunEvent::ActivityRequested { activity_id, activity_name } if activity_name.ends_with("MainActivity") => {
                    android::ekran_acildi(_app, activity_id);
                }
                tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } if label == "main" => {
                    android::ekran_kapandi(_app);
                }
                _ => {}
            }
        });
}
