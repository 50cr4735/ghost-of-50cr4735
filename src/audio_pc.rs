//! Bilgisayarın mikrofonu ve hoparlörü (cpal; Linux'ta önce ses sunucusu, bkz. `pulse`).

use super::{Giris, Kaynak, Uc, UNDERRUNS};
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Açık ses akışı; bırakılınca kapanır.
pub enum Akis {
    Cpal(Stream),
    /// Zaten başlamış açılır
    #[cfg(target_os = "linux")]
    Pulse(#[allow(dead_code)] crate::pulse::Pulse),
}

impl Akis {
    pub fn play(&self) -> Result<(), String> {
        match self {
            Akis::Cpal(s) => cpal::traits::StreamTrait::play(s).map_err(hata),
            #[cfg(target_os = "linux")]
            Akis::Pulse(_) => Ok(()),
        }
    }
}

fn hata(e: impl std::fmt::Display) -> String {
    let e = e.to_string();
    if e.contains("no longer available") {
        return "Ses cihazı kullanılamıyor: çıkarılmış ya da başka bir programda açık olabilir".into();
    }
    e
}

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

/// Cihaz adları ve varsayılan cihazın adı (ALSA'da varsayılanın adı yoktur).
pub fn device_names(input: bool) -> (Vec<String>, Option<String>) {
    #[cfg(target_os = "linux")]
    if let Some(p) = crate::pulse::Pulse::baglan() {
        let v = p.cihazlar(input);
        let def = p.varsayilan(input, &v);
        return (v.into_iter().map(|c| c.ad).collect(), def);
    }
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
        .map_err(hata)?;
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

/// Mikrofonu açar; mono örnekleri `giris`e yazar. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_input(name: Option<&str>, giris: Uc<Giris>, koptu: Arc<AtomicBool>) -> Result<(Akis, u32, String), String> {
    #[cfg(target_os = "linux")]
    if let Some(p) = crate::pulse::Pulse::baglan() {
        let (a, ad) = p.ac(name, crate::pulse::Isleyici::Mikrofon(Box::new(mikrofon_isle(1, giris))), koptu, super::Cikis::GECIKME)?;
        return Ok((Akis::Pulse(a), crate::pulse::HIZ, ad));
    }
    let dev = pick(true, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, true)?;
    let rate = cfg.sample_rate.0;
    let mut sonuc = Err(String::new());
    for tampon in tamponlar(rate) {
        let cfg = StreamConfig { buffer_size: tampon, ..cfg.clone() };
        let (giris, koptu) = (giris.clone(), koptu.clone());
        sonuc = match fmt {
            SampleFormat::F32 => build_in::<f32>(&dev, &cfg, giris, koptu),
            SampleFormat::I16 => build_in::<i16>(&dev, &cfg, giris, koptu),
            SampleFormat::U16 => build_in::<u16>(&dev, &cfg, giris, koptu),
            SampleFormat::I32 => build_in::<i32>(&dev, &cfg, giris, koptu),
            f => return Err(format!("Desteklenmeyen mikrofon örnek biçimi: {f:?}")),
        };
        if sonuc.is_ok() {
            break;
        }
    }
    Ok((Akis::Cpal(sonuc?), rate, dname))
}

/// Cihazdan gelen ses parçasını işleyen geri çağırma
fn mikrofon_isle<T>(ch: usize, giris: Uc<Giris>) -> impl FnMut(&[T]) + Send + 'static
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut mono: Vec<f32> = Vec::with_capacity(4800);
    move |data: &[T]| {
        let simdi = Instant::now();
        // Kanalları tek kanala (mono) indir.
        mono.clear();
        mono.extend(data.chunks_exact(ch).map(|f| f.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / ch as f32));
        if let Ok(mut g) = giris.lock() {
            g.ver(&mono, simdi);
        }
    }
}

fn build_in<T>(
    dev: &Device,
    cfg: &StreamConfig,
    giris: Uc<Giris>,
    koptu: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut isle = mikrofon_isle::<T>(cfg.channels as usize, giris);
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| isle(data),
        move |e| {
            eprintln!("Mikrofon hatası: {e}");
            koptu.store(true, Ordering::Relaxed);
        },
        None,
    )
    .map_err(hata)
}

/// Hoparlörü açar; stereo örnekleri `cikis`tan okur. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_output<K: Kaynak>(name: Option<&str>, cikis: Uc<K>, koptu: Arc<AtomicBool>) -> Result<(Akis, u32, String), String> {
    #[cfg(target_os = "linux")]
    if let Some(p) = crate::pulse::Pulse::baglan() {
        let (a, ad) = p.ac(name, crate::pulse::Isleyici::Hoparlor(Box::new(hoparlor_isle(2, cikis))), koptu, K::GECIKME)?;
        return Ok((Akis::Pulse(a), crate::pulse::HIZ, ad));
    }
    let dev = pick(false, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, false)?;
    let rate = cfg.sample_rate.0;
    let mut sonuc = Err(String::new());
    for tampon in tamponlar(rate) {
        let cfg = StreamConfig { buffer_size: tampon, ..cfg.clone() };
        let (cikis, koptu) = (cikis.clone(), koptu.clone());
        sonuc = match fmt {
            SampleFormat::F32 => build_out::<f32, K>(&dev, &cfg, cikis, koptu),
            SampleFormat::I16 => build_out::<i16, K>(&dev, &cfg, cikis, koptu),
            SampleFormat::U16 => build_out::<u16, K>(&dev, &cfg, cikis, koptu),
            SampleFormat::I32 => build_out::<i32, K>(&dev, &cfg, cikis, koptu),
            f => return Err(format!("Desteklenmeyen hoparlör örnek biçimi: {f:?}")),
        };
        if sonuc.is_ok() {
            break;
        }
    }
    Ok((Akis::Cpal(sonuc?), rate, dname))
}

/// Hoparlörün istediği ses parçasını dolduran geri çağırma
fn hoparlor_isle<T, K: Kaynak>(ch: usize, cikis: Uc<K>) -> impl FnMut(&mut [T]) + Send + 'static
where
    T: SizedSample + FromSample<f32>,
{
    let mut cift: Vec<f32> = Vec::with_capacity(9600);
    move |data: &mut [T]| {
        let Ok(mut c) = cikis.lock() else { return };
        cift.resize(data.len() / ch * 2, 0.0);
        if !c.al(&mut cift) {
            UNDERRUNS.fetch_add(1, Ordering::Relaxed);
        }
        for (kare, s) in data.chunks_exact_mut(ch).zip(cift.chunks_exact(2)) {
            let orta = (s[0] + s[1]) * 0.5;
            if let [x] = kare {
                *x = T::from_sample(orta);
                continue;
            }
            for (i, x) in kare.iter_mut().enumerate() {
                // Çok kanallı düzen: sol, sağ, orta, bas, arka sol, arka sağ…
                *x = T::from_sample(if i == 2 || i == 3 { orta } else { s[i % 2] });
            }
        }
    }
}

fn build_out<T, K: Kaynak>(
    dev: &Device,
    cfg: &StreamConfig,
    cikis: Uc<K>,
    koptu: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut isle = hoparlor_isle::<T, K>(cfg.channels as usize, cikis);
    dev.build_output_stream(
        cfg,
        move |data: &mut [T], _| isle(data),
        move |e| {
            eprintln!("Hoparlör hatası: {e}");
            koptu.store(true, Ordering::Relaxed);
        },
        None,
    )
    .map_err(hata)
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
