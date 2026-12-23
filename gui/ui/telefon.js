// Ghost of 50cr4735 — yalnızca Android sürümü: telefona özgü yazılar, geri tuşu, hoparlör düğmesi, arka plan ayarı.
// Bilgisayarda hiçbir şey yapmaz (style.css'te .yalniz-pc / .yalniz-tel).
"use strict";

const ANDROID = !!window.GOS_ANDROID;
const telefon = ANDROID && (() => {
  const cagir = window.__TAURI__.core.invoke;
  const el = (id) => document.getElementById(id);
  document.documentElement.classList.add("android");
  el("ekip-tanit").textContent = "Ekiptekiler birbirinin çevrimiçi olduğunu görür ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS arka plandayken de çalar. En fazla 8 kişi.";
  el("oto-baslat-not").textContent = "Telefonu yeniden başlatıp kilidini açınca GOS arka planda bağlanır; açman gerekmez";
  el("mik-uyari").textContent = "Mikrofonun çok kısık. Telefonu ağzına yaklaştır; mikrofon deliği kapalı olmasın.";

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
    el("oto-baslat").closest("label").hidden = !d.arka; // arka planda bağlı kalmıyorsa başlaması bir işe yaramaz
    yolYaz(d.ses_yolu);
  }
  /** Pil kısıtlamasını uygulama kendisi kaldıramaz: Android'in onay penceresi açılır. `ilk`: bu telefonda bir kez sorulur. */
  async function pilSor(ilk) {
    const serbest = arka.checked ? await cagir("android_pil", { ilk }).catch(() => null) : null;
    if (ilk && serbest === false) toast("Pil kısıtlaması açık kaldı, çağrılar gecikebilir. Giriş ekranındaki ayarlardan kaldırabilirsin.", "warn");
    durum();
  }
  arka.addEventListener("change", () => {
    window.ayar.set("arka-bagli", arka.checked ? 1 : 0);
    cagir("android_arka", { acik: arka.checked }).catch(() => {}).then(() => pilSor(false));
  });
  el("pil-ac").addEventListener("click", () => pilSor(false));

  // ── Ekran kaydı ve bekleyen görüntüler (gui/src/anlik_android.rs) ──
  const kayit = { bas: 0, sayac: 0 };
  const pencere = el("anlik");
  let bekleyen = [], gosterilen = 0, ertelenen = 0;
  const sureYaz = (ms) => { const s = Math.round(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
  function kayitCiz() {
    const surer = kayit.bas > 0;
    el("tel-kayit").classList.toggle("danger", surer);
    put(el("tel-kayit-ad"), surer ? "Kaydı bitir" : "Ekranı kaydet");
    el("tel-kayit-sure").hidden = !surer;
    if (surer) el("tel-kayit-sure").textContent = sureYaz(performance.now() - kayit.bas);
  }
  async function anlikDurum() {
    const d = await cagir("anlik_durum").catch(() => null);
    if (!d) return;
    clearInterval(kayit.sayac);
    kayit.bas = d.kayit === null ? 0 : performance.now() - d.kayit;
    if (kayit.bas) kayit.sayac = setInterval(kayitCiz, 1000);
    kayitCiz();
    bekleyen = d.bekleyen;
    el("tel-bekleyen").hidden = !bekleyen.length;
    if (bekleyen.length) put(el("tel-bekleyen-ad"), t("Gönderilmeyi bekleyen: {0}", bekleyen.length));
    const b = bekleyen.find((x) => x.no > ertelenen);
    if (b) anlikGoster(b);
    else if (pencere.open) pencere.close();
  }
  async function anlikGoster(b) {
    if (gosterilen === b.no && pencere.open) return;
    gosterilen = b.no;
    put(el("anlik-baslik"), b.video ? "Ekran kaydı" : "Ekran görüntüsü");
    put(el("anlik-not"), ghost ? "Ghost modunda telefonda kalmaz: göndersen de göndermesen de görüşme bitince silinir." : "Gönderirsen telefonunda da kalır. Seçim yapmazsan görüşme bitince silinir.");
    const mb = b.boyut / (1 << 20);
    el("anlik-bilgi").textContent = (b.video ? sureYaz(b.sure_ms) + " · " : "") + `${mb.toLocaleString(i18n.locale(), { maximumFractionDigits: 1 })} MB`;
    const resim = el("anlik-resim");
    URL.revokeObjectURL(resim.src);
    resim.hidden = true;
    if (!pencere.open) pencere.showModal();
    if (!b.onizleme) return;
    const v = await cagir("anlik_onizleme", { no: b.no }).catch(() => null);
    if (!v || gosterilen !== b.no) return;
    resim.src = URL.createObjectURL(new Blob([v], { type: "image/jpeg" }));
    resim.hidden = false;
  }
  const anlikSec = (paylas) => cagir("anlik_sec", { no: gosterilen, paylas }).catch((e) => toast(String(e), "warn")).then(anlikDurum);
  el("anlik-gonder").addEventListener("click", () => anlikSec(true));
  el("anlik-sil").addEventListener("click", () => anlikSec(false));
  // Kapatmak (geri tuşu da) silmek değildir: sonra bakılabilir
  el("anlik-kapat").addEventListener("click", () => pencere.close());
  pencere.addEventListener("close", () => { ertelenen = Math.max(ertelenen, ...bekleyen.map((b) => b.no)); });
  el("tel-bekleyen").addEventListener("click", () => { ertelenen = 0; anlikDurum(); });
  el("tel-kayit").addEventListener("click", async () => {
    const d = el("tel-kayit");
    d.disabled = true;
    try {
      await cagir("anlik_kayit", { ac: !kayit.bas });
    } catch (e) {
      toast(kayit.bas ? String(e) : "Kayıt başlatılamadı: " + e, "warn");
    }
    d.disabled = false;
    anlikDurum();
  });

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

  /** Sayfa görüşmeyle açılırken arayüzün yerinde duran "Bağlanıyor…" perdesini kaldırır (style.css, .cagriyla). */
  function perdeKaldir() {
    window.GOS_CAGRI = false;
    document.documentElement.classList.remove("cagriyla");
  }

  const dinle = (ad, f) => window.__TAURI__.event.listen(ad, (e) => f(e.payload));
  /** Uygulama açılırken (app.js'in sonunda). Süren bir görüşme varsa (ekran kapanmış, hizmet yaşatmış) ona döner. */
  async function basla() {
    dinle("ses-yolu", yolYaz);
    dinle("sessiz", (s) => syncMute(s));
    dinle("gorusme-bitti", () => { if (inCall) leaveCall(); });
    dinle("ag-degisti", () => { if (!inCall && !baglaniyor && !testing) prepare(); });
    dinle("anlik", anlikDurum);
    dinle("pencere-gorunur", (g) => { if (g) { durum(); anlikDurum(); } }); // izin ekranından dönülmüş olabilir
    // Bir çağrı yanıtlandı ya da görüşme sürüyor (bkz. android.rs, sayfa_betigi): karşılama ekranı hiç gösterilmez
    if (window.GOS_CAGRI) {
      ekranlariKapat();
      document.body.dataset.cagri = t("Bağlanıyor…");
    }
    durum();
    anlikDurum();
    const g = await cagir("android_gorusme").catch(() => null);
    if (window.GOS_CAGRI && !g) {
      // Görüşmeye ekipYenile() girer; çağrı bu arada bittiyse beklenmez
      for (let i = 0; !ek.giris && i < 15; i++) await new Promise((r) => setTimeout(r, 100));
      await ek.giris;
    }
    const girilmedi = window.GOS_CAGRI;
    perdeKaldir();
    if (g) {
      if (g.ghost) setPrivacy(true);
      ekranlariKapat();
      room = g.room;
      return enterCall(g.b);
    }
    if (inCall || baglaniyor) return; // açılır açılmaz bir çağrı yanıtlandı
    if (ek.giris) return muzikGuncelle(); // girilemedi: ekip ekranında kalınır, nedeni yazıyor
    if (girilmedi) showIntro();
    else playIntro();
    prepare();
  }
  return {
    basla,
    perdeKaldir,
    /** Görüşmeye girildi: sayfa yeniden açılırsa dönebilsin (yalnızca bellekte tutulur). */
    gorusme(b) {
      cagir("android_gorusme_yaz", { veri: { b, room, ghost } }).catch(() => {});
      anlikDurum();
    },
    /** Giriş ekranı geçildi: gelen çağrılar için bildirim izni, ardından pil kısıtlamasını kaldırma onayı istenir. */
    girildi: () => cagir("android_hazir").catch(() => {}).then(() => pilSor(true)),
  };
})();
