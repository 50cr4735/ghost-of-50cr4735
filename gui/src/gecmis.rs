//! Sohbet geçmişi, uygulama tarafı: görüşme sürerken yazma ve arayüz komutları. Ghost'ta hiç kullanılmaz.

use crate::{blocking, veri, AppState};
use mokoko::chat::{Chat, Olan};
use mokoko::gecmis::{Konusma, Ozet, Satir};
use serde::Serialize;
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

/// `gizli`: konuşmayı tanıtan bilgi (oda adı + parola ya da ekip kimliği); diske yazılmaz.
pub fn basla(c: &Chat, tur: &str, ad: &str, gizli: &str) -> Option<Kayitci> {
    let g = veri::gecmis();
    let id = g.kimlik(tur, gizli);
    let bas = g.oku(&id).map_or(0, |(_, s)| s.len());
    let k = Konusma { tur: tur.into(), ad: ad.into() };
    let (tx, rx) = mpsc::channel::<Olan>();
    let id2 = id.clone();
    // Ayrı iş parçacığı: büyük dosya kopyalamak sohbeti ve sesi bekletmesin.
    let is = std::thread::Builder::new()
        .name("gos-gecmis".into())
        .spawn(move || {
            for o in rx {
                let a = veri::gecmis_ayar_al();
                if !a.kaydet(&k.tur) {
                    continue;
                }
                let sonuc = match o {
                    Olan::Mesaj(m, yol) => g.mesaj(&id2, &k, Satir::from(&m)).and_then(|_| match (&m.dosya, yol) {
                        (Some(d), Some(y)) if a.dosyalar => g.dosya(&id2, &k, &d.id, &y),
                        _ => Ok(()),
                    }),
                    // Dosyanın mesajı kaydedilmediyse (ayar sonradan açıldı) hata döner ve kopyası tutulmaz.
                    Olan::Indi(d, y) if a.dosyalar => g.dosya(&id2, &k, &d, &y),
                    Olan::Indi(..) => Ok(()),
                };
                if let Err(e) = sonuc {
                    eprintln!("Sohbet geçmişi yazılamadı: {e}");
                }
            }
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
    mesajlar: Vec<Satir>,
    /// Bu sayfadan önce kalan mesaj sayısı
    once: usize,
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
        let (k, mut m) = veri::gecmis().oku(&id)?;
        m.truncate(once.unwrap_or(son).min(son));
        let once = m.len().saturating_sub(SAYFA);
        Ok(Sayfa { id, tur: k.tur, ad: k.ad, mesajlar: m.split_off(once), once })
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
        veri::gecmis().sil(&id)
    })
    .await
}

#[tauri::command]
pub async fn gecmis_temizle(yalniz_dosyalar: bool) -> Result<(), String> {
    blocking(move || veri::gecmis().temizle(yalniz_dosyalar)).await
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
        let Some(p) = rfd::FileDialog::new()
            .set_title(crate::metin(["Dosyayı kaydet", "Save file", "Datei speichern", "Сохранить файл", "保存文件"]))
            .set_file_name(mokoko::chat::safe_name(&ad))
            .save_file()
        else {
            return Ok(false);
        };
        let mut f = std::fs::File::create(&p).map_err(|e| format!("Dosya kaydedilemedi: {e}"))?;
        veri::gecmis().dosya_oku(&kopya, &mut f).inspect_err(|_| {
            let _ = std::fs::remove_file(&p);
        })?;
        Ok(true)
    })
    .await
}
