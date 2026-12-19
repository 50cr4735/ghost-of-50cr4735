//! Bilgisayar sesi: ses sunucusunda (PulseAudio ya da PipeWire) çalan her program ayrı ayrı dinlenip karıştırılır.
//! Hoparlörün tamamı dinlenmez: GOS'un çaldığı görüşme sesleri de girer, izleyiciler kendi sesini duyardı.

use super::loopback::PcmFn;
use super::pencere::{altinda, ebeveynler};
use crate::codec::FRAME;
use crate::pulse::{Dinleme, Pulse, HIZ};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Bir programın sesi bu kadar birikince karışıma girer (parçalar düzensiz gelir); fazlası gecikme demektir.
const PAY: usize = FRAME * 2;
const EN_COK: usize = FRAME * 2 * 8;

struct Program {
    d: Dinleme,
    tampon: Arc<Mutex<VecDeque<f32>>>,
    hazir: bool,
}

/// GOS dışındaki bilgisayar seslerini (`pid` verilirse yalnızca o programınkini ve alt işlemlerininkini) ayrı bir iş
/// parçacığında yakalar: 48 kHz stereo. Dönen bayrak indirilince iş parçacığı biter.
pub fn yakala(ad: &str, pid: Option<u32>, mut f: PcmFn) -> Result<(Arc<AtomicBool>, JoinHandle<()>), String> {
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let t = thread::Builder::new()
        .name(ad.into())
        .spawn(move || {
            let mut sunucu = Pulse::baglan();
            let var = sunucu.is_some();
            let _ = tx.send(if var { Ok(()) } else { Err("Bilgisayar sesi için PulseAudio ya da PipeWire gerekir".into()) });
            if !var {
                return;
            }
            let _oncelik = crate::oncelik::ses();
            let mut programlar: HashMap<(u32, u32), Program> = HashMap::new();
            let (bas, mut verilen) = (Instant::now(), 0u64);
            let mut karisim = Vec::new();
            let mut baglanti = Instant::now();
            while r.load(Ordering::Relaxed) {
                match &mut sunucu {
                    Some(p) if p.bagli() => {
                        if p.degisti() {
                            tazele(p, pid, &mut programlar);
                        }
                    }
                    // Sunucu yeniden başladı: kopan akışları bırak, saniyede bir bağlanmayı dene.
                    _ => {
                        if let Some(p) = sunucu.take() {
                            programlar.drain().for_each(|(_, x)| p.birak(x.d));
                        }
                        if baglanti.elapsed() > Duration::from_secs(1) {
                            baglanti = Instant::now();
                            sunucu = Pulse::baglan();
                        }
                    }
                }
                let hedef = (bas.elapsed().as_secs_f64() * HIZ as f64) as u64;
                let n = (hedef - verilen) as usize * 2;
                verilen = hedef;
                if karistir(&mut programlar, n, &mut karisim) {
                    f(&karisim);
                }
                thread::sleep(Duration::from_millis(10));
            }
            if let Some(p) = &sunucu {
                programlar.drain().for_each(|(_, x)| p.birak(x.d));
            }
        })
        .map_err(|e| e.to_string())?;
    match rx.recv() {
        Ok(Ok(())) => Ok((running, t)),
        Ok(Err(e)) => {
            let _ = t.join();
            Err(e)
        }
        Err(_) => Err("Bilgisayar sesi başlatılamadı".into()),
    }
}

/// Çalmaya başlayan programları ekler, bitenleri çıkarır.
fn tazele(p: &Pulse, pid: Option<u32>, programlar: &mut HashMap<(u32, u32), Program>) {
    let agac = ebeveynler();
    let ben = std::process::id();
    let calan: HashMap<(u32, u32), _> = p
        .calanlar()
        .into_iter()
        .filter(|c| match pid {
            Some(sec) => c.pid != 0 && altinda(&agac, c.pid, sec),
            None => !altinda(&agac, c.pid, ben) && !c.bizim,
        })
        .map(|c| ((c.sira, c.hoparlor), c))
        .collect();
    let biten: Vec<_> = programlar.keys().filter(|k| !calan.contains_key(k)).copied().collect();
    for k in biten {
        if let Some(x) = programlar.remove(&k) {
            p.birak(x.d);
        }
    }
    for (k, c) in calan {
        programlar.entry(k).or_insert_with(|| {
            let tampon: Arc<Mutex<VecDeque<f32>>> = Arc::default();
            let t = tampon.clone();
            let d = p.dinle(&c, Box::new(move |pcm| {
                let mut t = t.lock().unwrap();
                t.extend(pcm);
                let fazla = t.len().saturating_sub(EN_COK);
                t.drain(..fazla / 2 * 2);
            }));
            Program { d, tampon, hazir: false }
        });
    }
}

/// `n` örneği karıştırır; çalan yoksa `false`.
fn karistir(programlar: &mut HashMap<(u32, u32), Program>, n: usize, cikis: &mut Vec<f32>) -> bool {
    cikis.clear();
    cikis.resize(n, 0.0);
    let mut var = false;
    for p in programlar.values_mut() {
        let mut t = p.tampon.lock().unwrap();
        p.hazir |= t.len() >= PAY;
        if !p.hazir {
            continue;
        }
        let m = n.min(t.len());
        cikis.iter_mut().zip(t.drain(..m)).for_each(|(c, x)| *c += x);
        var |= m > 0;
        p.hazir = m == n;
    }
    var
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerçek ses sunucusu ister (hoparlörü olan). Başka programın sesi yakalanmalı, bizimki yakalanmamalı:
    /// `CALAN=ses.wav cargo test --release linux_bilgisayar_sesi -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn linux_bilgisayar_sesi() {
        let dosya = std::env::var("CALAN").unwrap();
        let dinle = |pid: Option<u32>, sn: f32| {
            let v: Arc<Mutex<Vec<f32>>> = Arc::default();
            let w = v.clone();
            let (r, t) = yakala("dinle", pid, Box::new(move |p| w.lock().unwrap().extend_from_slice(p))).unwrap();
            thread::sleep(Duration::from_secs_f32(sn));
            r.store(false, Ordering::Relaxed);
            t.join().unwrap();
            let v = v.lock().unwrap();
            (v.iter().fold(0f32, |m, x| m.max(x.abs())), v.len() as f32 / 2.0 / HIZ as f32, v.windows(4).filter(|w| (w[2] - w[0]).abs() > 0.06).count())
        };
        // Bizim alt işlemimiz: "tüm bilgisayar"da sayılmaz, seçilince yakalanır.
        let mut cocuk = std::process::Command::new("paplay").arg(&dosya).spawn().unwrap();
        thread::sleep(Duration::from_millis(400));
        let (hepsi, _, _) = dinle(None, 1.0);
        let (secili, sure, atlama) = dinle(Some(cocuk.id()), 2.0);
        let _ = cocuk.kill();
        let _ = cocuk.wait();
        // Bizden bağımsız işlem (setsid + ebeveynsiz)
        std::process::Command::new("sh").args(["-c", &format!("setsid paplay '{dosya}' >/dev/null 2>&1 &")]).status().unwrap();
        thread::sleep(Duration::from_millis(400));
        let (baska, _, atlama2) = dinle(None, 2.0);
        println!("bizimki {hepsi:.3}, seçili program {secili:.3} ({sure:.2} sn, atlama {atlama}), başka program {baska:.3} (atlama {atlama2})");
        assert!(hepsi < 0.001 && secili > 0.05 && baska > 0.05);
        assert!(sure > 1.2 && atlama == 0 && atlama2 == 0);
    }
}
