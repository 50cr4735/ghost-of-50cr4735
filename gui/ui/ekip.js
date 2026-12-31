// Ekipler: kur, katıl, çevrimiçi listesi, çaldırma (sohbeti: sohbet.js). Bağlantı, çalma penceresi ve zil Rust'tadır (gui/src/ekip.rs);
// burası yalnızca `ekip_durum`u çizer. Rust bir şey değişince "ekip" olayını yollar.
// app.js'ten önce yüklenir; `ekipBasla()` onun sonunda çağrılır.
"use strict";

/** Başkalarının fotoğrafları: anahtar → { ozet, url }. Özeti değişen, arka uçtan (`al`) yeniden istenir; gelince `geldi()`. */
class Fotolar {
  constructor(al, geldi) { Object.assign(this, { al, geldi, m: new Map() }); }
  /** Adresi; fotoğrafı yoksa ya da daha gelmediyse null. Yenisi gelene dek eskisi görünür. */
  url(k, ozet) {
    let g = this.m.get(k);
    if (!ozet) {
      if (g) { this.m.delete(k); this.birak(g); }
      return null;
    }
    if (!g) this.m.set(k, (g = { ozet: null, url: null }));
    if (g.ozet !== ozet) {
      g.ozet = ozet;
      this.al(k).then((b) => {
        if (this.m.get(k) !== g || g.ozet !== ozet) return;
        this.birak({ url: g.url });
        g.url = URL.createObjectURL(new Blob([b], { type: "image/webp" }));
        this.geldi();
      }).catch(() => setTimeout(() => { if (g.ozet === ozet) g.ozet = null; }, 5000)); // bir sonraki çizimde yeniden denenir
    }
    return g.url;
  }
  birak({ url }) { if (url) setTimeout(() => URL.revokeObjectURL(url), 3000); } // ekrandaki resimler önce yenisine geçsin
  temizle() {
    this.m.forEach(this.birak);
    this.m.clear();
  }
}

function store_ekip() { return window.ayar.get("ekipAcik", null); }
const ek = {
  d: { ekipler: [], rahatsiz: false },
  cizilen: "", // son çizilenin özeti: aynı şeyi yeniden kurma
  gorsel: new Fotolar((k) => { // "<ekip>/<üye>"
    const [id, uye] = k.split("/");
    return invoke("ekip_gorsel", { id, uye });
  }, () => { ek.cizilen = ""; ekipCiz(); sohbet.fotolar(); }),
  acik: store_ekip(), // listede açık duran ekip ("": hiçbiri, null: henüz seçilmedi)
  giris: null, // kabul edilen çağrının görüşmesine giriş (söz)
  onay: null, // "Ayrıl"a bir kez basılan ekip
  onayZ: 0,
};

const EKIP_HAL = { acik: "Çevrimiçi", gorusmede: "Başka bir görüşmede", rahatsiz: "Rahatsız etme açık", yok: "Çevrimdışı", ayrildi: "Çevrimdışı" };
const EKIP_ARAMA = {
  araniyor: "Aranıyor…", caliyor: "Çalıyor…", acti: "Geliyor…", red: "Meşgul", rahatsiz: "Rahatsız etme açık",
  mesgul: "Başka bir çağrıda", cevapsiz: "Cevap vermedi",
};
const EKIP_SIRA = { acik: 0, gorusmede: 1, rahatsiz: 2, yok: 3, ayrildi: 3 };
const ekipSuruyor = (u) => u.arama === "araniyor" || u.arama === "caliyor";
const ekipCalinir = (u) => !u.ben && !u.oda && (u.hal === "acik" || u.hal === "gorusmede");

async function ekipYenile() {
  let d;
  try { d = await invoke("ekip_durum"); } catch { return; }
  ek.d = d;
  for (const b of d.bildirimler) {
    if (b.tur === "katildi") toast(t("{0}, {1} ekibine katıldı", b.ad, b.ekip));
    else if (b.tur === "ayrildi") toast(t("{0}, {1} ekibinden ayrıldı", b.ad, b.ekip));
    else sohbet.bildir(b);
  }
  ekipCiz();
  hatCiz(d.hat);
  sohbet.durumDegisti();
  if (ANDROID) telefon.gelen(d.gelen);
  if (d.girilecek) ek.giris = ekipGir(d.girilecek);
  else if (d.hat_gir) ek.giris = hatGir(d.hat_goruntu);
}

/** Ekibin görüşmesine girer. Zaten oradaysak bir şey yapmaz; başka bir görüşmedeysek önce ondan çıkar. */
async function ekipGir(id) {
  if (ghost || baglaniyor) return false;
  if (inCall && room && room.ekip === id) return true;
  baglaniyor = true;
  try {
    if (inCall) await leaveCall(true);
    ekranlariKapat();
    setMode("ekip");
    setChip("busy", "Bağlanıyor");
    saveSettings();
    const ad = kullaniciAdi || t("Misafir");
    const b = await invoke("ekip_gir", { id, ad, ayarlar: settings() });
    room = { ad: b.oda, sifre: "", en_fazla: b.en_fazla, benim: ad, ekip: id };
    enterCall(b);
    ek.cizilen = "";
    ekipCiz();
    return true;
  } catch (e) {
    toast(String(e), "warn");
    setHidden($("ust-muzik"), false); // başka bir görüşmeden geçerken olmadıysa
    muzikGuncelle();
    prepare();
    return false;
  } finally {
    baglaniyor = false;
  }
}

/** Çaldırmak için önce ekibin görüşmesine girilir: açan kişi seni orada bulur. */
async function ekipCal(id, uye) {
  if (!(await ekipGir(id))) return;
  try { await invoke("ekip_cal", { id, uye: uye || null }); } catch (e) { toast(String(e), "warn"); }
}

const ekipGorseli = (e, u) => (u.ben ? gorselim.url || null : ek.gorsel.url(e.id + "/" + u.id, u.gorsel));

function ekipSatir(e, u) {
  const li = el("li", "person uye" + (u.ben ? " me" : ""));
  li.dataset.hal = u.hal;
  const av = el("div", "avatar");
  av.setAttribute("translate", "no");
  av.style.setProperty("--h", hue(u.ad));
  const bas = () => { av.textContent = initials(u.ad); };
  bas();
  setAvatar(av, ekipGorseli(e, u), bas);
  const kutu = el("div", "av-kutu");
  kutu.append(av, el("i", "hal"));
  const info = el("div", "p-info");
  const ad = el("div", "p-name", u.ben ? t("{0} (sen)", u.ad || "…") : u.ad);
  ad.setAttribute("translate", "no");
  const durum = u.arama ? EKIP_ARAMA[u.arama] : u.oda ? "Ekip görüşmesinde" : u.ben && u.hal === "gorusmede" ? "Görüşmede" : EKIP_HAL[u.hal];
  info.append(ad, el("div", "p-state", durum));
  li.append(kutu, info);
  if (ekipSuruyor(u)) {
    li.classList.add("caliyor");
    const b = ekipDugme("btn soft", "i-x", "Vazgeç", `iptal/${e.id}/${u.id}`, () => invoke("ekip_iptal", { id: e.id, uye: u.id }).catch(() => {}));
    li.append(b);
  } else if (!u.ben && !u.oda) {
    const b = ekipDugme("btn soft", "i-bell", "Çaldır", `cal/${e.id}/${u.id}`, () => ekipCal(e.id, u.id));
    b.disabled = !ekipCalinir(u);
    li.append(b);
  }
  return li;
}

function ekipDugme(cls, simge, yazi, k, is) {
  const b = el("button", cls);
  b.type = "button";
  b.dataset.k = k; // yeniden çizilince odak aynı düğmede kalsın
  b.innerHTML = `<svg><use href="#${simge}"/></svg>`;
  b.append(el("span", "", yazi));
  b.addEventListener("click", is);
  return b;
}

const ekipUyeleri = (e) => [...e.uyeler].sort((a, b) => b.ben - a.ben || b.oda - a.oda || EKIP_SIRA[a.hal] - EKIP_SIRA[b.hal] || a.ad.localeCompare(b.ad, "tr"));

/** Listede bir satır: ad, çevrimiçi sayısı, çaldırma. Tıklayınca üyeler ve düğmeler altında açılır. */
function ekipOgesi(e) {
  const li = el("li", "ek-oge"), acik = ekipAcikMi(e);
  const ust = el("div", "ek-ust");
  const bas = el("button", "ek-bas");
  bas.type = "button";
  bas.dataset.k = `ac/${e.id}`;
  bas.setAttribute("aria-expanded", String(acik));
  const ad = el("b", "", e.ad);
  ad.setAttribute("translate", "no");
  const gorusmede = e.uyeler.filter((u) => u.oda).length;
  const cevrimici = e.uyeler.filter((u) => u.hal !== "yok").length;
  const alt = el("small", gorusmede ? "var" : "", !e.bagli ? "Bağlanılıyor…" : gorusmede ? t("{0} kişi görüşmede", gorusmede) : t("{0}/{1} çevrimiçi", cevrimici, e.uyeler.length));
  bas.append(ad, alt);
  if (e.cevapsiz.length) {
    const r = el("i", "unread", String(e.cevapsiz.length));
    r.title = t("Cevapsız çağrı");
    bas.append(r);
  }
  bas.insertAdjacentHTML("beforeend", '<svg class="chev"><use href="#i-chevron"/></svg>');
  bas.addEventListener("click", () => {
    ek.acik = acik ? "" : e.id;
    store.set("ekipAcik", ek.acik);
    ekipCiz();
  });
  const yaz = iconBtn("i-chat", "Ekip sohbeti", () => sohbet.yazismaAc({ tur: "ekip", kim: e.id }));
  yaz.dataset.k = `sohbet/${e.id}`;
  if (e.okunmamis) yaz.append(el("b", "unread" + (e.sessiz ? " sessiz" : ""), e.okunmamis > 99 ? "99+" : String(e.okunmamis)));
  const cal = iconBtn("i-bell", "Herkesi çaldır", () => ekipCal(e.id, null));
  cal.dataset.k = `hizli/${e.id}`;
  cal.disabled = !e.uyeler.some(ekipCalinir);
  ust.append(bas, yaz, cal);
  li.append(ust);
  if (acik) li.append(ekipAyrinti(e));
  return li;
}

/** Hiç seçim yapılmadıysa ve tek ekip varsa o açık gelir. */
const ekipAcikMi = (e) => (ek.acik === null ? ek.d.ekipler.length === 1 : ek.acik === e.id);

function ekipAyrinti(e) {
  const kart = el("div", "ek-ayrinti");
  for (const c of e.cevapsiz.slice(-3)) {
    const s = el("div", "cevapsiz");
    s.innerHTML = `<svg><use href="#i-bell"/></svg>`;
    s.append(el("span", "", t("Cevapsız çağrı: {0}", c.ad)), el("time", "mono", ekipSaat(c.zaman)));
    kart.append(s);
  }
  if (e.cevapsiz.length) {
    kart.append(ekipDugme("btn link sil", "i-x", "Cevapsız çağrıları temizle", `sil/${e.id}`, () => invoke("ekip_cevapsiz_sil", { id: e.id }).catch(() => {})));
  }

  const ul = el("ul", "people");
  ul.append(...ekipUyeleri(e).map((u) => ekipSatir(e, u)));
  kart.append(ul);
  if (e.uyeler.length === 1) kart.append(el("p", "ek-not", "Ekipte şimdilik yalnızsın. Davet kodunu arkadaşlarına gönder; kodu bir kez yapıştıran üye olur."));

  const d = el("div", "ek-dugmeler");
  const oda = e.uyeler.filter((u) => u.oda).length;
  const herkes = ekipDugme("btn primary", "i-bell", "Herkesi çaldır", `herkes/${e.id}`, () => ekipCal(e.id, null));
  herkes.disabled = !e.uyeler.some(ekipCalinir);
  const gir = ekipDugme("btn soft", "i-phone", oda ? t("Görüşmeye katıl ({0})", oda) : "Görüşmeye gir", `gir/${e.id}`, () => ekipGir(e.id));
  const yaz = ekipDugme("btn soft tam", "i-chat", e.okunmamis ? t("Ekip sohbeti ({0} yeni)", e.okunmamis) : "Ekip sohbeti", `yaz/${e.id}`, () => sohbet.yazismaAc({ tur: "ekip", kim: e.id }));
  d.append(yaz, herkes, gir);
  kart.append(d);

  const alt = el("div", "ek-alt");
  alt.append(
    ekipDugme("btn link", "i-copy", "Davet kodunu kopyala", `kod/${e.id}`, () => ekipDavet(e)),
    ekipDugme("btn link ayril", "i-x", ek.onay === e.id ? "Emin misin? Ekipten ayrıl" : "Ayrıl", `ayril/${e.id}`, () => ekipAyril(e)),
  );
  kart.append(alt);
  return kart;
}

function ekipSaat(ms) {
  const d = new Date(ms), bugun = new Date().toDateString() === d.toDateString();
  return bugun ? fmtClock(ms) : d.toLocaleString(i18n.locale(), { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

async function ekipDavet(e) {
  let kod;
  try { kod = await invoke("ekip_kod", { id: e.id }); } catch (h) { return toast(String(h), "warn"); }
  const metin = t("GOS'ta \"{0}\" ekibime katıl!\nDavet kodu:\n{1}\n(GOS'u aç → Normal → \"Ekip\" → \"Davet kodu\" kutusuna yapıştır → \"Katıl\". Kodu bilen herkes ekibe girebilir; yalnızca arkadaşlarına gönder.)", e.ad, kod);
  copyText(metin, null, "Davet kopyalandı — yalnızca ekibe alacağın kişilere gönder.");
}

async function ekipAyril(e) {
  clearTimeout(ek.onayZ);
  if (ek.onay !== e.id) {
    ek.onay = e.id;
    ek.onayZ = setTimeout(() => { ek.onay = null; ekipCiz(); }, 4000);
    return ekipCiz();
  }
  ek.onay = null;
  try { await invoke("ekip_ayril", { id: e.id }); } catch (h) { toast(String(h), "warn"); }
  ekipYenile();
}

/** Odağı, yeniden kurulan listedeki aynı düğmede tutar. */
function ekipDegistir(kap, cocuklar) {
  const a = document.activeElement, k = a && kap.contains(a) ? a.dataset.k : null;
  kap.replaceChildren(...cocuklar);
  if (k) kap.querySelector(`[data-k="${CSS.escape(k)}"]`)?.focus({ preventScroll: true });
}

function ekipCiz() {
  if (gorunmuyor()) return;
  const { ekipler, rahatsiz } = ek.d;
  const ekibim = inCall && room && room.ekip ? ekipler.find((e) => e.id === room.ekip) : null;
  const ozet = JSON.stringify([ekipler, rahatsiz, i18n.lang, ek.onay, ek.acik, inCall, ekibim && ekibim.id, kullaniciAdi, gorselim.url.length]);
  if (ozet === ek.cizilen) return;
  ek.cizilen = ozet;

  const yeni = ekipler.reduce((n, e) => n + e.cevapsiz.length + (e.sessiz ? 0 : e.okunmamis), 0);
  const rozet = $("ekip-rozet");
  put(rozet, yeni > 99 ? "99+" : String(yeni));
  setHidden(rozet, !yeni);
  $("ekip-rahatsiz").checked = rahatsiz;
  setHidden($("ekip-dnd"), !ekipler.length);
  setHidden($("ekip-tanit"), !!ekipler.length); // nasıl çalıştığı yalnızca ilk ekipten önce
  setHidden($("ekip-kart"), !ekipler.length);
  ekipDegistir($("ekipler"), inCall ? [] : ekipler.map(ekipOgesi));

  // Görüşmede: ekipten henüz gelmemiş olanlar
  const gelmeyen = ekibim ? ekipUyeleri(ekibim).filter((u) => !u.ben && !u.oda) : [];
  setHidden($("ekip-cagir"), !gelmeyen.length);
  ekipDegistir($("ekip-cagir-liste"), gelmeyen.map((u) => ekipSatir(ekibim, u)));
}

/** Ekipte görünen küçük görsel: 96×96, en çok 8 KB (src/ekip.rs) */
async function ekipGorselim() {
  let veri = new Uint8Array(0);
  if (gorselim.url) {
    const img = new Image();
    img.src = gorselim.url;
    try { await img.decode(); } catch { return; }
    const c = document.createElement("canvas");
    c.width = c.height = 96;
    const x = c.getContext("2d");
    x.imageSmoothingQuality = "high";
    x.drawImage(img, 0, 0, 96, 96);
    for (const k of [0.8, 0.6, 0.4, 0.2]) {
      const b = await webpYap(c, k);
      if (!b || b.length > 8192) continue;
      veri = b;
      break;
    }
  }
  invoke("ekip_gorselim", veri).catch(() => {});
  ekipCiz();
}

async function ekipForm(komut, girdi, dugme) {
  const alan = $(girdi), b = $(dugme), hata = $("ekip-hata");
  const deger = alan.value.trim();
  const sonuc = (m) => { put(hata, m); setHidden(hata, !m); };
  sonuc("");
  if (!deger) { alan.focus(); return; }
  for (const x of ["ekip-kur", "ekip-katil"]) $(x).disabled = true;
  b.classList.add("loading");
  try {
    ek.acik = await invoke(komut, komut === "ekip_kur" ? { ad: deger } : { kod: deger });
    store.set("ekipAcik", ek.acik);
    alan.value = "";
    toast(komut === "ekip_kur" ? "Ekip kuruldu. Davet kodunu arkadaşlarına gönder." : "Ekibe katıldın.");
    await ekipYenile();
  } catch (e) { sonuc(String(e)); }
  b.classList.remove("loading");
  for (const x of ["ekip-kur", "ekip-katil"]) $(x).disabled = false;
}

function ekipBasla() {
  hatBasla();
  $("ekip-kur").addEventListener("click", () => ekipForm("ekip_kur", "ekip-ad", "ekip-kur"));
  $("ekip-katil").addEventListener("click", () => ekipForm("ekip_katil", "ekip-kod", "ekip-katil"));
  $("ekip-ad").addEventListener("keydown", (e) => { if (e.key === "Enter" && !$("ekip-kur").disabled) $("ekip-kur").click(); });
  $("ekip-kod").addEventListener("keydown", (e) => { if (e.key === "Enter" && !$("ekip-katil").disabled) $("ekip-katil").click(); });
  $("ekip-rahatsiz").addEventListener("change", (e) => invoke("ekip_ben", { ad: null, rahatsiz: e.target.checked }).catch(() => {}));
  document.addEventListener("dil", () => { ek.cizilen = ""; ekipCiz(); });
  try { window.__TAURI__.event.listen("ekip", ekipYenile); } catch {}
  if (kullaniciAdi) invoke("ekip_ben", { ad: kullaniciAdi, rahatsiz: null }).catch(() => {});
  return ekipYenile();
}
