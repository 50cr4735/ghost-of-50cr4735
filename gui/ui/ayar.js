// Kayıtlı ayarlar. Uygulamanın yanındaki şifreli GOS-data.gos dosyasından gelir (gui/src/veri.rs): sayfa açılırken
// `window.GOS_AYAR` olarak verilir, değişiklikler tek tek geri yazılır. Her şeyden önce yüklenir.
"use strict";
window.ayar = (() => {
  const a = window.GOS_AYAR || {};
  const { invoke } = window.__TAURI__.core;
  // 1.9.0 ve öncesi ayarları WebView2'nin deposunda tutuyordu: bir kez taşınır, sonra oradan silinir.
  if (window.GOS_YENI) {
    const eski = {}, adlar = [];
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const k = localStorage.key(i);
        if (k.startsWith("mokoko.")) adlar.push(k);
      }
      for (const k of adlar) {
        try { eski[k.slice(7)] = JSON.parse(localStorage.getItem(k)); } catch {}
      }
    } catch {}
    if (adlar.length) {
      for (const [k, v] of Object.entries(eski)) if (!Object.hasOwn(a, k) && v !== null) a[k] = v;
      invoke("veri_eski", { ayarlar: eski }).then(() => adlar.forEach((k) => localStorage.removeItem(k))).catch(() => {});
    }
  }
  return {
    get: (k, d) => (Object.hasOwn(a, k) && a[k] !== null ? a[k] : d),
    set: (k, v) => { a[k] = v; invoke("veri_yaz", { ad: k, deger: v }).catch(() => {}); },
  };
})();
