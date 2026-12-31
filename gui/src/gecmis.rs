//! Sohbet geçmişi, uygulama tarafı: görüşme sürerken yazma ve arayüz komutları. Ghost'ta hiç kullanılmaz.

use crate::yazisma::Goster;
use crate::{blocking, ekip, veri, AppState};
use mokoko::chat::{Chat, Olan};
use mokoko::gecmis::{Konusma, Ozet, Satir};
use mokoko::portre::Portre;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager};

/// Süren görüşmenin sohbetini geçmişe yazar. Ayar her mesajda yeniden bakılır: görüşme sırasında da açılıp kapanabilir.
pub struct Kayitci {
    id: String,
    /// Görüşme başladığında bu konuşmada kaç mesaj vardı (ekranda "önceki mesajlar" bunlardır)
    bas: usize,
    is: JoinHandle<()>,
}

/// `gizli`: konuşmayı tanıtan bilgi (oda adı + parola ya da ekip kimliği); diske yazılmaz. `portre`: yazanların fotoğrafları
pub fn basla(c: &Chat, portre: &Arc<Portre>, tur: &str, ad: &str, gizli: &str) -> Option<Kayitci> {
    let g = veri::gecmis();
    let id = g.kimlik(tur, gizli);
    let bas = g.oku(&id).map_or(0, |(_, s)| s.len());
    let k = Konusma { tur: tur.into(), ad: ad.into() };
    let (tx, rx) = mpsc::channel::<Olan>();
    let (id2, portre) = (id.clone(), portre.clone());
    // Ayrı iş parçacığı: büyük dosya kopyalamak sohbeti ve sesi bekletmesin.
    let is = std::thread::Builder::new()
        .name("gos-gecmis".into())
        .spawn(move || {
            // Yazanlar (kimden → saklanan fotoğrafı). Fotoğraf ilk mesajdan sonra da inebilir ya da değişebilir: her mesajda ve
            // sonda yeniden bakılır. Doğrudan aramada gerekmez, kişinin fotoğrafı zaten saklanır (`veri::foto_koy`).
            let mut yazanlar = HashMap::<String, Option<Arc<Vec<u8>>>>::new();
            let fotolar = |y: &mut HashMap<String, Option<Arc<Vec<u8>>>>| {
                for (kimden, eski) in y {
                    let Some(yeni) = u64::from_str_radix(kimden, 16).ok().and_then(|id| portre.gorsel(id)) else { continue };
                    if !eski.as_ref().is_some_and(|e| Arc::ptr_eq(e, &yeni)) && g.foto(&id2, kimden, &yeni).is_ok() {
                        *eski = Some(yeni);
                    }
                }
            };
            for o in rx {
                let a = veri::gecmis_ayar_al();
                if !a.kaydet(&k.tur) {
                    continue;
                }
                if let Some(m) = if let Olan::Mesaj(m, _) = &o { Some(m) } else { None }.filter(|m| !m.benim && k.tur != "hat") {
                    if !g.var(&id2) {
                        yazanlar.clear(); // konuşma görüşme sırasında silinmiş
                    }
                    yazanlar.entry(m.kimden.clone()).or_default();
                }
                let sonuc = match o {
                    Olan::Mesaj(m, yol) => g.mesaj(&id2, &k, Satir::from(&m)).and_then(|_| match (&m.dosya, yol) {
                        // Sesli mesaj ve çıkartma mesajın kendisidir: dosyalar saklanmasa da saklanır.
                        (Some(d), Some(y)) if a.dosyalar || d.ozel.is_some() => g.dosya(&id2, &k, &d.id, &y),
                        _ => Ok(()),
                    }),
                    // Dosyanın mesajı kaydedilmediyse (ayar sonradan açıldı) hata döner ve kopyası tutulmaz.
                    Olan::Indi(d, y, ozel) if a.dosyalar || ozel => g.dosya(&id2, &k, &d, &y),
                    Olan::Indi(..) => Ok(()),
                    Olan::Tepki(t) => g.tepki(&id2, &k, &t),
                };
                if let Err(e) = sonuc {
                    eprintln!("Sohbet geçmişi yazılamadı: {e}");
                }
                fotolar(&mut yazanlar);
            }
            fotolar(&mut yazanlar);
        })
        .ok()?;
    let tx = Mutex::new(tx);
    c.set_on_log(Some(Arc::new(move |o| drop(tx.lock().unwrap().send(o)))));
    Some(Kayitci { id, bas, is })
}

impl Kayitci {
    /// Bekleyenler yazılana kadar bekler (yapıştırılan görsellerin geçici kopyaları bundan sonra silinir).
    pub fn bitir(self, c: &Chat) {
        c.set_on_log(None);
        let _ = self.is.join();
    }
}

#[derive(Serialize)]
pub struct Sayfa {
    id: String,
    tur: String,
    ad: String,
    mesajlar: Vec<Goster>,
    /// Bu sayfadan önce kalan mesaj sayısı
    once: usize,
    /// Yazanların saklanan fotoğrafları (kimden → kopyası)
    fotolar: HashMap<String, String>,
    /// Konuşma bir ekibin ya da fotoğrafı olan bir kişininse kimliği
    kim: Option<String>,
}

const SAYFA: usize = 100;

/// Konuşmanın mesajları, sondan başlayarak sayfa sayfa. `id` verilmezse süren görüşmenin, başlamadan önceki mesajları.
#[tauri::command]
pub async fn gecmis_oku(app: AppHandle, id: Option<String>, once: Option<usize>) -> Result<Sayfa, String> {
    blocking(move || {
        let (id, son) = match id {
            Some(i) => (i, usize::MAX),
            None => app.state::<AppState>().inner.lock().unwrap().kayitci.as_ref().map(|k| (k.id.clone(), k.bas)).ok_or("Görüşme yok")?,
        };
        let (k, mut m, mut fotolar) = veri::gecmis().oku_fotolu(&id)?;
        m.truncate(once.unwrap_or(son).min(son));
        let once = m.len().saturating_sub(SAYFA);
        let m = m.split_off(once);
        fotolar.retain(|kimden, _| m.iter().any(|s| s.kimden == *kimden));
        let bu = |x: &String| veri::gecmis().kimlik(&k.tur, x) == id;
        let kim = match k.tur.as_str() {
            "ekip" => ekip::ekip_tut(&app)?.liste().into_iter().map(|e| e.id).find(bu),
            "hat" => ekip::hat_tut(&app)?.durum().fotolar.into_keys().find(bu),
            _ => None,
        };
        Ok(Sayfa { id, tur: k.tur, ad: k.ad, mesajlar: m.into_iter().map(Into::into).collect(), once, fotolar, kim })
    })
    .await
}

#[tauri::command]
pub async fn gecmis_liste() -> Result<Vec<Ozet>, String> {
    blocking(|| Ok(veri::gecmis().liste())).await
}

/// Bir konuşmayı siler. `id` verilmezse süren görüşmenin konuşmasını.
#[tauri::command]
pub async fn gecmis_sil(app: AppHandle, id: Option<String>) -> Result<(), String> {
    blocking(move || {
        let id = match id {
            Some(i) => i,
            None => {
                let st = app.state::<AppState>();
                let mut g = st.inner.lock().unwrap();
                let k = g.kayitci.as_mut().ok_or("Görüşme yok")?;
                k.bas = 0;
                k.id.clone()
            }
        };
        crate::yazisma::silindi(&app, Some(&id));
        veri::gecmis().sil(&id)
    })
    .await
}

#[tauri::command]
pub async fn gecmis_temizle(app: AppHandle, yalniz_dosyalar: bool) -> Result<(), String> {
    blocking(move || {
        if !yalniz_dosyalar {
            crate::yazisma::silindi(&app, None);
        }
        veri::gecmis().temizle(yalniz_dosyalar, &veri::korunan())
    })
    .await
}

/// Saklanan görselin baytları (önizleme)
#[tauri::command]
pub async fn gecmis_dosya_bayt(kopya: String) -> Result<Response, String> {
    blocking(move || {
        let g = veri::gecmis();
        if g.dosya_boyu(&kopya) > 64 << 20 {
            return Err("Görsel önizleme için çok büyük".into());
        }
        let mut b = vec![];
        g.dosya_oku(&kopya, &mut b)?;
        Ok(Response::new(b))
    })
    .await
}

/// Saklanan dosyayı kullanıcının seçtiği yere çıkarır. Vazgeçilirse `false`.
#[tauri::command]
pub async fn gecmis_dosya_kaydet(kopya: String, ad: String) -> Result<bool, String> {
    blocking(move || {
        let baslik = crate::metin(["Dosyayı kaydet", "Save file", "Datei speichern", "Сохранить файл", "保存文件"]);
        let r = crate::secici::kaydet(crate::secici::Istek { baslik, suzgec: None, klasor: None }, &mokoko::chat::safe_name(&ad), |p| {
            let mut f = std::fs::File::create(p).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
            veri::gecmis().dosya_oku(&kopya, &mut f).inspect_err(|_| {
                let _ = std::fs::remove_file(p);
            })
        })?;
        Ok(r.is_some())
    })
    .await
}
