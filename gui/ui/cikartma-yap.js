// Çıkartma yapma penceresi: resimden, GIF'ten ya da videonun kısa bir parçasından; istenirse sesli. sohbet.js gerekince
// yükler. Kareler burada kırpılıp WebP'ye çevrilir, tek dosyada Rust birleştirir (gui/src/yazisma.rs, cikartma_yap).
"use strict";

const cikartmaYap = (() => {
  const EN_UZUN = 6, HIZ = 12; // saniye, saniyedeki kare
  const DOSYA_EN_COK = 150e6, BOY_EN_COK = 950e3; // seçilen dosya; ortaya çıkan çıkartma (yazisma.rs'nin sınırından küçük)
  const DUZEYLER = [[384, 0.72], [384, 0.55], [320, 0.5], [256, 0.45], [192, 0.4]]; // hareketli çıkartma: kenar, kalite
  const RITIM = 48000;

  let d = null; // pencere
  let s = null; // yapılan çıkartma; pencere kapanınca null
  let acilis = 0; // son açılan dosyanın sırası: arada pencere kapanır ya da başkası seçilirse önceki bırakılır
  let bitince = null;
  const q = (secici) => d.querySelector(secici);
  const uyar = (e) => toast(e instanceof Error ? "Çıkartma hazırlanamadı." : String(e), "warn");

  function kur() {
    const secenek = (ad, l) => `<div class="cy-secenek" role="radiogroup" data-ad="${ad}">${l.map(([k, yazi]) => `<button type="button" role="radio" data-k="${k}">${yazi}</button>`).join("")}</div>`;
    const kaydirgac = (ad, yazi) => `<label class="fx-slider cy-${ad}"><span>${yazi} <b class="mono"></b></span><input type="range" min="0" max="100" step="1" value="0"></label>`;
    d = el("dialog", "uyg-ayar cy-pencere koyu");
    d.innerHTML = `
      <div class="ua-ust"><h2>Çıkartma yap</h2><button class="ua-kapat" type="button" title="Kapat" aria-label="Kapat"><svg><use href="#i-x"/></svg></button></div>
      <button class="cy-sec" type="button"><svg><use href="#i-image"/></svg><b>Resim ya da video seç</b><small>GIF de olur. Videonun en çok 6 saniyesi alınır.</small></button>
      <div class="cy-is" hidden>
        <div class="cy-tuval"><canvas width="512" height="512"></canvas></div>
        ${secenek("sekil", [["kare", "Kare"], ["yuvarlak", "Yuvarlak"], ["tam", "Tamamı"]])}
        ${kaydirgac("olcek", "Yakınlaştır")}
        ${kaydirgac("bas", "Başlangıç")}
        ${kaydirgac("uzun", "Uzunluk")}
        <input class="cy-yazi" type="text" maxlength="40" placeholder="Üstüne yazı (isteğe bağlı)">
        <div class="label">Ses</div>
        ${secenek("ses", [["yok", "Sessiz"], ["video", "Videonun sesi"], ["dosya", "Ses dosyası…"], ["kayit", "Mikrofonla kaydet"]])}
        <div class="cy-ses" hidden><button class="icon-btn cy-dinle" type="button" title="Dinle" aria-label="Dinle"><svg><use href="#i-play"/></svg></button><span></span></div>
        ${kaydirgac("sesbas", "Sesin başlangıcı")}
        <div class="ua-ikili"><button class="btn soft cy-baska" type="button">Başka dosya</button><button class="btn primary cy-kaydet" type="button"><span>Çıkartmayı kaydet</span></button></div>
      </div>
      <input class="cy-dosya" type="file" accept="image/*,video/*" hidden><input class="cy-sesdosya" type="file" accept="audio/*,video/*" hidden>`;
    document.body.append(d);
    pencereKur(d);
    d.addEventListener("close", () => { acilis++; aciliyor(false); birak(); videoBirak(); });
    for (const b of [q(".cy-sec"), q(".cy-baska")]) b.addEventListener("click", () => q(".cy-dosya").click());
    q(".cy-dosya").addEventListener("change", (e) => { const f = e.target.files[0]; e.target.value = ""; if (f) ac(f); });
    q(".cy-sesdosya").addEventListener("change", (e) => { const f = e.target.files[0]; e.target.value = ""; if (f) sesDosyasi(f); });
    for (const b of d.querySelectorAll('[data-ad="sekil"] button')) b.addEventListener("click", () => { s.sekil = b.dataset.k; ciz(); });
    for (const b of d.querySelectorAll('[data-ad="ses"] button')) b.addEventListener("click", () => sesSec(b.dataset.k));
    q(".cy-yazi").addEventListener("input", (e) => { s.yazi = e.target.value.trim(); ciz(); });
    q(".cy-dinle").addEventListener("click", dinle);
    q(".cy-kaydet").addEventListener("click", kaydet);
    const oynat = (ad, is) => q(`.cy-${ad} input`).addEventListener("input", (e) => { is(Number(e.target.value)); ciz(); });
    oynat("olcek", (v) => { s.olcek = v / 100; });
    oynat("bas", (v) => { s.bas = v / 100; if (s.video) s.video.currentTime = s.bas; else parcaIste(s); });
    oynat("uzun", (v) => { s.uzun = v / 100; });
    oynat("sesbas", (v) => { s.ses.bas = v / 100; });
    tuvalKur(q("canvas"));
  }

  /** Sürükleyerek yer, tekerlek ya da iki parmakla ölçek */
  function tuvalKur(t) {
    const p = new Map();
    let ara = 0;
    t.addEventListener("pointerdown", (e) => { t.setPointerCapture(e.pointerId); p.set(e.pointerId, [e.clientX, e.clientY]); ara = 0; });
    for (const ad of ["pointerup", "pointercancel"]) t.addEventListener(ad, (e) => { p.delete(e.pointerId); ara = 0; });
    t.addEventListener("pointermove", (e) => {
      const once = p.get(e.pointerId);
      if (!once || !s || s.sekil === "tam") return;
      p.set(e.pointerId, [e.clientX, e.clientY]);
      const en = t.getBoundingClientRect().width;
      if (p.size === 1) { s.x += (e.clientX - once[0]) / en; s.y += (e.clientY - once[1]) / en; }
      if (p.size === 2) {
        const [a, b] = [...p.values()], u = Math.hypot(a[0] - b[0], a[1] - b[1]);
        if (ara) s.olcek = Math.max(1, Math.min(4, s.olcek * u / ara));
        ara = u;
      }
      ciz();
    });
    t.addEventListener("wheel", (e) => {
      if (!s || s.sekil === "tam") return;
      e.preventDefault();
      s.olcek = Math.max(1, Math.min(4, s.olcek * (e.deltaY < 0 ? 1.08 : 1 / 1.08)));
      ciz();
    }, { passive: false });
  }

  function birak() {
    if (!s) return;
    if (s.kaydediyor) { invoke("sesli_bitir", { at: true }).catch(() => {}); clearTimeout(s.z); }
    sus();
    temizle(s);
    s = null;
  }
  function temizle(y) {
    y.video?.pause();
    y.video?.removeAttribute("src");
    y.baglam?.close().catch(() => {});
    URL.revokeObjectURL(y.url);
    for (const k of y.kareler || []) k.resim.close?.();
  }
  const videoBirak = () => { if (LINUX && !d.open) invoke("cikartma_video_birak").catch(() => {}); };

  // ── Dosyayı açma ─────────────────────────────────────────────
  /** Uzun videoda birkaç saniye sürebilir. */
  function aciliyor(evet) {
    for (const [dugme, yazi, ad] of [[q(".cy-sec"), q(".cy-sec b"), "Resim ya da video seç"], [q(".cy-baska"), q(".cy-baska"), "Başka dosya"]]) {
      dugme.disabled = evet;
      put(yazi, evet ? "Açılıyor…" : ad);
    }
  }
  async function ac(f) {
    if (f.size > DOSYA_EN_COK) return toast("Dosya çok büyük (en fazla 150 MB)", "warn");
    const no = ++acilis;
    const y = { dosya: f, url: URL.createObjectURL(f), video: null, kareler: null, kare: 0, sure: 0, sekil: "kare", olcek: 1, x: 0, y: 0, yazi: "", bas: 0, uzun: 0, ses: { tur: "yok", pcm: null, bas: 0, ad: "" } };
    aciliyor(true);
    let acildi = false;
    // Telefonun seçicisinden gelen dosya ilk anda okunamayabiliyor
    for (const ms of ANDROID ? [0, 400, 1200] : [0]) {
      await new Promise((r) => setTimeout(r, ms));
      if (no === acilis) acildi = await (f.type.startsWith("video/") ? videoAc : resimAc)(y).then(() => true, () => false);
      if (acildi || no !== acilis) break;
    }
    if (no === acilis) aciliyor(false);
    if (!acildi || no !== acilis) {
      temizle(y);
      videoBirak();
      if (no === acilis) toast("Bu dosya açılamadı. Başka bir resim ya da video dene.", "warn");
      return;
    }
    birak();
    s = y;
    setHidden(q(".cy-sec"), true);
    setHidden(q(".cy-is"), false);
    q(".cy-yazi").value = "";
    if (s.video) videoOyna();
    ciz();
  }
  async function resimAc(y) {
    if (/^image\/(gif|webp|png|apng|avif)$/.test(y.dosya.type) && await hareketliAc(y)) return;
    let r;
    try { r = await createImageBitmap(y.dosya); } catch { // SVG
      r = new Image();
      r.src = y.url;
      await r.decode();
    }
    y.kareler = [{ resim: r, ms: 0 }];
    boyutla(y, r.width || 512, r.height || 512);
  }
  /** Hareketli resmin kareleri; tek kareliyse false */
  async function hareketliAc(y) {
    try {
      const b = await y.dosya.arrayBuffer(), l = [];
      let toplam = 0, son = null;
      for await (const { resim, en, boy, ms } of typeof ImageDecoder === "undefined" ? gifKareleri(new Uint8Array(b)) : cozucuKareleri(b, y.dosya.type)) {
        // Çok sık kareler birleştirilir
        if (son && son.ms < 1000 / HIZ - 8) son.ms += ms;
        else {
          const k = Math.min(1, 512 / Math.min(en, boy));
          son = { ms, resim: await createImageBitmap(resim, { resizeWidth: Math.max(1, Math.round(en * k)), resizeHeight: Math.max(1, Math.round(boy * k)) }) };
          l.push(son);
        }
        toplam += ms;
        if (toplam >= EN_UZUN * 1000) break;
      }
      if (l.length < 2) return false;
      y.kareler = l;
      y.uzun = Math.min(EN_UZUN, toplam / 1000);
      boyutla(y, l[0].resim.width, l[0].resim.height);
      return true;
    } catch { return false; }
  }
  async function* cozucuKareleri(data, type) {
    const c = new ImageDecoder({ data, type });
    try {
      await c.tracks.ready;
      await c.completed;
      const n = c.tracks.selectedTrack.frameCount;
      for (let i = 0; i < n && n > 1; i++) {
        const { image } = await c.decode({ frameIndex: i });
        try { yield { resim: image, en: image.displayWidth, boy: image.displayHeight, ms: Math.max(20, Math.round((image.duration || 100000) / 1000)) }; } finally { image.close(); }
      }
    } finally { c.close(); }
  }
  /** Sayfa motorunun ayıramadığı GIF'in kareleri (Linux'ta ImageDecoder yok) */
  function* gifKareleri(b) {
    const u16 = (p) => b[p] | b[p + 1] << 8, en = u16(6), boy = u16(8);
    if (b[0] !== 0x47 || !en || !boy || en * boy > 25e6) return;
    const t = document.createElement("canvas"), c = t.getContext("2d");
    t.width = en;
    t.height = boy;
    const resim = c.createImageData(en, boy), px = new Uint32Array(resim.data.buffer);
    let p = 13, ms = 100, saydam = -1, sonra = 0;
    const tablo = (bay) => {
      if (!(bay & 128)) return null;
      const r = new Uint32Array(256), n = 2 << (bay & 7);
      for (let i = 0; i < n; i++, p += 3) r[i] = 0xff000000 | b[p + 2] << 16 | b[p + 1] << 8 | b[p];
      return r;
    };
    const genel = tablo(b[10]);
    while (p < b.length) {
      const tur = b[p++];
      if (tur === 0x21) {
        if (b[p++] === 0xf9) {
          const sure = u16(p + 2) * 10;
          sonra = b[p + 1] >> 2 & 7;
          ms = sure > 10 ? sure : 100;
          saydam = b[p + 1] & 1 ? b[p + 4] : -1;
        }
        while (b[p]) p += b[p] + 1;
        p++;
      } else if (tur === 0x2c) {
        const x0 = u16(p), y0 = u16(p + 2), w = u16(p + 4), h = u16(p + 6), bay = b[p + 8];
        p += 9;
        const renk = tablo(bay) || genel, enAz = b[p++], veri = [];
        for (; b[p]; p += b[p] + 1) veri.push(b.subarray(p + 1, p + 1 + b[p]));
        p++;
        if (!renk || !w || !h || w * h > 25e6 || enAz > 8) return;
        const ix = gifCoz(veri, enAz, w * h), geri = sonra === 3 ? px.slice() : null;
        // İç içe yazılmış satırlar: önce her 8. satır, sonra araları
        const satirlar = bay & 64 ? [[0, 8], [4, 8], [2, 4], [1, 2]].flatMap(([a, k]) => Array.from({ length: Math.ceil(Math.max(0, h - a) / k) }, (_, i) => a + i * k)) : null;
        for (let i = 0, s = 0; i < ix.length; s++) {
          const y = y0 + (satirlar ? satirlar[s] : s);
          for (let x = x0; x < x0 + w && i < ix.length; x++, i++) if (ix[i] !== saydam && x < en && y < boy) px[y * en + x] = renk[ix[i]];
        }
        c.putImageData(resim, 0, 0);
        yield { resim: t, en, boy, ms };
        if (geri) px.set(geri);
        else if (sonra === 2) for (let y = y0; y < Math.min(boy, y0 + h); y++) px.fill(0, y * en + Math.min(en, x0), y * en + Math.min(en, x0 + w));
        ms = 100;
        saydam = -1;
        sonra = 0;
      } else return;
    }
  }
  /** GIF'in LZW ile sıkıştırılmış renk numaraları */
  function gifCoz(veri, enAz, n) {
    const o = new Uint8Array(n), onceki = new Uint16Array(4096), son = new Uint8Array(4096), yigin = new Uint8Array(4097), sil = 1 << enAz;
    let tampon = 0, kac = 0, q = 0, boy = enAz + 1, sonraki = sil + 2, eski = -1, ilk = 0;
    for (const v of veri) for (const x of v) {
      tampon |= x << kac;
      kac += 8;
      while (kac >= boy) {
        const kod = tampon & (1 << boy) - 1;
        tampon >>>= boy;
        kac -= boy;
        if (kod === sil) { boy = enAz + 1; sonraki = sil + 2; eski = -1; continue; }
        if (kod === sil + 1 || kod > sonraki || (eski < 0 && kod > sil)) return o.subarray(0, q);
        let k = kod, s = 0;
        if (kod === sonraki && eski >= 0) { yigin[s++] = ilk; k = eski; }
        for (; k > sil; k = onceki[k]) yigin[s++] = son[k];
        yigin[s++] = ilk = k;
        while (s && q < n) o[q++] = yigin[--s];
        if (q >= n) return o;
        if (eski >= 0 && sonraki < 4096) {
          onceki[sonraki] = eski;
          son[sonraki++] = ilk;
          if (sonraki === 1 << boy && boy < 12) boy++;
        }
        eski = kod;
      }
    }
    return o.subarray(0, q);
  }
  async function videoAc(y) {
    if (LINUX) return videoAcLinux(y);
    const v = document.createElement("video");
    v.muted = v.playsInline = true;
    v.preload = "auto";
    v.src = y.url;
    await new Promise((tamam, hata) => {
      v.onloadeddata = tamam;
      v.onerror = () => hata(0);
      setTimeout(() => hata(0), 15000);
    });
    if (!v.videoWidth || !Number.isFinite(v.duration)) throw 0;
    y.video = v;
    y.sure = v.duration;
    y.uzun = Math.min(3, y.sure);
    boyutla(y, v.videoWidth, v.videoHeight);
  }
  /** Linux'ta <video> istenen ana gidince bozuk kare veriyor: seçilen parçanın kareleri hazır alınır, GIF gibi gösterilir. */
  async function videoAcLinux(y) {
    const [sure, en, boy] = await invoke("cikartma_video", new Uint8Array(await y.dosya.arrayBuffer()));
    y.sure = sure;
    y.uzun = Math.min(3, sure);
    boyutla(y, en, boy);
    y.kareler = await parcaAl(0);
  }
  async function parcaAl(bas) {
    const b = new Uint8Array(await invoke("cikartma_kareler", { bas, uzun: EN_UZUN, hiz: HIZ })), g = new DataView(b.buffer, b.byteOffset), l = [];
    for (let p = 0, n; p < b.length; p += 4 + n) {
      n = g.getUint32(p, true);
      l.push({ ms: Math.round(1000 / HIZ), resim: await createImageBitmap(new Blob([b.subarray(p + 4, p + 4 + n)], { type: "image/jpeg" })) });
    }
    return l;
  }
  /** Videonun başlangıcı değişti: o parça alınır. Kaydırgaç kayarken aradakiler atlanır; kaydetme sonuncuyu bekler. */
  function parcaIste(y) {
    const { bas, parca } = y, eskidi = () => y !== s || y.bas !== bas;
    y.parca = (async () => {
      await parca;
      if (eskidi()) return;
      await new Promise((r) => setTimeout(r, 120));
      if (eskidi()) return;
      const l = await parcaAl(bas), birakilan = eskidi() ? l : y.kareler;
      if (birakilan !== l) { y.kareler = l; y.kare = -1; ciz(); }
      for (const k of birakilan) k.resim.close();
    })().catch(() => {});
  }
  /** Gösterilecek kareler: Linux'taki videoda alınanların seçilen uzunluğu */
  const kesit = (y) => (y.sure ? y.kareler.slice(0, Math.max(1, Math.round(y.uzun * HIZ))) : y.kareler);
  function boyutla(y, en, boy) { y.en = en; y.boy = boy; }

  // ── Çizim ────────────────────────────────────────────────────
  /** Çıkartmanın kenarları: `tam` ise resmin kendi oranı */
  function olcu(kenar) {
    if (s.sekil !== "tam") return [kenar, kenar];
    const k = kenar / Math.max(s.en, s.boy);
    return [Math.max(2, Math.round(s.en * k)), Math.max(2, Math.round(s.boy * k))];
  }
  function kareCiz(t, resim, kenar) {
    const [en, boy] = olcu(kenar), c = t.getContext("2d");
    if (t.width !== en || t.height !== boy) { t.width = en; t.height = boy; } else c.clearRect(0, 0, en, boy);
    c.imageSmoothingQuality = "high";
    c.save();
    if (s.sekil === "tam") c.drawImage(resim, 0, 0, en, boy);
    else {
      const k = kenar / Math.min(s.en, s.boy) * s.olcek, w = s.en * k, h = s.boy * k;
      // Kaydırılınca kenarda boşluk kalmasın
      const sinir = (v, u) => { const cok = (u / kenar - 1) / 2; return Math.max(-cok, Math.min(cok, v)); };
      s.x = sinir(s.x, w);
      s.y = sinir(s.y, h);
      c.beginPath();
      if (s.sekil === "yuvarlak") c.arc(kenar / 2, kenar / 2, kenar / 2, 0, 7);
      else c.roundRect(0, 0, kenar, kenar, kenar * 0.08);
      c.clip();
      c.drawImage(resim, (kenar - w) / 2 + s.x * kenar, (kenar - h) / 2 + s.y * kenar, w, h);
    }
    c.restore();
    if (!s.yazi) return;
    let punto = boy * 0.17;
    const tip = (p) => `800 ${p}px ${LINUX ? '"GOS Emoji"' : '"Segoe UI"'}, system-ui, sans-serif`;
    c.font = tip(punto);
    punto = Math.min(punto, punto * en * 0.92 / c.measureText(s.yazi).width);
    c.font = tip(punto);
    c.textAlign = "center";
    c.textBaseline = "alphabetic";
    c.lineJoin = "round";
    c.lineWidth = punto * 0.2;
    c.strokeStyle = "#10141c";
    c.fillStyle = "#fff";
    const alt = boy * (s.sekil === "yuvarlak" ? 0.86 : 0.93);
    c.strokeText(s.yazi, en / 2, alt);
    c.fillText(s.yazi, en / 2, alt);
  }

  const saniye = (v) => t("{0} sn", v.toLocaleString(i18n.locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }));
  /** Kaydırgacın sınırları, değeri ve yazısı (yüzde bir hassasiyetle) */
  function kaydirgac(ad, gor, az, cok, deger, yazi) {
    const k = q(".cy-" + ad), i = k.querySelector("input");
    setHidden(k, !gor);
    if (!gor) return;
    i.min = Math.round(az * 100);
    i.max = Math.round(cok * 100);
    i.value = Math.round(deger * 100);
    i.style.setProperty("--p", `${cok > az ? (deger - az) / (cok - az) * 100 : 0}%`);
    putRaw(k.querySelector("b"), yazi);
  }

  function ciz() {
    if (!s || s.isliyor) return;
    for (const [ad, k] of [["sekil", s.sekil], ["ses", s.ses.tur]]) {
      for (const b of d.querySelectorAll(`[data-ad="${ad}"] button`)) b.setAttribute("aria-checked", String(b.dataset.k === k));
    }
    setHidden(q('[data-ad="ses"] [data-k="video"]'), !s.sure);
    kaydirgac("olcek", s.sekil !== "tam", 1, 4, s.olcek, i18n.pct(Math.round(s.olcek * 100)));
    const { sure } = s;
    if (sure) s.uzun = Math.min(s.uzun, Math.max(0.3, sure - s.bas));
    kaydirgac("bas", sure > 0.8, 0, Math.max(0, sure - 0.5), s.bas, saniye(s.bas));
    kaydirgac("uzun", sure > 0.8, 0.5, Math.min(EN_UZUN, sure - s.bas), s.uzun, saniye(s.uzun));
    const { pcm, tur } = s.ses, uzunSes = tur === "dosya" && pcm && pcm.length / RITIM > sesSiniri() + 0.2;
    kaydirgac("sesbas", uzunSes, 0, uzunSes ? pcm.length / RITIM - 0.5 : 0, s.ses.bas, saniye(s.ses.bas));
    const satir = q(".cy-ses");
    setHidden(satir, tur === "yok" || (tur === "video" && !!s.video));
    q(".cy-dinle").disabled = !s.kaydediyor && !(pcm || s.ses.taslak);
    q(".cy-dinle use").setAttribute("href", s.kaydediyor ? "#i-dur" : s.calan ? "#i-pause" : "#i-play");
    putRaw(satir.lastElementChild, s.kaydediyor ? `${tx("Kaydediliyor")} ${saniye(s.kaydediyor / 1000)}` : s.ses.taslak ? saniye(s.ses.taslak.sure / 1000) : s.ses.ad);
    if (!s.video) kareCiz(q("canvas"), (s.kareler[s.kare] || s.kareler[0]).resim, 512);
    else if (s.video.paused || s.video.seeking) kareCiz(q("canvas"), s.video, 512);
    if (s.kareler?.length > 1 && !s.oynuyor) { s.oynuyor = true; kareSur(s); }
  }
  /** Hazır karelerin önizlemesi (GIF, Linux'ta video) */
  function kareSur(y) {
    if (y !== s || y.isliyor) { y.oynuyor = false; return; }
    const l = kesit(y);
    y.kare = (y.kare + 1) % l.length;
    kareCiz(q("canvas"), l[y.kare].resim, 512);
    setTimeout(kareSur, l[y.kare].ms, y);
  }
  /** Videonun seçilen parçası döner durur. */
  function videoOyna() {
    const y = s, v = y.video;
    v.muted = y.ses.tur !== "video";
    v.currentTime = y.bas;
    v.play().catch(() => {});
    const sur = () => {
      if (y !== s || y.isliyor) return;
      if (v.currentTime >= y.bas + y.uzun || v.currentTime < y.bas - 0.3 || v.ended) { v.currentTime = y.bas; if (v.paused) v.play().catch(() => {}); }
      kareCiz(q("canvas"), v, 512);
      setTimeout(() => requestAnimationFrame(sur), 1000 / HIZ - 8);
    };
    sur();
  }

  // ── Ses ──────────────────────────────────────────────────────
  /** Ses, hareketli çıkartmada görüntüden uzun olmaz. */
  const sesSiniri = () => (s.video || s.kareler?.length > 1 ? s.uzun : EN_UZUN);
  function sus() {
    if (!s) return;
    if (s.calan) { try { s.calan.stop(); } catch {} }
    s.calan = null;
    if (s.ses.taslak) invoke("sesli_kumanda", { ne: "sus", deger: null }).catch(() => {});
  }
  function sesSec(tur) {
    sus();
    if (tur === "dosya") return q(".cy-sesdosya").click();
    if (tur === "kayit") return s.kaydediyor ? kayitBitir() : kayitBasla();
    if (s.kaydediyor) kayitBitir(true);
    if (tur === "video" && !s.video) return sesDosyasi(s.dosya, tur);
    s.ses = { tur, pcm: null, bas: 0, ad: "" };
    if (s.video) s.video.muted = tur !== "video";
    ciz();
  }
  /** Dosyadaki ses: tek kanal, 48 kHz; `bas`/`uzun` verilirse yalnızca orası */
  async function sesCoz(f, bas = 0, uzun = 600) {
    const c = new OfflineAudioContext(1, 1, RITIM), b = await c.decodeAudioData(await f.arrayBuffer());
    const n = Math.min(b.duration - bas, uzun);
    if (!(n > 0.05)) throw 0;
    const o = new OfflineAudioContext(1, Math.ceil(n * RITIM), RITIM), k = o.createBufferSource();
    k.buffer = b;
    k.connect(o.destination);
    k.start(0, bas, n);
    return (await o.startRendering()).getChannelData(0);
  }
  async function sesDosyasi(f, tur = "dosya") {
    const y = s;
    try {
      if (f.size > DOSYA_EN_COK) throw "Dosya çok büyük (en fazla 150 MB)";
      const pcm = await sesCoz(f);
      if (y !== s) return;
      s.ses = { tur, pcm, bas: 0, ad: tur === "video" ? tx("Videonun sesi") : f.name };
      if (s.video) s.video.muted = true;
    } catch (e) { toast(typeof e === "string" ? e : "Bu dosyada ses bulunamadı.", "warn"); }
    ciz();
  }
  async function kayitBasla() {
    const y = s;
    try { await invoke("sesli_basla", { ayarlar: settings() }); } catch (e) { return uyar(e); }
    if (y !== s) return invoke("sesli_bitir", { at: true }).catch(() => {});
    s.ses = { tur: "kayit", pcm: null, bas: 0, ad: "" };
    s.kaydediyor = 1;
    if (s.video) { s.video.muted = true; s.video.currentTime = s.bas; }
    const yokla = async () => {
      const k = await invoke("sesli_kayit").catch(() => null);
      if (y !== s || !s.kaydediyor) return;
      if (!k || k.ms >= sesSiniri() * 1000) return kayitBitir();
      s.kaydediyor = Math.max(1, k.ms);
      ciz();
      s.z = setTimeout(yokla, 100);
    };
    yokla();
  }
  async function kayitBitir(at = false) {
    const y = s;
    clearTimeout(y.z);
    y.kaydediyor = 0;
    const k = await invoke("sesli_bitir", { at }).catch(() => null);
    if (at || y !== s) return;
    if (k) s.ses.taslak = k; else { s.ses = { tur: "yok", pcm: null, bas: 0, ad: "" }; toast("Ses alınamadı; biraz daha uzun kaydet.", "warn"); }
    ciz();
  }
  /** Çıkartmaya girecek ses parçası */
  function sesParcasi() {
    const { tur, pcm, bas } = s.ses, a = Math.round((tur === "video" ? s.bas : bas) * RITIM);
    return pcm.subarray(a, a + Math.round(sesSiniri() * RITIM));
  }
  function dinle() {
    if (s.kaydediyor) return kayitBitir();
    if (s.ses.taslak) return invoke("sesli_cal", { hedef: { tur: "taslak", kim: "" }, id: "taslak", bas: 0, hiz: 1 }).catch(uyar);
    if (s.calan) { sus(); return ciz(); }
    const y = s, p = sesParcasi();
    if (!p.length) return; // videonun sesi görüntüsünden kısa
    const c = (y.baglam ??= new AudioContext()), b = c.createBuffer(1, p.length, RITIM), k = c.createBufferSource();
    b.copyToChannel(p, 0);
    k.buffer = b;
    k.connect(c.destination);
    k.onended = () => { if (y.calan === k) { y.calan = null; if (y === s) ciz(); } };
    y.calan = k;
    c.resume();
    k.start();
    if (y.video) y.video.currentTime = y.bas; else y.kare = -1;
    ciz();
  }

  // ── Kaydetme ─────────────────────────────────────────────────
  const ilerle = (yuzde) => put(q(".cy-kaydet span"), yuzde === null ? "Çıkartmayı kaydet" : t("Hazırlanıyor… {0}", i18n.pct(Math.round(yuzde))));

  /** Videonun kareleri: istenen anlara tek tek gidilir (oynatırken kare atlanabilirdi). */
  async function videoKareleri(y) {
    const v = y.video, n = Math.max(1, Math.round(y.uzun * HIZ)), l = [];
    v.pause();
    const k = Math.min(1, 512 / Math.min(y.en, y.boy)), en = Math.round(y.en * k), boy = Math.round(y.boy * k);
    for (let i = 0; i < n; i++) {
      const hedef = Math.min(v.duration - 0.02, y.bas + i / HIZ + 0.005);
      await new Promise((r) => {
        const z = setTimeout(r, 2500); // aynı yerdeyse "seeked" gelmeyebilir
        v.addEventListener("seeked", () => { clearTimeout(z); r(); }, { once: true });
        v.currentTime = hedef;
      });
      if (y !== s) throw "";
      l.push({ ms: Math.round(1000 / HIZ), resim: await createImageBitmap(v, { resizeWidth: en, resizeHeight: boy }) });
      ilerle(i / n * 55);
    }
    return l;
  }

  async function kaydet() {
    const y = s;
    if (y.isliyor) return;
    if (y.kaydediyor) await kayitBitir();
    sus();
    if (y !== s || y.isliyor) return;
    y.isliyor = true;
    q(".cy-is").inert = q(".cy-kaydet").disabled = q(".cy-baska").disabled = true;
    ilerle(0);
    let kareler = null;
    try {
      await y.parca;
      if (y !== s) return;
      const { tur } = y.ses;
      const pcm = tur === "video" && y.video ? await sesCoz(y.dosya, y.bas, y.uzun).catch(() => { throw "Bu videoda ses bulunamadı; \"Sessiz\"i seç."; }) : y.ses.pcm ? sesParcasi() : null;
      kareler = y.video ? await videoKareleri(y) : kesit(y);
      const veri = await topla(y, kareler);
      const ses = new Uint8Array(pcm ? pcm.length * 2 : 0), g = new DataView(ses.buffer);
      if (pcm?.length) sonlandir(pcm).forEach((v, i) => g.setInt16(i * 2, Math.max(-1, Math.min(1, v)) * 32767, true));
      const bas = new TextEncoder().encode(JSON.stringify({ kareler: veri.map(([v, ms]) => [v.length, ms]), ses: pcm ? pcm.length : 0, kayit: tur === "kayit" && !!y.ses.taslak }));
      const govde = new Uint8Array(4 + bas.length + veri.reduce((n, [v]) => n + v.length, 0) + ses.length);
      new DataView(govde.buffer).setUint32(0, bas.length, true);
      let p = 4;
      for (const v of [bas, ...veri.map(([v]) => v), ses]) { govde.set(v, p); p += v.length; }
      await invoke("cikartma_yap", govde);
      if (y !== s) return;
      d.close();
      toast("Çıkartman hazır.");
      bitince?.();
    } catch (e) {
      if (y === s && e !== "") uyar(e);
    } finally {
      if (y.video) for (const k of kareler || []) k.resim.close?.();
      y.isliyor = false;
      q(".cy-is").inert = q(".cy-kaydet").disabled = q(".cy-baska").disabled = false;
      ilerle(null);
      if (y === s && d.open) { if (y.video) videoOyna(); ciz(); }
    }
  }
  /** Ses birden kesilmesin: son 40 ms'de söner. */
  function sonlandir(pcm) {
    const o = Float32Array.from(pcm), n = Math.min(o.length, RITIM * 0.04);
    for (let i = 0; i < n; i++) o[o.length - 1 - i] *= i / n;
    return o;
  }
  /** Kareleri WebP'ye çevirir: hareketlide toplamı sınıra sığan en iyi düzey, birkaç karesinden kestirilerek seçilir. */
  async function topla(y, kareler) {
    const t = document.createElement("canvas");
    if (kareler.length === 1) {
      kareCiz(t, kareler[0].resim, 512);
      const v = await webpYap(t, 0.9);
      if (!v) throw "Çıkartma hazırlanamadı.";
      return [[v, 0]];
    }
    const cevir = async (k, [kenar, kalite]) => {
      kareCiz(t, k.resim, kenar);
      const v = await webpYap(t, kalite);
      if (!v) throw "Çıkartma hazırlanamadı.";
      return v;
    };
    for (const [i, dz] of DUZEYLER.entries()) {
      const son = i === DUZEYLER.length - 1;
      let ornek = 0;
      for (const o of [0.1, 0.4, 0.7, 0.95]) {
        ornek += (await cevir(kareler[Math.floor(o * kareler.length)], dz)).length / 4;
      }
      if (ornek * kareler.length > BOY_EN_COK * 0.92 && !son) continue;
      const l = [];
      let toplam = 0;
      for (const [j, k] of kareler.entries()) {
        const v = await cevir(k, dz);
        toplam += v.length;
        l.push([v, k.ms]);
        if (y !== s) throw "";
        ilerle((y.video ? 55 : 0) + (j / kareler.length) * (y.video ? 45 : 100));
      }
      if (toplam <= BOY_EN_COK || son) return l;
    }
  }

  return (is) => {
    if (!d) kur();
    bitince = is;
    setHidden(q(".cy-sec"), false);
    setHidden(q(".cy-is"), true);
    d.showModal();
  };
})();
