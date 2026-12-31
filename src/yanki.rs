//! Yankı engelleme (AEC): hoparlörle konuşurken karşı tarafın kendi sesini duymasını önler.
//!
//! Üç parça:
//! 1. `Esitleyici`: hoparlöre giden sesi mikrofonla aynı zaman çizgisine getirir. Mikrofon ve hoparlör ayrı
//!    cihazlarsa saatleri birbirinden kayar (saatte yüzlerce ms'yi bulabilir); bu kayma sürekli izlenir.
//! 2. Doğrusal süzgeç (`Yanki`): hoparlörden mikrofona giden yolu (gecikme + oda yansımaları) öğrenip yankıyı
//!    çıkarır. Frekans bölgesinde, parçalı blok Kalman süzgeci: ikisi aynı anda konuşurken öğrenme
//!    kendiliğinden yavaşlar, süzgeç bozulmaz.
//! 3. Kalan yankı bastırıcı: süzgecin yakalayamadığını (hoparlör bozulması, uzun yansımalar) bant bant kısar.
//!
//! Kulaklık takılıyken yankı bulunmaz ve ses değiştirilmeden geçer. Eklenen gecikme 2,7 ms'dir.

use realfft::{num_complex::Complex32, ComplexToReal, RealFftPlanner, RealToComplex};
use std::collections::VecDeque;
use std::sync::Arc;

/// Adım (48 kHz'de 10 ms)
pub const ADIM: usize = 480;
const N: usize = ADIM * 2;
/// Frekans sayısı (50 Hz aralıklı)
const K: usize = ADIM + 1;
/// Süzgecin parça sayısı: 20 × 10 ms = 200 ms'lik oda yanıtı
const PARCA: usize = 20;
/// Bastırıcının süzgeç boyu ve gecikmesi
const UZUN: usize = 256;
const GECIKME: usize = UZUN / 2;
/// Bundan sessiz hoparlör sesi yok sayılır (blok enerjisi, ~ -80 dBFS)
const SESSIZ: f32 = 1e-8 * ADIM as f32;
/// Bastırıcının en düşük kazancı (-50 dB)
const EN_AZ: f32 = 0.003;

type C = Complex32;

fn enerji(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

pub(crate) struct Fft {
    ileri: Arc<dyn RealToComplex<f32>>,
    geri: Arc<dyn ComplexToReal<f32>>,
    is_i: Vec<C>,
    is_g: Vec<C>,
}

impl Fft {
    pub(crate) fn new(n: usize) -> Fft {
        let mut p = RealFftPlanner::<f32>::new();
        let (ileri, geri) = (p.plan_fft_forward(n), p.plan_fft_inverse(n));
        Fft { is_i: ileri.make_scratch_vec(), is_g: geri.make_scratch_vec(), ileri, geri }
    }
    /// `x` bozulur.
    pub(crate) fn ileri(&mut self, x: &mut [f32], y: &mut [C]) {
        let _ = self.ileri.process_with_scratch(x, y, &mut self.is_i);
    }
    /// `x` bozulur. Ölçek 1/n uygulanır.
    fn geri(&mut self, x: &mut [C], y: &mut [f32]) {
        self.geri_ham(x, y);
        let k = 1.0 / y.len() as f32;
        y.iter_mut().for_each(|v| *v *= k);
    }
    /// Ölçeksiz ters dönüşüm. `x` bozulur.
    pub(crate) fn geri_ham(&mut self, x: &mut [C], y: &mut [f32]) {
        x[0].im = 0.0;
        x[x.len() - 1].im = 0.0;
        let _ = self.geri.process_with_scratch(x, y, &mut self.is_g);
    }
}

/// Bir hoparlör kanalı (orta ya da yan) için uyarlanan süzgeç.
struct Kanal {
    /// Son PARCA bloğun tayfı (halka; `bas` en yenisi) ve gücü
    x: Vec<C>,
    g: Vec<f32>,
    bas: usize,
    onceki: [f32; ADIM],
    /// Süzgeç ve belirsizliği (Kalman)
    w: Vec<C>,
    p: Vec<f32>,
    /// Kaç bloktur sessiz
    bos: usize,
}

impl Kanal {
    fn new() -> Kanal {
        Kanal {
            x: vec![C::default(); PARCA * K],
            g: vec![0.0; PARCA * K],
            bas: 0,
            onceki: [0.0; ADIM],
            w: vec![C::default(); PARCA * K],
            p: vec![P0; PARCA * K],
            bos: usize::MAX / 2,
        }
    }
    fn sifirla(&mut self) {
        self.w.fill(C::default());
        self.p.fill(P0);
    }
    fn etkin(&self) -> bool {
        self.bos <= PARCA
    }
    fn ekle(&mut self, fft: &mut Fft, x: &[f32; ADIM], t: &mut [f32]) {
        self.bos = if enerji(x) > SESSIZ { 0 } else { self.bos + 1 };
        if !self.etkin() {
            self.onceki = *x;
            return;
        }
        self.bas = (self.bas + PARCA - 1) % PARCA;
        t[..ADIM].copy_from_slice(&self.onceki);
        t[ADIM..].copy_from_slice(x);
        self.onceki = *x;
        let a = self.bas * K;
        fft.ileri(t, &mut self.x[a..a + K]);
        for (g, x) in self.g[a..a + K].iter_mut().zip(&self.x[a..a + K]) {
            *g = x.norm_sqr();
        }
    }
    /// `i`. parçanın (0 = en yeni) halkadaki yeri
    fn yer(&self, i: usize) -> usize {
        (self.bas + i) % PARCA * K
    }
}

/// Başlangıç belirsizliği: yankı yolunun beklenen gücü
const P0: f32 = 0.3;
/// Her adımda dairesel katlanması giderilen parça sayısı (en güçlü olan ilki dışında, sırayla). Hepsini her adımda
/// düzeltmek yankı engellemenin yükünü üçte bir artırıyor ama sonucu değiştirmiyordu (üç odada ölçüldü).
const KISIT: usize = 5;
/// Yolun ne kadar hızlı değişebileceği (1'e yakın = daha kararlı)
const A2: f32 = 0.9990;

/// Kalan yankı bastırıcının bandları (her biri ≥200 Hz).
fn bandlar() -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut a = 0;
    while a < K {
        let en = ((a as f32 * 0.16) as usize).max(4);
        let b = if a + en + en / 2 >= K { K } else { a + en };
        v.push((a, b));
        a = b;
    }
    v
}

/// Bir bandın izlenen değerleri
#[derive(Clone, Copy)]
struct Bant {
    /// Kalan ses, yankı tahmini ve ikisinin çapraz gücü (yumuşatılmış, kısa)
    ee: f32,
    yy: f32,
    /// Uzun ortalamalar (benzerlik için)
    le: f32,
    ly: f32,
    lc: C,
    /// Yankı tahmininin sönerek uzayan kuyruğu
    kuyruk: f32,
    /// Süzgeçten geriye kalan yankının tahmine oranı
    sizinti: f32,
    /// Daha pes bandlardaki yankı: hoparlör bozulması tizde harmonik üretir
    alt: f32,
    /// Kalan ses yankı tahminine ne kadar benziyor (0–1)
    benzer: f32,
    /// Sabit oda gürültüsü
    taban: f32,
    kazanc: f32,
}

impl Bant {
    /// Kalan sesteki yankının en çok ne kadar güçlü olabileceği. `kat`: güvenlik payı, `tutmaz`: bkz. `Yanki::sapma`
    fn yanki(&self, kat: f32, tutmaz: f32) -> f32 {
        (kat * self.sizinti.max(0.002).max(tutmaz) * self.kuyruk + 0.004 * self.alt).max((self.benzer - 0.25).max(0.0) / 0.75 * self.ee)
    }
}

pub struct Yanki {
    fft: Fft,
    orta: Kanal,
    yan: Kanal,
    /// Hoparlör sesi gecikme hattı (Bluetooth hoparlör gibi geç çalan cihazlar için)
    gecmis: [VecDeque<f32>; 2],
    gecikme: usize,
    kestirici: Kestirici,
    psi: Vec<f32>,
    pencere: Vec<f32>,
    bant: Vec<Bant>,
    sinir: Vec<(usize, usize)>,
    e_onceki: [f32; ADIM],
    y_onceki: [f32; ADIM],
    /// Uygulanan bastırma süzgeci (frekans bölgesinde); None = olduğu gibi geçir
    h: Option<Vec<C>>,
    /// Yankının süzgeçle ne kadar azaldığı (dB, uzun ortalama) ve bozulma sayacı
    azalma: f32,
    kullan: bool,
    karisim: f32,
    bozuk: f32,
    /// Süzgecin ne kadar tutmadığı: 0 = yankı tahmini doğru, 1 = oda değişti, tahmin işe yaramıyor
    sapma: f32,
    sap: [f32; 2],
    etkin_say: u32,
    baskin: bool,
    /// Kalan ses, beklenen yankının ne kadar üstünde (log2, bandların ortalaması; yumuşatılmış)
    fazla: f32,
    /// Yakında biri konuşuyor mu (0 = yalnızca yankı var, bastırıcı sert; 1 = konuşuyor, yumuşak)
    yakinda: f32,
    /// Sıradaki kısıtlanacak parça grubunun başı (bkz. `KISIT`)
    sira: usize,
    t: Vec<f32>,
    f1: Vec<C>,
    f2: Vec<C>,
    f3: Vec<C>,
}

impl Yanki {
    pub fn new() -> Yanki {
        let sinir = bandlar();
        Yanki {
            fft: Fft::new(N),
            orta: Kanal::new(),
            yan: Kanal::new(),
            gecmis: [VecDeque::new(), VecDeque::new()],
            gecikme: 0,
            kestirici: Kestirici::new(),
            psi: vec![1e-3; K],
            // Son örneklere ağırlık veren pencere: yankının başlangıcı gecikmeden yakalansın.
            pencere: (0..N)
                .map(|i| {
                    let x = if i < 720 { i as f32 / 720.0 } else { (N - i) as f32 / 240.0 };
                    (x * std::f32::consts::FRAC_PI_2).sin().powi(2)
                })
                .collect(),
            bant: vec![
                Bant { ee: 0.0, yy: 0.0, le: 0.0, ly: 0.0, lc: C::default(), kuyruk: 0.0, sizinti: 1.0, alt: 0.0, benzer: 0.0, taban: 1e9, kazanc: 1.0 };
                sinir.len()
            ],
            sinir,
            e_onceki: [0.0; ADIM],
            y_onceki: [0.0; ADIM],
            h: None,
            azalma: 0.0,
            kullan: false,
            karisim: 0.0,
            bozuk: 0.0,
            sapma: 0.0,
            sap: [0.0; 2],
            etkin_say: 0,
            baskin: false,
            fazla: 0.0,
            yakinda: 0.0,
            sira: 0,
            t: vec![0.0; N],
            f1: vec![C::default(); K],
            f2: vec![C::default(); K],
            f3: vec![C::default(); K],
        }
    }

    /// Şu anki blokta ağırlıklı olarak yankı mı vardı? (Otomatik kazanç bunu konuşma sanmasın.)
    pub fn yanki_baskin(&self) -> bool {
        self.baskin
    }

    /// Hoparlörden ses geliyor ve yankısı duyuluyor mu?
    pub fn calisiyor(&self) -> bool {
        self.kullan
    }

    fn sifirla(&mut self) {
        self.orta.sifirla();
        self.yan.sifirla();
        self.psi.fill(1e-3);
        for b in &mut self.bant {
            b.sizinti = 1.0;
        }
        self.bozuk = 0.0;
    }

    /// `mik` yerinde temizlenir (2,7 ms gecikmeyle). `ref_`: aynı anda hoparlöre giden ses (sol, sağ).
    pub fn isle(&mut self, mik: &mut [f32; ADIM], ref_: &[[f32; ADIM]; 2]) {
        // Orta ve yan kanal: konuşma iki kulakta aynıdır, yan kanal yalnızca stereo yayın sesinde çalışır.
        let mut oy = [[0f32; ADIM]; 2];
        for i in 0..ADIM {
            let (l, r) = (ref_[0][i], ref_[1][i]);
            oy[0][i] = (l + r) * 0.5;
            oy[1][i] = (l - r) * 0.5;
        }
        if let Some(g) = self.kestirici.ekle(mik, &oy[0], self.gecikme) {
            self.gecikme = g;
            self.sifirla();
        }
        for (h, x) in self.gecmis.iter_mut().zip(oy.iter_mut()) {
            h.extend(x.iter());
            let bas = h.len().saturating_sub(self.gecikme + ADIM);
            if h.len() < self.gecikme + ADIM {
                x.fill(0.0);
            } else {
                x.iter_mut().zip(h.range(bas..bas + ADIM)).for_each(|(a, b)| *a = *b);
            }
            let fazla = h.len().saturating_sub(EN_COK_GECIKME + ADIM);
            h.drain(..fazla);
        }
        self.orta.ekle(&mut self.fft, &oy[0], &mut self.t);
        self.yan.ekle(&mut self.fft, &oy[1], &mut self.t);

        let mut y = [0f32; ADIM];
        let mut e = *mik;
        let etkin = self.orta.etkin() || self.yan.etkin();
        if etkin {
            self.suz(mik, &mut y, &mut e);
        }
        // Süzgeç hiçbir şey kazandırmıyorsa (kulaklık) mikrofonu olduğu gibi kullan.
        let hedef = if self.kullan { 1.0 } else { 0.0 };
        if self.karisim != hedef || hedef == 0.0 {
            let k0 = self.karisim;
            self.karisim += (hedef - k0).clamp(-0.5, 0.5);
            for i in 0..ADIM {
                let k = k0 + (self.karisim - k0) * (i as f32 + 1.0) / ADIM as f32;
                e[i] = mik[i] + (e[i] - mik[i]) * k;
            }
        }
        let h = self.bastir(&e, &y, etkin);
        self.uygula(&e, mik, h);
        self.e_onceki = e;
        self.y_onceki = y;
    }

    /// Doğrusal süzgeç: yankı tahmini `y`, kalan `e`; sonra süzgeci güncelle.
    fn suz(&mut self, d: &[f32; ADIM], y: &mut [f32; ADIM], e: &mut [f32; ADIM]) {
        let Yanki { fft, orta, yan, psi, t, f1, f2, f3, sira, .. } = self;
        f1.fill(C::default());
        for k in [&*orta, &*yan].into_iter().filter(|k| k.etkin()) {
            for i in 0..PARCA {
                let a = k.yer(i);
                for ((s, x), w) in f1.iter_mut().zip(&k.x[a..a + K]).zip(&k.w[i * K..(i + 1) * K]) {
                    s.re += x.re * w.re - x.im * w.im;
                    s.im += x.re * w.im + x.im * w.re;
                }
            }
        }
        fft.geri(f1, t);
        y.copy_from_slice(&t[ADIM..]);
        for i in 0..ADIM {
            e[i] = d[i] - y[i];
        }
        let (ed, ee) = (enerji(d), enerji(e));

        t[..ADIM].fill(0.0);
        t[ADIM..].copy_from_slice(e);
        fft.ileri(t, f2);
        // Payda: beklenen hata gücü (belirsizlik × hoparlör gücü) + yakın ses ve gürültü
        let mut payda = [0f32; K];
        for k in [&*orta, &*yan].into_iter().filter(|k| k.etkin()) {
            for i in 0..PARCA {
                let a = k.yer(i);
                for ((s, g), p) in payda.iter_mut().zip(&k.g[a..a + K]).zip(&k.p[i * K..(i + 1) * K]) {
                    *s += 0.5 * g * p;
                }
            }
        }
        for ((s, psi), e) in payda.iter_mut().zip(psi.iter_mut()).zip(f2.iter()) {
            let g = e.norm_sqr();
            *psi = 0.9 * *psi + 0.1 * g;
            *s = 1.0 / (*s + psi.max(g) + 1e-6);
        }
        *sira = (*sira + KISIT) % (PARCA - 1);
        for k in [orta, yan].into_iter().filter(|k| k.etkin()) {
            for i in 0..PARCA {
                let a = k.yer(i);
                let (x, g) = (&k.x[a..a + K], &k.g[a..a + K]);
                let (w, p) = (&mut k.w[i * K..(i + 1) * K], &mut k.p[i * K..(i + 1) * K]);
                for j in 0..K {
                    let mu = p[j] * payda[j];
                    p[j] = A2 * (1.0 - 0.5 * mu * g[j]).max(0.0) * p[j] + (1.0 - A2) * w[j].norm_sqr() + 1e-9;
                    w[j] += C::new(x[j].re * f2[j].re + x[j].im * f2[j].im, x[j].re * f2[j].im - x[j].im * f2[j].re) * mu;
                }
                // Kısıt: her parça yalnızca kendi 10 ms'sini taşısın (dairesel katlanma olmasın).
                if i == 0 || (i + PARCA - 2 - *sira) % (PARCA - 1) < KISIT {
                    f3.copy_from_slice(w);
                    fft.geri(f3, t);
                    t[ADIM..].fill(0.0);
                    fft.ileri(t, w);
                }
            }
        }

        // Süzgeç işe yarıyor mu, yoksa bozuldu mu?
        if enerji(y) > 0.0 && ed > SESSIZ {
            let db = 10.0 * (ed / ee.max(1e-12)).log10();
            self.etkin_say = self.etkin_say.saturating_add(1);
            let hizi = if self.etkin_say < 300 { 0.03 } else { 0.01 };
            self.azalma += hizi * (db.clamp(-3.0, 12.0) - self.azalma);
            self.kullan = self.azalma > if self.kullan { 0.1 } else { 0.25 };
            // Tahmin doğruysa çıkarınca enerji tahminin enerjisi kadar düşer (yakında konuşan olsa da). Düşmüyorsa
            // yol değişmiştir (bilgisayar oynadı, ses düzeyi değişti): süzgeç yetişene dek bastırıcı sertleşsin.
            self.sap[0] += 0.12 * ((ed - ee) - self.sap[0]);
            self.sap[1] += 0.12 * (enerji(y) - self.sap[1]);
            self.sapma = (1.0 - self.sap[0] / self.sap[1].max(1e-9)).clamp(0.0, 1.0);
            self.bozuk = (self.bozuk + if ee > 1.5 * ed { 1.0 } else { -0.5 }).max(0.0);
            if self.bozuk > 15.0 {
                self.sifirla();
            }
        }
    }

    /// Her band için kazancı hesaplayıp süzgece çevirir. None = olduğu gibi geçir.
    fn bastir(&mut self, e: &[f32; ADIM], y: &[f32; ADIM], etkin: bool) -> Option<Vec<C>> {
        let kuyruk_var = self.bant.iter().any(|b| b.kuyruk > 1e-6);
        if !etkin && !kuyruk_var {
            self.baskin = false;
            for b in &mut self.bant {
                b.kazanc = 1.0;
            }
            return None;
        }
        for (onceki, simdi, cikis) in [(&self.e_onceki, e, &mut self.f2), (&self.y_onceki, y, &mut self.f1)] {
            for i in 0..ADIM {
                self.t[i] = onceki[i] * self.pencere[i];
                self.t[ADIM + i] = simdi[i] * self.pencere[ADIM + i];
            }
            self.fft.ileri(&mut self.t, cikis);
        }
        let tutmaz = ((self.sapma - 0.3) / 0.7).max(0.0);
        let mut alt = 0.0;
        let (mut yakin, mut fazla, mut say) = (0f32, 0f32, 0f32);
        let (mut benzer, mut yankili) = (0f32, 0f32);
        for (b, &(a, z)) in self.bant.iter_mut().zip(&self.sinir) {
            let (mut ee, mut yy, mut c) = (1e-9f32, 0f32, C::default());
            for (e, y) in self.f2[a..z].iter().zip(&self.f1[a..z]) {
                ee += e.norm_sqr();
                yy += y.norm_sqr();
                c += e * y.conj();
            }
            b.ee = ee.max(0.5 * b.ee + 0.5 * ee);
            b.yy = yy.max(0.5 * b.yy + 0.5 * yy);
            b.le += 0.1 * (ee - b.le);
            b.ly += 0.1 * (yy - b.ly);
            b.lc += (c - b.lc) * 0.1;
            b.kuyruk = b.yy.max(b.kuyruk * 0.78); // ~ -1,1 dB / 10 ms
            b.taban = if ee < b.taban { b.taban.min(1e6) * 0.8 + ee * 0.2 } else { b.taban * 1.002 };
            // Sızıntı: yalnız yankı varken oranın ortalaması izlenir. Yakında konuşan varken oran yükselir; o zaman
            // yalnızca aşağı iner.
            if b.yy > 4.0 * b.taban && etkin {
                let oran = ((ee - b.taban).max(0.0) / b.yy).min(1.0);
                if oran < b.sizinti {
                    b.sizinti += 0.1 * (oran - b.sizinti);
                } else if self.baskin {
                    b.sizinti += 0.003 * (oran - b.sizinti);
                }
            }
            b.benzer = (b.lc.norm_sqr() / (b.le * b.ly + 1e-12)).min(1.0);
            b.alt = alt;
            alt = 0.8 * alt + b.kuyruk;
            // 300–4000 Hz'de (her band eşit ağırlıklı) yankıyla açıklanamayan pay ve kalan sesin beklenen yankıya oranı
            if a >= 6 && a < 80 {
                if b.ee > 4.0 * b.taban {
                    yakin += (1.0 - b.yanki(6.0, tutmaz) / b.ee).max(EN_AZ);
                    fazla += (b.ee / (b.sizinti.max(0.002).max(tutmaz) * b.kuyruk + 0.0007 * b.alt + b.taban)).log2().clamp(0.0, 8.0);
                    say += 1.0;
                }
                if b.yy > 4.0 * b.taban {
                    benzer += b.benzer;
                    yankili += 1.0;
                }
            }
        }
        // Yakında konuşan var mı? Yalnız yankı varken kalan ses beklenenin üstüne çıkmaz. Çıkıyorsa ve yankı tahminine
        // benzemiyorsa o konuşan yakındadır (telefon yer değiştirdiğinde de çıkar, ama kalan ses tahmine benzer).
        self.fazla += 0.4 * (if say > 0.0 { fazla / say } else { 0.0 } - self.fazla);
        let (benzer, esik) = (benzer / yankili.max(1.0), 0.15 - 0.07 * self.sapma);
        let hedef = ((self.fazla - 0.5) / 0.7).clamp(0.0, 1.0) * (1.0 - (benzer - esik) / 0.08).clamp(0.0, 1.0);
        self.yakinda = hedef.max(self.yakinda - if benzer > esik { 0.3 } else { 0.02 }); // hece aralarında yarım saniye sürer
        if self.sapma > 0.5 && benzer > 0.08 {
            self.bant.iter_mut().for_each(|b| b.sizinti = b.sizinti.max(0.3)); // yol değişti; gerçek orana hızla iner
        }
        for b in &mut self.bant {
            let g = (1.0 - b.yanki(6.0 - 4.5 * self.yakinda, tutmaz * (1.0 - self.yakinda)) / b.ee).max(EN_AZ);
            b.kazanc = if g < b.kazanc { g } else { b.kazanc + 0.6 * (g - b.kazanc) };
        }
        // Yakında konuşan yoksa (seslerin çoğu yankıyla açıklanıyorsa) bütün bandları birlikte kıs: tek tük
        // bandlardan sızan parçalar "kuş cıvıltısı" gibi duyulur.
        let pay = if say > 0.0 { yakin / say } else { 1.0 };
        self.baskin = self.kullan && pay < 0.15;
        let ek = if self.kullan { ((pay - 0.1) / 0.4).clamp(EN_AZ, 1.0).max(self.yakinda) } else { 1.0 };
        if !self.kullan {
            self.bant.iter_mut().for_each(|b| b.kazanc = 1.0);
        }
        if ek > 0.98 && self.bant.iter().all(|b| b.kazanc > 0.98) {
            return None;
        }
        // Band kazançlarını frekanslara yay, kısa ve doğrusal evreli süzgece çevir.
        let orta = |i: usize| (self.sinir[i].0 + self.sinir[i].1) as f32 * 0.5;
        let son = self.bant.len() - 1;
        let mut i = 0;
        for k in 0..K {
            while i < son && orta(i + 1) <= k as f32 {
                i += 1;
            }
            let kz = |i: usize| {
                let b = &self.bant[i];
                // Odanın sabit gürültüsünün altına inme (ses "delinmesin").
                (b.kazanc * ek).max((b.taban / b.ee).min(1.0).sqrt() * 0.7).max(EN_AZ)
            };
            let g = if k as f32 <= orta(0) || i == son {
                kz(i)
            } else {
                let o = (k as f32 - orta(i)) / (orta(i + 1) - orta(i));
                kz(i) * (1.0 - o) + kz(i + 1) * o
            };
            self.f3[k] = C::new(g, 0.0);
        }
        self.fft.geri(&mut self.f3, &mut self.t);
        let mut s = vec![0f32; N];
        for j in 0..UZUN {
            let w = (std::f32::consts::PI * j as f32 / UZUN as f32).sin().powi(2);
            s[j] = self.t[(N + j - GECIKME) % N] * w;
        }
        let mut h = vec![C::default(); K];
        self.fft.ileri(&mut s, &mut h);
        Some(h)
    }

    /// Süzgeci uygular; eskisinden yenisine blok boyunca yumuşak geçer.
    fn uygula(&mut self, e: &[f32; ADIM], cikis: &mut [f32; ADIM], yeni: Option<Vec<C>>) {
        let mut duz = [0f32; ADIM];
        duz[..GECIKME].copy_from_slice(&self.e_onceki[ADIM - GECIKME..]);
        duz[GECIKME..].copy_from_slice(&e[..ADIM - GECIKME]);
        if self.h.is_none() && yeni.is_none() {
            *cikis = duz;
            return;
        }
        self.t[..ADIM].copy_from_slice(&self.e_onceki);
        self.t[ADIM..].copy_from_slice(e);
        self.fft.ileri(&mut self.t, &mut self.f1);
        let mut gecir = |h: &Option<Vec<C>>| {
            let Some(h) = h else { return duz };
            for ((o, x), h) in self.f2.iter_mut().zip(&self.f1).zip(h) {
                *o = x * h;
            }
            self.fft.geri(&mut self.f2, &mut self.t);
            let mut y = [0f32; ADIM];
            y.copy_from_slice(&self.t[ADIM..]);
            y
        };
        let (a, b) = (gecir(&self.h), gecir(&yeni));
        for i in 0..ADIM {
            let k = (i as f32 + 1.0) / ADIM as f32;
            cikis[i] = a[i] + (b[i] - a[i]) * k;
        }
        self.h = yeni;
    }
}

/// En çok telafi edilen hoparlör gecikmesi (0,5 sn)
const EN_COK_GECIKME: usize = 24_000;
/// Gecikme kestiricinin çalıştığı hız ve blok boyu (0,5 sn)
const KH: usize = 8_000;
const KB: usize = 4_096;

/// Hoparlör sesinin mikrofona kaç ms sonra geldiğini bulur (beyazlatılmış çapraz ilinti).
struct Kestirici {
    rs: [crate::resample::Resampler; 2],
    mik: Vec<f32>,
    hop: Vec<f32>,
    yeni: usize,
    /// Hoparlör kaç örnektir (48 kHz) sessiz
    bos: usize,
    fft: Fft,
    g: Vec<C>,
    aday: Option<usize>,
}

impl Kestirici {
    fn new() -> Kestirici {
        let rs = || crate::resample::Resampler::new(48_000, KH as u32);
        Kestirici {
            rs: [rs(), rs()],
            mik: vec![0.0; KB],
            hop: vec![0.0; 2 * KB],
            yeni: 0,
            bos: 0,
            fft: Fft::new(2 * KB),
            g: vec![C::default(); KB + 1],
            aday: None,
        }
    }

    /// Gecikme hattı değişmeliyse yeni değerini (48 kHz örnek) döndürür.
    fn ekle(&mut self, mik: &[f32], hop: &[f32], simdiki: usize) -> Option<usize> {
        // Hoparlör ölçüm penceresi boyunca sustuysa ölçülecek yankı da yok: hız çevirmek boşuna.
        let bosta = self.bos > 2 * KB * (48_000 / KH);
        self.bos = if enerji(hop) > SESSIZ { 0 } else { self.bos + hop.len() };
        if self.bos > 2 * KB * (48_000 / KH) {
            if !bosta {
                for (x, n) in [(&mut self.mik, KB), (&mut self.hop, 2 * KB)] {
                    x.clear();
                    x.resize(n, 0.0);
                }
                (self.yeni, self.aday) = (0, None);
            }
            return None;
        }
        let n = self.mik.len();
        self.rs[0].process(mik, &mut self.mik);
        self.rs[1].process(hop, &mut self.hop);
        self.yeni += self.mik.len() - n;
        if self.yeni < KB {
            return None;
        }
        self.yeni = 0;
        self.mik.drain(..self.mik.len() - KB);
        self.hop.drain(..self.hop.len() - 2 * KB);
        if enerji(&self.hop[KB..]) < 1e-6 * KB as f32 || enerji(&self.mik) < 1e-9 * KB as f32 {
            return None;
        }
        let mut t = vec![0f32; 2 * KB];
        t[KB..].copy_from_slice(&self.mik);
        let (mut m, mut h) = (vec![C::default(); KB + 1], vec![C::default(); KB + 1]);
        self.fft.ileri(&mut t, &mut m);
        t.copy_from_slice(&self.hop);
        self.fft.ileri(&mut t, &mut h);
        for ((g, m), h) in self.g.iter_mut().zip(&m).zip(&h) {
            let c = m * h.conj();
            *g = *g * 0.7 + c * (0.3 / (c.norm() + 1e-9));
        }
        let mut c = self.g.clone();
        self.fft.geri(&mut c, &mut t);
        let (yer, tepe) = t[..KB].iter().enumerate().map(|(i, v)| (i, v.abs())).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        let ort = (enerji(&t[..KB]) / KB as f32).sqrt();
        if tepe < 7.0 * ort {
            self.aday = None;
            return None;
        }
        let onceki = self.aday.replace(yer);
        if onceki.is_none_or(|o| o.abs_diff(yer) > KH / 500) {
            return None; // iki ölçüm üst üste aynı yeri göstermeli
        }
        let var = yer * (48_000 / KH);
        // Tepe süzgecin ilk 3–120 ms'sindeyse yerinde; değilse 20 ms'ye getir.
        let icinde = var as isize - simdiki as isize;
        if (144..5760).contains(&icinde) || (simdiki == 0 && icinde < 144) {
            return None;
        }
        Some(var.saturating_sub(960).min(EN_COK_GECIKME))
    }
}

/// Bir ses cihazı geri çağırması: (ne zaman, kaç örnek). Cihazın saatini ölçmek için.
pub type Damga = (std::time::Instant, u32);

/// Bir cihazın saati: gelen örnek sayısına karşı zaman. Pencere ortancası alınır, tekil takılmalar etkilemez.
struct Saat {
    cons: ringbuf::HeapCons<Damga>,
    hiz: f64,
    say: u64,
    t0: std::time::Instant,
    faz: Vec<f64>,
}

impl Saat {
    /// Yeni damgaları al; faz = varış zamanı − cihazın saati (48 kHz örnek).
    fn oku(&mut self) {
        use ringbuf::traits::Consumer;
        while let Some((t, n)) = self.cons.try_pop() {
            self.say += n as u64;
            let t = if t >= self.t0 { (t - self.t0).as_secs_f64() } else { -(self.t0 - t).as_secs_f64() };
            self.faz.push((t - self.say as f64 / self.hiz) * 48_000.0);
        }
    }
    fn ortanca(&mut self) -> f64 {
        let m = self.faz.len() / 2;
        let v = *self.faz.select_nth_unstable_by(m, f64::total_cmp).1;
        self.faz.clear();
        v
    }
}

/// Hoparlör sesini mikrofonla aynı zaman çizgisine getirir.
pub struct Esitleyici {
    cons: ringbuf::HeapCons<f32>,
    rs: [crate::resample::Resampler; 2],
    buf: [Vec<f32>; 2],
    /// `buf[0]`ın hoparlör sesindeki yeri ve alınan mikrofon örneği sayısı (48 kHz)
    bas: u64,
    mik_yer: u64,
    /// Sıradaki mikrofon örneğine karşılık gelen hoparlör örneği (kesirli)
    pos: f64,
    hiz: f64,
    mik: Saat,
    hop: Saat,
    /// Kayma kestirimi: örnek/örnek, son ölçüm zamanı ve ölçüm sayısı
    kayma: f64,
    fark: f64,
    son: f64,
    olcum: u32,
    aykiri: u32,
    t: Vec<f32>,
    /// Bir kanalın örnekleri (her çağrıda yeniden ayrılmasın)
    kanal: Vec<f32>,
}

/// Hoparlör sesi bu kadar geriden okunur: geri çağırmalar sırayla gelmese de örnek hep hazır olsun (12 ms).
const MARJ: f64 = 576.0;
/// Saat ölçüm penceresi: 1 sn (örnek)
const OLCUM: u64 = 48_000;

impl Esitleyici {
    /// `cons`: hoparlöre gerçekten verilen stereo örnekler (sol, sağ…). `*_damga`: iki cihazın geri çağırma
    /// zamanları. Hızlar cihazların örnekleme hızlarıdır.
    pub fn new(
        cons: ringbuf::HeapCons<f32>,
        hop_damga: ringbuf::HeapCons<Damga>,
        hop_hiz: u32,
        mik_damga: ringbuf::HeapCons<Damga>,
        mik_hiz: u32,
    ) -> Esitleyici {
        let rs = || crate::resample::Resampler::new(hop_hiz, 48_000);
        let t0 = std::time::Instant::now();
        let saat = |cons, hiz: u32| Saat { cons, hiz: hiz as f64, say: 0, t0, faz: Vec::new() };
        Esitleyici {
            cons,
            rs: [rs(), rs()],
            buf: [vec![], vec![]],
            bas: 0,
            mik_yer: 0,
            pos: 0.0,
            hiz: 1.0,
            mik: saat(mik_damga, mik_hiz),
            hop: saat(hop_damga, hop_hiz),
            kayma: 0.0,
            fark: 0.0,
            son: 0.0,
            olcum: 0,
            aykiri: 0,
            t: vec![0.0; 8192],
            kanal: Vec::with_capacity(4096),
        }
    }

    /// Cihaz yeniden açıldı, örnekleme hızı değişmiş olabilir. (Yer kayması sonraki ölçümlerde kendiliğinden bulunur.)
    pub fn hizlar(&mut self, hop_hiz: u32, mik_hiz: u32) {
        if self.hop.hiz != hop_hiz as f64 {
            self.rs = std::array::from_fn(|_| crate::resample::Resampler::new(hop_hiz, 48_000));
        }
        for (s, h) in [(&mut self.hop, hop_hiz), (&mut self.mik, mik_hiz)] {
            // Saat, örnek sayısını hıza böler: geçmişi yeni hıza çevir.
            s.say = (s.say as f64 * h as f64 / s.hiz) as u64;
            s.hiz = h as f64;
        }
    }

    /// Mikrofon bir süre kapalıydı: birikmiş hoparlör sesi atılır, iki cihazın yeri baştan ölçülür.
    pub fn yeniden(&mut self) {
        use ringbuf::traits::Consumer;
        self.cons.clear();
        self.buf.iter_mut().for_each(|b| b.clear());
        let t0 = std::time::Instant::now();
        for s in [&mut self.mik, &mut self.hop] {
            s.cons.clear();
            s.faz.clear();
            (s.say, s.t0) = (0, t0);
        }
        (self.bas, self.mik_yer, self.pos, self.hiz) = (0, 0, 0.0, 1.0);
        (self.kayma, self.fark, self.son, self.olcum, self.aykiri) = (0.0, 0.0, 0.0, 0, 0);
    }

    /// İki cihazın birbirine göre yeri ölçüldü mü?
    pub fn belli(&self) -> bool {
        self.olcum > 0
    }

    /// Sıradaki 10 ms'lik mikrofon bloğuyla aynı anda çalınan ses.
    pub fn al(&mut self, cikis: &mut [[f32; ADIM]; 2]) {
        use ringbuf::traits::Consumer;
        loop {
            let k = self.cons.pop_slice(&mut self.t) / 2 * 2;
            if k == 0 {
                break;
            }
            for c in 0..2 {
                self.kanal.clear();
                self.kanal.extend(self.t[c..k].iter().step_by(2));
                self.rs[c].process(&self.kanal, &mut self.buf[c]);
            }
        }
        self.mik.oku();
        self.hop.oku();
        // İlk ölçüm çabuk (0,2 sn), sonrakiler saniyede bir
        let sure = if self.olcum == 0 { OLCUM / 5 } else { OLCUM };
        if self.mik_yer as f64 - self.son >= sure as f64 && self.mik.faz.len() > 5 && self.hop.faz.len() > 5 {
            let f = self.mik.ortanca() - self.hop.ortanca() - MARJ;
            self.olc(f);
        }

        let n = self.buf[0].len();
        for i in 0..ADIM {
            let p = self.pos - self.bas as f64;
            let j = p.max(1.0) as usize;
            let f = (p - j as f64) as f32;
            for (c, o) in cikis.iter_mut().enumerate() {
                o[i] = if p >= 1.0 && j + 2 < n {
                    // 4 noktalı (Catmull-Rom) ara değer
                    let [a, b, d, e] = [self.buf[c][j - 1], self.buf[c][j], self.buf[c][j + 1], self.buf[c][j + 2]];
                    b + 0.5 * f * (d - a + f * (2.0 * a - 5.0 * b + 4.0 * d - e + f * (3.0 * (b - d) + e - a)))
                } else {
                    0.0
                };
            }
            self.pos += self.hiz;
        }
        self.mik_yer += ADIM as u64;
        // Okunanı at; hoparlör sesi hiç okunmuyorsa bile en çok 1 sn tut.
        let at = ((self.pos - self.bas as f64) as isize - 4).max(n as isize - 48_000).clamp(0, n as isize) as usize;
        if at > 4800 {
            self.buf.iter_mut().for_each(|b| drop(b.drain(..at)));
            self.bas += at as u64;
        }
    }

    /// Yeni ölçüm: hoparlör yeri − mikrofon yeri (örnek). Büyüyen bellekli alfa-beta süzgeci: ölçümler
    /// biriktikçe düzeltmeler küçülür, böylece eşitleme yankı süzgecini rahatsız etmez.
    fn olc(&mut self, f: f64) {
        let dt = self.mik_yer as f64 - self.son;
        self.son = self.mik_yer as f64;
        let beklenen = self.fark + self.kayma * dt;
        let sapma = f - beklenen;
        if self.olcum == 0 || (sapma.abs() > 240.0 && self.aykiri >= 2) {
            // İlk ölçüm ya da cihaz takıldı/yeniden başladı: doğrudan yeni yere git.
            self.fark = f;
            self.pos = self.mik_yer as f64 + f;
            self.kayma = if self.olcum == 0 { 0.0 } else { self.kayma };
            self.olcum = 1;
            self.aykiri = 0;
            self.hiz = 1.0 + self.kayma;
            return;
        }
        if sapma.abs() > 240.0 {
            self.aykiri += 1;
            self.fark = beklenen;
            return;
        }
        self.aykiri = 0;
        self.olcum = (self.olcum + 1).min(120);
        let k = self.olcum as f64;
        self.fark = beklenen + 2.0 * (2.0 * k - 1.0) / (k * (k + 1.0)) * sapma;
        if k > 4.0 {
            self.kayma = (self.kayma + 6.0 / (k * (k + 1.0)) * sapma / dt).clamp(-1e-3, 1e-3);
        }
        // Yer farkını bir sonraki ölçüme kadar yayarak kapat.
        let hata = self.mik_yer as f64 + self.fark - self.pos;
        self.hiz = 1.0 + self.kayma + (hata / OLCUM as f64).clamp(-5e-3, 5e-3);
    }

    /// Ölçülen saat kayması (milyonda)
    #[cfg(test)]
    fn kayma_ppm(&self) -> f64 {
        self.kayma * 1e6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Konuşma benzeri: kesik kesik, geniş bandlı gürültü
    fn ses(n: usize, tohum: u32, hz: f32) -> Vec<f32> {
        let (mut s, mut lp) = (tohum, 0f32);
        (0..n)
            .map(|i| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                lp += 0.2 * (s as f32 / u32::MAX as f32 * 2.0 - 1.0 - lp);
                0.4 * lp * (i as f32 / 48_000.0 * std::f32::consts::TAU * hz).sin().max(0.0)
            })
            .collect()
    }

    fn calistir(mik: &[f32], hop: &[f32]) -> (Vec<f32>, Yanki) {
        let mut y = Yanki::new();
        let mut cikis = Vec::new();
        for (m, h) in mik.chunks_exact(ADIM).zip(hop.chunks_exact(ADIM)) {
            let mut m: [f32; ADIM] = m.try_into().unwrap();
            let h: [f32; ADIM] = h.try_into().unwrap();
            y.isle(&mut m, &[h, h]);
            cikis.extend_from_slice(&m);
        }
        (cikis, y)
    }

    /// 30 ms gecikme ve birkaç yansıma
    fn oda(x: &[f32], gecikme: usize) -> Vec<f32> {
        (0..x.len())
            .map(|i| [(0, 0.5f32), (211, -0.2), (733, 0.15), (2900, 0.1)].iter().map(|(d, g)| if i >= gecikme + d { g * x[i - gecikme - d] } else { 0.0 }).sum())
            .collect()
    }

    /// Kulaklık: yankı yok, ses (2,7 ms gecikme dışında) birebir aynı kalmalı.
    #[test]
    fn kulaklikta_dokunmaz() {
        let n = 48_000 * 8;
        let (yakin, uzak) = (ses(n, 1, 1.3), ses(n, 2, 2.1));
        let (c, y) = calistir(&yakin, &uzak);
        assert!(!y.calisiyor());
        for i in GECIKME..n {
            assert!((c[i] - yakin[i - GECIKME]).abs() < 1e-6, "{i}");
        }
    }

    /// Yakın (30 ms) ve geç çalan (Bluetooth, 250 ms) hoparlör: yankı silinmeli, yakındaki konuşma kalmalı.
    #[test]
    fn yanki_silinir_konusma_kalir() {
        for gecikme in [1440, 12_000] {
            let n = 48_000 * 12;
            let uzak = ses(n, 2, 2.1);
            let yanki = oda(&uzak, gecikme);
            let mut yakin = ses(n, 1, 1.3);
            yakin[..48_000 * 8].fill(0.0);
            let mik: Vec<f32> = yanki.iter().zip(&yakin).map(|(a, b)| a + b).collect();
            let (c, _) = calistir(&mik, &uzak);
            let (a, b) = (48_000 * 5, 48_000 * 8);
            let db = 10.0 * (enerji(&c[a..b]) / enerji(&mik[a..b])).log10();
            let son = &c[b + GECIKME..];
            let fark: f32 = son.iter().zip(&yakin[b..]).map(|(a, b)| (a - b) * (a - b)).sum();
            let snr = 10.0 * (enerji(&yakin[b..]) / fark).log10();
            println!("gecikme {} ms: yalnız yankı {db:.1} dB, ikisi birden konuşurken SNR {snr:.1} dB", gecikme / 48);
            assert!(db < -30.0);
            assert!(snr > 8.0);
        }
    }

    /// İkisi birden konuşurken yakındakinin sesi, yankı ondan güçlü ve hoparlör bozuk çalsa da yutulmamalı; susunca yankı
    /// yine silinmeli.
    #[test]
    fn yakindaki_yutulmaz() {
        let n = 48_000 * 20;
        let uzak = ses(n, 2, 2.1);
        let bozuk: Vec<f32> = uzak.iter().map(|x| 0.5 * x + 0.5 * (6.0 * x).tanh() / 3.0).collect();
        let yanki = oda(&bozuk, 1440);
        let mut yakin: Vec<f32> = ses(n, 1, 1.3).iter().map(|x| 0.15 * x).collect();
        // 8. saniyeden sonra 2 sn konuşur, 2 sn susar
        yakin.iter_mut().enumerate().filter(|(i, _)| i / 96_000 < 4 || i / 96_000 % 2 == 1).for_each(|(_, x)| *x = 0.0);
        let mik: Vec<f32> = yanki.iter().zip(&yakin).map(|(a, b)| a + b).collect();
        let (c, _) = calistir(&mik, &uzak);
        let (mut ses, mut yutulan, mut sus) = (0, 0, [0f32; 2]);
        for i in (96_000 * 4..n - ADIM - GECIKME).step_by(ADIM) {
            let (y, c) = (enerji(&yakin[i..i + ADIM]), enerji(&c[i + GECIKME..i + GECIKME + ADIM]));
            if y > 1e-4 * ADIM as f32 {
                ses += 1;
                yutulan += (c < 0.03 * y) as u32; // 15 dB'den çok kısılmış
            } else if i / 96_000 % 2 == 1 {
                sus = [sus[0] + c, sus[1] + enerji(&mik[i..i + ADIM])];
            }
        }
        let (pay, db) = (yutulan as f32 / ses as f32, 10.0 * (sus[0] / sus[1]).log10());
        println!("yutulan {:.0}% ({ses} parça), susunca yankı {db:.1} dB, güç farkı {:.1} dB", pay * 100.0, 10.0 * (enerji(&yanki) / enerji(&yakin)).log10());
        assert!(ses > 50 && pay < 0.1 && db < -30.0); // yumuşamadan önce %37'si yutuluyordu
    }

    /// Gerçek ses kartı: 30 sn boyunca (hoparlöre sessizlik verilir, mikrofon verisi atılır) iki cihazın saat farkı
    /// ve eşitlemenin kararlılığı. `cargo test --release gercek_cihaz_saati -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_cihaz_saati() {
        use crate::audio;
        use ringbuf::traits::{Consumer, Observer, Producer, Split};
        let (ip, mut ic) = ringbuf::HeapRb::<f32>::new(192_000).split();
        let (mut op, oc) = ringbuf::HeapRb::<f32>::new(384_000).split();
        let (rp, rc) = ringbuf::HeapRb::<f32>::new(384_000).split();
        let (mp, mc) = ringbuf::HeapRb::<Damga>::new(1024).split();
        let (hp, hc) = ringbuf::HeapRb::<Damga>::new(1024).split();
        let zil: Arc<audio::Zil> = Default::default();
        let giris = audio::uc(audio::Giris { ses: ip, damga: Some(mp), zil: zil.clone() });
        let cikis = audio::uc(audio::Cikis { ses: oc, dinleme: Some(audio::Dinleme { ses: rp, damga: hp }), zil: Default::default() });
        let (is, ih, _) = audio::start_input(None, giris, Default::default()).unwrap();
        let (os, oh, _) = audio::start_output(None, cikis, Default::default()).unwrap();
        is.play().unwrap();
        os.play().unwrap();
        let mut es = Esitleyici::new(rc, hc, oh, mc, ih);
        let mut r = [[0f32; ADIM]; 2];
        let (mut kalan, mut sifir, mut t) = (0usize, 0, vec![0f32; 4096]);
        let (mut onceki, mut atlama) = (0.0, 0);
        let kare = (960 * ih / 48_000) as usize;
        for i in 0..1500 {
            op.push_slice(&[0.0; 1920]);
            // Motordaki gibi: 20 ms birikince hemen işle
            while ic.occupied_len() < kare {
                zil.bekle(kare, || ic.occupied_len() >= kare);
            }
            let n = ic.pop_slice(&mut t);
            kalan += (n as u64 * 48_000 / ih as u64) as usize;
            while kalan >= ADIM {
                kalan -= ADIM;
                es.al(&mut r);
                let hazir = es.bas as f64 + es.buf[0].len() as f64 - es.pos;
                sifir += (es.olcum > 1 && hazir < 2.0) as u32;
            }
            if es.olcum < onceki as u32 {
                atlama += 1;
            }
            onceki = es.olcum as f64;
            if i % 250 == 249 {
                println!(
                    "{} sn: mikrofon {ih}, hoparlör {oh} Hz, fark {:.0} örnek, kayma {:.1} ppm, yeniden hizalama {atlama}, yetişmeyen blok {sifir}",
                    (i + 1) / 50,
                    es.fark,
                    es.kayma_ppm()
                );
            }
        }
        assert!(sifir < 5 && atlama < 2);
    }

    /// Hoparlörün saati mikrofonunkinden 150 ppm hızlı, geri çağırmalar titrek: eşitleme kaymayı bulmalı.
    #[test]
    fn saat_kaymasi_izlenir() {
        use ringbuf::traits::{Producer, Split};
        let (mut p, c) = ringbuf::HeapRb::<f32>::new(96_000).split();
        let (mut pm, cm) = ringbuf::HeapRb::<Damga>::new(1024).split();
        let (mut ph, ch) = ringbuf::HeapRb::<Damga>::new(1024).split();
        let mut es = Esitleyici::new(c, ch, 48_000, cm, 48_000);
        let t0 = std::time::Instant::now();
        let an = |s: f64| t0 + std::time::Duration::from_secs_f64(s);
        let (oran, mut k, mut s) = (1.00015, 0u64, 5u32);
        let mut titre = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            if s % 20 == 0 { 0.004 } else { (s % 100) as f64 * 3e-6 }
        };
        let mut r = [[0f32; ADIM]; 2];
        let mut enk = 0f64;
        for i in 0..6000u64 {
            let tm = (i + 1) as f64 * 0.01;
            while (k + 1) as f64 * 0.01 / oran + 0.003 < tm {
                // Hoparlörden örnek numarasını (düşük frekanslı testere) çal: okunan yeri ölçebilelim
                for j in 0..ADIM as u64 {
                    let v = ((k * ADIM as u64 + j) % 48_000) as f32;
                    let _ = (p.try_push(v), p.try_push(v));
                }
                k += 1;
                let _ = ph.try_push((an(k as f64 * 0.01 / oran + 0.003 + titre()), ADIM as u32));
            }
            let _ = pm.try_push((an(tm + titre()), ADIM as u32));
            es.al(&mut r);
            // (testerenin başa döndüğü yerde ara değer anlamsız)
            if i > 3000 && (10.0..47_900.0).contains(&r[0][0]) {
                // Mikrofonun i. bloğu sırasında çalınan gerçek yer (sabit bir fark dışında)
                let gercek = i as f64 * 480.0 * oran;
                let hata = (r[0][0] as f64 - gercek + 24_000.0).rem_euclid(48_000.0) - 24_000.0;
                enk = enk.max((hata + MARJ + 144.0).abs());
            }
        }
        println!("bulunan kayma {:.1} ppm, en büyük yer hatası {enk:.1} örnek", es.kayma_ppm());
        assert!((es.kayma_ppm() - 150.0).abs() < 10.0);
        assert!(enk < 48.0);
    }
}
