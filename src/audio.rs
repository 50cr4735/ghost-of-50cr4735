//! Mikrofon ve hoparlör (cpal). Geri çağırmalar kilitsiz halka tamponlarla çalışır.

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Producer};
use ringbuf::{HeapCons, HeapProd};
use std::sync::atomic::{AtomicU64, Ordering};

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

/// Cihaz adları ve varsayılan cihazın adı.
pub fn device_names(input: bool) -> (Vec<String>, Option<String>) {
    let host = cpal::default_host();
    let def = if input { host.default_input_device() } else { host.default_output_device() }
        .and_then(|d| d.name().ok());
    let names = if input { host.input_devices() } else { host.output_devices() }
        .map(|it| it.filter_map(|d| d.name().ok()).collect())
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
                .find(|d| d.name().map(|n| n == want).unwrap_or(false))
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

/// Mikrofonu açar; mono örnekleri `prod`'a yazar. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_input(
    name: Option<&str>,
    prod: HeapProd<f32>,
) -> Result<(Stream, u32, String), String> {
    let dev = pick(true, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, true)?;
    let rate = cfg.sample_rate.0;
    let stream = match fmt {
        SampleFormat::F32 => build_in::<f32>(&dev, &cfg, prod),
        SampleFormat::I16 => build_in::<i16>(&dev, &cfg, prod),
        SampleFormat::U16 => build_in::<u16>(&dev, &cfg, prod),
        SampleFormat::I32 => build_in::<i32>(&dev, &cfg, prod),
        f => return Err(format!("Desteklenmeyen mikrofon örnek biçimi: {f:?}")),
    }?;
    Ok((stream, rate, dname))
}

fn build_in<T>(dev: &Device, cfg: &StreamConfig, mut prod: HeapProd<f32>) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = cfg.channels as usize;
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            for frame in data.chunks(ch) {
                // Kanalları tek kanala (mono) indir.
                let s: f32 = frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / ch as f32;
                let _ = prod.try_push(s);
            }
        },
        |e| eprintln!("Mikrofon hatası: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

/// Hoparlörü açar; mono örnekleri `cons`'tan okur. (akış, örnekleme hızı, cihaz adı) döner.
pub fn start_output(
    name: Option<&str>,
    cons: HeapCons<f32>,
) -> Result<(Stream, u32, String), String> {
    let dev = pick(false, name)?;
    let dname = dev.name().unwrap_or_default();
    let (cfg, fmt) = choose_config(&dev, false)?;
    let rate = cfg.sample_rate.0;
    let stream = match fmt {
        SampleFormat::F32 => build_out::<f32>(&dev, &cfg, cons),
        SampleFormat::I16 => build_out::<i16>(&dev, &cfg, cons),
        SampleFormat::U16 => build_out::<u16>(&dev, &cfg, cons),
        SampleFormat::I32 => build_out::<i32>(&dev, &cfg, cons),
        f => return Err(format!("Desteklenmeyen hoparlör örnek biçimi: {f:?}")),
    }?;
    Ok((stream, rate, dname))
}

fn build_out<T>(dev: &Device, cfg: &StreamConfig, mut cons: HeapCons<f32>) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let ch = cfg.channels as usize;
    dev.build_output_stream(
        cfg,
        move |data: &mut [T], _| {
            let mut short = false;
            for frame in data.chunks_mut(ch) {
                let s = match cons.try_pop() {
                    Some(v) => v,
                    None => {
                        short = true;
                        0.0
                    }
                };
                let v = T::from_sample(s.clamp(-1.0, 1.0));
                for x in frame {
                    *x = v;
                }
            }
            if short {
                UNDERRUNS.fetch_add(1, Ordering::Relaxed);
            }
        },
        |e| eprintln!("Hoparlör hatası: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}
