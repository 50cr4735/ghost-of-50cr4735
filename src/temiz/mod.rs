//! Gönderilecek dosyanın içindeki bilgileri (konum, cihaz, tarih, yazar…) ayıklar. Asıl dosyaya dokunulmaz, geçici kopya
//! da yazılmaz: sonuç, aslının korunan bölümleriyle yerlerine konan yeni baytların listesidir; sohbet dosyayı oradan okur.
//! Görüntü ve ses yeniden sıkıştırılmaz, kalite aynen kalır. Türü tanınmayan ya da yapısı beklendiği gibi olmayan dosya
//! temizlenmiş sayılmaz: olduğu gibi gönderilip gönderilmeyeceği kullanıcıya sorulur.

mod belge;
mod resim;
mod ses;
mod video;

use crate::chat::read_at;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::Path;

const BLOK: usize = 64 << 10;
/// Belleğe tek parça alınan bölümün (belge, video dizini) en büyük boyu
const BELLEK: u64 = 256 << 20;

/// Dosyada bulunup silinen bilgiler
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Silinen {
    pub konum: bool,
    /// Cihaz ya da program
    pub cihaz: bool,
    pub tarih: bool,
    /// Yazar, sahip
    pub kisi: bool,
    pub diger: bool,
}

impl Silinen {
    pub fn bos(&self) -> bool {
        *self == Silinen::default()
    }

    /// Silinen yazının (XMP, etiket…) ne anlattığına bakar.
    fn tara(&mut self, b: &[u8]) {
        let b = b[..b.len().min(1 << 20)].to_ascii_lowercase();
        let var = |l: &[&str]| l.iter().any(|a| bul(&b, a.as_bytes(), 0).is_some());
        let once = *self;
        self.konum |= var(&["gps", "latitude", "location", "iso6709"]) || bul(&b, b"\xa9xyz", 0).is_some();
        self.cihaz |= var(&["model", "make", "software", "creatortool", "producer", "encoder", "application", "device"]);
        self.tarih |= var(&["date", "created", "modified"]);
        self.kisi |= var(&["author", "artist", "creator>", "/creator", "owner", "lastmodifiedby", "copyright"]);
        if once == *self {
            self.diger = true;
        }
    }
}

// ───────────────────────────── Okuma ─────────────────────────────

enum Kaynak<'a> {
    Disk(&'a File),
    Bellek(&'a [u8]),
}

/// Okunan dosya ya da (belgenin içindeki resim gibi) bellekteki baytlar
struct Oku<'a> {
    k: Kaynak<'a>,
    n: u64,
    /// Kaçıncı belgenin içinde (belgeye konmuş tablo, tabloya konmuş resim…)
    derin: u8,
    /// Son okunan blok: art arda küçük okumalar diske inmesin
    blok: RefCell<(u64, Vec<u8>)>,
}

impl<'a> Oku<'a> {
    fn disk(f: &'a File) -> io::Result<Oku<'a>> {
        Ok(Oku { k: Kaynak::Disk(f), n: f.metadata()?.len(), derin: 0, blok: RefCell::default() })
    }

    fn bellek(b: &'a [u8]) -> Oku<'a> {
        Oku { k: Kaynak::Bellek(b), n: b.len() as u64, derin: 0, blok: RefCell::default() }
    }

    /// Bu belgenin içindeki bir dosya
    fn ic<'b>(&self, b: &'b [u8]) -> Oku<'b> {
        Oku { derin: self.derin + 1, ..Oku::bellek(b) }
    }

    fn yaz(&self, i: u64, hedef: &mut [u8]) -> Option<()> {
        let son = i.checked_add(hedef.len() as u64).filter(|s| *s <= self.n)?;
        let f = match self.k {
            Kaynak::Bellek(b) => {
                hedef.copy_from_slice(&b[i as usize..son as usize]);
                return Some(());
            }
            Kaynak::Disk(f) => f,
        };
        if hedef.len() > BLOK / 2 {
            return tam_oku(f, hedef, i).ok();
        }
        let mut b = self.blok.borrow_mut();
        if i < b.0 || son > b.0 + b.1.len() as u64 {
            let n = (self.n - i).min(BLOK as u64) as usize;
            b.1.resize(n, 0);
            b.0 = i;
            if tam_oku(f, &mut b.1, i).is_err() {
                b.1.clear();
                return None;
            }
        }
        let bas = (i - b.0) as usize;
        hedef.copy_from_slice(&b.1[bas..bas + hedef.len()]);
        Some(())
    }

    fn al(&self, i: u64, n: u64) -> Option<Vec<u8>> {
        if n > BELLEK || i.checked_add(n)? > self.n {
            return None;
        }
        let mut v = vec![0; n as usize];
        self.yaz(i, &mut v)?;
        Some(v)
    }

    fn dizi<const N: usize>(&self, i: u64) -> Option<[u8; N]> {
        let mut b = [0; N];
        self.yaz(i, &mut b)?;
        Some(b)
    }

    fn b8(&self, i: u64) -> Option<u8> {
        self.dizi::<1>(i).map(|b| b[0])
    }
    fn b16(&self, i: u64) -> Option<u64> {
        self.dizi(i).map(|b| u16::from_be_bytes(b) as u64)
    }
    fn b32(&self, i: u64) -> Option<u64> {
        self.dizi(i).map(|b| u32::from_be_bytes(b) as u64)
    }
    fn b64(&self, i: u64) -> Option<u64> {
        self.dizi(i).map(u64::from_be_bytes)
    }
    fn l16(&self, i: u64) -> Option<u64> {
        self.dizi(i).map(|b| u16::from_le_bytes(b) as u64)
    }
    fn l32(&self, i: u64) -> Option<u64> {
        self.dizi(i).map(|b| u32::from_le_bytes(b) as u64)
    }
}

fn tam_oku(f: &File, mut buf: &mut [u8], mut off: u64) -> io::Result<()> {
    while !buf.is_empty() {
        let n = read_at(f, buf, off)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf = &mut buf[n..];
        off += n as u64;
    }
    Ok(())
}

/// `i`'den sonra `n`'nin ilk geçtiği yer
fn bul(b: &[u8], n: &[u8], i: usize) -> Option<usize> {
    let ilk = *n.first()?;
    let mut i = i;
    while let Some(k) = b.get(i..)?.iter().position(|x| *x == ilk) {
        i += k;
        if b[i..].starts_with(n) {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ───────────────────────────── Yazma ─────────────────────────────

#[derive(Clone, Debug)]
enum Parca {
    /// Aslından: başlangıç, uzunluk
    Asil(u64, u64),
    Yeni(Vec<u8>),
    /// Aynı bayt, bu kadar
    Dolgu(u8, u64),
}

impl Parca {
    fn boy(&self) -> u64 {
        match self {
            Parca::Asil(_, n) | Parca::Dolgu(_, n) => *n,
            Parca::Yeni(v) => v.len() as u64,
        }
    }
}

/// Yeni dosyanın parçaları, sırayla
#[derive(Default)]
struct Yapi(Vec<Parca>);

impl Yapi {
    fn asil(&mut self, i: u64, n: u64) {
        match self.0.last_mut() {
            _ if n == 0 => {}
            Some(Parca::Asil(b, m)) if *b + *m == i => *m += n,
            _ => self.0.push(Parca::Asil(i, n)),
        }
    }

    fn yeni(&mut self, v: impl Into<Vec<u8>>) {
        self.0.push(Parca::Yeni(v.into()));
    }

    fn boy(&self) -> u64 {
        self.0.iter().map(Parca::boy).sum()
    }

    /// Hiçbir şey değişmedi mi?
    fn ayni(&self, n: u64) -> bool {
        matches!(self.0[..], [Parca::Asil(0, m)] if m == n)
    }

    /// Bellekteki küçük dosyalar (belge içindeki resimler) için
    fn topla(&self, b: &[u8]) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.boy() as usize);
        for p in &self.0 {
            match p {
                Parca::Asil(i, n) => v.extend_from_slice(&b[*i as usize..(*i + *n) as usize]),
                Parca::Yeni(y) => v.extend_from_slice(y),
                Parca::Dolgu(b, n) => v.resize(v.len() + *n as usize, *b),
            }
        }
        v
    }
}

/// Dosyanın boyunu değiştirmeden üzerine yazılacak yerler (içindeki adresler geçerli kalır)
#[derive(Default)]
struct Yama {
    y: BTreeMap<u64, Parca>,
    /// Dosya burada kesilir
    kes: Option<u64>,
}

impl Yama {
    fn yeni(&mut self, i: u64, v: impl Into<Vec<u8>>) {
        self.y.insert(i, Parca::Yeni(v.into()));
    }

    fn dolgu(&mut self, i: u64, b: u8, n: u64) {
        if n > 0 {
            self.y.insert(i, Parca::Dolgu(b, n));
        }
    }

    /// Üst üste binen yama, yapının yanlış anlaşıldığını gösterir: dosya temizlenmiş sayılmaz.
    fn uygula(self, n: u64) -> Option<Yapi> {
        let n = self.kes.unwrap_or(n);
        let mut y = Yapi::default();
        let mut i = 0;
        for (yer, p) in self.y {
            let son = yer + p.boy();
            if yer < i || son > n {
                return None;
            }
            y.asil(i, yer - i);
            y.0.push(p);
            i = son;
        }
        y.asil(i, n - i);
        Some(y)
    }
}

// ───────────────────────────── Sonuç ─────────────────────────────

/// Sohbete verilen dosya: olduğu gibi ya da temizlenmiş
pub struct Dosya {
    f: File,
    /// (gönderilen dosyadaki yeri, parça)
    parca: Vec<(u64, Parca)>,
    boyut: u64,
}

impl Dosya {
    fn new(f: File, y: Yapi) -> Dosya {
        let mut boyut = 0;
        let mut parca = Vec::with_capacity(y.0.len());
        for p in y.0.into_iter().filter(|p| p.boy() > 0) {
            let n = p.boy();
            parca.push((boyut, p));
            boyut += n;
        }
        Dosya { f, parca, boyut }
    }

    pub fn oldugu_gibi(f: File) -> io::Result<Dosya> {
        let n = f.metadata()?.len();
        Ok(Dosya::new(f, Yapi(vec![Parca::Asil(0, n)])))
    }

    pub fn boyut(&self) -> u64 {
        self.boyut
    }

    /// `off`'tan başlayarak `buf`'ı tümüyle doldurur.
    pub fn oku(&self, mut buf: &mut [u8], mut off: u64) -> io::Result<()> {
        if off + buf.len() as u64 > self.boyut {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let mut i = self.parca.partition_point(|p| p.0 <= off).saturating_sub(1);
        while !buf.is_empty() {
            let (bas, p) = &self.parca[i];
            let ic = off - bas;
            let n = (p.boy() - ic).min(buf.len() as u64) as usize;
            let (simdi, kalan) = buf.split_at_mut(n);
            match p {
                Parca::Asil(yer, _) => tam_oku(&self.f, simdi, yer + ic)?,
                Parca::Yeni(v) => simdi.copy_from_slice(&v[ic as usize..ic as usize + n]),
                Parca::Dolgu(b, _) => simdi.fill(*b),
            }
            buf = kalan;
            off += n as u64;
            i += 1;
        }
        Ok(())
    }

    /// SHA-256 (onaltılık)
    pub fn ozet(&self) -> io::Result<String> {
        let mut h = Sha256::new();
        let mut b = vec![0; 1 << 20];
        let mut i = 0;
        while i < self.boyut {
            let n = (self.boyut - i).min(b.len() as u64) as usize;
            self.oku(&mut b[..n], i)?;
            h.update(&b[..n]);
            i += n as u64;
        }
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// Dosyanın türü (adı için)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cins {
    Gorsel,
    Video,
    Ses,
    Belge,
}

pub struct Temiz {
    pub dosya: Dosya,
    pub silinen: Silinen,
    /// Gönderilecek ad
    pub ad: String,
}

/// Yalnızca yazıdan oluşan, içinde ayrıca bilgi taşımayan türler
const DUZ_YAZI: &[&str] = &[
    "txt", "log", "md", "csv", "tsv", "json", "ini", "cfg", "conf", "toml", "yml", "yaml", "srt", "vtt", "ass", "lrc", "rs", "py", "js", "ts", "c", "h",
    "cpp", "hpp", "java", "kt", "cs", "go", "rb", "php", "sh", "bat", "ps1", "css", "sql", "lua",
];

/// Belleğe alınmış ya da diskteki veriyi türüne göre ayıklar. `None`: temizlenemiyor.
fn ayikla(o: &Oku, uzanti: &str, s: &mut Silinen) -> Option<(Yapi, Cins)> {
    let bas = o.al(0, o.n.min(16))?;
    let var = |i: usize, b: &[u8]| bas.get(i..).is_some_and(|x| x.starts_with(b));
    let y = if var(0, b"\xff\xd8\xff") {
        (resim::jpeg(o, s)?, Cins::Gorsel)
    } else if var(0, b"\x89PNG\r\n\x1a\n") {
        (resim::png(o, s)?, Cins::Gorsel)
    } else if var(0, b"RIFF") && var(8, b"WEBP") {
        (resim::webp(o, s)?, Cins::Gorsel)
    } else if var(0, b"GIF8") {
        (resim::gif(o, s)?, Cins::Gorsel)
    } else if var(0, b"BM") && uzanti == "bmp" {
        (resim::bmp(o, s)?, Cins::Gorsel)
    } else if (var(0, b"RIFF") || var(0, b"RF64")) && var(8, b"WAVE") {
        (video::riff(o, s)?, Cins::Ses)
    } else if var(0, b"RIFF") && var(8, b"AVI ") {
        (video::riff(o, s)?, Cins::Video)
    } else if [&b"ftyp"[..], b"moov", b"mdat", b"free", b"skip", b"wide"].iter().any(|t| var(4, t)) {
        let (y, resim) = video::bmff(o, s)?;
        (y, if resim { Cins::Gorsel } else if var(8, b"M4A") || uzanti == "m4a" { Cins::Ses } else { Cins::Video })
    } else if var(0, b"\x1a\x45\xdf\xa3") {
        (video::mkv(o, s)?, if matches!(uzanti, "mka" | "weba") { Cins::Ses } else { Cins::Video })
    } else if var(0, b"OggS") {
        (ses::ogg(o, s)?, if uzanti == "ogv" { Cins::Video } else { Cins::Ses })
    } else if var(0, b"ID3") || var(0, b"fLaC") || var(0, b"\xff") && matches!(uzanti, "mp3" | "mp2" | "aac") {
        (ses::mp3_flac(o, s)?, Cins::Ses)
    } else if var(0, b"%PDF-") {
        (belge::pdf(o, s)?, Cins::Belge)
    } else if var(0, b"PK\x03\x04") {
        (belge::ofis(o, s)?, Cins::Belge)
    } else if DUZ_YAZI.contains(&uzanti) && !o.al(0, o.n.min(8192))?.contains(&0) {
        let mut y = Yapi::default();
        y.asil(0, o.n);
        (y, Cins::Belge)
    } else {
        return None;
    };
    // Bozuk ya da yarım dosyada korunan bölümler dosyanın dışına taşabilir: temizlenmiş sayılmaz.
    let tasar = |p: &Parca| matches!(p, Parca::Asil(i, n) if i.checked_add(*n).is_none_or(|son| son > o.n));
    (!y.0 .0.iter().any(tasar)).then_some(y)
}

/// Dosyayı gönderilmek üzere temizler. `Ok(None)`: bilgileri silinemiyor. Fotoğraf, video ve sesin adı da genel bir adla
/// değişir (telefonların verdiği adlar çekim anını taşır); belgenin adı kalır.
pub fn temizle(yol: &Path, ad: &str) -> io::Result<Option<Temiz>> {
    let f = File::open(yol)?;
    let uzanti = ad.rsplit_once('.').map(|x| x.1.to_ascii_lowercase()).filter(|u| u.len() <= 5 && u.bytes().all(|b| b.is_ascii_alphanumeric()));
    let u = uzanti.as_deref().unwrap_or("");
    let mut s = Silinen::default();
    let Some((y, cins)) = ayikla(&Oku::disk(&f)?, u, &mut s) else { return Ok(None) };
    if y.ayni(f.metadata()?.len()) {
        s = Silinen::default();
    }
    let on = match cins {
        Cins::Gorsel => "image",
        Cins::Video => "video",
        Cins::Ses => "audio",
        Cins::Belge => "",
    };
    let mut r = [0; 2];
    let _ = getrandom::getrandom(&mut r);
    let ad = match on {
        "" => ad.to_string(),
        on if u.is_empty() => format!("{on}-{:02x}{:02x}", r[0], r[1]),
        on => format!("{on}-{:02x}{:02x}.{u}", r[0], r[1]),
    };
    Ok(Some(Temiz { dosya: Dosya::new(f, y), silinen: s, ad }))
}

#[cfg(test)]
mod testler;
