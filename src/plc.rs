//! Paket kaybı gizleme (PLC) — perde (pitch) periyodu tekrarı.
//!
//! Kayıp bir kare için son çalınan sesin perde periyodu bulunur ve tekrarlanır.
//! Kayıp uzadıkça ses yumuşakça kısılır. Gerçek ses geri geldiğinde kısa bir
//! çapraz geçiş (crossfade) yapılır. Böylece sinyalde ani sıçrama (tık/patlama) olmaz.
//!
//! (unsafe-libopus'taki yerleşik PLC/FEC hatalı çıktı ürettiği için kendi
//! gizleyicimizi kullanıyoruz.)

use crate::codec::FRAME;

const HIST: usize = 2048; // ~43 ms geçmiş
const MIN_P: usize = 96; // 500 Hz
const MAX_P: usize = 720; // 66 Hz
const WIN: usize = 480; // korelasyon penceresi (10 ms)
const XFADE: usize = 240; // 5 ms geçiş

pub struct Concealer {
    hist: Vec<f32>,
    /// Ardışık gizlenen örnek sayısı (0 = kayıp yok)
    lost_samples: usize,
    period: usize,
    pos: usize,
    cycle: Vec<f32>,
    voiced: bool,
    /// Kayıptan önceki ses çok düzenliyse (uzayan bir ünlü gibi) geri dönen sesin tepe sınırı, değilse sonsuz
    sinir: f32,
    offset: f32,
    offset_len: usize,
}

impl Concealer {
    pub fn new() -> Self {
        Concealer {
            hist: vec![0.0; HIST],
            lost_samples: 0,
            period: MIN_P,
            pos: 0,
            cycle: Vec::new(),
            voiced: false,
            sinir: f32::INFINITY,
            offset: 0.0,
            offset_len: 0,
        }
    }

    fn push_hist(&mut self, s: &[f32]) {
        if s.len() >= HIST {
            self.hist.copy_from_slice(&s[s.len() - HIST..]);
        } else {
            self.hist.drain(..s.len());
            self.hist.extend_from_slice(s);
        }
    }

    /// Normal çözülmüş kare: gerekirse gizlemeden yumuşak geçiş yapar, geçmişe ekler.
    pub fn good(&mut self, frame: &mut [f32]) {
        if self.lost_samples > 0 {
            let n = XFADE.min(frame.len());
            for i in 0..n {
                let w = (i as f32 + 0.5) / n as f32;
                let c = self.next_sample();
                frame[i] = frame[i] * w + c * (1.0 - w);
            }
            self.lost_samples = 0;
        }
        self.push_hist(frame);
    }

    /// Sonraki iyi kareden önce araya kare atlandı: bir sonraki `good` çağrısı
    /// eski sesin devamından yeni sese yumuşak geçiş yapsın.
    pub fn discontinuity(&mut self) {
        if self.lost_samples == 0 {
            self.start();
            self.lost_samples = 1;
        }
    }

    /// Kayıptan sonraki ilk karenin tepesi en çok ne olabilir (sınır yoksa sonsuz). Çok düzenli bir sesin düzeyi
    /// bir karede katlanmaz; değişken seste ise yeni bir hece başlıyor olabilir, ona karışılmaz.
    pub fn sinir(&self) -> f32 {
        if self.lost_samples > 0 { self.sinir } else { f32::INFINITY }
    }

    /// Sessizlik (oynatma başlamadı / bağlantı yok).
    pub fn silence(&mut self, frame: &mut [f32]) {
        frame.fill(0.0);
        self.lost_samples = 0;
        self.push_hist(frame);
    }

    /// Kayıp kare: tahmini sesle doldurur.
    pub fn conceal(&mut self, frame: &mut [f32]) {
        if self.lost_samples == 0 {
            self.start();
        }
        for x in frame.iter_mut().take(FRAME) {
            *x = self.next_sample();
        }
        // Geçmişi güncelle ki ardışık kayıplarda ve geri dönüşte süreklilik olsun.
        let f: Vec<f32> = frame.to_vec();
        self.push_hist(&f);
    }

    fn start(&mut self) {
        let h = &self.hist;
        let n = h.len();
        let energy: f32 = h[n - WIN..].iter().map(|x| x * x).sum();

        // Normalize edilmiş otokorelasyon ile perde periyodu bul.
        let (mut best_p, mut best_c) = (MIN_P, -1.0f32);
        if energy > 1e-7 {
            for p in MIN_P..=MAX_P {
                let a = &h[n - WIN..];
                let b = &h[n - WIN - p..n - p];
                let mut xy = 0.0;
                let mut yy = 1e-9;
                for (x, y) in a.iter().zip(b) {
                    xy += x * y;
                    yy += y * y;
                }
                let c = xy / (energy * yy).sqrt();
                if c > best_c {
                    best_c = c;
                    best_p = p;
                }
            }
        }
        self.period = best_p;
        self.voiced = best_c > 0.5;
        self.sinir = if best_c > 0.95 { h[n - FRAME..].iter().fold(0f32, |m, x| m.max(x.abs())) * 1.3 + 0.01 } else { f32::INFINITY };

        // Tekrarlanacak döngü = son periyot: h[n-p..n].
        // Döngü sonu -> başı dikişi: cycle[0] = h[n-p] gerçekte h[n-p-1]'den sonra gelir.
        // Bu yüzden döngünün son çeyreğini h[n-p-q..n-p]'ye doğru harmanla; dikiş süreklidir.
        let p = best_p;
        let q = (p / 4).max(1);
        let mut cycle: Vec<f32> = h[n - p..].to_vec();
        for i in 0..q {
            let w = (i as f32 + 0.5) / q as f32;
            cycle[p - q + i] = h[n - q + i] * (1.0 - w) + h[n - p - q + i] * w;
        }
        // Geçmiş -> gizleme geçişi: çalınmış son örnek h[n-1], döngünün "öncülü" h[n-p-1].
        // Aradaki farkı ilk q örnekte sönümleyerek ekle; böylece değer sıçraması olmaz.
        self.offset = h[n - 1] - h[n - p - 1];
        self.offset_len = q;
        self.cycle = cycle;
        self.pos = 0;
    }

    fn next_sample(&mut self) -> f32 {
        if self.cycle.is_empty() {
            return 0.0;
        }
        let mut s = self.cycle[self.pos];
        if self.lost_samples < self.offset_len {
            s += self.offset * (1.0 - self.lost_samples as f32 / self.offset_len as f32);
        }
        self.pos = (self.pos + 1) % self.cycle.len();
        self.lost_samples += 1;

        // Kısma: sesli bölgede 10 ms tam, sonra 50 ms'de sıfıra; sessiz/gürültüde 20 ms'de sıfıra.
        let t = self.lost_samples as f32;
        let g = if self.voiced {
            if t < 480.0 { 1.0 } else { (1.0 - (t - 480.0) / 2400.0).max(0.0) }
        } else {
            (1.0 - t / 960.0).max(0.0)
        };
        s * g
    }
}
