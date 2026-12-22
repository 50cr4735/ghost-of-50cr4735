// Ghost of 50cr4735 — yalnızca Android sürümü: telefona özgü yazılar, geri tuşu, hoparlör düğmesi, arka plan ayarı.
// Bilgisayarda hiçbir şey yapmaz (style.css'te .yalniz-pc / .yalniz-tel).
"use strict";

const ANDROID = !!window.GOS_ANDROID;
const telefon = ANDROID && (() => {
  const cagir = window.__TAURI__.core.invoke;
  const el = (id) => document.getElementById(id);
  document.documentElement.classList.add("android");
  el("ekip-tanit").textContent = "Ekiptekiler birbirinin çevrimiçi olduğunu görür ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS arka plandayken de çalar. En fazla 8 kişi.";
  el("mik-uyari").textContent = "Mikrofonun çok kısık. Telefonu ağzına yaklaştır; mikrofon deliği kapalı olmasın.";
  el("yayin-kart").hidden = true;

  // ── Sesin çıktığı yer: hoparlör ↔ kulak. Kulaklık takılıysa ses ondadır, düğme bunu gösterir. ──
  const dugme = el("hoparlor");
  let yol = "hoparlor", basildi = false;
  const YOL = {
    hoparlor: ["i-volume", "Hoparlör açık"], kulak: ["i-phone", "Hoparlör kapalı; telefonu kulağına tut"],
    kulaklik: ["i-headphones", "Ses kulaklıktan geliyor"], bluetooth: ["i-headphones", "Ses Bluetooth kulaklıktan geliyor"],
  };
  function yolYaz(y) {
    if (!YOL[y]) return;
    yol = y;
    dugme.querySelector("use").setAttribute("href", "#" + YOL[y][0]);
    dugme.title = YOL[y][1];
    if (basildi) toast(YOL[y][1]); // istenen değil, olan: her cihazda kulak hoparlörü yoktur
    basildi = false;
  }
  dugme.addEventListener("click", () => {
    if (yol === "kulaklik" || yol === "bluetooth") return toast(YOL[yol][1]);
    basildi = true;
    cagir("android_hoparlor", { acik: yol !== "hoparlor" }).catch(() => { basildi = false; });
  });

  // ── Ayarlar: arka planda bağlı kalma, pil kısıtlaması ──
  const arka = el("arka-bagli");
  async function durum() {
    const d = await cagir("android_durum").catch(() => null);
    if (!d) return;
    arka.checked = d.arka;
    el("pil-kutu").hidden = d.pil || !d.arka;
    yolYaz(d.ses_yolu);
  }
  arka.addEventListener("change", () => {
    window.ayar.set("arka-bagli", arka.checked ? 1 : 0);
    cagir("android_arka", { acik: arka.checked }).then(durum, durum);
  });
  el("pil-ac").addEventListener("click", () => cagir("android_pil").catch((e) => toast(String(e), "warn")));

  // ── Geri tuşu: açık olan en üstteki şeyi kapatır. false: Android uygulamayı arkaya alır. ──
  window.GOS_GERI = () => {
    const d = [...document.querySelectorAll("dialog[open]")].pop();
    if (d) { d.close(); return true; }
    if (ps.acik) { parsomenAc(false); return true; }
    if (!el("mod-not").hidden) { el("mod-simge").click(); return true; }
    if (!intro.el.hidden && !intro.el.classList.contains("leaving")) return false;
    if (secimGorunur()) { showIntro(); return true; }
    if (inCall) {
      if (!chat.tab) return false;
      setCallTab(false);
      return true;
    }
    showSecim();
    return true;
  };

  const dinle = (ad, f) => window.__TAURI__.event.listen(ad, (e) => f(e.payload));
  /** Uygulama açılırken (app.js'in sonunda). Süren bir görüşme varsa (ekran kapanmış, hizmet yaşatmış) ona döner. */
  async function basla() {
    dinle("ses-yolu", yolYaz);
    dinle("sessiz", (s) => syncMute(s));
    dinle("gorusme-bitti", () => { if (inCall) leaveCall(); });
    dinle("ag-degisti", () => { if (!inCall && !baglaniyor && !testing) prepare(); });
    dinle("pencere-gorunur", (g) => { if (g) durum(); }); // izin ekranından dönülmüş olabilir
    durum();
    const g = await cagir("android_gorusme").catch(() => null);
    if (g) {
      if (g.ghost) setPrivacy(true);
      ekranlariKapat();
      room = g.room;
      return enterCall(g.b);
    }
    if (inCall || baglaniyor) return; // açılır açılmaz bir çağrı yanıtlandı
    playIntro();
    prepare();
  }
  return {
    basla,
    /** Görüşmeye girildi: sayfa yeniden açılırsa dönebilsin (yalnızca bellekte tutulur). */
    gorusme: (b) => cagir("android_gorusme_yaz", { veri: { b, room, ghost } }).catch(() => {}),
    /** Giriş ekranı geçildi: gelen çağrılar için bildirim izni istenir. */
    girildi: () => cagir("android_hazir").then(durum, () => {}),
  };
})();
