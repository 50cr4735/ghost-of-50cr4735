//! Resimler: JPEG, PNG, WebP, GIF, BMP. Yalnızca görüntüyü çizmek için gereken bölümler kalır.

use super::*;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};

/// EXIF (TIFF) bilgisinin neler taşıdığını işler ve görüntünün yönünü döner (1: düz).
pub(super) fn exif(t: &[u8], s: &mut Silinen) -> u16 {
    let be = t.starts_with(b"MM\0*");
    if !be && !t.starts_with(b"II*\0") {
        s.diger = true;
        return 1;
    }
    let sayi = |i: usize, n: usize| t.get(i..i.checked_add(n)?).map(|b| b.iter().enumerate().fold(0usize, |a, (k, x)| a | (*x as usize) << (8 * if be { n - 1 - k } else { k })));
    let once = *s;
    let mut yon = 1;
    // (yeri, konum bölümü mü, ilk bölüm mü)
    let mut bolumler = vec![(sayi(4, 4).unwrap_or(0), false, true)];
    let mut bakilan = 0;
    while let Some((i, gps, ilk)) = bolumler.pop() {
        bakilan += 1;
        if bakilan > 8 {
            break;
        }
        for k in 0..sayi(i, 2).unwrap_or(0) {
            let e = i + 2 + 12 * k;
            let (Some(etiket), Some(deger)) = (sayi(e, 2), sayi(e + 8, 4)) else { break };
            if gps {
                s.konum |= matches!(etiket, 2 | 4);
                continue;
            }
            match etiket {
                0x0112 if ilk => yon = sayi(e + 8, 2).filter(|y| (1..=8).contains(y)).unwrap_or(1) as u16,
                0x8825 => bolumler.push((deger, true, false)),
                0x8769 => bolumler.push((deger, false, false)),
                0x010f | 0x0110 | 0x0131 | 0x013c | 0xa431 | 0xa433..=0xa435 | 0x927c => s.cihaz = true,
                0x0132 | 0x9003 | 0x9004 => s.tarih = true,
                0x013b | 0x8298 | 0xa430 | 0x9c9d => s.kisi = true,
                _ => {}
            }
        }
    }
    if once == *s && yon == 1 {
        s.diger = true;
    }
    yon
}

/// Yalnızca görüntünün yönünü taşıyan EXIF (silinirse yan çekilmiş fotoğraf yan görünür)
fn exif_yon(yon: u16) -> Vec<u8> {
    let mut v = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    v.extend_from_slice(&yon.to_be_bytes());
    v.extend_from_slice(&[0; 6]);
    v
}

/// Renk profili kalır (yoksa renkler değişir) ama ekranın ya da cihazın adı, üreticisi ve tarihi silinir.
pub(super) fn icc(p: &mut [u8]) {
    if p.len() < 132 || &p[36..40] != b"acsp" {
        return;
    }
    for r in [4..8, 40..44, 48..64, 80..100] {
        p[r].fill(0);
    }
    p[24..36].copy_from_slice(&[7, 208, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]); // 2000-01-01
    let b32 = |p: &[u8], i: usize| p.get(i..i + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
    for k in 0..b32(p, 128).min(200) {
        let e = 132 + 12 * k;
        let (i, n) = (b32(p, e + 4), b32(p, e + 8));
        if e + 12 > p.len() || !matches!(&p[e..e + 4], b"desc" | b"cprt" | b"dmnd" | b"dmdd" | b"vued" | b"targ" | b"meta" | b"mmod" | b"ndin") {
            continue;
        }
        let Some(b) = i.checked_add(n).and_then(|son| p.get_mut(i..son)).filter(|b| b.len() > 12) else { continue };
        match &b[..4] {
            // Yazı: aynı uzunlukta boşluk
            b"text" => bosluk(&mut b[8..], 1),
            b"desc" => {
                let n = b32(b, 8).min(b.len() - 12);
                bosluk(&mut b[12..12 + n], 1);
                b[12 + n..].fill(0);
            }
            b"mluc" => {
                let bas = (16 + 12 * b32(b, 8).min(1000)).min(b.len());
                bosluk(&mut b[bas..], 2);
            }
            _ => b[8..].fill(0),
        }
    }
}

/// Yazının yerine boşluk koyar. `n` 2 ise UTF-16; tek baytlı yazı sıfırla biter.
fn bosluk(b: &mut [u8], n: usize) {
    for (i, x) in b.iter_mut().enumerate() {
        *x = if i % n == n - 1 { b' ' } else { 0 };
    }
    if n == 1 {
        if let Some(x) = b.last_mut() {
            *x = 0;
        }
    }
}

// ───────────────────────────── JPEG ─────────────────────────────

/// Sıkıştırılmış görüntü verisinin bittiği yer: sıradaki gerçek işaret ya da dosyanın sonu
fn tarama_sonu(o: &Oku, mut i: u64) -> Option<u64> {
    while i < o.n {
        let b = o.al(i, (o.n - i).min(BLOK as u64 / 2))?;
        for (k, _) in b.iter().enumerate().filter(|x| *x.1 == 0xff) {
            let yer = i + k as u64;
            if yer + 1 >= o.n {
                return Some(o.n);
            }
            if !matches!(o.b8(yer + 1)?, 0 | 0xd0..=0xd7 | 0xff) {
                return Some(yer);
            }
        }
        i += b.len() as u64;
    }
    Some(o.n)
}

pub(super) const ICC: &[u8] = b"ICC_PROFILE\0";

/// JPEG'in bölümleri: (işaret, yeri, sonu). Taramanın bölümü sıkışık verisini de içerir.
pub(super) fn bolumler(o: &Oku) -> Option<Vec<(u8, u64, u64)>> {
    let mut bolum: Vec<(u8, u64, u64)> = Vec::new();
    let mut i = 2;
    while i < o.n {
        if o.b8(i)? != 0xff {
            return None;
        }
        if o.b8(i + 1)? == 0xff {
            i += 1; // dolgu
            continue;
        }
        let isaret = o.b8(i + 1)?;
        let son = match isaret {
            0xd9 => {
                bolum.push((isaret, i, i + 2));
                break;
            }
            0x01 | 0xd0..=0xd8 => i + 2,
            _ => i + 2 + o.b16(i + 2).filter(|n| *n >= 2)?,
        };
        if son > o.n {
            return None;
        }
        bolum.push((isaret, i, son));
        i = if isaret == 0xda { tarama_sonu(o, son)? } else { son };
        if isaret == 0xda {
            bolum.last_mut()?.2 = i;
        }
    }
    bolum.iter().any(|b| b.0 == 0xda).then_some(bolum)
}

pub(super) fn jpeg(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let bolum = bolumler(o)?;
    // Sonundaki ek (hareketli fotoğrafın videosu, küçük resim, telefonun kendi kaydı) silinir.
    s.diger |= bolum.last()?.2 < o.n;

    // Renk profili birkaç bölüme yayılmış olabilir.
    let mut profil: Vec<(u8, usize)> = Vec::new();
    let mut tumu = Vec::new();
    for b in bolum.iter().filter(|b| b.0 == 0xe2) {
        let v = o.al(b.1 + 4, b.2 - b.1 - 4)?;
        if v.starts_with(ICC) && v.len() > 14 {
            profil.push((v[12], v.len() - 14));
            tumu.extend_from_slice(&v[14..]);
        }
    }
    let sirali = profil.iter().enumerate().all(|(k, p)| p.0 as usize == k + 1);
    icc(&mut tumu);
    let mut kalan = &tumu[..];
    let mut sira = profil.iter();

    let mut y = Yapi::default();
    y.asil(0, 2);
    for (isaret, bas, son) in bolum {
        let govde = || o.al(bas + 4, son - bas - 4);
        match isaret {
            0xe0 => {
                let v = govde()?;
                // JFIF kalır, içindeki küçük resim silinir.
                if v.starts_with(b"JFIF\0") && v.len() >= 14 {
                    y.yeni([&[0xff, 0xe0, 0, 16][..], &v[..12], &[0, 0]].concat());
                    s.diger |= v.len() > 14;
                } else {
                    s.diger = true;
                }
            }
            0xe1 => {
                let v = govde()?;
                if v.starts_with(b"Exif\0") {
                    let yon = exif(v.get(6..).unwrap_or(&[]), s);
                    if yon != 1 {
                        y.yeni([b"\xff\xe1\0\x22Exif\0\0", &exif_yon(yon)[..]].concat());
                    }
                } else {
                    s.tara(&v);
                }
            }
            0xe2 => {
                let v = govde()?;
                if v.starts_with(ICC) && v.len() > 14 {
                    if sirali {
                        let (n, kal) = (sira.next()?.1, kalan);
                        kalan = &kal[n..];
                        y.yeni([&o.al(bas, 4 + 14)?[..], &kal[..n]].concat());
                    }
                } else {
                    s.diger = true;
                }
            }
            0xee if o.al(bas + 4, (son - bas - 4).min(5))? == b"Adobe" => y.asil(bas, son - bas), // renk dönüşümünü söyler
            0xe3..=0xef | 0xfe => s.tara(&govde()?),
            _ => y.asil(bas, son - bas),
        }
    }
    Some(y)
}

// ───────────────────────────── PNG ─────────────────────────────

fn png_parca(tur: &[u8; 4], v: &[u8]) -> Vec<u8> {
    let mut c = flate2::Crc::new();
    c.update(tur);
    c.update(v);
    [&(v.len() as u32).to_be_bytes()[..], tur, v, &c.sum().to_be_bytes()].concat()
}

fn png_icc(v: &[u8]) -> Option<Vec<u8>> {
    let bas = v.iter().position(|b| *b == 0)? + 2;
    let mut p = Vec::new();
    ZlibDecoder::new(v.get(bas..)?).take(16 << 20).read_to_end(&mut p).ok()?;
    icc(&mut p);
    let mut z = ZlibEncoder::new(b"icc\0\0".to_vec(), flate2::Compression::best());
    z.write_all(&p).ok()?;
    z.finish().ok()
}

pub(super) fn png(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let mut y = Yapi::default();
    y.asil(0, 8);
    let mut i = 8;
    loop {
        let (n, tur) = (o.b32(i)?, o.dizi::<4>(i + 4)?);
        let son = i + 12 + n;
        if son > o.n {
            return None;
        }
        match &tur {
            b"IHDR" | b"PLTE" | b"IDAT" | b"IEND" | b"tRNS" | b"gAMA" | b"cHRM" | b"sRGB" | b"sBIT" | b"bKGD" | b"acTL" | b"fcTL" | b"fdAT" | b"cICP" | b"mDCV"
            | b"mDCv" | b"cLLI" | b"cLLi" => y.asil(i, 12 + n),
            b"iCCP" => {
                if let Some(v) = png_icc(&o.al(i + 8, n)?) {
                    y.yeni(png_parca(b"iCCP", &v));
                }
            }
            b"eXIf" => {
                let yon = exif(&o.al(i + 8, n)?, s);
                if yon != 1 {
                    y.yeni(png_parca(b"eXIf", &exif_yon(yon)));
                }
            }
            b"tIME" => s.tarih = true,
            b"pHYs" | b"sPLT" | b"hIST" => {}
            _ => s.tara(&o.al(i + 8, n)?),
        }
        i = son;
        if &tur == b"IEND" {
            break;
        }
    }
    // Resimden sonra kalan (kırpılmış ekran görüntüsünün eski hâli olabilir)
    s.diger |= i < o.n;
    Some(y)
}

// ───────────────────────────── WebP ─────────────────────────────

fn webp_parca(tur: &[u8; 4], v: &[u8]) -> Vec<u8> {
    let mut p = [&tur[..], &(v.len() as u32).to_le_bytes(), v].concat();
    if v.len() % 2 == 1 {
        p.push(0);
    }
    p
}

pub(super) fn webp(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let son = (8 + o.l32(4)?).min(o.n);
    s.diger |= son < o.n;
    let mut g = Yapi::default();
    let (mut i, mut yon, mut genis) = (12, 1, None);
    while i + 8 <= son {
        let (tur, n) = (o.dizi::<4>(i)?, o.l32(i + 4)?);
        if i + 8 + n > son {
            return None;
        }
        match &tur {
            b"VP8X" => {
                let mut v = o.al(i, 18)?;
                v[8] &= !0x0c; // EXIF ve XMP yok
                genis = Some(g.0.len());
                g.yeni(v);
            }
            b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" => {
                g.asil(i, 8 + n);
                if n % 2 == 1 {
                    g.yeni([0]);
                }
            }
            b"ICCP" => {
                let mut v = o.al(i + 8, n)?;
                icc(&mut v);
                g.yeni(webp_parca(b"ICCP", &v));
            }
            b"EXIF" => {
                let v = o.al(i + 8, n)?;
                yon = exif(v.strip_prefix(b"Exif\0\0").unwrap_or(&v), s);
            }
            _ => s.tara(&o.al(i + 8, n)?),
        }
        i += 8 + n + n % 2;
    }
    if let (true, Some(Parca::Yeni(v))) = (yon != 1, genis.and_then(|k| g.0.get_mut(k))) {
        v[8] |= 8;
        g.yeni(webp_parca(b"EXIF", &exif_yon(yon)));
    }
    let mut y = Yapi::default();
    y.yeni([b"RIFF", &(4 + g.boy() as u32).to_le_bytes()[..], b"WEBP"].concat());
    y.0.append(&mut g.0);
    Some(y)
}

// ───────────────────────────── GIF, BMP ─────────────────────────────

pub(super) fn gif(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let tablo = |b: u8| if b & 0x80 != 0 { 3u64 << ((b & 7) + 1) } else { 0 };
    // Alt bloklar: uzunluk, veri… sıfıra dek
    let atla = |mut i: u64| loop {
        let n = o.b8(i)? as u64;
        i += 1 + n;
        if n == 0 {
            return Some(i);
        }
    };
    let mut i = 13 + tablo(o.b8(10)?);
    let mut y = Yapi::default();
    y.asil(0, i);
    loop {
        let bas = i;
        match o.b8(i)? {
            0x2c => {
                i = atla(i + 11 + tablo(o.b8(i + 9)?))?;
                y.asil(bas, i - bas);
            }
            0x21 => {
                i = atla(i + 2)?;
                let kalir = match o.b8(bas + 1)? {
                    0xf9 | 0x01 => true,
                    0xff => matches!(&o.dizi::<11>(bas + 3)?, b"NETSCAPE2.0" | b"ANIMEXTS1.0"), // yineleme sayısı
                    _ => false,
                };
                if kalir {
                    y.asil(bas, i - bas);
                } else {
                    s.tara(&o.al(bas, i - bas)?);
                }
            }
            0x3b => {
                y.asil(i, 1);
                s.diger |= i + 1 < o.n;
                return Some(y);
            }
            _ => return None,
        }
    }
}

pub(super) fn bmp(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let mut m = Yama::default();
    // Yeni başlıkta renk profili ya da profil dosyasının bilgisayardaki yolu olabilir.
    if o.l32(14)? >= 124 && matches!(&o.dizi::<4>(14 + 56)?, b"KNIL" | b"DEBM") {
        let (yer, n) = (14 + o.l32(14 + 112)?, o.l32(14 + 116)?);
        if yer + n > o.n {
            return None;
        }
        m.yeni(14 + 56, *b"BGRs");
        m.dolgu(14 + 112, 0, 8);
        m.dolgu(yer, 0, n);
        s.diger = true;
    }
    m.uygula(o.n)
}
