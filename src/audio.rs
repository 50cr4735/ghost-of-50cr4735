//! Mikrofon ve hoparlör (cpal). Geri çağırmalar kilitsiz halka tamponlarla çalışır.

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer};
use ringbuf::{HeapCons, HeapProd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Ses kartı geri çağırmasının kullandığı uç. Cihaz kopup yeniden açılınca yeni akış aynı uçla sürer; kilit yalnızca
/// o an el değiştirir, çalışırken hep boştur.
pub type Uc<T> = Arc<Mutex<T>>;

pub fn uc<T>(x: T) -> Uc<T> {
    Arc::new(Mutex::new(x))
}

/// Yankı engelleme için hoparlöre gerçekten verilen ses (sol, sağ…) ve geri çağırma zamanları.
pub struct Dinleme {
    pub ses: HeapProd<f32>,
    pub damga: HeapProd<crate::yanki::Damga>,
}

impl Dinleme {
    pub fn ekle(&mut self, cift: &[f32]) {
        let n = cift.len().min(self.ses.vacant_len()) / 2 * 2;
        self.ses.push_slice(&cift[..n]);
        if n > 0 {
            let _ = self.damga.try_push((std::time::Instant::now(), (n / 2) as u32));
        }
    }
}

/// Hoparlör geri çağırmasında veri yetişmediği (sıfır basıldığı) olay sayısı.
pub static UNDERRUNS: AtomicU64 = AtomicU64::new(0);

pub fn list_devices() {
    let host = cpal::default_host();
    let def_in = host.default_input_device().and_then(|d| d.name().ok());
    let def_out = host.default_output_device().and_then(|d| d.name().ok());
    println!("Giriş cihazları (mikrofon):");
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            let n = d.name().unwrap_or_default();
            let mark = if Some(&n) == def_in.as_ref() { " (varsayılan)" } else { "" };
            println!("  - {n}{mark}");
        }
    }
    println!("Çıkış cihazları (hoparlör/kulaklık):");
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            let n = d.name().unwrap_or_default();
            let mark = if Some(&n) == def_out.as_ref() { " (varsayılan)" } else { "" };
            println!("  - {n}{mark}");
        }
    }
}

/// Cihazın kullanıcıya gösterilen (ve ayarlarda saklanan) adı; listede yeri yoksa `None`.
#[cfg(not(target_os = "linux"))]
fn gorunen_ad(d: &Device) -> Option<String> {
    d.name().ok()
}

/// ALSA her ses kartını birçok adla sayar (`hw:`, `dmix:`, `surround51:`…). Listeye kart başına tek satır konur;
/// PulseAudio ve PipeWire zaten varsayılan cihazdır.
#[cfg(target_os = "linux")]
fn gorunen_ad(d: &Device) -> Option<String> {
    kart_adi(&d.name().ok()?, &std::fs::read_to_string("/proc/asound/cards").unwrap_or_default())
}

/// `sysdefault:CARD=PCH` → `HDA Intel PCH` (`/proc/asound/cards` içindeki adıyla)
#[cfg(any(target_os = "linux", test))]
fn kart_adi(alsa: &str, kartlar: &str) -> Option<String> {
    let kart = alsa.strip_prefix("sysdefault:CARD=")?;
    // " 0 [PCH            ]: HDA-Intel - HDA Intel PCH"
    let uzun = kartlar.lines().find_map(|l| {
        let (kimlik, kalan) = l.split_once('[')?.1.split_once("]:")?;
        (kimlik.trim() == kart).then(|| kalan.split_once(" - ").map_or(kalan, |x| x.1).trim())
    });
    Some(uzun.filter(|u| !u.is_empty()).unwrap_or(kart).to_string())
}

/// Cihaz adları ve varsayılan cihazın adı (Linux'ta varsayılanı sistem yönetir, adı yoktur).
pub fn device_names(input: bool) -> (Vec<String>, Option<String>) {
    let host = cpal::default_host();
    let def = if input { host.default_input_device() } else { host.default_output_device() }
        .and_then(|d| gorunen_ad(&d));
    let names = if input { host.input_devices() } else { host.output_devices() }
        .map(|it| it.filter_map(|d| gorunen_ad(&d)).collect())
        .unwrap_or_default();
    (names, def)
}

fn pick(input: bool, name: Option<&str>) -> Result<Device, String> {
    let host = cpal::default_host();
    match name {
        None => if input { host.default_input_device() } else { host.default_output_device() }
            .ok_or_else(|| "Varsayılan ses cihazı bulunamadı".to_string()),
        Some(want) => {
            let list = || if input { host.input_devices() } else { host.output_devices() };
            // Önce tam ad eşleşmesi, sonra adın bir parçası.
            if let Some(d) = list()
                .map_err(|e| e.to_string())?
                .find(|d| gorunen_ad(d).is_some_and(|n| n == want))
            {
                return Ok(d);
            }
            let low = want.to_lowercase();
            list()
                .map_err(|e| e.to_string())?
                .find(|d| d.name().map(|n| n.to_lowercase().contains(&low)).unwrap_or(false))
                .ok_or_else(|| format!("'{want}' adında ses cihazı bulunamadı"))
        }
    }
}

/// Seçilen cihaz için 48 kHz destekleniyorsa onu, değilse varsayılan yapılandırmayı seçer.
fn choose_config(
    dev: &Device,
    input: bool,
) -> Result<(StreamConfig, SampleFormat), String> {
    let default = if input { dev.default_input_config() } else { dev.default_output_config() }
        .map_err(|e| e.to_string())?;
    let mut cfg: StreamConfig = default.config();
    let fmt = default.sample_format();
    let ranges: Vec<_> = if input {
        dev.supported_input_configs().map(|r| r.collect()).unwrap_or_default()
    } else {
        dev.supported_output_configs().map(|r| r.collect()).unwrap_or_default()
    };
    let supports_48k = ranges.iter().any(|r| {
        r.channels() == cfg.channels
            && r.sample_format() == fmt
            && r.min_sample_rate().0 <= 48_000
            && r.max_sample_rate().0 >= 48_000
    });
    if supports_48k {
        cfg.sample_rate = cpal::SampleRate(48_000);
    }
    Ok((cfg, fmt))
}

/// Linux: cpal'ın varsayılan ALSA tamponu 100 ms'dir ve görüşmeye o kadar gecikme ekler. Önce ~43 ms (dört parça)
/// denenir; cihaz kabul etmezse varsayılana dönülür. Windows'ta WASAPI'nin kendi tamponu kullanılır.
fn tamponlar(rate: u32) -> impl Iterator<Item = cpal::BufferSize> {
    let kucuk = cfg!(target_os = "linux").then(|| cpal::BufferSize::Fixed(if rate > 50_000 { 4096 } else { 2048 }));
    kucuk.into_iter().chain([cpal::BufferSize::Default])
}

/// Mikrofonu açar; mono örnekleri `prod`'a yazar. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_input(
    name: Option<&str>,
    prod: Uc<HeapProd<f32>>,
    damga: Uc<Option<HeapProd<crate::yanki::Damga>>>,
    koptu: Arc<AtomicBool>,
) -> Result<(Stream, u32, String), String> {
    let dev = pick(true, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, true)?;
    let rate = cfg.sample_rate.0;
    let mut sonuc = Err(String::new());
    for tampon in tamponlar(rate) {
        let cfg = StreamConfig { buffer_size: tampon, ..cfg.clone() };
        let (prod, damga, koptu) = (prod.clone(), damga.clone(), koptu.clone());
        sonuc = match fmt {
            SampleFormat::F32 => build_in::<f32>(&dev, &cfg, prod, damga, koptu),
            SampleFormat::I16 => build_in::<i16>(&dev, &cfg, prod, damga, koptu),
            SampleFormat::U16 => build_in::<u16>(&dev, &cfg, prod, damga, koptu),
            SampleFormat::I32 => build_in::<i32>(&dev, &cfg, prod, damga, koptu),
            f => return Err(format!("Desteklenmeyen mikrofon örnek biçimi: {f:?}")),
        };
        if sonuc.is_ok() {
            break;
        }
    }
    Ok((sonuc?, rate, dname))
}

fn build_in<T>(
    dev: &Device,
    cfg: &StreamConfig,
    prod: Uc<HeapProd<f32>>,
    damga: Uc<Option<HeapProd<crate::yanki::Damga>>>,
    koptu: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = cfg.channels as usize;
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            let simdi = std::time::Instant::now();
            let (Ok(mut prod), Ok(mut damga)) = (prod.lock(), damga.lock()) else { return };
            let mut n = 0;
            for frame in data.chunks(ch) {
                // Kanalları tek kanala (mono) indir.
                let s: f32 = frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / ch as f32;
                n += prod.try_push(s).is_ok() as u32;
            }
            if let Some(d) = damga.as_mut() {
                let _ = d.try_push((simdi, n));
            }
        },
        move |e| {
            eprintln!("Mikrofon hatası: {e}");
            koptu.store(true, Ordering::Relaxed);
        },
        None,
    )
    .map_err(|e| e.to_string())
}

/// Hoparlörü açar; stereo örnekleri (sol, sağ, sol, sağ…) `cons`'tan okur. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_output(
    name: Option<&str>,
    cons: Uc<HeapCons<f32>>,
    dinleme: Uc<Option<Dinleme>>,
    koptu: Arc<AtomicBool>,
) -> Result<(Stream, u32, String), String> {
    let dev = pick(false, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, false)?;
    let rate = cfg.sample_rate.0;
    let mut sonuc = Err(String::new());
    for tampon in tamponlar(rate) {
        let cfg = StreamConfig { buffer_size: tampon, ..cfg.clone() };
        let (cons, dinleme, koptu) = (cons.clone(), dinleme.clone(), koptu.clone());
        sonuc = match fmt {
            SampleFormat::F32 => build_out::<f32>(&dev, &cfg, cons, dinleme, koptu),
            SampleFormat::I16 => build_out::<i16>(&dev, &cfg, cons, dinleme, koptu),
            SampleFormat::U16 => build_out::<u16>(&dev, &cfg, cons, dinleme, koptu),
            SampleFormat::I32 => build_out::<i32>(&dev, &cfg, cons, dinleme, koptu),
            f => return Err(format!("Desteklenmeyen hoparlör örnek biçimi: {f:?}")),
        };
        if sonuc.is_ok() {
            break;
        }
    }
    Ok((sonuc?, rate, dname))
}

fn build_out<T>(
    dev: &Device,
    cfg: &StreamConfig,
    cons: Uc<HeapCons<f32>>,
    dinleme: Uc<Option<Dinleme>>,
    koptu: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let ch = cfg.channels as usize;
    let mut calinan: Vec<f32> = Vec::with_capacity(9600);
    dev.build_output_stream(
        cfg,
        move |data: &mut [T], _| {
            let (Ok(mut cons), Ok(mut dinleme)) = (cons.lock(), dinleme.lock()) else { return };
            let mut short = false;
            calinan.clear();
            for frame in data.chunks_mut(ch) {
                // Üretici hep çift sayıda örnek yazar: ya ikisi de vardır ya hiçbiri (kanallar yer değiştirmez).
                let mut s = [0f32; 2];
                if cons.occupied_len() >= 2 {
                    cons.pop_slice(&mut s);
                } else {
                    short = true;
                }
                let [l, r] = s.map(|v| v.clamp(-1.0, 1.0));
                if dinleme.is_some() {
                    calinan.extend([l, r]);
                }
                let orta = (l + r) * 0.5;
                if let [x] = frame {
                    *x = T::from_sample(orta);
                    continue;
                }
                for (i, x) in frame.iter_mut().enumerate() {
                    // Çok kanallı düzen: sol, sağ, orta, bas, arka sol, arka sağ…
                    *x = T::from_sample(match i {
                        2 | 3 => orta,
                        i if i % 2 == 0 => l,
                        _ => r,
                    });
                }
            }
            if let Some(d) = dinleme.as_mut() {
                d.ekle(&calinan);
            }
            if short {
                UNDERRUNS.fetch_add(1, Ordering::Relaxed);
            }
        },
        move |e| {
            eprintln!("Hoparlör hatası: {e}");
            koptu.store(true, Ordering::Relaxed);
        },
        None,
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::kart_adi;

    #[test]
    fn alsa_kart_adlari() {
        let k = " 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n                      HDA Intel PCH at 0x1 irq 1\n 1 [Yeti           ]: USB-Audio - Yeti Stereo Microphone\n";
        assert_eq!(kart_adi("sysdefault:CARD=PCH", k).as_deref(), Some("HDA Intel PCH"));
        assert_eq!(kart_adi("sysdefault:CARD=Yeti", k).as_deref(), Some("Yeti Stereo Microphone"));
        assert_eq!(kart_adi("sysdefault:CARD=Yok", k).as_deref(), Some("Yok"));
        for a in ["default", "pulse", "pipewire", "hw:CARD=PCH,DEV=0", "surround51:CARD=PCH,DEV=0"] {
            assert_eq!(kart_adi(a, k), None, "{a}");
        }
    }
}
