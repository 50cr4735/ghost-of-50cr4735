//! Ekipler, uygulama tarafı: çalma penceresi ve zil, arayüz komutları. Bilgiler `veri` ile şifreli saklanır.
//!
//! Her şey Rust'ta yürür: pencere tepsideyken sayfa uyur ama çağrı yine çalar. Arayüze yalnızca "bir şey değişti"
//! denir (`ekip` olayı); o da `ekip_durum` ile son durumu alır.

use crate::{blocking, yazisma};
#[cfg(desktop)]
use crate::metin;
use mokoko::cue::Cue;
use mokoko::ekip::{AramaDurum, EkipDurum, Ekipler, GelenBilgi, Kayit, Olay};
use mokoko::gecmis::Satir;
use mokoko::hat::{self, Hat, HatDurum};
use serde::{Deserialize, Serialize};
#[cfg(desktop)]
use std::sync::atomic::AtomicU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::ipc::{Request, Response};
use tauri::{AppHandle, Emitter, Manager};
#[cfg(desktop)]
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Veri dosyasında ekiplerle ilgili bölüm (bkz. `veri`)
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Dosya {
    #[serde(default)]
    pub ad: String,
    #[serde(default)]
    pub rahatsiz: bool,
    /// Ekipte görünen küçük görsel (WebP)
    #[serde(default)]
    pub gorsel: Vec<u8>,
    #[serde(default)]
    pub ekipler: Vec<Kayit>,
    /// Doğrudan arama: kimlik anahtarı, rahatsız etme, son aramalar
    #[serde(default)]
    pub hat: hat::Kayit,
}

#[derive(Serialize, Clone, Default)]
struct Bildirim {
    /// "katildi" | "ayrildi" | "mesaj" (doğrudan) | "ekip-mesaj"
    tur: &'static str,
    ad: String,
    ekip: String,
    /// Mesajın başı; sesli mesaj ve çıkartmada boş (`ne`: "ses" | "cikartma")
    metin: String,
    ne: &'static str,
    /// Yazan kişinin ya da ekibin kimliği
    kim: String,
}

pub struct Yonetici {
    ekipler: Ekipler,
    hat: Hat,
    /// Açılan doğrudan aramanın odası: arayüz girer
    hat_oda: Mutex<Option<hat::Oda>>,
    /// O arama görüntülüyse: kameramız açılsın mı?
    hat_goruntu: Mutex<Option<bool>>,
    /// Ad, rahatsız etme ve görsel (ekiplerin kendisi `ekipler`'dedir). Dosya bu kilit altında yazılır.
    tercih: Mutex<Dosya>,
    /// Ghost modu: ekip bağlantısı kapalı kalır
    ghost: AtomicBool,
    baglanti: Mutex<()>,
    /// Kabul edilen çağrının ekibi: arayüz görüşmeye girer
    girilecek: Mutex<Option<String>>,
    bildirim: Mutex<Vec<Bildirim>>,
    /// Açık çalma penceresi
    pencere: Mutex<Option<String>>,
}

/// Android'de ekrandan bağımsız: telefon açılınca ekran olmadan kurulur, uygulama açılınca o kullanılır.
#[cfg(target_os = "android")]
static KURULU: std::sync::OnceLock<Arc<Yonetici>> = std::sync::OnceLock::new();

fn yonetici(app: &AppHandle) -> Result<Arc<Yonetici>, String> {
    app.try_state::<Arc<Yonetici>>().map(|y| y.inner().clone()).ok_or_else(|| "Ekipler açılamadı".into())
}

/// Doğrudan arama (rehber ve mesajlar için)
pub struct HatTut(Arc<Yonetici>);
impl std::ops::Deref for HatTut {
    type Target = Hat;
    fn deref(&self) -> &Hat {
        &self.0.hat
    }
}
impl HatTut {
    /// Kullanıcının adı
    pub fn ben(&self) -> String {
        self.0.tercih.lock().unwrap().ad.clone()
    }
}
pub fn hat_tut(app: &AppHandle) -> Result<HatTut, String> {
    yonetici(app).map(HatTut)
}

/// Ekipler (sohbetleri için)
pub struct EkipTut(Arc<Yonetici>);
impl std::ops::Deref for EkipTut {
    type Target = Ekipler;
    fn deref(&self) -> &Ekipler {
        &self.0.ekipler
    }
}
pub fn ekip_tut(app: &AppHandle) -> Result<EkipTut, String> {
    yonetici(app).map(EkipTut)
}

pub fn ghostta(app: &AppHandle) -> bool {
    yonetici(app).is_ok_and(|y| y.ghost.load(Ordering::SeqCst))
}

impl Yonetici {
    fn kaydet(&self) {
        let mut t = self.tercih.lock().unwrap();
        t.ekipler = self.ekipler.kayitlar();
        t.hat = self.hat.kayit();
        let sonuc = crate::veri::ekip_yaz(t.clone());
        if let Err(e) = sonuc {
            eprintln!("Ekipler kaydedilemedi: {e}");
        }
    }

    /// Bağlantıyı seçili moda uydurur: Ghost'ta kapalı, Normal'de açık.
    fn baglantiyi_uydur(&self) {
        let _g = self.baglanti.lock().unwrap();
        if self.ghost.load(Ordering::SeqCst) {
            self.ekipler.kes();
            self.hat.normal(false);
        } else {
            self.ekipler.baglan();
            self.hat.normal(true);
        }
        #[cfg(target_os = "android")]
        crate::android::uydur();
    }

    /// Doğru: kabul edildi, arayüz görüşmeye girecek. `kamera`: görüntülü aramada kendi kameramız da açılsın mı
    /// (verilmezse görüntü penceresi hiç açılmaz: kilitli telefon).
    fn yanitla(&self, cagri: &str, ac: bool, kamera: Option<bool>) -> bool {
        if let Some(g) = self.hat.gelen().filter(|g| g.cagri == cagri) {
            let oda = self.hat.yanitla(cagri, ac);
            let kabul = oda.is_some();
            if kabul {
                *self.hat_goruntu.lock().unwrap() = kamera.filter(|_| g.goruntulu);
                *self.hat_oda.lock().unwrap() = oda;
            }
            return kabul;
        }
        let ekip = self.ekipler.yanitla(cagri, ac);
        let kabul = ekip.is_some();
        if kabul {
            *self.girilecek.lock().unwrap() = ekip;
        }
        kabul
    }

    /// Doğrudan mesajlaşılan kişinin fotoğrafı geldi. `kaydet` ile aynı kilitle: o sırada yazılan eski liste onu silmesin.
    fn foto(&self, no: &str, ozet: &str, veri: &[u8]) {
        let _t = self.tercih.lock().unwrap();
        if let Err(e) = crate::veri::foto_koy(no, ozet, veri) {
            eprintln!("Fotoğraf saklanamadı: {e}");
        }
    }

    fn bildir(&self, x: Bildirim) {
        let mut b = self.bildirim.lock().unwrap();
        if b.len() < 20 {
            b.push(x);
        }
    }

    fn zil(&self) {
        let caldiriyor = || {
            self.ekipler.liste().iter().flat_map(|e| &e.uyeler).any(|u| matches!(u.arama, Some(AramaDurum::Araniyor | AramaDurum::Caliyor)))
        };
        crate::sesler::zil(if self.ekipler.gelen().is_some() || self.hat.caliyor() {
            // Android'de telefonun kendi zil sesi ve titreşimi çalar (sessiz moda da o uyar).
            cfg!(desktop).then_some(Cue::Zil)
        } else if caldiriyor() || self.hat.ariyor() {
            Some(Cue::Arama)
        } else {
            None
        });
    }
}

/// Uygulama açılırken: kayıtlı ekipler yüklenir ve (Normal modda) bağlanılır.
pub fn baslat(app: &AppHandle) {
    #[cfg(target_os = "android")]
    let y = ekransiz_baslat();
    #[cfg(desktop)]
    let y = {
        let a = app.clone();
        kur(move |y, o| olay(&a, y, o))
    };
    app.manage(y);
}

/// Ekran (ve Tauri) olmadan: çağrılar ve mesajlar bildirimle gelir. Kuruluysa var olanı verir.
#[cfg(target_os = "android")]
pub fn ekransiz_baslat() -> Arc<Yonetici> {
    KURULU
        .get_or_init(|| {
            kur(|y, o| match crate::android::app() {
                Some(a) => olay(a, y, o),
                None => ekransiz_olay(y, o),
            })
        })
        .clone()
}

/// `olay`ın ekransız karşılığı: haber verilecek sayfa yoktur, açılınca durumu kendisi alır.
#[cfg(target_os = "android")]
fn ekransiz_olay(y: &Yonetici, o: Olay) {
    match o {
        Olay::Kaydet => return y.kaydet(),
        Olay::Calan(g) => cagri_goster(y, &g),
        Olay::CalanBitti { cevapsiz } => {
            let ad = y.pencere.lock().unwrap().take();
            crate::android::cagri_bitti(ad.as_deref().filter(|_| cevapsiz));
        }
        Olay::Yazi { no, ad, i, z, veri } => {
            yazisma::hat_yazi(None, &no, &ad, &i, z, veri);
            crate::android::mesaj(&no, &ad);
        }
        Olay::Sohbet { ekip, ekip_ad, satir, yeni } => {
            if yeni {
                crate::android::ekip_mesaji(&ekip, &ekip_ad, &satir.ad);
            }
            yazisma::ekip_yazi(None, &ekip, &ekip_ad, satir);
        }
        Olay::YaziTepki { no, ad, benim, m, e, an } => yazisma::hat_tepki(None, &no, &ad, benim, m, e, an),
        Olay::SohbetTepki { ekip, ekip_ad, tepki } => yazisma::ekip_tepki(None, &ekip, &ekip_ad, tepki),
        Olay::SohbetEk { ekip, ozet, veri } => yazisma::ekip_ek(None, &ekip, &ozet, &veri),
        Olay::Foto { no, ozet, veri } => y.foto(&no, &ozet, &veri),
        Olay::Iletildi { .. } => yazisma::sakli_temizle(&y.hat),
        Olay::Liste | Olay::Katildi { .. } | Olay::Ayrildi { .. } => {}
    }
    y.zil();
    crate::android::uydur();
}

/// Android'in uyanıklığını belirleyenler (bkz. `android::uydur`)
#[cfg(target_os = "android")]
#[derive(Default)]
pub struct Bekleme {
    /// Çağrı ya da gönderilecek mesaj bekleniyor
    pub var: bool,
    pub caliyor: bool,
    /// Ekipteki durumumuz en geç bu aralıkla yenilenmeli (eski sürüm kullanan üye varsa)
    pub en_uzun: Option<std::time::Duration>,
}

#[cfg(target_os = "android")]
pub fn bekleme() -> Bekleme {
    let Some(y) = KURULU.get() else { return Bekleme::default() };
    Bekleme {
        var: !y.ghost.load(Ordering::SeqCst) && (y.ekipler.bekliyor() || y.hat.bekliyor()),
        caliyor: y.ekipler.calisiyor() || y.hat.calisiyor(),
        en_uzun: y.ekipler.en_uzun_aralik(),
    }
}

/// Telefon arkada bekliyor: ekipler ve hat nabza uyar. `None`: ekrana dönüldü
#[cfg(target_os = "android")]
pub fn arkada(aralik: Option<std::time::Duration>) {
    if let Some(y) = KURULU.get() {
        y.ekipler.arkada(aralik);
        y.hat.arkada(aralik);
    }
}

fn kur(isle: impl Fn(&Yonetici, Olay) + Send + 'static) -> Arc<Yonetici> {
    let mut d = crate::veri::ekip_al();
    let (tx, rx) = mpsc::channel::<Olay>();
    let tx2 = tx.clone();
    let ekipler = Ekipler::new(std::mem::take(&mut d.ekipler), Arc::new(move |o| drop(tx.send(o))));
    let gorsel = (!d.gorsel.is_empty()).then(|| Arc::new(d.gorsel.clone()));
    ekipler.ben(&d.ad, d.rahatsiz);
    ekipler.gorsel(gorsel.clone());
    // İçeriği burada olmayan fotoğraf (sohbetsiz bir yedekten gelen) kişiden yeniden gelsin
    d.hat.fotolar.retain(|no, ozet| crate::veri::foto_var(no, ozet));
    let hat = Hat::new(std::mem::take(&mut d.hat), Arc::new(move |o| drop(tx2.send(o))));
    hat.ben(&d.ad, gorsel);
    let y = Arc::new(Yonetici {
        ekipler,
        hat,
        hat_oda: Mutex::new(None),
        hat_goruntu: Mutex::new(None),
        tercih: Mutex::new(d),
        ghost: AtomicBool::new(false),
        baglanti: Mutex::new(()),
        girilecek: Mutex::new(None),
        bildirim: Mutex::new(vec![]),
        pencere: Mutex::new(None),
    });
    // Biri çalarken öbür yerden gelen çağrı "başka bir çağrıda" yanıtını alır.
    let w = Arc::downgrade(&y);
    y.ekipler.mesgul_ayarla(Arc::new(move || w.upgrade().is_some_and(|y| y.hat.caliyor())));
    let w = Arc::downgrade(&y);
    y.hat.mesgul_ayarla(Arc::new(move || w.upgrade().is_some_and(|y| y.ekipler.caliyor())));
    let y2 = y.clone();
    std::thread::spawn(move || {
        for o in rx {
            isle(&y2, o);
        }
    });
    yazisma::baglan(&y.ekipler, &y.hat);
    let y2 = y.clone();
    std::thread::spawn(move || {
        yazisma::yukle(&y2.ekipler);
        yazisma::sakli_temizle(&y2.hat);
        y2.baglantiyi_uydur();
    });
    y
}

/// Mesaj gelince: yazışması ekranda değilse sesi çalar; sayfa ya da (gizliyse) sistem haber verir.
fn mesaj_haberi(app: &AppHandle, y: &Yonetici, tur: &'static str, kim: &str, ekip: &str, s: &Satir) {
    crate::sesler::cal(Cue::Mesaj);
    if ana_gorunur(app) {
        use mokoko::chat::Ozel;
        let ne = match s.dosya.as_ref().and_then(|d| d.ozel.as_ref()) {
            Some(Ozel::Ses { .. }) => "ses",
            Some(Ozel::Cikartma) => "cikartma",
            None if s.cikartma.is_some() => "cikartma",
            None => "",
        };
        let metin = s.metin.as_deref().filter(|_| ne.is_empty()).unwrap_or_default().chars().take(80).collect();
        return y.bildir(Bildirim { tur, ad: s.ad.clone(), ekip: ekip.into(), metin, ne, kim: kim.into() });
    }
    #[cfg(target_os = "android")]
    if tur == "mesaj" {
        crate::android::mesaj(kim, &s.ad);
    } else {
        crate::android::ekip_mesaji(kim, ekip, &s.ad);
    }
    #[cfg(desktop)]
    tepsi_yazisi_mesaj(app);
}

fn olay(app: &AppHandle, y: &Yonetici, o: Olay) {
    match o {
        Olay::Kaydet => {
            y.kaydet();
            #[cfg(target_os = "android")]
            crate::android::uydur(); // ekip kuruldu, kimlik paylaşıldı…
            return;
        }
        Olay::Liste => {}
        Olay::Katildi { ekip, ad } => y.bildir(Bildirim { tur: "katildi", ad, ekip, ..Default::default() }),
        Olay::Ayrildi { ekip, ad } => y.bildir(Bildirim { tur: "ayrildi", ad, ekip, ..Default::default() }),
        Olay::Calan(g) => pencere_ac(app, y, &g),
        Olay::Yazi { no, ad, i, z, veri } => {
            let s = yazisma::hat_yazi(Some(app), &no, &ad, &i, z, veri);
            if yazisma::gorunuyor(app, "hat", &no) {
                y.hat.okundu(&no);
            } else {
                mesaj_haberi(app, y, "mesaj", &no, "", &s);
            }
        }
        Olay::Sohbet { ekip, ekip_ad, satir, yeni } => {
            yazisma::ekip_yazi(Some(app), &ekip, &ekip_ad, satir.clone());
            if yazisma::gorunuyor(app, "ekip", &ekip) {
                y.ekipler.sohbet_okundu(&ekip);
            } else if yeni {
                mesaj_haberi(app, y, "ekip-mesaj", &ekip, &ekip_ad, &satir);
            }
        }
        Olay::YaziTepki { no, ad, benim, m, e, an } => return yazisma::hat_tepki(Some(app), &no, &ad, benim, m, e, an),
        Olay::SohbetTepki { ekip, ekip_ad, tepki } => return yazisma::ekip_tepki(Some(app), &ekip, &ekip_ad, tepki),
        Olay::SohbetEk { ekip, ozet, veri } => return yazisma::ekip_ek(Some(app), &ekip, &ozet, &veri),
        Olay::Foto { no, ozet, veri } => y.foto(&no, &ozet, &veri),
        Olay::Iletildi { .. } => yazisma::sakli_temizle(&y.hat),
        Olay::CalanBitti { cevapsiz: false } => pencere_kapat(app, y),
        #[cfg(target_os = "android")]
        Olay::CalanBitti { cevapsiz: true } => {
            let ad = y.pencere.lock().unwrap().take();
            crate::android::cagri_bitti(ad.as_deref().filter(|_| !ana_gorunur(app)));
        }
        #[cfg(desktop)]
        Olay::CalanBitti { cevapsiz: true } => {
            if ana_gorunur(app) {
                // Uygulama zaten ekranda: cevapsız çağrı ekip ekranında görünür
                pencere_kapat(app, y);
            } else if let Some(w) = pencere(app, y) {
                let _ = w.set_always_on_top(false);
                let _ = w.eval("window.CAGRI_BITTI=true;window.cevapsiz&&window.cevapsiz()");
            }
            tepsi_yazisi(app, true);
        }
    }
    y.zil();
    #[cfg(target_os = "android")]
    crate::android::uydur();
    haber_ver(app);
}

#[cfg(target_os = "android")]
pub fn ana_gorunur(_: &AppHandle) -> bool {
    crate::android::gorunur()
}

#[cfg(desktop)]
pub fn ana_gorunur(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

/// Arayüze "durumu yeniden al" der. Gizliyken gerek yok: gösterilince kendisi alır.
fn haber_ver(app: &AppHandle) {
    if ana_gorunur(app) {
        let _ = app.emit_to("main", "ekip", ());
    }
}

#[cfg(desktop)]
fn tepsi_yazisi_mesaj(app: &AppHandle) {
    if let Some(t) = app.tray_by_id("ana") {
        let _ = t.set_tooltip(Some(metin([
            "GOS · Yeni mesajın var",
            "GOS · You have a new message",
            "GOS · Du hast eine neue Nachricht",
            "GOS · Новое сообщение",
            "GOS · 你有新消息",
        ])));
    }
}

#[cfg(target_os = "android")]
fn tepsi_yazisi(_: &AppHandle, _: bool) {}

/// Simgenin üstüne gelince görünen yazı
#[cfg(desktop)]
pub fn tepsi_yazisi(app: &AppHandle, cevapsiz: bool) {
    if let Some(t) = app.tray_by_id("ana") {
        let _ = t.set_tooltip(Some(if cevapsiz {
            metin(["GOS · Cevapsız çağrın var", "GOS · You have a missed call", "GOS · Du hast einen verpassten Anruf", "GOS · Пропущенный вызов", "GOS · 你有未接来电"])
        } else {
            "Ghost of 50cr4735"
        }));
    }
}

// ── Çalma penceresi ──────────────────────────────────────────────────────────

#[cfg(desktop)]
const GENISLIK: f64 = 340.0;
#[cfg(desktop)]
const YUKSEKLIK: f64 = 148.0;
/// Görüntülü aramada bir düğme sırası daha vardır.
#[cfg(desktop)]
const YUKSEKLIK_GORUNTULU: f64 = 194.0;
#[cfg(desktop)]
const KENAR: f64 = 14.0;

#[cfg(desktop)]
fn pencere(app: &AppHandle, y: &Yonetici) -> Option<WebviewWindow> {
    let l = y.pencere.lock().unwrap().clone()?;
    app.get_webview_window(&l)
}

/// Android'de çalma penceresi yerine bildirim ve (ekran kilitliyken) tam ekran çağrı ekranı vardır; `pencere` arayanın
/// adını tutar.
#[cfg(target_os = "android")]
fn pencere_ac(_: &AppHandle, y: &Yonetici, g: &GelenBilgi) {
    cagri_goster(y, g);
}

#[cfg(target_os = "android")]
fn cagri_goster(y: &Yonetici, g: &GelenBilgi) {
    *y.pencere.lock().unwrap() = Some(g.ad.clone());
    let gorsel = if g.ekip == "hat" { y.hat.gorsel(&g.uye) } else { y.ekipler.uye_gorsel(&g.ekip, &g.uye) };
    crate::android::cagri(g, gorsel.map(|g| g.to_vec()));
}

#[cfg(target_os = "android")]
fn pencere_kapat(_: &AppHandle, y: &Yonetici) {
    *y.pencere.lock().unwrap() = None;
    crate::android::cagri_bitti(None);
}

#[cfg(desktop)]
fn pencere_kapat(app: &AppHandle, y: &Yonetici) {
    let w = pencere(app, y);
    *y.pencere.lock().unwrap() = None;
    if let Some(w) = w {
        let _ = w.destroy();
    }
}

/// Sağ altta, oyunun klavyesini ve odağını almadan açılır.
#[cfg(desktop)]
fn pencere_ac(app: &AppHandle, y: &Yonetici, g: &GelenBilgi) {
    static SIRA: AtomicU32 = AtomicU32::new(0);
    pencere_kapat(app, y);
    let etiket = format!("cagri-{}", SIRA.fetch_add(1, Ordering::Relaxed));
    let bilgi = serde_json::to_string(g).unwrap_or_else(|_| "{}".into());
    let yukseklik = if g.goruntulu { YUKSEKLIK_GORUNTULU } else { YUKSEKLIK };
    let mut b = WebviewWindowBuilder::new(app, &etiket, WebviewUrl::App("cagri.html".into()))
        .title("Ghost of 50cr4735")
        .inner_size(GENISLIK, yukseklik)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(12, 18, 30, 255))
        .initialization_script(format!("window.GOS_DIL='{}';window.CAGRI={bilgi};", crate::dil_kodu()));
    // Sonradan `show()` pencereyi etkinleştirip oyunun odağını alırdı: baştan yerinde ve görünür oluşturulur.
    if let Ok(Some(m)) = app.primary_monitor() {
        let (s, a) = (m.scale_factor(), m.work_area());
        b = b.position(
            (a.position.x as f64 + a.size.width as f64) / s - GENISLIK - KENAR,
            (a.position.y as f64 + a.size.height as f64) / s - yukseklik - KENAR,
        );
    }
    // Aynı tarayıcı seçenekleri: ana pencereyle aynı WebView2 sürecini (ve dil ayarını) paylaşır.
    if let Some(a) = app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        b = b.additional_browser_args(&a);
    }
    match b.build() {
        Ok(_) => *y.pencere.lock().unwrap() = Some(etiket),
        Err(e) => eprintln!("Çalma penceresi açılamadı: {e}"),
    }
}

/// Çalma penceresindeki "Aç" / "Reddet". `kamera`: görüntülü arama kamerayla açıldı
#[tauri::command]
pub async fn cagri_yanit(app: AppHandle, cagri: String, ac: bool, kamera: Option<bool>) -> Result<(), String> {
    blocking(move || {
        yanitla(&app, &cagri, ac, Some(kamera.unwrap_or(false)));
        Ok(())
    })
    .await
}

pub fn yanitla(app: &AppHandle, cagri: &str, ac: bool, kamera: Option<bool>) {
    let Ok(y) = yonetici(app) else { return };
    if y.yanitla(cagri, ac, kamera) {
        crate::pencereyi_goster(app);
        let _ = app.emit_to("main", "ekip", ()); // görünmese de: kilitli telefonda görüşmeye arkadaki sayfa girer
    }
}

/// Sayfa daha açılmadan yanıtlandı: açılınca görüşmeye girer.
#[cfg(target_os = "android")]
pub fn ekransiz_yanitla(cagri: &str, ac: bool, kamera: Option<bool>) {
    if let Some(y) = KURULU.get() {
        if y.yanitla(cagri, ac, kamera) {
            if let Some(a) = crate::android::app() {
                let _ = a.emit_to("main", "ekip", ());
            }
        }
    }
}

#[cfg(target_os = "android")]
pub fn ekransiz_kapat() {
    if let Some(y) = KURULU.get() {
        y.ekipler.stop();
        y.hat.stop();
    }
}

/// "Cevapsız çağrı" bildirimi: kapat ya da uygulamayı göster
#[tauri::command]
pub async fn cagri_kapat(app: AppHandle, goster: bool) -> Result<(), String> {
    blocking(move || {
        pencere_kapat(&app, &*yonetici(&app)?);
        if goster {
            crate::pencereyi_goster(&app);
        } else {
            tepsi_yazisi(&app, false);
        }
        Ok(())
    })
    .await
}

// ── Uygulamanın geri kalanından ──────────────────────────────────────────────

/// Görüşme başladı ya da bitti. `oda`: ekibin görüşmesiyse o ekip.
pub fn gorusme(app: &AppHandle, gorusmede: bool, oda: Option<&str>) {
    crate::anlik::gorusme(gorusmede);
    if let Ok(y) = yonetici(app) {
        y.ekipler.gorusme(gorusmede, oda);
        y.hat.gorusme(gorusmede);
    }
}

/// Doğrudan arama: kimliği arar, görüşmenin odasını verir (arayan hemen girer).
pub fn hat_ara(app: &AppHandle, no: &str, goruntulu: bool) -> Result<hat::Oda, String> {
    let y = yonetici(app)?;
    if y.ghost.load(Ordering::SeqCst) {
        return Err("Doğrudan arama Ghost modunda kullanılamaz.".into());
    }
    y.hat.ara(no, goruntulu)
}

/// Aramamızın durumu (yoksa ya da sonucu çoktan gösterildiyse None)
pub fn hat_arama(app: &AppHandle) -> Option<AramaDurum> {
    yonetici(app).ok()?.hat.arama()
}

/// Açtığımız doğrudan aramadan arayan vazgeçti mi
pub fn hat_vazgecildi(app: &AppHandle) -> bool {
    yonetici(app).is_ok_and(|y| y.hat.arayan_vazgecti())
}

pub fn hat_iptal(app: &AppHandle) {
    if let Ok(y) = yonetici(app) {
        y.hat.iptal();
    }
}

/// Açtığımız doğrudan aramanın odası (bir kez alınır)
pub fn hat_oda(app: &AppHandle) -> Result<hat::Oda, String> {
    yonetici(app)?.hat_oda.lock().unwrap().take().ok_or_else(|| "Çağrı bulunamadı".into())
}

pub fn ghost(app: &AppHandle, acik: bool) {
    if let Ok(y) = yonetici(app) {
        y.ghost.store(acik, Ordering::SeqCst);
        y.baglantiyi_uydur();
    }
}

/// Ekibin görüşme odası: adı ve anahtarları
pub fn oda(app: &AppHandle, id: &str) -> Result<(String, mokoko::crypto::RoomKeys), String> {
    let y = yonetici(app)?;
    if y.ghost.load(Ordering::SeqCst) {
        return Err("Ekipler Ghost modunda kullanılamaz.".into());
    }
    y.ekipler.oda(id).ok_or_else(|| "Ekip bulunamadı".into())
}

/// "Varlığını Yok Et": bütün ekiplerden ayrılır (sunuculardaki duyurusu ve görseli de silinir), bağlantıyı kapatır.
/// Ghost modundayken hiçbir sunucuya bağlanılmaz: ekiptekiler bu kişiyi çevrimdışı görmeyi sürdürür.
pub fn yok_ol(app: &AppHandle) {
    let Ok(y) = yonetici(app) else { return };
    if !y.ghost.load(Ordering::SeqCst) {
        for _ in 0..40 {
            if y.ekipler.liste().iter().all(|e| e.bagli) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        for e in y.ekipler.liste() {
            y.ekipler.ayril(&e.id);
        }
        y.hat.yok_et(); // anahtar duyurusu sunuculardan silinir
    }
    pencere_kapat(app, &y);
    y.ekipler.stop();
    y.hat.stop();
}

/// Uygulama kapanıyor: ekiptekilere çevrimdışı görün.
pub fn kapat(app: &AppHandle) {
    if let Ok(y) = yonetici(app) {
        y.ekipler.stop();
        y.hat.stop();
    }
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Durum {
    ekipler: Vec<EkipDurum>,
    hat: HatDurum,
    /// Doğrudan bir çağrı açıldı: arayüz görüşmeye girer
    hat_gir: bool,
    /// O çağrı görüntülüyse: kameramız açılsın mı?
    hat_goruntu: Option<bool>,
    rahatsiz: bool,
    girilecek: Option<String>,
    bildirimler: Vec<Bildirim>,
    /// Çalan çağrı, bildirim izni olmadığı için Android'in göstermediği
    gelen: Option<GelenBilgi>,
}

#[tauri::command]
pub fn ekip_durum(app: AppHandle) -> Result<Durum, String> {
    let y = yonetici(&app)?;
    let rahatsiz = y.tercih.lock().unwrap().rahatsiz;
    let girilecek = y.girilecek.lock().unwrap().take();
    let bildirimler = std::mem::take(&mut *y.bildirim.lock().unwrap());
    let hat_gir = y.hat_oda.lock().unwrap().is_some();
    let hat_goruntu = *y.hat_goruntu.lock().unwrap();
    #[cfg(target_os = "android")]
    let gelen = y.hat.gelen().or_else(|| y.ekipler.gelen()).filter(|_| !crate::android::bildirim_acik());
    #[cfg(desktop)]
    let gelen = None;
    let hat = HatDurum { fotolar: crate::veri::foto_ozetleri(), ..y.hat.durum() }; // sayfa, içeriği elimizde olanları istesin
    Ok(Durum { ekipler: y.ekipler.liste(), hat, hat_gir, hat_goruntu, rahatsiz, girilecek, bildirimler, gelen })
}

#[tauri::command]
pub async fn ekip_kur(app: AppHandle, ad: String) -> Result<String, String> {
    blocking(move || yonetici(&app)?.ekipler.kur(&ad)).await
}

#[tauri::command]
pub async fn ekip_katil(app: AppHandle, kod: String) -> Result<String, String> {
    blocking(move || yonetici(&app)?.ekipler.katil(&kod)).await
}

#[tauri::command]
pub async fn ekip_ayril(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.ekipler.ayril(&id);
        yazisma::unut("ekip", &id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_kod(app: AppHandle, id: String) -> Result<String, String> {
    yonetici(&app)?.ekipler.kod(&id).ok_or_else(|| "Ekip bulunamadı".into())
}

/// Ekiptekilerin gördüğü ad ve "rahatsız etme" (verilmezse değişmez)
#[tauri::command]
pub async fn ekip_ben(app: AppHandle, ad: Option<String>, rahatsiz: Option<bool>) -> Result<(), String> {
    blocking(move || {
        let y = yonetici(&app)?;
        {
            let mut t = y.tercih.lock().unwrap();
            let (yeni_ad, yeni_r) = (ad.unwrap_or_else(|| t.ad.clone()), rahatsiz.unwrap_or(t.rahatsiz));
            if yeni_ad == t.ad && yeni_r == t.rahatsiz {
                return Ok(());
            }
            (t.ad, t.rahatsiz) = (yeni_ad, yeni_r);
            y.ekipler.ben(&t.ad, t.rahatsiz);
            y.hat.ben(&t.ad, (!t.gorsel.is_empty()).then(|| Arc::new(t.gorsel.clone())));
        }
        y.kaydet();
        haber_ver(&app);
        Ok(())
    })
    .await
}

/// Ekipte görünen küçük görsel (ham WebP; boş: kaldır)
#[tauri::command]
pub async fn ekip_gorselim(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let b = crate::ham_veri(&request)?;
    if !b.is_empty() && (b.len() > mokoko::ekip::GORSEL_EN_COK || mokoko::portre::webp_boyut(&b).is_none()) {
        return Err("Bu görsel kullanılamadı".into());
    }
    blocking(move || {
        let y = yonetici(&app)?;
        {
            let mut t = y.tercih.lock().unwrap();
            if t.gorsel == b {
                return Ok(());
            }
            t.gorsel = b.clone();
        }
        let g = (!b.is_empty()).then(|| Arc::new(b));
        y.hat.ben(&y.tercih.lock().unwrap().ad.clone(), g.clone());
        y.ekipler.gorsel(g);
        y.kaydet();
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_gorsel(app: AppHandle, id: String, uye: String) -> Result<Response, String> {
    let y = yonetici(&app)?;
    let g = if id == "hat" { y.hat.gorsel(&uye) } else { y.ekipler.uye_gorsel(&id, &uye) }.ok_or("Görsel yok")?;
    Ok(Response::new(g.to_vec()))
}

/// Üyeyi (verilmezse çevrimiçi herkesi) çaldırır
#[tauri::command]
pub async fn ekip_cal(app: AppHandle, id: String, uye: Option<String>) -> Result<usize, String> {
    blocking(move || yonetici(&app)?.ekipler.cal(&id, uye.as_deref())).await
}

#[tauri::command]
pub async fn ekip_iptal(app: AppHandle, id: String, uye: Option<String>) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.ekipler.iptal(Some((&id, uye.as_deref())));
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn ekip_cevapsiz_sil(app: AppHandle, id: String) -> Result<(), String> {
    yonetici(&app)?.ekipler.cevapsiz_sil(&id);
    Ok(())
}

/// Mod değişti. Ghost'ta ekip sunucularıyla bağlantı tamamen kesilir.
#[tauri::command]
pub async fn ekip_ghost(app: AppHandle, acik: bool) -> Result<(), String> {
    blocking(move || {
        ghost(&app, acik);
        Ok(())
    })
    .await
}

// ── Doğrudan arama komutları ─────────────────────────────────────────────────

#[tauri::command]
pub async fn hat_rahatsiz(app: AppHandle, acik: bool) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.hat.rahatsiz(acik);
        Ok(())
    })
    .await
}

/// Aramaları al: kapalıyken GOS sunuculara yalnızca sen ararken bağlanır.
#[tauri::command]
pub async fn hat_al(app: AppHandle, acik: bool) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.hat.kapali(!acik);
        Ok(())
    })
    .await
}

/// Kimlik kopyalandı: artık aranabilmek için sunuculara bağlı durulur.
#[tauri::command]
pub async fn hat_paylasildi(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        yonetici(&app)?.hat.etkinlestir();
        Ok(())
    })
    .await
}

/// Doğrudan mesajlaşılan ya da aranan kişinin fotoğrafı (WebP)
#[tauri::command]
pub async fn hat_foto(no: String) -> Result<Response, String> {
    blocking(move || crate::veri::foto_oku(&no).map(Response::new).ok_or_else(|| "Görsel yok".into())).await
}

#[tauri::command]
pub fn hat_goruldu(app: AppHandle) -> Result<(), String> {
    yonetici(&app)?.hat.goruldu();
    Ok(())
}

#[tauri::command]
pub fn hat_gecmis_sil(app: AppHandle) -> Result<(), String> {
    yonetici(&app)?.hat.gecmis_sil();
    Ok(())
}
