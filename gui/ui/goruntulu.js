// Görüntülü görüşmenin ana ekrandaki düğmesi ve haberi. Görüntüler ayrı pencerededir: kamera.html (gui/src/kamera.rs).
"use strict";

const gor = { durum: null, bilinen: new Set() };

/** Görüntülü görüşme penceresini açar ya da öne getirir; `ac`: kameram da açılsın */
function goruntuAc(ac) {
  return invoke("kamera_pencere", { ac }).catch((e) => toast(String(e), "warn"));
}

/** Görüntülü aramanın görüşmesine girildi. Telefonda görüntülü görüşme ana sayfayı örter: sayfa önce görüşme ekranını
 *  çizer, yoksa dönüldüğünde bir an eski ekran görünürdü. */
function goruntuBasla(ac) {
  if (!ANDROID) return goruntuAc(ac);
  let saat = 0;
  const git = () => { if (saat) { clearTimeout(saat); saat = 0; goruntuAc(ac); } };
  saat = setTimeout(git, 250); // sayfa görünmüyorken çizim olmaz
  requestAnimationFrame(() => requestAnimationFrame(git));
}

/** `d`: arka ucun görüşme durumu (null: görüşme yok) */
function goruntuCiz(d) {
  const k = d ? d.kamera : { acik: false, pencere: false, kisiler: [] };
  gor.durum = k;
  const b = $("kamera");
  setHidden(b, !!d && kapida(d) && !k.acik);
  b.classList.toggle("acik", k.acik);
  if (b.getAttribute("aria-pressed") !== String(k.acik)) {
    b.setAttribute("aria-pressed", String(k.acik));
    b.title = k.acik ? "Kameranı kapat" : "Görüntülü görüş: kameranı aç";
  }
  // Pencere kapalıyken: kamerasını açanlar
  const acan = d && !k.pencere ? d.kisiler.filter((x) => k.kisiler.includes(x.id)) : [];
  const kutu = $("kamera-var");
  setHidden(kutu, !acan.length);
  if (acan.length) putRaw($("kamera-kim"), acan.length === 1 ? t("{0} kamerasını açtı", acan[0].ad) : t("{0} kişinin kamerası açık", acan.length));
  for (const x of acan) if (!gor.bilinen.has(x.id)) toast(t("{0} kamerasını açtı", x.ad));
  gor.bilinen = new Set(k.kisiler);
}

$("kamera").addEventListener("click", () => {
  if (gor.durum && gor.durum.acik) invoke("kamera_ac", { acik: false, kamera: null }).catch(() => {});
  else goruntuAc(true);
});
$("kamera-gor").addEventListener("click", () => goruntuAc(false));
