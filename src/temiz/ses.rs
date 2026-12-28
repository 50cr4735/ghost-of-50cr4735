//! Ses dosyaları: MP3 (ve ADTS AAC), FLAC, Ogg (Opus, Vorbis, Speex, Theora). Etiketler, kapak resmi ve yazan program silinir.

use super::*;

/// Başındaki ID3 etiketinin sonu
fn id3_sonu(o: &Oku, i: u64) -> Option<u64> {
    let b = o.dizi::<10>(i).filter(|b| b.starts_with(b"ID3"))?;
    let n = b[6..].iter().fold(0u64, |a, x| a << 7 | (*x & 0x7f) as u64);
    Some(i + 10 + n + if b[5] & 0x10 != 0 { 10 } else { 0 })
}

/// Sondaki etiketlerin (ID3v1, APE, Lyrics3) başladığı yer
fn kuyruk(o: &Oku, bas: u64) -> u64 {
    let mut son = o.n;
    loop {
        let once = son;
        let var = |geri: u64, t: &[u8]| son >= bas + geri && o.al(son - geri, t.len() as u64).is_some_and(|b| b == t);
        if var(128, b"TAG") {
            son -= if var(128 + 227, b"TAG+") { 128 + 227 } else { 128 };
        } else if var(32, b"APETAGEX") {
            let (n, bayrak) = (o.l32(son - 20).unwrap_or(0), o.l32(son - 12).unwrap_or(0));
            son = son.saturating_sub(n + if bayrak >> 31 == 1 { 32 } else { 0 });
        } else if var(9, b"LYRICS200") {
            let n = o.al(son - 15, 6).and_then(|b| String::from_utf8(b).ok()?.parse::<u64>().ok()).unwrap_or(0);
            son = son.saturating_sub(n + 15);
        }
        if son >= once || son < bas {
            return once;
        }
    }
}

pub(super) fn mp3_flac(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let mut i = 0;
    while let Some(son) = id3_sonu(o, i) {
        s.tara(&o.al(i, (son - i).min(1 << 20).min(o.n - i))?);
        i = son;
    }
    let son = kuyruk(o, i);
    if son < o.n {
        s.tara(&o.al(son, (o.n - son).min(1 << 20))?);
    }
    let mut y = Yapi::default();
    if o.dizi::<4>(i)? == *b"fLaC" {
        i += 4;
        let mut kalan = Vec::new();
        loop {
            let (b, n) = (o.b8(i)?, o.b32(i)? & 0xff_ffff);
            match b & 0x7f {
                0 | 3 => kalan.push((b & 0x7f, i + 4, n)), // akış bilgisi, arama tablosu
                1 => {}
                _ => s.tara(&o.al(i + 4, n.min(1 << 20))?),
            }
            i += 4 + n;
            if b & 0x80 != 0 {
                break;
            }
        }
        y.yeni(*b"fLaC");
        let sonuncu = kalan.len().checked_sub(1)?;
        for (k, (tur, yer, n)) in kalan.into_iter().enumerate() {
            y.yeni((n as u32 | (tur as u32 | if k == sonuncu { 0x80 } else { 0 }) << 24).to_be_bytes());
            y.asil(yer, n);
        }
    } else {
        // Etiketten sonra sıfırlar olabilir; ses karesi yakında başlamalı.
        let v = o.al(i, (o.n - i).min(8192))?;
        i += v.windows(2).position(|w| w[0] == 0xff && w[1] & 0xe0 == 0xe0)? as u64;
    }
    y.asil(i, son.checked_sub(i)?);
    Some(y)
}

// ───────────────────────────── Ogg ─────────────────────────────

/// Sayfanın sağlama toplamı (CRC-32, çokterimli 04c11db7, yansıtmasız)
pub(super) fn ogg_crc(b: &[u8]) -> u32 {
    b.iter().fold(0u32, |c, x| {
        let mut c = c ^ (*x as u32) << 24;
        for _ in 0..8 {
            c = c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 };
        }
        c
    })
}

struct Akis {
    no: u32,
    /// Açıklama paketinin başında kalması gereken bayt sayısı ve sonunda işaret biti (Vorbis)
    on: usize,
    isaret: bool,
    /// Toplanan açıklama paketi: (sayfa, sayfadaki yeri, uzunluk)
    yer: Vec<(usize, usize, usize)>,
    paket: usize,
    tamam: bool,
}

pub(super) fn ogg(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let mut m = Yama::default();
    let mut akis: Vec<Akis> = Vec::new();
    // Değişecek sayfalar: yeri, içeriği
    let mut sayfa: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut i = 0;
    while i < o.n {
        let Some(bas) = o.dizi::<27>(i).filter(|b| b.starts_with(b"OggS\0")) else {
            // Sonunda etiket ya da yarım sayfa
            if akis.iter().any(|a| !a.tamam) || akis.is_empty() {
                return None;
            }
            m.kes = Some(i);
            break;
        };
        let no = u32::from_le_bytes(bas[14..18].try_into().unwrap());
        let parca = o.al(i + 27, bas[26] as u64)?;
        let govde = 27 + parca.len();
        let boy = (govde + parca.iter().map(|x| *x as usize).sum::<usize>()) as u64;
        if i + boy > o.n {
            m.kes = Some(i);
            break;
        }
        if bas[5] & 2 != 0 {
            let p = o.al(i + govde as u64, (boy - govde as u64).min(16))?;
            let (on, isaret) = match () {
                _ if p.starts_with(b"\x01vorbis") => (7, true),
                _ if p.starts_with(b"OpusHead") => (8, false),
                _ if p.starts_with(b"\x80theora") => (7, false),
                _ if p.starts_with(b"Speex   ") => (0, false),
                _ => return None,
            };
            akis.push(Akis { no, on, isaret, yer: Vec::new(), paket: 0, tamam: false });
        }
        let a = akis.iter_mut().rev().find(|a| a.no == no)?;
        if !a.tamam {
            let v = o.al(i, boy)?;
            let k = sayfa.len();
            let mut yer = govde;
            let mut n = 0;
            for (j, x) in parca.iter().enumerate() {
                n += *x as usize;
                if *x == 255 && j + 1 < parca.len() {
                    continue;
                }
                if a.paket == 1 && !a.tamam {
                    a.yer.push((k, yer, n));
                }
                yer += n;
                n = 0;
                if *x < 255 {
                    a.tamam |= a.paket == 1;
                    a.paket += 1;
                }
            }
            sayfa.push((i, v));
            if a.tamam {
                aciklama_sil(a, &mut sayfa, s)?;
            }
        }
        i += boy;
    }
    if akis.is_empty() || akis.iter().any(|a| !a.tamam) {
        return None;
    }
    for (yer, mut v) in sayfa {
        v[22..26].fill(0);
        let c = ogg_crc(&v);
        v[22..26].copy_from_slice(&c.to_le_bytes());
        m.yeni(yer, v);
    }
    m.uygula(o.n)
}

/// Açıklama paketinin yerine aynı uzunlukta, içinde hiçbir etiket olmayanı konur: boşluklar program adının yerindedir.
fn aciklama_sil(a: &Akis, sayfa: &mut [(u64, Vec<u8>)], s: &mut Silinen) -> Option<()> {
    let mut p: Vec<u8> = a.yer.iter().flat_map(|(k, i, n)| sayfa[*k].1[*i..*i + *n].to_vec()).collect();
    let n = p.len().checked_sub(a.on + 8 + a.isaret as usize)?;
    s.tara(&p[a.on..]);
    let q = &mut p[a.on..];
    q[..4].copy_from_slice(&(n as u32).to_le_bytes());
    q[4..4 + n].fill(b' ');
    q[4 + n..8 + n].fill(0);
    if a.isaret {
        q[8 + n] = 1;
    }
    let mut kalan = &p[..];
    for (k, i, n) in &a.yer {
        let (bas, son) = kalan.split_at(*n);
        sayfa[*k].1[*i..*i + *n].copy_from_slice(bas);
        kalan = son;
    }
    Some(())
}
