// Ekran görüntüsü / kayıt pencereleri. Bilgiler pencere açılırken `window.ANLIK` olarak gelir (gui/src/anlik.rs):
// { tur: "goruntu" | "video", sure_ms, boyut, sn, onizleme } ya da kayıt işareti için { tur: "kayit" }.
"use strict";
const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const a = window.ANLIK || {};
document.addEventListener("contextmenu", (e) => e.preventDefault());

const sure = (ms) => {
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
const boyut = (b) => (b >= 1 << 20 ? `${(b / (1 << 20)).toLocaleString(window.i18n?.locale(), { maximumFractionDigits: 1 })} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);

if (a.tur === "kayit") {
  // Kayıt işareti: geçen süre saniyede bir; nokta 0,8 sn'de bir yanıp söner (Windows'ta animasyonlar açıksa)
  $("kayit").hidden = false;
  const bas = performance.now();
  const nokta = $("kayit").querySelector("i");
  setInterval(() => { $("gecen").textContent = sure(performance.now() - bas); }, 1000);
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) setInterval(() => nokta.classList.toggle("sonuk"), 800);
} else {
  $("sec").hidden = false;
  const video = a.tur === "video";
  $("baslik").textContent = video ? "Ekran kaydı" : "Ekran görüntüsü";
  $("boyut").textContent = boyut(a.boyut || 0);
  if (video) {
    $("oynat").hidden = false;
    $("sure").hidden = false;
    $("sure").textContent = sure(a.sure_ms || 0);
  }
  if (a.onizleme) {
    invoke("anlik_onizleme").then((b) => {
      const img = $("onizleme");
      img.onload = () => { img.hidden = false; };
      img.src = URL.createObjectURL(new Blob([b], { type: "image/jpeg" }));
    }).catch(() => {});
  }

  let secildi = false;
  function sec(paylas) {
    if (secildi) return;
    secildi = true;
    $("paylas").disabled = $("sil").disabled = true;
    invoke("anlik_sec", { paylas }).catch(() => {});
  }
  $("paylas").addEventListener("click", () => sec(true));
  $("sil").addEventListener("click", () => sec(false));

  // Süre dolunca silinir; fare pencerenin üstündeyken süre durur.
  const geri = $("cubuk").animate([{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }], { duration: (a.sn || 10) * 1000, fill: "forwards" });
  geri.onfinish = () => sec(false);
  document.body.addEventListener("mouseenter", () => geri.pause());
  document.body.addEventListener("mouseleave", () => { if (!secildi) geri.play(); });
}
