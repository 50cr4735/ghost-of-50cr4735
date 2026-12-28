use super::*;

fn dene(v: &[u8], uzanti: &str) -> Option<(Vec<u8>, Silinen)> {
    let mut s = Silinen::default();
    let (y, _) = ayikla(&Oku::bellek(v), uzanti, &mut s)?;
    let c = y.topla(v);
    // Aynı dosya bir daha temizlenince değişmemeli.
    let y2 = ayikla(&Oku::bellek(&c), uzanti, &mut Silinen::default()).expect("temizlenen dosya geçerli kalmalı").0;
    assert!(y2.topla(&c) == c, "ikinci temizlik dosyayı değiştirdi");
    Some((c, s))
}

fn var(v: &[u8], a: &str) -> bool {
    bul(v, a.as_bytes(), 0).is_some()
}

/// Yön 6, üretici, tarih ve konum taşıyan EXIF
fn exif_ornek() -> Vec<u8> {
    let giris = |t: u16, tur: u16, n: u32, d: u32| [&t.to_le_bytes()[..], &tur.to_le_bytes(), &n.to_le_bytes(), &d.to_le_bytes()].concat();
    let mut v = b"II*\0\x08\0\0\0\x04\0".to_vec();
    v.extend(giris(0x010f, 2, 7, 62)); // üretici: 8 + 2 + 4×12 + 4 = 62
    v.extend(giris(0x0112, 3, 1, 6));
    v.extend(giris(0x0132, 2, 20, 69));
    v.extend(giris(0x8825, 4, 1, 89));
    v.extend([0; 4]);
    v.extend(b"Honor1\x002026:12:27 19:30:45\0");
    assert_eq!(v.len(), 89);
    v.extend(b"\x01\0");
    v.extend(giris(2, 5, 3, 0));
    v.extend([0; 4]);
    v
}

fn profil_ornek() -> Vec<u8> {
    let mut p = vec![0u8; 128];
    p[36..40].copy_from_slice(b"acsp");
    p[48..52].copy_from_slice(b"DELL");
    p.extend(2u32.to_be_bytes());
    let desc = [&b"desc\0\0\0\0"[..], &12u32.to_be_bytes(), b"Dell U2720Q\0", &[0; 78]].concat();
    let trc = b"curv\0\0\0\0\0\0\0\x01\x02\x33\0\0".to_vec();
    p.extend([&b"desc"[..], &156u32.to_be_bytes(), &(desc.len() as u32).to_be_bytes()].concat());
    p.extend([&b"rTRC"[..], &(156 + desc.len() as u32).to_be_bytes(), &16u32.to_be_bytes()].concat());
    p.extend(desc);
    p.extend(trc);
    p
}

fn bolum(isaret: u8, v: &[u8]) -> Vec<u8> {
    [&[0xff, isaret][..], &(v.len() as u16 + 2).to_be_bytes(), v].concat()
}

#[test]
fn jpeg() {
    let govde = [&bolum(0xc0, &[8, 0, 1, 0, 1, 1, 1, 0x11, 0])[..], &bolum(0xda, &[1, 1, 0, 0, 63, 0]), b"\x12\xff\0\x34\xff\xd3\x56", &bolum(0xc4, &[0; 20]), &bolum(0xda, &[1, 1, 0, 1, 5, 0]), b"\x78\x9a\xff\xd9"].concat();
    let icc = profil_ornek();
    let (p1, p2) = icc.split_at(100);
    let v = [
        &b"\xff\xd8"[..],
        &bolum(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"),
        &bolum(0xe1, &[b"Exif\0\0", &exif_ornek()[..]].concat()),
        &bolum(0xe1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta CreatorTool='Snapseed'/>"),
        &bolum(0xe2, &[&b"ICC_PROFILE\0\x01\x02"[..], p1].concat()),
        &bolum(0xe2, &[&b"ICC_PROFILE\0\x02\x02"[..], p2].concat()),
        &bolum(0xe2, b"MPF\0II*\0"),
        &bolum(0xed, b"Photoshop 3.0\08BIM Ankara"),
        &bolum(0xfe, b"yorum"),
        &govde,
        b"MotionPhoto_Data ftypmp42",
    ]
    .concat();
    let (c, s) = dene(&v, "jpg").unwrap();
    for a in ["Honor", "2026", "Snapseed", "Photoshop", "yorum", "MPF", "MotionPhoto", "Dell", "DELL"] {
        assert!(!var(&c, a), "{a} kaldı");
    }
    assert!(c.ends_with(&govde) && var(&c, "JFIF") && var(&c, "rTRC"), "görüntü ve renk profili aynen kalmalı");
    let exif = bul(&c, b"Exif\0\0", 0).unwrap() + 6;
    assert_eq!(super::resim::exif(&c[exif..], &mut Silinen::default()), 6, "yön kalmalı");
    assert!(s.konum && s.cihaz && s.tarih && s.diger, "{s:?}");
    assert!(dene(&v[..200], "jpg").is_none(), "yarım dosya temizlenmiş sayılmaz");
}

#[test]
fn png_webp_gif_bmp() {
    let p = |t: &[u8; 4], v: &[u8]| [&(v.len() as u32).to_be_bytes()[..], t, v, &[1, 2, 3, 4]].concat();
    let idat = p(b"IDAT", b"goruntu");
    let v = [&b"\x89PNG\r\n\x1a\n"[..], &p(b"IHDR", &[0; 13]), &p(b"tEXt", b"Author\0Ali"), &p(b"eXIf", &exif_ornek()), &p(b"tIME", &[7, 234, 12, 27, 0, 0, 0]), &idat, &p(b"IEND", b""), b"kirpilan eski hali"].concat();
    let (c, s) = dene(&v, "png").unwrap();
    assert!(!var(&c, "Ali") && !var(&c, "Honor") && !var(&c, "kirpilan") && !var(&c, "tIME") && bul(&c, &idat, 0).is_some() && var(&c, "eXIf"));
    assert!(s.konum && s.tarih && s.kisi && s.diger, "{s:?}");

    let w = |t: &[u8; 4], v: &[u8]| [&t[..], &(v.len() as u32).to_le_bytes(), v, &[0][..v.len() % 2]].concat();
    let ic = [&w(b"VP8X", &[0x0c, 0, 0, 0, 1, 0, 0, 1, 0, 0])[..], &w(b"VP8 ", b"goruntu"), &w(b"EXIF", &exif_ornek()), &w(b"XMP ", b"<xmp Make='X'/>")].concat();
    let v = [&b"RIFF"[..], &(4 + ic.len() as u32).to_le_bytes(), b"WEBP", &ic].concat();
    let (c, _) = dene(&v, "webp").unwrap();
    assert!(!var(&c, "Honor") && !var(&c, "xmp") && var(&c, "goruntu") && c[20] == 8 && c.len() as u32 == u32::from_le_bytes(c[4..8].try_into().unwrap()) + 8);

    let bas = b"GIF89a\x01\0\x01\0\0\0\0";
    let v = [&bas[..], b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0", b"\x21\xfe\x05Ankar\0", b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0;", b"ek"].concat();
    let (c, _) = dene(&v, "gif").unwrap();
    assert!(!var(&c, "Ankar") && var(&c, "NETSCAPE2.0") && c.ends_with(b"\x44\x01\0;"));

    let mut b = vec![0u8; 14 + 124];
    b[..2].copy_from_slice(b"BM");
    b[14] = 124;
    b[14 + 56..14 + 60].copy_from_slice(b"KNIL");
    b[14 + 116] = 11;
    b.extend(*b"pikselC:\\ali\\renk");
    b[14 + 112] = 130; // profilin yeri (başlıktan sonra)
    let (c, _) = dene(&b, "bmp").unwrap();
    assert!(!var(&c, "ali") && var(&c, "piksel") && c.len() == b.len());
}

fn kutu(t: &[u8; 4], v: &[u8]) -> Vec<u8> {
    [&(v.len() as u32 + 8).to_be_bytes()[..], t, v].concat()
}

fn iz(tur: &[u8; 4], ad: &[u8], yer: u32, boylar: &[u32]) -> Vec<u8> {
    let b = |l: &[u32]| l.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
    let ornek = [&[0; 4][..], b"avc1", &[0; 12], b"appl", &[0; 26], b"\x0bGoPro AVC e", &[0; 24]].concat();
    let stbl = kutu(b"stbl", &[
        kutu(b"stsd", &[b(&[0, 1]), (ornek.len() as u32 + 4).to_be_bytes().to_vec(), ornek[4..].to_vec(), vec![0; 4]].concat()),
        kutu(b"stsz", &[b(&[0, 0, boylar.len() as u32]), b(boylar)].concat()),
        kutu(b"stsc", &b(&[0, 1, 1, boylar.len() as u32, 1])),
        kutu(b"stco", &b(&[0, 1, yer])),
    ].concat());
    kutu(b"trak", &[
        kutu(b"tkhd", &b(&[7, 0xdead_beef, 0xdead_beef, 1, 0])),
        kutu(b"udta", b"\0\0\0\x0c\xa9xyz+41+"),
        kutu(b"mdia", &[kutu(b"mdhd", &b(&[0, 0xdead_beef, 0xdead_beef, 600, 1, 0])), kutu(b"hdlr", &[&[0; 8][..], tur, &[0; 12], ad].concat()), kutu(b"minf", &stbl)].concat()),
    ].concat())
}

#[test]
fn mp4_heic() {
    let ftyp = kutu(b"ftyp", b"qt  \0\0\0\0qt  ");
    let veri = b"GORUNTU-konum41.015-SES";
    // İzler mdat'ı gösterir: mdat hemen ftyp'ten sonra
    let yer = ftyp.len() as u32 + 8;
    let v = [
        ftyp.clone(),
        kutu(b"mdat", veri),
        kutu(b"moov", &[
            kutu(b"mvhd", &[&[0; 4][..], &[0xde; 8], &[0; 88]].concat()),
            iz(b"vide", b"\x10Core Media Video", yer, &[7]),
            iz(b"meta", b"GoPro MET", yer + 8, &[5, 6]),
            kutu(b"udta", b"\0\0\0\x10\xa9mod\0\x04\0\0iPho"),
            kutu(b"meta", b"com.apple.quicktime.make"),
        ].concat()),
        kutu(b"uuid", b"xmp Snapseed"),
        kutu(b"free", b"eski bilgi"),
    ].concat();
    let (c, s) = dene(&v, "mov").unwrap();
    assert_eq!(c.len(), v.len(), "dizindeki adresler geçerli kalmalı");
    assert!(var(&c, "GORUNTU") && var(&c, "SES"));
    for a in ["konum", "41.0", "GoPro", "Core Media", "iPho", "quicktime.make", "Snapseed", "eski", "+41"] {
        assert!(!var(&c, a), "{a} kaldı");
    }
    assert!(bul(&c, &[0xde; 4], 0).is_none() && bul(&c, &0xdead_beefu32.to_be_bytes(), 0).is_none());
    assert!(s.konum && s.tarih && s.cihaz, "{s:?}");

    // HEIC: EXIF ve XMP öğeleri, biri mdat'ta biri idat'ta
    let exif = [&[0, 0, 0, 6][..], b"Exif\0\0", &exif_ornek()].concat();
    let ftyp = kutu(b"ftyp", b"heic\0\0\0\0mif1");
    let infe = |no: u8, t: &[u8; 4]| kutu(b"infe", &[&[2, 0, 0, 0, 0, no, 0, 0][..], t, b"\0"].concat());
    let meta = |yer: u32| {
        let oge = |no: u8, yontem: u8, yer: u32, n: usize| [&[0, no, 0, yontem, 0, 0, 0, 1][..], &yer.to_be_bytes(), &(n as u32).to_be_bytes()].concat();
        kutu(b"meta", &[
            &[0; 4][..],
            &kutu(b"hdlr", b"\0\0\0\0\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0"),
            &kutu(b"iinf", &[&[0, 0, 0, 0, 0, 3][..], &infe(1, b"hvc1"), &infe(2, b"Exif"), &infe(3, b"mime")].concat()),
            &kutu(b"iloc", &[&[1, 0, 0, 0, 0x44, 0, 0, 3][..], &oge(1, 0, yer, 7), &oge(2, 0, yer + 7, exif.len()), &oge(3, 1, 2, 9)].concat()),
            &kutu(b"idat", b"--<xmp Me/>--"),
            &kutu(b"iprp", &kutu(b"ipco", &[kutu(b"ispe", &[0; 12]), kutu(b"colr", &[&b"prof"[..], &profil_ornek()].concat())].concat())),
        ].concat())
    };
    let bas = (ftyp.len() + meta(0).len() + 8) as u32;
    let v = [ftyp, meta(bas), kutu(b"mdat", &[&b"GORUNTU"[..], &exif, b"KALAN"].concat())].concat();
    let (c, s) = dene(&v, "heic").unwrap();
    assert!(c.len() == v.len() && var(&c, "GORUNTU") && var(&c, "KALAN") && var(&c, "--") && !var(&c, "Honor") && !var(&c, "2026") && !var(&c, "xmp"));
    assert!(var(&c, "acsp") && var(&c, "curv") && !var(&c, "DELL") && !var(&c, "Dell"));
    assert!(s.konum && s.cihaz, "{s:?}");
}

#[test]
fn mkv_riff() {
    let e = |k: &[u8], v: &[u8]| [k, &(v.len() as u32 | 0x1000_0000).to_be_bytes(), v].concat();
    let bilgi = e(b"\x15\x49\xa9\x66", &[e(b"\x2a\xd7\xb1", &[15, 66, 64]), e(b"\x4d\x80", b"Lavf60"), e(b"\x57\x41", b"HandBrake"), e(b"\x44\x61", &[1; 8]), e(b"\x7b\xa9", b"Ev videosu"), e(b"\x73\xa4", &[9; 16])].concat());
    let ek = e(b"\x19\x41\xa4\x69", &[e(b"\x61\xa7", b"kapak.jpg image/jpeg"), e(b"\x61\xa7", b"Arial.ttf font/ttf")].concat());
    let etiket = e(b"\x12\x54\xc3\x67", &[b'A'; 300]);
    let izler = e(b"\x16\x54\xae\x6b", &e(b"\xae", &[e(b"\xd7", &[1]), e(b"\x53\x6e", b"Ali'nin izi"), e(b"\x86", b"V_VP9")].concat()));
    let kume = [&b"\x1f\x43\xb6\x75\x01\xff\xff\xff\xff\xff\xff\xff"[..], &e(b"\xe7", &[1]), &e(b"\xa3", b"GORUNTU")].concat();
    let v = [&e(b"\x1a\x45\xdf\xa3", b"\x42\x82\x84webm")[..], b"\x18\x53\x80\x67\x01\xff\xff\xff\xff\xff\xff\xff", &bilgi, &izler, &ek, &kume, &etiket].concat();
    let (c, s) = dene(&v, "webm").unwrap();
    assert!(c.len() == v.len() && var(&c, "GORUNTU") && var(&c, "Arial.ttf") && var(&c, "V_VP9"));
    for a in ["Lavf", "HandBrake", "Ev videosu", "kapak", "AAAA", "Ali"] {
        assert!(!var(&c, a), "{a} kaldı");
    }
    assert!(s.cihaz && s.tarih && s.diger, "{s:?}");

    let w = |t: &[u8; 4], v: &[u8]| [&t[..], &(v.len() as u32).to_le_bytes(), v].concat();
    let ic = [w(b"fmt ", &[1; 16]), w(b"LIST", b"INFOIARTAli "), w(b"data", b"SES!"), w(b"id3 ", b"ID3 Ali.")].concat();
    let v = [&b"RIFF"[..], &(4 + ic.len() as u32).to_le_bytes(), b"WAVE", &ic, b"ek"].concat();
    let (c, _) = dene(&v, "wav").unwrap();
    assert!(!var(&c, "Ali") && !var(&c, "ek") && var(&c, "SES!") && var(&c, "JUNK") && c.len() == v.len() - 2);
}

#[test]
fn mp3_flac_ogg() {
    let kare = b"\xff\xfb\x90\x00 SES VERISI";
    let v = [&b"ID3\x04\0\0\0\0\0\x0aTPE1 Sezen\0\0"[..], kare, b"TAG", &[b'x'; 125]].concat();
    let (c, _) = dene(&v, "mp3").unwrap();
    assert_eq!(c, kare);

    let b = |t: u8, v: &[u8]| [&((t as u32) << 24 | v.len() as u32).to_be_bytes()[..], v].concat();
    let v = [&b"fLaC"[..], &b(0, &[5; 34]), &b(4, b"ARTIST=Sezen"), &b(3, &[7; 18]), &b(0x86, b"kapak"), b"\xff\xf8SES"].concat();
    let (c, s) = dene(&v, "flac").unwrap();
    assert_eq!(c, [&b"fLaC"[..], &b(0, &[5; 34]), &b(0x83, &[7; 18]), b"\xff\xf8SES"].concat());
    assert!(s.kisi);

    // Açıklama paketi iki sayfaya yayılıyor, ikinci sayfada kurulum paketi de var.
    let sayfa = |tur: u8, no: u32, parca: &[u8], v: &[u8]| {
        let mut p = [&b"OggS\0"[..], &[tur], &[0; 8], &[9, 0, 0, 0], &no.to_le_bytes(), &[0; 4], &[parca.len() as u8], parca, v].concat();
        let c = super::ses::ogg_crc(&p);
        p[22..26].copy_from_slice(&c.to_le_bytes());
        p
    };
    let ad = [b'k'; 300];
    let aciklama = [&b"\x03vorbis"[..], &4u32.to_le_bytes(), b"Lavf", &1u32.to_le_bytes(), &300u32.to_le_bytes(), &ad, b"\x01"].concat();
    let v = [sayfa(2, 0, &[30], &[&b"\x01vorbis"[..], &[0; 23]].concat()), sayfa(0, 1, &[255], &aciklama[..255]), sayfa(1, 2, &[(aciklama.len() - 255) as u8, 6], &[&aciklama[255..], b"\x05kurul"].concat()), sayfa(4, 3, &[3], b"SES")].concat();
    let (c, _) = dene(&v, "ogg").unwrap();
    assert!(c.len() == v.len() && var(&c, "kurul") && var(&c, "SES") && !var(&c, "kkk") && !var(&c, "Lavf"));
    let mut i = 0;
    while i < c.len() {
        let boy = 27 + c[i + 26] as usize + c[i + 27..i + 27 + c[i + 26] as usize].iter().map(|x| *x as usize).sum::<usize>();
        let mut p = c[i..i + boy].to_vec();
        let crc = u32::from_le_bytes(p[22..26].try_into().unwrap());
        p[22..26].fill(0);
        assert_eq!(super::ses::ogg_crc(&p), crc, "sayfanın sağlaması tutmalı");
        i += boy;
    }
}

fn zlib(v: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(v).unwrap();
    z.finish().unwrap()
}

#[test]
fn pdf() {
    let nesneler = b"7 0 9 48 <</Title(Gizli (rapor\\))/Author(Ali Veli)/Lang 1>> <</Type/Catalog/Pages 1 0 R>>";
    let nesneler = [&nesneler[..9], &nesneler[9..]].concat();
    let sikisik = zlib(&[&nesneler[..], &[b' '; 400]].concat());
    let jpeg = [&b"\xff\xd8"[..], &bolum(0xe1, &[b"Exif\0\0", &exif_ornek()[..]].concat()), &bolum(0xda, &[0; 6]), b"GORUNTU\xff\xd9ek video"].concat();
    let xmp = b"<x:xmpmeta><dc:creator>Ali</dc:creator></x:xmpmeta>";
    let akis = |bas: &str, v: &[u8]| [format!("{bas}/Length {}>>\nstream\r\n", v.len()).as_bytes(), v, b"\nendstream\nendobj\n"].concat();
    let v = [
        &b"%PDF-1.7\n1 0 obj\n<</Type/Pages/Kids[]/Count 0>>\nendobj\n"[..],
        b"4 0 obj\n<</Author(Eski Yazar)/CreationDate(D:20261227)>>\nendobj\n",
        b"12 0 obj\n<</Type/Annot/Subtype/Highlight/Rect[0 0 9 9]/T(Veli \\(Notcu\\))/M(D:2026)/Contents(notum)>>\nendobj\n",
        b"13 0 obj\n<</Subtype/Widget/Rect[0 0 9 9]/FT/Tx/T(alan adi)>>\nendobj\n",
        &akis("5 0 obj\n<</Type/ObjStm/N 2/First 9/Filter/FlateDecode", &sikisik),
        &akis("6 0 obj\n<</Type /Metadata /Subtype /XML", xmp),
        &akis("8 0 obj\n<</Type/Metadata/Subtype/XML/Filter[/FlateDecode]", &zlib(xmp)),
        &akis("10 0 obj\n<</Subtype/Image/Filter/DCTDecode", &jpeg),
        b"trailer\n<</Size 9/Root 9 0 R/Info 4 0 R>>\nstartxref\n9\n%%EOF\n",
        &akis("11 0 obj\n<</Type/XRef/Info 7 0 R/W[1 2 1]", b"xxxx"),
        b"startxref\n99\n%%EOF",
    ]
    .concat();
    let (c, s) = dene(&v, "pdf").unwrap();
    assert_eq!(c.len(), v.len());
    for a in ["Eski Yazar", "2026", "Honor", "creator", "/Info", "Notcu", "ek video"] {
        assert!(!var(&c, a), "{a} kaldı");
    }
    assert!(var(&c, "Contents(notum)") && var(&c, "/T(alan adi)"));
    assert!(var(&c, "GORUNTU") && var(&c, "/Root 9 0 R") && s.kisi && s.tarih && s.konum, "{s:?}");
    use std::io::Read;
    let mut acik = String::new();
    let bas = bul(&c, b"stream\r\n", 0).unwrap() + 8;
    flate2::read::ZlibDecoder::new(&c[bas..]).read_to_string(&mut acik).unwrap();
    assert!(!acik.contains("Ali") && acik.contains("<<>>") && acik.contains("/Type/Catalog"), "{acik}");
    // İmzalı ve şifreli belge değiştirilmez
    assert!(dene(&[&v[..], b"/Encrypt"].concat(), "pdf").is_none());
}

/// Çizim ve sayfa düzeni programlarının PDF'e kendileri için yazdıkları, eklenmiş dosyalar, iki kat sıkıştırılmış fotoğraf
#[test]
fn pdf_program_kaydi() {
    let nesne = |govde: &[u8]| [&b"%PDF-1.7\n1 0 obj\n<</Type/Pages/Kids[2 0 R]/Count 1>>\nendobj\n2 0 obj\n"[..], govde, b"\nendobj\ntrailer\n<</Root 9 0 R>>\n%%EOF"].concat();
    let v = nesne(b"<</Type/Page/LastModified(D:20261228101112)/Rotate 0/PieceInfo<</InDesign<</DocumentID<FEFF41>/LastModified<FEFF0044>/NumberofPages 1/P<</0 13>>>>>>/CropBox[0 0 9 9]>>");
    let (c, s) = dene(&v, "pdf").unwrap();
    assert_eq!(c.len(), v.len());
    assert!(!var(&c, "2026") && !var(&c, "InDesign") && !var(&c, "FEFF") && var(&c, "/Rotate 0") && var(&c, "/CropBox[0 0 9 9]"));
    assert!(s.tarih && s.diger, "{s:?}");
    // Kaydı başka nesnelerde duran (içinde yazarın adı da olan) çizim dosyası ve belgeye eklenmiş dosya ayıklanamaz
    assert!(dene(&nesne(b"<</Type/Page/PieceInfo<</Illustrator 8 0 R>>>>"), "pdf").is_none());
    assert!(dene(&nesne(b"<</Type/Page/PieceInfo 8 0 R>>"), "pdf").is_none());
    assert!(dene(&nesne(b"<</Type/Filespec/F(a.docx)/EF<</F 8 0 R>>>>"), "pdf").is_none());
    // Bilgisayardaki dosyalara bağlantılar, resmin yerine geçen yazıdaki dosya adı
    let v = nesne(b"<</Kids[<</A<</S/URI/URI(file:///C:/Users/ali/a.pdf)>>>><</A<</URI(https://ornek.org/home/a)>>>><</F 4/S/Launch/UF(\xfe\xff\0C\0:\0\\\0A\0l\0i)>><</S/Figure/Alt(IMG_1.jpg)>><</Alt(Kedi)>>]>>");
    let (c, s) = dene(&v, "pdf").unwrap();
    assert!(!var(&c, "ali") && !var(&c, "\0A\0l\0i") && !var(&c, "IMG_1") && var(&c, "(https://ornek.org/home/a)") && var(&c, "/Alt(Kedi)") && var(&c, "/F 4") && s.diger);

    let resim: Vec<u8> = (0..3000u32).map(|i| (i * i >> 5) as u8 & 0x7f).collect();
    let jpeg = [&b"\xff\xd8"[..], &bolum(0xe1, &[b"Exif\0\0", &exif_ornek()[..]].concat()), &bolum(0xda, &[0; 6]), &resim, b"\xff\xd9"].concat();
    let z = zlib(&jpeg);
    let v = nesne(&[format!("<</Subtype/Image/Filter[/FlateDecode/DCTDecode]/Length {}>>\nstream\n", z.len()).as_bytes(), &z, b"\nendstream"].concat());
    let (c, s) = dene(&v, "pdf").unwrap();
    use std::io::Read;
    let mut acik = Vec::new();
    flate2::read::ZlibDecoder::new(&c[bul(&c, b"stream\n", 0).unwrap() + 7..]).read_to_end(&mut acik).unwrap();
    assert!(c.len() == v.len() && s.konum && s.cihaz && !var(&acik, "Honor") && acik.ends_with(&[&resim[..], b"\xff\xd9"].concat()), "{s:?}");

    // Renk profili: gömülü fotoğrafta ve ayrı akışta. Yalnızca adlar silinir; değişecek bir şey yoksa dosya aynı kalır.
    let icc = profil_ornek();
    let jpeg = [&b"\xff\xd8"[..], &bolum(0xe2, &[&b"ICC_PROFILE\0\x01\x01"[..], &icc].concat()), &bolum(0xda, &[0; 6]), &resim, b"\xff\xd9\n"].concat();
    let akis = |bas: &str, v: &[u8]| nesne(&[format!("<<{bas}/Length {}>>\nstream\n", v.len()).as_bytes(), v, b"\nendstream"].concat());
    for v in [akis("/Subtype/Image/Filter/DCTDecode", &jpeg), akis("/N 3/Alternate/DeviceRGB", &icc), akis("/N 3/Filter/FlateDecode", &zlib(&icc))] {
        let (c, _) = dene(&v, "pdf").unwrap();
        assert!(c.len() == v.len() && c != v && !var(&c, "DELL") && !var(&c, "Dell"));
        assert!(dene(&c, "pdf").unwrap().0 == c);
    }
}

/// Sıkıştırmasız arşiv
fn arsiv(l: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut v, mut dizin) = (Vec::new(), Vec::new());
    for (ad, d) in l {
        let mut c = flate2::Crc::new();
        c.update(d);
        let ortak = [&[20, 0, 0, 0, 0, 0, 0x99, 0x99, 0x9b, 0x5c][..], &c.sum().to_le_bytes(), &(d.len() as u32).to_le_bytes(), &(d.len() as u32).to_le_bytes(), &(ad.len() as u16).to_le_bytes(), &[4, 0]].concat();
        let bas = v.len() as u32;
        v.extend([&b"PK\x03\x04"[..], &ortak, ad.as_bytes(), b"UID1", d].concat());
        dizin.extend([&b"PK\x01\x02\x14\0"[..], &ortak, &[0; 10], &bas.to_le_bytes(), ad.as_bytes(), b"UID1"].concat());
    }
    let (n, bas) = ((l.len() as u16).to_le_bytes(), v.len() as u32);
    let boy = dizin.len() as u32;
    [&v[..], &dizin, b"PK\x05\x06\0\0\0\0", &n, &n, &boy.to_le_bytes(), &bas.to_le_bytes(), &[0, 0]].concat()
}

fn arsiv_ac(v: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let l16 = |i: usize| u16::from_le_bytes([v[i], v[i + 1]]) as usize;
    let l32 = |i: usize| u32::from_le_bytes(v[i..i + 4].try_into().unwrap());
    let e = v.len() - 22;
    let mut i = l32(e + 16) as usize;
    (0..l16(e + 10))
        .map(|_| {
            let (n, yerel) = (l16(i + 28), l32(i + 42) as usize);
            let ad = String::from_utf8(v[i + 46..i + 46 + n].to_vec()).unwrap();
            let bas = yerel + 30 + l16(yerel + 26) + l16(yerel + 28);
            assert_eq!((v[yerel + 4..yerel + 30].to_vec(), &v[yerel + 30..yerel + 30 + n]), (v[i + 6..i + 32].to_vec(), ad.as_bytes()));
            let ham = &v[bas..bas + l32(i + 20) as usize];
            let mut d = Vec::new();
            if l16(i + 10) == 8 {
                flate2::read::DeflateDecoder::new(ham).read_to_end(&mut d).unwrap();
            } else {
                d = ham.to_vec();
            }
            let mut c = flate2::Crc::new();
            c.update(&d);
            assert_eq!((c.sum(), d.len() as u32), (l32(i + 16), l32(i + 24)), "{ad}");
            i += 46 + n + l16(i + 30) + l16(i + 32);
            (ad, d)
        })
        .collect()
}

#[test]
fn ofis() {
    let png = [&b"\x89PNG\r\n\x1a\n"[..], b"\0\0\0\x0aIHDR0123456789crc!", b"\0\0\0\x0atEXtAuthor\0Alicrc!", b"\0\0\0\0IENDcrc!"].concat();
    let v = arsiv(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("docProps/core.xml", b"<cp:coreProperties><dc:creator>Ali Veli</dc:creator><dcterms:created>2026-12-27</dcterms:created></cp:coreProperties>"),
        ("docProps/app.xml", b"<Properties><Application>Microsoft Office Word</Application><Company>ACME</Company></Properties>"),
        ("word/document.xml", b"<w:document><w:ins w:id=\"1\" w:author=\"Ali Veli\" w:date=\"2026-12-27T10:00:00Z\"><w:t>Merhaba Ali</w:t></w:ins></w:document>"),
        ("word/_rels/settings.xml.rels", b"<Relationship Id=\"r1\" Target=\"file:///C:\\Users\\ali\\Normal.dotm\" TargetMode=\"External\"/>"),
        ("word/media/image1.png", &png),
        ("word/styles.xml", b"<w:styles/>"),
    ]);
    let (c, s) = dene(&v, "docx").unwrap();
    let g = arsiv_ac(&c);
    let al = |ad: &str| String::from_utf8_lossy(&g.iter().find(|x| x.0 == ad).unwrap().1).to_string();
    assert_eq!(g.len(), 7);
    assert!(!al("docProps/core.xml").contains("Ali") && !al("docProps/app.xml").contains("ACME") && !al("word/media/image1.png").contains("Ali"));
    assert_eq!(al("word/document.xml"), "<w:document><w:ins w:id=\"1\" w:author=\"Author\" w:date=\"2000-01-01T00:00:00Z\"><w:t>Merhaba Ali</w:t></w:ins></w:document>");
    assert!(al("word/_rels/settings.xml.rels").contains("Target=\"Normal.dotm\"") && !var(&c, "UID1"));
    assert!(s.kisi && s.tarih && s.cihaz, "{s:?}");

    let v = arsiv(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("meta.xml", b"<office:meta><meta:initial-creator>Ali</meta:initial-creator></office:meta>"),
        ("content.xml", b"<office:annotation><dc:creator>Ali Veli</dc:creator><dc:date>2026-12-27T10:11:12</dc:date><text:p>Not</text:p></office:annotation>"),
        ("settings.xml", b"<config:config-item config:name=\"PrinterName\" config:type=\"string\">HP Ofis</config:config-item>"),
    ]);
    let g = arsiv_ac(&dene(&v, "odt").unwrap().0);
    assert_eq!(String::from_utf8_lossy(&g[2].1), "<office:annotation><dc:creator>Author</dc:creator><dc:date>2000-01-01T00:00:00</dc:date><text:p>Not</text:p></office:annotation>");
    assert!(g.iter().all(|x| !var(&x.1, "Ali") && !var(&x.1, "HP Ofis")));
    // LibreOffice belgesinin içindeki tablonun kendi bilgileri; bilgisayardaki resme bağlantı; saklanan eski sürüm
    let odt: Vec<(&str, &[u8])> = vec![
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("Object 1/meta.xml", b"<office:meta><dc:creator>Ali</dc:creator></office:meta>"),
        ("Object 1/content.xml", b"<office:chart/>"),
        ("content.xml", b"<draw:image xlink:href=\"../../home/ali/tatil.jpg\"/><draw:image xlink:href=\"Pictures/1.png\"/><text:a xlink:href=\"../plan.odt\"/><draw:frame draw:name=\"IMG_2026.jpg\"/><draw:page draw:name=\"plan.pdf\"/>"),
    ];
    let (c, s) = dene(&arsiv(&odt), "odt").unwrap();
    let g = arsiv_ac(&c);
    assert!(!var(&g[1].1, "Ali") && g[2].1 == odt[2].1 && s.diger, "{s:?}");
    assert_eq!(String::from_utf8_lossy(&g[3].1), "<draw:image xlink:href=\"../tatil.jpg\"/><draw:image xlink:href=\"Pictures/1.png\"/><text:a xlink:href=\"../plan.odt\"/><draw:frame draw:name=\"Image\"/><draw:page draw:name=\"plan.pdf\"/>");
    for ek in [
        ("VersionList.xml", &b"<VL:version-list/>"[..]),
        ("META-INF/manifest.xml", b"<manifest:encryption-data/>"),
        ("Object 2/content.xml", b"<table:table-cell table:formula=\"of:=['file:///home/ali/a.ods'#$S.A1]\"/>"),
    ] {
        assert!(dene(&arsiv(&[&odt[..], &[ek]].concat()), "odt").is_none(), "{}", ek.0);
    }
    // Bozuk arşiv: son girdinin yeri dosyanın dışını gösteriyor
    let mut b = arsiv(&[("[Content_Types].xml", b"<Types/>"), ("word/styles.xml", b"<w:styles/>")]);
    assert!(dene(&b, "docx").is_some());
    let i = b.windows(15).position(|w| w == b"word/styles.xml").unwrap() - 2;
    b[i..i + 2].fill(0xff);
    assert!(dene(&b, "docx").is_none());
    // Düz arşivin içindekiler bilinmez
    assert!(dene(&arsiv(&[("tatil.jpg", b"x")]), "zip").is_none());
}

/// Belgenin içine konanlar ve Office'in kendiliğinden yazdıkları: gömülü tablo ve video, ortak düzenleyenler, dosya yolları…
#[test]
fn ofis_icindekiler() {
    let tur: (&str, &[u8]) = ("[Content_Types].xml", b"<Types/>");
    let ac = |v: &[(&str, &[u8])], u: &str| dene(&arsiv(&[&[tur], v].concat()), u).map(|(c, s)| (arsiv_ac(&c), s));
    let al = |g: &[(String, Vec<u8>)], ad: &str| String::from_utf8_lossy(&g.iter().find(|x| x.0 == ad).unwrap().1).to_string();

    let png = [&b"\x89PNG\r\n\x1a\n"[..], b"\0\0\0\x0aIHDR0123456789crc!", b"\0\0\0\x0atEXtAuthor\0Alicrc!", b"\0\0\0\0IENDcrc!"].concat();
    let tablo = arsiv(&[tur, ("docProps/core.xml", b"<cp:coreProperties><dc:creator>Ali Veli</dc:creator></cp:coreProperties>"), ("xl/workbook.xml", b"<workbook><x15ac:absPath url=\"/Users/ali/\"/></workbook>")]);
    let video = [&b"\0\0\0\x10ftypisom\0\0\0\0"[..], &kutu(b"moov", &[kutu(b"mvhd", &[0; 100]), kutu(b"udta", &kutu(b"\xa9xyz", b"+41.0+29.0/"))].concat())].concat();
    let mut devmode = vec![7u8; 260];
    devmode[..10].copy_from_slice(b"A\0l\0i\0 \0H\0");
    devmode[68..72].copy_from_slice(&[220, 0, 40, 0]);
    let (g, s) = ac(
        &[
            ("word/embeddings/Microsoft_Excel_Worksheet.xlsx", &tablo),
            ("word/embeddings/oleObject1.bin", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1Equation"),
            ("word/media/media1.mp4", &video),
            ("word/_rels/document.xml.rels", b"<Relationship Target=\"file:///C:\\Users\\Ali%20Veli\\plan.docx\" TargetMode=\"External\"/><Relationship Target=\"https://ornek.org/a/b\"/>"),
            ("word/document.xml", b"<pic:cNvPr id=\"0\" name=\"IMG_20261228_101112.jpg\" descr=\"C:\\Users\\Ali\\a.jpg\"/><wp:docPr name='Picture 2' descr = \"Kedi > kopek\"/><v:fill src=\"file:///D:/Ali/a.png\"/><w:t>&lt;img alt=\"a.jpg\" userName=\"Can\"&gt; w:dataBinding coreProperties</w:t>"),
            ("word/media/image9.tmp", &png),
            ("word/header1.xml", b"<w:sdtPr><w:dataBinding w:xpath=\"/ns1:coreProperties[1]/ns0:title[1]\"/><w:text/></w:sdtPr><w:t>Rapor</w:t><w:dataBinding w:xpath=\"/ns0:Kitap[1]\"/>"),
            ("word/footer1.xml", b"<w:instrText xml:space=\"preserve\"> INCLUDEPICTURE \"/Users/ali/T/image1.png\" \\* MERGEFORMAT </w:instrText><w:instrText>INCLUDETEXT D:\\\\Ali\\\\b.docx \\c</w:instrText>"),
            ("word/charts/chart1.xml", b"<c:f>'C:\\Users\\Ali\\[a.xlsx]Sayfa1'!$A$1</c:f><c:f>Sayfa1!$A$1</c:f>"),
            ("word/embeddings/Microsoft_Visio_Drawing.vsdx", &arsiv(&[tur, ("visio/document.xml", b"<v/>"), ("docProps/core0.xml", b"<cp:coreProperties>Ali</cp:coreProperties>")])),
            ("customXml/item1.xml", b"<?xml version=\"1.0\"?><p:properties xmlns:p=\"http://schemas.microsoft.com/office/2006/metadata/properties\"><documentManagement><LastSharedByUser>ali@ornek.org</LastSharedByUser></documentManagement></p:properties>"),
            ("customXml/item2.xml", b"<b:Sources xmlns:b=\"x\"><b:Author>Orhan</b:Author><resim name=\"a.jpg\" userName=\"Can\"/></b:Sources>"),
            ("docMetadata/LabelInfo.xml", b"<clbl:labelList><clbl:label siteId=\"{1}\"/></clbl:labelList>"),
        ],
        "docx",
    )
    .unwrap();
    let ic = arsiv_ac(&g[1].1);
    assert!(!al(&ic, "docProps/core.xml").contains("Ali") && al(&ic, "xl/workbook.xml") == "<workbook><x15ac:absPath url=\"\"/></workbook>");
    assert!(g[2].1.ends_with(b"Equation") && g[3].1.len() == video.len() && !var(&g[3].1, "+41") && s.konum && s.kisi && s.diger, "{s:?}");
    assert_eq!(al(&g, "word/_rels/document.xml.rels"), "<Relationship Target=\"plan.docx\" TargetMode=\"External\"/><Relationship Target=\"https://ornek.org/a/b\"/>");
    // Belgede görünen yazı değişmez
    assert_eq!(al(&g, "word/document.xml"), "<pic:cNvPr id=\"0\" name=\"Picture\" descr=\"\"/><wp:docPr name='Picture 2' descr = \"Kedi > kopek\"/><v:fill src=\"a.png\"/><w:t>&lt;img alt=\"a.jpg\" userName=\"Can\"&gt; w:dataBinding coreProperties</w:t>");
    assert!(g.iter().any(|x| x.0.ends_with(".tmp") && x.1.len() > 40 && !var(&x.1, "Ali")));
    assert_eq!(al(&g, "word/header1.xml"), "<w:sdtPr><w:text/></w:sdtPr><w:t>Rapor</w:t><w:dataBinding w:xpath=\"/ns0:Kitap[1]\"/>");
    assert_eq!(al(&g, "word/footer1.xml"), "<w:instrText xml:space=\"preserve\"> INCLUDEPICTURE \"image1.png\" \\* MERGEFORMAT </w:instrText><w:instrText>INCLUDETEXT b.docx \\c</w:instrText>");
    assert_eq!(al(&g, "word/charts/chart1.xml"), "<c:f>'[a.xlsx]Sayfa1'!$A$1</c:f><c:f>Sayfa1!$A$1</c:f>");
    assert_eq!(al(&g, "customXml/item1.xml"), "<?xml version=\"1.0\"?><p:properties xmlns:p=\"http://schemas.microsoft.com/office/2006/metadata/properties\"></p:properties>");
    assert!(al(&g, "customXml/item2.xml").ends_with("<b:Author>Orhan</b:Author><resim name=\"a.jpg\" userName=\"Can\"/></b:Sources>") && !g.iter().any(|x| x.0.ends_with("vsdx") && var(&x.1, "Ali")));
    assert!(!al(&g, "docMetadata/LabelInfo.xml").contains("siteId"));

    let (g, s) = ac(
        &[
            ("ppt/changesInfos/changesInfo1.xml", b"<pc:chgData name=\"Ali Veli\" userId=\"S::ali@ornek.org::1\" providerId=\"AD\" clId=\"1\"/><pc:sldChg><pc:chgData name=\"Can\" dt=\"2026-12-28T10:11:12.123\" v=\"1\"/></pc:sldChg>"),
            ("ppt/slides/slide1.xml", b"<p:cNvPr id=\"2\" name=\"Title 1\"/><p:cNvPr id=\"3\" name=\"Picture 2\" descr=\"IMG_1.JPG\"/>"),
            ("ppt/printerSettings/printerSettings1.bin", &devmode),
        ],
        "pptx",
    )
    .unwrap();
    assert_eq!(al(&g, "ppt/changesInfos/changesInfo1.xml"), "<pc:chgData name=\"Author\" userId=\"\" providerId=\"None\" clId=\"1\"/><pc:sldChg><pc:chgData name=\"Author\" dt=\"2000-01-01T00:00:00.000\" v=\"1\"/></pc:sldChg>");
    assert_eq!(al(&g, "ppt/slides/slide1.xml"), "<p:cNvPr id=\"2\" name=\"Title 1\"/><p:cNvPr id=\"3\" name=\"Picture 2\" descr=\"\"/>");
    let y = &g[3].1;
    assert!(y.len() == 260 && y[..64].iter().chain(&y[220..]).all(|b| *b == 0) && y[64..68] == devmode[64..68] && y[72..220] == devmode[72..220] && s.kisi && s.tarih, "{s:?}");

    let (g, _) = ac(
        &[
            ("xl/workbook.xml", b"<fileSharing userName=\"Ali Veli\"/><sheet name=\"liste.xlsx\" sheetId=\"1\"/>"),
            ("xl/pivotCache/pivotCacheDefinition1.xml", b"<pivotCacheDefinition refreshedBy=\"Ali Veli\" refreshedDate=\"46384.4\" recordCount=\"3\"/><cacheField name=\"a.pdf\"/>"),
            ("xl/connections.xml", b"<connection name=\"veri\"><textPr sourceFile=\"C:\\Users\\Ali\\veri.csv\"/></connection>"),
            ("xl/comments1.xml", b"<comments><authors><author>Ali Veli</author><author/></authors><text>author</text></comments>"),
            ("package/services/metadata/core-properties/1.psmdcp", b"<coreProperties><dc:creator>Ali</dc:creator></coreProperties>"),
        ],
        "xlsx",
    )
    .unwrap();
    assert_eq!(al(&g, "xl/workbook.xml"), "<fileSharing userName=\"Author\"/><sheet name=\"liste.xlsx\" sheetId=\"1\"/>");
    assert_eq!(al(&g, "xl/pivotCache/pivotCacheDefinition1.xml"), "<pivotCacheDefinition refreshedBy=\"Author\" refreshedDate=\"36526\" recordCount=\"3\"/><cacheField name=\"a.pdf\"/>");
    assert_eq!(al(&g, "xl/connections.xml"), "<connection name=\"veri\"><textPr sourceFile=\"veri.csv\"/></connection>");
    assert_eq!(al(&g, "xl/comments1.xml"), "<comments><authors><author>Author</author><author/></authors><text>author</text></comments>");
    assert!(!var(&g[5].1, "Ali"));

    // Tanınmayan paket (3MF, NuGet…), ikili Excel, veri modeli
    for ad in ["3D/3dmodel.model", "xl/workbook.bin", "xl/model/item.data", "visio/comments.xml"] {
        assert!(ac(&[(ad, b"x"), ("docProps/core.xml", b"<coreProperties/>")], "xlsx").is_none(), "{ad}");
    }
    // Ayıklanamayanlar: kullanıcıya sorulur
    let genis = |a: &str| [&b"\xd0\xcf\x11\xe0"[..], &a.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat();
    let sorgu = [&b"\xff\xfe"[..], &genis("<DataMashup>")[4..]].concat();
    for (ad, v) in [
        ("word/embeddings/oleObject1.bin", &genis("\u{5}SummaryInformation")[..]),
        ("word/embeddings/Microsoft_Excel_97-2003_Worksheet.xls", &genis("\u{5}SummaryInformation")),
        ("word/embeddings/oleObject1.bin", &genis("\u{1}Ole10Native")),
        ("word/embeddings/oleObject1.bin", b"bilinmeyen"),
        ("word/media/image2.svg", b"<svg inkscape:export-filename=\"/home/ali/a.png\"/>"),
        ("word/media/image1.tiff", b"II*\0"),
        ("customXml/item1.xml", &sorgu),
        ("xl/connections.xml", b"<dbPr connection=\"Data Source=C:\\Users\\Ali\\a.accdb\"/>"),
        ("word/settings.xml", b"<w:mailMerge><w:connectString w:val=\"Provider=ACE;Data Source=C:\\Users\\Ali\\a.xlsx\"/></w:mailMerge>"),
        ("xl/externalLinks/externalLink1.xml", b"<xxl21:alternateUrls driveId=\"b!1\" itemId=\"2\"/>"),
        ("word/document.xml", &genis("<w:ins w:author=\"Ali\"/>")[4..]),
        ("word/document.xml", b"<w:ins w:author=\"Ali"),
        ("word/vbaProject.bin", b"\xd0\xcf\x11\xe0"),
        ("ppt/media/model3d1.glb", b"glTF"),
    ] {
        assert!(ac(&[(ad, v)], "docx").is_none(), "{ad}");
    }
    // İç içe belgeler sonsuza dek açılmaz
    let mut ic = arsiv(&[tur, ("word/document.xml", b"<w:document/>")]);
    for n in 0..5 {
        assert_eq!(dene(&ic, "docx").is_some(), n < 4, "{n}");
        ic = arsiv(&[tur, ("word/embeddings/a.docx", &ic)]);
    }
}

#[test]
fn dosya_okuma() {
    let yol = std::env::temp_dir().join(format!("gos-temiz-{}", std::process::id()));
    let asil: Vec<u8> = (0..200_000u32).map(|i| (i * 7 >> 3) as u8).collect();
    std::fs::write(&yol, &asil).unwrap();
    let mut y = Yapi::default();
    y.asil(10, 70_000);
    y.yeni(*b"yeni");
    y.0.push(Parca::Dolgu(b'-', 1000));
    y.asil(90_000, 110_000);
    let beklenen = y.topla(&asil);
    let d = Dosya::new(File::open(&yol).unwrap(), y);
    assert_eq!(d.boyut(), beklenen.len() as u64);
    for (i, n) in [(0, beklenen.len()), (69_990, 30), (70_000, 4), (70_003, 1002), (71_004, 1), (180_000, 1003), (0, 0)] {
        let mut b = vec![0; n];
        d.oku(&mut b, i as u64).unwrap();
        assert_eq!(b, beklenen[i..i + n], "{i} {n}");
    }
    assert!(d.oku(&mut [0; 2], d.boyut() - 1).is_err());
    let ozet: String = Sha256::digest(&beklenen).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(d.ozet().unwrap(), ozet);
    // Diskten okuma, bellektekiyle aynı sonucu vermeli (art arda küçük okumalar)
    let f = File::open(&yol).unwrap();
    let o = Oku::disk(&f).unwrap();
    for i in (0..199_000).step_by(997) {
        assert_eq!(o.al(i, 900).unwrap(), asil[i as usize..i as usize + 900]);
    }
    assert!(o.al(199_999, 2).is_none());
    let _ = std::fs::remove_file(&yol);
}

/// Gerçek dosyalar: `GOS_GIRIS` klasöründekileri temizleyip `GOS_CIKIS`'a yazar.
#[test]
#[ignore]
fn klasor() {
    let (g, c) = (std::env::var("GOS_GIRIS").unwrap(), std::env::var("GOS_CIKIS").unwrap());
    for e in std::fs::read_dir(g).unwrap() {
        let yol = e.unwrap().path();
        let ad = yol.file_name().unwrap().to_string_lossy().to_string();
        let bas = std::time::Instant::now();
        match temizle(&yol, &ad).unwrap() {
            Some(t) => {
                let mut b = vec![0; t.dosya.boyut() as usize];
                t.dosya.oku(&mut b, 0).unwrap();
                println!("{ad} → {} · {} → {} bayt · {:?} · {:?}", t.ad, yol.metadata().unwrap().len(), b.len(), t.silinen, bas.elapsed());
                std::fs::write(Path::new(&c).join(&ad), b).unwrap();
            }
            None => println!("{ad} → temizlenemiyor"),
        }
    }
}
