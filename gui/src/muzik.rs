//! Fon müziği. Açılışta videonun film müziği videoyla aynı anda başlar (video dosyasında ses yoktur), sonuna doğru aynı
//! tondaki uzun parçaya yumuşakça geçer; giriş ve mod seçiminde o sürer. Mod seçilince o modun müziği devralır ve
//! görüşme başlayana kadar döner. Hangisinin çalacağını arayüz söyler (app.js: `muzikGuncelle`).
//!
//! Parçalar Opus'tur ve çalındıkça çözülür. Sayfada çalınırken çözülmüş halleri 12–18 MB tutuyor, tarayıcı ses için ayrı
//! bir süreç açıyor, WebKitGTK'da da işlemcinin bir çekirdeğinin %12'si gidiyordu.
//! Uzun parçaları araclar/fon_muzigi.py üretir.

use mokoko::codec::{Decoder, FRAME};
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const HIZ: usize = 48_000;
/// Ses düzeyi bu kadar karede bir hesaplanır (10 ms); arası doğrusaldır.
const BLOK: usize = HIZ / 100;
/// Uzun parçalar döngüdür; dosyanın başında ve sonunda bu kadar devamı vardır (dönüşte boşluk olmaz).
const PAY: usize = HIZ / 2;
/// Film müziğinden uzun parçaya geçiş (videonun 6,5. ve 10. saniyeleri)
const GECIS: Range<usize> = HIZ * 13 / 2..HIZ * 10;

const FILM: &[u8] = include_bytes!("../ses/acilis.ogg");

/// Uzun parçanın dosyası, döngüsünün boyu ve ses düzeyi
fn uzun(ad: &str) -> Option<(&'static [u8], usize, f32)> {
    Some(match ad {
        "giris" => (include_bytes!("../ses/giris.ogg"), HIZ * 96, 0.8),
        "normal" => (include_bytes!("../ses/normal.ogg"), HIZ * 64, 0.75),
        "ghost" => (include_bytes!("../ses/ghost.ogg"), HIZ * 64, 0.75),
        _ => return None,
    })
}

/// Ogg dosyasındaki paketler, sırayla
struct Ogg {
    veri: &'static [u8],
    /// Sıradaki sayfanın, okunan sayfada da sıradaki parçanın yeri
    sayfa: usize,
    yer: usize,
    /// Okunan sayfada kalan parçaların boyları
    boylar: &'static [u8],
}

impl Ogg {
    fn ac(veri: &'static [u8]) -> Ogg {
        Ogg { veri, sayfa: 0, yer: 0, boylar: &[] }
    }

    /// Sıradaki paketi `p`ye yazar; dosya bittiyse `false`.
    fn paket(&mut self, p: &mut Vec<u8>) -> bool {
        p.clear();
        loop {
            while let Some((&n, kalan)) = self.boylar.split_first() {
                p.extend_from_slice(&self.veri[self.yer..][..n as usize]);
                self.yer += n as usize;
                self.boylar = kalan;
                // 255: paketin devamı var (sonraki sayfada da olabilir)
                if n < 255 {
                    return true;
                }
            }
            let bas = self.sayfa + 27;
            let Some(&adet) = self.veri.get(bas - 1) else { return false };
            self.boylar = &self.veri[bas..][..adet as usize];
            self.yer = bas + adet as usize;
            self.sayfa = self.yer + self.boylar.iter().map(|n| *n as usize).sum::<usize>();
        }
    }
}

/// Çalınan dosya
struct Parca {
    ogg: Ogg,
    coz: Decoder,
    paket: Vec<u8>,
    /// Son çözülen paket ve çalınmamış kareleri
    ses: [f32; FRAME * 2],
    kalan: Range<usize>,
    /// Çalınacak ilk kare; `boy` kare sonra yeniden oraya dönülür.
    bas: usize,
    boy: usize,
    /// `bas`tan beri çalınan kare
    yer: usize,
}

impl Parca {
    fn ac(veri: &'static [u8], bas: usize, boy: usize) -> Option<Parca> {
        let mut p = Parca { ogg: Ogg::ac(veri), coz: Decoder::new_stereo().ok()?, paket: Vec::new(), ses: [0.0; FRAME * 2], kalan: 0..0, bas, boy, yer: 0 };
        p.basa_don();
        Some(p)
    }

    fn basa_don(&mut self) {
        self.ogg = Ogg::ac(self.ogg.veri);
        // İlk iki paket başlıktır; ilkinde, çözücünün başta vereceği fazladan kare sayısı yazar.
        self.ogg.paket(&mut self.paket);
        let mut at = self.bas + u16::from_le_bytes([self.paket[10], self.paket[11]]) as usize;
        self.ogg.paket(&mut self.paket);
        (self.kalan, self.yer) = (0..0, 0);
        while at > 0 && self.hazir() {
            let n = at.min(self.kalan.len());
            self.kalan.start += n;
            at -= n;
        }
    }

    /// Çalınacak kare yoksa sıradaki paketi çözer; dosya bittiyse `false`.
    fn hazir(&mut self) -> bool {
        if self.kalan.is_empty() {
            if !self.ogg.paket(&mut self.paket) {
                return false;
            }
            self.kalan = 0..self.coz.decode(&self.paket, &mut self.ses);
        }
        true
    }

    /// Sıradaki sesi, düzeyi `a`dan `b`ye giderek `x`e ekler; dosya bittiyse `false`.
    fn ekle(&mut self, x: &mut [f32], a: f32, b: f32) -> bool {
        let (boy, mut i) = (x.len() / 2, 0);
        while i < boy {
            if self.yer == self.boy {
                self.basa_don();
            }
            if !self.hazir() {
                return false;
            }
            let n = (boy - i).min(self.kalan.len()).min(self.boy - self.yer);
            let kaynak = self.ses[self.kalan.start * 2..][..n * 2].chunks_exact(2);
            for (j, (y, s)) in x[i * 2..][..n * 2].chunks_exact_mut(2).zip(kaynak).enumerate() {
                let k = a + (b - a) * (i + j) as f32 / boy as f32;
                y[0] += s[0] * k;
                y[1] += s[1] * k;
            }
            i += n;
            self.yer += n;
            self.kalan.start += n;
        }
        true
    }
}

/// Yavaşça değişen ses düzeyi
struct Duzey {
    su: f32,
    hedef: f32,
    adim: f32,
}

impl Duzey {
    fn git(&mut self, hedef: f32, sn: f32) {
        self.hedef = hedef;
        self.adim = (hedef - self.su).abs() * BLOK as f32 / (sn * HIZ as f32);
    }
    /// Bir blok ilerler: bloğun başındaki ve sonundaki düzey.
    fn ilerle(&mut self) -> (f32, f32) {
        let a = self.su;
        self.su = if (self.hedef - a).abs() <= self.adim { self.hedef } else { a + self.adim.copysign(self.hedef - a) };
        (a, self.su)
    }
    fn sustu(&self) -> bool {
        self.su == 0.0 && self.hedef == 0.0
    }
}

/// Başlamış bir müzik; yerine başkası geçince yavaşça söner.
struct Calan {
    duzey: Duzey,
    uzun: Parca,
    /// Film müziği ve videonun o anki karesi
    film: Option<(Parca, usize)>,
}

impl Calan {
    /// `film`: giriş videosu, söylendiği anda şu saniyesindeydi. `once`: bu müzikten önce çalınacak kare sayısı.
    fn basla(ad: &str, film: Option<(f64, Instant)>, once: usize) -> Option<Calan> {
        let (veri, boy, ses) = uzun(ad)?;
        let video = film.map_or(usize::MAX, |(sn, an)| ((sn + an.elapsed().as_secs_f64()) * HIZ as f64) as usize + once);
        let film = if video < GECIS.start { Some((Parca::ac(FILM, video, usize::MAX)?, video)) } else { None };
        let mut duzey = Duzey { su: 0.0, hedef: 0.0, adim: 0.0 };
        duzey.git(ses, if film.is_none() { 2.0 } else if video > HIZ / 4 { 0.6 } else { 0.02 });
        Some(Calan { duzey, uzun: Parca::ac(veri, PAY, boy)?, film })
    }

    fn ekle(&mut self, x: &mut [f32], pencere: (f32, f32)) {
        let (a, b) = self.duzey.ilerle();
        let (a, b) = (a * pencere.0, b * pencere.1);
        let Some((film, video)) = &mut self.film else {
            self.uzun.ekle(x, a, b);
            return;
        };
        // Eşit güçlü çapraz geçiş: toplam düzey düşmeden biri söner, öbürü açılır.
        let aci = |t: usize| (t.saturating_sub(GECIS.start) as f32 / GECIS.len() as f32).min(1.0) * FRAC_PI_2;
        let (u, v) = (aci(*video), aci(*video + x.len() / 2));
        let surer = film.ekle(x, a * u.cos(), b * v.cos());
        if v > 0.0 {
            self.uzun.ekle(x, a * u.sin(), b * v.sin());
        }
        *video += x.len() / 2;
        if !surer || *video >= GECIS.end {
            self.film = None;
        }
    }
}

struct Durum {
    /// Çalması istenen parça
    istenen: Option<String>,
    /// İstenen parça henüz başlamadıysa: giriş videosunun nerede olduğu
    siradaki: Option<Option<(f64, Instant)>>,
    calanlar: Vec<Calan>,
    /// Pencere görünmüyorsa ya da müzik susturulduysa 0'a iner; orada müzik olduğu yerde bekler.
    pencere: Duzey,
    gorunur: bool,
    /// Telefonda görüşme sürüyor ya da başlıyor
    sus: bool,
    /// Hoparlör iş parçacığı çalışıyor
    calisiyor: bool,
}

static DURUM: Mutex<Durum> = Mutex::new(Durum::yeni());

impl Durum {
    const fn yeni() -> Durum {
        let pencere = Duzey { su: 1.0, hedef: 1.0, adim: 1.0 };
        Durum { istenen: None, siradaki: None, calanlar: Vec::new(), pencere, gorunur: true, sus: false, calisiyor: false }
    }

    /// Dönen: hoparlör iş parçacığı başlatılmalı mı?
    fn iste(&mut self, parca: Option<String>, film: Option<f64>, gorunur: bool) -> bool {
        if parca != self.istenen || film.is_some() {
            let sn = if film.is_some() { 0.15 } else if parca.is_some() { 1.6 } else { 0.5 };
            self.calanlar.iter_mut().for_each(|c| c.duzey.git(0.0, sn));
            self.siradaki = parca.is_some().then(|| film.map(|sn| (sn, Instant::now())));
            self.istenen = parca;
        }
        self.gorunur = gorunur;
        self.ac_kapa(0.15)
    }

    /// Müzik `sn` saniyede susar ya da kaldığı yerden döner. Dönen: hoparlör iş parçacığı başlatılmalı mı?
    fn ac_kapa(&mut self, sn: f32) -> bool {
        let acik = self.gorunur && !self.sus;
        self.pencere.git(acik as u8 as f32, sn);
        if self.calisiyor {
            return false;
        }
        if !acik {
            self.pencere.su = 0.0;
        }
        self.calisiyor = self.calacak();
        self.calisiyor
    }

    /// Yeni açılacak bir hoparlörde çalacak bir şey var mı? (Sönmekte olan artık sönmüş sayılır.)
    fn calacak(&mut self) -> bool {
        self.calanlar.retain(|c| c.duzey.hedef > 0.0);
        self.pencere.hedef > 0.0 && (self.siradaki.is_some() || !self.calanlar.is_empty())
    }

    /// Hoparlörün istediği sesi `x`e ekler; çalacak bir şey kalmayınca `false`.
    fn ver(&mut self, x: &mut [f32], once: usize) -> bool {
        if let (Some(film), Some(ad)) = (self.siradaki.take(), &self.istenen) {
            self.calanlar.extend(Calan::basla(ad, film, once));
        }
        for blok in x.chunks_mut(BLOK * 2) {
            if self.calanlar.is_empty() || self.pencere.sustu() {
                self.calisiyor = false;
                return false;
            }
            let pencere = self.pencere.ilerle();
            self.calanlar.retain_mut(|c| {
                c.ekle(blok, pencere);
                !c.duzey.sustu()
            });
        }
        true
    }
}

/// Şu an çalması gereken müzik: `giris`, `normal`, `ghost` ya da hiçbiri. `film`: giriş videosu baştan oynamaya başladı
/// ve şu saniyesinde. `gorunur`: pencere görünmüyorsa müzik duraklar.
#[tauri::command]
pub fn muzik(parca: Option<String>, film: Option<f64>, gorunur: bool) {
    let basla = DURUM.lock().unwrap().iste(parca, film, gorunur);
    if basla {
        baslat();
    }
}

/// Müziğin açık tuttuğu hoparlör akışları
static AKIS: AtomicUsize = AtomicUsize::new(0);

fn baslat() {
    let _ = std::thread::Builder::new().name("gos-muzik".into()).spawn(|| loop {
        AKIS.fetch_add(1, Ordering::SeqCst);
        let r = mokoko::fon::cal(|x, once| DURUM.lock().unwrap().ver(x, once));
        AKIS.fetch_sub(1, Ordering::SeqCst);
        let Err(e) = r else { break };
        eprintln!("Fon müziği çalınamıyor: {e}");
        std::thread::sleep(Duration::from_secs(5));
        let mut d = DURUM.lock().unwrap();
        d.calisiyor = d.calacak();
        if !d.calisiyor {
            break;
        }
    });
}

/// Telefonda görüşme başlarken ses yolu değişir; o anda çalan müzik cızırdıyor, bağlantı sesine karışıyordu. Bu yüzden
/// önce müzik söner ve hoparlörü bırakır; `false`: görüşme bitti ya da başlayamadı, kaldığı yerden döner.
#[cfg(target_os = "android")]
pub fn sus(evet: bool) {
    let basla = {
        let mut d = DURUM.lock().unwrap();
        d.sus = evet;
        d.ac_kapa(0.09)
    };
    if basla {
        baslat();
    }
}

/// Susturulan müziğin akışı kapanana dek bekler.
#[cfg(target_os = "android")]
pub fn sustu() {
    let son = Instant::now() + Duration::from_millis(600);
    while AKIS.load(Ordering::SeqCst) > 0 && Instant::now() < son {
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guc(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Döngünün dönüş noktası duyulmaz: dosyanın sonundaki devamla başa dönünce çalan aynı sestir.
    #[test]
    fn dongu_duyulmaz() {
        for ad in ["giris", "normal", "ghost"] {
            let (veri, boy, _) = uzun(ad).unwrap();
            let mut x = vec![0.0; (boy + PAY / 2) * 2];
            let mut duz = x.clone();
            assert!(Parca::ac(veri, PAY, boy).unwrap().ekle(&mut x, 1.0, 1.0));
            assert!(Parca::ac(veri, PAY, usize::MAX).unwrap().ekle(&mut duz, 1.0, 1.0));
            assert!(x[..boy * 2] == duz[..boy * 2]);
            let (x, duz) = (&x[boy * 2..], &duz[boy * 2..]);
            let fark: Vec<f32> = x.iter().zip(duz).map(|(a, b)| a - b).collect();
            println!("{ad}: ses {:.4}, dönüşteki fark {:.4}", guc(duz), guc(&fark));
            assert!(guc(duz) > 0.005 && guc(&fark) < guc(duz) * 0.1);
        }
    }

    /// `sn` saniye çalar; dönen: ses ve çalmanın sürüp sürmediği.
    fn cal(d: &mut Durum, sn: f32) -> (Vec<f32>, bool) {
        let mut x = vec![0.0; (sn * HIZ as f32) as usize * 2];
        let surer = x.chunks_mut(4800 * 2).all(|p| d.ver(p, 0));
        (x, surer)
    }

    #[test]
    fn gecisler() {
        let istek = |p: &str| Some(p.to_string());
        let mut d = Durum::yeni();
        // Gizli pencerede başlamaz, açılınca başlar
        assert!(!d.iste(istek("giris"), None, false));
        assert!(d.iste(istek("giris"), Some(0.0), true));
        // Film müziği, sonra uzun parça: arada ses hiç kesilmez
        let (x, surer) = cal(&mut d, 14.0);
        assert!(surer && d.calanlar.len() == 1 && d.calanlar[0].film.is_none());
        for (i, p) in x.chunks(HIZ * 2).enumerate() {
            println!("{i}. sn: {:.4}", guc(p));
            assert!(guc(p) > 0.005, "{i}. saniye sessiz");
        }
        let sicrama = x.chunks_exact(2).zip(x[2..].chunks_exact(2)).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
        assert!(sicrama < 0.2, "{sicrama}");
        // Aynı istek yinelenince bir şey değişmez
        assert!(!d.iste(istek("giris"), None, true) && d.siradaki.is_none());
        // Mod seçilince eskisi sönerken yenisi açılır
        d.iste(istek("ghost"), None, true);
        cal(&mut d, 0.5);
        assert_eq!(d.calanlar.len(), 2);
        assert!(cal(&mut d, 1.5).1 && d.calanlar.len() == 1);
        // Pencere gizlenince durur, açılınca kaldığı yerden sürer
        d.iste(istek("ghost"), None, false);
        assert!(!cal(&mut d, 0.3).1 && !d.calisiyor);
        let yer = d.calanlar[0].uzun.yer;
        assert!(d.iste(istek("ghost"), None, true));
        assert!(cal(&mut d, 0.3).1 && d.calanlar[0].uzun.yer == yer + (0.3 * HIZ as f32) as usize);
        // Telefonda görüşme başlarken hemen susar; başlayamazsa kaldığı yerden sürer
        d.sus = true;
        assert!(!d.ac_kapa(0.09));
        assert!(!cal(&mut d, 0.2).1 && !d.calisiyor);
        let yer = d.calanlar[0].uzun.yer;
        assert!(!d.iste(istek("ghost"), None, true), "görüşme sürerken başlamaz");
        d.sus = false;
        assert!(d.ac_kapa(0.09));
        assert!(cal(&mut d, 0.3).1 && d.calanlar[0].uzun.yer == yer + (0.3 * HIZ as f32) as usize);
        // Görüşme başlayınca söner ve hoparlör kapanır
        d.iste(None, None, true);
        let (x, surer) = cal(&mut d, 1.0);
        assert!(!surer && d.calanlar.is_empty() && guc(&x[..HIZ / 5]) > 0.0 && guc(&x[HIZ + BLOK * 4..]) == 0.0);
        assert!(!d.iste(None, None, true));
    }
}
