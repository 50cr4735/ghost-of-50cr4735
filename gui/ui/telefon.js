// Ghost of 50cr4735 — yalnızca Android sürümü: telefona özgü yazılar, geri tuşu, hoparlör düğmesi, arka plan ayarı.
// Bilgisayarda hiçbir şey yapmaz (style.css'te .yalniz-pc / .yalniz-tel).
"use strict";

const ANDROID = !!window.GOS_ANDROID;
const telefon = ANDROID && (() => {
  const cagir = window.__TAURI__.core.invoke;
  const el = (id) => document.getElementById(id);
  document.documentElement.classList.add("android");
  el("ekip-tanit").textContent = "Ekiptekiler kimin çevrimiçi olduğunu görür, görüşmede olmadan da yazışır ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS arka plandayken de çalar. En fazla 8 kişi.";
  el("oto-baslat-not").textContent = "Telefonu yeniden başlatıp kilidini açınca GOS arka planda bağlanır; açman gerekmez";
  el("mik-uyari").textContent = "Mikrofonun çok kısık. Telefonu ağzına yaklaştır; mikrofon deliği kapalı olmasın.";

  // ── Sesin çıktığı yer: hoparlör ↔ kulak. Kulaklık takılıysa ses ondadır, düğme bunu gösterir. ──
  const dugme = el("hoparlor");
  const cubuk = document.createElement("div");
  cubuk.className = "tel-cubuk";
  cubuk.append(el("mute"), el("kamera"), dugme, el("bitir"));
  el("gorusme").append(cubuk);
  // Dar ekranda durum etiketine yer kalsın: müzik düğmesi üst çubukta sola, "Geri"nin yanına geçer
  const geriDugme = el("profil"), sol = document.createElement("div");
  sol.className = "tel-sol";
  geriDugme.replaceWith(sol);
  sol.append(geriDugme, el("ust-muzik"));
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

  // ── Ayarlar: arka planda bağlı kalma ve telefonun çağrıları engelleyebilen ayarları ──
  const arka = el("arka-bagli"), oto = el("oto-baslat");
  async function durum() {
    const d = await cagir("android_durum").catch(() => null);
    if (!d) return null;
    arka.checked = d.arka;
    el("pil-kutu").hidden = d.pil || !d.arka;
    el("bildirim-kutu").hidden = d.bildirim;
    el("bildirim-uyari").hidden = d.bildirim || !d.arka;
    el("baslatma-kutu").hidden = !d.baslatma || !d.arka || !oto.checked;
    oto.closest("label").hidden = !d.arka; // arka planda bağlı kalmıyorsa başlaması bir işe yaramaz
    yolYaz(d.ses_yolu);
    return d;
  }
  const ayarAc = (ne) => cagir("android_ayar", { ne }).catch((e) => toast(String(e), "warn"));
  const birKez = (ad) => cagir("android_bir_kez", { ad }).catch(() => false);
  /** Pil kısıtlamasını uygulama kendisi kaldıramaz: Android'in onay penceresi açılır. `ilk`: bu telefonda bir kez sorulur. */
  async function pilSor(ilk) {
    const d = await durum();
    if (!d || !d.arka || d.pil) return;
    if (!(await birKez("pil-soruldu")) && ilk) return;
    if (ilk && d.baslatma) await onayla("Pil sorusu", "Telefon şimdi GOS'un pil ayarını soracak. “Yok say” ya da “İzin ver”e bas: kısıtlama kalkar, çağrılar gecikmeden gelir.", "Tamam", "bilgi");
    const serbest = await cagir("android_pil").catch(() => null);
    if (ilk && serbest === false) toast("Pil kısıtlaması açık kaldı, çağrılar gecikebilir. Giriş ekranındaki ayarlardan kaldırabilirsin.", "warn");
    durum();
  }
  const BASLATMA = "Bu telefon, uygulamaların kendiliğinden başlamasını engeller: telefon yeniden başlayınca ya da GOS güncellenince sen GOS'u açana kadar çağrılar gelmez. Açılacak listede GOS'un anahtarını kapat, çıkan pencerede üç seçeneği de açık bırak.";
  el("baslatma-not").textContent = BASLATMA;
  /** Honor ve Huawei'nin ek ayarı. Açık mı diye bakılamaz; bu telefonda bir kez sorulur, sonra ayarlarda durur. */
  async function baslatmaSor() {
    const d = await durum();
    if (!d || !d.baslatma || !d.arka || !oto.checked || !(await birKez("baslatma-soruldu"))) return;
    if (await onayla("Bir ayar daha gerekiyor", BASLATMA, "Ayarı aç", "soru")) ayarAc("baslatma");
  }
  arka.addEventListener("change", () => {
    window.ayar.set("arka-bagli", arka.checked ? 1 : 0);
    cagir("android_arka", { acik: arka.checked }).catch(() => {}).then(() => pilSor(false));
  });
  oto.addEventListener("change", durum);
  el("pil-ac").addEventListener("click", () => pilSor(false));
  el("baslatma-ac").addEventListener("click", () => ayarAc("baslatma"));
  for (const id of ["bildirim-ac", "bildirim-uyari"]) el(id).addEventListener("click", () => ayarAc("bildirim").then(durum));

  // ── Gelen çağrı: bildirim izni yoksa Android göstermez; GOS ekrandaysa burada görünür (zili Bildirimler.kt çalar) ──
  const cagri = el("gelen");
  let calan = null;
  function gelen(g) {
    if (!g) {
      calan = null;
      if (cagri.open) cagri.close();
      return;
    }
    if (calan === g.cagri) return;
    calan = g.cagri;
    put(el("gelen-alt"), g.goruntulu ? "Seni görüntülü arıyor" : g.ekip === "hat" ? "Seni arıyor" : "Seni çaldırıyor");
    el("gelen-kamera").hidden = !g.goruntulu;
    put(el("gelen-ac-ad"), g.goruntulu ? "Kamerasız" : "Yanıtla");
    putRaw(el("gelen-ad"), g.ad);
    putRaw(el("gelen-ekip"), g.ekip_ad);
    const av = el("gelen-av");
    av.style.setProperty("--h", hue(g.ad));
    putRaw(av, initials(g.ad));
    if (g.gorsel) {
      cagir("ekip_gorsel", { id: g.ekip, uye: g.uye }).then((b) => {
        const r = new Image();
        r.alt = "";
        r.onload = () => { if (calan === g.cagri) av.replaceChildren(r); URL.revokeObjectURL(r.src); };
        r.src = URL.createObjectURL(new Blob([b], { type: "image/webp" }));
      }).catch(() => {});
    }
    if (!cagri.open) cagri.showModal();
  }
  for (const [id, ac, kamera] of [["gelen-kamera", true, true], ["gelen-ac", true, false], ["gelen-red", false, false]]) {
    el(id).addEventListener("click", () => {
      const c = calan;
      gelen(null);
      if (c) cagir("cagri_yanit", { cagri: c, ac, kamera }).catch((e) => toast(String(e), "warn"));
    });
  }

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
    el("anlik-bilgi").textContent = (b.video ? sureYaz(b.sure_ms) + " · " : "") + fmtSize(b.boyut);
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
    if (sohbet.geri()) return true;
    const d = [...document.querySelectorAll("dialog[open]")].pop();
    if (d) { if (d !== cagri) d.close(); return true; }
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

  /** Önceki sayfanın girdiği (ya da tam girerken bıraktığı) görüşmeyi devralır: ekran kapanıp yeniden açılmış olabilir. */
  async function don() {
    const g = await cagir("android_gorusme").catch(() => null);
    if (!g || inCall || baglaniyor) return false;
    perdeKaldir();
    if (g.ghost) setPrivacy(true);
    ekranlariKapat();
    room = g.room;
    enterCall(g.b);
    return true;
  }

  /** Dokunulan mesaj bildiriminin yazışması (yoksa null) */
  async function dokunulan() {
    const y = await cagir("android_yazisma").catch(() => null);
    if (!y) return null;
    const i = y.indexOf(" ");
    return { tur: y.slice(0, i), kim: y.slice(i + 1) };
  }

  const dinle = (ad, f) => window.__TAURI__.event.listen(ad, (e) => f(e.payload));
  /** Uygulama açılırken (app.js'in sonunda). Süren bir görüşme varsa (ekran kapanmış, hizmet yaşatmış) ona döner. */
  async function basla() {
    dinle("ses-yolu", yolYaz);
    dinle("sessiz", (s) => syncMute(s));
    dinle("gorusme-bitti", () => { if (inCall) leaveCall(); });
    dinle("gorusme-var", don);
    dinle("yazisma-ac", async () => { const y = await dokunulan(); if (y) sohbet.yazismaAc(y); });
    dinle("mikrofon-izni", async () => {
      if (await onayla("Mikrofon izni kapalı", "GOS'un sesini iletebilmesi için mikrofon izni gerekiyor. Android artık sormuyor: açılacak sayfada İzinler bölümünden mikrofona izin ver, sonra yeniden dene.", "Ayarları aç", "soru")) ayarAc("uygulama");
    });
    dinle("sohbet-ac", () => { if (inCall) setCallTab(true); }); // görüntülü görüşmeden dönüldü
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
    const yazisma = await dokunulan();
    if (await don()) return yazisma && sohbet.yazismaAc(yazisma);
    if (window.GOS_CAGRI) {
      // Görüşmeye ekipYenile() girer; çağrı bu arada bittiyse beklenmez
      for (let i = 0; !ek.giris && i < 15; i++) await new Promise((r) => setTimeout(r, 100));
      await ek.giris;
    }
    const girilmedi = window.GOS_CAGRI;
    perdeKaldir();
    if (inCall || baglaniyor) return; // açılır açılmaz bir çağrı yanıtlandı
    if (ek.giris) return muzikGuncelle(); // girilemedi: ekip ekranında kalınır, nedeni yazıyor
    if (girilmedi) showIntro();
    else if (yazisma) ekranlariKapat();
    else playIntro();
    prepare();
    if (yazisma) sohbet.yazismaAc(yazisma);
  }
  return {
    basla,
    perdeKaldir,
    anlikDurum,
    gelen,
    /** Giriş ekranı geçildi: gelen çağrılar için gerekenler sırayla istenir (bildirim izni, pil, uygulama başlatma). */
    async girildi() {
      const bildirim = await cagir("android_hazir").catch(() => true);
      await pilSor(true);
      if (!bildirim && (await birKez("bildirim-uyarildi"))) toast("Bildirim izni kapalı: GOS ekranda değilken gelen çağrıları duymazsın. İstersen ayarlardan açabilirsin.", "warn");
      baslatmaSor();
    },
  };
})();
