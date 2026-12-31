//! Kullanıcı görselleri: herkes kendi küçük görselini (en çok 38 KB, WebP) görüşmedekilere gösterir.
//!
//! Her şey motorun şifreli kanalından geçer. Paketler (`[tür][gönderen]` başlığından sonra):
//! - `[0][özet:8][boyut:4]`   duyuru: herkese 3 sn'de bir (boyut 0: görsel yok)
//! - `[1][özet:8][eksik:8]`   istek: eksik parçaların bit haritası
//! - `[2][özet:8][parça:1][veri]`
//!
//! Alan taraf ister; aynı anda yalnızca bir görsel iner ve gönderen parçaları aralıklı yollar: ses takılmaz,
//! Ghost'ta da Tor akışının sabit hızı yükselmez (aktarım trafikten okunamaz). Eski sürümler bu türü yok sayar.

use crate::engine::Net;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const KIND_PORTRE: u8 = 28;
const DUYURU: u8 = 0;
const ISTEK: u8 = 1;
const VERI: u8 = 2;

const PARCA: usize = 600;
/// En büyük görsel: 64 parça (istekteki bit haritası 64 bit)
pub const EN_BUYUK: usize = 64 * PARCA;
/// Görselin en uzun kenarı: küçük bir dosyaya sığdırılmış dev görsel alıcının belleğini doldurmasın.
const EN_GENIS: u32 = 512;
const DUYURU_ARA: Duration = Duration::from_secs(3);
/// Bir görsel bu kadar sürede inmezse sıra başkasına geçer, sonra yeniden denenir.
const VAZGEC: Duration = Duration::from_secs(45);
/// Ayrılan kişinin görseli görüşme bitene dek durur (yazdıkları ekranda kalıyor); en çok bu kadar kişininki.
const KISI_EN_COK: usize = 64;
/// Görseli inmemiş kişi ayrıldıktan bu kadar sonra unutulur.
const SAKLA: Duration = Duration::from_secs(120);

type Ozet = [u8; 8];

fn ozet(b: &[u8]) -> Ozet {
    Sha256::digest(b)[..8].try_into().unwrap()
}

/// Hareketsiz, küçük bir WebP mi? (en, boy)
pub fn webp_boyut(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 30 || b.len() > EN_BUYUK || &b[..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return None;
    }
    let u24 = |i: usize| b[i] as u32 | (b[i + 1] as u32) << 8 | (b[i + 2] as u32) << 16;
    let (w, h) = match &b[12..16] {
        b"VP8X" if b[20] & 2 == 0 => (u24(24) + 1, u24(27) + 1),
        b"VP8L" if b[20] == 0x2f => {
            let v = u32::from_le_bytes(b[21..25].try_into().unwrap());
            ((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1)
        }
        b"VP8 " if b[23..26] == [0x9d, 0x01, 0x2a] => (u24(26) & 0x3fff, u24(28) & 0x3fff),
        _ => return None,
    };
    ((1..=EN_GENIS).contains(&w) && (1..=EN_GENIS).contains(&h)).then_some((w, h))
}

/// Bir kişinin görseli
struct Kisi {
    son: Instant,
    /// Duyurduğu görsel
    ozet: Ozet,
    boyut: usize,
    /// İnen parçalar
    parca: Vec<Option<Vec<u8>>>,
    hazir: Option<(Ozet, Arc<Vec<u8>>)>,
    /// Bu andan önce istenmez (bozuk çıktı ya da inemedi)
    sonra: Instant,
    hata: u32,
}

impl Kisi {
    fn eksik(&self) -> u64 {
        self.parca.iter().enumerate().filter(|(_, p)| p.is_none()).fold(0, |m, (i, _)| m | 1 << i)
    }
    fn istenir(&self) -> bool {
        self.boyut > 0 && self.hazir.as_ref().is_none_or(|h| h.0 != self.ozet)
    }
    fn olmadi(&mut self, now: Instant) {
        self.parca.iter_mut().for_each(|p| *p = None);
        self.hata += 1;
        self.sonra = now + Duration::from_secs(5 << self.hata.min(6));
    }
}

/// Şu an inen görsel
struct Inen {
    kimden: u64,
    bas: Instant,
    /// Son istek ya da son gelen parça
    son: Instant,
}

#[derive(Default)]
struct Durum {
    benim: Option<(Ozet, Arc<Vec<u8>>)>,
    kisiler: HashMap<u64, Kisi>,
    inen: Option<Inen>,
    /// Gönderilecek parçalar: (kime, parça)
    sira: VecDeque<(u64, u8)>,
    sirada: HashSet<(u64, u8)>,
    hemen_duyur: bool,
    /// Bir şey geldi ya da değişti: döngü beklemeden baksın
    bak: bool,
}

struct Ic {
    net: Net,
    st: Mutex<Durum>,
    cv: Condvar,
    calisiyor: AtomicBool,
}

pub struct Portre {
    ic: Arc<Ic>,
    is: Mutex<Option<JoinHandle<()>>>,
}

impl Portre {
    pub fn start(net: Net, benim: Option<Arc<Vec<u8>>>) -> Portre {
        let ic = Arc::new(Ic { net: net.clone(), st: Mutex::new(Durum::default()), cv: Condvar::new(), calisiyor: AtomicBool::new(true) });
        let w = Arc::downgrade(&ic);
        net.set_handler(KIND_PORTRE, Arc::new(move |from, b| {
            if let Some(i) = w.upgrade() {
                i.gelen(from, b);
                i.uyandir();
            }
        }));
        let i = ic.clone();
        let is = thread::Builder::new().name("mokoko-portre".into()).spawn(move || i.dongu()).unwrap();
        let p = Portre { ic, is: Mutex::new(Some(is)) };
        p.ayarla(benim);
        p
    }

    /// Kendi görselimiz (None: yok). Geçersizse görsel yok sayılır.
    pub fn ayarla(&self, g: Option<Arc<Vec<u8>>>) {
        let mut st = self.ic.st.lock().unwrap();
        st.benim = g.filter(|g| webp_boyut(g).is_some()).map(|g| (ozet(&g), g));
        st.sira.clear();
        st.sirada.clear();
        st.hemen_duyur = true;
        drop(st);
        self.ic.uyandir();
    }

    /// Görseli hazır olan kişiler: kimlik → görselin özeti
    pub fn hazir(&self) -> HashMap<u64, String> {
        let st = self.ic.st.lock().unwrap();
        st.kisiler.iter().filter_map(|(id, k)| Some((*id, k.hazir.as_ref()?.0.iter().map(|b| format!("{b:02x}")).collect()))).collect()
    }

    pub fn gorsel(&self, id: u64) -> Option<Arc<Vec<u8>>> {
        self.ic.st.lock().unwrap().kisiler.get(&id)?.hazir.as_ref().map(|h| h.1.clone())
    }

    pub fn stop(&self) {
        if !self.ic.calisiyor.swap(false, Ordering::Relaxed) {
            return;
        }
        self.ic.net.remove_handler(KIND_PORTRE);
        self.ic.uyandir();
        if let Some(t) = self.is.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

impl Drop for Portre {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Ic {
    /// Döngü beklemeden baksın.
    fn uyandir(&self) {
        self.st.lock().unwrap().bak = true;
        self.cv.notify_one();
    }

    fn gelen(&self, from: u64, b: &[u8]) {
        if b.len() < 9 || from == self.net.my_id() {
            return;
        }
        let oz: Ozet = b[1..9].try_into().unwrap();
        let now = Instant::now();
        let mut st = self.st.lock().unwrap();
        let st = &mut *st;
        match b[0] {
            DUYURU if b.len() >= 13 => {
                let boyut = u32::from_be_bytes(b[9..13].try_into().unwrap()) as usize;
                if boyut > EN_BUYUK {
                    return;
                }
                let k = st.kisiler.entry(from).or_insert_with(|| Kisi {
                    son: now,
                    ozet: oz,
                    boyut: 0,
                    parca: vec![],
                    hazir: None,
                    sonra: now,
                    hata: 0,
                });
                k.son = now;
                if boyut == 0 {
                    k.hazir = None;
                }
                if (k.ozet, k.boyut) != (oz, boyut) {
                    (k.ozet, k.boyut) = (oz, boyut);
                    k.parca = vec![None; boyut.div_ceil(PARCA)];
                    if st.inen.as_ref().is_some_and(|i| i.kimden == from) {
                        st.inen = None;
                    }
                }
            }
            ISTEK if b.len() >= 17 => {
                let Some((o, g)) = &st.benim else { return };
                if *o != oz {
                    return;
                }
                let m = u64::from_be_bytes(b[9..17].try_into().unwrap());
                for i in 0..g.len().div_ceil(PARCA) as u8 {
                    if m >> i & 1 == 1 && st.sirada.insert((from, i)) {
                        st.sira.push_back((from, i));
                    }
                }
            }
            VERI if b.len() > 10 => {
                let Some(inen) = st.inen.as_mut().filter(|i| i.kimden == from) else { return };
                let Some(k) = st.kisiler.get_mut(&from).filter(|k| k.ozet == oz) else { return };
                let (i, v) = (b[9] as usize, &b[10..]);
                if i >= k.parca.len() || v.len() != (k.boyut - i * PARCA).min(PARCA) || k.parca[i].is_some() {
                    return;
                }
                k.parca[i] = Some(v.to_vec());
                inen.son = now;
                if k.eksik() == 0 {
                    let g: Vec<u8> = k.parca.iter_mut().flat_map(|p| p.take().unwrap_or_default()).collect();
                    if ozet(&g) == oz && webp_boyut(&g).is_some() {
                        k.hazir = Some((oz, Arc::new(g)));
                        k.hata = 0;
                        k.sonra = now + Duration::from_secs(2); // sürekli değişen görsel hattı meşgul etmesin
                    } else {
                        k.olmadi(now);
                    }
                    st.inen = None;
                }
            }
            _ => {}
        }
    }

    fn dongu(&self) {
        let ghost = self.net.ghost();
        // Ghost: akışın en düşük düzeyi 20 ms'de 488 bayt; sesin yanında bu hız oraya sığar (bkz. tor.rs).
        let ara = Duration::from_millis(if ghost { 160 } else { 15 });
        let yeniden = Duration::from_millis(if ghost { 8000 } else { 1200 });
        let mut duyuru = Instant::now() - DUYURU_ARA;
        let mut taniyor: HashSet<u64> = HashSet::new();
        while self.calisiyor.load(Ordering::Relaxed) && self.net.is_running() {
            let now = Instant::now();
            self.st.lock().unwrap().bak = false;
            let kisiler: HashSet<u64> = self.net.peers().iter().map(|p| p.id).filter(|id| *id != self.net.my_id()).collect();
            let yeni = kisiler.iter().any(|k| !taniyor.contains(k));
            let mut paketler: Vec<(Vec<u64>, Vec<u8>)> = Vec::new();
            let mesgul;
            {
                let mut st = self.st.lock().unwrap();
                let st = &mut *st;
                if yeni || std::mem::take(&mut st.hemen_duyur) || now - duyuru >= DUYURU_ARA {
                    duyuru = now;
                    let mut p = vec![DUYURU];
                    let (o, n) = st.benim.as_ref().map_or(([0; 8], 0), |(o, g)| (*o, g.len() as u32));
                    p.extend_from_slice(&o);
                    p.extend_from_slice(&n.to_be_bytes());
                    paketler.push((kisiler.iter().copied().collect(), p));
                }
                st.kisiler.retain(|_, k| k.hazir.is_some() || now - k.son < SAKLA);
                while st.kisiler.len() > KISI_EN_COK.max(kisiler.len()) {
                    let Some(eski) = st.kisiler.iter().filter(|(id, _)| !kisiler.contains(id)).min_by_key(|(_, k)| k.son).map(|(id, _)| *id) else { break };
                    st.kisiler.remove(&eski);
                }

                if let Some(i) = &mut st.inen {
                    match st.kisiler.get_mut(&i.kimden) {
                        Some(k) if kisiler.contains(&i.kimden) && now - i.bas < VAZGEC => {
                            if now - i.son > yeniden {
                                i.son = now;
                                paketler.push((vec![i.kimden], istek(k)));
                            }
                        }
                        k => {
                            if let Some(k) = k {
                                k.olmadi(now);
                            }
                            st.inen = None;
                        }
                    }
                }
                if st.inen.is_none() {
                    if let Some((id, k)) = st.kisiler.iter().find(|(id, k)| kisiler.contains(id) && k.istenir() && now >= k.sonra) {
                        paketler.push((vec![*id], istek(k)));
                        st.inen = Some(Inen { kimden: *id, bas: now, son: now });
                    }
                }

                while let Some((kime, i)) = st.sira.pop_front() {
                    st.sirada.remove(&(kime, i));
                    let Some((o, g)) = &st.benim else { continue };
                    if !kisiler.contains(&kime) {
                        continue;
                    }
                    let mut p = vec![VERI];
                    p.extend_from_slice(o);
                    p.push(i);
                    p.extend_from_slice(g.chunks(PARCA).nth(i as usize).unwrap_or_default());
                    paketler.push((vec![kime], p));
                    break;
                }
                mesgul = !st.sira.is_empty();
            }
            taniyor = kisiler;
            for (kime, p) in paketler {
                self.net.send_many(&kime, KIND_PORTRE, &p);
            }
            if mesgul {
                thread::sleep(ara); // parçalar aralıklı gider
                continue;
            }
            let st = self.st.lock().unwrap();
            if !st.bak && self.calisiyor.load(Ordering::Relaxed) {
                // Yeni gelen biri en geç bu sürede görülür; inen görselin geciken parçaları yeniden istenir.
                let sure = if st.inen.is_some() { yeniden.min(Duration::from_millis(400)) } else { Duration::from_secs(1) };
                drop(self.cv.wait_timeout(st, sure));
            }
        }
    }
}

fn istek(k: &Kisi) -> Vec<u8> {
    let mut p = vec![ISTEK];
    p.extend_from_slice(&k.ozet);
    p.extend_from_slice(&k.eksik().to_be_bytes());
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, Config, Engine, Security, Session, VirtualIo};
    use std::net::SocketAddr;

    /// Geçerli başlıklı sahte WebP (VP8X)
    fn sahte(en: u32, boy: u32, uzunluk: usize, tohum: u32) -> Arc<Vec<u8>> {
        let mut v: Vec<u8> = (0..uzunluk as u32).map(|i| (i.wrapping_mul(2_654_435_761) ^ tohum) as u8).collect();
        v[..4].copy_from_slice(b"RIFF");
        v[8..16].copy_from_slice(b"WEBPVP8X");
        v[16..24].copy_from_slice(&[10, 0, 0, 0, 0x10, 0, 0, 0]);
        v[24..27].copy_from_slice(&(en - 1).to_le_bytes()[..3]);
        v[27..30].copy_from_slice(&(boy - 1).to_le_bytes()[..3]);
        Arc::new(v)
    }

    fn kisi(hedef: Vec<SocketAddr>, kayip: u8, ghost: bool) -> (Engine, SocketAddr) {
        let sock = engine::bind_socket(Some(0), false).unwrap();
        let port = sock.local_addr().unwrap().port();
        let cfg = Config {
            denoise: false,
            agc: false,
            loss_pct: kayip,
            ghost,
            virtual_io: Some(VirtualIo { input: Arc::new(Mutex::new(|b: &mut [f32]| b.fill(0.0))), output: Arc::new(Mutex::new(Vec::new())) }),
            ..Config::default()
        };
        let sess = Session { name: "x".into(), security: Security::RoomKey([9; 32]), targets: hedef };
        (Engine::start(sock, sess, cfg, Arc::new(|_| {})).unwrap(), SocketAddr::from(([127, 0, 0, 1], port)))
    }

    fn bekle(sn: u64, f: impl Fn() -> bool) -> Duration {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(sn), "{sn} sn içinde olmadı");
            thread::sleep(Duration::from_millis(20));
        }
        t.elapsed()
    }

    #[test]
    fn webp_denetimi() {
        assert_eq!(webp_boyut(&sahte(256, 200, 5000, 1)), Some((256, 200)));
        assert_eq!(webp_boyut(&sahte(16000, 16000, 5000, 1)), None);
        assert_eq!(webp_boyut(&sahte(256, 256, EN_BUYUK + 1, 1)), None);
        let mut hareketli = sahte(256, 256, 5000, 1).to_vec();
        hareketli[20] |= 2;
        assert_eq!(webp_boyut(&hareketli), None);
        assert_eq!(webp_boyut(b"\x89PNG\r\n\x1a\n0000000000000000000000000"), None);
        // Kayıplı VP8: 200x120
        let mut v = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\x10\0\0\x9d\x01\x2a\xc8\0\x78\0".to_vec();
        v.extend([0; 20]);
        assert_eq!(webp_boyut(&v), Some((200, 120)));
    }

    /// Üç kişi, %20 kayıp: herkes herkesin görselini alır; değişen yenilenir, kaldırılan gider, bozuk olan alınmaz.
    #[test]
    fn kayipli_agda_paylasilir() {
        let (a, pa) = kisi(vec![], 20, false);
        let (b, pb) = kisi(vec![pa], 20, false);
        let (c, _) = kisi(vec![pa, pb], 20, false);
        let (ga, gb) = (sahte(256, 256, EN_BUYUK, 3), sahte(256, 256, 9001, 7));
        let qa = Portre::start(a.net(), Some(ga.clone()));
        let qb = Portre::start(b.net(), Some(gb.clone()));
        let qc = Portre::start(c.net(), None);
        let var = |p: &Portre, id: u64, g: &Arc<Vec<u8>>| p.gorsel(id).as_ref() == Some(g);
        let t = bekle(40, || var(&qa, b.my_id(), &gb) && var(&qb, a.my_id(), &ga) && var(&qc, a.my_id(), &ga) && var(&qc, b.my_id(), &gb));
        println!("hepsi geldi: {t:?}");
        assert!(qa.gorsel(c.my_id()).is_none());
        let ga2 = sahte(128, 256, 4000, 5);
        qa.ayarla(Some(ga2.clone()));
        bekle(30, || var(&qb, a.my_id(), &ga2) && var(&qc, a.my_id(), &ga2));
        qb.ayarla(None);
        bekle(30, || qa.gorsel(b.my_id()).is_none() && qc.gorsel(b.my_id()).is_none());
        // Kuralı çiğneyen kişi: başlığı bozuk görsel sunar
        let bozuk = Arc::new(vec![1u8; 2000]);
        qb.ic.st.lock().unwrap().benim = Some((ozet(&bozuk), bozuk));
        thread::sleep(Duration::from_secs(5));
        assert!(qa.gorsel(b.my_id()).is_none());
        for p in [qa, qb, qc] {
            p.stop();
        }
    }

    /// Ghost: en büyük görsel bile saniyede ~4 KB'tan hızlı gitmez.
    #[test]
    fn ghost_yavas_gonderir() {
        let (a, pa) = kisi(vec![], 0, true);
        let (b, _) = kisi(vec![pa], 0, true);
        let g = sahte(256, 256, 15_000, 3);
        let qa = Portre::start(a.net(), Some(g.clone()));
        let qb = Portre::start(b.net(), None);
        bekle(10, || !qb.ic.st.lock().unwrap().kisiler.is_empty());
        let t = bekle(20, || qb.gorsel(a.my_id()).is_some());
        println!("ghost: {t:?}");
        assert!(t > Duration::from_millis(3300));
        qa.stop();
        qb.stop();
    }
}
