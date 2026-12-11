//! Uyarlanabilir jitter tamponu.
//!
//! Paketler sıra numarasına göre dizilir, sabit bir hızla (her 20 ms'de bir) çekilir.
//! Her paket bir önceki karenin yedeğini de taşır: tek paket kayıpları tam kaliteyle
//! kurtarılır. Kurtarılamayanlar PLC ile gizlenir. Ağ dalgalandıkça hedef gecikme
//! otomatik büyür / küçülür.
//!
//! Derinlik gerçekten hedefi izler: tampon hedeften sığken sıradaki paket gecikirse beklenir
//! (o 20 ms tahminle doldurulur, sıra ilerlemez; paket gelince çalınır). Böylece titrek hatta tampon
//! derinleşir ve geç paketler atılmaz. Sakin dönemde fazla derinlik birer kare atılarak yavaşça erir.

use std::collections::BTreeMap;

pub enum Frame {
    /// Henüz oynatma başlamadı / karşı taraf susmuş: sessizlik.
    Silence,
    /// Çözülecek Opus verisi. `jump`: araya kare atlandı (sesi yumuşak birleştir).
    Packet { data: Vec<u8>, jump: bool },
    /// Bu kare kayıp; tahmin et (PLC).
    Lost,
}

struct Entry {
    data: Vec<u8>,
    /// Asıl paketi gelmedi, bir sonraki paketteki yedekten geldi.
    from_redundancy: bool,
}

pub struct JitterBuffer {
    packets: BTreeMap<u32, Entry>,
    next_seq: u32,
    playing: bool,
    /// Hedef tampon derinliği (kare sayısı, 1 kare = 20 ms).
    target: u32,
    min_target: u32,
    max_target: u32,
    misses_in_row: u32,
    frames_since_late: u32,
    /// Son hedef artışından beri geçen kare (artışlar hız sınırlı: tek takılma tamponu şişirmesin)
    since_inc: u32,
    /// Yavaş eritme: son atılan kareden beri geçen kare
    since_shrink: u32,

    // İstatistikler
    pub played: u64,
    pub recovered: u64,
    pub concealed: u64,
    pub late: u64,
}

impl JitterBuffer {
    pub fn new(initial_ms: u32) -> Self {
        let t = (initial_ms / 20).clamp(1, 15);
        JitterBuffer {
            packets: BTreeMap::new(),
            next_seq: 0,
            playing: false,
            target: t,
            min_target: 2,
            max_target: 15,
            misses_in_row: 0,
            frames_since_late: 0,
            since_inc: u32::MAX / 2,
            since_shrink: 0,
            played: 0,
            recovered: 0,
            concealed: 0,
            late: 0,
        }
    }

    pub fn target_ms(&self) -> u32 {
        self.target * 20
    }

    pub fn depth_ms(&self) -> u32 {
        self.packets.len() as u32 * 20
    }

    /// Ağ kaybı yüzdesi (yedekten kurtarılan + gizlenen kareler).
    pub fn loss_pct(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            (self.recovered + self.concealed) as f64 * 100.0 / self.played as f64
        }
    }

    /// Asıl paket.
    pub fn insert(&mut self, seq: u32, data: Vec<u8>) {
        if self.playing && seq.wrapping_add(1000) < self.next_seq {
            // Karşı taraf programı yeniden başlatmış (sıra numarası sıfırlandı).
            self.playing = false;
            self.packets.clear();
        }
        if self.playing && seq < self.next_seq {
            // Çok geç geldi; zaten gizlendi. Ağ dalgalı demek: tamponu büyüt. Bir takılmadan sonra geç
            // paketler topluca gelir: her biri için değil, 200 ms'de en fazla bir kez ve gecikmesi kadar
            // (en fazla 60 ms) büyüt.
            self.late += 1;
            self.frames_since_late = 0;
            if self.since_inc >= 10 && self.target < self.max_target {
                let by = (self.next_seq - seq).clamp(1, 3);
                self.target = (self.target + by).min(self.max_target);
                self.since_inc = 0;
            }
            return;
        }
        self.packets.insert(seq, Entry { data, from_redundancy: false });
        self.trim();
    }

    /// Bir sonraki paketin içinde gelen yedek kopya: yalnızca asıl paket yoksa kullanılır.
    pub fn insert_redundant(&mut self, seq: u32, data: Vec<u8>) {
        if !self.playing || seq < self.next_seq {
            return;
        }
        self.packets
            .entry(seq)
            .or_insert(Entry { data, from_redundancy: true });
        self.trim();
    }

    fn trim(&mut self) {
        // Aşırı birikmeye karşı (ör. uzun süre çekilmediyse) sınır koy.
        while self.packets.len() > 100 {
            self.packets.pop_first();
        }
    }

    /// Her 20 ms'de bir çağrılır.
    pub fn pop(&mut self) -> Frame {
        let mut jump = false;
        if !self.playing {
            // Hedef derinliğe ulaşana kadar bekle (ön tamponlama).
            if self.packets.len() as u32 >= self.target {
                self.next_seq = *self.packets.keys().next().unwrap();
                self.playing = true;
                self.misses_in_row = 0;
            } else {
                return Frame::Silence;
            }
        }

        self.frames_since_late = self.frames_since_late.saturating_add(1);
        self.since_inc = self.since_inc.saturating_add(1);
        self.since_shrink = self.since_shrink.saturating_add(1);

        // Ani yığılma (takılmadan sonra birikmiş paketler): tampon hedefin çok üstündeyse fazlasını hemen at.
        // Biraz üstündeyse ve ağ bir süredir sakinse birer kare at (200 ms'de bir): gecikme yavaşça erir.
        if let Some(&last) = self.packets.keys().next_back() {
            let span = last.saturating_sub(self.next_seq) + 1;
            if span > self.target + 8 {
                let new_start = last + 1 - self.target;
                self.packets = self.packets.split_off(&new_start);
                self.next_seq = new_start;
                jump = true;
            } else if span > self.target + 1 && self.frames_since_late > 50 && self.since_shrink >= 10 {
                self.packets.remove(&self.next_seq);
                self.next_seq = self.next_seq.wrapping_add(1);
                self.since_shrink = 0;
                jump = true;
            }
        }

        // Sakin ağ: hedefi 4 sn'de bir kare azalt.
        if self.frames_since_late > 0 && self.frames_since_late % 200 == 0 && self.target > self.min_target {
            self.target -= 1;
        }

        let seq = self.next_seq;
        if !self.packets.contains_key(&seq) && (self.packets.len() as u32) < self.target && self.misses_in_row < self.target {
            // Tampon hedeften sığ ve paket gecikti: bekle (tahminle doldur, sırayı ilerletme).
            // Gelirse çalınır; gelmezse tampon dolunca atlanır.
            self.misses_in_row += 1;
            self.played += 1;
            self.concealed += 1;
            return Frame::Lost;
        }
        self.next_seq = self.next_seq.wrapping_add(1);

        if let Some(e) = self.packets.remove(&seq) {
            self.misses_in_row = 0;
            self.played += 1;
            if e.from_redundancy {
                self.recovered += 1;
            }
            return Frame::Packet { data: e.data, jump };
        }

        self.misses_in_row += 1;
        if self.misses_in_row > 25 {
            // 0.5 sn boyunca hiç paket yok: karşı taraf gitti ya da bağlantı koptu.
            // Baştan tamponlamaya dön.
            self.playing = false;
            self.packets.clear();
            return Frame::Silence;
        }
        self.played += 1;
        self.concealed += 1;
        Frame::Lost
    }
}

#[cfg(test)]
mod benzetim {
    use super::*;

    /// Sanal saatle bir kişinin ses akışı: gönderen her 20 ms'de bir paket yollar, `arrival(seq)` paketin
    /// varış anını (ms) verir. Sonuç: (ortalama gecikme ms, %95 gecikme ms, gizlenen kare %, son 10 sn ortalama gecikme ms).
    fn calistir(secs: u32, arrival: impl Fn(u32) -> f64) -> (f64, f64, f64, f64) {
        let mut j = JitterBuffer::new(60);
        let n = secs * 50;
        let mut order: Vec<(f64, u32)> = (0..n).map(|s| (arrival(s), s)).collect();
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut k = 0;
        let mut delays: Vec<(f64, f64)> = Vec::new();
        let (mut lost, mut total) = (0u32, 0u32);
        // Oynatma kendi saatiyle 20 ms'de bir (ilk paket geldikten sonra)
        let mut now = order[0].0;
        let end_at = order.last().unwrap().0;
        while now <= end_at {
            while k < order.len() && order[k].0 <= now {
                let s = order[k].1;
                j.insert(s, vec![1]);
                k += 1;
            }
            match j.pop() {
                Frame::Packet { .. } => {
                    let seq = j.next_seq.wrapping_sub(1);
                    delays.push((now, now - seq as f64 * 20.0));
                    total += 1;
                }
                Frame::Lost => {
                    lost += 1;
                    total += 1;
                }
                Frame::Silence => {}
            }
            now += 20.0;
        }
        let mut d: Vec<f64> = delays.iter().map(|x| x.1).collect();
        let avg = d.iter().sum::<f64>() / d.len() as f64;
        d.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p95 = d[d.len() * 95 / 100];
        let end = secs as f64 * 1000.0 - 10_000.0;
        let tail: Vec<f64> = delays.iter().filter(|x| x.0 > end).map(|x| x.1).collect();
        (avg, p95, lost as f64 * 100.0 / total.max(1) as f64, tail.iter().sum::<f64>() / tail.len().max(1) as f64)
    }

    fn lcg(mut s: u64) -> impl FnMut() -> f64 {
        move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Ölçüm: tek takılma geçici olmalı, titrek hatta tampon derinleşip kayıpları azaltmalı, sakin
    /// hatta gecikme ön tampon kadar kalmalı. (Eski tampon: wi-fi %2,0 gizlenen, tepsi %1,8.)
    #[test]
    fn senaryolar() {
        // 1) Gönderen bir kez 250 ms takılıyor (Windows iş parçacığını bekletti), sonra sakin.
        let tek = calistir(60, |s| {
            let t = s as f64 * 20.0;
            30.0 + if (10_000.0..10_250.0).contains(&t) { 10_250.0 } else { t }
        });
        // 2) Tepsideki bilgisayar: her 5 sn'de bir 150 ms takılma.
        let tepsi = calistir(60, |s| {
            let t = s as f64 * 20.0;
            let ph = t % 5000.0;
            30.0 + if ph < 150.0 { t - ph + 150.0 } else { t }
        });
        // 3) Wi-Fi: çoğu paket 0-10 ms oynar, %5'i 20-70 ms gecikir.
        let mut r = lcg(7);
        let jit: Vec<f64> = (0..3000).map(|_| if r() < 0.05 { 20.0 + r() * 50.0 } else { r() * 10.0 }).collect();
        let wifi = calistir(60, |s| 30.0 + s as f64 * 20.0 + jit[s as usize]);
        // 4) Sakin ağ
        let sakin = calistir(60, |s| 30.0 + s as f64 * 20.0);
        for (ad, (avg, p95, lost, tail)) in [("tek takılma", tek), ("tepsi (5 sn'de bir)", tepsi), ("wi-fi", wifi), ("sakin", sakin)] {
            println!("{ad:22}: ortalama gecikme {avg:5.0} ms, %95 {p95:5.0} ms, son 10 sn {tail:5.0} ms, gizlenen %{lost:.2}");
        }
        assert!(sakin.2 == 0.0 && sakin.0 <= 80.0, "sakin hat: {sakin:?}");
        assert!(tek.3 <= 90.0, "tek takılmadan sonra gecikme erimedi: {tek:?}");
        assert!(wifi.2 < 1.0 && wifi.0 < 130.0, "wi-fi: {wifi:?}");
        assert!(tepsi.2 < 1.8 && tepsi.0 < 180.0, "tepsi: {tepsi:?}");
    }
}
