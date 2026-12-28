//! Çıkartma dosyası: tek ya da çok kareli (hareketli) WebP. Sesliyse sesi (Ogg/Opus) de aynı dosyada, kendi parçasında
//! (`GOSs`) durur: WebP'yi gösteren başka programlar tanımadıkları parçayı atlar.

pub mod ses;

/// Yapılan çıkartmanın en uzun kenarı
pub const KENAR: u32 = 512;
/// Gösterilecek çıkartmanın sınırları: küçük bir dosya açılınca belleği doldurmasın
const GOSTER_KENAR: u32 = 1024;
const KARE_EN_COK: usize = 200;
const SES: &[u8; 4] = b"GOSs";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bilgi {
    pub en: u32,
    pub boy: u32,
    pub hareketli: bool,
    pub sesli: bool,
}

fn u24(b: &[u8]) -> u32 {
    b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16
}

/// WebP'nin parçaları: (adı, içeriği)
fn parcalar(b: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    if b.len() < 20 || &b[..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return None;
    }
    diz(&b[12..])
}

fn diz(mut b: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    let mut v = Vec::new();
    while b.len() >= 8 {
        let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        v.push((&b[..4], b.get(8..8usize.checked_add(n)?)?));
        b = b.get(8 + n + n % 2..).unwrap_or(&[]);
    }
    Some(v)
}

fn parca(o: &mut Vec<u8>, ad: &[u8], veri: &[u8]) {
    o.extend_from_slice(ad);
    o.extend_from_slice(&(veri.len() as u32).to_le_bytes());
    o.extend_from_slice(veri);
    if veri.len() % 2 == 1 {
        o.push(0);
    }
}

/// Görüntü parçasının boyutu ve saydam olup olmadığı
fn goruntu(ad: &[u8], v: &[u8]) -> Option<(u32, u32, bool)> {
    match ad {
        b"VP8 " if v.len() >= 10 && v[3..6] == [0x9d, 0x01, 0x2a] => Some((u24(&v[6..]) & 0x3fff, (v[8] as u32 | (v[9] as u32) << 8) & 0x3fff, false)),
        b"VP8L" if v.len() >= 5 && v[0] == 0x2f => {
            let x = u32::from_le_bytes(v[1..5].try_into().unwrap());
            Some(((x & 0x3fff) + 1, (x >> 14 & 0x3fff) + 1, x >> 28 & 1 == 1))
        }
        _ => None,
    }
}

/// Kareleri (WebP, gösterilme süresi ms) ve varsa sesi (Ogg/Opus) tek dosyada birleştirir. Hepsi aynı boyutta olmalı.
pub fn birlestir(kareler: &[(&[u8], u32)], ses: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let bozuk = || "Çıkartma hazırlanamadı.".to_string();
    if kareler.is_empty() || kareler.len() > KARE_EN_COK {
        return Err(bozuk());
    }
    if let ([(tek, _)], None) = (kareler, ses) {
        return bilgi(tek).filter(|b| b.en.max(b.boy) <= KENAR).map(|_| tek.to_vec()).ok_or_else(bozuk);
    }
    let mut boyut = None;
    let mut saydam = false;
    // Her karenin yalnızca görüntü parçaları (renk profili gibi bilgiler girmez)
    let mut icler = Vec::new();
    for (k, ms) in kareler {
        let (mut ic, mut b) = (Vec::new(), None);
        for (ad, v) in parcalar(k).ok_or_else(bozuk)? {
            if ad == b"ALPH" {
                parca(&mut ic, ad, v);
                saydam = true;
            } else if let Some((en, boy, s)) = goruntu(ad, v) {
                parca(&mut ic, ad, v);
                saydam |= s;
                b = Some((en, boy));
                break;
            }
        }
        let b = b.filter(|(en, boy)| (1..=KENAR).contains(en) && (1..=KENAR).contains(boy)).ok_or_else(bozuk)?;
        if *boyut.get_or_insert(b) != b {
            return Err(bozuk());
        }
        icler.push((ic, (*ms).clamp(10, 10_000)));
    }
    let (en, boy) = boyut.ok_or_else(bozuk)?;
    let hareketli = icler.len() > 1;
    let kenarlar = [&(en - 1).to_le_bytes()[..3], &(boy - 1).to_le_bytes()[..3]].concat();
    let mut o = b"RIFF\0\0\0\0WEBP".to_vec();
    let bayrak = (saydam as u8) << 4 | (hareketli as u8) << 1;
    parca(&mut o, b"VP8X", &[&[bayrak, 0, 0, 0][..], &kenarlar].concat());
    if hareketli {
        parca(&mut o, b"ANIM", &[0, 0, 0, 0, TUR as u8, 0]);
        for (ic, ms) in icler {
            // Her kare bütün resimdir: öncekinin üstüne karıştırılmadan konur.
            let bas = [&[0u8; 6][..], &kenarlar, &ms.to_le_bytes()[..3], &[2]].concat();
            parca(&mut o, b"ANMF", &[bas, ic].concat());
        }
    } else {
        o.extend_from_slice(&icler[0].0);
    }
    if let Some(s) = ses {
        parca(&mut o, SES, s);
    }
    let n = (o.len() - 8) as u32;
    o[4..8].copy_from_slice(&n.to_le_bytes());
    Ok(o)
}

/// Hareketli çıkartma bu kadar kez oynar ve son karesinde durur: ekranda durdukça işlemciyi yormasın.
pub const TUR: u16 = 3;

/// Dosyanın içindeki ses (Ogg/Opus)
pub fn icindeki_ses(b: &[u8]) -> Option<&[u8]> {
    parcalar(b)?.into_iter().find(|(ad, _)| ad == SES).map(|(_, v)| v)
}

/// Gösterilebilecek bir çıkartmaysa boyutu ve türü (WebP, PNG ya da GIF)
pub fn bilgi(b: &[u8]) -> Option<Bilgi> {
    let b = match b {
        [0x89, b'P', b'N', b'G', ..] if b.len() > 24 => {
            let n = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
            Bilgi { en: n(16), boy: n(20), hareketli: false, sesli: false }
        }
        [b'G', b'I', b'F', b'8', ..] if b.len() > 13 => {
            let n = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as u32;
            Bilgi { en: n(6), boy: n(8), hareketli: true, sesli: false }
        }
        _ => webp_bilgi(b)?,
    };
    ((1..=GOSTER_KENAR).contains(&b.en) && (1..=GOSTER_KENAR).contains(&b.boy)).then_some(b)
}

fn webp_bilgi(b: &[u8]) -> Option<Bilgi> {
    let p = parcalar(b)?;
    let sesli = p.iter().any(|(ad, _)| ad == SES);
    let kareler = p.iter().filter(|(ad, _)| ad == b"ANMF").count();
    let (en, boy) = match *p.first()? {
        (b"VP8X", v) if v.len() >= 10 => (u24(&v[4..]) + 1, u24(&v[7..]) + 1),
        (ad, v) => goruntu(ad, v).map(|g| (g.0, g.1))?,
    };
    // Bildirilen boyuttan büyük bir kare saklanmış olmasın.
    let sigar = p.iter().all(|(ad, v)| match *ad {
        b"ANMF" => v.len() > 16 && u24(&v[6..]) < en && u24(&v[9..]) < boy && diz(&v[16..]).is_some_and(|k| k.iter().all(|(ad, v)| sigar(ad, v, en, boy))),
        _ => sigar(ad, v, en, boy),
    });
    (sigar && kareler <= KARE_EN_COK).then_some(Bilgi { en, boy, hareketli: kareler > 1, sesli })
}

fn sigar(ad: &[u8], v: &[u8], en: u32, boy: u32) -> bool {
    !matches!(ad, b"VP8 " | b"VP8L") || goruntu(ad, v).is_some_and(|g| g.0 <= en && g.1 <= boy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 512'lik, sahte içerikli tek kare
    fn kare(en: u32, boy: u32, saydam: bool) -> Vec<u8> {
        let mut v = vec![1, 2, 3, 0x9d, 0x01, 0x2a];
        v.extend([en as u8, (en >> 8) as u8, boy as u8, (boy >> 8) as u8]);
        v.extend([7u8; 101]);
        let mut o = b"RIFF\0\0\0\0WEBP".to_vec();
        if saydam {
            let k = [&[0x10, 0, 0, 0][..], &(en - 1).to_le_bytes()[..3], &(boy - 1).to_le_bytes()[..3]].concat();
            parca(&mut o, b"VP8X", &k);
            parca(&mut o, b"ALPH", &[0; 33]);
        }
        parca(&mut o, b"VP8 ", &v);
        parca(&mut o, b"EXIF", b"gizli bilgi");
        let n = o.len() as u32 - 8;
        o[4..8].copy_from_slice(&n.to_le_bytes());
        o
    }

    #[test]
    fn hareketli_ve_sesli() {
        let (a, b) = (kare(512, 300, true), kare(512, 300, false));
        assert_eq!(bilgi(&a), Some(Bilgi { en: 512, boy: 300, hareketli: false, sesli: false }));
        assert_eq!(birlestir(&[(&a, 0)], None).unwrap(), a, "tek kare olduğu gibi");
        let h = birlestir(&[(&a, 80), (&b, 80), (&a, 80)], Some(b"OggS...")).unwrap();
        assert_eq!(bilgi(&h), Some(Bilgi { en: 512, boy: 300, hareketli: true, sesli: true }));
        assert_eq!(icindeki_ses(&h), Some(&b"OggS..."[..]));
        assert_eq!(u32::from_le_bytes(h[4..8].try_into().unwrap()) as usize, h.len() - 8);
        assert!(h.len() % 2 == 0 && !h.windows(5).any(|w| w == b"gizli"));
        let p = parcalar(&h).unwrap();
        assert_eq!(p.iter().map(|x| std::str::from_utf8(x.0).unwrap()).collect::<Vec<_>>(), ["VP8X", "ANIM", "ANMF", "ANMF", "ANMF", "GOSs"]);
        assert_eq!((p[0].1[0], p[1].1), (0x12, &[0, 0, 0, 0, 3, 0][..]));
        assert_eq!((u24(&p[2].1[12..]), p[2].1[15]), (80, 2));
        let s = birlestir(&[(&b, 0)], Some(b"OggS")).unwrap();
        assert_eq!(bilgi(&s), Some(Bilgi { en: 512, boy: 300, hareketli: false, sesli: true }));
        assert_eq!(icindeki_ses(&a), None);
    }

    #[test]
    fn uygunsuzlar() {
        assert!(birlestir(&[(&kare(512, 300, true), 80), (&kare(300, 300, true), 80)], None).is_err(), "boyutlar farklı");
        assert!(birlestir(&[(&kare(900, 900, false), 0)], None).is_err() && birlestir(&[], None).is_err());
        assert_eq!(bilgi(&kare(2000, 2000, false)), None);
        assert!(bilgi(b"RIFF1234WEBPVP8 \xff\xff\xff\xff").is_none() && bilgi(b"").is_none() && bilgi(b"<svg>").is_none());
        // Küçük görünüp içinde dev bir kare saklayan dosya
        let mut a = birlestir(&[(&kare(64, 64, false), 80), (&kare(64, 64, false), 80)], None).unwrap();
        let i = a.windows(3).position(|w| w == [0x9d, 0x01, 0x2a]).unwrap();
        a[i + 4] = 0x3f;
        assert_eq!(bilgi(&a), None);
        assert_eq!(bilgi(b"GIF89a\x40\x00\x20\x00\xf7\x00\x00\x00"), Some(Bilgi { en: 64, boy: 32, hareketli: true, sesli: false }));
        let png = [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &[0, 0, 1, 0, 0, 0, 0, 200, 8]].concat();
        assert_eq!(bilgi(&png).map(|b| (b.en, b.boy)), Some((256, 200)));
    }
}
