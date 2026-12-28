//! Android'e özgü işler: Kotlin tarafıyla köprü (`gui/android/…/Kopru.kt`), arka plan hizmeti, bildirimler, izinler.
//!
//! `cagir` Kotlin'den bir iş ister ve bitmesini bekler (arayüz iş parçacığından çağrılmaz). Kotlin'in haberleri `olay`a
//! gelir; orada beklenmez, iş ayrı bir iş parçacığında yapılır.

use crate::{metin, AppState};
use jni::objects::{GlobalRef, JByteBuffer, JClass, JString, JValue};
use jni::sys::{jboolean, jint, jlong};
use jni::{AttachGuard, JNIEnv, JavaVM};
use mokoko::video::android as ekran;
use mokoko::video::kamera::{KameraBilgi, Olcu};
use mokoko::video::pipeline::PipeInfo;
use mokoko::video::{Bicim, Cozebilen, EncodedFrame};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

static KOPRU: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Ana ekran görünüyor mu (ekransız başlangıçta: hayır)
static GORUNUR: AtomicBool = AtomicBool::new(false);
/// Ayar: ekranda değilken de bağlı kal (aramalar ve ekip çağrıları gelsin)
static ARKA: AtomicBool = AtomicBool::new(true);
/// Ekrandan ayrılalı `GECIS` oldu: çağrı bekleyen telefon uyuyabilir
static ARKADA: AtomicBool = AtomicBool::new(false);
/// Pil kısıtlaması kaldırılmış: alarmlar vaktinde çalar
static SERBEST: AtomicBool = AtomicBool::new(false);
/// Art arda kaç alarm çok geç çaldı
static GEC: AtomicU32 = AtomicU32::new(0);
/// Süren görüşmenin adı
static GORUSME: Mutex<Option<String>> = Mutex::new(None);
static SESSIZ: AtomicBool = AtomicBool::new(false);
/// Sayfanın süren görüşme hakkında bilmesi gerekenler: ekran kapanıp yeniden açılınca sayfa görüşmeye dönebilsin (diske
/// yazılmaz)
static SAYFA: Mutex<Option<Value>> = Mutex::new(None);
/// Kaçıncı ana sayfa açık (ekran yeniden açılınca sayfa da yenidir) ve süren görüşmeyi hangisi başlattı
static SAYFA_NO: AtomicU32 = AtomicU32::new(0);
static BASLATAN: AtomicU32 = AtomicU32::new(0);
/// Kendisinden öncekinin kapanmasını bekleyen ekran
static BEKLEYEN_EKRAN: Mutex<Option<i32>> = Mutex::new(None);
/// Kapanan ekranın artıkları daha siliniyor (bkz. `arayuz_bitsin`)
static SILINIYOR: AtomicBool = AtomicBool::new(false);
/// Ekran, bir çağrı yanıtlandığı için açılıyor
static CAGRIYLA: AtomicBool = AtomicBool::new(false);
static KAMERA_GORUNUR: AtomicBool = AtomicBool::new(false);
/// Sesin çıktığı yer: "hoparlor" | "kulak" | "kulaklik" | "bluetooth"
static SES_YOLU: Mutex<String> = Mutex::new(String::new());

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_kur(mut env: JNIEnv, sinif: JClass, ortam: JString) {
    // Java'nın `Os.setenv`i yerine burada: Rust'ın gördüğü ortam budur. Başka hiçbir iş parçacığı başlamadı.
    let ortam = env.get_string(&ortam).map(String::from).unwrap_or_default();
    for (ad, yol) in ortam.lines().filter_map(|s| s.split_once('=')) {
        std::env::set_var(ad, yol);
    }
    if let (Ok(vm), Ok(s)) = (env.get_java_vm(), env.new_global_ref(sinif)) {
        let _ = KOPRU.set((vm, s));
    }
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_cagriyla(_: JNIEnv, _: JClass, evet: jboolean) {
    CAGRIYLA.store(evet != 0, Ordering::SeqCst);
}

/// Açılan sayfanın ilk betiği: bir çağrı yanıtlandıysa ya da görüşme sürüyorsa karşılama ekranı (videosu, müziği) hiç
/// başlamaz. Süreç yaşarken yeniden açılan sayfada önceki açılışın bıraktığını da geri alır.
pub fn sayfa_betigi() -> String {
    SAYFA_NO.fetch_add(1, Ordering::SeqCst);
    let c = CAGRIYLA.load(Ordering::SeqCst) || GORUSME.lock().unwrap().is_some();
    format!("window.GOS_CAGRI={c};document.documentElement?.classList.toggle('cagriyla',{c});")
}

/// Süreç yaşarken ekran yeniden açıldı: sayfası kurulur. Hemen açılmışsa eskisi daha kapanmamıştır, o kapanınca kurulur
/// (aynı adla iki sayfa olamaz; beklenmezse ekran boş kalıyordu).
pub fn ekran_acildi(app: &AppHandle, no: i32) {
    if app.get_webview_window("main").is_some() || SILINIYOR.load(Ordering::SeqCst) {
        *BEKLEYEN_EKRAN.lock().unwrap() = Some(no);
        return;
    }
    let Some(p) = app.config().app.windows.first() else { return };
    sayfa_aciliyor(app);
    let betik = crate::veri::simdiki_betik() + &sayfa_betigi();
    let r = tauri::WebviewWindowBuilder::from_config(app, p).and_then(|b| b.initialization_script(betik).activity_id(no).build());
    if let Err(e) = r {
        // Bekleyen ekran da kapatılmış
        eprintln!("Ekran yeniden açılamadı: {e}");
        if !yasasin() {
            crate::programi_kapat(app);
        }
    }
}

/// Ana ekran kapandı: artıkları silinince, yerine açılan varsa sırası gelir.
pub fn ekran_kapandi(app: &AppHandle) {
    SILINIYOR.store(true, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        arayuz_bitsin();
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            SILINIYOR.store(false, Ordering::SeqCst);
            let bekleyen = BEKLEYEN_EKRAN.lock().unwrap().take();
            if let Some(no) = bekleyen {
                ekran_acildi(&a, no);
            }
        });
    });
}

/// Android'in arayüz iş parçacığı elindeki işleri bitirsin. wry kapanan ekranın kayıtlarını oradan ve adına göre siler:
/// aynı adlı yeni ekran daha önce kurulursa onunkiler silinir, sayfası açılmazdı.
fn arayuz_bitsin() {
    iste("arayuz_bitsin", json!({}));
}

/// Sayfa kuruluyor. Bir çağrı yanıtlandıysa görüşmenin ağ hazırlığı sayfanın yüklenmesini beklemez.
pub fn sayfa_aciliyor(app: &AppHandle) {
    // Önceki sayfanın açık bıraktığı "Sesimi dene" sahipsiz kalmasın
    let a = app.clone();
    std::thread::spawn(move || {
        if crate::deneme_bitir(&a) {
            gorusme_bitti();
        }
    });
    if CAGRIYLA.load(Ordering::SeqCst) {
        tauri::async_runtime::spawn(crate::hazirla(app.clone()));
    }
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_olay(mut env: JNIEnv, _: JClass, ad: JString, veri: JString) {
    let mut al = |s: &JString| env.get_string(s).map(|s| String::from(s)).unwrap_or_default();
    let (ad, veri) = (al(&ad), al(&veri));
    let veri: Value = serde_json::from_str(&veri).unwrap_or_default();
    // Sıraları bozulmasın: hemen
    match ad.as_str() {
        "gorunur" => GORUNUR.store(veri["acik"] == true, Ordering::SeqCst),
        "kamera_gorunur" => KAMERA_GORUNUR.store(veri["acik"] == true, Ordering::SeqCst),
        "yazisma_ac" => *ACILACAK.lock().unwrap() = veri["yazisma"].as_str().map(Into::into),
        _ => {}
    }
    std::thread::spawn(move || {
        match APP.get() {
            Some(app) => olay(app, &ad, &veri),
            None => ekransiz_olay(&ad, &veri),
        }
        if ad == "gorunur" {
            ekran_degisti(veri["acik"] == true);
        }
    });
}

// ── Çağrı beklerken uyku ─────────────────────────────────────────────────────
//
// Görüşme sürerken ya da çağrı çalarken işlemci hep uyanık tutulur. Yalnızca çağrı beklenirken buna gerek yoktur: gelen
// veri telefonu kendisi uyandırır, bağlantıları da birkaç dakikada bir çalan bir alarm yoklar (`Nabiz.kt`,
// `mokoko::signal::nabiz`). Android alarmları yalnızca pil kısıtlaması kaldırılmış uygulamalar için vaktinde çalar;
// kısıtlama varsa (ya da telefon alarmları yine de geciktiriyorsa) uyanık kalınır. Beklenecek bir şey yoksa (ekip yok,
// kimlik paylaşılmamış, Ghost modu) arka plan hizmeti hiç çalışmaz.

/// Ekrandan ayrılınca hemen değil, bu kadar sonra uyunur (kısa süreliğine başka uygulamaya bakılmış olabilir).
const GECIS: Duration = Duration::from_secs(10);

fn ekran_degisti(acik: bool) {
    pil_serbest();
    if acik {
        ARKADA.store(false, Ordering::SeqCst);
        return uydur();
    }
    uyanik(GECIS + Duration::from_secs(5));
    uydur();
    std::thread::sleep(GECIS);
    if !gorunur() {
        ARKADA.store(true, Ordering::SeqCst);
        uydur();
    }
}

/// Pil kısıtlaması kaldırılmış mı?
fn pil_serbest() -> bool {
    let s = cagir("pil", json!({})).is_ok_and(|v| v == true);
    SERBEST.store(s, Ordering::SeqCst);
    s
}

/// Hizmeti, uyanıklığı ve bağlantıların nabzını duruma uydurur. Durumu değiştirebilecek her şeyden sonra çağrılır;
/// değişen bir şey yoksa bir şey yapmaz.
pub fn uydur() {
    static SON: Mutex<Option<(String, Option<Duration>, bool)>> = Mutex::new(None);
    let mut son = SON.lock().unwrap_or_else(|e| e.into_inner());
    let b = crate::ekip::bekleme();
    let gorusme = GORUSME.lock().unwrap().clone();
    let bekle = ARKA.load(Ordering::SeqCst) && b.var;
    let uyanik = gorusme.is_some() || b.caliyor || !SERBEST.load(Ordering::SeqCst) || GEC.load(Ordering::SeqCst) >= 3;
    let aralik = (ARKADA.load(Ordering::SeqCst) && !gorunur()).then(|| mokoko::signal::uygun_aralik().min(b.en_uzun.unwrap_or(Duration::MAX)));
    let alarmli = aralik.is_some() && bekle && !uyanik;
    let hizmet = json!({
        "arka": bekle,
        "gorusme": gorusme.is_some(),
        "uyanik": uyanik,
        "baslik": gorusme.unwrap_or_default(),
        "sessiz": SESSIZ.load(Ordering::SeqCst),
    });
    let yeni = Some((hizmet.to_string(), aralik, alarmli));
    if *son == yeni {
        return;
    }
    // Uyanık kalmayı gerektiren şey önce: hizmet başlamadan alarma geçilmesin.
    if son.as_ref().map(|s| &s.0) != yeni.as_ref().map(|y| &y.0) {
        iste("hizmet", hizmet);
    }
    if son.as_ref().map(|s| (s.1, s.2)) != Some((aralik, alarmli)) {
        crate::ekip::arkada(aralik);
        mokoko::signal::arkada(aralik, alarmli);
        iste("nabiz", json!({ "ms": aralik.filter(|_| alarmli).map_or(0, |a| a.as_millis() as u64) }));
    }
    *son = yeni;
}

/// Alarm çaldı (`gec` ms gecikmeyle): bağlantılar yoklanır, aralıklı işler yapılır. Sonraki alarma kalan süreyi döner
/// (0: alarm kurulmasın). İşlemciyi bu sürede Kotlin uyanık tutar.
#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_nabiz(_: JNIEnv, _: JClass, gec: jlong) -> jlong {
    std::panic::catch_unwind(|| {
        let bas = mokoko::saat::An::simdi();
        mokoko::signal::nabiz(Duration::from_secs(15));
        if gec > 60_000 {
            GEC.fetch_add(1, Ordering::SeqCst);
        } else {
            GEC.store(0, Ordering::SeqCst);
        }
        uydur(); // aralık bu ağa göre uzamış ya da kısalmış olabilir
        mokoko::signal::alarm_araligi().map_or(0, |a| a.saturating_sub(bas.gecen()).as_millis().max(1000) as jlong)
    })
    .unwrap_or(60_000)
}

/// İşlemciyi en çok `sure` uyanık tutar.
fn uyanik(sure: Duration) {
    let Some((vm, sinif)) = KOPRU.get() else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let sinif: &JClass = sinif.as_obj().into();
    if env.call_static_method(sinif, "uyanik", "(J)V", &[JValue::Long(sure.as_millis() as jlong)]).is_err() {
        let _ = env.exception_clear();
    }
}

// ── Ekransız başlangıç: telefon açıldı, GOS güncellendi ya da Android kapattığı süreci yeniden başlattı ──

/// Tauri ekran olmadan başlayamaz; çağrı beklemek için gerekenler onsuz kurulur. Ekran açılınca `ekip::baslat` bunları
/// devralır. `acilis`: telefon açıldı ("Telefon açılınca başla" ayarına bakılır). Yanlış dönerse bağlanılmadı.
#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_ekransiz(mut env: JNIEnv, _: JClass, dil: JString, acilis: jboolean) -> jboolean {
    let dil: String = env.get_string(&dil).map(String::from).unwrap_or_default();
    std::panic::catch_unwind(|| ekransiz(&dil, acilis != 0)).unwrap_or(false).into()
}

fn ekransiz(sistem_dili: &str, acilis: bool) -> bool {
    if APP.get().is_some() {
        return true;
    }
    let kimlik = crate::baglam().config().identifier.clone();
    if !crate::veri::var(&kimlik) {
        return false; // hiç kullanılmamış
    }
    crate::veri::baslat(&kimlik);
    let kapali = |ad: &str| crate::veri::ayar(ad) == Some(Value::Bool(false));
    let arka = crate::veri::ayar_sayi("arka-bagli") != Some(0.0);
    if !arka || (acilis && kapali("otoBaslat")) {
        return false;
    }
    ARKA.store(true, Ordering::SeqCst);
    ARKADA.store(true, Ordering::SeqCst);
    // Sayfanın seçtiği gibi: kayıtlı dil, yoksa telefonunki, o da yoksa İngilizce
    let dil = crate::veri::ayar("dil").and_then(|d| d.as_str().map(String::from)).unwrap_or_else(|| sistem_dili.into());
    crate::dil_sec(if ["tr", "en", "de", "ru", "zh"].contains(&dil.as_str()) { &dil } else { "en" });
    crate::sesler::acik_ayarla(!kapali("efektSes"));
    metinler();
    mokoko::signal::uyanik_tutan(uyanik);
    pil_serbest();
    uyanik(Duration::from_secs(30)); // bağlanana dek
    crate::ekip::ekransiz_baslat();
    uydur();
    crate::ekip::bekleme().var // beklenecek bir şey yoksa hizmet de gerekmez
}

fn ekransiz_olay(ad: &str, veri: &Value) {
    match ad {
        "cagri" => {
            if let Some(c) = veri["cagri"].as_str() {
                crate::ekip::ekransiz_yanitla(c, veri["ac"] == true, veri["kamera"].as_bool());
            }
        }
        "ag" => mokoko::signal::ag_degisti(),
        "cik" => {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                crate::ekip::ekransiz_kapat();
                let _ = crate::veri::kaydet_simdi();
                let _ = tx.send(());
            });
            // Ağ yavaşsa bile en fazla 3 sn bekle.
            let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
            iste("cik", json!({}));
        }
        _ => {}
    }
}

/// Ekran görüntüsünün ayarları: en çok boy << 8 (0: ekranınki) | JPEG kalitesi (0: PNG)
#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_goruntuAyari(_: JNIEnv, _: JClass) -> jint {
    let a = crate::anlik_ayar::goruntu();
    (a.boy << 8) as jint | a.jpeg.unwrap_or(0) as jint
}

// ── Ekran paylaşımı ve kamera (`Yayin`, Ekran.kt): Kotlin'in kendi iş parçacıklarından gelir, kareler kopyalanmadan okunur ──

/// `b`deki `[bas, bas + n)` baytları
unsafe fn dilim<'a>(env: &JNIEnv, b: &'a JByteBuffer, bas: jint, n: jint) -> Option<&'a [u8]> {
    let (p, sig) = (env.get_direct_buffer_address(b).ok()?, env.get_direct_buffer_capacity(b).ok()?);
    let (bas, n) = (usize::try_from(bas).ok()?, usize::try_from(n).ok()?);
    (bas.checked_add(n)? <= sig).then(|| std::slice::from_raw_parts(p.add(bas), n))
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinIstek(_: JNIEnv, _: JClass, kanal: jint) -> jlong {
    ekran::istek(kanal as usize)
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinKare(env: JNIEnv, _: JClass, kanal: jint, b: JByteBuffer, bas: jint, n: jint, bayrak: jint, ms: jint) {
    // Güvenli: MediaCodec'in arabelleği bu çağrı bitene kadar bırakılmaz.
    if let Some(d) = unsafe { dilim(&env, &b, bas, n) } {
        ekran::kare(kanal as usize, d, bayrak & 1 != 0, bayrak & 2 != 0, ms as u32);
    }
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinBoyut(_: JNIEnv, _: JClass, kanal: jint, en: jint, boy: jint, fps: jint) {
    ekran::boyut(kanal as usize, en as u32, boy as u32, fps as u32);
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinDurdu(mut env: JNIEnv, _: JClass, kanal: jint, neden: JString) {
    ekran::durdu(kanal as usize, env.get_string(&neden).map(String::from).unwrap_or_default());
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinSes(env: JNIEnv, _: JClass, b: JByteBuffer, n: jint) {
    if let Some(d) = unsafe { dilim(&env, &b, 0, n) } {
        let pcm: Vec<i16> = d.chunks_exact(2).map(|x| i16::from_ne_bytes([x[0], x[1]])).collect();
        mokoko::video::ses::ver(&pcm);
    }
}

/// İzlenen yayının karelerini `Goruntu.kt`ye verir. Tek iş parçacığında kullanılır: her karede sanal makineye yeniden
/// bağlanılmaz.
pub struct Goruntu {
    env: AttachGuard<'static>,
    sinif: &'static GlobalRef,
}

impl Goruntu {
    pub fn bagla() -> Option<Goruntu> {
        let (vm, sinif) = KOPRU.get()?;
        Some(Goruntu { env: vm.attach_current_thread().ok()?, sinif })
    }

    /// Yanıt: bkz. `Goruntu.kt`, `kare`. Hata olursa oradaki `HATA`.
    pub fn kare(&mut self, f: &EncodedFrame, b: Bicim, en: u16, boy: u16, fps: u8) -> jint {
        let sinif: &JClass = self.sinif.as_obj().into();
        let tur = Bicim::HEPSI.iter().position(|x| *x == b).unwrap_or(0) as jint;
        let r = self.env.with_local_frame(4, |env| -> jni::errors::Result<jint> {
            // Güvenli: Kotlin baytları bu çağrı bitmeden kopyalar, yalnızca okur.
            let d = unsafe { env.new_direct_byte_buffer(f.data.as_ptr() as *mut u8, f.data.len()) }?;
            let v = [JValue::Object(&d), tur.into(), JValue::Bool(f.key as jboolean), JValue::Long(f.ts_ms as jlong), JValue::Int(en as jint), JValue::Int(boy as jint), JValue::Int(fps as jint)];
            env.call_static_method(sinif, "goruntuKare", "(Ljava/nio/ByteBuffer;IZJIII)I", &v)?.i()
        });
        r.unwrap_or_else(|e| {
            eprintln!("Kare çözücüye verilemedi: {e}");
            let _ = self.env.exception_clear();
            3
        })
    }
}

/// Telefonun çözebildiği biçimler (H.264'ü hepsi çözer)
pub fn cozebilen() -> Cozebilen {
    let v = cagir("cozuculer", json!({})).unwrap_or_default();
    Cozebilen { hevc: v["hevc"] == true, av1: v["av1"] == true }
}

struct Telefon;

impl ekran::Telefon for Telefon {
    fn ekran(&self) -> Result<(u32, u32, u32), String> {
        let v = cagir("ekran", json!({}))?;
        let s = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
        Ok((s("en"), s("boy"), s("hz")))
    }

    fn kodlayicilar(&self) -> Result<Vec<(Bicim, String)>, String> {
        let v = cagir("kodlayicilar", json!({}))?;
        Ok(Bicim::HEPSI.into_iter().filter_map(|b| Some((b, v[b.kimlik()].as_str()?.to_string()))).collect())
    }

    fn yayin_baslat(&self, kisa: u32, fps: u32, kbps: u32, bicim: Bicim) -> Result<PipeInfo, String> {
        let v = cagir("yayin_baslat", json!({ "kisa": kisa, "fps": fps, "kbps": kbps, "bicim": bicim.kimlik() }))?;
        let s = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
        Ok(PipeInfo { width: s("en"), height: s("boy"), fps: s("fps"), encoder: v["kodlayici"].as_str().unwrap_or_default().into(), adapter: String::new() })
    }

    fn yayin_durdur(&self) {
        iste("yayin_durdur", json!({}));
    }

    fn yayin_sesi(&self, acik: bool) -> Result<(), String> {
        cagir("yayin_ses", json!({ "acik": acik })).map(drop)
    }

    fn kameralar(&self) -> Result<Vec<KameraBilgi>, String> {
        let v = cagir("kameralar", json!({}))?;
        let s = |k: &Value, ad: &str| k[ad].as_str().unwrap_or_default().to_string();
        Ok(v.as_array().into_iter().flatten().map(|k| KameraBilgi { id: s(k, "id"), ad: s(k, "ad") }).collect())
    }

    fn kamera_ac(&self, id: Option<&str>, ust: Olcu, ilk: Olcu, kbps: u32) -> Result<Olcu, String> {
        if cagir("izin", json!({ "ad": "kamera" }))? != true {
            return Err("Kamera izni verilmedi. Android ayarlarında GOS'a kamera izni ver.".into());
        }
        let v = cagir("kamera_ac", json!({ "id": id, "ust_kisa": ust.kisa, "ust_fps": ust.fps, "kisa": ilk.kisa, "fps": ilk.fps, "kbps": kbps }))?;
        let s = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
        Ok(Olcu { kisa: s("kisa"), fps: s("fps") })
    }

    fn kamera_kapat(&self) {
        iste("kamera_kapat", json!({}));
    }
}

/// Kotlin'den bir iş ister.
pub fn cagir(komut: &str, veri: Value) -> Result<Value, String> {
    let (vm, sinif) = KOPRU.get().ok_or("Android köprüsü yok")?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let r = (|| -> jni::errors::Result<String> {
        let (k, v) = (env.new_string(komut)?, env.new_string(veri.to_string())?);
        let sinif: &JClass = sinif.as_obj().into();
        let r = env.call_static_method(sinif, "cagir", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&k), JValue::Object(&v)])?;
        let r = JString::from(r.l()?);
        let r = env.get_string(&r)?;
        Ok(r.into())
    })();
    let r = r.map_err(|e| {
        let _ = env.exception_clear();
        e.to_string()
    })?;
    let mut r: Value = serde_json::from_str(&r).map_err(|e| e.to_string())?;
    match r["hata"].as_str() {
        Some(h) => Err(h.to_string()),
        None => Ok(r["tamam"].take()),
    }
}

/// Android kapatılan izleme ya da görüşme ekranını hemen yok etmez. O arada yeniden açılması istenirse önce eskisinin
/// gitmesi beklenir: yoksa istek, kapanmakta olan ekrana giderdi.
pub fn eskisi_gitsin(app: &AppHandle, etiket: &str) {
    let ekran = if etiket == crate::kamera::ETIKET { "kamera" } else { "izle" };
    for _ in 0..200 {
        if !cagir("gidiyor", json!({ "ekran": ekran })).is_ok_and(|v| v == true) {
            return;
        }
        if app.get_webview_window(etiket).is_none() {
            return arayuz_bitsin();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Sonucu önemsiz işler
fn iste(komut: &str, veri: Value) {
    if let Err(e) = cagir(komut, veri) {
        eprintln!("Android işi yapılamadı ({komut}): {e}");
    }
}

fn olay(app: &AppHandle, ad: &str, veri: &Value) {
    match ad {
        "gorunur" => {
            let acik = veri["acik"] == true;
            let _ = app.emit_to("main", "pencere-gorunur", acik);
            if acik {
                iste("bildirim_sil", json!({ "no": 0 }));
                iste("bildirim_sil", json!({ "no": SOHBET }));
                crate::anlik::gorundu();
                iste("hizmet_tazele", json!({})); // arka plandayken başlatılamadıysa
            } else {
                // Android süreci haber vermeden kapatabilir.
                let _ = crate::veri::kaydet_simdi();
            }
        }
        "cagri" => {
            let (Some(c), ac) = (veri["cagri"].as_str(), veri["ac"] == true) else { return };
            crate::ekip::yanitla(app, c, ac, veri["kamera"].as_bool());
        }
        "yazisma_ac" => drop(app.emit_to("main", "yazisma-ac", ())),
        "sustur" => {
            let e = app.state::<AppState>().inner.lock().unwrap().engine.clone();
            if let Some(e) = e {
                let s = !SESSIZ.load(Ordering::SeqCst);
                e.set_muted(s);
                sessiz(s);
                let _ = app.emit_to("main", "sessiz", s);
            }
        }
        "bitir" => {
            crate::gorusmeyi_bitir(app);
            let _ = app.emit_to("main", "gorusme-bitti", ());
        }
        "cik" => crate::cik(app),
        "izin_kapali" if veri["ad"] == "mikrofon" => drop(app.emit_to("main", "mikrofon-izni", ())),
        "izin_kapali" if veri["ad"] == "kamera" => drop(app.emit_to(crate::kamera::ETIKET, "kamera-izni", ())),
        "kamera_gorunur" => crate::kamera::gorunur(app, kamera_gorunur()),
        "kamera_don" => crate::kamera::don(app),
        "yayin_dur" => crate::yayin::durdur(app),
        "kayit_dur" => drop(crate::anlik::kayit_durdur()),
        "kayit_bitti" => crate::anlik::kayit_bitti(veri),
        "goruntu" => crate::anlik::goruntu_geldi(veri),
        "anlik_gonder" | "anlik_sil" => crate::anlik::sec(veri["no"].as_u64().unwrap_or(0) as u32, ad == "anlik_gonder"),
        "ses_yolu" => {
            let yol = veri["yol"].as_str().unwrap_or("hoparlor").to_string();
            *SES_YOLU.lock().unwrap() = yol.clone();
            let _ = app.emit_to("main", "ses-yolu", yol);
        }
        "ag" => crate::ag_degisti(app),
        "goruntu_yuzey" => crate::yayin::yuzey_hazir(app),
        _ => {}
    }
}

/// Uygulama başlarken
pub fn baslat(app: &AppHandle) {
    let _ = APP.set(app.clone());
    ekran::bagla(Box::new(Telefon));
    crate::anlik::baslat(app);
    ARKA.store(crate::veri::ayar_sayi("arka-bagli") != Some(0.0), Ordering::SeqCst);
    let _ = mokoko::chat::INDI.set(|p| iste("tara", json!({ "yol": p.to_string_lossy() })));
    metinler();
    mokoko::signal::uyanik_tutan(uyanik);
    uydur();
}

/// Tauri; ekran hiç açılmadıysa yok
pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// Görüntülü görüşme ekranı görünüyor mu
pub fn kamera_gorunur() -> bool {
    KAMERA_GORUNUR.load(Ordering::SeqCst)
}

/// Görüntülü görüşmede telefon kulağa tutulmaz: ses oradaysa hoparlöre geçer.
pub fn kulaktan_al() {
    if *SES_YOLU.lock().unwrap() == "kulak" {
        iste("hoparlor", json!({ "acik": true }));
    }
}

pub fn gorunur() -> bool {
    GORUNUR.load(Ordering::SeqCst)
}

/// Ekran kapatılınca süreç yaşasın mı (görüşme sürüyor, çağrı bekleniyor ya da ekran hemen yeniden açıldı)?
pub fn yasasin() -> bool {
    GORUSME.lock().unwrap().is_some() || (ARKA.load(Ordering::SeqCst) && crate::ekip::bekleme().var) || BEKLEYEN_EKRAN.lock().unwrap().is_some()
}

/// Bildirimlerin yazıları (dil değişince yeniden verilir)
pub fn metinler() {
    iste("metinler", json!({
        "dil": crate::dil_kodu(),
        "k_arka": metin(["Arka plan bağlantısı", "Background connection", "Verbindung im Hintergrund", "Фоновое соединение", "后台连接"]),
        "k_gorusme": metin(["Süren görüşme", "Ongoing call", "Laufendes Gespräch", "Текущий разговор", "正在进行的通话"]),
        "k_cagri": metin(["Gelen çağrı", "Incoming call", "Eingehender Anruf", "Входящий вызов", "来电"]),
        "k_cagri-sessiz": metin(["Gelen çağrı (sessiz)", "Incoming call (silent)", "Eingehender Anruf (stumm)", "Входящий вызов (без звука)", "来电（静音）"]),
        "k_mesaj": metin(["Mesajlar ve cevapsız çağrılar", "Messages and missed calls", "Nachrichten und verpasste Anrufe", "Сообщения и пропущенные вызовы", "消息和未接来电"]),
        "gorusme": metin(["Görüşme", "Call", "Gespräch", "Разговор", "通话"]),
        "gorusme_suruyor": metin(["Görüşme sürüyor", "Call in progress", "Gespräch läuft", "Идёт разговор", "通话进行中"]),
        "mikrofon_kapali": metin(["Mikrofonun kapalı", "Your microphone is off", "Dein Mikrofon ist aus", "Микрофон выключен", "麦克风已关闭"]),
        "mikrofonu_kapat": metin(["Sustur", "Mute", "Stumm", "Без звука", "静音"]),
        "mikrofonu_ac": metin(["Sesi aç", "Unmute", "Ton an", "Включить", "取消静音"]),
        "bitir": metin(["Bitir", "Hang up", "Auflegen", "Завершить", "挂断"]),
        "bagli": metin(["Çağrı bekleniyor", "Waiting for calls", "Wartet auf Anrufe", "Ожидание вызовов", "等待来电"]),
        "bagli_alt": metin(["Arkadaşların seni arayabilir", "Your friends can call you", "Deine Freunde können dich anrufen", "Друзья могут тебе позвонить", "你的朋友可以呼叫你"]),
        "cik": metin(["Çıkış", "Quit", "Beenden", "Выход", "退出"]),
        "k_anlik": metin(["Ekran görüntüsü ve kayıt", "Screenshots and recordings", "Bildschirmfotos und Aufnahmen", "Снимки и записи экрана", "截图和录屏"]),
        "goruntu_al": metin(["Ekran görüntüsü", "Screenshot", "Bildschirmfoto", "Снимок", "截图"]),
        "ekran_yayin": metin(["Ekranın paylaşılıyor", "Your screen is being shared", "Dein Bildschirm wird geteilt", "Твой экран транслируется", "正在共享你的屏幕"]),
        "ekran_kayit": metin(["Ekran kaydediliyor", "Recording the screen", "Bildschirm wird aufgenommen", "Идёт запись экрана", "正在录屏"]),
        "ekran_ikisi": metin(["Ekranın paylaşılıyor ve kaydediliyor", "Sharing and recording your screen", "Bildschirm wird geteilt und aufgenommen", "Экран транслируется и записывается", "正在共享并录制屏幕"]),
        "yayini_durdur": metin(["Paylaşımı durdur", "Stop sharing", "Teilen beenden", "Остановить показ", "停止共享"]),
        "kaydi_bitir": metin(["Kaydı bitir", "Stop recording", "Aufnahme beenden", "Остановить запись", "停止录制"]),
        "anlik_gonder": metin(["Sohbete gönder", "Send to chat", "In den Chat", "В чат", "发送到聊天"]),
        "sil": metin(["Sil", "Delete", "Löschen", "Удалить", "删除"]),
        "cevapsiz": metin(["Cevapsız çağrı", "Missed call", "Verpasster Anruf", "Пропущенный вызов", "未接来电"]),
        "cevapla": metin(["Yanıtla", "Answer", "Annehmen", "Ответить", "接听"]),
        "baglaniyor": metin(["Bağlanıyor…", "Connecting…", "Verbinde …", "Подключение…", "正在连接…"]),
        "gos_ac": metin(["GOS'u aç", "Open GOS", "GOS öffnen", "Открыть GOS", "打开 GOS"]),
        "mikrofon": metin(["Mikrofon", "Microphone", "Mikrofon", "Микрофон", "麦克风"]),
        "hoparlor": metin(["Hoparlör", "Speaker", "Lautsprecher", "Динамик", "扬声器"]),
        "reddet": metin(["Reddet", "Decline", "Ablehnen", "Отклонить", "拒接"]),
        "kamerayla": metin(["Kamerayla", "With camera", "Mit Kamera", "С камерой", "开摄像头"]),
        "kamerasiz": metin(["Kamerasız", "Without camera", "Ohne Kamera", "Без камеры", "不开摄像头"]),
        "sesli": metin(["Sesli", "Voice", "Audio", "Голос", "语音"]), // bildirimdeki düğmeye uzunu sığmaz
    }));
}

/// Mikrofon iznini (gerekirse sorarak) alır.
pub fn mikrofon_izni() -> Result<(), String> {
    if cagir("izin", json!({ "ad": "mikrofon" }))? != true {
        return Err("Mikrofon izni verilmedi. Android ayarlarında GOS'a mikrofon izni ver.".into());
    }
    Ok(())
}

/// Görüşme (ya da "Sesimi dene") başlamadan: mikrofon izni ve görüşme ses yolu. Motor açılmadan önce çağrılır.
pub fn gorusme_basliyor(ad: &str) -> Result<(), String> {
    BASLATAN.store(SAYFA_NO.load(Ordering::SeqCst), Ordering::SeqCst);
    mikrofon_izni()?;
    // Sırayla: müzik hoparlörü bırakır, ses yolu değişir, sonra görüşmenin akışları açılır. Hepsi aynı anda olunca
    // bağlantı sesi takılıyor ve patlıyordu.
    crate::muzik::sus(true);
    crate::muzik::sustu();
    *GORUSME.lock().unwrap() = Some(ad.to_string());
    SESSIZ.store(false, Ordering::SeqCst);
    mokoko::audio::GORUSME.store(true, Ordering::SeqCst);
    uydur();
    iste("ses_otursun", json!({ "gorusme": true }));
    Ok(())
}

/// Görüşmeye girildi: sayfanın bilmesi gerekenler saklanır. Başlatan sayfa bu sırada gitmişse (ekran yeniden açılmışsa)
/// yenisi haber alıp devralır; görüşme arayüzsüz kalmaz.
pub fn girildi(app: &AppHandle, veri: Value) {
    *SAYFA.lock().unwrap() = Some(veri);
    if BASLATAN.load(Ordering::SeqCst) != SAYFA_NO.load(Ordering::SeqCst) {
        let _ = app.emit_to("main", "gorusme-var", ());
    }
}

/// Görüşme bitti ya da başlayamadı.
pub fn gorusme_bitti() {
    *SAYFA.lock().unwrap() = None;
    if GORUSME.lock().unwrap().take().is_some() {
        iste("bildirim_sil", json!({ "no": SOHBET }));
        mokoko::audio::GORUSME.store(false, Ordering::SeqCst);
        uydur();
        iste("ses_otursun", json!({ "gorusme": false }));
        crate::muzik::sus(false);
    }
}

pub fn sessiz(s: bool) {
    if SESSIZ.swap(s, Ordering::SeqCst) != s {
        uydur();
    }
}

// ── Çağrı ve mesaj bildirimleri ──────────────────────────────────────────────

pub fn cagri(g: &mokoko::ekip::GelenBilgi, gorsel: Option<Vec<u8>>) {
    let hat = g.ekip == "hat";
    iste("cagri", json!({
        "cagri": g.cagri,
        "ad": g.ad,
        "ekip": g.ekip_ad,
        "goruntulu": g.goruntulu,
        "alt": if g.goruntulu {
            metin(["Seni görüntülü arıyor", "Video calling you", "Videoanruf für dich", "Видеозвонок тебе", "邀请你视频通话"])
        } else if hat {
            metin(["Seni arıyor", "Calling you", "Ruft dich an", "Звонит тебе", "正在呼叫你"])
        } else {
            metin(["Seni çaldırıyor", "Ringing you", "Klingelt bei dir", "Вызывает тебя", "正在呼叫你"])
        },
        "gorsel": gorsel.map(|g| base64(&g)),
        "sesli": crate::sesler::acik(),
        "ekranda": gorunur(),
    }));
}

/// Bildirimlere izin var mı? Yoksa gelen çağrıyı Android göstermez; GOS ekrandaysa sayfa gösterir.
pub fn bildirim_acik() -> bool {
    cagir("izinler", json!({})).is_ok_and(|v| v["bildirim"] == true)
}

pub fn cagri_bitti(cevapsiz: Option<&str>) {
    iste("cagri_bitti", json!({ "cevapsiz": cevapsiz.is_some(), "ad": cevapsiz.unwrap_or_default() }));
}

/// Kişinin ya da ekibin mesaj bildirimi (kişi başına bir tane)
fn mesaj_no(kim: &str) -> i32 {
    kim.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as i32 | 0x4000_0000
}

/// Doğrudan mesaj geldi. Yazının kendisi bildirimde gösterilmez.
pub fn mesaj(no: &str, ad: &str) {
    iste("bildirim", json!({
        "no": mesaj_no(no),
        "baslik": if ad.is_empty() { no } else { ad },
        "metin": metin(["Sana mesaj gönderdi", "Sent you a message", "Hat dir geschrieben", "Отправляет тебе сообщение", "给你发了消息"]),
        "yazisma": format!("hat {no}"),
    }));
}

/// Ekip sohbetine mesaj geldi.
pub fn ekip_mesaji(id: &str, ekip: &str, kimden: &str) {
    let m = metin(["{} ekip sohbetine yazdı", "{} wrote in the team chat", "{} hat im Team-Chat geschrieben", "{}: сообщение в чате команды", "{} 在团队聊天中发了消息"]);
    iste("bildirim", json!({ "no": mesaj_no(id), "baslik": ekip, "metin": m.replace("{}", kimden), "yazisma": format!("ekip {id}") }));
}

/// Dokunulan mesaj bildiriminin yazışması ("hat <kimlik>" ya da "ekip <kimlik>"): sayfa hazır olunca alır.
static ACILACAK: Mutex<Option<String>> = Mutex::new(None);

#[tauri::command]
pub fn android_yazisma() -> Option<String> {
    ACILACAK.lock().unwrap().take()
}

/// Yazışma ekranda okundu: bildirimi kalkar.
pub fn mesaj_goruldu(kim: &str) {
    iste("bildirim_sil", json!({ "no": mesaj_no(kim) }));
}

/// "Görüşmenin sohbetine mesaj geldi" bildiriminin numarası (1-4: Bildirimler.kt)
const SOHBET: i32 = 5;

/// Görüşme arkadayken sohbetine mesaj geldi. Sesi görüşmenin içinde çalar; bu yalnızca görünür.
pub fn sohbet_mesaji() {
    let Some(ad) = GORUSME.lock().unwrap().clone().filter(|_| !gorunur()) else { return };
    iste("bildirim", json!({
        "no": SOHBET,
        "sessiz": true,
        "baslik": if ad.is_empty() { metin(["Görüşme", "Call", "Gespräch", "Разговор", "通话"]).into() } else { ad },
        "metin": metin(["Görüşmenin sohbetine mesaj geldi", "New message in the call's chat", "Neue Nachricht im Chat des Gesprächs", "Новое сообщение в чате разговора", "通话聊天中有新消息"]),
    }));
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for p in b.chunks(3) {
        let n = (p[0] as u32) << 16 | (*p.get(1).unwrap_or(&0) as u32) << 8 | *p.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= p.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

// ── Sistem işleri ────────────────────────────────────────────────────────────

/// Ortak İndirilenler klasörüne yazmadan önce (yalnızca Android 10 ve öncesinde sorulur)
pub fn depo_izni() -> Result<(), String> {
    match cagir("izin", json!({ "ad": "depo" }))? {
        Value::Bool(true) => Ok(()),
        _ => Err("Dosya kaydetme izni verilmedi.".into()),
    }
}

/// HTTPS isteği (Android'in kendi TLS'iyle); gövde `hedef` dosyasına yazılır. Durum kodunu döner.
pub fn http(adres: &str, hedef: &std::path::Path, sure: u32, en_cok: Option<u64>, kabul: &str) -> Result<u16, String> {
    let mut v = json!({ "adres": adres, "hedef": hedef.to_string_lossy(), "sure": sure, "kabul": kabul });
    if let Some(n) = en_cok {
        v["en_cok"] = n.into();
    }
    Ok(cagir("http", v)?.as_u64().unwrap_or(0) as u16)
}

// ── Arayüz komutları ─────────────────────────────────────────────────────────

/// Giriş ekranı geçilince: bildirim izni (gelen çağrılar için) istenir.
#[tauri::command]
pub async fn android_hazir() -> Result<bool, String> {
    crate::blocking(|| Ok(cagir("izin", json!({ "ad": "bildirim" }))? == true)).await
}

/// Önceki sayfanın başlattığı, süren görüşme (yoksa `null`). Daha giriliyorsa girilmesi beklenir.
#[tauri::command]
pub async fn android_gorusme() -> Option<Value> {
    let bekle = || {
        let (bu, bas) = (SAYFA_NO.load(Ordering::SeqCst), Instant::now());
        while GORUSME.lock().unwrap().is_some() && BASLATAN.load(Ordering::SeqCst) != bu && bas.elapsed() < Duration::from_secs(30) {
            let g = SAYFA.lock().unwrap().clone();
            if g.is_some() {
                return Ok(g);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(None)
    };
    crate::blocking(bekle).await.ok().flatten()
}

#[derive(serde::Serialize)]
pub struct Android {
    arka: bool,
    /// Pil kısıtlaması kaldırılmış
    pil: bool,
    bildirim: bool,
    /// Telefonun, uygulamaların kendiliğinden başlamasını engelleyen ayrı bir ayarı var (Honor, Huawei)
    baslatma: bool,
    ses_yolu: String,
}

#[tauri::command]
pub async fn android_durum() -> Result<Android, String> {
    crate::blocking(|| {
        let izin = cagir("izinler", json!({}))?;
        Ok(Android {
            arka: ARKA.load(Ordering::SeqCst),
            pil: pil_serbest(),
            bildirim: izin["bildirim"] == true,
            baslatma: izin["baslatma"] == true,
            ses_yolu: SES_YOLU.lock().unwrap().clone(),
        })
    })
    .await
}

/// "Arka planda bağlı kal" ayarı (arayüz `arka-bagli` olarak da saklar)
#[tauri::command]
pub async fn android_arka(acik: bool) -> Result<(), String> {
    crate::blocking(move || {
        ARKA.store(acik, Ordering::SeqCst);
        uydur();
        Ok(())
    })
    .await
}

/// Pil kısıtlamasını kaldırmak için Android'in onay penceresi. Yanıt: kaldırıldı mı
#[tauri::command]
pub async fn android_pil() -> Result<bool, String> {
    crate::blocking(|| {
        let v = cagir("pil", json!({ "iste": true }))? == true;
        SERBEST.store(v, Ordering::SeqCst);
        uydur();
        Ok(v)
    })
    .await
}

/// Sayfanın bir kez sorduğu şeyler: bu telefonda ilk kez mi soruluyor?
#[tauri::command]
pub async fn android_bir_kez(ad: String) -> Result<bool, String> {
    crate::blocking(move || Ok(cagir("bir_kez", json!({ "ad": ad }))? == true)).await
}

/// Telefonun bir ayar sayfasını açar: "bildirim" | "baslatma" (`Android::baslatma`) | "uygulama"
#[tauri::command]
pub async fn android_ayar(ne: String) -> Result<(), String> {
    crate::blocking(move || cagir("ayar_ac", json!({ "ne": ne })).map(drop)).await
}

#[tauri::command]
pub async fn android_hoparlor(acik: bool) -> Result<(), String> {
    crate::blocking(move || cagir("hoparlor", json!({ "acik": acik })).map(drop)).await
}
