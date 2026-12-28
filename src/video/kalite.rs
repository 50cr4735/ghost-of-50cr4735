//! Ölçüm aracı (yalnızca test): yapay görüntüyü gerçek ekran kartında ölçekler, kodlar, çözer ve aslıyla
//! karşılaştırır. Kodlayıcı/ölçekleme ayarlarını tahmine göre değil ölçüme göre seçmek için.
//! `cargo test --release -p mokoko --lib kalite -- --ignored --nocapture --test-threads=1`

use super::encoder::HwEncoder;
use super::gpu::{adapter_luids, Converter, Gpu};
use super::transport::Bicim;
use std::time::Instant;
use windows::core::GUID;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Gri tonlamalı sahne. 0: kayan yazı/pencere (masaüstü), 1: hızlı hareketli, ayrıntılı oyun görüntüsü.
fn sahne(tur: u32, w: usize, h: usize, k: usize) -> Vec<u8> {
    let gur = |x: usize, y: usize| ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) >> 7) as u32 & 255;
    let mut v = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            v[y * w + x] = if tur == 0 {
                // 12×20 piksellik harfler: satır satır kayar (her 20 karede bir satır)
                let yy = y + k / 20 * 20;
                let (sx, sy) = (x / 12, yy / 20);
                let g = gur(sx, sy);
                let dolu = g % 6 != 0 && yy % 20 < 14 && x % 12 < 9 && (g >> ((x % 12 / 3) + (yy % 20 / 5) * 2)) & 1 == 1;
                if x < w / 6 { 60 } else if dolu { 25 } else { 240 }
            } else {
                let (kx, ky) = (x + k * 9, y + k * 3);
                let buyuk = (((kx as f32) * 0.011).sin() * ((ky as f32) * 0.017).cos() * 60.0) as i32;
                let ince = (gur(kx / 3, ky / 3) % 48) as i32;
                (110 + buyuk + ince).clamp(16, 235) as u8
            };
        }
    }
    v
}

fn bgra(g: &[u8]) -> Vec<u8> {
    g.iter().flat_map(|v| [*v, *v, *v, 255]).collect()
}

fn doku(gpu: &Gpu, px: &[u8], w: u32, h: u32) -> ID3D11Texture2D {
    let d = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let s = D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr() as *const _, SysMemPitch: w * 4, SysMemSlicePitch: 0 };
    let mut t = None;
    unsafe { gpu.device.CreateTexture2D(&d, Some(&s), Some(&mut t)).unwrap() };
    t.unwrap()
}

/// NV12 dokusunun içeriği: parlaklık, ardından renkler
pub(super) fn nv12_oku(gpu: &Gpu, t: &ID3D11Texture2D) -> Vec<u8> {
    unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        t.GetDesc(&mut d);
        let (w, h) = (d.Width as usize, d.Height as usize);
        d.Usage = D3D11_USAGE_STAGING;
        d.BindFlags = 0;
        d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut s = None;
        gpu.device.CreateTexture2D(&d, None, Some(&mut s)).unwrap();
        let s = s.unwrap();
        gpu.context.CopyResource(&s, t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
        let mut v = Vec::with_capacity(w * h * 3 / 2);
        for y in 0..h * 3 / 2 {
            v.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w));
        }
        gpu.context.Unmap(&s, 0);
        v
    }
}

fn parlaklik(gpu: &Gpu, t: &ID3D11Texture2D) -> Vec<u8> {
    let mut v = nv12_oku(gpu, t);
    v.truncate(v.len() / 3 * 2);
    v
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let e: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64 - *y as f64).powi(2)).sum::<f64>() / a.len() as f64;
    10.0 * (255.0 * 255.0 / e.max(1e-6)).log10()
}

/// Windows'un H.264 / HEVC çözücüsü (donanımsız): Annex B kare → parlaklık düzlemi
struct Cozucu(IMFTransform, usize, usize);

impl Cozucu {
    fn new(w: usize, h: usize, bicim: Bicim) -> Cozucu {
        const ID: GUID = GUID::from_u128(0x62CE7E72_4C71_4D20_B15D_452831A87D9D);
        let alt = if bicim == Bicim::Hevc { MFVideoFormat_HEVC } else { MFVideoFormat_H264 };
        unsafe {
            let t: IMFTransform = if bicim == Bicim::Hevc {
                let i = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: alt };
                let (mut arr, mut n) = (std::ptr::null_mut::<Option<IMFActivate>>(), 0u32);
                MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&i), None, &mut arr, &mut n).unwrap();
                assert!(n > 0, "Windows'ta HEVC çözücü yok");
                (*arr).as_ref().unwrap().ActivateObject().unwrap()
            } else {
                CoCreateInstance(&ID, None, CLSCTX_INPROC_SERVER).unwrap()
            };
            let _ = t.GetAttributes().unwrap().SetUINT32(&MF_LOW_LATENCY, 1);
            let i = MFCreateMediaType().unwrap();
            i.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            i.SetGUID(&MF_MT_SUBTYPE, &alt).unwrap();
            i.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64).unwrap();
            t.SetInputType(0, &i, 0).unwrap();
            let c = Cozucu(t, w, h);
            c.tur();
            c
        }
    }
    fn tur(&self) {
        unsafe {
            let mut k = 0;
            while let Ok(o) = self.0.GetOutputAvailableType(0, k) {
                if o.GetGUID(&MF_MT_SUBTYPE).unwrap() == MFVideoFormat_NV12 {
                    self.0.SetOutputType(0, &o, 0).unwrap();
                    return;
                }
                k += 1;
            }
            panic!("NV12 yok");
        }
    }
    fn coz(&self, d: &[u8], i: usize) -> Vec<Vec<u8>> {
        unsafe {
            let b = MFCreateMemoryBuffer(d.len() as u32).unwrap();
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None).unwrap();
            std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len());
            b.Unlock().unwrap();
            b.SetCurrentLength(d.len() as u32).unwrap();
            let s = MFCreateSample().unwrap();
            s.AddBuffer(&b).unwrap();
            s.SetSampleTime(i as i64 * 166_667).unwrap();
            self.0.ProcessInput(0, &s, 0).unwrap();
            let mut out = Vec::new();
            loop {
                let n = self.0.GetOutputStreamInfo(0).unwrap().cbSize;
                let s = MFCreateSample().unwrap();
                let b = MFCreateMemoryBuffer(n).unwrap();
                s.AddBuffer(&b).unwrap();
                let mut o = [MFT_OUTPUT_DATA_BUFFER { pSample: std::mem::ManuallyDrop::new(Some(s)), ..Default::default() }];
                let mut st = 0;
                match self.0.ProcessOutput(0, &mut o, &mut st) {
                    Ok(()) => {
                        let t = self.0.GetOutputCurrentType(0).unwrap();
                        let fs = t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap();
                        let sw = (fs >> 32) as usize;
                        let mut p = std::ptr::null_mut();
                        b.Lock(&mut p, None, None).unwrap();
                        out.push((0..self.2).flat_map(|y| std::slice::from_raw_parts(p.add(y * sw), self.1).to_vec()).collect());
                        b.Unlock().unwrap();
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.tur(),
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(e) => panic!("{e}"),
                }
                std::mem::ManuallyDrop::drop(&mut o[0].pSample);
            }
            out
        }
    }
}

/// Alan ortalamasıyla (başvuru) küçültme
fn kucult(g: &[u8], w: usize, h: usize, ow: usize, oh: usize) -> Vec<u8> {
    let (fx, fy) = (w as f64 / ow as f64, h as f64 / oh as f64);
    let agirlik = |i: usize, f: f64| {
        let (a, b) = (i as f64 * f, (i + 1) as f64 * f);
        (a as usize..(b.ceil() as usize)).map(move |k| (k, (b.min(k as f64 + 1.0) - a.max(k as f64)).max(0.0)))
    };
    let mut v = Vec::with_capacity(ow * oh);
    for y in 0..oh {
        for x in 0..ow {
            let (mut s, mut t) = (0.0, 0.0);
            for (j, wy) in agirlik(y, fy).filter(|a| a.0 < h) {
                for (i, wx) in agirlik(x, fx).filter(|a| a.0 < w) {
                    s += g[j * w + i] as f64 * wx * wy;
                    t += wx * wy;
                }
            }
            v.push((16.0 + s / t * 219.0 / 255.0).round() as u8);
        }
    }
    v
}

#[test]
#[ignore]
fn kalite_olcekleme() {
    super::capture::init_thread();
    for luid in adapter_luids() {
        let Ok(gpu) = Gpu::new(Some(luid)) else { continue };
        for (tur, ad) in [(0, "yazı"), (1, "oyun")] {
            for (w, h, ow, oh) in [(2560usize, 1440usize, 1920usize, 1080usize), (1920, 1080, 1280, 720), (3840, 2160, 1920, 1080)] {
                let g = sahne(tur, w, h, 3);
                let t = doku(&gpu, &bgra(&g), w as u32, h as u32);
                let asil = kucult(&g, w, h, ow, oh);
                let mut c = Converter::new(&gpu, w as u32, h as u32, ow as u32, oh as u32, 60, 2).unwrap();
                let y = parlaklik(&gpu, &c.convert(&t).unwrap());
                println!("{} | {ad} {w}×{h} → {ow}×{oh}: {:.1} dB", gpu.adapter_name, psnr(&asil, &y));
            }
        }
    }
}

#[test]
#[ignore]
fn kalite_kodlama() {
    super::capture::init_thread();
    const N: usize = 360;
    let (w, h, fps) = (1920usize, 1080usize, 30usize);
    for luid in adapter_luids() {
        let Ok(gpu) = Gpu::new(Some(luid)) else { continue };
        for (tur, ad, kbps) in [(0u32, "yazı", 3000u32), (0, "yazı", 1000), (1, "oyun", 6000), (1, "oyun", 3000)] {
            let adim = if tur == 0 { 240 } else { 96 };
            let mut conv = Converter::new(&gpu, w as u32, h as u32, w as u32, h as u32, fps as u32, 6).unwrap();
            let onbellek: Vec<(ID3D11Texture2D, Vec<u8>)> = {
                let es = if tur == 0 { 20 } else { 1 };
                (0..adim / es)
                    .map(|i| {
                        let g = sahne(tur, w, h, i * es);
                        let t = doku(&gpu, &bgra(&g), w as u32, h as u32);
                        let y = parlaklik(&gpu, &conv.convert(&t).unwrap());
                        (t, y)
                    })
                    .collect()
            };
            let es = if tur == 0 { 20 } else { 1 };
            // Oyun sahnesi ileri-geri oynar ki ek yerinde sahne kesintisi olmasın
            let sec = |k: usize| {
                let n = onbellek.len();
                let j = k / es;
                let t = j % (2 * n - 2);
                if t < n { t } else { 2 * n - 2 - t }
            };
            for (bicim, gop, hiz) in [(Bicim::H264, "300", "75"), (Bicim::Hevc, "300", "50"), (Bicim::Hevc, "300", "75"), (Bicim::Hevc, "300", "100")] {
                std::env::set_var("MOKOKO_GOP", gop);
                std::env::set_var("MOKOKO_KALITE", hiz);
                let mut e = match HwEncoder::new(&gpu, bicim, w as u32, h as u32, fps as u32, kbps) {
                    Ok(e) => e,
                    Err(x) => {
                        println!("{}: {x}", gpu.adapter_name);
                        continue;
                    }
                };
                let (mut kareler, mut sure) = (Vec::new(), 0f64);
                for k in 0..N {
                    let nv = conv.convert(&onbellek[sec(k)].0).unwrap();
                    while !e.wants_input() {
                        kareler.extend(e.poll().unwrap());
                        std::thread::sleep(std::time::Duration::from_micros(200));
                    }
                    let t = Instant::now();
                    e.encode(&nv, (k * 1000 / fps) as u64, k == 0).unwrap();
                    while kareler.len() <= k && t.elapsed().as_millis() < 100 {
                        kareler.extend(e.poll().unwrap());
                        std::thread::sleep(std::time::Duration::from_micros(200));
                    }
                    sure += t.elapsed().as_secs_f64() * 1000.0;
                }
                let anahtar = kareler.iter().filter(|f| f.key).count();
                let bayt: usize = kareler.iter().map(|f| f.data.len()).sum();
                let en_buyuk = kareler.iter().skip(1).map(|f| f.data.len()).max().unwrap_or(0);
                let c = Cozucu::new(w, h, bicim);
                let mut p = Vec::new();
                for (i, f) in kareler.iter().enumerate() {
                    for y in c.coz(&f.data, i) {
                        p.push(psnr(&onbellek[sec(p.len())].1, &y));
                    }
                }
                let q: Vec<f64> = p.iter().skip(60).copied().collect();
                let ort = q.iter().sum::<f64>() / q.len().max(1) as f64;
                let mut s = q.clone();
                s.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!(
                    "{} | {ad} {kbps} kbps, kalite {hiz}: ortalama {ort:.2} dB, en kötü %5 {:.2} dB, {:.0} kbps, anahtar {anahtar}, en büyük kare {} KB, kodlama {:.1} ms ({} kare)",
                    e.name,
                    s.get(s.len() / 20).copied().unwrap_or(0.0),
                    bayt as f64 * 8.0 / (N as f64 / fps as f64) / 1000.0,
                    en_buyuk / 1024,
                    sure / N as f64,
                    p.len()
                );
            }
        }
    }
    std::env::remove_var("MOKOKO_GOP");
    std::env::remove_var("MOKOKO_KALITE");
}

/// HEVC SPS'i: (en çok bekleyen kare, yeniden sıralama, en çok gecikme, kimlik baytları)
fn hevc_sps(d: &[u8]) -> Option<(u32, u32, u32, Vec<u8>)> {
    let i = (0..d.len().saturating_sub(4)).find(|&i| d[i..i + 3] == [0, 0, 1] && d[i + 3] >> 1 & 0x3f == 33)? + 5;
    let mut r = Vec::new();
    for &b in &d[i..(i + 80).min(d.len())] {
        if !(b == 3 && r.ends_with(&[0, 0])) {
            r.push(b);
        }
    }
    let mut p = 8 * 13; // kimlik + profil/düzey
    let bit = |p: &mut usize| {
        let v = r[*p / 8] >> (7 - *p % 8) & 1;
        *p += 1;
        v as u32
    };
    let ue = |p: &mut usize| {
        let mut z = 0;
        while bit(p) == 0 {
            z += 1;
        }
        (0..z).fold(1, |v, _| v << 1 | bit(p)) - 1
    };
    ue(&mut p);
    ue(&mut p);
    let (w, h) = (ue(&mut p), ue(&mut p));
    if bit(&mut p) == 1 {
        for _ in 0..4 {
            ue(&mut p);
        }
    }
    let _ = (ue(&mut p), ue(&mut p), ue(&mut p), bit(&mut p), w, h);
    Some((ue(&mut p) + 1, ue(&mut p), ue(&mut p), r[..13].to_vec()))
}

/// HEVC: çözücüyü bekleten bir sıralama bildiriyor mu, hız kodlama sürerken gerçekten değişiyor mu?
#[test]
#[ignore]
fn hevc_gecikme_hiz() {
    super::capture::init_thread();
    let gpu = Gpu::new(Some(adapter_luids()[0])).unwrap();
    let (w, h, fps) = (1920usize, 1080usize, 30usize);
    let mut conv = Converter::new(&gpu, w as u32, h as u32, w as u32, h as u32, fps as u32, 6).unwrap();
    let t: Vec<_> = (0..48).map(|i| doku(&gpu, &bgra(&sahne(1, w, h, i * 7 % 48)), w as u32, h as u32)).collect();
    for b in [Bicim::H264, Bicim::Hevc] {
        let mut e = HwEncoder::new(&gpu, b, w as u32, h as u32, fps as u32, 8000).unwrap();
        let mut bekleme = 0;
        for hiz in [8000u32, 2000, 5000, 1000, 8000] {
            e.set_bitrate(hiz);
            let (mut n, mut top, mut anahtar) = (0, 0, 0);
            for k in 0..90 {
                let nv = conv.convert(&t[k % 48]).unwrap();
                while !e.wants_input() {
                    e.poll().unwrap();
                }
                e.encode(&nv, (n * 33) as u64, false).unwrap();
                let s = Instant::now();
                let mut geldi = false;
                while !geldi && s.elapsed().as_millis() < 60 {
                    for f in e.poll().unwrap() {
                        geldi = true;
                        if n == 0 && f.key && b == Bicim::Hevc {
                            let x = hevc_sps(&f.data).unwrap();
                            assert_eq!(x.1, 0, "çözücüyü bekleten sıralama: {x:?}");
                        }
                        anahtar += f.key as u32;
                        if k < 2 {
                            println!("  {k}. kare: {} KB, anahtar {}", f.data.len() / 1024, f.key);
                        }
                        if k >= 30 {
                            top += f.data.len();
                        }
                    }
                }
                bekleme += !geldi as u32;
                n += 1;
            }
            println!("{} hedef {hiz}: {:.0} kbps, anahtar {anahtar}, sabit {}", b.ad(), top as f64 * 8.0 / 2.0 / 1000.0, e.fixed_rate);
        }
        println!("{} zamanında çıkmayan kare {bekleme}", b.ad());
    }
}
