// Rehber ve doğrudan mesajlar: kişiler istenen adla kaydedilir, tek tıkla aranır ya da mesaj atılır.
// Gönderme, giden kutusu ve şifreleme Rust'tadır (src/hat.rs, gui/src/dm.rs). `ekip_durum`daki `hat` bölümünden çizilir;
// hat.js'teki `hatCiz` çağırır.
"use strict";

const rh = {
  cizilen: "",
  kp: null, // düzenlenen kişi (kişi penceresi)
  dm: null, // açık yazışmanın kimliği
  jeton: 0,
  urls: [],
  ticks: new Map(), // bizim mesajlarımızın durum yazısı (zaman → öğe)
};

/** Rehberdeki adı; kayıtlı değilse null. */
function kisiAdi(no) {
  const k = hat.d && hat.d.kisiler.find((x) => x.no === no);
  return k ? k.ad : null;
}

/** Listede gösterilecekler: okunmamışı olanlar, sonra rehber (ada göre), sonra rehberde olmayan yazışmalar. */
function rehberListe(d) {
  const sohbet = new Map(d.sohbetler.map((s) => [s.no, s]));
  const kisiler = d.kisiler.map((k) => ({ no: k.no, ad: k.ad, kayitli: true, s: sohbet.get(k.no) }));
  const digerleri = d.sohbetler.filter((s) => !kisiAdi(s.no)).map((s) => ({ no: s.no, ad: s.ad || s.no, kayitli: false, s }));
  const hepsi = [...kisiler, ...digerleri];
  const okunmamis = (x) => (x.s ? x.s.okunmamis : 0);
  return [...hepsi.filter(okunmamis).sort((a, b) => b.s.z - a.s.z), ...hepsi.filter((x) => !okunmamis(x))];
}

function kisiSatir(x) {
  const li = el("li", "person hat-oge kisi-oge");
  const av = el("div", "avatar", initials(x.ad));
  av.setAttribute("translate", "no");
  av.style.setProperty("--h", hue(x.ad));
  const info = el("div", "p-info");
  const ad = el("div", "p-name");
  const adYazi = el("span", "", x.ad);
  adYazi.setAttribute("translate", "no");
  ad.append(adYazi);
  if (!x.kayitli) ad.append(el("small", "", t("kayıtlı değil")));
  const yeni = x.s ? x.s.okunmamis : 0;
  const alt = el("div", "p-state" + (yeni ? " yeni" : ""));
  if (yeni) alt.textContent = yeni === 1 ? t("Yeni mesaj") : t("{0} yeni mesaj", yeni);
  else if (x.s) alt.textContent = t("Son mesaj: {0}", hatSaat(x.s.z));
  const no = el("div", "p-no mono", x.no);
  no.setAttribute("translate", "no");
  info.append(ad, alt, no);
  const dug = el("div", "kisi-dugme");
  const mesaj = iconBtn("i-chat", "Mesaj gönder", () => dmAc(x.no));
  mesaj.dataset.k = "mesaj/" + x.no;
  if (yeni) {
    const r = el("b", "unread", yeni > 99 ? "99+" : String(yeni));
    mesaj.append(r);
  }
  const ara = iconBtn("i-phone", "Ara", () => hatAra(x.no));
  ara.dataset.k = "ara/" + x.no;
  ara.disabled = inCall && !!room && !!room.hat;
  const video = iconBtn("i-video", "Görüntülü ara", () => hatAra(x.no, true));
  video.dataset.k = "video/" + x.no;
  video.disabled = ara.disabled;
  const duz = x.kayitli
    ? iconBtn("i-gear", "Düzenle", () => kisiPencere({ no: x.no, ad: x.ad }, true))
    : iconBtn("i-user", "Rehbere kaydet", () => kisiPencere({ no: x.no, ad: x.s ? x.s.ad : "" }, false));
  duz.dataset.k = "duz/" + x.no;
  dug.append(mesaj, ara, video, duz);
  li.append(av, info, dug);
  return li;
}

function rehberCiz(d) {
  const ozet = JSON.stringify([d.kisiler, d.sohbetler, i18n.lang, inCall && room && room.hat]);
  if (ozet !== rh.cizilen) {
    rh.cizilen = ozet;
    const liste = rehberListe(d);
    ekipDegistir($("rehber-liste"), liste.map(kisiSatir));
    setHidden($("rehber-bos"), liste.length > 0);
  }
  if (rh.dm) dmBaslik();
  dmTikler();
}

/** Okunmamış mesaj sayısı (Doğrudan sekmesinin rozeti için) */
function dmOkunmamis(d) {
  return d.sohbetler.reduce((n, s) => n + (s.no === rh.dm ? 0 : s.okunmamis), 0);
}

// ── Kişi penceresi ───────────────────────────────────────────
function kisiPencere(k, kayitli) {
  rh.kp = kayitli ? k : null;
  put($("kp-baslik"), kayitli ? "Kişiyi düzenle" : "Kişi ekle");
  $("kp-ad").value = k ? k.ad : "";
  $("kp-no").value = k ? k.no : "";
  setHidden($("kp-sil"), !kayitli);
  alanHata("kp-hata", "");
  $("kisi-pencere").showModal();
  (k && k.no ? $("kp-ad") : $("kp-no")).focus();
}

async function kisiKaydet(e) {
  e.preventDefault();
  const b = $("kp-kaydet");
  b.disabled = true;
  try {
    await invoke("hat_kisi_kaydet", { no: $("kp-no").value, ad: $("kp-ad").value, eski: rh.kp ? rh.kp.no : null });
    $("kisi-pencere").close();
    ekipYenile();
  } catch (err) {
    alanHata("kp-hata", String(err));
  } finally {
    b.disabled = false;
  }
}

async function kisiSil() {
  const k = rh.kp;
  if (!k) return;
  if (!(await onayla("Kişi rehberden silinsin mi?", t("{0} rehberden çıkar. Yazışmalarınız ve son aramalar silinmez.", k.ad), "Sil"))) return;
  try { await invoke("hat_kisi_sil", { no: k.no }); } catch (e) { toast(String(e), "warn"); }
  $("kisi-pencere").close();
  ekipYenile();
}

// ── Yazışma penceresi ────────────────────────────────────────
function dmBaslik() {
  const no = rh.dm;
  const kayitli = kisiAdi(no);
  const s = hat.d && hat.d.sohbetler.find((x) => x.no === no);
  const ad = kayitli || (s && s.ad) || no;
  const av = $("dm-avatar");
  putRaw(av, initials(ad));
  av.style.setProperty("--h", hue(ad));
  putRaw($("dm-ad"), ad);
  putRaw($("dm-no"), no);
  const kb = $("dm-kisi");
  kb.title = t(kayitli ? "Düzenle" : "Rehbere kaydet");
  kb.setAttribute("aria-label", kb.title);
  kb.firstElementChild.firstElementChild.setAttribute("href", kayitli ? "#i-gear" : "#i-user");
  $("dm-ara").disabled = inCall && !!room && !!room.hat;
}

async function dmAc(no) {
  rh.dm = no;
  dmBaslik();
  const d = $("dm-pencere");
  $("dm-mesajlar").replaceChildren();
  if (!d.open) d.showModal();
  $("dm-yazi").focus();
  await dmYukle(true);
}

function dmTemizle() {
  rh.jeton++;
  rh.dm = null;
  rh.ticks.clear();
  for (const u of rh.urls) URL.revokeObjectURL(u);
  rh.urls = [];
  $("dm-mesajlar").replaceChildren();
}

/** Mesajları yeniden çizer. `asagi`: sona kaydır (yoksa yalnızca zaten sondaysa). */
async function dmYukle(asagi) {
  const no = rh.dm, j = ++rh.jeton;
  let r;
  try { r = await invoke("dm_oku", { no }); } catch (e) { toast(String(e), "warn"); return; }
  if (j !== rh.jeton) return;
  const kap = $("dm-mesajlar");
  const sonda = asagi || kap.scrollHeight - kap.scrollTop - kap.clientHeight < 80;
  for (const u of rh.urls) URL.revokeObjectURL(u);
  rh.urls = [];
  rh.ticks.clear();
  const p = document.createDocumentFragment();
  let son = null;
  for (const m of r.mesajlar) {
    const yeniGun = !son || new Date(son.zaman).toDateString() !== new Date(m.zaman).toDateString();
    if (yeniGun) p.append(el("div", "gun-ayrac", gunAdi(m.zaman)));
    const box = mesajKutusu(m, !yeniGun && mesajDevam(son, m), m.metin !== null ? null : saklananDosya(m, rh.urls));
    if (m.benim && m.metin !== null) dmTik(box, m.zaman);
    p.append(box);
    son = m;
  }
  if (!r.mesajlar.length) p.append(el("p", "chat-empty", t("Henüz mesaj yok. İlk mesajı sen yaz.")));
  kap.replaceChildren(p);
  dmTikler();
  if (sonda) kap.scrollTop = kap.scrollHeight;
  invoke("dm_okundu", { no }).catch(() => {});
}

function dmTik(box, z) {
  const tk = el("span", "tick");
  rh.ticks.set(z, tk);
  box.append(tk);
}

/** Bizim mesajlarımız: ulaşmayanlar "bekliyor", en son ulaşan "iletildi". */
function dmTikler() {
  if (!rh.dm || !hat.d) return;
  const bekleyen = new Set(hat.d.bekleyen.filter((b) => b.no === rh.dm).map((b) => b.z));
  const sonUlasan = Math.max(-1, ...[...rh.ticks.keys()].filter((z) => !bekleyen.has(z)));
  for (const [z, tk] of rh.ticks) {
    const d = bekleyen.has(z) ? "kismen" : z === sonUlasan ? "iletildi" : "";
    tk.dataset.d = d;
    tk.textContent = d === "kismen" ? t("ulaşmadı · bekliyor") : d === "iletildi" ? t("✓ iletildi") : "";
  }
}

async function dmGonder() {
  const y = $("dm-yazi"), metin = y.value.trim(), no = rh.dm;
  if (!metin || !no) return;
  y.value = "";
  dmBuyut();
  try {
    const m = await invoke("dm_yaz", { no, metin });
    if (no !== rh.dm) return;
    const kap = $("dm-mesajlar");
    kap.querySelector(".chat-empty")?.remove();
    const sonBox = kap.lastElementChild;
    const devam = sonBox && sonBox.classList.contains("mine");
    const box = mesajKutusu(m, devam, null);
    dmTik(box, m.zaman);
    kap.append(box);
    kap.scrollTop = kap.scrollHeight;
    await ekipYenile();
  } catch (e) {
    y.value = metin;
    toast(String(e), "warn");
  }
}

function dmBuyut() {
  const y = $("dm-yazi");
  y.style.height = "auto";
  y.style.height = Math.min(140, y.scrollHeight + 2) + "px";
}

async function dmSil() {
  const no = rh.dm;
  if (!no) return;
  if (!(await onayla("Yazışma silinsin mi?", "Bu kişiyle yazışmalar ve görüşmelerdeki sohbet bu cihazdan silinir; henüz ulaşmamış mesajların gönderilmez. Geri alınamaz; karşındakinin kayıtlarını etkilemez.", "Sil"))) return;
  try { await invoke("dm_sil", { no }); } catch (e) { toast(String(e), "warn"); }
  $("dm-pencere").close();
  ekipYenile();
}

/** Gelen mesajın bildirimi (yazışması açık değilse) */
function dmBildir(b) {
  toast(`${b.ad}: ${b.ekip}`, "", true);
}

function rehberBasla() {
  for (const id of ["kisi-pencere", "dm-pencere"]) pencereKur($(id));
  $("rehber-ekle").addEventListener("click", () => {
    const h = $("hat-hedef").value.trim();
    kisiPencere(h ? { no: h, ad: "" } : null, false);
  });
  $("kp-form").addEventListener("submit", kisiKaydet);
  $("kp-sil").addEventListener("click", kisiSil);
  for (const id of ["kp-ad", "kp-no"]) $(id).addEventListener("input", () => alanHata("kp-hata", ""));
  $("dm-pencere").addEventListener("close", dmTemizle);
  $("dm-gonder").addEventListener("click", dmGonder);
  $("dm-yazi").addEventListener("input", dmBuyut);
  $("dm-yazi").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !ANDROID && !e.shiftKey && !e.isComposing) { e.preventDefault(); dmGonder(); }
  });
  for (const [id, goruntulu] of [["dm-ara", false], ["dm-goruntulu", true]]) {
    $(id).addEventListener("click", () => { const no = rh.dm; $("dm-pencere").close(); hatAra(no, goruntulu); });
  }
  $("dm-kisi").addEventListener("click", () => {
    const no = rh.dm, ad = kisiAdi(no);
    const s = hat.d && hat.d.sohbetler.find((x) => x.no === no);
    kisiPencere({ no, ad: ad || (s && s.ad) || "" }, !!ad);
  });
  $("dm-sil").addEventListener("click", dmSil);
  // Mesaj geldi ya da ulaştı: açık yazışma yenilenir
  try {
    window.__TAURI__.event.listen("dm", (e) => {
      if (rh.dm && e.payload === rh.dm) dmYukle(false);
      ekipYenile();
    });
  } catch {}
  document.addEventListener("dil", () => { rh.cizilen = ""; if (hat.d) rehberCiz(hat.d); });
}
