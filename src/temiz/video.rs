//! Video ve kapsayıcı biçimler: MP4/MOV/M4A/HEIC/AVIF, MKV/WebM, WAV/AVI. Bilgiler yerinde boşaltılır: dosyanın boyu ve
//! içindeki adresler değişmez, görüntü ve ses aynen kalır.

use super::*;

// ───────────────────────────── MP4, MOV, HEIC, AVIF ─────────────────────────────

struct Kutu {
    tur: [u8; 4],
    bas: u64,
    govde: u64,
    son: u64,
}

fn kutu(o: &Oku, i: u64, son: u64) -> Option<Kutu> {
    let tur = o.dizi::<4>(i + 4)?;
    let (govde, boy) = match o.b32(i)? {
        0 => (i + 8, son - i),
        1 => (i + 16, o.b64(i + 8)?),
        n => (i + 8, n),
    };
    let k = Kutu { tur, bas: i, govde, son: i.checked_add(boy)? };
    (k.son <= son && k.govde <= k.son).then_some(k)
}

fn kutular(o: &Oku, mut i: u64, son: u64) -> Option<Vec<Kutu>> {
    let mut v = Vec::new();
    while i + 8 <= son {
        let k = kutu(o, i, son)?;
        i = k.son;
        v.push(k);
    }
    Some(v)
}

fn sec<'a>(v: &'a [Kutu], tur: &[u8; 4]) -> Option<&'a Kutu> {
    v.iter().find(|k| k.tur == *tur)
}

/// Kutuyu boş yer yapar.
fn bosalt(o: &Oku, k: &Kutu, s: &mut Silinen, m: &mut Yama) {
    if !matches!(&k.tur, b"free" | b"skip" | b"wide") {
        if let Some(b) = o.al(k.govde, (k.son - k.govde).min(1 << 20)) {
            s.tara(&b);
        }
        m.yeni(k.bas + 4, *b"free");
    }
    m.dolgu(k.govde, 0, k.son - k.govde);
}

/// mvhd, tkhd, mdhd: oluşturulma ve değiştirilme anları
fn anlar(o: &Oku, k: &Kutu, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    let n = if o.b8(k.govde)? == 1 { 16 } else { 8 };
    s.tarih |= o.al(k.govde + 4, n)?.iter().any(|b| *b != 0);
    m.dolgu(k.govde + 4, 0, n);
    Some(())
}

/// Resim mi (HEIC, AVIF), video ya da ses mi?
pub(super) fn bmff(o: &Oku, s: &mut Silinen) -> Option<(Yapi, bool)> {
    let mut m = Yama::default();
    let (mut i, mut resim, mut film, mut parcali, mut iz_silindi) = (0, false, false, false, false);
    while i < o.n {
        let Some(k) = kutu(o, i, o.n) else {
            if !resim && !film {
                return None;
            }
            // Sonunda, kutu olmayan bir ek (bazı telefonlar kendi kaydını ekler)
            s.diger = true;
            m.kes = Some(i);
            break;
        };
        match &k.tur {
            b"ftyp" | b"mdat" | b"sidx" | b"styp" | b"mfra" | b"ssix" | b"pdin" => {}
            b"moof" => parcali = true,
            b"moov" => {
                iz_silindi |= moov(o, &k, s, &mut m)?;
                film = true;
            }
            b"meta" if o.dizi::<4>(k.govde + 4 + 16)? == *b"pict" => {
                ogeler(o, &k, s, &mut m)?;
                resim = true;
            }
            _ => bosalt(o, &k, s, &mut m),
        }
        i = k.son;
    }
    if !resim && !film || parcali && iz_silindi {
        return None; // silinen izin parçaları dosyaya dağılmış olur
    }
    Some((m.uygula(o.n)?, resim && !film))
}

/// Dönen: bir iz tümüyle silindi mi
fn moov(o: &Oku, k: &Kutu, s: &mut Silinen, m: &mut Yama) -> Option<bool> {
    let mut silindi = false;
    for c in kutular(o, k.govde, k.son)? {
        match &c.tur {
            b"mvhd" => anlar(o, &c, s, m)?,
            b"trak" => silindi |= iz(o, &c, s, m)?,
            b"mvex" | b"iods" | b"pssh" | b"clip" | b"ctab" => {}
            b"cmov" | b"rmra" => return None, // sıkıştırılmış ya da başka dosyayı gösteren dizin
            _ => bosalt(o, &c, s, m),
        }
    }
    Some(silindi)
}

fn iz(o: &Oku, k: &Kutu, s: &mut Silinen, m: &mut Yama) -> Option<bool> {
    let cocuk = kutular(o, k.govde, k.son)?;
    let mdia = sec(&cocuk, b"mdia")?;
    let ortam = kutular(o, mdia.govde, mdia.son)?;
    let hdlr = sec(&ortam, b"hdlr")?;
    let minf = sec(&ortam, b"minf")?;
    let bilgi = kutular(o, minf.govde, minf.son)?;
    let stbl = sec(&bilgi, b"stbl")?;
    let ad = o.al(hdlr.govde + 24, (hdlr.son - hdlr.govde).checked_sub(24)?)?;
    let tur = o.dizi::<4>(hdlr.govde + 8)?;
    let kalir = match &tur {
        b"vide" | b"soun" | b"clcp" | b"auxv" | b"pict" => true,
        b"text" | b"sbtl" | b"subt" => bul(&ad, b"DJI", 0).is_none(), // uçangözler konumu altyazı olarak yazar
        _ => false,
    };
    if !kalir {
        // Çekimle birlikte kaydedilen konum, hareket, saat… izi: verisi de silinir.
        for (i, n) in ornekler(o, stbl)? {
            m.dolgu(i, 0, n);
        }
        s.diger = true;
        s.tarih |= tur == *b"tmcd";
        s.konum |= tur != *b"tmcd" && tur != *b"hint";
        bosalt(o, k, s, m);
        return Some(true);
    }
    for c in &cocuk {
        match &c.tur {
            b"tkhd" => anlar(o, c, s, m)?,
            b"udta" | b"meta" | b"uuid" | b"free" | b"skip" => bosalt(o, c, s, m),
            // Silinen izlere bağlantılar
            b"tref" => kutular(o, c.govde, c.son)?.iter().filter(|r| matches!(&r.tur, b"tmcd" | b"cdsc" | b"hint")).for_each(|r| bosalt(o, r, &mut Silinen::default(), m)),
            _ => {}
        }
    }
    for c in &ortam {
        match &c.tur {
            b"mdhd" => anlar(o, c, s, m)?,
            b"udta" | b"meta" | b"uuid" | b"free" | b"skip" => bosalt(o, c, s, m),
            _ => {}
        }
    }
    // Kaydeden programın adı
    m.dolgu(hdlr.govde + 24, 0, ad.len() as u64);
    if let Some(h) = sec(&bilgi, b"hdlr").filter(|h| h.son - h.govde > 24) {
        m.dolgu(h.govde + 24, 0, h.son - h.govde - 24);
    }
    if &tur == b"vide" {
        let stsd = kutular(o, stbl.govde, stbl.son)?;
        let stsd = sec(&stsd, b"stsd")?;
        for e in kutular(o, stsd.govde + 8, stsd.son)?.iter().filter(|e| e.son - e.bas >= 86) {
            m.dolgu(e.bas + 20, 0, 4);
            m.dolgu(e.bas + 50, 0, 32);
        }
    }
    Some(false)
}

/// İzin örneklerinin dosyadaki yerleri
fn ornekler(o: &Oku, stbl: &Kutu) -> Option<Vec<(u64, u64)>> {
    let c = kutular(o, stbl.govde, stbl.son)?;
    let tablo = |k: &Kutu, bas: u64, adet: u64, en: usize| -> Option<Vec<u64>> {
        if adet.checked_mul(en as u64)? > k.son.checked_sub(k.govde + bas)? {
            return None;
        }
        Some(o.al(k.govde + bas, adet * en as u64)?.chunks(en).map(|b| b.iter().fold(0, |a, x| a << 8 | *x as u64)).collect())
    };
    let yerler = match (sec(&c, b"stco"), sec(&c, b"co64")) {
        (Some(k), _) => tablo(k, 8, o.b32(k.govde + 4)?, 4)?,
        (_, Some(k)) => tablo(k, 8, o.b32(k.govde + 4)?, 8)?,
        _ => return None,
    };
    let z = sec(&c, b"stsz")?;
    let (sabit, adet) = (o.b32(z.govde + 4)?, o.b32(z.govde + 8)?);
    let boylar = if sabit == 0 { tablo(z, 12, adet, 4)? } else { Vec::new() };
    let sc = sec(&c, b"stsc")?;
    let kume = tablo(sc, 8, o.b32(sc.govde + 4)? * 3, 4)?;
    let mut v: Vec<(u64, u64)> = Vec::new();
    let (mut ornek, mut k) = (0, 0);
    for (i, yer) in yerler.iter().enumerate() {
        while kume.get(3 * (k + 1)).is_some_and(|ilk| *ilk <= i as u64 + 1) {
            k += 1;
        }
        let n = *kume.get(3 * k + 1)?;
        let boy = if sabit == 0 {
            let son = (ornek + n as usize).min(boylar.len());
            boylar.get(ornek..son)?.iter().sum()
        } else {
            sabit * n.min(adet.saturating_sub(ornek as u64))
        };
        ornek += n as usize;
        if boy > 0 {
            v.push((*yer, boy));
        }
    }
    v.sort_unstable();
    v.dedup();
    Some(v)
}

/// HEIC, AVIF: EXIF ve XMP öğelerinin içi boşaltılır. (Görüntünün yönü ayrı bir özelliktedir, değişmez.)
fn ogeler(o: &Oku, k: &Kutu, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    let c = kutular(o, k.govde + 4, k.son)?;
    let iinf = sec(&c, b"iinf")?;
    let bas = iinf.govde + if o.b8(iinf.govde)? == 0 { 6 } else { 8 };
    let mut sil = Vec::new();
    for e in kutular(o, bas, iinf.son)?.iter().filter(|e| &e.tur == b"infe") {
        let v = o.b8(e.govde)?;
        let (no, yer) = match v {
            2 => (o.b16(e.govde + 4)?, e.govde + 8),
            3 => (o.b32(e.govde + 4)?, e.govde + 10),
            _ => return None,
        };
        match &o.dizi::<4>(yer)? {
            b"Exif" => sil.push((no, true)),
            b"mime" | b"uri " | b"jumb" => sil.push((no, false)),
            _ => {}
        }
    }
    // Öğelerin yerleri
    let l = sec(&c, b"iloc")?;
    let surum = o.b8(l.govde)?;
    let en = o.b16(l.govde + 4)?;
    let (yer_en, boy_en, taban_en, sira_en) = (en >> 12, en >> 8 & 15, en >> 4 & 15, if surum > 0 { en & 15 } else { 0 });
    let mut i = l.govde + 6;
    let mut al = |n: u64| -> Option<u64> {
        let v = o.al(i, n)?.iter().fold(0u64, |a, x| a << 8 | *x as u64);
        i += n;
        Some(v)
    };
    let no_en = if surum < 2 { 2 } else { 4 };
    for _ in 0..al(no_en)? {
        let no = al(no_en)?;
        let yontem = if surum > 0 { al(2)? & 15 } else { 0 };
        al(2)?;
        let taban = al(taban_en)?;
        for _ in 0..al(2)? {
            al(sira_en)?;
            let (yer, boy) = (taban + al(yer_en)?, al(boy_en)?);
            let Some((_, exif)) = sil.iter().find(|x| x.0 == no) else { continue };
            let yer = match yontem {
                0 => yer,
                1 => sec(&c, b"idat")?.govde + yer,
                _ => return None,
            };
            let v = o.al(yer, boy)?;
            if *exif {
                let t = v.get(..4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()) as usize) + 4;
                resim::exif(v.get(t..).unwrap_or(&[]), s);
                // İçinde hiçbir bilgi olmayan geçerli bir EXIF
                let bos = b"\0\0\0\0MM\0*\0\0\0\x08\0\0\0\0\0\0";
                let n = bos.len().min(v.len());
                m.yeni(yer, &bos[..n]);
                m.dolgu(yer + n as u64, 0, boy - n as u64);
            } else {
                s.tara(&v);
                m.dolgu(yer, b' ', boy);
            }
        }
    }
    // Renk profilindeki adlar ve tarih
    if let Some(p) = sec(&c, b"iprp") {
        for oz in kutular(o, p.govde, p.son)?.iter().filter(|x| &x.tur == b"ipco") {
            for x in kutular(o, oz.govde, oz.son)?.iter().filter(|x| &x.tur == b"colr") {
                if matches!(&o.dizi::<4>(x.govde)?, b"prof" | b"rICC") {
                    let mut v = o.al(x.govde + 4, x.son - x.govde - 4)?;
                    resim::icc(&mut v);
                    m.yeni(x.govde + 4, v);
                }
            }
        }
    }
    c.iter().filter(|x| matches!(&x.tur, b"udta" | b"uuid" | b"free" | b"skip")).for_each(|x| bosalt(o, x, s, m));
    Some(())
}

// ───────────────────────────── MKV, WebM ─────────────────────────────

/// Öğe: kimliği, başlığının boyu, içinin boyu (`None`: bilinmiyor, sonuna dek sürer)
fn oge(o: &Oku, i: u64) -> Option<(u64, u64, Option<u64>)> {
    let ilk = o.b8(i)?;
    let k = ilk.leading_zeros() as u64 + 1;
    if k > 4 {
        return None;
    }
    let sayi = |i: u64, n: u64| o.al(i, n).map(|b| b.iter().fold(0u64, |a, x| a << 8 | *x as u64));
    let kimlik = sayi(i, k)?;
    let n = o.b8(i + k)?.leading_zeros() as u64 + 1;
    if n > 8 {
        return None;
    }
    let maske = (1u64 << (7 * n)) - 1;
    let boy = sayi(i + k, n)? & maske;
    Some((kimlik, k + n, (boy != maske).then_some(boy)))
}

/// Öğenin yerine aynı uzunlukta boşluk (Void) öğesi koyar.
fn oge_bosalt(i: u64, son: u64, m: &mut Yama) {
    let toplam = son - i;
    let n = if toplam < 129 { 1 } else { (toplam - 2).min(8) };
    let ic = toplam - 1 - n;
    let boy = ic | 1 << (7 * n);
    m.yeni(i, [&[0xec], &boy.to_be_bytes()[8 - n as usize..]].concat());
    m.dolgu(i + 1 + n, 0, ic);
}

fn izler(o: &Oku, mut k: u64, son: u64, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    while k < son {
        let (kimlik, b, n) = oge(o, k)?;
        let bitis = k + b + n?;
        if bitis > son {
            return None;
        }
        match kimlik {
            0xae => izler(o, k + b, bitis, s, m)?,
            0x536e | 0xbf => {
                s.diger |= kimlik == 0x536e;
                oge_bosalt(k, bitis, m);
            }
            _ => {}
        }
        k = bitis;
    }
    Some(())
}

pub(super) fn mkv(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    const BOLUM: u64 = 0x18538067;
    const KUME: u64 = 0x1f43b675;
    let mut m = Yama::default();
    let (mut i, mut bilgi) = (0, false);
    while i < o.n {
        let (kimlik, bas, boy) = oge(o, i)?;
        let govde = i + bas;
        // Kayıt yarıda kesildiyse son öğe dosyanın sonunu aşar.
        let son = boy.map_or(o.n, |b| (govde + b).min(o.n));
        i = match kimlik {
            BOLUM => govde,
            KUME if boy.is_none() => govde,
            0x1549a966 => {
                let mut k = govde;
                while k < son {
                    let (kimlik, b, n) = oge(o, k)?;
                    let bitis = k + b + n?;
                    if bitis > son {
                        return None;
                    }
                    match kimlik {
                        // Zorunlu adlar (yazan program): yerinde boşluk
                        0x4d80 | 0x5741 => {
                            s.cihaz = true;
                            m.dolgu(k + b, b' ', n?);
                        }
                        // Tarih, başlık, dosya adları, bölüm kimlikleri; sağlama toplamı da artık tutmaz
                        0x4461 | 0x7ba9 | 0x7384 | 0x3c83ab | 0x3e83bb | 0x73a4 | 0x3cb923 | 0x3eb923 | 0x4444 | 0xbf | 0xec => {
                            s.tarih |= kimlik == 0x4461;
                            s.diger |= matches!(kimlik, 0x7ba9 | 0x7384);
                            oge_bosalt(k, bitis, &mut m);
                        }
                        _ => {}
                    }
                    k = bitis;
                }
                bilgi = true;
                son
            }
            // İzler: adları (programın ya da kullanıcının yazdığı)
            0x1654ae6b => {
                boy?;
                izler(o, govde, son, s, &mut m)?;
                son
            }
            0x1254c367 => {
                boy?;
                s.tara(&o.al(govde, (son - govde).min(1 << 20))?);
                oge_bosalt(i, son, &mut m);
                son
            }
            // Ekler: altyazının yazı tipleri kalır, kapak resmi gibi olanlar silinir.
            0x1941a469 => {
                boy?;
                let mut k = govde;
                while k < son {
                    let (_, b, n) = oge(o, k)?;
                    let bitis = (k + b + n?).min(son);
                    let v = o.al(k, (bitis - k).min(4096))?.to_ascii_lowercase();
                    if ![&b"font"[..], b"truetype", b"opentype"].iter().any(|t| bul(&v, t, 0).is_some()) {
                        s.diger = true;
                        oge_bosalt(k, bitis, &mut m);
                    }
                    k = bitis;
                }
                son
            }
            0xec => {
                oge_bosalt(i, son, &mut m);
                son
            }
            _ => {
                boy?;
                son
            }
        };
    }
    if !bilgi {
        return None;
    }
    m.uygula(o.n)
}

// ───────────────────────────── WAV, AVI ─────────────────────────────

pub(super) fn riff(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let mut m = Yama::default();
    let avi = &o.dizi::<4>(8)? == b"AVI ";
    let mut i = 0;
    // 1 GB'ı aşan AVI birkaç RIFF bölümünden oluşur.
    while i + 12 <= o.n && matches!(&o.dizi::<4>(i)?, b"RIFF" | b"RF64") {
        let n = o.l32(i + 4)?;
        let son = if n == 0 || n == 0xffff_ffff { o.n } else { (i + 8 + n + n % 2).min(o.n) };
        riff_ic(o, i + 12, son, avi, s, &mut m)?;
        i = son;
        if !avi {
            break;
        }
    }
    if i < o.n {
        s.diger = true;
        m.kes = Some(i);
    }
    m.uygula(o.n)
}

fn riff_ic(o: &Oku, mut i: u64, son: u64, avi: bool, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    while i + 8 <= son {
        let (tur, n) = (o.dizi::<4>(i)?, o.l32(i + 4)?);
        let govde = i + 8;
        let mut bitis = govde + n;
        if bitis > son {
            // Uzunluğu yazılmadan kalmış ses (kayıt yarıda kesilmiş ya da 4 GB'tan büyük)
            if &tur != b"data" && &tur != b"LIST" {
                return None;
            }
            bitis = son;
        }
        let alt = if &tur == b"LIST" { Some(o.dizi::<4>(govde)?) } else { None };
        match (&tur, alt.as_ref()) {
            (b"LIST", Some(b"hdrl" | b"strl")) if avi => riff_ic(o, govde + 4, bitis, avi, s, m)?,
            (b"LIST", Some(b"movi" | b"odml")) if avi => {}
            (b"avih" | b"strh" | b"strf" | b"strd" | b"indx" | b"vprp" | b"idx1" | b"dmlh", _) if avi => {}
            (b"fmt " | b"data" | b"fact" | b"ds64", _) if !avi => {}
            _ => {
                if !matches!(&tur, b"JUNK" | b"junk" | b"PAD " | b"FLLR") {
                    s.tarih |= matches!(&tur, b"IDIT" | b"bext");
                    s.tara(&o.al(i, (bitis - i).min(1 << 20))?);
                    m.yeni(i, *b"JUNK");
                }
                m.dolgu(govde, 0, bitis - govde);
            }
        }
        i = bitis + n % 2;
    }
    Some(())
}
