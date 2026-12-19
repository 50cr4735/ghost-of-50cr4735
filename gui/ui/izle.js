"use strict";
// Ekran paylaşımı izleme penceresi: kareleri arka uçtan toplu çeker, WebCodecs ile (ekran kartında) çözer,
// her ekran yenilemesinde en son kareyi çizer. Gecikme için tampon yok: geride kalınırsa anahtar kareye atlanır.

const invoke = window.__TAURI__.core.invoke;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
/** WebKitGTK: kareler webkit.js ile MP4 düzenine çevrilir; neyin çözülebildiğini GStreamer bilir (yayin_cozulebilen) */
const LINUX = !!window.GOS_LINUX;
const canvas = $("ekran");
const g = canvas.getContext("2d", { alpha: false, desynchronized: true });

let dec = null;
let codec = "";
let boyut = ""; // çözücünün ayarlandığı HEVC boyutu
let baslik; // Linux: çözücünün ayarlandığı dizi başlıkları
let waitKey = true;
let pending = null;
let drawing = false;
let alive = true;
let ended = false;
let shown = false;
let info = null;
const stat = { frames: 0, bytes: 0, t: performance.now() };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function status(text, done = false) {
  $("durum-metin").textContent = text;
  $("durum").classList.toggle("bitti", done);
  $("durum").hidden = false;
  shown = false;
}

// HEVC SPS'i (NAL başlığından sonrası) → çözücü kimliği (hev1.<profil>.<uyumluluk>.<kademe+düzey>.<kısıtlar>) ve
// görünen boyut (kodlanan görüntü 8'in katına tamamlanır; fazlalık yeşil görünür, çizerken kırpılır).
let gorunen = null; // [en, boy] (H.264'te null: çözücü kendisi doğru bildirir)
function hevcKimlik(d) {
  const r = [];
  for (const b of d) {
    const n = r.length;
    if (b === 3 && n > 1 && !r[n - 1] && !r[n - 2] && !r.atlandi) { r.atlandi = true; continue; }
    r.atlandi = false;
    r.push(b);
  }
  if (r.length < 13) return null;
  gorunen = null;
  let p = 13 * 8;
  const bit = () => { const v = (r[p >> 3] >> (7 - (p & 7))) & 1; p++; return v; };
  const ue = () => {
    let z = 0, v = 1;
    while (z < 32 && p < r.length * 8 && !bit()) z++;
    for (let i = 0; i < z; i++) v = v * 2 + bit();
    return v - 1;
  };
  ue();
  if (((r[0] >> 1) & 7) === 0 && ue() === 1) {
    let en = ue(), boy = ue();
    if (bit()) { const k = [ue(), ue(), ue(), ue()]; if (!k[0] && !k[2]) { en -= 2 * k[1]; boy -= 2 * k[3]; } }
    gorunen = [en, boy];
  }
  let u = 0; // uyumluluk bitleri ters sırada yazılır
  for (let i = 0; i < 32; i++) u = (u | (((r[2 + (i >> 3)] >> (7 - (i & 7))) & 1) << i)) >>> 0;
  const kisit = r.slice(6, 12);
  while (kisit.length > 1 && kisit[kisit.length - 1] === 0) kisit.pop();
  return `hev1.${["", "A", "B", "C"][r[1] >> 6]}${r[1] & 31}.${u.toString(16).toUpperCase()}.${r[1] & 32 ? "H" : "L"}${r[12]}.`
    + kisit.map((b) => b.toString(16).toUpperCase()).join(".");
}

// AV1 dizi başlığı OBU'sundan çözücü kimliği: av01.<profil>.<düzey><kademe>.08 (8 bit kodlanır).
function av1Kimlik(d) {
  let i = 0;
  while (i < d.length) {
    const h = d[i];
    let j = i + 1 + ((h >> 2) & 1);
    let n = d.length - j;
    if (h & 2) {
      n = 0;
      for (let k = 0; k < 8; k++) {
        const b = d[j++];
        n += (b & 127) * 2 ** (7 * k);
        if (!(b & 128)) break;
      }
    }
    if (((h >> 3) & 15) === 1) {
      const r = d.subarray(j, j + n);
      let p = 0;
      const bit = () => { const v = (r[p >> 3] >> (7 - (p & 7))) & 1; p++; return v; };
      const oku = (k) => { let v = 0; for (let x = 0; x < k; x++) v = v * 2 + bit(); return v; };
      const profil = oku(3);
      bit(); // durağan görüntü
      let duzey, kademe = 0;
      if (bit()) duzey = oku(5);
      else {
        if (bit()) { // zamanlama bilgisi
          oku(32); oku(32);
          if (bit()) { let z = 0; while (z < 32 && !bit()) z++; oku(z); }
          if (bit()) { oku(5); oku(32); oku(10); } // kod çözücü modeli
        }
        bit(); // ilk gösterim gecikmesi var mı
        oku(5); // işlem noktası sayısı - 1
        oku(12);
        duzey = oku(5);
        if (duzey > 7) kademe = bit();
      }
      gorunen = null;
      return `av01.${profil}.${String(duzey).padStart(2, "0")}${kademe ? "H" : "M"}.08`;
    }
    i = j + n;
  }
  return null;
}

// Anahtar karedeki dizi başlığından çözücü kimliği: avc1.PPCCLL (profil, kısıtlar, seviye), hev1… ya da av01…
// AV1 karesi zaman ayırıcı (0x12 0x00) ya da dizi başlığı OBU'suyla başlar; Annex B ise 0 baytla.
// İlk birim HEVC'de VPS/SPS/AUD'dir (0x40/0x42/0x46); bu değerler H.264'te geçersizdir.
function codecOf(d) {
  if ((d[0] === 0x12 && d[1] === 0) || (d[0] & 0xfa) === 0x0a) return av1Kimlik(d);
  let hevc = null;
  for (let i = 0; i + 6 < d.length; i++) {
    if (d[i] === 0 && d[i + 1] === 0 && d[i + 2] === 1) {
      if (hevc === null) hevc = [0x40, 0x42, 0x46].includes(d[i + 3]);
      if (hevc) {
        if (((d[i + 3] >> 1) & 63) === 33) return hevcKimlik(d.subarray(i + 5, i + 64));
      } else if ((d[i + 3] & 31) === 7) {
        const h = (b) => b.toString(16).padStart(2, "0");
        gorunen = null;
        return "avc1." + h(d[i + 4]) + h(d[i + 5]) + h(d[i + 6]);
      }
      i += 2;
    }
  }
  return null;
}

/** Çözme nerede yapılıyor: "gpu" (ekran kartı), "cpu" (işlemci) */
let decodeOn = "";

// Yayıncının seçebildiği biçimlerden H.264 dışındakiler. HEVC yalnızca ekran kartında çözülür (Windows'un HEVC
// uzantısıyla); AV1'i ekran kartı çözemiyorsa WebView2 işlemciyle çözer.
const TURLER = {
  hevc: { ad: "HEVC", kimlik: "hev1.1.6.L153.B0", donanim: true,
    yok: "Bu yayın HEVC ile gönderiliyor ama bu bilgisayar HEVC'yi çözemiyor. Microsoft Store'dan \"HEVC Video Uzantıları\" kurulursa ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir." },
  av1: { ad: "AV1", kimlik: "av01.0.13M.08", donanim: false,
    yok: "Bu yayın AV1 ile gönderiliyor ama bu bilgisayar AV1'i çözemiyor. Microsoft Edge WebView2 güncellenirse ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir." },
};
if (LINUX) {
  TURLER.hevc.yok = "Bu yayın HEVC ile gönderiliyor ama bu bilgisayar HEVC'yi çözemiyor. GStreamer'ın libav eklentisi (gstreamer1.0-libav) kurulursa ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.";
  TURLER.av1.yok = "Bu yayın AV1 ile gönderiliyor ama bu bilgisayar AV1'i çözemiyor. Yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.";
}
const turOf = (c) => (c.startsWith("hev1") ? "hevc" : c.startsWith("av01") ? "av1" : "");

// WebKitGTK `isConfigSupported`a her biçim için "evet" diyor.
const linuxCozer = LINUX && invoke("yayin_cozulebilen").then(([h264, hevc, av1]) => ({ h264, hevc, av1 })).catch(() => ({ h264: true, hevc: false, av1: false }));

/** Bu bilgisayar `tur` biçimini (4K) çözebiliyor mu? Çözemeyenler yayıncıya gösterilir. */
async function cozebilir(tur) {
  if (LINUX) return (await linuxCozer)[tur];
  const ivme = TURLER[tur].donanim ? ["prefer-hardware"] : ["prefer-hardware", "no-preference"];
  for (const hardwareAcceleration of ivme) {
    try {
      const cfg = { codec: TURLER[tur].kimlik, codedWidth: 3840, codedHeight: 2160, optimizeForLatency: true, hardwareAcceleration };
      if ((await VideoDecoder.isConfigSupported(cfg)).supported === true) return true;
    } catch {}
  }
  return false;
}

// Destekleniyor göründüğü halde çözülemiyorsa (30 sn'de 4 hata ya da görüntü hiç çıkmaması) bir süre "çözemiyor"
// bildirilir, sonra yeniden denenir. Her seferinde ara uzar. (1.11.1 ve öncesinin yayıncıları HEVC'de buna göre
// H.264'e döner; yenileri yalnızca sayar.)
const cozer = { hevc: false, av1: false }; // yayıncıya bildirilen
const yokAra = { hevc: 30000, av1: 30000 };
const hatalar = [];
let verilen = 0; // çözücü kurulduğundan beri verilen / çıkan kare, ilkinin verildiği an
let cikan = 0;
let ilkVerilen = 0;
function cozerBildir(tur, v) {
  cozer[tur] = v;
  invoke("yayin_cozer", { hevc: cozer.hevc, av1: cozer.av1 }).catch(() => {});
  if (v && info && info.ben) invoke("yayin_anahtar").catch(() => {});
}
function bicimYok(tur) {
  hatalar.length = 0;
  if (!info.ben) status(TURLER[tur].yok);
  cozerBildir(tur, false);
  setTimeout(() => cozerBildir(tur, true), yokAra[tur]);
  yokAra[tur] = Math.min(yokAra[tur] * 3, 900000);
  resync();
}
// Pencere yeni açılırken ekran kartı süreci hazır değilse ilk soru yanlışlıkla "yok" dönebilir: birkaç kez daha sor.
async function yenidenSor(tur) {
  for (const s of [1000, 2000, 4000, 8000]) {
    await sleep(s);
    if (await cozebilir(tur)) return cozerBildir(tur, true);
  }
}
function cozucuHata() {
  const tur = turOf(codec);
  if (tur) {
    const now = performance.now();
    hatalar.push(now);
    while (now - hatalar[0] > 30000) hatalar.shift();
    if (hatalar.length >= 4) return bicimYok(tur);
  }
  resync();
}

// Chromium HEVC'nin boyutunu akıştan okumuyor: söylenmezse 1280×720 varsayıp büyük görüntünün yalnızca o köşesini
// gösteriyor. Bu yüzden boyut ayarda verilir, değişince çözücü yeniden ayarlanır.
async function configFor(c) {
  if (LINUX) {
    if (!(await linuxCozer)[turOf(c) || "h264"]) return null;
    const cfg = { codec: c, optimizeForLatency: true, description: baslik };
    if (gorunen) [cfg.codedWidth, cfg.codedHeight] = gorunen;
    return cfg;
  }
  for (const hardwareAcceleration of ["prefer-hardware", "no-preference"]) {
    const cfg = { codec: c, optimizeForLatency: true, hardwareAcceleration };
    if (gorunen) [cfg.codedWidth, cfg.codedHeight] = gorunen;
    try {
      if ((await VideoDecoder.isConfigSupported(cfg)).supported) return cfg;
    } catch {}
  }
  return null;
}

function newDecoder() {
  if (dec && dec.state !== "closed") { try { dec.close(); } catch {} }
  dec = new VideoDecoder({ output: onFrame, error: cozucuHata });
  codec = "";
  verilen = cikan = 0;
}

// Çözücü hata verdi: baştan kur, yayıncıdan anahtar kare iste.
function resync() {
  waitKey = true;
  newDecoder();
  invoke("yayin_anahtar").catch(() => {});
}

function onFrame(f) {
  if (pending) pending.close();
  pending = f;
  stat.frames++;
  cikan++;
  if (!drawing) { drawing = true; requestAnimationFrame(draw); }
}

function draw() {
  drawing = false;
  const f = pending;
  pending = null;
  if (!f) return;
  // HEVC'de çözücü görünen boyutu bildirmiyor (varsayılan 1280×720) ve kodlama fazlalığını kırpmıyor: boyut SPS'ten alınır.
  const v = f.visibleRect;
  let en = v.width, boy = v.height;
  if (gorunen && codec.startsWith("hev1") && en >= gorunen[0] && en - gorunen[0] < 64 && boy >= gorunen[1] && boy - gorunen[1] < 64) [en, boy] = gorunen;
  if (canvas.width !== en || canvas.height !== boy) {
    canvas.width = en;
    canvas.height = boy;
  }
  g.drawImage(f, 0, 0, (f.displayWidth * en) / v.width, (f.displayHeight * boy) / v.height, 0, 0, en, boy);
  f.close();
  if (!shown) { shown = true; $("durum").hidden = true; }
}

async function loop() {
  while (alive) {
    let buf;
    try {
      buf = new Uint8Array(await invoke("yayin_kare"));
    } catch {
      await sleep(500);
      continue;
    }
    const st = buf[0];
    if (st === 2) {
      status("Görüşme bitti.", true);
      document.body.classList.add("bitti");
      return;
    }
    if (st === 1 && buf.length === 1) {
      if (!ended) {
        ended = true;
        document.body.classList.add("bitti");
        status("Yayın sona erdi. Yeniden başlarsa burada görünecek.", true);
        resync();
      }
      continue;
    }
    if (st === 3 && buf.length === 1) {
      status("Yayıncıyla doğrudan bağlantı kurulamadı. Görüntü, başka bir üyenin internetini doldurup onun sesini bozmasın diye aracı üzerinden gönderilmiyor. Sesli görüşme aracı üzerinden sürüyor; bağlantı kurulunca görüntü kendiliğinden gelir.");
      continue;
    }
    if (ended) {
      ended = false;
      document.body.classList.remove("bitti");
      status("Görüntü bekleniyor…");
    }
    const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    let i = 1;
    while (i + 9 <= buf.length) {
      const len = dv.getUint32(i);
      const key = buf[i + 4] === 1;
      const ts = dv.getUint32(i + 5);
      const data = buf.subarray(i + 9, i + 9 + len);
      i += 9 + len;
      stat.bytes += len;
      if (key) {
        const c = codecOf(data);
        const tur = c ? turOf(c) : "";
        if (info.ben && tur && !cozer[tur]) {
          waitKey = true;
          codec = "";
          status(t("Yayının {0} ile gidiyor ama bu bilgisayar bu biçimi çözemiyor. {0} çözebilen izleyiciler yayını görüyor.", TURLER[tur].ad), true);
          continue;
        }
        let ayni = true;
        if (LINUX && c) {
          let y;
          try { y = webkitKare.baslik(data, c); } catch { continue; }
          ayni = String(y) === String(baslik);
          baslik = y;
        }
        if (c && (!ayni || c !== codec || String(gorunen) !== boyut || dec.state !== "configured")) {
          const cfg = await configFor(c);
          if (!cfg) {
            if (tur) {
              // Eski sürüm yayıncılar HEVC'de bu bildirimle H.264'e döner.
              if (cozer[tur]) bicimYok(tur);
              waitKey = true;
              codec = "";
              status(TURLER[tur].yok);
              continue;
            }
            status(LINUX ? "Bu bilgisayarda H.264 çözücü yok. GStreamer'ın libav eklentisini (gstreamer1.0-libav) kurup GOS'u yeniden aç."
              : `Bu bilgisayar bu yayını çözemiyor (${c}). Windows ve Microsoft Edge WebView2 güncel mi?`, true);
            continue;
          }
          if (dec.state === "closed") newDecoder();
          dec.configure(cfg);
          codec = c;
          boyut = String(gorunen);
          decodeOn = LINUX ? "" : cfg.hardwareAcceleration === "prefer-hardware" ? "gpu" : "cpu"; // WebKitGTK nerede çözdüğünü söylemez
        }
        if (codec) waitKey = false;
      }
      if (waitKey || !codec) continue;
      // Ağ takılması sonrası birikmiş kareler bir anda gelir; çözücü bunları gösterilenden hızlı çözüp yetişir (yalnızca
      // en yenisi çizilir). Ancak ~1 sn birikirse yetişemiyor demektir: elindekileri göstermeyi sürdürürken yayıncıdan
      // anahtar kare istenir ve ona atlanır (çözücüyü yeniden kurmak görüntüyü daha uzun keserdi).
      if (!key && dec.decodeQueueSize > Math.max(30, (info && info.fps) || 60)) {
        waitKey = true;
        invoke("yayin_anahtar").catch(() => {});
        continue;
      }
      try {
        dec.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts * 1000, data: LINUX ? webkitKare.kare(data, codec) : data }));
        if (!verilen++) ilkVerilen = performance.now();
      } catch {
        cozucuHata();
      }
    }
  }
}

// Ölçüm: gelen kare hızı ve veri hızı
setInterval(() => {
  if (turOf(codec) && verilen > 30 && cikan === 0 && performance.now() - ilkVerilen > 4000) bicimYok(turOf(codec));
  const now = performance.now();
  const s = (now - stat.t) / 1000;
  const fps = Math.round(stat.frames / s);
  const mbps = (stat.bytes * 8) / s / 1e6;
  stat.frames = 0; stat.bytes = 0; stat.t = now;
  $("olcum").textContent = ended ? "" : `${fps} FPS · ${mbps.toFixed(1)} Mbps` + (decodeOn === "gpu" ? " · ekran kartı" : decodeOn === "cpu" ? " · işlemci" : "") + (turOf(codec) ? ` · ${TURLER[turOf(codec)].ad}` : codec ? " · H.264" : "");
  $("olcum").title = decodeOn === "cpu"
    ? "Görüntü işlemciyle çözülüyor (ekran kartı bu biçimi çözemiyor). Yüksek çözünürlükte bilgisayarı yorabilir; daha düşük kalite iste."
    : LINUX ? "Gelen kare hızı ve veri hızı" : "Gelen kare hızı ve veri hızı. Görüntü ekran kartıyla çözülüyor (Görev Yöneticisi'nde GPU → \"Video Decode\" grafiği).";
  if (canvas.width > 2) $("bicim").textContent = `${canvas.width}×${canvas.height}` + (info && info.fps ? ` · en fazla ${info.fps} FPS` : "");
  bilgiTazele();
}, 1000);

// Yayıncı kare hızını ya da sesi değiştirip yayını yeniden başlatabilir: pencere açıkken bilgiler güncel kalsın.
let tazeleniyor = false;
async function bilgiTazele() {
  if (!info || tazeleniyor) return;
  tazeleniyor = true;
  try {
    const b = await invoke("yayin_bilgi");
    if (b) {
      info.fps = b.fps;
      if (!info.ben && b.ses !== info.ses) {
        info.ses = b.ses;
        $("ses-kutu").hidden = !b.ses;
        if (b.ses) applyVol();
      }
    }
  } catch {}
  tazeleniyor = false;
}

// ── Denetimler ───────────────────────────────────────────────
let hideTimer = 0;
function wake() {
  document.body.classList.remove("gizli");
  clearTimeout(hideTimer);
  hideTimer = setTimeout(() => {
    if (!$("ust").matches(":hover")) document.body.classList.add("gizli");
  }, 2500);
}
document.addEventListener("mousemove", wake);
document.addEventListener("mousedown", wake);

async function toggleFull() {
  const full = !(await win.isFullscreen());
  await win.setFullscreen(full);
  $("tam").querySelector("use").setAttribute("href", full ? "#i-unfull" : "#i-full");
  $("tam").title = full ? "Tam ekrandan çık (Esc)" : "Tam ekran (F ya da çift tıkla)";
}
$("tam").addEventListener("click", toggleFull);
canvas.addEventListener("dblclick", toggleFull);
$("kapat").addEventListener("click", () => win.close());

let vol = Number(window.GOS_YAYIN_SES ?? 100);
let muted = false;
function applyVol() {
  const v = muted ? 0 : vol;
  $("ses").value = String(vol);
  $("sustur").querySelector("use").setAttribute("href", v === 0 ? "#i-mute" : "#i-volume");
  $("sustur").title = muted ? "Yayın sesini aç (M)" : "Yayın sesini kapat (M)";
  invoke("yayin_ses", { deger: v / 100 }).catch(() => {});
}
$("ses").addEventListener("input", () => {
  vol = Number($("ses").value);
  muted = false;
  invoke("veri_yaz", { ad: "yayin-ses", deger: vol }).catch(() => {});
  applyVol();
});
$("sustur").addEventListener("click", () => { muted = !muted; applyVol(); });

// Ekran görüntüsü / kayıt kısayolu: GOS penceresi öndeyken sistemden gelmeyen tuşları pencere bildirir
// (gui/src/anlik.rs). Liste yalnızca bu tuşları içerir; pencere odak aldıkça tazelenir.
let kisayollar = [];
const kisayolTazele = () => invoke("kisayollar").then((k) => { kisayollar = k.filter(Boolean); }).catch(() => {});
kisayolTazele();
addEventListener("focus", kisayolTazele);
document.addEventListener("keydown", (e) => {
  if (e.repeat || !kisayollar.length) return;
  const mod = (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
  if (kisayollar.some((k) => k.vk === e.keyCode && k.mod === mod)) {
    e.preventDefault();
    invoke("kisayol_tus", { vk: e.keyCode, degistirici: mod }).catch(() => {});
  }
}, true);

document.addEventListener("keydown", async (e) => {
  if (e.target instanceof HTMLInputElement && e.key !== "Escape") return;
  if (e.key === "f" || e.key === "F") toggleFull();
  else if (e.key === "Escape" && (await win.isFullscreen())) toggleFull();
  else if ((e.key === "m" || e.key === "M") && !$("ses-kutu").hidden) { muted = !muted; applyVol(); }
});

(async () => {
  if (typeof VideoDecoder === "undefined") {
    status(LINUX ? "Bu bilgisayardaki WebKitGTK sürümü video çözmeyi desteklemiyor. Sistemini güncelle ya da GOS'un AppImage sürümünü kullan."
      : "Bu bilgisayardaki WebView2 sürümü video çözmeyi desteklemiyor. Microsoft Edge WebView2'yi güncelle.", true);
    return;
  }
  try {
    [cozer.hevc, cozer.av1] = await Promise.all([cozebilir("hevc"), cozebilir("av1")]);
    info = await invoke("yayin_izle", { hevc: cozer.hevc, av1: cozer.av1 });
    for (const tur of Object.keys(cozer)) if (!cozer[tur]) yenidenSor(tur);
  } catch (e) {
    status(String(e), true);
    return;
  }
  $("ad").textContent = info.ad;
  document.title = t("{0} — ekran paylaşımı · Ghost of 50cr4735", info.ad);
  if (info.genislik) $("bicim").textContent = `${info.genislik}×${info.yukseklik} · ${info.fps} FPS`;
  $("ses-kutu").hidden = !info.ses;
  if (info.ses) applyVol();
  status(info.genislik ? "Görüntü bekleniyor…" : "Yayın bekleniyor…");
  wake();
  newDecoder();
  loop();
})();

window.addEventListener("beforeunload", () => { alive = false; });
