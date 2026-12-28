//! Linux: görüntülü görüşme penceresinin görüntüleri. Herkesin kareleri burada çözülür ve sayfanın bildirdiği kutulara
//! GTK'nın çizim olayında çizilir (nedeni: bkz. `sahne`); sayfadaki adlar ve düğmeler de görüntülerin üstüne konur.
//! Yeni karede yalnızca o kişinin kutusu yeniden çizilir.
//!
//! Sayfa saydam değildir: WebKitGTK 2.50 saydam yerleri yeniden çizerken eskiyi silmiyor, kaybolan yazılar ve kutular
//! ekranda kalıp görüntüyü örtüyordu.

use crate::kamera::{anahtar_iste, yetmiyor, Kuyruk};
use crate::sahne::{sayfayi_ciz, Uyanik};
use gtk::prelude::*;
use gtk::{cairo, glib};
use mokoko::video::cozucu::Cozucu;
use mokoko::video::gst::Kare;
use mokoko::video::Bicim;
use std::collections::{HashMap, HashSet};
use std::f64::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use tauri::{AppHandle, WebviewWindow};
use webkit2gtk::WebView;

const DUVAR: &str = "gos-duvar";
/// Pencerenin ve kutuların rengi (kamera.css'teki)
const ZEMIN: (f64, f64, f64) = (8.0 / 255.0, 12.0 / 255.0, 20.0 / 255.0);
const KUTU: (f64, f64, f64) = (16.0 / 255.0, 24.0 / 255.0, 40.0 / 255.0);
const HALKA: (f64, f64, f64) = (61.0 / 255.0, 214.0 / 255.0, 140.0 / 255.0);
/// Kutular bu kadar süre kıpırdamayınca görüntüler yeni boyutta çözülür; o zamana dek eski kare ölçeklenir.
const DURULMA: Duration = Duration::from_millis(150);
/// Bu kadar süre kare gelmezse ekranın kararmasına karışılmaz.
const KARARMA: Duration = Duration::from_secs(5);

/// Sayfadaki bir kutu (CSS noktası)
#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Yer {
    id: String,
    x: f64,
    y: f64,
    en: f64,
    boy: f64,
    /// Köşelerinin yarıçapı (0: pencereyi dolduran görüntü)
    yaricap: f64,
    /// Büyük görüntünün üstünde, pencerenin köşesinde duran küçük kutu
    kose: bool,
    /// Görüntü kenarlarından kırpılarak kutuyu doldurur; yoksa tamamı görünür
    doldur: bool,
    ayna: bool,
    /// Konuşuyor: çerçevesi yanar
    halka: bool,
}

impl Yer {
    /// Görüntünün tamamının bu kutudaki boyutu (CSS noktası)
    fn sigan(&self, (en, boy): (u32, u32)) -> (f64, f64) {
        let (a, b) = (self.en / en.max(1) as f64, self.boy / boy.max(1) as f64);
        let k = if self.doldur { a.max(b) } else { a.min(b) };
        (en as f64 * k, boy as f64 * k)
    }

    /// Karelerin çözüleceği boyut (ekran pikseli). Yuvarlama yüzünden kenarda boş çizgi kalmasın diye biraz büyüktür,
    /// fazlası çizilirken kırpılır.
    fn hedef(&self, bicim: (u32, u32), olcek: f64) -> (u32, u32) {
        let (en, boy) = self.sigan(bicim);
        let cift = |x: f64| ((x * olcek).ceil() as u32 + 3) & !1;
        (cift(en), cift(boy))
    }

    /// Bölge (x, y, en, boy) bu kutunun içinde mi?
    fn icerir(&self, b: [f64; 4]) -> bool {
        b[0] >= self.x - 1.0 && b[1] >= self.y - 1.0 && b[0] + b[2] <= self.x + self.en + 1.0 && b[1] + b[3] <= self.y + self.boy + 1.0
    }
}

#[derive(Default)]
struct Ic {
    /// Kutular çizim sırasıyla
    yerler: Vec<(u64, Yer)>,
    /// Sayfanın görüntülerin üstüne gelen bölümleri: x, y, en, boy, köşe yarıçapı
    ustler: Vec<[f64; 5]>,
    /// Son görüntüler
    kareler: HashMap<u64, Kare>,
    /// İzlenen kişilerin yayınladığı görüntünün boyutu (0: henüz bilinmiyor)
    bicimler: HashMap<u64, (u32, u32)>,
    degisti: Option<Instant>,
}

pub struct Duvar {
    gorunum: glib::SendWeakRef<WebView>,
    ic: Mutex<Ic>,
    olcek: AtomicU32,
    /// Yeniden çizilecek kişiler (`None`: bütün pencere)
    istenen: Mutex<HashSet<Option<u64>>>,
    /// Bilgisayarda H.264 çözücü yok
    pub cozulemez: AtomicBool,
}

impl Duvar {
    /// Pencerenin görüntülerini çizmeye başlar (ana iş parçacığını bekler). Sayfa yeniden yüklenirse aynısı döner.
    pub fn kur(pencere: &WebviewWindow) -> Result<Arc<Duvar>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        pencere
            .with_webview(move |w| {
                let g = w.inner();
                if let Some(d) = unsafe { g.data::<Arc<Duvar>>(DUVAR) } {
                    let _ = tx.send(unsafe { d.as_ref() }.clone());
                    return;
                }
                let d = Arc::new(Duvar {
                    gorunum: g.downgrade().into(),
                    ic: Mutex::new(Ic::default()),
                    olcek: AtomicU32::new(g.scale_factor().max(1) as u32),
                    istenen: Mutex::new(HashSet::new()),
                    cozulemez: AtomicBool::new(false),
                });
                let c = d.clone();
                g.connect_draw(move |g, cr| {
                    c.ciz(g, cr);
                    glib::Propagation::Stop
                });
                unsafe { g.set_data(DUVAR, d.clone()) };
                g.queue_draw();
                let _ = tx.send(d);
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "Görüşme penceresi hazırlanamadı".to_string())
    }

    /// Sayfanın yerleşimi değişti.
    pub fn yerlestir(self: &Arc<Self>, yerler: Vec<Yer>, ustler: Vec<[f64; 5]>) {
        let yerler: Vec<(u64, Yer)> = yerler.into_iter().filter_map(|y| Some((u64::from_str_radix(&y.id, 16).ok()?, y))).collect();
        {
            let mut ic = self.ic.lock().unwrap();
            if ic.yerler == yerler && ic.ustler == ustler {
                return;
            }
            let boyut = |l: &[(u64, Yer)]| l.iter().map(|(k, y)| (*k, y.en.to_bits(), y.boy.to_bits(), y.doldur)).collect::<Vec<_>>();
            if boyut(&ic.yerler) != boyut(&yerler) {
                ic.degisti = Some(Instant::now());
            }
            (ic.yerler, ic.ustler) = (yerler, ustler);
        }
        self.cizdir(None);
    }

    /// Bu kişi izleniyor, yayınladığı boyut bu (0: henüz bilinmiyor). Görüntüsü geldiyse `true`
    pub fn izle(&self, kim: u64, boyut: (u32, u32)) -> bool {
        let mut ic = self.ic.lock().unwrap();
        let b = ic.bicimler.entry(kim).or_default();
        if boyut.0 > 0 && boyut.1 > 0 {
            *b = boyut;
        }
        b.0 > 0 && ic.kareler.contains_key(&kim)
    }

    /// Bu kişi artık izlenmiyor.
    pub fn sil(self: &Arc<Self>, kim: u64) {
        let mut ic = self.ic.lock().unwrap();
        ic.bicimler.remove(&kim);
        if ic.kareler.remove(&kim).is_some() {
            drop(ic);
            self.cizdir(None);
        }
    }

    /// Bu kişinin kareleri hangi boyutta çözülsün? (`ilk`: henüz çözülmüyor, yerleşimin durulması beklenmez.) Kişi
    /// izlenmiyorsa ya da yerleşim daha yeni değiştiyse `None`.
    fn boyutu(&self, kim: u64, ilk: bool) -> Option<(u32, u32)> {
        let ic = self.ic.lock().unwrap();
        let bicim = *ic.bicimler.get(&kim)?;
        if !ilk && ic.degisti.is_some_and(|t| t.elapsed() < DURULMA) {
            return None;
        }
        match ic.yerler.iter().find(|y| y.0 == kim) {
            Some((_, y)) if bicim.0 > 0 && y.en >= 1.0 && y.boy >= 1.0 => Some(y.hedef(bicim, self.olcek.load(Relaxed) as f64)),
            _ => ilk.then_some(if bicim.0 > 0 { bicim } else { (640, 360) }),
        }
    }

    fn izleniyor(&self, kim: u64) -> bool {
        self.ic.lock().unwrap().bicimler.contains_key(&kim)
    }

    /// Yeni görüntü (çözücünün iş parçacığından)
    fn goster(self: &Arc<Self>, kim: u64, kare: Kare) {
        let mut ic = self.ic.lock().unwrap();
        if !ic.bicimler.contains_key(&kim) {
            return;
        }
        let eski = ic.kareler.insert(kim, kare);
        drop(ic);
        self.cizdir(eski.is_some().then_some(kim));
    }

    fn cizdir(self: &Arc<Self>, kim: Option<u64>) {
        {
            let mut i = self.istenen.lock().unwrap();
            i.insert(kim);
            if i.len() > 1 {
                return; // çizim zaten istendi
            }
        }
        let d = self.clone();
        glib::idle_add_full(glib::Priority::HIGH_IDLE, move || {
            let istenen = std::mem::take(&mut *d.istenen.lock().unwrap());
            let Some(g) = d.gorunum.upgrade() else { return glib::ControlFlow::Break };
            if istenen.contains(&None) {
                g.queue_draw();
            } else {
                for (_, y) in d.ic.lock().unwrap().yerler.iter().filter(|(k, _)| istenen.contains(&Some(*k))) {
                    let (x, u) = (y.x.floor(), y.y.floor());
                    g.queue_draw_area(x as i32, u as i32, (y.x + y.en - x).ceil() as i32, (y.y + y.boy - u).ceil() as i32);
                }
            }
            glib::ControlFlow::Break
        });
    }

    fn ciz(&self, g: &WebView, cr: &cairo::Context) {
        let olcek = g.scale_factor().max(1);
        self.olcek.store(olcek as u32, Relaxed);
        let ic = self.ic.lock().unwrap();
        renk(cr, ZEMIN);
        let _ = cr.paint();
        let gorunen: Vec<(&Yer, &Kare, (u32, u32))> =
            ic.yerler.iter().filter_map(|(kim, y)| Some((y, ic.kareler.get(kim)?, *ic.bicimler.get(kim).filter(|b| b.0 > 0)?))).collect();
        // Altta sayfa: yenilenen bölge bir görüntünün içindeyse gerekmez.
        let bolgeler: Vec<[f64; 4]> = match cr.copy_clip_rectangle_list() {
            Ok(l) if !l.is_empty() => l.iter().map(|r| [r.x(), r.y(), r.width(), r.height()]).collect(),
            _ => match cr.clip_extents() {
                Ok((x1, y1, x2, y2)) => vec![[x1, y1, x2 - x1, y2 - y1]],
                Err(_) => return,
            },
        };
        for b in bolgeler.into_iter().filter(|b| !gorunen.iter().any(|(y, ..)| y.icerir(*b))) {
            sayfa(g, cr, [b[0], b[1], b[2], b[3], 0.0]);
        }
        for (y, k, bicim) in gorunen {
            kutuyu_ciz(cr, y, k, bicim, olcek as f64);
        }
        for u in &ic.ustler {
            sayfa(g, cr, *u);
        }
    }
}

fn renk(cr: &cairo::Context, (r, g, b): (f64, f64, f64)) {
    cr.set_source_rgb(r, g, b);
}

/// Sayfanın köşeleri yuvarlak bir bölümünden yenilenen kısım, çizilmiş olanın üstüne
fn sayfa(g: &WebView, cr: &cairo::Context, [x, y, en, boy, r]: [f64; 5]) {
    let _ = cr.save();
    yuvarlak(cr, x, y, en, boy, r);
    cr.clip();
    if cr.clip_extents().is_ok_and(|(x1, y1, x2, y2)| x2 > x1 && y2 > y1) {
        sayfayi_ciz(g, cr);
    }
    let _ = cr.restore();
}

/// Köşeleri `r` yuvarlak dikdörtgen
fn yuvarlak(cr: &cairo::Context, x: f64, y: f64, en: f64, boy: f64, r: f64) {
    cr.new_sub_path();
    if r <= 0.0 {
        return cr.rectangle(x, y, en, boy);
    }
    for (i, (kx, ky)) in [(x + en - r, y + r), (x + en - r, y + boy - r), (x + r, y + boy - r), (x + r, y + r)].into_iter().enumerate() {
        cr.arc(kx, ky, r, (i as f64 - 1.0) * FRAC_PI_2, i as f64 * FRAC_PI_2);
    }
    cr.close_path();
}

fn kutuyu_ciz(cr: &cairo::Context, y: &Yer, k: &Kare, bicim: (u32, u32), olcek: f64) {
    if k.piksel().len() < k.en as usize * k.boy as usize * 4 {
        return;
    }
    if y.kose {
        // Arkasındaki büyük görüntüden ayrılsın diye yumuşak gölgesi ve ince çerçevesi: iç içe çizgiler, iç yarıları
        // kutunun altında kalır
        for i in (1..=13).rev() {
            yuvarlak(cr, y.x, y.y, y.en, y.boy, y.yaricap);
            let (renk, saydamlik) = if i == 1 { (1.0, 0.18) } else { (0.0, 0.05) };
            cr.set_source_rgba(renk, renk, renk, saydamlik);
            cr.set_line_width(i as f64 * 2.0);
            let _ = cr.stroke();
        }
    }
    let _ = cr.save();
    yuvarlak(cr, y.x, y.y, y.en, y.boy, y.yaricap);
    cr.clip();
    if y.yaricap > 0.0 {
        renk(cr, KUTU);
        let _ = cr.paint();
    }
    let _ = cr.save();
    // Görüntü kutunun ortasındadır; çözülürken kenarında kalan boşluk kırpılır.
    let (en, boy) = y.sigan(bicim);
    let (ox, oy) = (y.x + y.en / 2.0, y.y + y.boy / 2.0);
    cr.rectangle(ox - en / 2.0, oy - boy / 2.0, en, boy);
    cr.clip();
    let (ken, kboy) = (k.en as f64, k.boy as f64);
    let hedef = y.hedef(bicim, olcek);
    let oran = if (k.en, k.boy) == hedef { 1.0 } else { (hedef.0 as f64 / ken).max(hedef.1 as f64 / kboy) };
    let yuzey = unsafe { cairo::ImageSurface::create_for_data_unsafe(k.piksel().as_ptr() as *mut u8, cairo::Format::Rgb24, k.en as i32, k.boy as i32, k.en as i32 * 4) };
    if let Ok(yuzey) = yuzey {
        cr.scale(1.0 / olcek, 1.0 / olcek);
        cr.translate((ox * olcek - ken * oran / 2.0).round(), (oy * olcek - kboy * oran / 2.0).round());
        if y.ayna {
            cr.translate(ken * oran, 0.0);
            cr.scale(-1.0, 1.0);
        }
        cr.scale(oran, oran);
        if cr.set_source_surface(&yuzey, 0.0, 0.0).is_ok() {
            cr.source().set_filter(cairo::Filter::Fast);
            cr.rectangle(0.0, 0.0, ken, kboy);
            let _ = cr.fill();
        }
        // Yüzey karenin belleğini gösteriyor: kare bırakılmadan önce bitmeli.
        renk(cr, ZEMIN);
        yuzey.finish();
    }
    let _ = cr.restore();
    if y.halka {
        yuvarlak(cr, y.x + 1.5, y.y + 1.5, y.en - 3.0, y.boy - 3.0, (y.yaricap - 1.5).max(0.0));
        renk(cr, HALKA);
        cr.set_line_width(3.0);
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

/// Kareleri çözüp `duvar`a çizdirir; pencere kapanınca (kuyruk bırakılınca) kendiliğinden biter.
pub fn baslat(duvar: Arc<Duvar>, kuyruk: Weak<Kuyruk>, app: AppHandle) {
    let _ = std::thread::Builder::new().name("gos-gorusme".into()).spawn(move || calis(&duvar, &kuyruk, &app));
}

fn calis(duvar: &Arc<Duvar>, kuyruk: &Weak<Kuyruk>, app: &AppHandle) {
    let mut cozuculer: HashMap<u64, Cozucu> = HashMap::new();
    let mut hatalar: HashMap<u64, Vec<Instant>> = HashMap::new();
    let mut atlama: HashMap<u64, Instant> = HashMap::new();
    let mut son_kare: Option<Instant> = None;
    let mut _uyanik: Option<Uyanik> = None;
    while let Some(q) = kuyruk.upgrade() {
        let (kareler, tasti) = q.al(Duration::from_millis(250));
        cozuculer.retain(|kim, _| duvar.izleniyor(*kim));
        if !kareler.is_empty() {
            if son_kare.replace(Instant::now()).is_none() {
                _uyanik = Uyanik::al(crate::metin(["Görüntülü görüşme", "Video call", "Videoanruf", "Видеозвонок", "视频通话"]));
            }
        } else if son_kare.is_some_and(|t| t.elapsed() > KARARMA) {
            (son_kare, _uyanik) = (None, None);
        }
        if tasti {
            anahtar_iste(app, None);
        }
        let mut sorunlu: HashMap<u64, String> = HashMap::new();
        for (kim, f) in kareler {
            if f.key && !cozuculer.contains_key(&kim) {
                let Some(boyut) = duvar.boyutu(kim, true) else { continue };
                let d = duvar.clone();
                let c = Cozucu::yeni(Bicim::H264, boyut, 1, Arc::new(move |k| d.goster(kim, k)));
                duvar.cozulemez.store(c.is_none(), Relaxed);
                cozuculer.extend(c.map(|c| (kim, c)));
            }
            if let Some(Err(e)) = cozuculer.get_mut(&kim).filter(|_| !sorunlu.contains_key(&kim)).map(|c| c.ver(&f.data)) {
                sorunlu.insert(kim, e);
            }
        }
        for (kim, c) in &mut cozuculer {
            if let Some(b) = duvar.boyutu(*kim, false) {
                c.boyutla(b);
            }
            let (bekleyen, sure) = c.bekleyen();
            if let Some(e) = c.hata().or_else(|| (!c.cikti() && bekleyen >= 10 && sure > Duration::from_secs(2)).then(|| "görüntü çıkmıyor".into())) {
                sorunlu.entry(*kim).or_insert(e);
            } else if bekleyen >= 30 && sure > Duration::from_secs(1) && atlama.get(kim).is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                // Yetişemiyor: bekleyenler çözülürken anahtar kare istenir, ona atlanır.
                atlama.insert(*kim, Instant::now());
                yetmiyor(app, *kim);
                anahtar_iste(app, Some(*kim));
            }
        }
        for (kim, neden) in sorunlu {
            if std::env::var_os("GOS_GST").is_some() {
                eprintln!("çözücü: {neden}");
            }
            // Hiç görüntü vermediyse ya da sık hata veriyorsa sıradaki çözücü denenir.
            let h = hatalar.entry(kim).or_default();
            h.retain(|t| t.elapsed() < Duration::from_secs(30));
            h.push(Instant::now());
            let c = cozuculer.remove(&kim);
            if let Some(c) = c.filter(|c| !c.cikti() || h.len() >= 3) {
                h.clear();
                c.bozuk();
            }
            anahtar_iste(app, Some(kim));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yerlesim() {
        let y = |en, boy, doldur| Yer { id: "1".into(), x: 0.0, y: 0.0, en, boy, yaricap: 0.0, kose: false, doldur, ayna: false, halka: false };
        assert_eq!(y(960.0, 640.0, false).sigan((1280, 720)), (960.0, 540.0));
        assert_eq!(y(960.0, 540.0, true).sigan((640, 480)), (960.0, 720.0));
        assert_eq!(y(960.0, 540.0, false).sigan((720, 1280)), (303.75, 540.0));
        // Çözülen kare her zaman gerekenden birkaç nokta büyüktür
        for (en, boy, o) in [(961.0, 541.3, 1.0), (300.5, 170.0, 2.0), (97.0, 400.0, 1.0)] {
            for d in [false, true] {
                let y = y(en, boy, d);
                let ((a, b), (c, e)) = (y.sigan((848, 480)), y.hedef((848, 480), o));
                assert!(c as f64 >= a * o + 2.0 && e as f64 >= b * o + 2.0 && c as f64 <= a * o + 4.0 && c % 2 == 0 && e % 2 == 0);
            }
        }
        assert!(y(100.4, 50.0, true).icerir([0.0, 0.0, 101.0, 50.0]) && !y(100.0, 50.0, true).icerir([0.0, 0.0, 102.0, 50.0]));
    }
}
