// Çalma penceresi. Çağrının bilgileri pencere açılırken `window.CAGRI` olarak gelir (gui/src/ekip.rs).
// Süre, zil ve pencerenin kapanması Rust'tadır.
"use strict";
const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const c = window.CAGRI || {};

$("ad").textContent = c.ad || "";
$("ekip").textContent = c.ekip_ad || "";
if (c.ekip === "hat") $("alt").textContent = c.goruntulu ? "Seni görüntülü arıyor" : "Seni arıyor";
if (c.goruntulu) {
  $("kamera").hidden = false;
  $("calan").classList.add("uclu");
  $("ac").querySelector("span").textContent = "Kamerasız";
}
$("av").textContent = i18n.basHarf(c.ad || "");
let h = 0;
for (const x of c.ad || "") h = (h * 31 + x.codePointAt(0)) >>> 0;
$("av").style.setProperty("--h", h % 360);
if (c.gorsel) {
  invoke("ekip_gorsel", { id: c.ekip, uye: c.uye }).then((b) => {
    const img = new Image();
    img.alt = "";
    img.onload = () => $("av").replaceChildren(img);
    img.src = URL.createObjectURL(new Blob([b], { type: "image/webp" }));
  }).catch(() => {});
}

function yanitla(ac, kamera = false) {
  $("kamera").disabled = $("ac").disabled = $("red").disabled = true;
  invoke("cagri_yanit", { cagri: c.cagri, ac, kamera }).catch(() => {});
}
$("kamera").addEventListener("click", () => yanitla(true, true));
$("ac").addEventListener("click", () => yanitla(true));
$("red").addEventListener("click", () => yanitla(false));
$("goster").addEventListener("click", () => invoke("cagri_kapat", { goster: true }));
$("kapat").addEventListener("click", () => invoke("cagri_kapat", { goster: false }));
document.addEventListener("contextmenu", (e) => e.preventDefault());

window.cevapsiz = () => {
  document.body.classList.add("bitti");
  $("alt").textContent = "Cevapsız çağrı";
  $("calan").hidden = true;
  $("bitti").hidden = false;
};
if (window.CAGRI_BITTI) window.cevapsiz();
