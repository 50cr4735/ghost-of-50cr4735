//! Uyarlanabilir jitter tamponu.
//!
//! Paketler sıra numarasına göre dizilir, sabit bir hızla (her 20 ms'de bir) çekilir.
//! Her paket bir önceki karenin yedeğini de taşır: tek paket kayıpları tam kaliteyle
//! kurtarılır. Kurtarılamayanlar PLC ile gizlenir. Ağ dalgalandıkça hedef gecikme
//! otomatik büyür / küçülür.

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
            // Çok geç geldi; zaten gizlendi. Ağ dalgalı demek: tamponu büyüt.
            self.late += 1;
            self.frames_since_late = 0;
            if self.target < self.max_target {
                self.target += 1;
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

        // Saat kayması / ani yığılma: tampon hedefin çok üstündeyse fazlasını at.
        if let Some(&last) = self.packets.keys().next_back() {
            let span = last.saturating_sub(self.next_seq) + 1;
            if span > self.target + 4 {
                let new_start = last + 1 - self.target;
                self.packets = self.packets.split_off(&new_start);
                self.next_seq = new_start;
                jump = true;
            }
        }

        // Uzun süre sakin ağ: gecikmeyi yavaşça azalt.
        self.frames_since_late += 1;
        if self.frames_since_late > 500 && self.target > self.min_target {
            self.target -= 1;
            self.frames_since_late = 0;
        }

        let seq = self.next_seq;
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
