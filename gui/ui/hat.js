// Doğrudan arama: GOS kimliğiyle telefon gibi bire bir arama. Bağlantı, çalma penceresi ve zil Rust'tadır
// (src/hat.rs, gui/src/ekip.rs); burası `ekip_durum`daki `hat` bölümünü çizer. ekip.js'teki `ekipYenile` çağırır.
"use strict";

const HAT_ARAMA = {
  araniyor: "Aranıyor…", caliyor: "Çalıyor…", acti: "Açtı, geliyor…", red: "Aramanı reddetti", rahatsiz: "Rahatsız etme açık",
  mesgul: "Başka bir çağrıda", cevapsiz: "Cevap vermedi", ulasilamiyor: "Ulaşılamıyor", baglanamadi: "Bağlantı kurulamadı",
};
const HAT_TUR = { giden: "Giden arama", gelen: "Gelen arama", cevapsiz: "Cevapsız arama" };
const hat = {
  d: null, cizilen: "",
  foto: new Fotolar((no) => invoke("hat_foto", { no }), () => { hat.cizilen = rh.cizilen = ""; hatCiz(hat.d); sohbet.fotolar(); }),
};
/** Kişinin fotoğrafı; mesajıyla ya da çağrısıyla gelir (src/hat.rs). Yoksa null */
const hatFoto = (no) => hat.foto.url(no, hat.d?.fotolar?.[no]);

/** Listelerde kişinin yuvarlağı: fotoğrafı, yoksa adının baş harfleri */
function hatAvatar(no, ad) {
  const av = el("div", "avatar"), bos = () => putRaw(av, ad ? initials(ad) : "#");
  av.setAttribute("translate", "no");
  av.style.setProperty("--h", hue(ad || no));
  bos();
  setAvatar(av, hatFoto(no), bos);
  return av;
}

function hatHata(m) {
  const h = $("hat-hata");
  put(h, m || "");
  setHidden(h, !m);
}

/** Kimliği arar: önce görüşmenin odasına girilir, açan kişi oraya gelir. `goruntulu`: kameramız da açılır. */
async function hatAra(no, goruntulu = false) {
  no = (no || "").trim();
  hatHata("");
  if (!no) { $("hat-hedef").focus(); return; }
  if (ghost || baglaniyor) return;
  if (!kullaniciAdi) { showIntro(); return introErr("Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür."); }
  const b = $(goruntulu ? "hat-goruntulu" : "hat-ara");
  b.classList.add("loading");
  b.disabled = true;
  baglaniyor = true;
  try {
    if (inCall) await leaveCall(true);
    ekranlariKapat();
    setChip("busy", "Bağlanıyor");
    saveSettings();
    const r = await invoke("hat_ara", { no, ad: kullaniciAdi, ayarlar: settings(), goruntulu });
    room = { ad: r.oda, sifre: "", en_fazla: r.en_fazla, benim: kullaniciAdi, hat: "giden", no: r.no };
    enterCall(r);
    if (goruntulu) goruntuBasla(true);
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

/** Açtığımız çağrının odasına girer. `kamera`: görüntülü aramaysa kameramız açılsın mı (değilse null) */
async function hatGir(kamera) {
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
    room = { ad: r.oda, sifre: "", en_fazla: r.en_fazla, benim: ad, hat: "gelen", no: r.no };
    enterCall(r);
    if (kamera != null) goruntuBasla(kamera);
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
  const kacan = g.tur === "cevapsiz";
  const li = el("li", "person hat-oge" + (kacan ? " kacan" : ""));
  const info = el("div", "p-info");
  const ad = el("div", "p-name", g.ad || g.no);
  ad.setAttribute("translate", "no");
  const alt = el("div", "p-state");
  alt.innerHTML = `<svg class="yon${kacan ? "" : " " + g.tur}"><use href="#${kacan ? "i-x" : "i-arrow"}"/></svg>`;
  alt.append(el("span", "", HAT_TUR[g.tur]), el("time", "mono", hatSaat(g.z)));
  const no = el("div", "p-no mono", g.ad ? g.no : "");
  no.setAttribute("translate", "no");
  info.append(ad, alt, no);
  const b = el("button", "btn soft");
  b.type = "button";
  b.dataset.k = `ara/${g.no}/${g.z}`;
  b.innerHTML = `<svg><use href="#i-phone"/></svg>`;
  b.append(el("span", "", "Ara"));
  b.setAttribute("aria-label", t("Ara")); // telefonda yalnız simge görünür
  b.disabled = inCall && !!room && !!room.hat;
  b.addEventListener("click", () => hatAra(g.no));
  const dug = el("div", "kisi-dugme");
  if (!kayitli) {
    const k = iconBtn("i-user", "Rehbere kaydet", () => kisiPencere({ no: g.no, ad: g.ad }, false));
    k.dataset.k = `kaydet/${g.no}/${g.z}`;
    dug.append(k);
  }
  const v = iconBtn("i-video", "Görüntülü ara", () => hatAra(g.no, true));
  v.dataset.k = `video/${g.no}/${g.z}`;
  v.disabled = b.disabled;
  dug.append(v, b);
  li.append(hatAvatar(g.no, g.ad), info, dug);
  return li;
}

function hatCiz(d) {
  if (!d) return;
  hat.d = d;
  if (gorunmuyor()) return;
  const ozet = JSON.stringify([d, i18n.lang, inCall, room && room.hat, mode]);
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
  const rozetSay = yeni + d.sohbetler.reduce((n, s) => n + s.okunmamis, 0);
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

/** Görüşme ekranında aramanın durumu. Sonuç olumsuzsa görüşmeyi biraz sonra arka uç bitirir (gui/src/lib.rs, hat_bekcisi). */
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
}

/** Karşı taraf geldi: "Aranıyor" kutusu kalkar. */
function hatKisiler(kisiler) {
  if (!room || !room.hat || room.gordu || !kisiler.some((k) => k.durum === "bagli" || k.durum === "aktarmali")) return;
  room.gordu = true;
  hatKutu(false);
}

/** Doğrudan arama kendiliğinden bitti: nedeni */
function hatBitti({ neden, eski }) {
  if (eski || !room) return;
  if (neden === "ayrildi") toast(t("{0} görüşmeden ayrıldı.", room.ad));
  else toast(t("{0}: {1}", room.ad, tx(HAT_ARAMA[neden])), "warn");
}

function hatBasla() {
  $("hat-ara").addEventListener("click", () => hatAra($("hat-hedef").value));
  $("hat-goruntulu").addEventListener("click", () => hatAra($("hat-hedef").value, true));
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
