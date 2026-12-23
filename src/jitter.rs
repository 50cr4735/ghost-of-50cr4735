//! Uyarlanabilir jitter tamponu.
//!
//! Paketler sıra numarasına göre dizilir ve çalma sırası geldikçe çekilir. Kayıplı hatta her paket bir önceki
//! karenin yedeğini de taşır: tek paket kayıpları tam kaliteyle kurtarılır. Kurtarılamayanlar tahminle (PLC) gizlenir.
//!
//! **Gecikme** milisaniye düzeyinde izlenir: her paketin çalınmadan önce tamponda ne kadar beklediği ölçülür. Son
//! 10 sn'nin en kısa beklemesi (en kötü saniyesi sayılmaz: tek takılma kalıcı olmasın) `pay`'dan uzunsa o kadar ses fazladan bekletiliyor demektir: ses, duyulmayacak kadar
//! hızlandırılarak (bkz. `esnek.rs`) gecikme eritilir. Kısaysa ses hafifçe uzatılıp tampon büyütülür. Paket hiç
//! yetişmezse araya 10'ar ms tahmin konur ve beklenir: gecikme tam geciktiği kadar artar. Her yetişememe `pay`'ı
//! büyütür, sakin geçen süre küçültür: ara sıra takılan hat kendiliğinden daha temkinli çalınır.

use std::collections::BTreeMap;

const KARE_MS: f64 = 20.0;
/// En kısa beklemenin izlendiği süre (saniyelik dilimler)
const DILIM: usize = 10;
/// Fazlalığı eritmeye başlamadan önce görülmesi gereken süre (sn)
const OLGUN: usize = 4;
const PAY_EN_AZ: f64 = 15.0;
const PAY_EN_COK: f64 = 60.0;
/// Yakın zamanda kayıp olduysa yedek kopya (bir kare sonra gelir) de yetişsin
const YEDEK_PAYI: f64 = 20.0;
/// Duyulan kayıp olduysa ek kopyalar (60 ms sonra ya da başka üye üzerinden gelir) da yetişsin
const EK_PAY: f64 = 50.0;
/// Bir takılmanın gecikmeye ekleyebileceği en uzun süre; fazlası atlanır
const TAKILMA_EN_COK: f64 = 80.0;

pub enum Frame {
    /// Henüz oynatma başlamadı / karşı taraf susmuş: sessizlik.
    Silence,
    /// Çözülecek Opus verisi. `jump`: araya kare atlandı (sesi yumuşak birleştir).
    /// `ayar`: gecikme şu kadar ms fazla (+, sesi kısalt) ya da eksik (−, sesi uzat).
    /// `eksik`: bundan önceki kare hiç gelmedi, çözücü onu görmedi (yalnızca geciken paket eksik sayılmaz).
    Packet { data: Vec<u8>, jump: bool, ayar: f64, eksik: bool },
    /// Bu kadar ms ses yok (kayıp ya da gecikmiş); tahmin et (PLC).
    Lost(f64),
}

struct Entry {
    data: Vec<u8>,
    /// Asıl paketi gelmedi, bir sonraki paketteki yedekten geldi.
    from_redundancy: bool,
    /// Geldiği an (ms)
    an: f64,
}

pub struct JitterBuffer {
    packets: BTreeMap<u32, Entry>,
    next_seq: u32,
    playing: bool,
    /// Karşı taraf sustu: bu kare ve sonrası yollanmıyor (kayıp değildir)
    sus: Option<u32>,
    /// Susmadan önceki her şey çalındı; yeniden konuşunca öğrenilmiş gecikmeyle başlanır
    sustu: bool,
    /// Çalmaya başlamak için gereken kare sayısı
    baslangic: usize,
    /// Son saniyelerin en kısa beklemeleri (ms), en yenisi başta
    en_kisa: [f64; DILIM],
    dilim_an: f64,
    /// Sıradaki kare yokken tahminle doldurulan süre
    bekledi: f64,
    son_cekim: f64,
    kayip_an: f64,
    /// Kurtarılamayan (tahminle doldurulan) son kaybın anı
    duyulan_an: f64,
    pay: f64,
    /// Gelen en yeni sıra ve ondan önceki 127 karenin geldiği (bit): aynı paket iki yoldan gelebilir
    en_yeni: u32,
    gelen: u128,

    // İstatistikler
    calinan_ms: f64,
    gizlenen_ms: f64,
    pub recovered: u64,
    pub late: u64,
}

impl JitterBuffer {
    pub fn new(initial_ms: u32) -> Self {
        JitterBuffer {
            packets: BTreeMap::new(),
            next_seq: 0,
            playing: false,
            sus: None,
            sustu: false,
            baslangic: (initial_ms / 20).clamp(1, 15) as usize,
            en_kisa: [f64::INFINITY; DILIM],
            dilim_an: 0.0,
            bekledi: 0.0,
            son_cekim: 0.0,
            kayip_an: f64::NEG_INFINITY,
            duyulan_an: f64::NEG_INFINITY,
            pay: PAY_EN_AZ,
            en_yeni: 0,
            gelen: 0,
            calinan_ms: 0.0,
            gizlenen_ms: 0.0,
            recovered: 0,
            late: 0,
        }
    }

    /// Paketlerin çalınmadan önce en az ne kadar beklemesi hedefleniyor
    pub fn target_ms(&self) -> u32 {
        self.gereken(self.son_cekim) as u32
    }

    pub fn depth_ms(&self) -> u32 {
        self.packets.len() as u32 * 20
    }

    /// Tahminle doldurulan kare sayısı
    pub fn concealed(&self) -> u64 {
        (self.gizlenen_ms / KARE_MS) as u64
    }

    /// Ağ kaybı yüzdesi (yedekten kurtarılan + gizlenen kareler).
    pub fn loss_pct(&self) -> f64 {
        if self.calinan_ms == 0.0 {
            0.0
        } else {
            (self.recovered as f64 * KARE_MS + self.gizlenen_ms) * 100.0 / self.calinan_ms
        }
    }

    fn gereken(&self, now: f64) -> f64 {
        let ek = if now - self.duyulan_an < 30_000.0 {
            EK_PAY
        } else if now - self.kayip_an < 30_000.0 {
            YEDEK_PAYI
        } else {
            0.0
        };
        self.pay.max(ek + PAY_EN_AZ)
    }

    /// Son kurtarılamayan kaybın anı (ms; hiç olmadıysa −∞)
    pub fn duyulan_kayip(&self) -> f64 {
        self.duyulan_an
    }

    /// Karşı taraf sustu: `ilk` ve sonrası için paket gelmeyecek; yeniden konuşunca sıra ileriden sürer.
    /// Haber gecikmişse (yeniden konuşmaya başlamış bile) `false`.
    pub fn sus(&mut self, ilk: u32) -> bool {
        let gecerli = self.gelen == 0 || self.en_yeni < ilk;
        if gecerli {
            self.sus = Some(ilk);
        }
        gecerli
    }

    /// Bu kare ilk kez mi geliyor? (Geldi sayar.)
    fn ilk_kez(&mut self, seq: u32) -> bool {
        if seq > self.en_yeni || self.gelen == 0 || self.en_yeni - seq > 1000 {
            let k = seq.wrapping_sub(self.en_yeni);
            self.gelen = if self.gelen == 0 || k >= 128 { 1 } else { self.gelen << k | 1 };
            self.en_yeni = seq;
            return true;
        }
        let k = self.en_yeni - seq;
        let yeni = k < 128 && self.gelen >> k & 1 == 0;
        if yeni {
            self.gelen |= 1 << k;
        }
        yeni
    }

    /// Asıl paket.
    pub fn insert(&mut self, seq: u32, data: Vec<u8>, now: f64) {
        if self.playing && seq.wrapping_add(1000) < self.next_seq {
            // Karşı taraf programı yeniden başlatmış (sıra numarası sıfırlandı).
            self.playing = false;
            self.packets.clear();
        }
        if !self.ilk_kez(seq) || (self.sustu && seq < self.next_seq) {
            return;
        }
        if self.playing && seq < self.next_seq {
            // Sonrakilerden de geç geldi; kayıp sayılıp gizlendi. Bir dahakine yetişecek kadar ses uzatılsın.
            self.late += 1;
            let gec = now - (self.son_cekim - (self.next_seq - 1 - seq) as f64 * KARE_MS);
            self.en_kisa[0] = self.en_kisa[0].min(-gec.clamp(0.0, TAKILMA_EN_COK));
            return;
        }
        self.packets.insert(seq, Entry { data, from_redundancy: false, an: now });
        self.trim();
    }

    /// Bir sonraki paketin içinde gelen yedek kopya: yalnızca asıl paket yoksa kullanılır.
    pub fn insert_redundant(&mut self, seq: u32, data: Vec<u8>, now: f64) {
        if !(self.playing || self.sustu) || seq < self.next_seq {
            return;
        }
        self.packets.entry(seq).or_insert(Entry { data, from_redundancy: true, an: now });
        self.trim();
    }

    fn trim(&mut self) {
        // Aşırı birikmeye karşı (ör. uzun süre çekilmediyse) sınır koy.
        while self.packets.len() > 100 {
            self.packets.pop_first();
        }
    }

    /// Gecikme `ms` kadar arttı (−: azaldı): izlenen beklemeler de öyle.
    fn kaydir(&mut self, ms: f64) {
        self.en_kisa.iter_mut().for_each(|x| *x += ms);
    }

    fn sustur(&mut self) -> Frame {
        self.playing = false;
        self.packets.clear();
        self.bekledi = 0.0;
        Frame::Silence
    }

    /// Çalınacak ses bitince çağrılır. `uygulanan`: önceki `ayar`dan sonra sesin gerçekte kısaltıldığı süre (ms).
    pub fn pop(&mut self, now: f64, uygulanan: f64) -> Frame {
        self.kaydir(-uygulanan);
        self.son_cekim = now;
        if let Some(s) = self.sus {
            if !self.playing {
                self.sus = None;
            } else if self.next_seq >= s || self.packets.keys().next().is_none_or(|ilk| *ilk >= s) {
                // Susmadan önce gelen her şey çalındı.
                self.sus = None;
                self.sustu = true;
                self.playing = false;
                self.next_seq = s;
                self.bekledi = 0.0;
            }
        }
        let mut beklenen = self.next_seq;
        if !self.playing {
            let Some((&ilk, e)) = self.packets.first_key_value() else { return Frame::Silence };
            let hazir = if self.sustu { now - e.an >= self.gereken(now) } else { self.packets.len() >= self.baslangic };
            if !hazir {
                return Frame::Silence;
            }
            self.next_seq = ilk;
            if std::mem::take(&mut self.sustu) {
                beklenen = ilk; // aradaki kareler hiç yollanmadı
            }
            self.playing = true;
            self.bekledi = 0.0;
            self.en_kisa = [f64::INFINITY; DILIM];
            self.dilim_an = now;
        }
        while now - self.dilim_an >= 1000.0 {
            self.en_kisa.rotate_right(1);
            self.en_kisa[0] = f64::INFINITY;
            self.dilim_an += 1000.0;
            self.pay = (self.pay - 0.15).max(PAY_EN_AZ);
        }

        let mut jump = false;
        // Çalma tarafı uzun süre durduysa (ör. ses kartı değişti) birikeni at.
        if let Some(&last) = self.packets.keys().next_back() {
            if last.saturating_sub(self.next_seq) as usize >= 25 + self.baslangic {
                let yeni = last + 1 - self.baslangic as u32;
                self.packets = self.packets.split_off(&yeni);
                self.next_seq = yeni;
                self.bekledi = 0.0;
                self.en_kisa = [f64::INFINITY; DILIM];
                jump = true;
            }
        }

        let Some((&ilk, e)) = self.packets.first_key_value() else { return self.bekle() };
        if ilk > self.next_seq {
            // Arada eksik var. Sonraki paket bir süredir buradaysa eksik olan artık gelmez sayılır.
            if self.packets.len() < 2 && now - e.an < KARE_MS / 2.0 {
                return self.bekle();
            }
            self.kayip_an = now;
            self.duyulan_an = now;
            let kalan = (ilk - self.next_seq) as f64 * KARE_MS - self.bekledi;
            if kalan > 1.0 && kalan <= 500.0 {
                let ms = kalan.min(KARE_MS);
                self.bekledi += ms;
                return self.gizle(ms);
            }
            self.next_seq = ilk;
            self.bekledi = (-kalan).max(0.0);
            jump |= kalan > 500.0;
        }
        if self.bekledi > 0.0 {
            // Beklenen paket geldi: gecikme beklendiği kadar arttı. Uzun takılmanın fazlasını taşıma.
            while self.bekledi >= TAKILMA_EN_COK + KARE_MS && self.packets.contains_key(&(self.next_seq + 1)) {
                self.packets.remove(&self.next_seq);
                self.next_seq += 1;
                self.bekledi -= KARE_MS;
                jump = true;
            }
            let ms = std::mem::take(&mut self.bekledi);
            self.kaydir(ms);
            self.pay = (self.pay + (ms * 0.4).clamp(4.0, 15.0)).min(PAY_EN_COK);
        }

        let e = self.packets.remove(&self.next_seq).expect("sıradaki paket var");
        let eksik = self.next_seq != beklenen;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.calinan_ms += KARE_MS;
        let mut bekleme = now - e.an;
        if e.from_redundancy {
            self.recovered += 1;
            self.ilk_kez(self.next_seq - 1); // asıl kopya sonradan gelirse geç kaldı sayılmasın
            self.kayip_an = now;
            bekleme += KARE_MS; // asıl paket bir kare önce gelecekti
        }
        self.en_kisa[0] = self.en_kisa[0].min(bekleme);

        let (mut enk, mut iki, mut n) = (f64::INFINITY, f64::INFINITY, 0);
        for &x in self.en_kisa.iter().filter(|x| x.is_finite()) {
            (enk, iki) = if x < enk { (x, enk) } else { (enk, iki.min(x)) };
            n += 1;
        }
        let olgun = n >= OLGUN;
        // Uzatırken (acele) son saniye de sayılır, kısaltırken en kötü saniye atlanır.
        let fark = if olgun { iki } else { enk } - self.gereken(now);
        let ayar = if fark < -5.0 || (olgun && fark > 3.0) { fark } else { 0.0 };
        Frame::Packet { data: e.data, jump, ayar, eksik }
    }

    /// Sıradaki paket henüz gelmedi: 10 ms tahminle doldur, sırayı ilerletme.
    fn bekle(&mut self) -> Frame {
        self.bekledi += KARE_MS / 2.0;
        if self.bekledi > KARE_MS {
            self.duyulan_an = self.son_cekim;
        }
        if self.bekledi > 500.0 {
            // Yarım saniyedir paket yok: karşı taraf gitti ya da bağlantı koptu. Baştan tamponla.
            return self.sustur();
        }
        self.gizle(KARE_MS / 2.0)
    }

    fn gizle(&mut self, ms: f64) -> Frame {
        self.calinan_ms += ms;
        self.gizlenen_ms += ms;
        Frame::Lost(ms)
    }
}

#[cfg(test)]
mod benzetim {
    use super::*;
    use crate::codec::FRAME;
    use crate::esnek::Esnek;

    /// Bir kişinin ses akışı: gönderen her 20 ms'de bir paket yollar, `gelis(sıra)` varış anını (ms) verir (None:
    /// kayıp). Çalan taraf gerçekteki gibi ~8-10 ms'de bir uyanır ve 10 ms'de bir boşalan ses kartı tamponunu
    /// 30 ms'de tutar. Sonuç: konuşulandan hoparlöre ortalama gecikme, %95'i, gizlenen %, son 10 sn'nin gecikmesi.
    /// `ek`: her paket 60 ms sonra bir daha gelir (bkz. `engine::EK_KOPYA`).
    fn calistir(sn: u32, yedek: bool, ek: bool, gelis: impl Fn(u32) -> Option<f64>) -> (f64, f64, f64, f64) {
        let mut j = JitterBuffer::new(60);
        let mut sira: Vec<(f64, u32)> = (0..sn * 50).filter_map(|s| gelis(s).map(|t| (t, s))).collect();
        if ek {
            sira.extend((0..sn * 50 - 3).filter_map(|s| gelis(s + 3).map(|t| (t, s))));
        }
        sira.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut r, mut es) = (lcg(3), Esnek::new(1));
        let (mut k, mut t, mut kart_an) = (0, sira[0].0, sira[0].0);
        let (mut kart, mut uygulanan, mut n) = (0.0, 0.0, 0usize);
        let mut d: Vec<(f64, f64)> = Vec::new();
        while t < sira.last().unwrap().0 {
            while k < sira.len() && sira[k].0 <= t {
                let (an, s) = sira[k];
                j.insert(s, vec![1], an);
                if yedek && s > 0 {
                    j.insert_redundant(s - 1, vec![1], an);
                }
                k += 1;
            }
            while kart_an + 10.0 <= t {
                kart_an += 10.0;
                kart -= 10.0;
            }
            kart = f64::max(kart, 0.0);
            while kart < 30.0 {
                while es.len() < 240 {
                    // Konuşma gibi: 130 Hz'lik ses, saniyenin dörtte biri sessizlik
                    let mut ses = |m: usize| -> Vec<f32> {
                        (0..m)
                            .map(|_| {
                                n += 1;
                                if n % 48_000 < 12_000 { 0.0 } else { 0.3 * (n as f32 * 130.0 / 48_000.0).fract() - 0.15 }
                            })
                            .collect()
                    };
                    match j.pop(t, std::mem::take(&mut uygulanan)) {
                        Frame::Packet { ayar, .. } => {
                            d.push((t, t + kart + es.len() as f64 / 48.0 - (j.next_seq - 1) as f64 * 20.0));
                            uygulanan = es.ekle(&[&ses(FRAME)], ayar);
                        }
                        Frame::Lost(ms) => drop(es.ekle(&[&ses((ms * 48.0) as usize)], 0.0)),
                        Frame::Silence => drop(es.ekle(&[&[0.0; 240]], 0.0)),
                    }
                }
                es.al(&mut [[0f32; 240]; 2]);
                kart += 5.0;
            }
            t += 8.0 + r() * 2.0;
        }
        ozet(d, j.gizlenen_ms * 100.0 / j.calinan_ms, sn)
    }

    fn ozet(d: Vec<(f64, f64)>, gizlenen: f64, sn: u32) -> (f64, f64, f64, f64) {
        let ort = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let mut g: Vec<f64> = d.iter().map(|x| x.1).collect();
        let son: Vec<f64> = d.iter().filter(|x| x.0 > (sn as f64 - 10.0) * 1000.0).map(|x| x.1).collect();
        let o = ort(&g);
        g.sort_by(f64::total_cmp);
        (o, g[g.len() * 95 / 100], gizlenen, ort(&son))
    }

    fn lcg(mut s: u64) -> impl FnMut() -> f64 {
        move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Susan kişi paket yollamaz: kayıp sayılmaz, tahmin üretilmez; yeniden konuşunca sözün başı kesilmez ve gecikme
    /// baştan büyümez. Susma haberi geç kalırsa ya da susmadan önceki son paketler yolda kaybolursa da öyle.
    #[test]
    fn susma() {
        for (kayip, haber_gec) in [(0, 0), (3, 0), (0, 3), (2, 2)] {
            let mut j = JitterBuffer::new(60);
            // 4 sn konuş, 16 sn sus (sıra ilerler), yeniden konuş…
            let konusur = |s: u32| s % 1000 < 200;
            let (mut calinan, mut gecikme, mut tahmin) = (Vec::new(), Vec::new(), 0.0);
            let mut hazir = 0.0; // bu ana dek yetecek ses var
            for t in (0..100_000).step_by(5) {
                let (s, t) = (t / 20, t as f64);
                if t % 20.0 == 0.0 {
                    let i = s % 1000;
                    if konusur(s) && i < 200 - kayip {
                        j.insert(s, vec![1], t);
                        if i > 0 {
                            j.insert_redundant(s - 1, vec![1], t);
                        }
                    }
                    if i >= 200 + haber_gec && (i - 200 - haber_gec) % 50 < 3 {
                        assert!(j.sus(s - i + 200));
                    }
                }
                while hazir < t + 10.0 {
                    hazir = f64::max(hazir, t);
                    match j.pop(t, 0.0) {
                        Frame::Packet { eksik, .. } => {
                            assert!(!eksik);
                            calinan.push(j.next_seq - 1);
                            gecikme.push(hazir - (j.next_seq - 1) as f64 * 20.0);
                            hazir += 20.0;
                        }
                        Frame::Lost(n) => {
                            tahmin += n;
                            hazir += n;
                        }
                        Frame::Silence => hazir += 5.0,
                    }
                }
            }
            let eksik = (0..4200).filter(|s| konusur(*s) && !calinan.contains(s)).count() as u32;
            println!("kayıp {kayip}, haber {haber_gec} kare geç: çalınmayan {eksik}, tahmin {tahmin} ms, en uzun gecikme {:?}", gecikme.iter().cloned().fold(0.0, f64::max));
            assert!(calinan.windows(2).all(|w| w[0] < w[1]) && j.late == 0);
            assert_eq!(eksik, 5 * kayip);
            // Haber gelene dek tahmin üretilir; susma boyunca üretilmez.
            assert!(tahmin <= 5.0 * 20.0 * (kayip + haber_gec) as f64 && (kayip + haber_gec > 0 || tahmin == 0.0));
            // İlk seferde 60 ms birikir, sonrakilerde öğrenilmiş gecikme (hat kötüyse 65 ms) kullanılır.
            assert!(gecikme.iter().all(|g| *g <= 85.0));
        }
        // Geciken haber konuşmayı kesmez.
        let mut j = JitterBuffer::new(20);
        j.insert(7, vec![1], 0.0);
        assert!(!j.sus(5) && j.sus(8));
    }

    /// Ölçüm: sakin hatta gecikme kısa kalmalı; tek takılmanın etkisi geçmeli; titrek hatta ses kopmamalı.
    #[test]
    fn senaryolar() {
        let mut r = lcg(7);
        let z = |s: u32| 30.0 + s as f64 * 20.0;
        let kucuk: Vec<f64> = (0..6000).map(|_| r() * 4.0).collect();
        // Wi-Fi: çoğu paket 0-10 ms oynar, %5'i 20-70 ms gecikir (sonrakiler onu bekler / beklemez)
        let jit: Vec<f64> = (0..6000).map(|_| if r() < 0.05 { 20.0 + r() * 50.0 } else { r() * 10.0 }).collect();
        let mut sirali = jit.clone();
        for i in 1..sirali.len() {
            sirali[i] = sirali[i].max(sirali[i - 1] - 20.0);
        }
        let dus: Vec<bool> = (0..6000).map(|_| r() < 0.03).collect();
        let dus1: Vec<bool> = (0..6000).map(|_| r() < 0.001).collect();
        let takil = |s: u32, bas: f64, sure: f64| {
            let t = s as f64 * 20.0;
            if t >= bas && t < bas + sure { 30.0 + bas + sure } else { 30.0 + t }
        };
        type G<'a> = Box<dyn Fn(u32) -> Option<f64> + 'a>;
        let sen: Vec<(&str, bool, G)> = vec![
            ("sakin", false, Box::new(|s| Some(z(s) + kucuk[s as usize]))),
            ("tek takılma 250 ms", false, Box::new(|s| Some(takil(s, 10_000.0, 250.0)))),
            ("5 sn'de bir 150 ms", false, Box::new(|s| Some(takil(s, (s / 250) as f64 * 5000.0, 150.0)))),
            ("30 sn'de bir 40 ms", false, Box::new(|s| Some(takil(s, (s / 1500) as f64 * 30_000.0 + 9000.0, 40.0)))),
            ("wi-fi sırasız", true, Box::new(|s| Some(z(s) + jit[s as usize]))),
            ("wi-fi sıralı", true, Box::new(|s| Some(z(s) + sirali[s as usize]))),
            ("3'lü toplu kayıplar", true, Box::new(|s| (s % 400 > 2).then(|| z(s) + kucuk[s as usize]))),
            ("10 sn'de bir 70 ms", false, Box::new(|s| Some(takil(s, (s / 500) as f64 * 10_000.0 + 5000.0, 70.0)))),
            ("%3 kayıp, yedekli", true, Box::new(|s| (!dus[s as usize]).then(|| z(s) + kucuk[s as usize]))),
            ("%0,1 kayıp, yedeksiz", false, Box::new(|s| (!dus1[s as usize]).then(|| z(s) + kucuk[s as usize]))),
        ];
        // Ağın 30 ms'si ve ses kartının ~33 ms'si dahil. 1.5.0'a göre duyulan bir kopmadan sonraki yarım dakika ~20-40 ms
        // daha geniş tampon tutulur: toplu kayıpta gizlenen %0,47 → %0,10, 10 sn'de bir takılmada %0,44 → %0,17.
        // (1.4.0'ın tamponu, toplu kayıp ve 10 sn'de bir satırları hariç aynı sırayla ortalama ms / gizlenen %:
        // 98/0 · 118/0,17 · 152/1,75 · 114/0 · 125/0,02 · 116/1,27 · 98/0,1 · 99/0,18)
        let sinir = [(85.0, 0.01), (95.0, 0.3), (235.0, 0.3), (100.0, 0.1), (150.0, 0.1), (150.0, 0.1), (165.0, 0.2), (130.0, 0.25), (125.0, 0.15), (115.0, 0.2)];
        for ((ad, yedek, g), (en_ort, en_giz)) in sen.iter().zip(sinir) {
            let (ort, p95, giz, son) = calistir(120, *yedek, ad.contains("toplu"), g);
            println!("{ad:22}: gecikme ortalama {ort:4.0} ms, %95 {p95:4.0}, son 10 sn {son:4.0}, gizlenen %{giz:.2}");
            assert!(std::env::var("MOKOKO_OLC").is_ok() || ort < en_ort && giz <= en_giz, "{ad}");
        }
    }
}
