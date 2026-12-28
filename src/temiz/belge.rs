//! Belgeler: PDF, Word/Excel/PowerPoint (docx, xlsx, pptx) ve LibreOffice (odt, ods, odp). Yazar, program, tarihler,
//! bilgisayardaki dosya yolları ve içindeki fotoğraf, video ve belgelerin bilgileri silinir; belgenin yazdıkları değişmez.

use super::*;
use flate2::read::{DeflateDecoder, ZlibDecoder};
use flate2::write::{DeflateEncoder, ZlibEncoder};
use flate2::Compression;
use std::collections::HashSet;
use std::io::{Read, Write};

// ───────────────────────────── PDF ─────────────────────────────

fn bosluk(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

/// Boşlukları ve açıklamaları atlar.
fn atla(b: &[u8], mut i: usize) -> usize {
    while let Some(x) = b.get(i) {
        if *x == b'%' {
            i += b[i..].iter().position(|x| matches!(x, 10 | 13)).unwrap_or(b.len() - i);
        } else if !bosluk(*x) {
            break;
        } else {
            i += 1;
        }
    }
    i
}

/// Sayı ve bittiği yer
fn sayi(b: &[u8], i: usize) -> Option<(usize, usize)> {
    let i = atla(b, i);
    let n = b.get(i..)?.iter().take_while(|x| x.is_ascii_digit()).count();
    Some((std::str::from_utf8(&b[i..i + n]).ok()?.parse().ok()?, i + n))
}

/// Sözlüğün (`<<…>>`) sonu
fn sozluk(b: &[u8], mut i: usize) -> Option<usize> {
    let mut derin = 0;
    loop {
        match b.get(i)? {
            b'<' if b.get(i + 1) == Some(&b'<') => {
                derin += 1;
                i += 2;
            }
            b'>' if b.get(i + 1) == Some(&b'>') => {
                derin -= 1;
                i += 2;
                if derin == 0 {
                    return Some(i);
                }
            }
            b'(' => {
                let mut ic = 0;
                loop {
                    match b.get(i)? {
                        b'\\' => i += 1,
                        b'(' => ic += 1,
                        b')' => ic -= 1,
                        _ => {}
                    }
                    i += 1;
                    if ic == 0 {
                        break;
                    }
                }
            }
            b'%' => i = atla(b, i),
            _ => i += 1,
        }
    }
}

/// Sözlükte (ve içindekilerde) `ad`'ın değerlerinin başladığı yerler
fn degerler<'a>(soz: &'a [u8], ad: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let mut i = 0;
    std::iter::from_fn(move || {
        while let Some(k) = bul(soz, ad, i) {
            i = k + ad.len();
            if soz.get(i).is_none_or(|x| bosluk(*x) || b"/<([>0123456789+-".contains(x)) {
                return Some(atla(soz, i));
            }
        }
        None
    })
}

fn deger(soz: &[u8], ad: &[u8]) -> Option<usize> {
    degerler(soz, ad).next()
}

fn adi(soz: &[u8], ad: &[u8], deg: &[u8]) -> bool {
    deger(soz, ad).is_some_and(|i| soz[i..].starts_with(deg) && soz.get(i + deg.len()).is_none_or(|x| bosluk(*x) || b"/<([>]".contains(x)))
}

/// `i`'de başlayan yazının (`(…)` ya da `<…>`) içi: yeri ve uzunluğu. Boşsa ya da yazı değilse `None`
fn yazinin_ici(soz: &[u8], i: usize) -> Option<(usize, usize)> {
    let son = match soz.get(i)? {
        b'(' => {
            let (mut j, mut derin) = (i + 1, 1);
            while let Some(x) = soz.get(j) {
                match x {
                    b'\\' => j += 1,
                    b'(' => derin += 1,
                    b')' => derin -= 1,
                    _ => {}
                }
                if derin == 0 {
                    break;
                }
                j += 1;
            }
            j
        }
        b'<' if soz.get(i + 1) != Some(&b'<') => i + soz[i..].iter().position(|x| *x == b'>')?,
        _ => return None,
    };
    soz.get(i + 1..son)?.iter().any(|x| *x != b' ').then_some((i + 1, son - i - 1))
}

/// Belgeye eklenmiş notun (vurgu, yazı, çizim…) sahibinin adı ve notun tarihleri: içlerinin yeri ve uzunluğu.
/// Form alanlarının adı da `/T`'dir, onlara dokunulmaz.
fn yorumcu(soz: &[u8]) -> Vec<(usize, usize)> {
    const TUR: &[&[u8]] = &[
        b"/Text", b"/FreeText", b"/Highlight", b"/Underline", b"/Squiggly", b"/StrikeOut", b"/Caret", b"/Ink", b"/Line", b"/Square", b"/Circle",
        b"/Polygon", b"/PolyLine", b"/Stamp", b"/FileAttachment", b"/Popup", b"/Redact", b"/Sound",
    ];
    if !TUR.iter().any(|t| adi(soz, b"/Subtype", t)) || deger(soz, b"/Rect").is_none() {
        return Vec::new();
    }
    [&b"/T"[..], b"/M", b"/CreationDate"].iter().filter_map(|ad| yazinin_ici(soz, deger(soz, ad)?)).collect()
}

/// Nesnenin sözlüğündeki kişisel bilgiler: not sahipleri, programların kendileri için yazdıkları ve sayfanın son
/// değiştirildiği an. Dönen: yerleri ve yerlerine konacaklar (aynı uzunlukta).
/// `None`: bilgi başka nesnelerdedir (çizim programının sakladığı asıl dosya yazarın adını da taşır) ya da belgeye dosya
/// eklenmiştir; ayıklanamaz.
fn ozel(soz: &[u8], s: &mut Silinen) -> Option<Vec<(usize, Vec<u8>)>> {
    if deger(soz, b"/EF").is_some() {
        return None;
    }
    let mut v = Vec::new();
    for ad in [&b"/PieceInfo"[..], b"/CreatorInfo"] {
        for bas in degerler(soz, ad) {
            if !soz[bas..].starts_with(b"<<") {
                return None;
            }
            let son = sozluk(soz, bas)?;
            let ic = &soz[bas..son];
            if ic.windows(3).any(|w| bosluk(w[0]) && w[1] == b'R' && (bosluk(w[2]) || b"/<([>]".contains(&w[2]))) {
                return None;
            }
            if ic.iter().any(|x| !bosluk(*x) && !b"<>".contains(x)) {
                s.diger = true;
                v.push((bas, bos_sozluk(son - bas)?));
            }
        }
    }
    let program = v.len();
    let yazi = |v: &mut Vec<(usize, Vec<u8>)>, (i, n): (usize, usize)| {
        if !v[..program].iter().any(|(b, d)| (*b..*b + d.len()).contains(&i)) {
            v.push((i, vec![b' '; n]));
        }
    };
    for i in degerler(soz, b"/LastModified") {
        if let Some(y) = yazinin_ici(soz, i) {
            s.tarih = true;
            yazi(&mut v, y);
        }
    }
    for y in yorumcu(soz) {
        s.kisi = true;
        yazi(&mut v, y);
    }
    // Belgeyi yazanın bilgisayarındaki dosyalara bağlantılar (Word, dosya bağlantılarını tam yollarıyla yazar)
    for ad in [&b"/URI"[..], b"/F", b"/UF", b"/Alt"] {
        for i in degerler(soz, ad) {
            let Some((i, n)) = yazinin_ici(soz, i) else { continue };
            let e: String = soz[i..i + n].iter().filter(|x| **x != 0).map(|x| *x as char).collect();
            let e = e.trim_start_matches("\u{fe}\u{ff}");
            if dosya_yolu(e) || ad == b"/Alt" && dosya_adi(e) {
                s.diger = true;
                yazi(&mut v, (i, n));
            }
        }
    }
    Some(v)
}

/// Belge bilgisi nesnesinin yerine aynı uzunlukta boş sözlük
fn bos_sozluk(n: usize) -> Option<Vec<u8>> {
    let mut v = vec![b' '; n];
    v.get_mut(..4)?.copy_from_slice(b"<<>>");
    Some(v)
}

pub(super) fn pdf(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    let b = o.al(0, o.n)?;
    // İmzalı belgede değişiklik imzayı bozar, şifrelide içerik okunamaz; LibreOffice belgenin aslını da ekleyebilir.
    if [&b"/ByteRange"[..], b"/Encrypt", b"/AdditionalStreams"].iter().any(|a| bul(&b, a, 0).is_some()) {
        return None;
    }
    let mut m = Yama::default();
    // Belge bilgisinin numaraları (belge değiştirilip üstüne kaydedildiyse eski sürümlerininkiler de)
    let mut bilgi = HashSet::new();
    let mut i = 0;
    while let Some(k) = bul(&b, b"/Info", i) {
        i = k + 5;
        let basvuru = || {
            let (no, j) = sayi(&b, i)?;
            let (_, j) = sayi(&b, j)?;
            let j = atla(&b, j);
            (b.get(j) == Some(&b'R')).then_some((no, j + 1))
        };
        if let Some((no, son)) = basvuru() {
            bilgi.insert(no);
            m.dolgu(k as u64, b' ', (son - k) as u64);
        } else if b[atla(&b, i)..].starts_with(b"<<") {
            let (bas, son) = (atla(&b, i), sozluk(&b, atla(&b, i))?);
            s.tara(&b[bas..son]);
            m.yeni(bas as u64, bos_sozluk(son - bas)?);
        }
    }
    let mut i = 0;
    while let Some(k) = bul(&b, b"obj", i) {
        i = k + 3;
        // "12 0 obj" (endobj değil)
        let geri = |mut j: usize| {
            while j > 0 && bosluk(b[j - 1]) {
                j -= 1;
            }
            let son = j;
            while j > 0 && b[j - 1].is_ascii_digit() {
                j -= 1;
            }
            (j < son).then_some(j)
        };
        let Some(no) = geri(k).and_then(geri).and_then(|j| sayi(&b, j)) else { continue };
        let bas = atla(&b, i);
        if !b[bas..].starts_with(b"<<") {
            continue;
        }
        let son = sozluk(&b, bas)?;
        i = son;
        let soz = &b[bas..son];
        let q = atla(&b, son);
        if !bilgi.contains(&no.0) {
            ozel(soz, s)?.into_iter().for_each(|(i, d)| m.yeni((bas + i) as u64, d));
        }
        if b[q..].starts_with(b"stream") {
            let v = q + 6 + if b[q + 6..].starts_with(b"\r\n") { 2 } else { 1 };
            let bitis = deger(soz, b"/Length")
                .and_then(|j| sayi(soz, j))
                .map(|(n, _)| v + n)
                .filter(|son| b.get(*son..).is_some_and(|k| k[atla(k, 0)..].starts_with(b"endstream")))
                .or_else(|| bul(&b, b"endstream", v))?;
            akis(&b, soz, v, bitis, &bilgi, s, &mut m)?;
            i = bitis;
        } else if bilgi.contains(&no.0) {
            s.tara(soz);
            m.yeni(bas as u64, bos_sozluk(soz.len())?);
        }
    }
    m.uygula(o.n)
}

/// Akışın süzgeci: `None` yok, `Some(true)` yalnızca FlateDecode, `Some(false)` başkası
fn suzgec(soz: &[u8]) -> Option<bool> {
    let i = deger(soz, b"/Filter")?;
    let dizi = soz[i..].starts_with(b"[");
    let i = if dizi { atla(soz, i + 1) } else { i };
    let son = i + b"/FlateDecode".len();
    Some(soz[i..].starts_with(b"/FlateDecode") && (!dizi || soz.get(atla(soz, son)) == Some(&b']')))
}

/// Fotoğraf bir de FlateDecode ile sıkıştırılmış mı?
fn iki_kat(soz: &[u8]) -> bool {
    let sonra = |i: usize, ad: &[u8]| soz[i..].starts_with(ad).then(|| atla(soz, i + ad.len()));
    deger(soz, b"/Filter").and_then(|i| sonra(i, b"[")).and_then(|i| sonra(i, b"/FlateDecode")).is_some_and(|i| sonra(i, b"/DCTDecode").is_some())
}

fn akis(b: &[u8], soz: &[u8], bas: usize, son: usize, bilgi: &HashSet<usize>, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    let v = &b[bas..son];
    let suzgec = if iki_kat(soz) { Some(true) } else { suzgec(soz) };
    let flate = suzgec == Some(true);
    let ac = || {
        let mut x = Vec::new();
        if !flate {
            return suzgec.is_none().then(|| v.to_vec());
        }
        ZlibDecoder::new(v).take(BELLEK).read_to_end(&mut x).ok()?;
        Some(x)
    };
    // Yeni içerik eskisinden uzun olamaz: dosyadaki adresler değişmemeli.
    let mut yaz = |x: &[u8]| {
        let mut z = x.to_vec();
        if flate {
            let mut k = ZlibEncoder::new(Vec::new(), Compression::best());
            k.write_all(x).ok()?;
            z = k.finish().ok()?;
        }
        let kalan = v.len().checked_sub(z.len())?;
        m.yeni(bas as u64, z);
        m.dolgu((bas + v.len() - kalan) as u64, if flate { 0 } else { b' ' }, kalan as u64);
        Some(())
    };
    if adi(soz, b"/Type", b"/Metadata") {
        s.tara(&ac().unwrap_or_default());
        return match (flate, suzgec) {
            (true, _) => yaz(b""),
            (_, None) => yaz(&vec![b' '; v.len()]),
            _ => None,
        };
    }
    if adi(soz, b"/Type", b"/ObjStm") {
        if deger(soz, b"/DecodeParms").is_some() {
            return None;
        }
        let (n, ilk) = (sayi(soz, deger(soz, b"/N")?)?.0, sayi(soz, deger(soz, b"/First")?)?.0);
        let mut x = ac()?;
        let mut yer = Vec::new();
        let mut i = 0;
        for _ in 0..n {
            let (no, j) = sayi(&x, i)?;
            let (k, j) = sayi(&x, j)?;
            yer.push((no, ilk + k));
            i = j;
        }
        let mut degisti = false;
        for (k, (no, i)) in yer.iter().enumerate() {
            let son = yer.get(k + 1).map_or(x.len(), |y| y.1);
            let e = x.get_mut(*i..son)?;
            if bilgi.contains(no) {
                s.tara(e);
                e.copy_from_slice(&bos_sozluk(e.len())?);
                degisti = true;
                continue;
            }
            for (i, d) in ozel(e, s)? {
                e[i..i + d.len()].copy_from_slice(&d);
                degisti = true;
            }
        }
        return if degisti { yaz(&x) } else { Some(()) };
    }
    // Taranmış ya da belgeye konmuş fotoğraf
    if iki_kat(soz) {
        let x = ac()?;
        let y = resim::jpeg(&Oku::bellek(&x), s)?.topla(&x);
        return if y == x { Some(()) } else { yaz(&y) };
    }
    if v.starts_with(b"\xff\xd8\xff") {
        return fotograf(v, bas, s, m);
    }
    // Renk profili (ekranın adını taşıyabilir)
    if deger(soz, b"/N").is_some() {
        if let Some(x) = ac() {
            let mut y = x.clone();
            resim::icc(&mut y);
            return if y == x { Some(()) } else { yaz(&y) };
        }
    }
    Some(())
}

/// Fotoğrafın kendi bilgilerini yerinde boşaltır. (Yeniden yazılsaydı, taranmış belgenin bütün sayfaları belleğe alınırdı.)
fn fotograf(v: &[u8], bas: usize, s: &mut Silinen, m: &mut Yama) -> Option<()> {
    let bolum = resim::bolumler(&Oku::bellek(v))?;
    let (mut profil, mut yer) = (Vec::new(), Vec::new());
    for (isaret, i, son) in &bolum {
        let i = *i as usize + 4;
        let govde = v.get(i..*son as usize).unwrap_or(&[]);
        if *isaret == 0xe2 && govde.starts_with(resim::ICC) && govde.len() > 14 {
            yer.push((i + 14, govde.len() - 14));
            if govde[12] as usize != yer.len() {
                return None;
            }
            profil.extend_from_slice(&govde[14..]);
        } else if matches!(isaret, 0xe1..=0xed | 0xef | 0xfe) {
            if govde.starts_with(b"Exif\0") {
                resim::exif(govde.get(6..).unwrap_or(&[]), s);
            } else {
                s.tara(govde);
            }
            m.dolgu((bas + i) as u64, 0, govde.len() as u64);
        } else if *isaret == 0xe0 && govde.len() > 14 {
            // Küçük resim (kırpılmadan önceki hâli olabilir)
            let n = if govde.starts_with(b"JFIF\0") { 12 } else { 0 };
            s.diger = true;
            m.dolgu((bas + i + n) as u64, 0, (govde.len() - n) as u64);
        }
    }
    resim::icc(&mut profil);
    let mut kalan = &profil[..];
    for (i, n) in yer {
        let (p, k) = kalan.split_at(n);
        kalan = k;
        if p != &v[i..i + n] {
            m.yeni((bas + i) as u64, p);
        }
    }
    // Resim bittikten sonrası (telefonların eklediği video, ikinci resim)
    let bitti = bolum.last()?.2 as usize;
    if v[bitti..].iter().any(|x| !bosluk(*x)) {
        s.diger = true;
        m.dolgu((bas + bitti) as u64, 0, (v.len() - bitti) as u64);
    }
    Some(())
}

// ───────────────────────────── Word, Excel, PowerPoint, LibreOffice ─────────────────────────────

struct Girdi {
    ad: Vec<u8>,
    utf8: bool,
    yontem: u16,
    crc: u32,
    /// Sıkışık ve açık boy
    boy: (u64, u64),
    yer: u64,
}

/// Belgenin içine konabilen, ayrıca temizlenecek dosyalar
const GOMULU: &[&str] = &[
    "jpg", "jpeg", "jfif", "png", "gif", "webp", "heic", "avif", "tif", "tiff", "mp4", "m4v", "mov", "m4a", "mp3", "wav", "avi", "mkv", "webm", "wmv", "wma",
    "docx", "docm", "xlsx", "xlsm", "xlsb", "pptx", "pptm", "odt", "ods", "odp", "doc", "xls", "ppt", "pdf",
];
/// Tarifle çizilen resimler: içlerine bakılmaz (`svg`'ye ayrıca bakılır).
const CIZIM: &[&str] = &["emf", "wmf", "emz", "wmz", "svm", "wdp", "pct", "pict", "svg"];
/// İçine bakılan bölüm belleğe alınır; bundan büyüğü temizlenemez sayılır.
const GIRDI: u64 = 64 << 20;

fn uzantisi(ad: &str) -> String {
    ad.rsplit_once('.').map(|x| x.1.to_ascii_lowercase()).unwrap_or_default()
}

/// Belgeye konmuş dosya mı? (Uzantısı her zaman doğru değildir: Word resmi ".tmp" diye de saklar.)
fn gomulu(ad: &str) -> bool {
    let u = uzantisi(ad);
    GOMULU.contains(&&u[..]) || ["embeddings/", "media/", "Media/", "Pictures/"].iter().any(|k| ad.contains(k)) && !CIZIM.contains(&&u[..]) && u != "rels"
}

pub(super) fn ofis(o: &Oku, s: &mut Silinen) -> Option<Yapi> {
    if o.derin > 3 {
        return None;
    }
    let n = o.n.min(66_000);
    let kuyruk = o.al(o.n - n, n)?;
    let e = o.n - n + kuyruk.windows(4).rposition(|w| w == b"PK\x05\x06")? as u64;
    let (adet, mut i) = (o.l16(e + 10)?, o.l32(e + 16)?);
    let mut girdi = Vec::new();
    for _ in 0..adet {
        let b = o.dizi::<46>(i).filter(|b| b.starts_with(b"PK\x01\x02"))?;
        let l16 = |k: usize| u16::from_le_bytes([b[k], b[k + 1]]);
        let l32 = |k: usize| u32::from_le_bytes(b[k..k + 4].try_into().unwrap()) as u64;
        let (ad_boy, boy, yerel) = (l16(28) as u64, (l32(20), l32(24)), l32(42));
        // Parolalı girdi ya da 4 GB'tan büyük arşiv
        if l16(8) & 1 != 0 || !matches!(l16(10), 0 | 8) || [boy.0, boy.1, yerel].contains(&0xffff_ffff) {
            return None;
        }
        let yer = yerel + 30 + o.l16(yerel + 26)? + o.l16(yerel + 28)?;
        girdi.push(Girdi { ad: o.al(i + 46, ad_boy)?, utf8: l16(8) & 0x800 != 0, yontem: l16(10), crc: l32(16) as u32, boy, yer });
        i += 46 + ad_boy + l16(30) as u64 + l16(32) as u64;
    }
    girdi.sort_by_key(|g| g.yer);
    let var = |ad: &[u8]| girdi.iter().any(|g| g.ad == ad);
    let ms = var(b"[Content_Types].xml") && girdi.iter().any(|g| [&b"word/"[..], b"xl/", b"ppt/", b"visio/"].iter().any(|k| g.ad.starts_with(k)));
    let odf = girdi.first().is_some_and(|g| g.ad == b"mimetype" && g.yontem == 0 && o.al(g.yer, g.boy.0).is_some_and(|v| v.starts_with(b"application/vnd.oasis.opendocument")));
    // Tanınmayan arşiv; makrolar (kullanıcının klasörünü taşır); imzalı belge; eski sürümlerini de saklayan belge; ikili Excel
    // ve veri modeli; Visio yorumları
    const OLMAZ: &[&[u8]] = &[b"_xmlsignatures/", b"META-INF/documentsignatures.xml", b"VersionList.xml", b"xl/workbook.bin", b"xl/model/", b"visio/comments"];
    if !ms && !odf || girdi.iter().any(|g| g.ad.ends_with(b"vbaProject.bin") || OLMAZ.iter().any(|k| g.ad.starts_with(k))) {
        return None;
    }

    let mut y = Yapi::default();
    let mut dizin = Vec::new();
    let mut bellekte = 0;
    for mut g in girdi {
        let ad = String::from_utf8_lossy(&g.ad).to_string();
        let mut veri = None;
        if ilgili(&ad, ms) {
            if g.boy.0.max(g.boy.1) > GIRDI {
                return None;
            }
            let ham = o.al(g.yer, g.boy.0)?;
            let mut v = Vec::new();
            if g.yontem == 8 {
                DeflateDecoder::new(&ham[..]).take(g.boy.1 + 1).read_to_end(&mut v).ok()?;
            } else {
                v = ham;
            }
            if v.len() as u64 != g.boy.1 {
                return None;
            }
            let mut yeni = girdi_temizle(o, &ad, &v, ms, s)?;
            if yeni != v {
                drop(v);
                let mut c = flate2::Crc::new();
                c.update(&yeni);
                (g.crc, g.boy.1) = (c.sum(), yeni.len() as u64);
                if g.yontem == 8 {
                    let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
                    z.write_all(&yeni).ok()?;
                    yeni = z.finish().ok()?;
                }
                g.boy.0 = yeni.len() as u64;
                bellekte += g.boy.0;
                if bellekte > BELLEK {
                    return None;
                }
                veri = Some(yeni);
            }
        }
        // Zaman damgası, kullanıcı numarası gibi ekler yazılmaz.
        let ortak = [
            &20u16.to_le_bytes()[..],
            &(if g.utf8 { 0x800u16 } else { 0 }).to_le_bytes(),
            &g.yontem.to_le_bytes(),
            &[0, 0, 0x21, 0],
            &g.crc.to_le_bytes(),
            &(g.boy.0 as u32).to_le_bytes(),
            &(g.boy.1 as u32).to_le_bytes(),
            &(g.ad.len() as u16).to_le_bytes(),
            &[0, 0],
        ]
        .concat();
        let bas = y.boy() as u32;
        y.yeni([&b"PK\x03\x04"[..], &ortak, &g.ad].concat());
        match veri {
            Some(v) => y.yeni(v),
            None => y.asil(g.yer, g.boy.0),
        }
        dizin.extend_from_slice(&[&b"PK\x01\x02\x14\0"[..], &ortak, &[0; 10], &bas.to_le_bytes(), &g.ad].concat());
    }
    let (bas, boy, adet) = (y.boy() as u32, dizin.len() as u32, (adet as u16).to_le_bytes());
    y.yeni(dizin);
    y.yeni([&b"PK\x05\x06\0\0\0\0"[..], &adet, &adet, &boy.to_le_bytes(), &bas.to_le_bytes(), &[0, 0]].concat());
    Some(y)
}

/// Bu girdinin içine bakılacak mı? (Büyük sayfa ve yazı girdileri gereksiz yere açılmaz.)
fn ilgili(ad: &str, ms: bool) -> bool {
    const YERLER: &[&str] = &[
        "docProps/", "docMetadata/", "customXml/item", "xl/workbook.xml", "xl/connections.xml", "xl/comments", "xl/persons/", "xl/threadedComments/",
        "xl/revisions/", "xl/drawings/", "xl/pivotCache/pivotCacheDefinition", "xl/externalLinks/", "xl/ink/", "ppt/commentAuthors", "ppt/authors",
        "ppt/comments/", "ppt/changesInfos/", "ppt/revisionInfo", "ppt/slide", "ppt/notesSlides/", "ppt/charts/chart", "ppt/tags/", "ppt/ink/",
    ];
    let son = ad.rsplit('/').next().unwrap_or(ad);
    gomulu(ad)
        || if ms {
            [".rels", ".psmdcp", ".vml", ".svg"].iter().any(|u| ad.ends_with(u))
                || ad.contains("printerSettings")
                || ad.ends_with(".xml") && (YERLER.iter().any(|y| ad.starts_with(y)) || ad.starts_with("word/") && !ad.contains("/theme/") && son != "styles.xml")
        } else {
            // Belgeye konmuş tablo ve grafiklerin kendi klasörleri vardır; başka programların nesnelerinin uzantısı yoktur.
            ["meta.xml", "content.xml", "styles.xml", "settings.xml", "manifest.xml"].contains(&son) || ad.starts_with("Object ") && !ad.contains('/')
        }
}

/// Girdinin yeni içeriği. `None`: temizlenemiyor
fn girdi_temizle(o: &Oku, ad: &str, v: &[u8], ms: bool, s: &mut Silinen) -> Option<Vec<u8>> {
    let genis = |a: &str| a.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let gecer = |a: &str| bul(v, a.as_bytes(), 0).is_some() || bul(v, &genis(a), 0).is_some();
    if v.is_empty() {
        return Some(Vec::new());
    }
    if v.starts_with(b"\xd0\xcf\x11\xe0") {
        // Eski biçimde nesne: kendi yazar bilgisini ya da içindeki dosyanın bilgisayardaki yolunu taşıyorsa ayıklanamaz.
        return (!gecer("SummaryInformation") && !gecer("Ole10Native")).then(|| v.to_vec());
    }
    let uzanti = uzantisi(ad);
    if gomulu(ad) {
        return Some(ayikla(&o.ic(v), &uzanti, s)?.0.topla(v));
    }
    if uzanti == "bin" {
        let y = yazici(v)?;
        s.diger |= y != v;
        return Some(y);
    }
    if uzanti == "svg" {
        return (!["<metadata", "docname", "export-filename", "absref", "file:"].iter().any(|a| gecer(a))).then(|| v.to_vec());
    }
    if ad == "META-INF/manifest.xml" {
        return (!gecer("encryption-data")).then(|| v.to_vec()); // parolalı belgenin bölümleri okunamaz
    }
    // Yalnızca bilgi taşıyan bölümler boşaltılır.
    let kok = kok(v);
    let bilgi = if ms {
        ad.starts_with("docProps/") || ad.starts_with("docMetadata/") || ad == "word/people.xml" || ad.ends_with(".psmdcp")
            // SharePoint'in yazdıkları: belgeyi yazan, paylaşan, belgenin adresi…
            || ad.starts_with("customXml/") && kok.as_ref().is_some_and(|(k, ad)| ad.ends_with("properties") && k.contains("metadata/properties"))
    } else {
        ad.ends_with("meta.xml")
    };
    if bilgi {
        let (k, kok) = kok?;
        // Etiketlerin arasında yazı varsa bir bilgi taşıyordur.
        if v.windows(2).any(|w| w[0] == b'>' && !matches!(w[1], b'<' | b'\r' | b'\n' | b' ')) {
            s.tara(v);
        }
        return Some(if k.ends_with("/>") { k } else { format!("{k}</{kok}>") }.into_bytes());
    }
    if ad.starts_with("customXml/") {
        // Belgenin kendi verisi değişmez; ama Excel'in sorguları kaynak dosyaların yollarını sıkıştırılmış olarak saklar.
        return (!gecer("DataMashup") && (kok.is_some() || !gecer("metadata/properties"))).then(|| v.to_vec());
    }
    let Silinen { kisi, tarih, diger, .. } = s;
    let biri = |l: &[&str]| l.iter().any(|b| ad.starts_with(b));
    let kisiler = biri(&["ppt/commentAuthors", "ppt/authors", "ppt/changesInfos/", "xl/revisions/userNames"]);
    let tarihler = biri(&["ppt/comments/", "ppt/changesInfos/", "ppt/revisionInfo", "xl/revisions/"]);
    let mut olmaz = false;
    let mut x = nitelikler(v, |oge, n, e| {
        let resim = || oge.ends_with("Pr") && dosya_adi(e);
        let (silinen, yeni) = match n {
            // Yorum ve değişikliklerin kime ait olduğu ve ne zaman yapıldığı; özet tabloyu en son yenileyen
            "w:author" | "w:ed" | "displayName" | "userName" | "refreshedBy" => (&mut *kisi, "Author".to_string()),
            "name" if kisiler => (&mut *kisi, "Author".into()),
            "w:initials" => (&mut *kisi, "A".into()),
            "initials" if kisiler => (&mut *kisi, "A".into()),
            "userId" => (&mut *kisi, String::new()),
            "providerId" => (&mut *kisi, "None".into()),
            "w:date" | "w16du:dateUtc" | "w16cex:dateUtc" => (&mut *tarih, "2000-01-01T00:00:00Z".into()),
            "dT" => (&mut *tarih, "2000-01-01T00:00:00.00".into()),
            "timeString" => (&mut *tarih, "2000-01-01T00:00:00.000".into()),
            "dt" | "created" | "dateTime" if tarihler => (&mut *tarih, "2000-01-01T00:00:00.000".into()),
            "refreshedDate" => (&mut *tarih, "36526".into()),
            // Resimlerin adları. (Excel sayfasının ya da tablo sütununun adı da dosya adına benzeyebilir, o kalır.)
            "name" if resim() => (&mut *diger, "Picture".into()),
            "descr" if resim() => (&mut *diger, String::new()),
            "alt" if dosya_adi(e) => (&mut *diger, String::new()),
            "draw:name" if oge == "draw:frame" && dosya_adi(e) => (&mut *diger, "Image".into()),
            "o:title" => (&mut *diger, String::new()),
            // Dosyaların bilgisayardaki yerleri ("../": belgenin durduğu klasör)
            "url" if oge.ends_with(":absPath") => (&mut *diger, String::new()),
            "w:instr" => (&mut *diger, alan_kodu(e)),
            "xlink:href" if dosya_yolu(e) || e.starts_with("../") => (&mut *diger, format!("../{}", son_ad(e))),
            "Target" if dosya_yolu(e) && ad.ends_with("settings.xml.rels") => (&mut *diger, "Normal.dotm".into()),
            // Veri kaynağının tarifi (sunucu, kullanıcı adı), OneDrive'daki dosyanın kimliği
            "connection" | "driveId" => {
                olmaz = true;
                return None;
            }
            _ if !dosya_yolu(e) => return None,
            _ if yalniz_yol(e) => (&mut *diger, son_ad(e)),
            // Bir yazının ortasındaki yol ayıklanamaz.
            _ => {
                olmaz = true;
                return None;
            }
        };
        if yeni == e {
            return None;
        }
        *silinen = true;
        Some(yeni)
    })?;
    if olmaz {
        return None;
    }
    let yaz = |d: &'static str| move |_: &str| Some(d.to_string());
    if ms {
        x = icerik(x, "author", kisi, yaz("Author"));
        x = icerik(x, "w:instrText", diger, |e| Some(alan_kodu(e)));
        x = icerik(x, "c:f", diger, |e| {
            let bas = dosya_yolu(e).then(|| e.find('['))?;
            Some(format!("{}{}", if bas.is_some() || e.starts_with('\'') { "'" } else { "" }, bas.map_or_else(|| son_ad(e), |i| e[i..].into())))
        });
        x = bag_sil(x);
    } else {
        x = icerik(x, "dc:creator", kisi, yaz("Author"));
        x = icerik(x, "dc:date", tarih, yaz("2000-01-01T00:00:00"));
        x = icerik(icerik(x, "meta:creator-initials", kisi, yaz("A")), "loext:sender-initials", kisi, yaz("A"));
        for n in ["PrinterName", "PrinterSetup"] {
            x = ayar_sil(x, n, diger);
        }
    }
    Some(x)
}

/// Bölümün kök öğesinin açılışı (öncesindeki tanımla birlikte) ve adı
fn kok(v: &[u8]) -> Option<(String, String)> {
    let mut i = 0;
    loop {
        i = bul(v, b"<", i)?;
        if v.get(i + 1)?.is_ascii_alphabetic() {
            break;
        }
        i = bul(v, b">", i)?;
    }
    let son = bul(v, b">", i)? + 1;
    let ad: String = v[i + 1..son].iter().take_while(|x| !bosluk(**x) && !b"/>".contains(x)).map(|x| *x as char).collect();
    Some((String::from_utf8(v[..son].to_vec()).ok()?, ad))
}

/// Belgenin bilgilerine bağlı alanlar (kapaktaki başlık, yazar): bağ kaldırılır, sayfada yazan kalır. Bağ kalsaydı Word,
/// bilgi silindiği için sayfadaki yazıyı da kaldırırdı.
fn bag_sil(x: Vec<u8>) -> Vec<u8> {
    let (mut y, mut i, mut ilk) = (Vec::new(), 0, 0);
    while let Some(k) = bul(&x, b":dataBinding ", i) {
        let (Some(bas), Some(son)) = (x[..k].iter().rposition(|b| *b == b'<'), bul(&x, b"/>", k)) else { break };
        if x[bas + 1..k].iter().all(u8::is_ascii_alphanumeric) && ["coreProperties", "extended", "custom-properties", "metadata/properties"].iter().any(|a| bul(&x[bas..son], a.as_bytes(), 0).is_some()) {
            y.extend_from_slice(&x[ilk..bas]);
            ilk = son + 2;
        }
        i = son;
    }
    if ilk == 0 {
        return x;
    }
    y.extend_from_slice(&x[ilk..]);
    y
}

/// Alan kodundaki (`INCLUDEPICTURE "C:\\…"`) dosya yolları
fn alan_kodu(e: &str) -> String {
    let ayrac = if e.contains("&quot;") { "&quot;" } else { "\"" };
    let temiz = |p: &str| if dosya_yolu(p) { son_ad(p) } else { p.to_string() };
    let l: Vec<String> = e.split(ayrac).enumerate().map(|(i, p)| if i % 2 == 1 { temiz(p) } else { p.split(' ').map(temiz).collect::<Vec<_>>().join(" ") }).collect();
    l.join(ayrac)
}

/// Yazıcının kayıtlı ayarları: kâğıt ve yön kalır; yazıcının adı (çoğu kez sahibininki de) ve sürücünün yazdıkları silinir.
fn yazici(v: &[u8]) -> Option<Vec<u8>> {
    if v.starts_with(b"<?xml") {
        // macOS
        let bos = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict/></plist>\n";
        return Some(bos.into());
    }
    // Windows (DEVMODEW): 64 bayt ad … 68. baytta yapının, 70. baytta sürücünün ekinin boyu
    let boy = u16::from_le_bytes(v.get(68..70)?.try_into().ok()?) as usize;
    if boy < 156 || boy > v.len() {
        return None;
    }
    let mut x = v.to_vec();
    x[..64].fill(0);
    x[boy..].fill(0);
    Some(x)
}

/// Yolun yalnızca dosya adı
fn son_ad(e: &str) -> String {
    let ad = e.replace("%5C", "/").rsplit(['/', '\\']).next().unwrap_or("").to_string();
    if ad.is_empty() { ".".into() } else { ad }
}

/// İçinde bilgisayardaki (ya da sahibinin OneDrive'ındaki) bir dosyanın yolu geçiyor mu?
fn dosya_yolu(e: &str) -> bool {
    let b = e.as_bytes();
    let harf = |i: usize| b[i - 1].is_ascii_alphabetic() && (i < 2 || !b[i - 2].is_ascii_alphanumeric());
    let surucu = |i: usize| b[i] == b':' && matches!(b[i + 1], b'\\' | b'/') && harf(i);
    e.contains("file:/") || e.starts_with("file:") || e.starts_with("\\\\") || e.contains("d.docs.live.net/") || (1..b.len().max(2) - 1).any(surucu)
        || !e.contains("://") && (e.contains("/Users/") || e.contains("/home/"))
}

/// Yolun kendisi mi, yoksa yol bir yazının ortasında mı?
fn yalniz_yol(e: &str) -> bool {
    ["file:", "http", "\\\\", "/"].iter().any(|b| e.starts_with(b)) || e.get(1..2) == Some(":")
}

/// Bir dosyanın adı ya da yolu mu? (Office resmin adına ve alt yazısına kendiliğinden yazar; telefonların verdiği adlar
/// çekim anını taşır.)
fn dosya_adi(e: &str) -> bool {
    dosya_yolu(e) || GOMULU.contains(&&uzantisi(e)[..])
}

/// Etiketlerdeki nitelikleri sırayla gezer; `f(öğe, nitelik, değer)` yeni değeri verir (`None`: kalır). Belgede görünen
/// yazıya dokunulmaz. Beklenen biçimde (UTF-8, değerler tırnak içinde) olmayan bölüm için `None` döner.
fn nitelikler(x: &[u8], mut f: impl FnMut(&str, &str, &str) -> Option<String>) -> Option<Vec<u8>> {
    let yazi = |a: usize, b: usize| String::from_utf8_lossy(&x[a..b]);
    let ara = |i: usize, f: fn(u8) -> bool| Some(i + x.get(i..)?.iter().position(|b| f(*b))?);
    let (mut y, mut ilk, mut i) = (Vec::with_capacity(x.len()), 0, 0);
    while let Some(k) = bul(x, b"<", i) {
        let b = &x[k..];
        if b.starts_with(b"<!") {
            // Açıklama, ham yazı, belge türü
            let son: &[u8] = if b.starts_with(b"<!--") { b"-->" } else if b.starts_with(b"<![CDATA[") { b"]]>" } else { b">" };
            i = bul(x, son, k)? + son.len();
            continue;
        }
        i = ara(k, |b| bosluk(b) || b == b'>')?;
        let oge = yazi(k + 1, i);
        loop {
            i = ara(i, |b| !bosluk(b) && !matches!(b, b'/' | b'?'))?;
            if x[i] == b'>' {
                break;
            }
            let ad = i..ara(i, |b| bosluk(b) || matches!(b, b'=' | b'>'))?;
            let bas = ara(ad.end, |b| !bosluk(b) && b != b'=')? + 1;
            let son = match x[bas - 1] {
                b'"' => ara(bas, |b| b == b'"')?,
                b'\'' => ara(bas, |b| b == b'\'')?,
                _ => return None,
            };
            if let Some(d) = f(&oge, &yazi(ad.start, ad.end), &yazi(bas, son)) {
                y.extend_from_slice(&x[ilk..bas]);
                y.extend_from_slice(d.as_bytes());
                ilk = son;
            }
            i = son + 1;
        }
    }
    y.extend_from_slice(&x[ilk..]);
    Some(y)
}

/// `ad` öğelerinin (öneki ve nitelikleri olabilir) içindeki yazıyı değiştirir (`f` `None` dönerse kalır).
fn icerik(x: Vec<u8>, ad: &str, degisti: &mut bool, f: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    let (mut y, mut i, mut ilk) = (Vec::new(), 0, 0);
    while let Some(k) = bul(&x, ad.as_bytes(), i) {
        i = k + ad.len();
        // "<ad" ya da "<önek:ad", ardından etiketin sonu ya da bir nitelik
        let etiket = x[..k].iter().rposition(|b| matches!(b, b'<' | b'>' | b' ' | b'"')).filter(|e| x[*e] == b'<');
        let onek = etiket.map(|e| &x[e + 1..k]);
        if !onek.is_some_and(|o| o.is_empty() || o.ends_with(b":") && !o.starts_with(b"/")) || !x.get(i).is_some_and(|b| *b == b'>' || bosluk(*b)) {
            continue;
        }
        let Some(ic) = bul(&x, b">", i).map(|e| e + 1).filter(|ic| x[*ic - 2] != b'/') else { continue };
        let Some(son) = bul(&x, b"<", ic) else { break };
        if let Some(d) = f(&String::from_utf8_lossy(&x[ic..son])).filter(|d| son > ic && d.as_bytes() != &x[ic..son]) {
            y.extend_from_slice(&x[ilk..ic]);
            y.extend_from_slice(d.as_bytes());
            ilk = son;
            *degisti = true;
        }
        i = son;
    }
    if ilk == 0 {
        return x;
    }
    y.extend_from_slice(&x[ilk..]);
    y
}

/// LibreOffice ayarı: `<config:config-item config:name="ad" …>değer</config:config-item>`
fn ayar_sil(x: Vec<u8>, ad: &str, degisti: &mut bool) -> Vec<u8> {
    let Some(k) = bul(&x, format!("config:name=\"{ad}\"").as_bytes(), 0) else { return x };
    let Some((ic, son)) = bul(&x, b">", k).and_then(|e| Some((e + 1, bul(&x, b"</config:config-item>", e)?))) else { return x };
    if son <= ic || x[ic - 2] == b'/' {
        return x;
    }
    *degisti = true;
    [&x[..ic], &x[son..]].concat()
}
