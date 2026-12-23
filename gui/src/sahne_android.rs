//! Android: izleme ekranının görüntüsü (Linux'taki karşılığı: sahne.rs). Kareleri telefonun donanımı çözer ve doğrudan
//! ekranın video katmanına verir (`Goruntu.kt`); üstündeki saydam sayfa yalnızca denetimleri ve durumu gösterir.

use crate::android::Goruntu;
use crate::yayin::{Alici, Cozum, Kuyruk};
use mokoko::video::{Bicim, StreamInfo};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tauri::WebviewWindow;

/// `Goruntu.kt`nin yanıtları
const ALINDI: i32 = 0;
const YUZEY_YOK: i32 = 1;
const COZULEMEZ: i32 = 2;
const DOLU: i32 = 4;
const DONANIM: i32 = 0x80;

/// Tek görüntü yüzeyi var: yeni bir izleme başlayınca öncekinin iş parçacığı durur.
static SIRA: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
pub struct Sahne {
    /// Son sorulduğundan beri gösterilen kare ve gelen bayt
    kare: AtomicU32,
    bayt: AtomicU64,
    cozum: Mutex<Cozum>,
}

impl Sahne {
    pub fn kur(_: &WebviewWindow) -> Result<Arc<Sahne>, String> {
        Ok(Arc::default())
    }

    pub fn olcum(&self) -> Cozum {
        let mut c = self.cozum.lock().unwrap().clone();
        c.kare = self.kare.swap(0, Ordering::Relaxed);
        c.bayt = self.bayt.swap(0, Ordering::Relaxed);
        c
    }
}

/// Yayının karelerini çözücüye verir; izleme bitince (kuyruk bırakılınca) kendiliğinden biter. `bilgi`: yayının şimdiki
/// boyutu ve hızı.
pub fn baslat(sahne: Arc<Sahne>, kuyruk: Weak<Kuyruk>, alici: Alici, bilgi: impl Fn() -> Option<StreamInfo> + Send + 'static) {
    let sira = SIRA.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new().name("gos-izleme".into()).spawn(move || calis(&sahne, &kuyruk, &alici, bilgi, sira));
}

fn calis(sahne: &Sahne, kuyruk: &Weak<Kuyruk>, alici: &Alici, bilgi: impl Fn() -> Option<StreamInfo>, sira: u32) {
    let Some(mut goruntu) = Goruntu::bagla() else { return };
    let mut bekleyen = VecDeque::new();
    let mut bicim = Bicim::H264;
    let (mut en, mut boy, mut fps) = (1920, 1080, 30);
    while let Some(q) = kuyruk.upgrade().filter(|_| SIRA.load(Ordering::SeqCst) == sira) {
        let (yeni, anahtar) = q.al(if bekleyen.is_empty() { Duration::from_secs(1) } else { Duration::ZERO });
        if anahtar {
            alici.anahtar();
        }
        sahne.bayt.fetch_add(yeni.iter().map(|f| f.data.len() as u64).sum(), Ordering::Relaxed);
        bekleyen.extend(yeni);
        let Some(f) = bekleyen.front() else { continue };
        if f.key {
            bicim = Bicim::kareden(&f.data);
            if let Some(i) = bilgi() {
                (en, boy, fps) = (i.width, i.height, i.fps);
            }
        }
        let r = goruntu.kare(f, bicim, en, boy, fps);
        sahne.kare.fetch_add((r >> 8) as u32, Ordering::Relaxed);
        let mut atla = false;
        match r & 0x7f {
            ALINDI => {
                if f.key {
                    let mut c = sahne.cozum.lock().unwrap();
                    (c.bicim, c.kart, c.yok) = (bicim.ad(), r & DONANIM != 0, None);
                }
                bekleyen.pop_front();
            }
            // Çözücü dolu: aynı kare yeniden verilir. ~1 sn birikirse yetişemiyor demektir, anahtar kareye atlanır.
            DOLU => atla = bekleyen.len() > (fps as usize).max(30),
            // Ekran görünmüyor: yüzey gelince anahtar kare istenir (`yayin::yuzey_hazir`).
            YUZEY_YOK => {
                bekleyen.clear();
                q.anahtar_bekle();
            }
            COZULEMEZ => {
                let mut c = sahne.cozum.lock().unwrap();
                (c.bicim, c.yok) = ("", Some(bicim.kimlik()));
                if let Alici::Ag(r) = alici {
                    r.set_cozer(crate::android::cozebilen()); // yayıncı çözemediğimizi bilsin
                }
                bekleyen.clear();
                q.anahtar_bekle();
            }
            _ => atla = true, // çözücü hata verdi: yenisi anahtar kareyle kurulur
        }
        if atla {
            bekleyen.clear();
            q.anahtar_bekle();
            alici.anahtar();
        }
    }
}
