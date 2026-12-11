"use strict";
// Ekran paylaşımı izleme penceresi: kareleri arka uçtan toplu çeker, WebCodecs ile (ekran kartında) çözer,
// her ekran yenilemesinde en son kareyi çizer. Gecikme için tampon yok: geride kalınırsa anahtar kareye atlanır.

const invoke = window.__TAURI__.core.invoke;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
const canvas = $("ekran");
const g = canvas.getContext("2d", { alpha: false, desynchronized: true });

let dec = null;
let codec = "";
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

// Anahtar karedeki SPS'ten çözücü kimliği: avc1.PPCCLL (profil, kısıtlar, seviye)
function codecOf(d) {
  for (let i = 0; i + 6 < d.length; i++) {
    if (d[i] === 0 && d[i + 1] === 0 && d[i + 2] === 1) {
      if ((d[i + 3] & 31) === 7) {
        const h = (b) => b.toString(16).padStart(2, "0");
        return "avc1." + h(d[i + 4]) + h(d[i + 5]) + h(d[i + 6]);
      }
      i += 2;
    }
  }
  return null;
}

/** Çözme nerede yapılıyor: "gpu" (ekran kartı), "cpu" (işlemci) */
let decodeOn = "";

async function configFor(c) {
  for (const hardwareAcceleration of ["prefer-hardware", "no-preference"]) {
    const cfg = { codec: c, optimizeForLatency: true, hardwareAcceleration };
    try {
      if ((await VideoDecoder.isConfigSupported(cfg)).supported) return cfg;
    } catch {}
  }
  return null;
}

function newDecoder() {
  if (dec && dec.state !== "closed") { try { dec.close(); } catch {} }
  dec = new VideoDecoder({ output: onFrame, error: () => resync() });
  codec = "";
}

// Çözücü hata verdi ya da geride kaldı: baştan kur, yayıncıdan anahtar kare iste.
function resync() {
  waitKey = true;
  newDecoder();
  invoke("yayin_anahtar").catch(() => {});
}

function onFrame(f) {
  if (pending) pending.close();
  pending = f;
  stat.frames++;
  if (!drawing) { drawing = true; requestAnimationFrame(draw); }
}

function draw() {
  drawing = false;
  const f = pending;
  pending = null;
  if (!f) return;
  if (canvas.width !== f.displayWidth || canvas.height !== f.displayHeight) {
    canvas.width = f.displayWidth;
    canvas.height = f.displayHeight;
  }
  g.drawImage(f, 0, 0);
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
        if (c && (c !== codec || dec.state !== "configured")) {
          const cfg = await configFor(c);
          if (!cfg) {
            status(`Bu bilgisayar bu yayını çözemiyor (${c}). Windows ve Microsoft Edge WebView2 güncel mi?`, true);
            continue;
          }
          if (dec.state === "closed") newDecoder();
          dec.configure(cfg);
          codec = c;
          decodeOn = cfg.hardwareAcceleration === "prefer-hardware" ? "gpu" : "cpu";
        }
        if (codec) waitKey = false;
      }
      if (waitKey || !codec) continue;
      // Çözücü yetişemiyor (~0,2 sn'lik birikme): baştan kur
      if (dec.decodeQueueSize > Math.max(12, ((info && info.fps) || 60) / 5)) { resync(); continue; }
      try {
        dec.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts * 1000, data }));
      } catch {
        resync();
      }
    }
  }
}

// Ölçüm: gelen kare hızı ve veri hızı
setInterval(() => {
  const now = performance.now();
  const s = (now - stat.t) / 1000;
  const fps = Math.round(stat.frames / s);
  const mbps = (stat.bytes * 8) / s / 1e6;
  stat.frames = 0; stat.bytes = 0; stat.t = now;
  $("olcum").textContent = ended ? "" : `${fps} FPS · ${mbps.toFixed(1)} Mbps` + (decodeOn === "gpu" ? " · ekran kartı" : decodeOn === "cpu" ? " · işlemci" : "");
  $("olcum").title = decodeOn === "cpu"
    ? "Görüntü işlemciyle çözülüyor (ekran kartı bu biçimi çözemiyor). Yüksek çözünürlükte bilgisayarı yorabilir; daha düşük kalite iste."
    : "Gelen kare hızı ve veri hızı. Görüntü ekran kartıyla çözülüyor (Görev Yöneticisi'nde GPU → \"Video Decode\" grafiği).";
  if (canvas.width > 2) $("bicim").textContent = `${canvas.width}×${canvas.height}` + (info && info.fps ? ` · en fazla ${info.fps} FPS` : "");
}, 1000);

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

let vol = Number(localStorage.getItem("yayin-ses") ?? 100);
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
  localStorage.setItem("yayin-ses", String(vol));
  applyVol();
});
$("sustur").addEventListener("click", () => { muted = !muted; applyVol(); });

document.addEventListener("keydown", async (e) => {
  if (e.target instanceof HTMLInputElement && e.key !== "Escape") return;
  if (e.key === "f" || e.key === "F") toggleFull();
  else if (e.key === "Escape" && (await win.isFullscreen())) toggleFull();
  else if ((e.key === "m" || e.key === "M") && !$("ses-kutu").hidden) { muted = !muted; applyVol(); }
});

(async () => {
  if (typeof VideoDecoder === "undefined") {
    status("Bu bilgisayardaki WebView2 sürümü video çözmeyi desteklemiyor. Microsoft Edge WebView2'yi güncelle.", true);
    return;
  }
  try {
    info = await invoke("yayin_izle");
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
