//! Android'e özgü işler: Kotlin tarafıyla köprü (`gui/android/…/Kopru.kt`), arka plan hizmeti, bildirimler, izinler.
//!
//! `cagir` Kotlin'den bir iş ister ve bitmesini bekler (arayüz iş parçacığından çağrılmaz). Kotlin'in haberleri `olay`a
//! gelir; orada beklenmez, iş ayrı bir iş parçacığında yapılır.

use crate::{metin, AppState};
use jni::objects::{GlobalRef, JByteBuffer, JClass, JString, JValue};
use jni::sys::{jboolean, jint, jlong};
use jni::{JNIEnv, JavaVM};
use mokoko::video::android as ekran;
use mokoko::video::pipeline::PipeInfo;
use mokoko::video::Bicim;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};

static KOPRU: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Ana ekran görünüyor mu (ekransız başlangıçta: hayır)
static GORUNUR: AtomicBool = AtomicBool::new(false);
/// Ayar: ekranda değilken de bağlı kal (aramalar ve ekip çağrıları gelsin)
static ARKA: AtomicBool = AtomicBool::new(true);
/// Süren görüşmenin adı
static GORUSME: Mutex<Option<String>> = Mutex::new(None);
static SESSIZ: AtomicBool = AtomicBool::new(false);
/// Sayfanın süren görüşme hakkında bildikleri: ekran kapanıp yeniden açılınca sayfa görüşmeye dönebilsin (diske yazılmaz)
static SAYFA: Mutex<Option<Value>> = Mutex::new(None);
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
extern "system" fn Java_com_mokoko_app_Kopru_olay(mut env: JNIEnv, _: JClass, ad: JString, veri: JString) {
    let mut al = |s: &JString| env.get_string(s).map(|s| String::from(s)).unwrap_or_default();
    let (ad, veri) = (al(&ad), al(&veri));
    let veri: Value = serde_json::from_str(&veri).unwrap_or_default();
    if ad == "gorunur" {
        GORUNUR.store(veri["acik"] == true, Ordering::SeqCst); // sırası bozulmasın: hemen
    }
    std::thread::spawn(move || match APP.get() {
        Some(app) => olay(app, &ad, &veri),
        None => ekransiz_olay(&ad, &veri),
    });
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
    // Sayfanın seçtiği gibi: kayıtlı dil, yoksa telefonunki, o da yoksa İngilizce
    let dil = crate::veri::ayar("dil").and_then(|d| d.as_str().map(String::from)).unwrap_or_else(|| sistem_dili.into());
    crate::dil_sec(if ["tr", "en", "de", "ru", "zh"].contains(&dil.as_str()) { &dil } else { "en" });
    crate::sesler::acik_ayarla(!kapali("efektSes"));
    metinler();
    crate::ekip::ekransiz_baslat();
    hizmeti_uydur();
    true
}

fn ekransiz_olay(ad: &str, veri: &Value) {
    match ad {
        "cagri" => {
            if let Some(c) = veri["cagri"].as_str() {
                crate::ekip::ekransiz_yanitla(c, veri["ac"] == true);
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

// ── Ekran paylaşımı (Ekran.kt): Kotlin'in kendi iş parçacıklarından gelir, kareler kopyalanmadan okunur ──

/// `b`deki `[bas, bas + n)` baytları
unsafe fn dilim<'a>(env: &JNIEnv, b: &'a JByteBuffer, bas: jint, n: jint) -> Option<&'a [u8]> {
    let (p, sig) = (env.get_direct_buffer_address(b).ok()?, env.get_direct_buffer_capacity(b).ok()?);
    let (bas, n) = (usize::try_from(bas).ok()?, usize::try_from(n).ok()?);
    (bas.checked_add(n)? <= sig).then(|| std::slice::from_raw_parts(p.add(bas), n))
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinIstek(_: JNIEnv, _: JClass) -> jlong {
    ekran::istek()
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinKare(env: JNIEnv, _: JClass, b: JByteBuffer, bas: jint, n: jint, bayrak: jint, ms: jint) {
    // Güvenli: MediaCodec'in arabelleği bu çağrı bitene kadar bırakılmaz.
    if let Some(d) = unsafe { dilim(&env, &b, bas, n) } {
        ekran::kare(d, bayrak & 1 != 0, bayrak & 2 != 0, ms as u32);
    }
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinBoyut(_: JNIEnv, _: JClass, en: jint, boy: jint, fps: jint) {
    ekran::boyut(en as u32, boy as u32, fps as u32);
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinDurdu(mut env: JNIEnv, _: JClass, neden: JString) {
    ekran::durdu(env.get_string(&neden).map(String::from).unwrap_or_default());
}

#[no_mangle]
extern "system" fn Java_com_mokoko_app_Kopru_yayinSes(env: JNIEnv, _: JClass, b: JByteBuffer, n: jint) {
    if let Some(d) = unsafe { dilim(&env, &b, 0, n) } {
        let pcm: Vec<i16> = d.chunks_exact(2).map(|x| i16::from_ne_bytes([x[0], x[1]])).collect();
        mokoko::video::ses::ver(&pcm);
    }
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
                crate::anlik::gorundu();
                hizmeti_uydur(); // arka plandayken başlatılamadıysa
            } else {
                // Android süreci haber vermeden kapatabilir.
                let _ = crate::veri::kaydet_simdi();
            }
        }
        "cagri" => {
            let (Some(c), ac) = (veri["cagri"].as_str(), veri["ac"] == true) else { return };
            crate::ekip::yanitla(app, c, ac);
        }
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
    hizmeti_uydur();
}

/// Tauri; ekran hiç açılmadıysa yok
pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

pub fn gorunur() -> bool {
    GORUNUR.load(Ordering::SeqCst)
}

/// Ekran kapatılınca süreç yaşasın mı (görüşme sürüyor ya da çağrı bekleniyor)?
pub fn yasasin() -> bool {
    ARKA.load(Ordering::SeqCst) || GORUSME.lock().unwrap().is_some()
}

/// Bildirimlerin yazıları (dil değişince yeniden verilir)
pub fn metinler() {
    iste("metinler", json!({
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
        "bagli_alt": metin(["Arkadaşların seni arayabilir", "Your friends can call you", "Deine Freunde können dich anrufen", "Друзья могут вам позвонить", "你的朋友可以呼叫你"]),
        "cik": metin(["Çıkış", "Quit", "Beenden", "Выход", "退出"]),
        "k_anlik": metin(["Ekran görüntüsü ve kayıt", "Screenshots and recordings", "Bildschirmfotos und Aufnahmen", "Снимки и записи экрана", "截图和录屏"]),
        "goruntu_al": metin(["Ekran görüntüsü", "Screenshot", "Bildschirmfoto", "Снимок", "截图"]),
        "ekran_yayin": metin(["Ekranın paylaşılıyor", "Your screen is being shared", "Dein Bildschirm wird geteilt", "Ваш экран транслируется", "正在共享你的屏幕"]),
        "ekran_kayit": metin(["Ekran kaydediliyor", "Recording the screen", "Bildschirm wird aufgenommen", "Идёт запись экрана", "正在录屏"]),
        "ekran_ikisi": metin(["Ekranın paylaşılıyor ve kaydediliyor", "Sharing and recording your screen", "Bildschirm wird geteilt und aufgenommen", "Экран транслируется и записывается", "正在共享并录制屏幕"]),
        "yayini_durdur": metin(["Paylaşımı durdur", "Stop sharing", "Teilen beenden", "Остановить показ", "停止共享"]),
        "kaydi_bitir": metin(["Kaydı bitir", "Stop recording", "Aufnahme beenden", "Остановить запись", "停止录制"]),
        "anlik_gonder": metin(["Sohbete gönder", "Send to chat", "In den Chat", "В чат", "发送到聊天"]),
        "sil": metin(["Sil", "Delete", "Löschen", "Удалить", "删除"]),
        "cevapsiz": metin(["Cevapsız çağrı", "Missed call", "Verpasster Anruf", "Пропущенный вызов", "未接来电"]),
        "cevapla": metin(["Cevapla", "Answer", "Annehmen", "Ответить", "接听"]),
        "baglaniyor": metin(["Bağlanıyor…", "Connecting…", "Verbinde …", "Подключение…", "正在连接…"]),
        "gos_ac": metin(["GOS'u aç", "Open GOS", "GOS öffnen", "Открыть GOS", "打开 GOS"]),
        "mikrofon": metin(["Mikrofon", "Microphone", "Mikrofon", "Микрофон", "麦克风"]),
        "hoparlor": metin(["Hoparlör", "Speaker", "Lautsprecher", "Динамик", "扬声器"]),
        "reddet": metin(["Reddet", "Decline", "Ablehnen", "Отклонить", "拒接"]),
    }));
}

fn hizmeti_uydur() {
    let g = GORUSME.lock().unwrap().clone();
    iste("hizmet", json!({
        "arka": ARKA.load(Ordering::SeqCst),
        "gorusme": g.is_some(),
        "baslik": g.unwrap_or_default(),
        "sessiz": SESSIZ.load(Ordering::SeqCst),
    }));
}

/// Görüşme (ya da "Sesimi dene") başlamadan: mikrofon izni ve görüşme ses yolu. Motor açılmadan önce çağrılır.
pub fn gorusme_basliyor(ad: &str) -> Result<(), String> {
    if cagir("izin", json!({ "ad": "mikrofon" }))? != true {
        return Err("Mikrofon izni verilmedi. Android ayarlarında GOS'a mikrofon izni ver.".into());
    }
    *GORUSME.lock().unwrap() = Some(ad.to_string());
    SESSIZ.store(false, Ordering::SeqCst);
    mokoko::audio::GORUSME.store(true, Ordering::SeqCst);
    hizmeti_uydur();
    Ok(())
}

/// Görüşme bitti ya da başlayamadı.
pub fn gorusme_bitti() {
    *SAYFA.lock().unwrap() = None;
    if GORUSME.lock().unwrap().take().is_some() {
        mokoko::audio::GORUSME.store(false, Ordering::SeqCst);
        hizmeti_uydur();
    }
}

pub fn sessiz(s: bool) {
    if SESSIZ.swap(s, Ordering::SeqCst) != s && GORUSME.lock().unwrap().is_some() {
        hizmeti_uydur();
    }
}

// ── Çağrı ve mesaj bildirimleri ──────────────────────────────────────────────

pub fn cagri(g: &mokoko::ekip::GelenBilgi, gorsel: Option<Vec<u8>>) {
    let hat = g.ekip == "hat";
    iste("cagri", json!({
        "cagri": g.cagri,
        "ad": g.ad,
        "ekip": g.ekip_ad,
        "alt": if hat {
            metin(["Seni arıyor", "Calling you", "Ruft dich an", "Звонит вам", "正在呼叫你"])
        } else {
            metin(["Seni çaldırıyor", "Ringing you", "Klingelt bei dir", "Вызывает вас", "正在呼叫你"])
        },
        "gorsel": gorsel.map(|g| base64(&g)),
        "sesli": crate::sesler::acik(),
    }));
}

pub fn cagri_bitti(cevapsiz: Option<&str>) {
    iste("cagri_bitti", json!({ "cevapsiz": cevapsiz.is_some(), "ad": cevapsiz.unwrap_or_default() }));
}

/// Doğrudan mesaj geldi. Yazının kendisi bildirimde gösterilmez.
pub fn mesaj(no: &str, ad: &str) {
    let n = no.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as i32 | 0x4000_0000;
    iste("bildirim", json!({
        "no": n,
        "baslik": if ad.is_empty() { no } else { ad },
        "metin": metin(["Sana mesaj gönderdi", "Sent you a message", "Hat dir geschrieben", "Отправляет вам сообщение", "给你发了消息"]),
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

#[tauri::command]
pub fn android_gorusme_yaz(app: AppHandle, veri: Value) {
    if app.state::<AppState>().inner.lock().unwrap().engine.is_some() {
        *SAYFA.lock().unwrap() = Some(veri);
    }
}

/// Süren görüşme (yoksa `null`)
#[tauri::command]
pub fn android_gorusme(app: AppHandle) -> Option<Value> {
    app.state::<AppState>().inner.lock().unwrap().engine.as_ref()?;
    SAYFA.lock().unwrap().clone()
}

#[derive(serde::Serialize)]
pub struct Android {
    arka: bool,
    /// Pil kısıtlaması kaldırılmış
    pil: bool,
    ses_yolu: String,
}

#[tauri::command]
pub async fn android_durum() -> Result<Android, String> {
    crate::blocking(|| {
        Ok(Android { arka: ARKA.load(Ordering::SeqCst), pil: cagir("pil", json!({ "iste": false }))? == true, ses_yolu: SES_YOLU.lock().unwrap().clone() })
    })
    .await
}

/// "Arka planda bağlı kal" ayarı (arayüz `arka-bagli` olarak da saklar)
#[tauri::command]
pub async fn android_arka(acik: bool) -> Result<(), String> {
    crate::blocking(move || {
        ARKA.store(acik, Ordering::SeqCst);
        hizmeti_uydur();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn android_pil() -> Result<(), String> {
    crate::blocking(|| cagir("pil", json!({ "iste": true })).map(drop)).await
}

#[tauri::command]
pub async fn android_hoparlor(acik: bool) -> Result<(), String> {
    crate::blocking(move || cagir("hoparlor", json!({ "acik": acik })).map(drop)).await
}
