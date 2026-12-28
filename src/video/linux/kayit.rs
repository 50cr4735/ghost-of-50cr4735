//! Ekran kaydı: kayıt başlarken öndeki pencerenin bulunduğu ekran → H.264 + bilgisayar sesi (AAC) → MP4 (GStreamer).
//! Bilgisayar sesi yayındaki gibi GOS'un kendi sesleri hariç yakalanır: görüşmedekilerin sesleri kayda girmez.

use super::anlik::{on_ekran, resim_yaz};
use super::boyut::{GoruntuAyari, KayitAyari};
use super::capture::Capture;
use super::encoder;
use super::gpu::Monitor;
use super::gst::{self, Boru};
use super::loopback;
use super::renk::Nv12;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Kaydın önizleme resmi küçük bir pencerede görünür
const ONIZLEME: GoruntuAyari = GoruntuAyari { boy: 720, jpeg: Some(90) };
const SES_HIZ: u64 = 48_000;
/// Ses kayda bu kadar geriden yazılır: sessizlikte gelmeyen ses yerine boşluk konur.
const SES_GECIKME: f64 = 0.3;
const SN: u64 = 1_000_000_000;

pub struct KayitSonuc {
    pub yol: PathBuf,
    pub sure: Duration,
    pub boyut: u64,
    /// Kaydın ilk karesi (JPEG)
    pub onizleme: Option<PathBuf>,
    /// Dosya boyutu sınırına gelindiği için kendiliğinden durdu
    pub sinirda: bool,
}

/// Kayıt bitince (durdurulunca, boyut sınırına gelince ya da hata verince) bir kez, kayıt iş parçacığından çağrılır.
pub type BitinceFn = Box<dyn FnOnce(Result<KayitSonuc, String>) + Send>;

pub struct Kayit {
    calisiyor: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    pub baslangic: Instant,
    /// Kaydedilen ekran
    pub ekran: Monitor,
}

impl Kayit {
    /// Öndeki pencerenin ekranını `yol`'a (MP4) kaydetmeye başlar. Dosya `en_cok` bayta yaklaşınca kayıt kendiliğinden biter.
    pub fn baslat(yol: PathBuf, onizleme: PathBuf, ayar: KayitAyari, en_cok: u64, bitince: BitinceFn) -> Result<Kayit, String> {
        let calisiyor = Arc::new(AtomicBool::new(true));
        let c = calisiyor.clone();
        let (tx, rx) = mpsc::channel::<Result<Monitor, String>>();
        let t = thread::Builder::new()
            .name("mokoko-kayit".into())
            .spawn(move || {
                let _oncelik = crate::oncelik::yayin();
                let hazir = match Hazirlik::kur(&yol, ayar) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = std::fs::remove_file(&yol);
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let _ = tx.send(Ok(hazir.ekran.clone()));
                let sonuc = calis(hazir, &c, &yol, &onizleme, en_cok);
                if sonuc.is_err() {
                    let _ = std::fs::remove_file(&yol);
                    let _ = std::fs::remove_file(&onizleme);
                }
                bitince(sonuc);
            })
            .map_err(|e| e.to_string())?;
        match rx.recv() {
            Ok(Ok(ekran)) => Ok(Kayit { calisiyor, thread: Mutex::new(Some(t)), baslangic: Instant::now(), ekran }),
            Ok(Err(e)) => {
                let _ = t.join();
                Err(e)
            }
            Err(_) => Err("Kayıt başlatılamadı".into()),
        }
    }

    /// Kaydı bitirir ve dosyanın tamamlanmasını bekler (bitince işlevi bu sırada çağrılır).
    pub fn durdur(&self) {
        self.calisiyor.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

impl Drop for Kayit {
    fn drop(&mut self) {
        self.durdur();
    }
}

struct Hazirlik {
    ekran: Monitor,
    cap: Capture,
    boyut: (u32, u32),
    boru: Boru,
    /// Yakalanan (henüz yazılmamış) ses
    ses: Option<(Arc<Mutex<Vec<f32>>>, Arc<AtomicBool>, JoinHandle<()>)>,
    fps: u32,
}

impl Hazirlik {
    fn kur(yol: &Path, ayar: KayitAyari) -> Result<Hazirlik, String> {
        let ekran = on_ekran()?;
        let mut cap = Capture::new(&ekran, None, true)?;
        let (sw, sh) = cap.ilk()?;
        let (w, h) = ayar.boyut(sw, sh);
        let fps = ekran.refresh.clamp(30, ayar.fps);
        let kbps = ayar.hiz((w, h), fps);

        // Bilgisayar sesi: olmazsa kayıt sessiz sürer.
        let aac = [("fdkaacenc", "192000"), ("avenc_aac", "192000"), ("voaacenc", "192000")].into_iter().find(|(o, _)| ayar.ses && gst::var(o));
        let ses = aac.and_then(|_| {
            let tampon = Arc::new(Mutex::new(Vec::<f32>::new()));
            let tb = tampon.clone();
            let f = move |pcm: &[f32]| {
                let mut b = tb.lock().unwrap();
                // Kayıt bir sebeple ses yazamıyorsa sınırsız birikmesin (10 sn)
                if b.len() < SES_HIZ as usize * 2 * 10 {
                    b.extend_from_slice(pcm);
                }
            };
            let (bayrak, t) = loopback::yakala("mokoko-kayit-ses", None, Box::new(f)).ok()?;
            Some((tampon, bayrak, t))
        });
        let mut tarif = format!(
            "mp4mux name=dosya ! filesink location=\"{}\" {} ! queue max-size-buffers=3 max-size-bytes=0 max-size-time=0 ! {} ! queue max-size-buffers=0 max-size-bytes=0 max-size-time=10000000000 ! dosya.",
            yol.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""),
            encoder::kaynak(sw, sh, fps),
            encoder::h264_tarifi(w, h, fps, kbps)?
        );
        let mut adlar = vec!["giris"];
        if let (Some(_), Some((oge, hiz))) = (&ses, aac) {
            tarif += &format!(
                " appsrc name=ses format=time caps=audio/x-raw,format=F32LE,rate=48000,channels=2,layout=interleaved ! audioconvert ! {oge}{} ! aacparse \
                 ! queue max-size-buffers=0 max-size-bytes=0 max-size-time=10000000000 ! dosya.",
                gst::ayarlar(oge, &[("bitrate", hiz.into())])
            );
            adlar.push("ses");
        }
        let birak = |ses: &Option<(_, Arc<AtomicBool>, _)>| {
            if let Some((_, b, _)) = ses {
                b.store(false, Ordering::Relaxed);
            }
        };
        let boru = Boru::kur(&tarif, &adlar).and_then(|b| b.oynat().map(|_| b)).map_err(|e| {
            birak(&ses);
            format!("Kayıt dosyası açılamadı: {e}")
        })?;
        Ok(Hazirlik { ekran, cap, boyut: (sw, sh), boru, ses, fps })
    }
}

fn calis(mut h: Hazirlik, calisiyor: &AtomicBool, yol: &Path, onizleme: &Path, en_cok: u64) -> Result<KayitSonuc, String> {
    let sonuc = kaydet(&mut h, calisiyor, yol, onizleme, en_cok);
    if let Some((_, bayrak, t)) = h.ses.take() {
        bayrak.store(false, Ordering::Relaxed);
        let _ = t.join();
    }
    let (sure, sinirda) = sonuc?;
    drop(h); // dosya kapansın
    let boyut = std::fs::metadata(yol).map(|m| m.len()).unwrap_or(0);
    Ok(KayitSonuc { yol: yol.to_path_buf(), sure, boyut, onizleme: onizleme.exists().then(|| onizleme.to_path_buf()), sinirda })
}

fn kaydet(h: &mut Hazirlik, calisiyor: &AtomicBool, yol: &Path, onizleme: &Path, en_cok: u64) -> Result<(Duration, bool), String> {
    let aralik = Duration::from_nanos(SN / h.fps as u64);
    if let Some(k) = h.cap.kare() {
        let _ = resim_yaz(onizleme, k, ONIZLEME);
    }
    // Hazırlık sırasında yakalanan ses kaydın başına eklenmesin: görüntünün gerisinde kalırdı.
    if let Some((tampon, _, _)) = &h.ses {
        tampon.lock().unwrap().clear();
    }
    let t0 = Instant::now();
    let mut sonraki = t0;
    let mut son_kare: Option<u64> = None;
    let renk = Nv12::default();
    let mut nv12 = None;
    let mut ses_yazilan: u64 = 0; // kare (sol+sağ bir kare)
    let mut boyut_bak = t0;
    let mut sinirda = false;
    while calisiyor.load(Ordering::Relaxed) {
        let simdi = Instant::now();
        if simdi >= sonraki {
            let yeni = h.cap.latest()?;
            // Ekranın çözünürlüğü değişirse kayıt son görüntüyle sürer (dosyanın boyutu değiştirilemez).
            if let Some(kare) = h.cap.kare().filter(|k| (yeni || nv12.is_none()) && (k.en, k.boy) == h.boyut) {
                nv12 = Some(renk.cevir(kare.piksel(), kare.en, kare.boy)?);
            }
            if let Some(kare) = &nv12 {
                // Zaman damgası kare ızgarasında: geride kalınsa da iki kare aynı zamanı almaz.
                let n = ((simdi - t0).as_nanos() / aralik.as_nanos()) as u64;
                let n = son_kare.map_or(n, |s| n.max(s + 1));
                son_kare = Some(n);
                h.boru.ver_kare("giris", kare, n * SN / h.fps as u64, aralik.as_nanos() as u64)?;
            }
            sonraki += aralik;
            if sonraki < simdi {
                sonraki = simdi + aralik / 2;
            }
        }
        if let Some((tampon, _, _)) = &h.ses {
            let mut pcm = std::mem::take(&mut *tampon.lock().unwrap());
            // Sessizlikte ses gelmez: kaydın süresine yetişmek için boşluk eklenir.
            let hedef = ((simdi - t0).as_secs_f64() - SES_GECIKME).max(0.0) * SES_HIZ as f64;
            let eksik = hedef as i64 - ses_yazilan as i64 - (pcm.len() / 2) as i64;
            if eksik > 0 {
                pcm.splice(0..0, std::iter::repeat_n(0.0, eksik as usize * 2));
            }
            if !pcm.is_empty() {
                let n = (pcm.len() / 2) as u64;
                let bayt: Vec<u8> = pcm.iter().flat_map(|x| x.clamp(-1.0, 1.0).to_le_bytes()).collect();
                h.boru.ver("ses", &bayt, ses_yazilan * SN / SES_HIZ, n * SN / SES_HIZ)?;
                ses_yazilan += n;
            }
        }
        if boyut_bak.elapsed() > Duration::from_secs(2) {
            boyut_bak = Instant::now();
            if let Some(e) = h.boru.hata() {
                return Err(e);
            }
            if std::fs::metadata(yol).map(|m| m.len()).unwrap_or(0) > en_cok {
                sinirda = true;
                break;
            }
        }
        let kalan = sonraki.saturating_duration_since(Instant::now());
        thread::sleep(kalan.clamp(Duration::from_millis(1), Duration::from_millis(8)));
    }
    let sure = t0.elapsed();
    h.boru.bitti("giris");
    if h.ses.is_some() {
        h.boru.bitti("ses");
    }
    h.boru.sonu_bekle(Duration::from_secs(60)).map_err(|e| format!("Kayıt dosyası tamamlanamadı: {e}"))?;
    Ok((sure, sinirda))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ekran ister: `cargo test --release linux_kayit -- --ignored --nocapture`. `GOS_KAYIT`: "boy,fps,kbps,ses"
    #[test]
    #[ignore]
    fn linux_kayit() {
        let dir = std::env::temp_dir();
        let (yol, on) = (dir.join("gos \"deneme\" kaydı.mp4"), dir.join("gos-deneme.jpg"));
        let (tx, rx) = mpsc::channel();
        let s: Vec<u32> = std::env::var("GOS_KAYIT").unwrap_or("1080,60,12000,1".into()).split(',').map(|x| x.parse().unwrap()).collect();
        let ayar = KayitAyari { boy: s[0], fps: s[1], kbps: s[2], ses: s[3] == 1 };
        let k = Kayit::baslat(yol, on, ayar, 1 << 30, Box::new(move |s| tx.send(s).unwrap())).unwrap();
        thread::sleep(Duration::from_secs(5));
        k.durdur();
        let s = rx.recv().unwrap().unwrap();
        println!("{} — {:?}, {} bayt, önizleme {:?}", s.yol.display(), s.sure, s.boyut, s.onizleme);
        assert!(s.boyut > 10_000 && s.onizleme.is_some());
    }
}
