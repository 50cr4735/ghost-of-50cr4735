// Doğrudan arama: GOS kimliğiyle telefon gibi bire bir arama. Bağlantı, çalma penceresi ve zil Rust'tadır
// (src/hat.rs, gui/src/ekip.rs); burası `ekip_durum`daki `hat` bölümünü çizer. ekip.js'teki `ekipYenile` çağırır.
"use strict";

const HAT_ARAMA = {
  araniyor: "Aranıyor…", caliyor: "Çalıyor…", acti: "Açtı, geliyor…", red: "Aramanı reddetti", rahatsiz: "Rahatsız etme açık",
  mesgul: "Başka bir çağrıda", cevapsiz: "Cevap vermedi", ulasilamiyor: "Ulaşılamıyor",
};
const HAT_TUR = { giden: "Giden arama", gelen: "Gelen arama", cevapsiz: "Cevapsız arama" };
const hat = { d: null, cizilen: "", bitir: 0, sonDurum: "" };

function hatHata(m) {
  const h = $("hat-hata");
  put(h, m || "");
  setHidden(h, !m);
}

/** Kimliği arar: önce görüşmenin odasına girilir, açan kişi oraya gelir. */
async function hatAra(no) {
  no = (no || "").trim();
  hatHata("");
  if (!no) { $("hat-hedef").focus(); return; }
  if (ghost || baglaniyor) return;
  if (!kullaniciAdi) { showIntro(); return introErr("Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür."); }
  const b = $("hat-ara");
  b.classList.add("loading");
  b.disabled = true;
  baglaniyor = true;
  try {
    if (inCall) await leaveCall(true);
    ekranlariKapat();
    setChip("busy", "Bağlanıyor");
    saveSettings();
    const r = await invoke("hat_ara", { no, ad: kullaniciAdi, ayarlar: settings() });
    room = { ad: r.oda, sifre: "", en_fazla: r.en_fazla, benim: kullaniciAdi, hat: "giden" };
    hat.sonDurum = "";
    enterCall(r);
    $("hat-hedef").value = "";
  } catch (e) {
    hatHata(String(e));
    if (!inCall) { setHidden($("ust-muzik"), false); muzikGuncelle(); prepare(); }
  } finally {
    baglaniyor = false;
    b.classList.remove("loading");
    b.disabled = false;
  }
}

/** Açtığımız çağrının odasına girer. */
async function hatGir() {
  if (ghost || baglaniyor) return;
  baglaniyor = true;
  try {
    if (inCall) await leaveCall(true);
    ekranlariKapat();
    setMode("kod");
    setChip("busy", "Bağlanıyor");
    saveSettings();
    const ad = kullaniciAdi || t("Misafir");
    const r = await invoke("hat_gir", { ad, ayarlar: settings() });
    room = { ad: r.oda, sifre: "", en_fazla: r.en_fazla, benim: ad, hat: "gelen" };
    enterCall(r);
  } catch (e) {
    toast(String(e), "warn");
    if (!inCall) { setHidden($("ust-muzik"), false); muzikGuncelle(); prepare(); }
  } finally {
    baglaniyor = false;
  }
}

function hatSaat(ms) {
  const d = new Date(ms), bugun = new Date().toDateString() === d.toDateString();
  return bugun ? fmtClock(ms) : d.toLocaleString(i18n.locale(), { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

function hatSatir(g) {
  const kayitli = kisiAdi(g.no);
  if (kayitli) g = { ...g, ad: kayitli };
  const li = el("li", "person hat-oge" + (g.tur === "cevapsiz" ? " cevapsiz" : ""));
  const av = el("div", "avatar");
  av.setAttribute("translate", "no");
  av.style.setProperty("--h", hue(g.ad || g.no));
  av.textContent = g.ad ? initials(g.ad) : "#";
  const info = el("div", "p-info");
  const ad = el("div", "p-name", g.ad || g.no);
  ad.setAttribute("translate", "no");
  const alt = el("div", "p-state");
  alt.innerHTML = `<svg class="yon ${g.tur}"><use href="#${g.tur === "cevapsiz" ? "i-x" : "i-arrow"}"/></svg>`;
  alt.append(el("span", "", HAT_TUR[g.tur]), el("time", "mono", hatSaat(g.z)));
  const no = el("div", "p-no mono", g.ad ? g.no : "");
  no.setAttribute("translate", "no");
  info.append(ad, alt, no);
  const b = el("button", "btn soft");
  b.type = "button";
  b.dataset.k = `ara/${g.no}/${g.z}`;
  b.innerHTML = `<svg><use href="#i-phone"/></svg>`;
  b.append(el("span", "", "Ara"));
  b.disabled = inCall && !!room && !!room.hat;
  b.addEventListener("click", () => hatAra(g.no));
  const dug = el("div", "kisi-dugme");
  if (!kayitli) {
    const k = iconBtn("i-user", "Rehbere kaydet", () => kisiPencere({ no: g.no, ad: g.ad }, false));
    k.dataset.k = `kaydet/${g.no}/${g.z}`;
    dug.append(k);
  }
  dug.append(b);
  li.append(av, info, dug);
  return li;
}

function hatCiz(d) {
  if (!d) return;
  hat.d = d;
  if (gorunmuyor()) return;
  const ozet = JSON.stringify([d, i18n.lang, inCall, room && room.hat, mode, rh.dm]);
  if (ozet === hat.cizilen) return hatGorusme(d);
  hat.cizilen = ozet;

  const no = $("hat-no");
  no.classList.remove("skeleton");
  putRaw(no, d.no);
  const durum = $("hat-durum");
  const [tur, yazi] = d.kapali
    ? ["warn", "Aramalar kapalı (Ayarlar): sen arayabilirsin, seni kimse arayamaz."]
    : !d.etkin ? ["idle", "Kimliğini birine verdiğinde aranabilir olursun."]
    : d.bagli ? ["ok", "Aranabilirsin"] : ["wait", "Bağlanılıyor…"];
  durum.dataset.kind = tur;
  put(durum.lastElementChild, yazi);
  $("hat-rahatsiz").checked = d.rahatsiz;
  $("hat-al").checked = !d.kapali;

  const yeni = d.gecmis.filter((g) => g.yeni).length;
  const rozetSay = yeni + dmOkunmamis(d);
  const rozet = $("hat-rozet");
  put(rozet, rozetSay > 99 ? "99+" : String(rozetSay));
  setHidden(rozet, !rozetSay);
  if (yeni && mode === "kod" && !inCall && !gorunmuyor()) invoke("hat_goruldu").catch(() => {});
  rehberCiz(d);

  const liste = [...d.gecmis].reverse().slice(0, 12);
  setHidden($("hat-gecmis-kart"), !liste.length);
  ekipDegistir($("hat-gecmis"), liste.map(hatSatir));
  hatGorusme(d);
}

/** "Aranıyor" kutusu; çalarken telefon simgesi titrer. */
function hatKutu(gorunsun, caliyor) {
  setHidden($("hat-cagri"), !gorunsun);
  yanip($("hat-cagri").firstElementChild, Boolean(gorunsun && caliyor));
}

/** Görüşme ekranında aramanın durumu; sonuç olumsuzsa görüşme kendiliğinden kapanır. */
function hatGorusme(d) {
  const a = d.arama;
  const giden = inCall && room && room.hat === "giden";
  const gorunsun = giden && a && !room.gordu && a.durum !== "acti";
  hatKutu(gorunsun, a && ["araniyor", "caliyor"].includes(a.durum));
  if (!giden || !a) return;
  if (a.ad && room.ad !== a.ad && !room.gordu) {
    room.ad = a.ad;
    putRaw(ui.odaAd, a.ad);
  }
  $("hat-cagri").dataset.durum = a.durum;
  put($("hat-cagri-yazi"), HAT_ARAMA[a.durum] || "");
  if (a.durum === hat.sonDurum) return;
  hat.sonDurum = a.durum;
  if (["red", "rahatsiz", "mesgul", "cevapsiz", "ulasilamiyor"].includes(a.durum)) {
    sfx("bitti");
    clearTimeout(hat.bitir);
    hat.bitir = setTimeout(() => {
      if (inCall && room && room.hat === "giden" && !room.gordu) {
        toast(t("{0}: {1}", a.ad || a.no, tx(HAT_ARAMA[a.durum])), "warn");
        leaveCall();
      }
    }, 2500);
  }
}

/** Görüşme sırasında: karşı taraf geldi mi, gittiyse görüşme biter (telefon gibi). */
function hatKisiler(kisiler) {
  if (!room || !room.hat) return;
  if (kisiler.some((k) => k.durum === "bagli" || k.durum === "aktarmali")) {
    if (!room.gordu) { room.gordu = true; hatKutu(false); }
  } else if (room.gordu && !kisiler.length && !room.bitiyor) {
    room.bitiyor = true;
    toast(t("{0} görüşmeden ayrıldı.", room.ad));
    leaveCall();
  }
}

function hatBasla() {
  $("hat-ara").addEventListener("click", () => hatAra($("hat-hedef").value));
  $("hat-hedef").addEventListener("keydown", (e) => { if (e.key === "Enter") hatAra($("hat-hedef").value); });
  $("hat-hedef").addEventListener("input", () => hatHata(""));
  $("hat-kopyala").addEventListener("click", (e) => {
    if (!hat.d) return;
    if (!hat.d.etkin) invoke("hat_paylasildi").catch(() => {});
    copyText(t("GOS'ta beni ara! Kimliğim: {0}\n(GOS'u aç → Normal → \"Doğrudan\" → kimliği yapıştır → \"Ara\")", hat.d.no), e.currentTarget, "Kimliğin kopyalandı — yalnızca güvendiğin kişilere gönder.");
  });
  $("hat-rahatsiz").addEventListener("change", (e) => invoke("hat_rahatsiz", { acik: e.target.checked }).catch(() => {}));
  $("hat-al").addEventListener("change", (e) => invoke("hat_al", { acik: e.target.checked }).catch(() => {}));
  $("hat-gecmis-sil").addEventListener("click", () => invoke("hat_gecmis_sil").catch(() => {}));
  document.addEventListener("dil", () => { hat.cizilen = ""; hatCiz(hat.d); });
  rehberBasla();
}
