//! Kullanıcının bilgilerinin (kimlik, anahtarlar, ayarlar) tutulduğu tek dosya ve bunun dışa/içe aktarılması.
//!
//! **Dosya düzeni** (`GOS-data.gos`):
//! - `0..4096` başlık: dosyanın rastgele anahtarı, Windows hesabına bağlı olarak sarılmış (DPAPI; sarmayı çağıran yapar).
//!   Dosya oluşturulurken **bir kez** yazılır ve bir daha taşınmaz.
//! - `4096..8192` dizin: iki yuva. Her kayıt, sıradaki yuvaya yazılır; geçerli olanların en yenisi kullanılır.
//! - `8192..` bu anahtarla şifreli içerik. Yenisi eskisinin üstüne yazılmaz: yazarken elektrik kesilse bile eskisi durur.
//!
//! Yok etmek için başlığın üstüne yerinde yazmak yeter: diskin boş alanında eski içerik kopyaları kalmış olsa bile
//! onları açacak anahtar artık yoktur. Sohbet geçmişinin anahtarı da bu dosyanın içindedir.
//!
//! **Dışa aktarma** Windows hesabından bağımsızdır: paroladan Argon2id (256 MB) ile türetilen anahtarla şifrelenir.

use crate::crypto::stretch;
use crate::keyring::random_bytes;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

const IMZA: &[u8; 8] = b"GOSDATA1";
const IMZA_DISA: &[u8; 8] = b"GOSEXPT1";
const BASLIK: u64 = 4096;
const GOVDE: u64 = 8192;
/// Dizin yuvaları farklı disk kesimlerinde olsun
const YUVA: [u64; 2] = [4096, 6144];
const YUVA_BOY: usize = 8 + 8 + 4 + 16;
const EN_COK: u32 = 64 << 20;

/// Windows hesabına bağlı sarma: (veri, sar mı) → sonuç
pub type Sarma = fn(&[u8], bool) -> Option<Vec<u8>>;

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut o = [0u8; N];
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(o)
}

/// Tek parça şifreleme: `[nonce 24][şifreli + etiket 16]`. `bag`, verinin ait olduğu yere bağlanmasını sağlar.
pub fn kapat(k: &[u8; 32], bag: &[u8], veri: &[u8]) -> Vec<u8> {
    let n = random_bytes::<24>();
    let c = XChaCha20Poly1305::new(Key::from_slice(k));
    let ct = c.encrypt(XNonce::from_slice(&n), Payload { msg: veri, aad: bag }).expect("şifreleme başarısız");
    [&n[..], &ct].concat()
}

pub fn ac(k: &[u8; 32], bag: &[u8], veri: &[u8]) -> Option<Vec<u8>> {
    if veri.len() < 24 + 16 {
        return None;
    }
    let (n, ct) = veri.split_at(24);
    XChaCha20Poly1305::new(Key::from_slice(k)).decrypt(XNonce::from_slice(n), Payload { msg: ct, aad: bag }).ok()
}

/// Dosyanın üstüne yerinde rastgele veri yazar, sonra adını değiştirip siler. `en_cok`: en fazla bu kadar baytın üstüne.
pub fn karala_sil(yol: &Path, en_cok: u64) -> io::Result<()> {
    let sonuc = (|| {
        let mut f = OpenOptions::new().write(true).open(yol)?;
        karala(&mut f, en_cok)?;
        f.set_len(0)
    })();
    let ad = yol.with_file_name(hex(&random_bytes::<8>()));
    let son = if std::fs::rename(yol, &ad).is_ok() { ad } else { yol.to_path_buf() };
    std::fs::remove_file(son).and(sonuc)
}

fn karala(f: &mut File, en_cok: u64) -> io::Result<()> {
    let mut kalan = f.metadata()?.len().min(en_cok);
    f.seek(SeekFrom::Start(0))?;
    // Rastgele bir tohumdan hızlı akış: üstüne yazılanın içeriği önemli değil, tahmin edilememesi yeter.
    let blok: Vec<u8> = (0..32768u32).flat_map(|i| Sha256::digest([&random_bytes::<8>()[..], &i.to_le_bytes()].concat())).collect();
    while kalan > 0 {
        let n = kalan.min(blok.len() as u64) as usize;
        f.write_all(&blok[..n])?;
        kalan -= n as u64;
    }
    f.sync_all()
}

/// Klasörün içindeki her dosyayı karalayıp siler, sonra klasörü kaldırır. Silinemeyen dosya sayısını döner.
pub fn klasoru_karala(yol: &Path, en_cok: u64) -> usize {
    let mut kalan = 0;
    let Ok(rd) = std::fs::read_dir(yol) else { return 0 };
    for e in rd.flatten() {
        match e.file_type() {
            // Bağlantı noktası (junction) olabilir: içine girilmez, yalnızca bağlantı kaldırılır.
            Ok(t) if t.is_symlink() => drop(std::fs::remove_dir(e.path()).or_else(|_| std::fs::remove_file(e.path()))),
            Ok(t) if t.is_dir() => kalan += klasoru_karala(&e.path(), en_cok),
            _ => kalan += karala_sil(&e.path(), en_cok).is_err() as usize,
        }
    }
    let _ = std::fs::remove_dir(yol);
    kalan
}

// ── Veri dosyası ─────────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum Hata {
    /// Dosya yok
    Yok,
    /// Dosya var ama bu Windows hesabında açılamadı (başka bilgisayardan kopyalanmış) ya da bozuk
    Acilmadi,
    Io(io::Error),
}

impl From<io::Error> for Hata {
    fn from(e: io::Error) -> Hata {
        if e.kind() == io::ErrorKind::NotFound {
            Hata::Yok
        } else {
            Hata::Io(e)
        }
    }
}

pub struct Dosya {
    f: File,
    yol: PathBuf,
    anahtar: Zeroizing<[u8; 32]>,
    sira: u64,
    /// Geçerli içeriğin yeri: (başlangıç, uzunluk)
    yer: (u64, u64),
}

fn ac_secenek(yeni: bool) -> OpenOptions {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create_new(yeni);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(1); // yalnızca okuma paylaşılır: iki kopya aynı dosyaya yazmasın
    }
    o
}

/// Windows'ta paylaşım kipi zaten engeller; başka sistemlerde iki kopya aynı dosyaya yazmasın diye kilit.
fn kilitle(_f: &File) -> io::Result<()> {
    #[cfg(not(windows))]
    _f.try_lock().map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, "dosya başka bir kopyada açık"))?;
    Ok(())
}

impl Dosya {
    pub fn olustur(yol: &Path, sar: Sarma) -> Result<Dosya, Hata> {
        let anahtar = Zeroizing::new(random_bytes::<32>());
        let sarili = sar(&anahtar[..], true).filter(|s| s.len() <= 2048).ok_or_else(|| Hata::Io(io::Error::other("anahtar sarılamadı")))?;
        let mut b = IMZA.to_vec();
        b.extend((sarili.len() as u32).to_le_bytes());
        b.extend(&sarili);
        while b.len() < BASLIK as usize {
            b.extend(random_bytes::<32>());
        }
        b.truncate(BASLIK as usize);
        b.resize(GOVDE as usize, 0);
        let mut f = ac_secenek(true).open(yol)?;
        kilitle(&f)?;
        f.write_all(&b)?;
        f.sync_all()?;
        Ok(Dosya { f, yol: yol.to_path_buf(), anahtar, sira: 0, yer: (GOVDE, 0) })
    }

    /// Dosyayı ve son kaydedilen içeriği açar (hiç kaydedilmediyse içerik boştur).
    pub fn ac(yol: &Path, sar: Sarma) -> Result<(Dosya, Vec<u8>), Hata> {
        let mut f = ac_secenek(false).open(yol)?;
        kilitle(&f)?;
        let mut b = vec![0u8; GOVDE as usize];
        f.read_exact(&mut b).map_err(|_| Hata::Acilmadi)?;
        let n = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
        if &b[..8] != IMZA || n > 2048 {
            return Err(Hata::Acilmadi);
        }
        let mut acik = sar(&b[12..12 + n], false).ok_or(Hata::Acilmadi)?;
        let anahtar = Zeroizing::new(<[u8; 32]>::try_from(&acik[..]).map_err(|_| Hata::Acilmadi)?);
        acik.zeroize();
        let mut yuvalar: Vec<(u64, u64, u32)> = YUVA.iter().filter_map(|y| yuva_oku(&b[*y as usize..][..YUVA_BOY])).collect();
        let bos = yuvalar.is_empty();
        yuvalar.sort_by_key(|y| std::cmp::Reverse(y.0));
        for (sira, bas, boy) in yuvalar {
            let mut v = vec![0u8; boy as usize];
            if f.seek(SeekFrom::Start(bas)).and_then(|_| f.read_exact(&mut v)).is_err() {
                continue;
            }
            if let Some(d) = ac(&anahtar, &sira.to_le_bytes(), &v) {
                return Ok((Dosya { f, yol: yol.to_path_buf(), anahtar, sira, yer: (bas, boy as u64) }, d));
            }
        }
        if !bos {
            return Err(Hata::Acilmadi);
        }
        Ok((Dosya { f, yol: yol.to_path_buf(), anahtar, sira: 0, yer: (GOVDE, 0) }, vec![]))
    }

    pub fn yaz(&mut self, veri: &[u8]) -> io::Result<()> {
        let sira = self.sira + 1;
        let v = kapat(&self.anahtar, &sira.to_le_bytes(), veri);
        if v.len() > EN_COK as usize {
            return Err(io::Error::other("veri çok büyük"));
        }
        let boy = v.len() as u64;
        // Öndeki boşluğa sığıyorsa oraya, sığmıyorsa geçerli içeriğin arkasına
        let bas = if GOVDE + boy <= self.yer.0 { GOVDE } else { self.yer.0 + self.yer.1 };
        self.f.seek(SeekFrom::Start(bas))?;
        self.f.write_all(&v)?;
        self.f.sync_data()?;
        let mut y = Vec::with_capacity(YUVA_BOY);
        y.extend(sira.to_le_bytes());
        y.extend(bas.to_le_bytes());
        y.extend((boy as u32).to_le_bytes());
        let o = Sha256::digest(&y);
        y.extend(&o[..16]);
        self.f.seek(SeekFrom::Start(YUVA[(sira % 2) as usize]))?;
        self.f.write_all(&y)?;
        self.f.sync_data()?;
        (self.sira, self.yer) = (sira, (bas, boy));
        Ok(())
    }

    /// Anahtarı ve içeriği geri getirilemeyecek biçimde yok eder.
    pub fn yok_et(mut self) -> io::Result<()> {
        karala(&mut self.f, u64::MAX)?;
        let yol = std::mem::take(&mut self.yol);
        drop(self);
        karala_sil(&yol, u64::MAX)
    }
}

fn yuva_oku(b: &[u8]) -> Option<(u64, u64, u32)> {
    let (v, o) = b.split_at(20);
    if Sha256::digest(v)[..16] != *o {
        return None;
    }
    let (sira, bas, boy) = (
        u64::from_le_bytes(v[..8].try_into().unwrap()),
        u64::from_le_bytes(v[8..16].try_into().unwrap()),
        u32::from_le_bytes(v[16..20].try_into().unwrap()),
    );
    (sira > 0 && bas >= GOVDE && boy <= EN_COK).then_some((sira, bas, boy))
}

// ── Akış şifreleme (büyük dosyalar): her parça ayrı doğrulanır, sıra değiştirilemez, sonu kesilemez ──

const PARCA: usize = 64 * 1024;
const SON: u32 = 1 << 31;

fn parca_nonce(on: &[u8; 16], n: u64) -> [u8; 24] {
    let mut x = [0u8; 24];
    x[..16].copy_from_slice(on);
    x[16..].copy_from_slice(&n.to_le_bytes());
    x
}

pub struct Yazici<W: Write> {
    w: W,
    c: XChaCha20Poly1305,
    on: [u8; 16],
    n: u64,
    buf: Vec<u8>,
}

impl<W: Write> Yazici<W> {
    pub fn new(mut w: W, k: &[u8; 32]) -> io::Result<Self> {
        let on = random_bytes::<16>();
        w.write_all(&on)?;
        Ok(Yazici { w, c: XChaCha20Poly1305::new(Key::from_slice(k)), on, n: 0, buf: Vec::with_capacity(PARCA) })
    }

    fn parca(&mut self, son: bool) -> io::Result<()> {
        let n = parca_nonce(&self.on, self.n);
        let ct = self
            .c
            .encrypt(XNonce::from_slice(&n), Payload { msg: &self.buf, aad: &[son as u8] })
            .map_err(|_| io::Error::other("şifreleme"))?;
        self.w.write_all(&(ct.len() as u32 | if son { SON } else { 0 }).to_le_bytes())?;
        self.w.write_all(&ct)?;
        self.n += 1;
        self.buf.clear();
        Ok(())
    }

    pub fn bitir(mut self) -> io::Result<W> {
        self.parca(true)?;
        self.w.flush()?;
        Ok(self.w)
    }
}

impl<W: Write> Write for Yazici<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.buf.len() == PARCA {
            self.parca(false)?;
        }
        let n = b.len().min(PARCA - self.buf.len());
        self.buf.extend_from_slice(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct Okuyucu<R: Read> {
    r: R,
    c: XChaCha20Poly1305,
    on: [u8; 16],
    n: u64,
    buf: Vec<u8>,
    yer: usize,
    bitti: bool,
}

impl<R: Read> Okuyucu<R> {
    pub fn new(mut r: R, k: &[u8; 32]) -> io::Result<Self> {
        let mut on = [0u8; 16];
        r.read_exact(&mut on)?;
        Ok(Okuyucu { r, c: XChaCha20Poly1305::new(Key::from_slice(k)), on, n: 0, buf: vec![], yer: 0, bitti: false })
    }

    fn parca(&mut self) -> io::Result<()> {
        let mut b = [0u8; 4];
        self.r.read_exact(&mut b)?;
        let l = u32::from_le_bytes(b);
        let (son, boy) = (l & SON != 0, (l & !SON) as usize);
        let bozuk = || io::Error::new(io::ErrorKind::InvalidData, "bozuk");
        if boy > PARCA + 16 {
            return Err(bozuk());
        }
        let mut ct = vec![0u8; boy];
        self.r.read_exact(&mut ct)?;
        let n = parca_nonce(&self.on, self.n);
        self.buf = self.c.decrypt(XNonce::from_slice(&n), Payload { msg: &ct, aad: &[son as u8] }).map_err(|_| bozuk())?;
        (self.yer, self.bitti) = (0, son);
        self.n += 1;
        Ok(())
    }
}

impl<R: Read> Read for Okuyucu<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        while self.yer == self.buf.len() {
            if self.bitti {
                return Ok(0);
            }
            self.parca()?;
        }
        let n = b.len().min(self.buf.len() - self.yer);
        b[..n].copy_from_slice(&self.buf[self.yer..self.yer + n]);
        self.yer += n;
        Ok(n)
    }
}

// ── Dışa / içe aktarma ───────────────────────────────────────────────────────

pub const EN_AZ_PAROLA: usize = 8;

/// `icerik` (JSON) ve `dosyalar` (sohbet geçmişi; zaten içerikteki anahtarla şifreli) tek bir parolalı dosyaya yazılır.
pub fn disa_aktar(hedef: &Path, parola: &str, icerik: &[u8], dosyalar: &[PathBuf]) -> Result<(), String> {
    if parola.chars().count() < EN_AZ_PAROLA {
        return Err(format!("Parola en az {EN_AZ_PAROLA} karakter olmalı"));
    }
    let gecici = hedef.with_extension("gos-yarim");
    let yaz = || -> io::Result<()> {
        let tuz = random_bytes::<16>();
        let k = Zeroizing::new(stretch(parola, &format!("gos-disa-v1:{}", hex(&tuz)), true));
        let mut f = io::BufWriter::new(File::create(&gecici)?);
        f.write_all(IMZA_DISA)?;
        f.write_all(&tuz)?;
        let mut y = Yazici::new(f, &k)?;
        y.write_all(&(icerik.len() as u64).to_le_bytes())?;
        y.write_all(icerik)?;
        for d in dosyalar {
            let ad = d.file_name().and_then(|a| a.to_str()).unwrap_or_default();
            let mut g = File::open(d)?;
            // Kopyalarken büyüyebilir (görüşme sürüyorsa): yazılan boydan fazlası alınmaz.
            let boy = g.metadata()?.len();
            y.write_all(&(ad.len() as u16).to_le_bytes())?;
            y.write_all(ad.as_bytes())?;
            y.write_all(&boy.to_le_bytes())?;
            if io::copy(&mut Read::by_ref(&mut g).take(boy), &mut y)? != boy {
                return Err(io::Error::other("dosya değişti"));
            }
        }
        y.write_all(&0u16.to_le_bytes())?;
        y.bitir()?.into_inner().map_err(|e| e.into_error())?.sync_all()
    };
    yaz().and_then(|_| std::fs::rename(&gecici, hedef)).map_err(|e| {
        let _ = std::fs::remove_file(&gecici);
        format!("Dosya kaydedilemedi: {e}")
    })
}

/// Dışa aktarılmış dosyayı açar: içeriği döner, sohbet geçmişi dosyalarını (varsa) `klasor`e yazar.
/// Dosya sonuna kadar doğrulanmadan hiçbir şey geçerli sayılmaz; hata olursa `klasor` silinir.
pub fn ice_aktar(kaynak: &Path, parola: &str, klasor: &Path) -> Result<(Zeroizing<Vec<u8>>, bool), String> {
    let bozuk = |_| "Parola yanlış ya da dosya bozuk".to_string();
    let mut f = io::BufReader::new(File::open(kaynak).map_err(|e| format!("Dosya açılamadı: {e}"))?);
    let mut b = [0u8; 24];
    if f.read_exact(&mut b).is_err() || &b[..8] != IMZA_DISA {
        return Err(if &b[..8] == IMZA {
            "Bu, GOS'un kendi veri dosyası; yalnızca oluşturulduğu Windows hesabında açılır. Öteki bilgisayarda \"Dışa aktar\" ile bir yedek oluşturup onu seç.".into()
        } else {
            "Bu bir GOS yedeği değil".into()
        });
    }
    let k = Zeroizing::new(stretch(parola, &format!("gos-disa-v1:{}", hex(&b[8..])), true));
    let mut o = Okuyucu::new(f, &k).map_err(bozuk)?;
    let mut oku = || -> io::Result<(Zeroizing<Vec<u8>>, bool)> {
        let kotu = || io::Error::new(io::ErrorKind::InvalidData, "bozuk");
        let mut u8_ = [0u8; 8];
        o.read_exact(&mut u8_)?;
        let boy = u64::from_le_bytes(u8_);
        if boy > EN_COK as u64 {
            return Err(kotu());
        }
        let mut icerik = Zeroizing::new(vec![0u8; boy as usize]);
        o.read_exact(&mut icerik)?;
        let mut var = false;
        loop {
            let mut u2 = [0u8; 2];
            o.read_exact(&mut u2)?;
            let n = u16::from_le_bytes(u2) as usize;
            if n == 0 {
                break;
            }
            let mut ad = vec![0u8; n];
            o.read_exact(&mut ad)?;
            let ad = String::from_utf8(ad).ok().filter(|a| crate::gecmis::gecerli_ad(a)).ok_or_else(kotu)?;
            o.read_exact(&mut u8_)?;
            let boy = u64::from_le_bytes(u8_);
            if !var {
                std::fs::create_dir_all(klasor)?;
                var = true;
            }
            let mut g = File::create(klasor.join(ad))?;
            if io::copy(&mut Read::by_ref(&mut o).take(boy), &mut g)? != boy {
                return Err(kotu());
            }
        }
        // Sondaki parçanın doğrulanması (dosyanın sonu kesilmemiş)
        if o.read(&mut [0u8; 1])? != 0 {
            return Err(kotu());
        }
        Ok((icerik, var))
    };
    oku().map_err(|e| {
        let _ = std::fs::remove_dir_all(klasor);
        match e.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => "Parola yanlış ya da dosya bozuk".into(),
            _ => format!("Dosya okunamadı: {e}"),
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn klasor(ad: &str) -> PathBuf {
        let k = std::env::temp_dir().join(format!("gos-test-{ad}-{}", hex(&random_bytes::<6>())));
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    /// DPAPI yerine: hesaba bağlı sarmanın taklidi
    fn sar(v: &[u8], _: bool) -> Option<Vec<u8>> {
        Some(v.iter().map(|b| b ^ 0x5a).collect())
    }
    fn baska_hesap(_: &[u8], _: bool) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn kaydet_ve_ac() {
        let k = klasor("kasa");
        let yol = k.join("GOS-data.gos");
        assert!(matches!(Dosya::ac(&yol, sar), Err(Hata::Yok)));
        let mut d = Dosya::olustur(&yol, sar).unwrap();
        for i in 0..200u32 {
            let v = vec![i as u8; (i as usize * 7919) % 40_000];
            d.yaz(&v).unwrap();
            if i % 20 == 0 {
                drop(d);
                let (x, o) = Dosya::ac(&yol, sar).unwrap();
                assert_eq!(o, v, "{i}");
                d = x;
            }
        }
        assert!(std::fs::metadata(&yol).unwrap().len() < 200_000, "dosya sürekli büyümemeli");
        d.yaz(b"gizli-metin-1").unwrap();
        d.yaz(b"gizli-metin-2").unwrap();
        // Aynı dosya ikinci kez yazmaya açılamaz
        assert!(matches!(Dosya::ac(&yol, sar), Err(Hata::Io(_))));
        drop(d);
        assert!(!std::fs::read(&yol).unwrap().windows(11).any(|w| w == b"gizli-metin"));
        // Son yazma yarım kaldıysa (elektrik kesintisi) bir önceki geçerlidir
        let (d, _) = Dosya::ac(&yol, sar).unwrap();
        let (bas, _) = d.yer;
        drop(d);
        let mut f = OpenOptions::new().write(true).open(&yol).unwrap();
        f.seek(SeekFrom::Start(bas + 30)).unwrap();
        f.write_all(&[0xff; 4]).unwrap();
        drop(f);
        assert_eq!(Dosya::ac(&yol, sar).unwrap().1, b"gizli-metin-1");
        assert!(matches!(Dosya::ac(&yol, baska_hesap), Err(Hata::Acilmadi)));
        let _ = std::fs::remove_dir_all(k);
    }

    #[test]
    fn yok_edince_eski_icerik_acilamaz() {
        let k = klasor("yoket");
        let yol = k.join("GOS-data.gos");
        let mut d = Dosya::olustur(&yol, sar).unwrap();
        d.yaz(b"onemli").unwrap();
        // Diskin boş alanından kurtarılmış gibi: yok etmeden önceki içerik elde, ama başlık (anahtar) karalandı
        let eski = std::fs::read(&yol).unwrap();
        karala(&mut d.f, u64::MAX).unwrap();
        let baslik = std::fs::read(&yol).unwrap();
        assert_ne!(baslik[..BASLIK as usize], eski[..BASLIK as usize]);
        let mut karma = baslik[..BASLIK as usize].to_vec();
        karma.extend(&eski[BASLIK as usize..]);
        let k2 = k.join("kurtarilan.gos");
        std::fs::write(&k2, karma).unwrap();
        assert!(matches!(Dosya::ac(&k2, sar), Err(Hata::Acilmadi)));
        d.yok_et().unwrap();
        assert!(!yol.exists());
        std::fs::create_dir_all(k.join("a/b")).unwrap();
        std::fs::write(k.join("a/b/c"), b"x").unwrap();
        assert_eq!(klasoru_karala(&k, u64::MAX), 0);
        assert!(!k.exists());
    }

    #[test]
    fn disa_ve_ice_aktarma() {
        let k = klasor("disa");
        let (g1, g2) = (k.join("0123456789abcdef.g"), k.join("00000000000000aa.d"));
        std::fs::write(&g1, b"gecmis").unwrap();
        std::fs::write(&g2, vec![7u8; 200_000]).unwrap();
        let yedek = k.join("yedek.gos");
        assert!(disa_aktar(&yedek, "kisa", b"{}", &[]).is_err());
        disa_aktar(&yedek, "uzun parola", b"{\"a\":1}", &[g1.clone(), g2.clone()]).unwrap();
        let h = std::fs::read(&yedek).unwrap();
        assert!(!h.windows(5).any(|w| w == b"{\"a\":") && !k.join("yedek.gos-yarim").exists());
        let ic = k.join("ic");
        let (v, var) = ice_aktar(&yedek, "uzun parola", &ic).unwrap();
        assert_eq!((&v[..], var), (&b"{\"a\":1}"[..], true));
        assert_eq!(std::fs::read(ic.join("00000000000000aa.d")).unwrap(), vec![7u8; 200_000]);
        let ic2 = k.join("ic2");
        assert!(ice_aktar(&yedek, "yanlis parola", &ic2).unwrap_err().starts_with("Parola yanlış"));
        // Sonu kesilmiş ve değiştirilmiş dosyalar reddedilir, geride bir şey kalmaz
        std::fs::write(&yedek, &h[..h.len() - 30]).unwrap();
        assert!(ice_aktar(&yedek, "uzun parola", &ic2).is_err());
        let mut b = h.clone();
        b[70_000] ^= 1;
        std::fs::write(&yedek, b).unwrap();
        assert!(ice_aktar(&yedek, "uzun parola", &ic2).is_err());
        std::fs::write(&yedek, b"baska bir sey, gos yedegi degil").unwrap();
        assert!(ice_aktar(&yedek, "uzun parola", &ic2).unwrap_err().contains("yedeği değil"));
        assert!(!ic2.exists());
        // Klasör dışına yazmaya çalışan ad
        let kotu = k.join("..kotu");
        std::fs::write(&kotu, b"x").unwrap();
        disa_aktar(&yedek, "uzun parola", b"{}", &[kotu]).unwrap();
        assert!(ice_aktar(&yedek, "uzun parola", &ic2).is_err());
        let _ = std::fs::remove_dir_all(k);
    }
}
