// Ghost of 50cr4735 — arayüz mantığı. Framework yok; arka uçla yalnızca Tauri komutlarıyla konuşur.
// Kaynak dostu: durum yalnızca görüşmedeyken ve pencere görünürken sorgulanır.
"use strict";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
/** Linux sürümü: bazı yazılar başka (style.css'te .yalniz-win / .yalniz-linux) */
const LINUX = !!window.GOS_LINUX;
if (LINUX) {
  document.documentElement.classList.add("linux");
  $("mik-uyari").innerHTML = "Mikrofonun çok kısık. Sistemin ses ayarlarında <b>giriş</b> seviyesini artır.";
  $("oto-baslat-not").textContent = "Oturum açılınca GOS pencere açmadan, sistem tepsisindeki simgede başlar";
}

const ui = {
  chip: $("chip"), kurulum: $("kurulum"), gorusme: $("gorusme"),
  kod: $("kod"), kopyala: $("kopyala"), nat: $("nat"),
  hedef: $("hedef"), sifre: $("sifre"), goz: $("goz"),
  baglan: $("baglan"), bekle: $("bekle"), hata: $("hata"),
  giris: $("giris"), cikis: $("cikis"), bitrate: $("bitrate"), gurultu: $("gurultu"), agc: $("agc"), yanki: $("yanki"),
  avatar: $("avatar"), pDurum: $("p-durum"), pAdres: $("p-adres"), sure: $("sure"),
  bekleme: $("bekleme"), beklemeMetin: $("bekleme-metin"), kod2: $("kod2"), kopyala2: $("kopyala2"), ipuclari: $("ipuclari"),
  mMik: $("m-mik"), mHop: $("m-hop"),
  mute: $("mute"), vol: $("vol"), volVal: $("vol-val"),
  sRtt: $("s-rtt"), sKayip: $("s-kayip"), sKurt: $("s-kurt"), sMik: $("s-mik"), mikUyari: $("mik-uyari"),
  rozet: $("rozet"), bitir: $("bitir"), toast: $("toast"),
  sesKart: $("ses-kart"), efektler: $("efektler"), efektSecili: $("efekt-secili"), ozel: $("ozel"),
  perde: $("perde"), perdeVal: $("perde-val"), tini: $("tini"), tiniVal: $("tini-val"),
  dene: $("dene"), deneSatir: $("dene-satir"), mDene: $("m-dene"), ayarlar: $("ayarlar"),
  tOda: $("t-oda"), tKod: $("t-kod"), odaBolum: $("oda-bolum"), kodBolum: $("kod-bolum"),
  oda: $("oda"), odaSifre: $("oda-sifre"), zar: $("zar"), goz2: $("goz2"),
  odaHata: $("oda-hata"), katil: $("katil"), kur: $("kur"), davet: $("davet"), torDurum: $("tor-durum"),
  odaKart: $("oda-kart"), odaAd: $("oda-ad"), odaSayi: $("oda-sayi"), sure2: $("sure2"),
  kisiler: $("kisiler"), yalniz: $("yalniz"), davet2: $("davet2"), odaUyari: $("oda-uyari"), odaKilit: $("oda-kilit"),
  kisiKart: $("kisi-kart"), mHopAd: $("m-hop-ad"),
  tGorusme: $("t-gorusme"), tGorusmeAd: $("t-gorusme-ad"), tSohbet: $("t-sohbet"), okunmamis: $("okunmamis"),
  sohbetKart: $("sohbet-kart"), mesajlar: $("mesajlar"), sohbetBos: $("sohbet-bos"),
  ekle: $("ekle"), yazi: $("yazi"), birak: $("birak"),
};

let myCode = null;
let inCall = false;
let kullaniciAdi = ""; // giriş ekranında yazılan ad (her yerde bu kullanılır)
let pollTimer = 0;
let minimized = false;
// Pencere tepsiye gizlendi mi (WebView2 bunu sayfaya bildirmez; Rust "pencere-gorunur" olayıyla söyler)
let pencereGizli = !!window.GOS_ARKA; // Windows ile birlikte, pencere açılmadan başladık
const gorunmuyor = () => minimized || pencereGizli || document.hidden;
let meterMik = 0, meterHop = 0;
let wasConnected = false;
let baglaniyor = false; // odaya/koda bağlanma isteği sürüyor: bu sırada mod değiştirilemez
let testing = false;
let meterDene = 0;
let fxList = [];
let mode = store_get_mode();
let room = null; // { ad, sifre, en_fazla, kurulan?, ekip?, hat?, no? } — odadaysak
const rows = new Map(); // kimlik → { li, av, name, state, vol, meter }
const beklemeVarsayilan = ui.beklemeMetin.innerHTML;

// ── Yardımcılar ──────────────────────────────────────────────
function store_get_mode() {
  const m = window.ayar.get("mod", "oda");
  return ["kod", "ekip", "kur"].includes(m) ? m : "oda";
}
const store = window.ayar; // ayar.js

// Yanıp sönen noktalar ve çalan telefon simgesi: CSS animasyonu yerine 0,8 sn'lik tek zamanlayıcı (sonsuz
// animasyon her karede birleştirme yaptırırdı). Windows'ta animasyonlar kapalıysa yanıp sönmez.
const azHareket = matchMedia("(prefers-reduced-motion: reduce)");
const yanan = new Set();
let yanZaman = 0;
function yanip(el, ac) {
  ac = ac && !azHareket.matches;
  if (ac === yanan.has(el)) return;
  if (ac) yanan.add(el);
  else { yanan.delete(el); el.classList.remove("sonuk"); }
  clearInterval(yanZaman);
  yanZaman = yanan.size ? setInterval(() => { if (!gorunmuyor()) for (const x of yanan) x.classList.toggle("sonuk"); }, 800) : 0;
}

function setChip(kind, text) {
  if (ui.chip.dataset.kind !== kind) ui.chip.dataset.kind = kind;
  yanip(ui.chip.firstElementChild, kind === "busy");
  put(ui.chip.lastElementChild, text);
}

let toastTimer = 0;
/** `raw`: sohbet mesajı gibi kullanıcı yazısı, çevrilmez; `is`: bildirime tıklanınca yapılacak */
function toast(msg, kind = "", raw = false, is = null) {
  if (raw) ui.toast.setAttribute("translate", "no"); else ui.toast.removeAttribute("translate");
  ui.toast.textContent = msg;
  // Açık pencere (dialog) her şeyin üstündedir: bildirim onun içinde görünür.
  ([...document.querySelectorAll("dialog[open]")].pop() || document.body).append(ui.toast);
  ui.toast.className = "toast " + kind + (is ? " tikla" : "");
  ui.toast.onclick = is && (() => { ui.toast.hidden = true; is(); });
  ui.toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (ui.toast.hidden = true), 4200);
}

function showError(msg) {
  ui.hata.textContent = msg;
  ui.hata.hidden = !msg;
}

function fmtTime(ms) {
  const s = Math.floor(ms / 1000), h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  const p = (n) => String(n).padStart(2, "0");
  return h ? `${h}:${p(m)}:${p(r)}` : `${p(m)}:${p(r)}`;
}

// RMS (0..1) → gösterge (0..1), -60 dB ile 0 dB arası
const level = (rms) => Math.min(1, Math.max(0, (20 * Math.log10(rms + 1e-9) + 60) / 60));

async function copyCode(btn) {
  if (!myCode) return;
  let ok = false;
  try { await navigator.clipboard.writeText(myCode); ok = true; } catch {}
  if (!ok) { try { ok = await invoke("panoya_kopyala", { metin: myCode }); } catch {} }
  if (ok) {
    const use = btn.querySelector("use");
    btn.classList.add("done"); use.setAttribute("href", "#i-check");
    setTimeout(() => { btn.classList.remove("done"); use.setAttribute("href", "#i-copy"); }, 1600);
    toast("Kod kopyalandı — arkadaşına gönder.");
  }
}

// ── Kurulum ──────────────────────────────────────────────────
async function prepare() {
  setChip("busy", "Hazırlanıyor");
  myCode = null;
  ui.kod.textContent = "000.000.000.000:00000";
  ui.kod.classList.add("skeleton");
  ui.kopyala.disabled = ui.baglan.disabled = ui.bekle.disabled = ui.katil.disabled = ui.kur.disabled = true;
  ui.nat.dataset.kind = "wait";
  ui.nat.lastElementChild.textContent = "İnternet adresin bulunuyor…";
  try {
    const h = await invoke("hazirla");
    myCode = h.kod;
    ui.kod.classList.remove("skeleton");
    ui.kod.textContent = h.kod || "bulunamadı";
    ui.kopyala.disabled = !h.kod;
    const nat = {
      uygun: ["ok", "Ağın uygun — doğrudan bağlantı büyük ihtimalle kurulur."],
      simetrik: ["warn", "Ağın zorlu (simetrik NAT). Arkadaşının ağı uygunsa yine çalışabilir."],
      bilinmiyor: ["warn", "Ağ türü belirlenemedi."],
      yok: ["err", "İnternet adresi bulunamadı. Aynı ağdaysanız yerel IP ile bağlanın."],
    }[h.nat];
    ui.nat.dataset.kind = nat[0];
    ui.nat.lastElementChild.textContent = nat[1];
    setChip(h.kod ? "ok" : "warn", h.kod ? "Hazır" : "Sınırlı");
  } catch (e) {
    if (inCall) return; // bu arada bir görüşme başladı (ör. ekipten çağrı)
    ui.kod.classList.remove("skeleton");
    ui.kod.textContent = "—";
    ui.nat.dataset.kind = "err";
    ui.nat.lastElementChild.textContent = String(e);
    setChip("err", "Hata");
  }
  ui.baglan.disabled = ui.bekle.disabled = ui.katil.disabled = ui.kur.disabled = false;
}

async function loadDevices() {
  try {
    const c = await invoke("cihazlar");
    const fill = (sel, names, def, saved) => {
      sel.replaceChildren();
      const o = new Option(def ? `Varsayılan (${def})` : "Varsayılan", "");
      sel.add(o);
      for (const n of names) sel.add(new Option(n, n));
      sel.value = names.includes(saved) ? saved : "";
    };
    fill(ui.giris, c.girisler, c.varsayilan_giris, store.get("giris", ""));
    fill(ui.cikis, c.cikislar, c.varsayilan_cikis, store.get("cikis", ""));
  } catch (e) {
    toast("Ses cihazları okunamadı: " + e, "warn");
  }
}

// ── Mod: Normal (performans) / Ghost (gizlilik). Girişten sonraki ekranda her açılışta seçilir, kaydedilmez. ──
let ghost = false;
function setPrivacy(g) {
  ghost = g;
  document.body.classList.toggle("tema-ghost", g);
  document.body.classList.toggle("tema-normal", !g);
  setHidden($("ghost-not"), !g);
  setHidden($("normal-not"), g);
  const simge = $("mod-simge");
  simge.firstElementChild.src = g ? "img/ghost.png" : "img/logo.png";
  simge.setAttribute("aria-label", tx(g ? "Ghost modu açık" : "Normal mod açık"));
  // Ghost'ta yalnızca kurulan oda (Tor); öbürlerinde IP adresi görünür
  for (const b of [ui.tOda, ui.tKod, $("t-ekip")]) setHidden(b, g);
  invoke("ekip_ghost", { acik: g }).then(ekipYenile).catch(() => {});
  setMode(store_get_mode());
  // Bir modda yazılan oda adı ve parola öbürüne geçmesin
  ui.oda.value = g ? "" : store.get("oda", "");
  ui.odaSifre.value = "";
  sifreGoster(ui.odaSifre, ui.goz2, false);
}

function settings() {
  return {
    ghost,
    giris: ui.giris.value || null,
    cikis: ui.cikis.value || null,
    bitrate: Number(ui.bitrate.value),
    gurultu: ui.gurultu.checked,
    agc: ui.agc.checked,
    yanki: ui.yanki.checked,
    ses: Number(ui.vol.value) / 100,
    ...fx,
  };
}

function saveSettings() {
  store.set("giris", ui.giris.value);
  store.set("cikis", ui.cikis.value);
  store.set("bitrate", ui.bitrate.value);
  store.set("gurultu", ui.gurultu.checked);
  store.set("agc", ui.agc.checked);
  store.set("yanki", ui.yanki.checked);
}

async function connect(waitOnly) {
  showError("");
  ui.hedef.removeAttribute("aria-invalid");
  const hedef = waitOnly ? "" : ui.hedef.value.trim();
  if (!waitOnly && !hedef) {
    ui.hedef.setAttribute("aria-invalid", "true");
    ui.hedef.focus();
    return showError("Arkadaşının bağlantı kodunu yapıştır.");
  }
  if (!waitOnly && myCode && hedef.replace(/\s/g, "") === myCode) {
    ui.hedef.setAttribute("aria-invalid", "true");
    return showError("Bu senin kendi kodun; arkadaşınınkini gir.");
  }
  const btn = waitOnly ? ui.bekle : ui.baglan;
  ui.baglan.disabled = ui.bekle.disabled = true;
  btn.classList.add("loading");
  saveSettings();
  baglaniyor = true;
  try {
    const b = await invoke("baglan", { hedef, sifre: ui.sifre.value, ayarlar: settings() });
    enterCall(b);
  } catch (e) {
    showError(String(e));
    if (String(e).includes("Kod")) ui.hedef.setAttribute("aria-invalid", "true");
  } finally {
    baglaniyor = false;
    btn.classList.remove("loading");
    ui.baglan.disabled = ui.bekle.disabled = false;
  }
}

// ── Oda ──────────────────────────────────────────────────────
/** `m`: "oda" (Buluşma Noktası) | "kur" (Oda Kur) | "ekip" | "kod" (Doğrudan) */
function setMode(m) {
  if (ghost) m = "kur";
  else store.set("mod", m);
  mode = m;
  for (const [b, x] of [[ui.tOda, "oda"], [$("t-kur"), "kur"], [$("t-ekip"), "ekip"], [ui.tKod, "kod"]]) b.setAttribute("aria-selected", String(m === x));
  ui.odaBolum.hidden = m !== "oda" && m !== "kur";
  if (!ui.odaBolum.hidden) odaFormu(m === "kur");
  ui.kodBolum.hidden = m !== "kod";
  $("ekip-bolum").hidden = m !== "ekip";
  if (typeof hat !== "undefined") { hat.cizilen = ""; hatCiz(hat.d); }
}

/** Buluşma Noktası ile Oda Kur aynı formu kullanır. */
function odaFormu(kurulan) {
  put($("oda-tanit"), kurulan
    ? "Bir kişi odayı kurar, diğerleri aynı ad ve parolayla katılır. Kuran kişi odadakileri susturabilir, çıkarabilir ve odayı kilitleyebilir; o çıkınca oda kapanır."
    : "Aynı adı ve parolayı yazan herkes burada buluşur. Kuran biri yoktur: kim ne zaman isterse girer, çıkar.");
  put($("oda-etiket"), kurulan ? "Oda adı" : "Buluşma noktasının adı");
  put($("sifre-etiket"), kurulan ? "Oda parolası" : "Parola");
  setHidden(ui.kur, !kurulan);
  put(ui.katil.lastElementChild, kurulan ? "Odaya katıl" : "Buluşma noktasına gir");
  put(ui.davet, kurulan ? "Davet metnini kopyala (oda adı + parola)" : "Davet metnini kopyala (ad + parola)");
  showRoomError("");
}

function showRoomError(msg, el) {
  ui.odaHata.textContent = msg;
  ui.odaHata.hidden = !msg;
  for (const f of [ui.oda, ui.odaSifre]) f.removeAttribute("aria-invalid");
  if (el) { el.setAttribute("aria-invalid", "true"); el.focus(); }
}

// Rastgele oda adı ve parola: büyük/küçük harf ve rakamlardan oluşan uzun, tahmin edilemez diziler.
// Web Crypto kullanılır; 62'ye tam bölünmeyen baytlar atılır (sapma olmasın diye).
const ABC62 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
function rastgele(n) {
  let s = "";
  while (s.length < n) {
    for (const x of crypto.getRandomValues(new Uint8Array(n * 2))) {
      if (x < 248 && s.length < n) s += ABC62[x % 62];
    }
  }
  return s;
}
function randomRoom() {
  // Oda adı büyük/küçük harf ayırmaz: 24 karakter ≈ 124 bit. Parola ayırır: 32 karakter ≈ 190 bit.
  ui.oda.value = rastgele(24);
  ui.odaSifre.value = rastgele(32);
  sifreGoster(ui.odaSifre, ui.goz2, true);
  showRoomError("");
}
function sifreGoster(kutu, goz, acik) {
  kutu.type = acik ? "text" : "password";
  goz.querySelector("use").setAttribute("href", acik ? "#i-eye-off" : "#i-eye");
  goz.title = acik ? "Parolayı gizle" : "Parolayı göster";
}

async function copyText(text, btn, msg) {
  let ok = false;
  try { await navigator.clipboard.writeText(text); ok = true; } catch {}
  if (!ok) { try { ok = await invoke("panoya_kopyala", { metin: text }); } catch {} }
  if (ok) {
    toast(msg);
    if (btn) { btn.classList.add("done"); setTimeout(() => btn.classList.remove("done"), 1600); }
  } else toast("Panoya kopyalanamadı.", "warn");
}

function inviteText(oda, sifre) {
  if (ghost) return t("Ghost of 50cr4735 — Ghost odama gel!\nOda adı: {0}\nParola: {1}\n(Uygulamayı aç → \"Ghost\" modunu seç → bu oda adını ve parolayı yaz → \"Odaya katıl\". Bağlantı Tor üzerinden olur, ilk seferde 10–60 sn sürebilir.)\nBu mesajı güvenli bir yoldan gönder ve okuduktan sonra sil.", oda, sifre);
  if (room ? room.kurulan : mode === "kur") return t("Ghost of 50cr4735 odama gel!\nOda adı: {0}\nParola: {1}\n(Ghost of 50cr4735 uygulamasını aç → \"Normal\" → \"Oda Kur\" → bu oda adını ve parolayı yaz → \"Odaya katıl\")", oda, sifre);
  return t("Ghost of 50cr4735'te buluşalım!\nBuluşma noktası: {0}\nParola: {1}\n(Ghost of 50cr4735 uygulamasını aç → \"Normal\" → \"Buluşma Noktası\" → bu adı ve parolayı yaz → \"Buluşma noktasına gir\")", oda, sifre);
}

function copyInvite(btn) {
  const oda = room ? room.ad : ui.oda.value.trim();
  const sifre = room ? room.sifre : ui.odaSifre.value;
  if (!oda) return showRoomError("Önce bir ad yaz (ya da zarla rastgele üret).", ui.oda);
  copyText(inviteText(oda, sifre), btn, "Davet kopyalandı — arkadaşlarına gönder.");
}

async function joinRoom(kur) {
  kur = kur === true;
  const kurulan = mode === "kur";
  const oda = ui.oda.value.trim();
  const sifre = ui.odaSifre.value;
  const ad = kullaniciAdi;
  if (!ad) { showIntro(); return introErr("Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür."); }
  if (!oda) return showRoomError("Önce bir ad yaz (ya da zarla rastgele üret).", ui.oda);
  showRoomError("");
  if (!ghost) store.set("oda", oda);
  saveSettings();
  const btn = kur ? ui.kur : ui.katil;
  const label = btn.lastElementChild.textContent;
  ui.katil.disabled = ui.kur.disabled = true;
  btn.classList.add("loading");
  btn.lastElementChild.textContent = ghost ? "Hazırlanıyor" : kur ? "Oda kuruluyor" : "Bağlanılıyor";
  baglaniyor = true;
  try {
    const b = await invoke("odaya_katil", { oda, sifre, ad, ayarlar: settings(), kur: kurulan ? kur : null });
    room = { ad: b.oda, sifre, en_fazla: b.en_fazla, benim: ad, kurulan, kurdum: kur };
    enterCall(b);
    if (!sifre) toast("Parola boş: adı bilen herkes katılabilir.", "warn");
  } catch (e) {
    showRoomError(String(e), String(e).includes("Oda adı") ? ui.oda : null);
  } finally {
    baglaniyor = false;
    btn.classList.remove("loading");
    btn.lastElementChild.textContent = label;
    ui.katil.disabled = ui.kur.disabled = false;
  }
}

const initials = i18n.basHarf;
/** Addan türetilen sabit bir renk */
function hue(name) {
  let h = 0;
  for (const c of name) h = (h * 31 + c.codePointAt(0)) >>> 0;
  return h % 360;
}

function makeRow(id, me) {
  const li = document.createElement("li");
  li.className = "person" + (me ? " me" : "");
  const av = document.createElement("div"); av.className = "avatar"; av.setAttribute("translate", "no");
  const info = document.createElement("div"); info.className = "p-info";
  const name = document.createElement("div"); name.className = "p-name"; name.setAttribute("translate", "no");
  const state = document.createElement("div"); state.className = "p-state";
  const code = document.createElement("div"); code.className = "p-code"; code.hidden = true;
  info.append(name, state);
  const vol = document.createElement("input");
  vol.type = "range"; vol.min = "0"; vol.max = "300"; vol.step = "5"; vol.value = "100"; vol.className = "p-vol";
  vol.style.setProperty("--p", "33.3%");
  li.append(av, info, vol, code);
  const row = { id, li, av, info, name, state, code, vol, meter: 0, ad: "", sent: false, kod: "", acik: false, islem: null };
  if (!me) {
    vol.addEventListener("input", () => {
      const v = Number(vol.value);
      vol.style.setProperty("--p", (v / 300) * 100 + "%");
      vol.title = t("{0} ses düzeyi: %{1}", row.ad, v);
      if (!ghost) store.set("kisi-ses." + row.ad, v);
      invoke("kisi_ses", { id, deger: v / 100 }).catch(() => {});
    });
    if (ANDROID) li.addEventListener("click", (e) => { if (e.target !== vol && !e.target.closest("button")) satirAc(row); });
  }
  return row;
}

/** Kişinin altındaki ayrıntılar: güvenlik kodu ve odayı biz kurduysak yetkilerimiz */
function satirAc(r) {
  r.acik = !r.acik;
  kodCiz(r);
  if (r.islem) islemCiz(r);
}

/** Odayı biz kurduysak: "herkes için sustur" ve "odadan çıkar" */
function yonetimKur(r) {
  const dugme = (sinif, ...ic) => { const b = document.createElement("button"); b.type = "button"; b.className = sinif; b.append(...ic); return b; };
  const yazi = () => document.createElement("span");
  r.ac = dugme("icon-btn ghost p-ac");
  r.ac.innerHTML = `<svg><use href="#i-chevron"/></svg>`;
  r.ac.addEventListener("click", () => satirAc(r));
  r.sus = dugme("btn soft", yazi());
  r.sus.addEventListener("click", () => odaYonet("sustur", r.id, !r.susturuldu));
  r.at = dugme("btn danger", yazi());
  put(r.at.firstChild, "Odadan çıkar");
  r.at.addEventListener("click", () => cikarSor(r));
  r.islem = document.createElement("div");
  r.islem.className = "p-islem";
  r.islem.append(r.sus, r.at);
  r.li.insertBefore(r.ac, r.code);
  r.li.append(r.islem);
}
function islemCiz(r) {
  put(r.sus.firstChild, r.susturuldu ? "Sesini geri ver" : "Herkes için sustur");
  setHidden(r.islem, !r.acik);
  const ad = t("{0} için seçenekler", r.ad);
  if (r.ac.title !== ad) { r.ac.title = ad; r.ac.setAttribute("aria-label", ad); }
  if (r.ac.getAttribute("aria-expanded") !== String(r.acik)) r.ac.setAttribute("aria-expanded", String(r.acik));
}
async function odaYonet(islem, id, deger) {
  try { await invoke("oda_yonet", { islem, id, deger }); } catch (e) { toast(String(e), "warn"); }
  imza = null; // hemen yeniden çizilsin
  schedule(0);
}
function cikarSor(r) {
  const d = $("cikar");
  put($("cikar-baslik"), t("{0} odadan çıkarılsın mı?", r.ad));
  const kilitli = ui.odaKilit.getAttribute("aria-pressed") === "true";
  setHidden($("cikar-kilit-satir"), kilitli);
  $("cikar-kilit").checked = !kilitli;
  d.returnValue = "";
  d.showModal();
  d.addEventListener("close", () => {
    if (d.returnValue !== "evet" || !rows.has(r.id)) return;
    if ($("cikar-kilit").checked) odaYonet("kilit", null, true);
    odaYonet("cikar", r.id, true);
  }, { once: true });
}

/** Güvenlik kodu Ghost'ta hep görünür; normalde bilgisayarda fareyle üzerine gelince, telefonda kişiye dokununca.
 *  Odayı kuran kişide satır açılınca da görünür. */
function kodCiz(r) {
  putRaw(r.code, r.acik ? r.li.title : r.kod);
  setHidden(r.code, !r.kod || !(ghost || r.acik));
}

function setRowName(row, ad, etiket = ad) {
  if (row.ad === ad && row.name.textContent === etiket) return;
  row.ad = ad;
  putRaw(row.name, etiket);
  if (!row.av.querySelector("img")) putRaw(row.av, initials(ad));
  row.av.style.setProperty("--h", hue(ad));
}
/** Yuvarlağa kişinin görselini koyar; görsel yoksa (ya da açılamazsa) `bos()` eski içeriği geri koyar. */
function setAvatar(av, url, bos) {
  const img = av.querySelector("img");
  if (!url) { if (img) bos(); return; }
  if (img) { if (img.src !== url) img.src = url; return; }
  const yeni = document.createElement("img");
  yeni.alt = "";
  yeni.onerror = () => { bos(); kotuGorsel.add(yeni.src); };
  yeni.src = url;
  av.replaceChildren(yeni);
}
const kotuGorsel = new Set();

// Görüşmedekilerin görselleri: kimlik → { ozet, url }. Özet değişince arka uçtan yeniden alınır.
const gorseller = new Map();
function kisiGorseli(k) {
  let g = gorseller.get(k.id);
  if (!k.gorsel) {
    if (g) { if (g.url) URL.revokeObjectURL(g.url); gorseller.delete(k.id); }
    return null;
  }
  if (!g) gorseller.set(k.id, (g = { ozet: "", url: null }));
  if (g.ozet !== k.gorsel) {
    g.ozet = k.gorsel;
    const bu = k.gorsel;
    invoke("kisi_gorsel", { id: k.id }).then((b) => {
      if (gorseller.get(k.id) !== g || g.ozet !== bu) return;
      const eski = g.url;
      g.url = URL.createObjectURL(new Blob([b], { type: "image/webp" }));
      imza = null; // hemen yeniden çizilsin
      schedule(0);
      if (eski) setTimeout(() => URL.revokeObjectURL(eski), 3000);
    }).catch(() => { if (g.ozet === bu) g.ozet = ""; });
  }
  return g.url && !kotuGorsel.has(g.url) ? g.url : null;
}
function gorselleriBirak() {
  for (const g of gorseller.values()) if (g.url) URL.revokeObjectURL(g.url);
  gorseller.clear();
  kotuGorsel.clear();
}

const DURUM_METNI = { baglaniyor: "Bağlanıyor…", bagli: "Bağlı", aktarmali: "Bağlı", koptu: "Bağlantı koptu" };

const avatarSimge = ui.avatar.innerHTML;
const avatarBos = () => { ui.avatar.innerHTML = avatarSimge; };

function renderPeople(d) {
  // Önce ben, sonra diğerleri (geliş sırasıyla).
  let me = rows.get("ben");
  if (!me) { me = makeRow("ben", true); me.li.dataset.durum = "bagli"; rows.set("ben", me); ui.kisiler.append(me.li); }
  const benim = (room && room.benim) || t("Sen");
  setRowName(me, benim, t("{0} (sen)", benim));
  setAvatar(me.av, gorselim.url, () => putRaw(me.av, initials(me.ad)));
  const oda = d.kurulan, benimOda = !!oda?.benim, sustum = !!oda?.sustum;
  putRaw(me.state, tx(sustum ? "Susturuldun" : d.sessiz ? "Mikrofonun kapalı" : "Sen") + (benimOda ? " · " + tx("odayı kuran") : ""));
  me.meter = d.sessiz || sustum ? 0 : iner(level(d.mik_anlik), me.meter);
  me.av.classList.toggle("talking", me.meter > 0.45);

  const seen = new Set(["ben"]);
  for (const k of d.kisiler) {
    seen.add(k.id);
    let r = rows.get(k.id);
    if (!r) { r = makeRow(k.id, false); rows.set(k.id, r); ui.kisiler.append(r.li); }
    setRowName(r, k.ad);
    setAvatar(r.av, kisiGorseli(k), () => putRaw(r.av, initials(r.ad)));
    if (!r.sent) {
      // Bu kişi için daha önce ayarlanmış ses düzeyi
      r.sent = true;
      const v = ghost ? 100 : Number(store.get("kisi-ses." + k.ad, 100));
      r.vol.value = v;
      r.vol.style.setProperty("--p", (v / 300) * 100 + "%");
      r.vol.title = t("{0} ses düzeyi: %{1}", k.ad, v);
      if (v !== 100) invoke("kisi_ses", { id: k.id, deger: v / 100 }).catch(() => {});
    }
    if (r.li.dataset.durum !== k.durum) r.li.dataset.durum = k.durum;
    if (benimOda) {
      if (!r.islem) yonetimKur(r);
      r.susturuldu = k.susturuldu;
      islemCiz(r);
    }
    const ek = [k.kuran && "odayı kuran", k.susturuldu && "susturuldu"].filter(Boolean);
    if (k.durum !== "bagli" || !ek.length) ek.unshift(DURUM_METNI[k.durum] || k.durum); // satır kısa kalsın
    let st = ek.map(tx).join(" · ");
    if (k.durum === "bagli" || k.durum === "aktarmali") {
      st += " · " + t("{0} ms", k.rtt).replace(" ", "\u00a0");
      if (k.kayip >= 2) st += " · " + t("kayıp %{0}", k.kayip.toFixed(0)).replace(/ /g, "\u00a0");
      if (k.durum === "aktarmali") st += " · " + t("{0} üzerinden", k.uzerinden || t("başka üye"));
    }
    putRaw(r.state, st);
    // Bölünmez boşluk: rakamlar satır sonunda ikiye ayrılmasın
    r.kod = k.guvenlik ? t("Güvenlik kodu: {0}", k.guvenlik.replaceAll(" ", "\u00a0")) : "";
    const ipucu = r.kod && t("{0} — karşı tarafta da aynı olmalı", r.kod);
    if (r.li.title !== ipucu) r.li.title = ipucu;
    kodCiz(r);
    r.meter = iner(level(k.seviye), r.meter);
    r.av.classList.toggle("talking", (k.durum === "bagli" || k.durum === "aktarmali") && r.meter > 0.45);
  }
  for (const [id, r] of rows) {
    if (!seen.has(id)) { r.li.remove(); rows.delete(id); if (id !== "ben") kisiGorseli({ id }); }
  }
  put(ui.odaSayi, `${d.kisiler.length + 1}/${room.hat ? 2 : d.en_fazla}`);
  setHidden(ui.yalniz, d.kisiler.length > 0 || !!(room.ekip || room.hat) || kapida(d) || !!oda?.kilitli);
  setHidden($("yayin-kart"), kapida(d) && yui.acik.hidden);
  setHidden(ui.odaUyari, d.sunucu > 0);
  const durum = d.tor || oda?.yazi || "";
  put(ui.torDurum, durum);
  setHidden(ui.torDurum, !durum);
  ui.kisiler.classList.toggle("kurulan", !!oda);
  ui.kisiler.classList.toggle("yonetim", benimOda);
  setHidden($("oda-sustum"), !sustum);
  setHidden(ui.odaKilit, !benimOda);
  if (benimOda && ui.odaKilit.getAttribute("aria-pressed") !== String(oda.kilitli)) {
    ui.odaKilit.setAttribute("aria-pressed", String(oda.kilitli));
    ui.odaKilit.querySelector("use").setAttribute("href", oda.kilitli ? "#i-lock" : "#i-unlock");
  }
  if (benimOda) put(ui.odaKilit.lastElementChild, oda.kilitli ? "Kilidi aç" : "Odayı kilitle");
  put(ui.sure2, fmtTime(d.bekleme_ms));
}

/** Kurulan odanın kapısında bekliyoruz: oda henüz açılmadı, kilitli ya da dolu. (İçerideysek en az kuran kişi listededir.) */
const kapida = (d) => !!d.kurulan && !d.kurulan.benim && !d.kisiler.length;

function clearPeople() {
  for (const r of rows.values()) r.li.remove();
  rows.clear();
  gorselleriBirak();
  setAvatar(ui.avatar, null, avatarBos);
}

// ── Sohbet ───────────────────────────────────────────────────
// Süren görüşmenin sohbeti. Listeyi, yazı kutusunu, emoji ve sesli mesajları sohbet.js çizer; buradakiler görüşmeye özgü:
// dosya aktarımları ve teslim durumu. Ekip görüşmesinde yazılanlar ekibin ortak sohbetine gider, dosyalar görüşmedekilere.
const chat = { sira: 0, tab: false, unread: 0, files: new Map(), ticks: new Map(), busy: false, akis: null, yazar: null };

function chatKur() {
  chat.akis = new sohbet.Akis($("mesaj-liste"), {
    kaydir: ui.mesajlar,
    simdi: () => !sohbet.gorusmeYazismasi(),
    gun: (m) => !m.canli || !!sohbet.gorusmeYazismasi(),
    kaynak: (m) => (m.canli ? sohbet.GORUSME : sohbet.gorusmeYazismasi() || (m.kopya ? { tur: "gecmis", kim: m.kopya } : null)),
    tepki: (m) => {
      if (m.canli) return (e) => invoke("yazisma_tepki", { hedef: sohbet.GORUSME, kimden: m.kimden, zaman: m.zaman, benim: m.benim, ekip: false, e }).then(pollChat);
      const h = sohbet.gorusmeYazismasi();
      return h && sohbet.yazismaTepki(h, m);
    },
    dosya: (m, a) => (m.canli ? fileCard(m.dosya) : saklananDosya(m, a.urls)),
    iste: (m) => { if (["hata", "teklif"].includes(chat.files.get(m.dosya.id)?.durum)) invoke("dosya_indir", { id: m.dosya.id }).catch(() => {}); },
    kuruldu: (k) => {
      const m = k.m;
      if (!m.canli) return;
      if (m.dosya?.ozel) chat.files.set(m.dosya.id, { f: m.dosya, durum: null });
      if (!m.benim || m.metin === null) return;
      const tk = el("span", "tick", t("gönderiliyor"));
      tk.dataset.d = "gonderiliyor";
      chat.ticks.set(m.sira, tk);
      k.box.append(tk);
    },
  });
  chat.yazar = new sohbet.Yazar(ui.sohbetKart.querySelector(".composer"), {
    hedef: () => (room?.ekip && !ghost ? { tur: "ekip", kim: room.ekip } : sohbet.GORUSME),
    gonderildi: (s) => { if (s) gorusmeMesaji(s); else pollChat(); },
  });
}

function setCallTab(acik) {
  chat.tab = acik;
  chatGorunur();
  ui.gorusme.classList.toggle("chat-mode", acik);
  document.body.classList.toggle("sohbette", acik);
  if (!ANDROID) ui.gorusme.querySelector(acik ? ".controls" : ".footer-row").append(ui.bitir); // sohbette tek satır düğme
  ui.tGorusme.setAttribute("aria-selected", String(!acik));
  ui.tSohbet.setAttribute("aria-selected", String(acik));
  ui.sohbetKart.hidden = !acik;
  if (acik) {
    chat.unread = 0;
    ui.okunmamis.hidden = true;
    chat.akis.asagi();
    if (!ANDROID) ui.yazi.focus(); // telefonda klavye ekranın yarısını kaplar: yalnızca dokununca açılsın
  }
}

function resetChat() {
  chat.sira = 0; chat.unread = 0;
  gz.jeton++;
  sohbet.birak(chat.yazar, chat.akis);
  chat.files.clear(); chat.ticks.clear();
  ui.sohbetBos.hidden = false;
  ui.okunmamis.hidden = true;
  chat.yazar.yaz("");
  setCallTab(false);
}

function fmtSize(b) {
  const u = ["B", "KB", "MB", "GB"];
  let i = 0;
  while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; }
  return (i ? b.toLocaleString(i18n.locale(), { maximumFractionDigits: b < 10 ? 1 : 0 }) : b) + " " + u[i];
}
const fmtClock = (ms) => new Date(ms).toLocaleTimeString(i18n.locale(), { hour: "2-digit", minute: "2-digit" });

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}
function iconBtn(icon, title, onClick) {
  const b = el("button", "icon-btn");
  b.type = "button"; b.title = t(title);
  b.innerHTML = `<svg><use href="#${icon}"/></svg>`;
  b.addEventListener("click", onClick);
  return b;
}

/** Görüşmenin sohbetine yeni mesaj. `m.canli`: görüşmenin kendisinden; değilse ekip sohbetinden ya da doğrudan mesaj. */
function gorusmeMesaji(m) {
  chat.akis.ekle(m);
  yeniMesaj(m);
}
function yeniMesaj(m) {
  ui.sohbetBos.hidden = true;
  if (m.benim || (chat.tab && !document.hidden)) return;
  chat.unread++;
  ui.okunmamis.textContent = chat.unread > 99 ? "99+" : String(chat.unread);
  ui.okunmamis.hidden = false;
  if (!chat.tab && m.canli) toast(`${m.ad}: ${sohbet.ozet(m)}`, "", true, () => setCallTab(true)); // ötekileri `ekipYenile` duyurur
}

function fileCard(f) {
  const card = el("div", "file");
  const row = el("div", "file-row");
  row.innerHTML = `<svg><use href="#i-file"/></svg>`;
  const info = el("div", "fi");
  const name = el("div", "fname", f.ad);
  name.title = f.ad;
  name.setAttribute("translate", "no");
  const sub = el("div", "fsub", fmtSize(f.boyut));
  info.append(name, sub);
  const btns = el("div", "fbtns");
  row.append(info, btns);
  const bar = el("div", "bar");
  const fill = el("i");
  bar.append(fill);
  bar.hidden = true;
  // Görsel: yeri baştan ayrılır, inince çerçeveye sığdırılır (sohbet kaymaz)
  let cerceve = null;
  if (f.gorsel) {
    cerceve = el("div", "fimg");
    cerceve.innerHTML = `<svg><use href="#i-image"/></svg>`;
    card.append(cerceve);
  }
  card.append(row, bar);
  chat.files.set(f.id, { f, card, cerceve, sub, btns, bar, fill, durum: null, img: false });
  return card;
}

/** Gönderilmeden silinen bilgiler */
const SILINEN_AD = { konum: "konum", cihaz: "cihaz ve program", tarih: "tarih", kisi: "yazar", diger: "diğer bilgiler" };
const DOSYA_DURUM = {
  hazirlaniyor: "hazırlanıyor…", sunuluyor: "gönderildi", teklif: "", iniyor: "iniyor",
  dogrulaniyor: "doğrulanıyor…", tamam: "indi", hata: "",
};

function updateFile(a) {
  const x = chat.files.get(a.id);
  if (!x) return;
  const { f } = x;
  if (f.ozel) { // sesli mesaj ya da çıkartma: kartı yok, inince çizilir
    if (x.durum !== a.durum && a.durum === "tamam") chat.akis.ek(a.id);
    x.durum = a.durum;
    return;
  }
  let sub = fmtSize(f.boyut);
  if (a.durum === "iniyor") {
    sub = `${fmtSize(a.alinan)} / ${fmtSize(f.boyut)}` + (a.hiz > 0 ? ` · ${fmtSize(a.hiz)}/sn` : "");
    meter(x.fill, f.boyut ? a.alinan / f.boyut : 1);
  } else if (a.durum === "hata") {
    sub = a.hata || "Hata";
  } else if (DOSYA_DURUM[a.durum]) {
    sub += " · " + DOSYA_DURUM[a.durum];
  }
  put(x.sub, sub);
  if (a.silinen && !x.silinen) {
    x.silinen = el("div", "fsub ftemiz");
    x.silinen.innerHTML = `<svg><use href="#i-check"/></svg><span></span>`;
    const l = Object.entries(SILINEN_AD).filter(([k]) => a.silinen[k]).map(([, ad]) => t(ad));
    put(x.silinen.lastElementChild, l.length ? t("Silindi: {0}", l.join(", ")) : "Gizli bilgi yoktu");
    x.sub.after(x.silinen);
  }
  x.sub.classList.toggle("err", a.durum === "hata");
  setHidden(x.bar, a.durum !== "iniyor");
  if (x.durum === a.durum) return;
  x.durum = a.durum;
  x.btns.replaceChildren();
  const id = a.id;
  const ac = (klasor) => invoke("dosya_ac", { id, klasor }).catch((e) => toast(String(e), "warn"));
  if (a.durum === "teklif" || a.durum === "hata") {
    if (a.durum === "teklif" || f.ad) x.btns.append(iconBtn("i-download", a.durum === "hata" ? "Yeniden dene" : "İndir", () => {
      invoke("dosya_indir", { id }).catch((e) => toast(String(e), "warn"));
    }));
  } else if (a.durum === "iniyor") {
    x.btns.append(iconBtn("i-x", "İndirmeyi iptal et", () => invoke("dosya_iptal", { id }).catch(() => {})));
  } else if (a.durum === "tamam" || a.durum === "sunuluyor") {
    x.btns.append(iconBtn("i-open", "Aç", () => ac(false)));
    x.btns.append(iconBtn("i-folder", "Klasörde göster", () => ac(true)));
    if (f.gorsel && !x.img) loadImage(x, id);
  }
}

async function loadImage(x, id) {
  x.img = true;
  try {
    const buf = await invoke("dosya_bayt", { id });
    const url = URL.createObjectURL(new Blob([buf], { type: x.f.mime }));
    chat.akis.urls.push(url);
    const img = new Image();
    img.alt = "";
    img.title = t("Büyük aç");
    img.onload = () => x.cerceve.replaceChildren(img);
    img.src = url;
    img.addEventListener("click", () => invoke("dosya_ac", { id, klasor: false }).catch(() => {}));
  } catch {
    x.img = false;
  }
}

async function pollChat() {
  if (chat.busy) return;
  chat.busy = true;
  try {
    renderChat(await invoke("sohbet", { sira: chat.sira }));
  } catch {}
  chat.busy = false;
}

function renderChat(r) {
  const yeni = r.mesajlar.filter((m) => m.sira > chat.sira).map((m) => ({ ...m, canli: true }));
  if (!chat.sira && yeni.length > 1) { // süren görüşmeye dönüldü (telefon.js, don)
    chat.akis.zamanla(yeni);
    yeni.forEach(yeniMesaj);
  } else yeni.forEach(gorusmeMesaji);
  if (yeni.length) chat.sira = yeni.at(-1).sira;
  // Kartlar sonradan uzayabilir (silinen bilgiler, indirme çubuğu): en alttaysak orada kalırız
  const sonda = chat.akis.sonda(), boy = ui.mesajlar.scrollHeight;
  for (const a of r.aktarimlar) updateFile(a);
  if (sonda && ui.mesajlar.scrollHeight !== boy) chat.akis.asagi();
  for (const x of r.tepkiler) chat.akis.tepki(x);
  for (const [sira, d] of r.teslim) {
    const tk = chat.ticks.get(sira);
    if (!tk || tk.dataset.d === d) continue;
    tk.dataset.d = d;
    tk.textContent = t({ gonderiliyor: "gönderiliyor", iletildi: "✓ iletildi", kismen: "bazılarına iletilemedi", iletilemedi: "iletilemedi" }[d] || d);
  }
}

/** Anahtar Normal'de kapalı başlar ve hatırlanır; Ghost'ta her görüşmede açık başlar. */
function temizleKur() {
  $("temizle").checked = ghost || store.get("temizle", false) === true;
  temizleSoyle();
}
const temizleSoyle = () => invoke("temizle_ayarla", { acik: $("temizle").checked }).catch(() => {});

/** Dosya gönderen her yol buradan geçer: bilgileri silinemeyenler ancak kullanıcı isterse olduğu gibi gider. */
async function dosyaYolla(ad, veri, secenek) {
  const yolla = async (...a) => {
    const r = await invoke(...a);
    if (r.hata) toast(r.hata, "warn");
    return r;
  };
  try {
    const r = await yolla(ad, veri, secenek);
    if (r.adet || r.kalan.length) setCallTab(true);
    pollChat();
    if (!r.kalan.length) return;
    const adlar = r.kalan.map((k) => k.ad).join(", ");
    const evet = await onayla("Dosyanın bilgileri silinemiyor",
      t("İçindeki gizli bilgiler ayıklanamadı (türü tanınmıyor, parolalı, imzalı ya da bozuk olabilir): {0}. Olduğu gibi gönderirsen, varsa o bilgiler de gider.", adlar), "Yine de gönder");
    if (evet) await yolla("dosya_gonder", { yollar: r.kalan.map((k) => k.yol), olduguGibi: true });
  } catch (e) {
    toast(String(e), "warn");
  }
  pollChat();
}

async function pasteImage(file) {
  const buf = new Uint8Array(await file.arrayBuffer());
  const ext = (file.type.split("/")[1] || "png").replace("jpeg", "jpg");
  const ad = file.name && file.name !== "image." + ext ? file.name : `yapistirilan.${ext}`;
  await dosyaYolla("gorsel_yapistir", buf, { headers: { ad: encodeURIComponent(ad) } });
}

// ── Ses efekti ───────────────────────────────────────────────
const fx = {
  efekt: store.get("efekt", "orijinal"),
  perde: Number(store.get("perde", 0)),
  tini: Number(store.get("tini", 0)),
};

function fxButtons(list) {
  const frag = document.createDocumentFragment();
  for (const e of list) {
    const b = document.createElement("button");
    b.className = "fx";
    b.type = "button";
    b.dataset.id = e.id;
    b.setAttribute("role", "radio");
    const ic = document.createElement("span"); ic.className = "e"; ic.textContent = e.simge;
    const ad = document.createElement("span"); ad.textContent = e.ad;
    b.append(ic, ad);
    frag.append(b);
  }
  return frag;
}

async function loadEffects() {
  try { fxList = await invoke("efektler"); } catch { fxList = []; }
  ui.efektler.replaceChildren(fxButtons(fxList));
  await loadAi();
  if (!fxList.some((e) => e.id === fx.efekt) && !ai.list.some((e) => e.id === fx.efekt)) {
    toast("Seçili ses artık yok; kendi sesin kullanılacak.", "warn");
    fx.efekt = "orijinal";
  }
  renderFx();
}

// ── AI sesleri: kullanıcının eklediği Beatrice 2 ve RVC modelleri ───
// tanit: modelin nereden indirileceğini anlatan açık kutu (false | "tanit" | "tanit-rvc")
const ai = { list: [], resim: new Map(), tanit: false, durum: "", mesgul: false, silOnay: 0 };
const aiUi = { grid: $("ai-sesler"), rvcGrid: $("rvc-sesler"), ekle: $("ai-ekle"), tanit: $("ai-tanit"), sec: $("ai-sec"), bilgi: $("ai-bilgi"),
  ad: $("ai-ad"), durum: $("ai-durum"), aciklama: $("ai-aciklama"), sil: $("ai-sil") };
const TSUKUYOMI = /つくよみ|tsukuyomi/i;
const AI_DURUM = {
  yukleniyor: "Ses yükleniyor… Bu sırada karşı taraf seni duymaz.",
  hata: "Bu ses açılamadı. Karşı taraf seni duymuyor; başka bir ses seç.",
  yavas: "Cihazın bu sese yetişemiyor; sesin kesilebilir.",
};
const RVC_DURUM = {
  hata: LINUX ? "Bu ses açılamadı ve karşı taraf seni duymuyor. Ekran kartının Vulkan sürücüsü eksik olabilir; başka bir ses seç."
    : "Bu ses açılamadı ve karşı taraf seni duymuyor. Ekran kartın desteklenmiyor olabilir; başka bir ses seç.",
  yavas: "Ekran kartın bu sese yetişemiyor; sesin kesilebilir.",
};
const aiDurumYazi = (d, s) => (s?.rvc && RVC_DURUM[d]) || AI_DURUM[d];

async function loadAi() {
  let list = [];
  try { list = await invoke("ai_sesler"); } catch (e) { toast(String(e), "warn"); }
  ai.list = list.map((s) => (TSUKUYOMI.test(s.ad) ? { ...s, ad: "Tsukuyomi-chan" } : s))
    .sort((a, b) => a.rvc - b.rvc); // ekrandaki sıra
  for (const [id, url] of ai.resim) {
    if (!ai.list.some((s) => s.id === id)) { URL.revokeObjectURL(url); ai.resim.delete(id); }
  }
  await Promise.all(ai.list.filter((s) => s.resim && !ai.resim.has(s.id)).map(async (s) => {
    try { ai.resim.set(s.id, URL.createObjectURL(new Blob([await invoke("ai_resim", { id: s.id })]))); } catch {}
  }));
  const kurulu = ai.list.some((s) => s.ad === "Tsukuyomi-chan");
  const rvcSesi = new Set(["tanit-rvc", ...ai.list.filter((s) => s.rvc).map((s) => s.id)]);
  const frag = fxButtons([...(kurulu ? [] : [{ id: "tanit", ad: "Project Beatrice" }]), ...(ANDROID ? [] : [{ id: "tanit-rvc", ad: "AI LAB Türkiye" }]), ...ai.list]);
  for (const b of frag.children) {
    b.classList.add("ai");
    b.lastElementChild.setAttribute("translate", "no");
    b.title = b.lastElementChild.textContent;
    const img = document.createElement("img");
    img.src = ai.resim.get(b.dataset.id) || (rvcSesi.has(b.dataset.id) ? "img/rvc.svg" : "img/beatrice.svg");
    img.alt = "";
    b.firstElementChild.replaceWith(img);
    if (b.dataset.id.startsWith("tanit")) {
      const i = document.createElement("i");
      i.textContent = "↓"; i.title = "Model indir";
      b.append(i);
    }
  }
  if (kurulu && ai.tanit === "tanit") ai.tanit = false;
  aiUi.rvcGrid.replaceChildren(...[...frag.children].filter((b) => rvcSesi.has(b.dataset.id)));
  aiUi.grid.replaceChildren(frag);
  await rvcDurum();
}

function renderAi() {
  for (const b of [...aiUi.grid.children, ...aiUi.rvcGrid.children]) {
    b.setAttribute("aria-checked", String(b.dataset.id === fx.efekt));
    b.classList.toggle("acik", b.dataset.id === ai.tanit);
  }
  const cur = ai.list.find((s) => s.id === fx.efekt);
  aiUi.tanit.hidden = ai.tanit !== "tanit";
  aiUi.bilgi.hidden = !cur || ai.tanit;
  renderRvcKutu(cur);
  if (!cur) return;
  aiUi.ad.textContent = cur.ad;
  aiUi.aciklama.textContent = cur.aciklama;
  aiUi.aciklama.hidden = !cur.aciklama;
  renderRvc(cur);
  const d = cur.rvc && !rvc.kurulu ? "" : aiDurumYazi(ai.durum, cur);
  aiUi.durum.hidden = !d;
  aiUi.durum.textContent = d || "";
  aiUi.sil.textContent = ai.silOnay ? "Silmek için yeniden bas" : "Modeli sil";
}

// Arka uçtaki durum (yalnızca görüşmede ve denemede bilinir)
function aiDurumu(d) {
  d = d || "";
  if (d === ai.durum) return;
  ai.durum = d;
  renderAi();
  const s = ai.list.find((s) => s.id === fx.efekt);
  if (s?.rvc && !rvc.kurulu) { if (d === "hata") toast("Bu ses için önce RVC desteğini kur. Karşı taraf seni duymuyor.", "warn"); }
  else if (d === "hata" || d === "yavas") toast(aiDurumYazi(d, s), "warn");
}

// ── RVC: isteğe bağlı destek paketi ve sesin perdesi ───
const rvc = { kurulu: true, durum: "", inen: 0, toplam: 0, hata: null, sayac: 0, bekliyor: false, yazSayac: 0 };
const rvcUi = { ses: $("rvc"), kutu: $("rvc-kutu"), adim: $("rvc-adim"), sec: $("rvc-sec"), yazi: $("rvc-yazi"), cubuk: $("rvc-cubuk"), kur: $("rvc-kur"),
  perde: $("rvc-perde"), hz: $("rvc-hz"), ipucu: $("rvc-ipucu"), kaldir: $("rvc-kaldir") };
// Kulak perdeyi oransal duyar: sürgü, modelin sınırları arasında logaritmiktir.
const rvcHz = ([a, b], v) => Math.round(a * (b / a) ** (v / 100));
const rvcSurgu = ([a, b], hz) => Math.round((100 * Math.log(hz / a)) / Math.log(b / a));

// RVC kutusu: "AI LAB Türkiye"ye basınca ya da seçili ses RVC desteği beklerken açılır; kurulu değilse indirmeyi önerir.
function renderRvcKutu(cur) {
  const suruyor = rvc.durum === "iniyor" || rvc.durum === "kuruluyor";
  const acik = ai.tanit === "tanit-rvc";
  rvcUi.kutu.hidden = !acik && !suruyor && !(cur?.rvc && !rvc.kurulu && !ai.tanit);
  rvcUi.adim.hidden = !acik;
  rvcUi.kaldir.hidden = !rvc.kurulu;
  const oran = rvc.toplam ? Math.min(1, rvc.inen / rvc.toplam) : 0;
  rvcUi.yazi.textContent = rvc.durum === "iniyor" ? `İndiriliyor… ${i18n.pct(Math.floor(oran * 100))}`
    : rvc.durum === "kuruluyor" ? "Kuruluyor…"
    : rvc.durum === "hata" ? rvc.hata
    : "İsteğe bağlıdır ve uygulamayla gelmez: ek dosyalar bir kez indirilir, bütün RVC sesleri bunları kullanır.";
  rvcUi.yazi.hidden = rvc.kurulu;
  rvcUi.cubuk.hidden = !suruyor;
  meter(rvcUi.cubuk.firstElementChild, rvc.durum === "kuruluyor" ? 1 : oran);
  rvcUi.kur.hidden = rvc.kurulu || suruyor;
  if (rvc.toplam) rvcUi.kur.textContent = `RVC desteğini kur (${Math.round(rvc.toplam / 1e6)} MB)`;
}

function renderRvc(cur) {
  rvcUi.ses.hidden = !cur.rvc;
  if (!cur.rvc) return;
  if (document.activeElement !== rvcUi.perde) rvcUi.perde.value = rvcSurgu(cur.aralik, cur.perde);
  rvcUi.hz.textContent = `${Math.round(cur.perde)} Hz`;
  rvcUi.ipucu.textContent = cur.bilinen
    ? `Bu modelin iyi çalıştığı aralık: ${cur.aralik[0]}–${cur.aralik[1]} Hz. Ses doğal gelmiyorsa sürgüyü biraz oynat.`
    : "Bu modelin hangi perdeleri öğrendiği dosyasından anlaşılamadı. Ses boğuk ya da pürüzlü çıkıyorsa sürgüyü oynat.";
  sliderFill(rvcUi.perde);
}

async function rvcDurum() {
  clearTimeout(rvc.sayac);
  try { Object.assign(rvc, await invoke("rvc_durum")); } catch { return; }
  renderAi();
  if (rvc.durum === "iniyor" || rvc.durum === "kuruluyor") {
    rvc.bekliyor = true;
    rvc.sayac = setTimeout(rvcDurum, 400);
  } else if (rvc.bekliyor) {
    rvc.bekliyor = false;
    if (!rvc.kurulu) return;
    toast("RVC desteği kuruldu.");
    // Görüşme sürüyorsa açılamamış ses şimdi açılsın.
    if (inCall || testing) invoke("ses_efekti", fx).catch(() => {});
  }
}

async function rvcKur() {
  try { await invoke("rvc_kur"); } catch (e) { return toast(String(e), "warn"); }
  rvc.bekliyor = true;
  rvcDurum();
}

async function rvcKaldir() {
  if (inCall || testing) return toast("Önce başka bir ses seç ya da görüşmeyi bitir.", "warn");
  try {
    await invoke("rvc_kaldir");
    toast("RVC desteği kaldırıldı.");
  } catch (e) { toast(String(e), "warn"); }
  rvcDurum();
}

function rvcPerde() {
  const cur = ai.list.find((s) => s.id === fx.efekt);
  if (!cur?.rvc) return;
  cur.perde = rvcHz(cur.aralik, Number(rvcUi.perde.value));
  renderRvc(cur);
  clearTimeout(rvc.yazSayac);
  rvc.yazSayac = setTimeout(async () => {
    try { await invoke("ai_perde", { model: cur.model, perde: cur.perde }); } catch (e) { return toast(String(e), "warn"); }
    if ((inCall || testing) && fx.efekt === cur.id) invoke("ses_efekti", fx).catch(() => {});
  }, 200);
}

async function aiEkle() {
  if (ai.mesgul) return;
  ai.mesgul = aiUi.ekle.disabled = aiUi.sec.disabled = rvcUi.sec.disabled = true;
  try {
    const yeni = await invoke("ai_ekle");
    if (yeni.length) {
      await loadAi();
      fx.efekt = (yeni.find((s) => TSUKUYOMI.test(s.ad)) || yeni[0]).id;
      ai.tanit = false;
      applyFx();
      toast("Model eklendi ve seçildi.");
    }
  } catch (e) {
    toast(String(e), "warn");
  }
  ai.mesgul = aiUi.ekle.disabled = aiUi.sec.disabled = rvcUi.sec.disabled = false;
}

async function aiSil() {
  const cur = ai.list.find((s) => s.id === fx.efekt);
  if (!cur) return;
  // Konuşurken silinirse gerçek ses habersizce giderdi.
  if (inCall || testing) return toast("Önce başka bir ses seç ya da görüşmeyi bitir.", "warn");
  if (!ai.silOnay) {
    ai.silOnay = setTimeout(() => { ai.silOnay = 0; renderAi(); }, 4000);
    return renderAi();
  }
  clearTimeout(ai.silOnay);
  ai.silOnay = 0;
  try {
    await invoke("ai_sil", { model: cur.model });
    fx.efekt = "orijinal";
    toast("Model silindi; kendi sesin seçildi.");
  } catch (e) {
    toast(String(e), "warn");
  }
  await loadAi();
  applyFx();
}

function sliderFill(el) {
  const min = Number(el.min), max = Number(el.max);
  el.style.setProperty("--p", ((Number(el.value) - min) / (max - min)) * 100 + "%");
}

const signed = (v) => (v > 0 ? "+" : "") + v;

function renderFx() {
  for (const b of ui.efektler.children) b.setAttribute("aria-checked", String(b.dataset.id === fx.efekt));
  ui.efektSecili.textContent = fxAdi();
  ui.ozel.hidden = fx.efekt !== "ozel";
  ui.perde.value = fx.perde; ui.tini.value = fx.tini;
  ui.perdeVal.textContent = signed(fx.perde); ui.tiniVal.textContent = signed(fx.tini);
  sliderFill(ui.perde); sliderFill(ui.tini);
  renderAi();
}

/** Seçili efektin simgesi ve adı (model sesleri çevrilmez) */
function fxAdi() {
  const e = fxList.find((e) => e.id === fx.efekt);
  const s = ai.list.find((s) => s.id === fx.efekt);
  return e ? `${e.simge} ${tx(e.ad)}` : s ? s.ad : "";
}

function applyFx() {
  store.set("efekt", fx.efekt); store.set("perde", fx.perde); store.set("tini", fx.tini);
  renderFx();
  if (inCall || testing) invoke("ses_efekti", fx).catch(() => {});
}

function nextFx(dir) {
  const ids = [...fxList, ...ai.list].map((e) => e.id).filter((id) => id !== "ozel");
  const i = ids.indexOf(fx.efekt);
  fx.efekt = ids[(i + dir + ids.length) % ids.length];
  ai.tanit = false;
  applyFx();
  toast(t("Ses efekti: {0}", fxAdi()));
}

// Efekt ve ses ayarları kartları tek birer öğedir: kurulumda formun altında, görüşmede kontrollerin altında durur.
// Görüşmede yankı engelleme değişmez (görüşme başında kurulur); Ghost'ta ses kalitesi de (paketler hep aynı boyutta).
const ayarYeri = document.createComment("ses ayarları");
function placeFx(call) {
  if (call) {
    if (!ayarYeri.parentNode) ui.ayarlar.before(ayarYeri);
    ui.gorusme.querySelector(".controls").after(ui.sesKart, ui.ayarlar);
    ui.ayarlar.open = false;
  } else {
    ayarYeri.replaceWith(ui.sesKart, ui.ayarlar);
  }
  ui.deneSatir.hidden = call;
  ui.yanki.disabled = call;
  ui.yanki.closest("label").title = call ? t("Yankı engelleme görüşmeden önce ayarlanır.") : "";
  ui.bitrate.disabled = call && ghost;
}

/** Görüşme sürerken seçilen cihazı ve ses ayarlarını hemen uygular. */
function sesCanli() {
  if (inCall) invoke("ses_canli", { ayarlar: settings() }).catch((e) => toast(String(e), "warn"));
}

async function setTesting(on) {
  ui.dene.disabled = true;
  try {
    testing = await invoke("dene", { baslat: on, ayarlar: on ? settings() : null });
  } catch (e) {
    testing = false;
    toast(String(e), "warn");
  }
  ui.dene.disabled = false;
  ui.dene.setAttribute("aria-pressed", String(testing));
  ui.dene.lastElementChild.textContent = testing ? "Denemeyi bitir" : "Sesimi dene";
  if (testing) toast("Konuş: kendi sesini efektle birlikte duyacaksın (kulaklık tak).");
  if (!testing) { meterDene = 0; meter(ui.mDene, 0); aiDurumu(""); }
  muzikGuncelle(); // kendi sesini denerken müzik susar
  schedule(0);
}

// ── Görüşme ──────────────────────────────────────────────────
/** Görüşmeye girerken kurulum ekranının kaydırıldığı yer (telefonda klavye de kaydırır) */
let kurulumYeri = 0;

function enterCall(b) {
  kurulumYeri = window.scrollY; // kartlar taşınmadan önce: sayfa kısalınca değişir
  inCall = true;
  if (ANDROID) telefon.perdeKaldir();
  muzikGuncelle();
  setHidden($("ust-muzik"), true);
  gunKartGizle();
  $("profil").disabled = true;
  testing = false; // arka uç denemeyi görüşme başlarken kapatır
  ui.dene.setAttribute("aria-pressed", "false");
  ui.dene.lastElementChild.textContent = "Sesimi dene";
  placeFx(true);
  ui.sesKart.open = false; // "Bitir" ekranın altına itilmesin; seçili efekt başlıkta görünür
  wasConnected = false;
  imza = null;
  meterMik = meterHop = 0;
  ui.kurulum.hidden = true;
  ui.gorusme.hidden = false;
  window.scrollTo(0, 0);
  const inRoom = !!b.oda;
  resetChat();
  temizleKur();
  gecmisGoster();
  resetShare();
  const tur = !inRoom ? "Görüşme" : room.ekip ? "Ekip" : room.hat ? "Doğrudan arama" : room.kurulan ? "Oda" : "Buluşma Noktası";
  $("oda-tur").textContent = tur;
  ui.tGorusmeAd.textContent = ANDROID && inRoom && (room.hat || tur === "Buluşma Noktası") ? "Görüşme" : tur; // telefonda sekme dar
  if (!inRoom) room = null;
  ui.odaKart.hidden = !inRoom;
  ui.kisiKart.hidden = inRoom;
  ui.mHopAd.textContent = inRoom ? "Odadakiler" : "Arkadaşın";
  clearPeople();
  if (inRoom) {
    ui.odaAd.textContent = b.oda;
    ui.odaSayi.textContent = `1/${b.en_fazla}`;
    ui.sure2.textContent = "00:00";
    ui.yalniz.hidden = !!(room.ekip || room.hat) || (!!room.kurulan && !room.kurdum);
    ui.yalniz.firstElementChild.hidden = !!room.kurulan; // onu odanın durum yazısı söyler
    for (const e of [ui.odaUyari, ui.torDurum, ui.odaKilit, $("oda-sustum")]) e.hidden = true;
  }
  ui.pDurum.textContent = b.hedef ? "Bağlanıyor…" : "Gelen bağlantı bekleniyor…";
  ui.pAdres.textContent = b.hedef || "—";
  ui.sure.textContent = "00:00";
  ui.kod2.textContent = myCode || "—";
  ui.kopyala2.disabled = !myCode;
  ui.bekleme.hidden = inRoom;
  ui.ipuclari.hidden = true;
  ui.beklemeMetin.innerHTML = beklemeVarsayilan;
  delete ui.beklemeMetin.dataset.koptu;
  ui.avatar.className = "avatar";
  syncMute(false);
  ui.rozet.className = "badge" + (b.sifreli ? "" : " plain");
  ui.rozet.querySelector("use").setAttribute("href", b.sifreli ? "#i-lock" : "#i-unlock");
  ui.rozet.lastElementChild.textContent = b.sifreli ? "Uçtan uca şifreli" : "Şifresiz";
  for (const el of [ui.sRtt, ui.sKayip, ui.sKurt, ui.sMik]) { el.textContent = "–"; el.className = ""; }
  ui.mikUyari.hidden = true;
  setChip("busy", inRoom ? "Odada" : "Bağlanıyor");
  if (!b.sifreli) toast("Parola girmediğin için görüşme şifresiz.", "warn");
  else if (inRoom && room.hat === "giden") toast(t("{0} aranıyor…", b.oda));
  else if (inRoom && room.hat) toast(t("{0} ile görüşmedesin.", b.oda));
  else if (inRoom && (!room.kurulan || room.kurdum)) {
    toast(t(room.ekip ? "“{0}” ekibinin görüşmesindesin." : room.kurulan ? "“{0}” odasını kurdun." : "“{0}” buluşma noktasındasın.", b.oda));
  }
  if (inRoom) sfx("baglandi");
  ekipCiz();
  hat.cizilen = "";
  hatCiz(hat.d);
  sohbet.durumDegisti();
  chatGorunur();
  schedule(0);
  if (ANDROID) telefon.anlikDurum();
}

/** `gecis` === true: hemen ardından başka bir görüşmeye giriliyor. `bitmis` === true: arka uç zaten bitirdi, sesini de çaldı. */
async function leaveCall(gecis, bitmis) {
  inCall = false;
  $("profil").disabled = false;
  clearTimeout(pollTimer);
  pollNo++; // yoldaki sorgunun yanıtı bir sonraki görüşmeyi bitirmesin
  ui.bitir.disabled = true;
  try { await invoke("bitir"); } catch {}
  if (gecis !== true && bitmis !== true) sfx("bitti");
  chatGorunur();
  ui.bitir.disabled = false;
  room = null;
  clearPeople();
  resetChat();
  resetShare();
  goruntuCiz(null);
  ui.gorusme.hidden = true;
  ui.kurulum.hidden = false;
  placeFx(false);
  window.scrollTo(0, kurulumYeri);
  meter(ui.mMik, 0);
  meter(ui.mHop, 0);
  if (gecis === true) return;
  prepare(); // yeni soket → kod değişebilir
  muzikGuncelle();
  setHidden($("ust-muzik"), false);
  gunKartGoster();
  ekipYenile();
}

function schedule(ms) {
  clearTimeout(pollTimer);
  if ((!inCall && !testing) || gorunmuyor()) return; // görünmüyorsa hiç sorgulama
  pollTimer = setTimeout(poll, ms);
}

// DOM'a yalnızca değer değiştiğinde yaz: aynı değeri yeniden yazmak bile tarayıcıya stil/yerleşim/boyama
// işi ve erişilebilirlik olayları ürettirir. Konuşulurken yoklama saniyede 5 kez çalıştığı için bu fark eder.
function put(el, text) {
  i18n.yaz(el, text);
}
/** Kullanıcı içeriği (ad vb.): çevrilmeden yazılır. */
function putRaw(el, text) {
  if (el.textContent !== text) el.textContent = text;
}
function setHidden(el, h) {
  if (el.hidden !== h) el.hidden = h;
}
const meterLast = new WeakMap();
function meter(el, v) {
  const q = Math.round(v * 200) / 200; // 0.5%'ten küçük oynamalar görünmez
  if (meterLast.get(el) === q) return;
  meterLast.set(el, q);
  el.style.transform = `scaleX(${q})`;
}
function syncMute(m, force = false) {
  const s = String(m);
  if (!force && ui.mute.getAttribute("aria-pressed") === s) return;
  ui.mute.setAttribute("aria-pressed", s);
  ui.mute.title = m ? "Mikrofonu aç (M)" : "Mikrofonu sustur (M)";
}

function cls(el, v, good, mid) {
  const c = v <= good ? "good" : v <= mid ? "mid" : "bad";
  if (el.className !== c) el.className = c;
}

let pollNo = 0;
let imza = null; // son yanıtın imzası: arka uç yalnızca bir şey değişince (ya da saniyede bir) yanıtlar
let oynuyor = false; // göstergeler hâlâ iniyor: beklemeden sor

/** Gösterge hızlı yükselir, yavaş iner. */
function iner(yeni, eski) {
  const v = eski * 0.72;
  if (v <= yeni + 0.02) return yeni;
  oynuyor = true;
  return v;
}
/** Bağlıyken göstergeler için 5 Hz, pencere arkadayken ya da beklerken daha seyrek. */
const aralik = (bagli) => (!bagli ? 500 : document.hasFocus() ? 200 : 400);

/** Kurulan odadaki görüşme kendiliğinden bitti: nedeni */
const ODA_BITTI = {
  cikarildin: "Odayı kuran kişi seni odadan çıkardı.",
  ikioda: "Bu odayı başka biri de kurmuş, onunki açık kaldı. Girmek için \"Odaya katıl\"a bas.",
  odavar: "Bu ad ve parolayla kurulmuş bir oda zaten var. Girmek için \"Odaya katıl\"a bas.",
};
function odaBitti({ neden, eski }) {
  if (!eski) toast(ODA_BITTI[neden], "warn");
}

async function poll() {
  const no = ++pollNo;
  let d;
  try { d = await invoke("durum", { bekle: !oynuyor, imza, sira: inCall ? chat.sira : null }); } catch { return schedule(1000); }
  if (!inCall) {
    if (!testing) return;
    if (!d.deneme) return setTesting(false);
    aiDurumu(d.ai);
    meterDene = Math.max(level(d.mik_anlik), meterDene * 0.72);
    meter(ui.mDene, meterDene);
    return schedule(120);
  }

  try { if (d.sohbet) renderChat(d.sohbet); } catch {}
  for (const o of d.olaylar) {
    if (o.tur === "uyari") toast(o.mesaj, "warn");
    else if (o.tur === "bilgi") toast(o.mesaj);
    else if (room && o.tur === "katildi") toast(t("{0} bağlandı.", o.mesaj));
    else if (room && !room.hat && o.tur === "ayrildi") toast(t("{0} odadan ayrıldı.", o.mesaj));
  }
  if (no !== pollNo) return; // bu arada yeni bir sorgu başladı (ör. pencere yeniden göründü)
  if (!d.aktif) { // karşı taraf kapattı, açmadı ya da bildirimden bitirildi
    if (d.bitis) (ODA_BITTI[d.bitis.neden] ? odaBitti : hatBitti)(d.bitis);
    return leaveCall(false, !!d.bitis);
  }
  imza = d.imza;
  oynuyor = false;
  aiDurumu(d.ai);
  renderShare(d);
  goruntuCiz(d);

  if (room) {
    renderPeople(d);
    hatKisiler(d.kisiler);
    const n = d.kisiler.filter((k) => k.durum === "bagli" || k.durum === "aktarmali").length;
    if (n > 0) setChip("live", (ANDROID || innerWidth < 400 ? "" : "Odada · ") + `${n + 1} kişi`); // telefonda ve dar pencerede yer yok
    else if (d.kisiler.length) setChip("busy", "Bağlanıyor");
    else if (kapida(d)) setChip("busy", "Bekleniyor");
    else if (room.hat === "giden") setChip("busy", "Aranıyor…");
    else if (room.hat) setChip("busy", "Bağlanıyor");
    else setChip("ok", ANDROID ? "Yalnızsın" : "Odada yalnızsın");
    meterMik = d.sessiz ? 0 : iner(level(d.mik_anlik), meterMik);
    meterHop = iner(level(d.hop_anlik), meterHop);
    meter(ui.mMik, meterMik);
    meter(ui.mHop, meterHop);
    if (d.bagli) {
      put(ui.sRtt, d.rtt + " ms"); cls(ui.sRtt, d.rtt, 120, 250);
      put(ui.sKayip, i18n.pct(d.kayip.toFixed(1))); cls(ui.sKayip, d.kayip, 2, 8);
      put(ui.sKurt, String(d.kurtarilan));
    }
    if (d.mik_db !== null) {
      put(ui.sMik, Math.round(d.mik_db) + " dB");
      cls(ui.sMik, -d.mik_db, 40, 48);
      setHidden(ui.mikUyari, d.mik_db >= -48);
    }
    syncMute(d.sessiz);
    return schedule(aralik(d.bagli));
  }

  // Bağlantı durumu
  if (d.bagli) {
    if (!wasConnected) { wasConnected = true; toast("Bağlantı kuruldu."); }
    setChip("live", "Bağlı");
    put(ui.pDurum, "Bağlı");
    ui.avatar.classList.add("live");
    setHidden(ui.bekleme, true);
    put(ui.sure, fmtTime(d.sure_ms));
  } else {
    ui.avatar.classList.remove("live", "talking");
    setHidden(ui.bekleme, false);
    if (d.hic_baglanmadi) {
      setChip("busy", "Bağlanıyor");
      put(ui.pDurum, d.hedef ? "Bağlanıyor…" : "Gelen bağlantı bekleniyor…");
      setHidden(ui.ipuclari, d.bekleme_ms < 25000);
    } else {
      setChip("warn", "Bağlantı koptu");
      put(ui.pDurum, "Bağlantı koptu, bekleniyor…");
      if (!ui.beklemeMetin.dataset.koptu) {
        ui.beklemeMetin.dataset.koptu = "1";
        ui.beklemeMetin.innerHTML = "Arkadaşından ses gelmiyor. Programı kapatıp açtıysa <b>yeni kodunu</b> iste.";
      }
    }
  }
  if (d.hedef) put(ui.pAdres, d.hedef);
  setAvatar(ui.avatar, d.kisiler.length ? kisiGorseli(d.kisiler[0]) : null, avatarBos);

  // Seviye göstergeleri (hızlı yükselir, yavaş düşer)
  meterMik = d.sessiz ? 0 : iner(level(d.mik_anlik), meterMik);
  meterHop = iner(level(d.hop_anlik), meterHop);
  meter(ui.mMik, meterMik);
  meter(ui.mHop, meterHop);
  ui.avatar.classList.toggle("talking", d.bagli && meterHop > 0.35);

  // İstatistikler
  if (d.bagli) {
    put(ui.sRtt, d.rtt + " ms"); cls(ui.sRtt, d.rtt, 120, 250);
    put(ui.sKayip, i18n.pct(d.kayip.toFixed(1))); cls(ui.sKayip, d.kayip, 2, 8);
    put(ui.sKurt, String(d.kurtarilan));
  }
  if (d.mik_db !== null) {
    put(ui.sMik, Math.round(d.mik_db) + " dB");
    cls(ui.sMik, -d.mik_db, 40, 48);
    setHidden(ui.mikUyari, d.mik_db >= -48);
  }
  syncMute(d.sessiz);

  schedule(aralik(d.bagli));
}

// ── Ekran paylaşımı ──────────────────────────────────────────
const yui = {
  liste: $("yayinlar"), paylas: $("paylas"), form: $("paylas-form"), ekran: $("y-ekran"), kalite: $("y-kalite"), fps: $("y-fps"), bicim: $("y-bicim"),
  ses: $("y-ses"), not: $("y-not"), baslat: $("y-baslat"), vazgec: $("y-vazgec"), acik: $("yayin-acik"),
  izleyici: $("y-izleyici"), bilgi: $("y-bilgi"), mSes: $("m-yayin-ses"), durdur: $("y-durdur"),
  yenile: $("y-yenile"), gor: $("y-gor"), sesAd: $("y-ses-ad"), sesNot: $("y-ses-not"), ne: $("y-ne"),
};
const share = { list: null, rows: new Map(), known: new Set(), err: null, meter: 0, busy: false, cozemeyenUyari: 0 };

function resetShare() {
  yanip(recNokta, false);
  for (const r of share.rows.values()) r.li.remove();
  share.rows.clear();
  share.known.clear();
  share.err = null;
  yui.liste.hidden = true;
  yui.form.hidden = true;
  yui.acik.hidden = true;
  yui.paylas.hidden = false;
  yui.paylas.disabled = false;
  $("yayin-kart").hidden = false;
}

const shortEnc = (n) => n.replace(/(\s*Hardware(\s+Accelerated)?)?\s*(H\.?26[45]|HEVC|AV1)?\s*Encoder(\s+MFT)?$/i, "").replace(/\s*Video$/i, "");
// Telefondaki kodlayıcı adları (c2.qti.avc.encoder…) kullanıcıya bir şey söylemez
const kodlayiciAdi = (n) => (ANDROID ? "" : " · " + shortEnc(n));
const mbps = (kbps) => (kbps / 1000).toLocaleString(i18n.locale(), { minimumFractionDigits: kbps < 10000 ? 1 : 0, maximumFractionDigits: kbps < 10000 ? 1 : 0 });

async function openShareForm() {
  yui.paylas.disabled = true;
  try {
    share.list = await invoke("ekranlar");
  } catch (e) {
    yui.paylas.disabled = false;
    return toast(String(e), "warn");
  }
  yui.paylas.disabled = false;
  if (!share.list.ekranlar.length && !share.list.pencereler.length) return toast("Paylaşılacak ekran bulunamadı.", "warn");
  if (!share.list.kodlayicilar.length) toast(ANDROID ? "Bu telefonda H.264 kodlayıcı bulunamadı." : LINUX ? "H.264 kodlayıcı bulunamadı (paket adı: gstreamer1.0-plugins-bad)" : "Donanım H.264 kodlayıcı bulunamadı; ekran kartı sürücünü güncellemeyi dene.", "warn");
  fillSources("e" + store.get("yayin-ekran", 0));
  yui.ses.checked = store.get("yayin-sesi", true);
  fillBicim(store.get("yayin-bicim", "h264"));
  fillQualities();
  yui.paylas.hidden = true;
  yui.form.hidden = false;
}

/** Paylaşılabilecek ekranlar ("e0") ve pencereler ("p<no>") */
function fillSources(want) {
  const group = (label, opts) => {
    const g = el("optgroup");
    g.label = t(label);
    g.append(...opts);
    return g;
  };
  const kisa = (s, n) => (s.length > n ? s.slice(0, n - 1) + "…" : s);
  const screens = share.list.ekranlar.map((e) => new Option(e.ad, "e" + e.no));
  const wins = share.list.pencereler.map((p) => {
    const o = new Option(kisa(p.ad, 60) + (p.program ? ` (${p.program})` : "") + (p.simge ? " — " + t("simge durumunda") : ""), "p" + p.no);
    o.setAttribute("translate", "no"); // pencere başlığı başkasının yazısıdır
    o.disabled = p.simge;
    return o;
  });
  yui.ekran.replaceChildren(group("Ekranlar", screens));
  if (wins.length) yui.ekran.append(group("Pencereler", wins));
  const ok = [...screens, ...wins].filter((o) => !o.disabled);
  const sel = ok.find((o) => o.value === want) || ok[0];
  if (sel) yui.ekran.value = sel.value;
}

async function refreshSources() {
  yui.yenile.disabled = true;
  try {
    share.list = await invoke("ekranlar");
    fillSources(yui.ekran.value);
    fillBicim(yui.bicim.value);
    fillQualities();
  } catch (e) {
    toast(String(e), "warn");
  } finally {
    yui.yenile.disabled = false;
  }
}

const windowChosen = () => yui.ekran.value[0] === "p";

function screenOf() {
  const no = yui.ekran.value.slice(1);
  const list = windowChosen() ? share.list.pencereler : share.list.ekranlar;
  return list.find((e) => String(e.no) === no) || share.list.ekranlar[0] || share.list.pencereler[0];
}

const RES_NAME = { 720: "720p (HD)", 1080: "1080p (Full HD)", 1440: "2K (1440p)", 2160: "4K (2160p)" };

/** Sıkıştırma biçimi: ilk açılışta H.264, sonra kullanıcının son seçimi. Ekran kartının kodlayamadığı biçim seçilemez. */
function fillBicim(want) {
  const opts = share.list.bicimler.map((b) => {
    const o = new Option(b.ad, b.id);
    if (!b.var) { o.disabled = true; o.textContent += " — " + t(ANDROID ? "bu telefon kodlayamıyor" : "ekran kartın kodlayamıyor"); }
    return o;
  });
  yui.bicim.replaceChildren(...opts);
  const ok = opts.filter((o) => !o.disabled);
  yui.bicim.value = (ok.find((o) => o.value === want) || ok.find((o) => o.value === "h264") || ok[0] || opts[0]).value;
}

const chosenBicim = () => share.list.bicimler.find((b) => b.id === yui.bicim.value) || share.list.bicimler[0];

/** Seçili çözünürlük + kare hızı → kalite kaydı */
function chosenQuality() {
  return share.list.kaliteler.find((q) => String(q.yukseklik) === yui.kalite.value && String(q.fps) === yui.fps.value);
}

function fillQualities() {
  const e = screenOf();
  put(yui.sesAd, ANDROID ? "Telefonda çalan sesi de paylaş" : windowChosen() ? "Bu programın sesini de paylaş" : "Bilgisayar sesini de paylaş");
  put(yui.sesNot, ANDROID
    ? "Oyun, video, müzik… Görüşmedeki konuşmalar yayına girmez. Bazı müzik ve film uygulamaları sesini paylaştırmaz."
    : windowChosen()
    ? "Yalnızca seçtiğin programın sesi gider; diğer programlar ve bildirimler duyulmaz."
    : "Oyun, video, müzik… Görüşmedeki konuşmalar yayına girmez.");
  const [savedH, savedF] = String(store.get("yayin-kalite", ANDROID ? "1080p30" : "1080p60")).split("p");
  const heights = [...new Set(share.list.kaliteler.map((q) => q.yukseklik))];
  const ropts = heights.map((h) => {
    const o = new Option(RES_NAME[h] || `${h}p`, String(h));
    if (h > e.yukseklik) { o.disabled = true; o.textContent += ` — ekranın ${e.yukseklik}p`; }
    return o;
  });
  yui.kalite.replaceChildren(...ropts);
  const rok = ropts.filter((o) => !o.disabled);
  yui.kalite.value = (rok.find((o) => o.value === savedH) || rok.find((o) => o.value === "1080") || rok[rok.length - 1] || ropts[0]).value;
  fillFps(savedF);
}

function fillFps(want) {
  const e = screenOf();
  const prev = want || yui.fps.value || "60";
  const rates = share.list.kaliteler.filter((q) => String(q.yukseklik) === yui.kalite.value).map((q) => q.fps);
  const fopts = rates.map((f) => {
    const o = new Option(`${f} FPS`, String(f));
    if (f > e.hz) { o.disabled = true; o.textContent += ` — ekranın ${e.hz} Hz`; }
    return o;
  });
  yui.fps.replaceChildren(...fopts);
  const fok = fopts.filter((o) => !o.disabled);
  yui.fps.value = (fok.find((o) => o.value === prev) || fok.find((o) => o.value === "60") || fok[fok.length - 1] || fopts[0]).value;
  qualityNote();
}

function qualityNote() {
  const q = chosenQuality();
  const e = screenOf();
  if (!q) return;
  const b = chosenBicim();
  const kbps = Math.round(q.kbps * (b ? b.oran : 1));
  const parts = [t("İzleyen her kişiye en fazla ~{0} Mbps gider (3 izleyici ≈ {1} Mbps yükleme). İnternetin yetmezse kalite kendiliğinden düşer; sesin bozulmasın diye hat asla doldurulmaz.", mbps(kbps), mbps(kbps * 3))];
  if (b && b.id === "hevc") parts.push(t("HEVC'yi izleyicilerin ekran kartı çözebilmeli (Windows'ta \"HEVC Video Uzantıları\" gerekir); çözemeyenler yayını göremez."));
  if (b && b.id === "av1") parts.push(t("AV1 yayınını yalnızca bu sürümü ya da daha yenisini kullanan izleyiciler görebilir. Ekran kartı AV1 çözemeyen izleyicide görüntüyü işlemci çözer; yüksek çözünürlükte bilgisayarı yorabilir."));
  if (q.fps >= 120) parts.push(t("120 FPS'nin farkını yalnızca 120 Hz ve üstü ekranı olan izleyiciler görür."));
  if (q.fps >= 120 && q.yukseklik >= 2160) parts.push(t("4K 120 FPS'yi her ekran kartı çözemez; izleyicide takılırsa 60 FPS seç."));
  if (ANDROID) parts.push(t("Android izin sorar; bazı telefonlarda ekranın tamamı yerine tek bir uygulama da seçilebilir. O uygulama ekranda değilken görüntü gitmez. Paylaşırken gelen bildirimler de görünebilir. Mobil verideysen kotandan gider."));
  else if (share.list.sorar) parts.push(t("Neyin paylaşılacağını masaüstün kendi penceresinde sorar; orada tek bir pencere seçersen yalnızca o görünür."));
  else if (windowChosen()) parts.push(t("Yalnızca bu pencere görünür; masaüstün ve diğer pencerelerin görünmez. Pencereyi simge durumuna küçültürsen görüntü donar."));
  else if (e.yukseklik < 2160) parts.push(t("Bu ekran {0}×{1}; 4K için 4K bir ekran gerekir.", e.genislik, e.yukseklik));
  yui.not.textContent = parts.join(" ");
}

async function startShare() {
  if (share.busy) return;
  share.busy = true;
  yui.baslat.disabled = true;
  yui.baslat.classList.add("loading");
  // Pencere seçimi saklanmaz (bir dahaki sefere başka penceredir)
  if (!windowChosen()) store.set("yayin-ekran", Number(yui.ekran.value.slice(1)));
  const q = chosenQuality();
  store.set("yayin-kalite", q ? q.id : "1080p60");
  store.set("yayin-bicim", yui.bicim.value);
  store.set("yayin-sesi", yui.ses.checked);
  try {
    if (!q) throw "Çözünürlük ve kare hızı seç.";
    const win = windowChosen();
    const no = yui.ekran.value.slice(1);
    const b = await invoke("yayin_baslat", { ekran: win ? 0 : Number(no), pencere: win ? no : null, kalite: q.id, bicim: yui.bicim.value, ses: yui.ses.checked });
    share.err = null;
    yui.form.hidden = true;
    yui.acik.hidden = false;
    put(yui.bilgi, `${b.genislik}×${b.yukseklik} · ${b.fps} FPS${kodlayiciAdi(b.kodlayici)}`);
    if (b.fps < q.fps) toast(ANDROID ? t("Telefonun {0} FPS kodlayamıyor; {1} FPS ile paylaşılıyor.", q.fps, b.fps) : t("Ekran kartın {0} FPS kodlamayı desteklemiyor; {1} FPS ile paylaşılıyor.", q.fps, b.fps), "warn");
    else if (b.ses_hatasi) toast((ANDROID ? "Telefonun sesi paylaşılamıyor: " : "Bilgisayar sesi paylaşılamıyor: ") + b.ses_hatasi, "warn");
    else if (win) toast("Pencere paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.");
    else toast("Ekranın paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.");
  } catch (e) {
    toast(String(e), "warn");
  } finally {
    share.busy = false;
    yui.baslat.disabled = false;
    yui.baslat.classList.remove("loading");
  }
}

async function stopShare() {
  yui.durdur.disabled = true;
  try { await invoke("yayin_durdur"); } catch {}
  yui.durdur.disabled = false;
  yui.acik.hidden = true;
  yui.paylas.hidden = false;
}

function streamRow(id) {
  const li = el("li", "stream");
  const info = el("div", "s-info");
  const name = el("div", "s-name");
  const sub = el("div", "s-sub");
  info.append(name, sub);
  const btn = el("button", "btn primary");
  btn.type = "button";
  btn.innerHTML = '<svg><use href="#i-play"/></svg><span>İzle</span>';
  btn.addEventListener("click", () => invoke("yayin_ac", { id }).catch((e) => toast(String(e), "warn")));
  li.append(info, btn);
  return { li, name, sub, btn };
}

const recNokta = document.querySelector(".rec");
function renderShare(d) {
  const y = d.yayinim;
  yanip(recNokta, Boolean(y));
  if (y) {
    setHidden(yui.acik, false);
    setHidden(yui.paylas, true);
    setHidden(yui.form, true);
    put(yui.ne, y.pencere ? "Bir pencereni paylaşıyorsun" : "Ekranını paylaşıyorsun");
    put(yui.gor.lastElementChild, y.izliyorum ? "Yayın pencereni öne getir" : "Yayınını gör");
    put(yui.izleyici, y.izleyici ? t("{0} kişi izliyor", y.izleyici) : "Henüz izleyen yok");
    const enc = kodlayiciAdi(y.kodlayici);
    put(yui.bilgi, y.izleyici || y.izliyorum
      ? `${y.genislik}×${y.yukseklik} · ${y.fps_anlik}/${y.fps} FPS · ${mbps(y.kbps)} Mbps · ${y.bicim}${enc}`
      : `${y.genislik}×${y.yukseklik} · ${y.fps} FPS${enc} · izleyen olunca gönderilir`);
    // Biçimi (HEVC, AV1) çözemeyen izleyiciler görüntüyü göremez
    const tip = y.cozemeyen ? t("{0} izleyici {1} çözemiyor; yayını göremez. Sıkıştırmayı H.264 yaparsan herkes görebilir.", y.cozemeyen, y.bicim) : "";
    if (yui.bilgi.title !== tip) yui.bilgi.title = tip;
    if (y.cozemeyen > share.cozemeyenUyari) toast(tip, "warn");
    share.cozemeyenUyari = y.cozemeyen;
    setHidden(yui.mSes.parentElement, !y.ses);
    share.meter = iner(Math.min(1, y.ses_duzey * 1.6), share.meter);
    meter(yui.mSes, share.meter);
    if (y.hata && share.err !== y.hata) {
      share.err = y.hata;
      toast("Ekran paylaşımı durdu: " + y.hata, "warn");
      stopShare();
    }
  } else if (!yui.acik.hidden) {
    yui.acik.hidden = true;
    yui.paylas.hidden = false;
  }

  const seen = new Set();
  for (const s of d.yayinlar) {
    seen.add(s.id);
    let r = share.rows.get(s.id);
    if (!r) {
      r = streamRow(s.id);
      share.rows.set(s.id, r);
      yui.liste.append(r.li);
      if (!share.known.has(s.id)) toast(t("{0} ekranını paylaşıyor.", s.ad));
    }
    share.known.add(s.id);
    r.name.setAttribute("translate", "no");
    putRaw(r.name, t("{0} ekranını paylaşıyor", s.ad));
    put(r.sub, `${s.genislik}×${s.yukseklik} · ${s.fps} FPS` + (s.ses ? " · sesli" : "") + (s.dogrudan === false ? " · doğrudan bağlantı yok, görüntü gelmeyebilir" : ""));
    const label = t(s.izliyorum ? "Aç" : "İzle");
    if (r.btn.lastElementChild.textContent !== label) r.btn.lastElementChild.textContent = label;
    const bt = s.izliyorum ? t("İzleme penceresini öne getir") : t("{0} adlı kişinin ekranını yeni pencerede izle", s.ad);
    if (r.btn.title !== bt) r.btn.title = bt;
  }
  for (const [id, r] of share.rows) {
    if (!seen.has(id)) { r.li.remove(); share.rows.delete(id); share.known.delete(id); }
  }
  setHidden(yui.liste, share.rows.size === 0);
}

yui.paylas.addEventListener("click", openShareForm);
yui.vazgec.addEventListener("click", () => { yui.form.hidden = true; yui.paylas.hidden = false; });
yui.ekran.addEventListener("change", fillQualities);
yui.yenile.addEventListener("click", refreshSources);
yui.kalite.addEventListener("change", () => fillFps());
yui.fps.addEventListener("change", qualityNote);
yui.bicim.addEventListener("change", qualityNote);
yui.baslat.addEventListener("click", startShare);
yui.durdur.addEventListener("click", stopShare);
yui.gor.addEventListener("click", () => invoke("yayin_ac", { id: null }).catch((e) => toast(String(e), "warn")));

function setVolume(v, send = true) {
  ui.vol.value = v;
  ui.vol.style.setProperty("--p", (v / 300) * 100 + "%");
  ui.volVal.textContent = i18n.pct(v);
  if (send) {
    store.set("ses", v);
    if (inCall) invoke("ses_duzeyi", { deger: v / 100 }).catch(() => {});
  }
}

async function toggleMute() {
  const next = ui.mute.getAttribute("aria-pressed") !== "true";
  syncMute(next);
  sfx(next ? "sustur" : "ac");
  try { await invoke("sustur", { sessiz: next }); } catch {}
}

// ── Olaylar ──────────────────────────────────────────────────
ui.tGorusme.addEventListener("click", () => setCallTab(false));
ui.tSohbet.addEventListener("click", () => setCallTab(true));
ui.ekle.addEventListener("click", () => dosyaYolla("dosya_sec_gonder"));
$("temizle").addEventListener("change", (e) => {
  if (!ghost) store.set("temizle", e.target.checked);
  temizleSoyle();
});
document.addEventListener("paste", (e) => {
  if (!inCall) return;
  const files = [...(e.clipboardData?.items || [])].filter((i) => i.kind === "file" && i.type.startsWith("image/")).map((i) => i.getAsFile()).filter(Boolean);
  if (!files.length) return;
  e.preventDefault();
  setCallTab(true);
  for (const f of files) pasteImage(f);
});
try {
  // Pencereye bırakılan dosyalar (Tauri dosya yollarını verir).
  window.__TAURI__.webview.getCurrentWebview().onDragDropEvent((ev) => {
    const t = ev.payload.type;
    if (!inCall) return;
    if (t === "enter" || t === "over") ui.birak.hidden = false;
    else if (t === "leave") ui.birak.hidden = true;
    else if (t === "drop") {
      ui.birak.hidden = true;
      const yollar = ev.payload.paths || [];
      if (!yollar.length) return;
      setCallTab(true);
      dosyaYolla("dosya_gonder", { yollar });
    }
  });
} catch {}
ui.tOda.addEventListener("click", () => setMode("oda"));
$("t-kur").addEventListener("click", () => setMode("kur"));
ui.odaKilit.addEventListener("click", () => odaYonet("kilit", null, ui.odaKilit.getAttribute("aria-pressed") !== "true"));
pencereKur($("cikar"));
ui.tKod.addEventListener("click", () => setMode("kod"));
$("t-ekip").addEventListener("click", () => setMode("ekip"));
ui.katil.addEventListener("click", () => joinRoom(false));
ui.kur.addEventListener("click", () => joinRoom(true));
ui.zar.addEventListener("click", randomRoom);
ui.davet.addEventListener("click", () => copyInvite(null));
ui.davet2.addEventListener("click", () => copyInvite(ui.davet2));
for (const [kutu, goz] of [[ui.odaSifre, ui.goz2], [ui.sifre, ui.goz]]) {
  goz.addEventListener("click", () => sifreGoster(kutu, goz, kutu.type === "password"));
}
for (const el of [ui.oda, ui.odaSifre]) {
  el.addEventListener("keydown", (e) => { if (e.key === "Enter" && !ui.katil.disabled) joinRoom(); });
  el.addEventListener("input", () => { el.removeAttribute("aria-invalid"); ui.odaHata.hidden = true; });
}
ui.kopyala.addEventListener("click", () => copyCode(ui.kopyala));
ui.kopyala2.addEventListener("click", () => copyCode(ui.kopyala2));
ui.baglan.addEventListener("click", () => connect(false));
ui.bekle.addEventListener("click", () => connect(true));
ui.bitir.addEventListener("click", leaveCall);
ui.mute.addEventListener("click", toggleMute);
for (const el of [ui.hedef, ui.sifre]) {
  el.addEventListener("keydown", (e) => { if (e.key === "Enter") connect(false); });
}
function pickFx(e) {
  const b = e.target.closest(".fx");
  if (!b) return;
  if (b.dataset.id.startsWith("tanit")) {
    ai.tanit = ai.tanit !== b.dataset.id && b.dataset.id;
    return renderAi();
  }
  ai.tanit = false;
  if (b.dataset.id === fx.efekt) return renderAi();
  fx.efekt = b.dataset.id;
  applyFx();
}
ui.efektler.addEventListener("click", pickFx);
aiUi.grid.addEventListener("click", pickFx);
aiUi.rvcGrid.addEventListener("click", pickFx);
rvcUi.sec.addEventListener("click", aiEkle);
aiUi.ekle.addEventListener("click", aiEkle);
aiUi.sec.addEventListener("click", aiEkle);
aiUi.sil.addEventListener("click", aiSil);
rvcUi.kur.addEventListener("click", rvcKur);
rvcUi.kaldir.addEventListener("click", rvcKaldir);
rvcUi.perde.addEventListener("input", rvcPerde);
for (const [id, rvc] of [["ai-sayfa", false], ["rvc-sayfa", true]]) {
  $(id).addEventListener("click", () => invoke("ai_sayfa", { rvc }).catch(() => toast("Sayfa açılamadı", "warn")));
}
let fxRaf = 0;
for (const el of [ui.perde, ui.tini]) {
  el.addEventListener("input", () => {
    fx.perde = Number(ui.perde.value); fx.tini = Number(ui.tini.value);
    renderFx();
    if (fxRaf) return;
    fxRaf = requestAnimationFrame(() => { fxRaf = 0; applyFx(); });
  });
}
ui.dene.addEventListener("click", () => setTesting(!testing));
// Cihaz değişirse deneme yeni cihazla yeniden başlasın.
for (const el of [ui.giris, ui.cikis, ui.gurultu, ui.agc]) {
  el.addEventListener("change", () => { if (testing) setTesting(true); });
}
ui.hedef.addEventListener("input", () => { ui.hedef.removeAttribute("aria-invalid"); showError(""); });
for (const el of [ui.giris, ui.cikis, ui.bitrate, ui.gurultu, ui.agc, ui.yanki]) el.addEventListener("change", saveSettings);
for (const el of [ui.giris, ui.cikis, ui.bitrate, ui.gurultu, ui.agc]) el.addEventListener("change", sesCanli);

// Kaydırıcı: her harekette değil, kare başına en fazla bir komut gönder.
let volRaf = 0;
ui.vol.addEventListener("input", () => {
  if (volRaf) return;
  volRaf = requestAnimationFrame(() => { volRaf = 0; setVolume(Number(ui.vol.value)); });
});

document.addEventListener("keydown", (e) => {
  const typing = e.target instanceof HTMLInputElement && e.target.type !== "range" || e.target instanceof HTMLSelectElement || e.target instanceof HTMLTextAreaElement;
  if (!inCall || typing || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === "m" || e.key === "M") { e.preventDefault(); toggleMute(); }
  if (e.key === "e" || e.key === "E") { e.preventDefault(); nextFx(e.shiftKey ? -1 : 1); }
  if (e.key === "+" || e.key === "ArrowUp") setVolume(Math.min(300, Number(ui.vol.value) + 10));
  if (e.key === "-" || e.key === "ArrowDown") setVolume(Math.max(0, Number(ui.vol.value) - 10));
});

// Uygulama hissi: metin kutuları dışında sağ tık menüsünü kapat. Telefonda bu olay basılı tutunca gelir: engellenirse
// kod ve oda adı gibi seçilebilen yazılar kopyalanamaz.
document.addEventListener("contextmenu", (e) => {
  if (e.target.closest("input, textarea, code") || (ANDROID && getComputedStyle(e.target).userSelect === "text")) return;
  e.preventDefault();
});

/** Pencere yeniden görünüyor: görünmezken çizilmeyen ekip ve kişi listeleri ile sohbetler tazelenir. */
function gorundu() {
  ekipYenile();
  sohbet.yenile();
}
// Pencere gizlenince / simge durumuna küçülünce sorgulamayı tamamen durdur.
document.addEventListener("visibilitychange", () => {
  schedule(0);
  chatGorunur();
  muzikGuncelle();
  if (!document.hidden) gorundu();
});
window.addEventListener("focus", chatGorunur);
try {
  window.__TAURI__.event.listen("pencere-gorunur", (e) => {
    pencereGizli = !e.payload;
    schedule(0);
    chatGorunur();
    muzikGuncelle();
    if (!pencereGizli) { sohbet.yenile(); gosterildi(); }
  });
} catch {}
window.addEventListener("blur", chatGorunur);
try {
  const win = window.__TAURI__.window.getCurrentWindow();
  win.onResized(async () => {
    const m = await win.isMinimized().catch(() => false);
    if (m === minimized) return;
    minimized = m;
    schedule(0);
    chatGorunur();
    muzikGuncelle();
    if (!m) gorundu();
  });
} catch {}

// Dil değişince JS'in kendisi kurduğu (çevrilmiş) yazıları yeniden kur.
document.addEventListener("dil", () => {
  renderFx();
  for (const r of rows.values()) {
    if (r.ad && !r.av.querySelector("img")) putRaw(r.av, initials(r.ad));
    if (r.ad && r.sent) r.vol.title = t("{0} ses düzeyi: %{1}", r.ad, Number(r.vol.value));
  }
  if (share.list && !yui.form.hidden) qualityNote();
  setVolume(Number(ui.vol.value), false);
  syncMute(ui.mute.getAttribute("aria-pressed") === "true", true);
});

// ── Giriş ekranı: açılış animasyonu, kullanıcı adı, dil, GitHub ──
const intro = {
  el: $("acilis"), video: $("g-video"), son: $("g-son"), baslik: $("g-baslik"), ad: $("g-ad"), devam: $("g-devam"),
  bitti: false, // video bitti ya da giriş kapandı: oynatıcı bırakıldı, son kare resmi gösteriliyor
};
const INTRO_VIDEO = "img/giris.mp4", INTRO_SON = "img/giris-son.webp";
const introTitle = () => intro.baslik.classList.add("show");
// Sponsor süslemelerinin parıldaması (style.css): sonsuz bir CSS animasyonu, hiçbir şeyin değişmediği beklemelerde
// bile her karede birleştirme yaptırır. Bunun yerine 3 sn'de bir kısa, bir kezlik bir parıldama başlatılır (.parla):
// parşömen kapalıyken sekme 9 sn'de bir, açıkken kademeler sırayla. Giriş ekranı kapanınca zamanlayıcı da durur.
const PARILTI_SIRA = ["altin", "gumus", "bronz"];
const parilti = { n: 0, zaman: 0 };
function parildamaBaslat() {
  if (!parilti.zaman) parilti.zaman = setInterval(parildat, 3000);
}
function parildat() {
  if (intro.el.hidden) {
    clearInterval(parilti.zaman);
    parilti.zaman = 0;
    return;
  }
  const n = parilti.n++;
  if (document.hidden) return;
  const hedef = ps.acik ? $("ps-kademeler").querySelectorAll(`.ps-sponsor.${PARILTI_SIRA[n % 3]}`) : n % 3 ? [] : [$("g-sponsor")];
  for (const el of hedef) {
    el.classList.add("parla");
    setTimeout(() => el.classList.remove("parla"), 1400);
  }
}
// Video, Windows'ta "animasyon efektleri" kapalı olsa da oynar (bir kez, 10 sn; giriş ekranının kendisi).
// O ayar açıkken yalnızca başlığın titreyerek gelişi kapanır (CSS).
function playIntro() {
  intro.baslik.classList.remove("show");
  const v = intro.video;
  if (intro.bitti) {
    // Bırakılan oynatıcı yeniden kurulur; son kare resmi, videonun ilk karesi gelene dek altta kalır
    intro.bitti = false;
    v.src = INTRO_VIDEO;
    v.hidden = false;
    v.addEventListener("playing", () => { if (!intro.bitti) intro.son.hidden = true; }, { once: true });
  }
  try { v.currentTime = 0; } catch {}
  v.play().then(() => muzikGuncelle(true), () => { introTitle(); muzikGuncelle(); });
  parildamaBaslat();
}
// Video bitince (ya da giriş kapanınca) oynatıcı bırakılır: çözücü ve kare tamponları (~25 MB) bellekte kalmaz.
// Yerine son kare durur: maskesi içine işlenmiş hazır bir resim.
function videoBirak() {
  if (intro.bitti) return;
  intro.bitti = true;
  if (!intro.son.getAttribute("src")) intro.son.src = INTRO_SON;
  intro.son.hidden = false;
  intro.video.hidden = true;
  intro.video.removeAttribute("src");
  intro.video.load();
}
// Videodaki eski yazı kutusunun belirdiği anda (~4. sn) bizim başlığımız gelir. Sonuna doğru son kare resmi
// önceden çözülür: video bittiği karede yer değiştirirler.
intro.video.addEventListener("timeupdate", () => {
  const t = intro.video.currentTime;
  if (t >= 3.95) introTitle();
  if (t >= 8 && !intro.son.getAttribute("src")) {
    intro.son.src = INTRO_SON;
    intro.son.decode().catch(() => {});
  }
});
intro.video.addEventListener("ended", () => { introTitle(); videoBirak(); });
intro.video.addEventListener("error", () => { if (intro.video.getAttribute("src")) { introTitle(); videoBirak(); } });

/** Pencere tepsiden açıldı: ekip durumu yenilenir (kabul edilen çağrıya girilir); gizli başladıysak giriş şimdi oynar. */
let gizliBasladi = pencereGizli;
async function gosterildi() {
  const ilk = gizliBasladi;
  gizliBasladi = false;
  await ekipYenile();
  if (!ilk || inCall || baglaniyor) return;
  playIntro();
  prepare();
}

function focusSetup() {
  if (mode === "ekip" || ANDROID) return;
  (mode !== "kod" ? (ui.oda.value ? ui.odaSifre : ui.oda) : ui.hedef).focus({ preventScroll: true });
}
function syncProfil() {
  const b = $("marka-ad");
  putRaw(b, kullaniciAdi || "50cr4735");
  b.title = b.textContent;
}
// Kullanıcı görseli: kare kesilip küçültülür ve yeniden kodlanır (fotoğraftaki konum gibi gizli bilgiler de böylece
// silinir). Üstteki uygulama simgesinin yerinde ve görüşmede herkesin listesinde görünür.
const gorselim = { url: String(store.get("gorsel", "") || "") };
const GORSEL_BOY = 256, GORSEL_EN_COK = 38000; // src/portre.rs en çok 38.400 bayt kabul eder
function syncGorsel() {
  const var_ = !!gorselim.url, b = $("g-gorsel"), img = b.querySelector("img");
  b.classList.toggle("dolu", var_);
  b.title = var_ ? "Görseli değiştir" : "Görsel ekle (görüşmedekiler seni bununla görür)";
  if (var_) img.src = gorselim.url; else img.removeAttribute("src");
  setHidden(img, !var_);
  setHidden($("g-gorsel-sil"), !var_);
  $("marka-gorsel").src = gorselim.url || "img/marka.png";
  const ham = var_ ? Uint8Array.from(atob(gorselim.url.split(",")[1] || ""), (c) => c.charCodeAt(0)) : new Uint8Array(0);
  ekipGorselim();
  return invoke("gorselim", ham);
}
function gorselYaz(url) {
  gorselim.url = url;
  store.set("gorsel", url);
  return syncGorsel();
}
/** Tuvaldeki resim, WebP olarak (baytlar); üretilemezse null. Linux'un sayfa motoru WebP üretemez: orada arka uç üretir. */
async function webpYap(tuval, kalite) {
  if (!LINUX) {
    const b = await new Promise((r) => tuval.toBlob(r, "image/webp", kalite));
    return b?.type === "image/webp" ? new Uint8Array(await b.arrayBuffer()) : null;
  }
  const { data, width, height } = tuval.getContext("2d").getImageData(0, 0, tuval.width, tuval.height);
  try {
    return new Uint8Array(await invoke("webp_yap", new Uint8Array(data.buffer), { headers: { en: `${width}`, boy: `${height}`, kalite: `${kalite}` } }));
  } catch { return null; }
}
async function gorselSec(dosya) {
  const eski = gorselim.url;
  try {
    const r = await createImageBitmap(dosya);
    const kenar = Math.min(r.width, r.height);
    const c = document.createElement("canvas");
    c.width = c.height = GORSEL_BOY;
    const x = c.getContext("2d");
    x.imageSmoothingQuality = "high";
    x.drawImage(r, (r.width - kenar) / 2, (r.height - kenar) / 2, kenar, kenar, 0, 0, GORSEL_BOY, GORSEL_BOY);
    r.close();
    for (const k of [0.9, 0.8, 0.65, 0.5, 0.3]) {
      const b = await webpYap(c, k);
      if (!b) break;
      if (b.length <= GORSEL_EN_COK) return await gorselYaz(`data:image/webp;base64,${btoa(Array.from(b, (x) => String.fromCharCode(x)).join(""))}`);
    }
  } catch {}
  if (gorselim.url !== eski) gorselYaz(eski).catch(() => {}); // arka uç almadı: başkalarının görmediği görsel burada da durmasın
  toast("Bu görsel açılamadı. PNG, JPG ya da WebP dene.", "warn");
}
$("g-gorsel").addEventListener("click", () => $("g-gorsel-dosya").click());
$("g-gorsel-dosya").addEventListener("change", (e) => {
  const d = e.target.files[0];
  e.target.value = ""; // aynı dosya yeniden seçilebilsin
  if (d) gorselSec(d);
});
$("g-gorsel-sil").addEventListener("click", () => gorselYaz("").catch(() => {}));

function introErr(msg) {
  const el = $("g-hata");
  put(el, msg);
  setHidden(el, !msg);
  if (msg) { intro.ad.setAttribute("aria-invalid", "true"); intro.ad.focus(); }
  else intro.ad.removeAttribute("aria-invalid");
}
function showIntro() {
  if (inCall) return toast("Görüşme sürerken giriş ekranına dönülemez", "warn");
  if (baglaniyor) return toast("Bağlanırken geri dönülemez", "warn");
  if (!intro.el.hidden && !intro.el.classList.contains("leaving")) return;
  clearTimeout(introTimer);
  if (testing) setTesting(false);
  secimKapat();
  intro.ad.value = kullaniciAdi;
  introErr("");
  intro.el.classList.remove("leaving");
  setHidden(intro.el, false);
  document.body.classList.add("intro-acik");
  playIntro();
  if (!ANDROID) intro.ad.focus();
}
let introTimer = 0;
/** Giriş ve mod seçimi ekranlarını hemen kapatır (ekipten gelen çağrı açılınca). */
function ekranlariKapat() {
  clearTimeout(introTimer);
  secimKapat();
  intro.video.pause();
  setHidden(intro.el, true);
  videoBirak();
  for (const d of document.querySelectorAll("dialog[open]")) d.close();
  document.body.classList.remove("intro-acik");
  window.scrollTo(0, 0);
  muzikGuncelle();
}
function closeIntro() {
  const ad = intro.ad.value.trim();
  if (!ad) return introErr("Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür.");
  introErr("");
  kullaniciAdi = ad;
  store.set("ad", ad);
  invoke("ekip_ben", { ad, rahatsiz: null }).catch(() => {});
  if (ANDROID) telefon.girildi();
  syncProfil();
  intro.el.classList.add("leaving");
  intro.video.pause();
  clearTimeout(introTimer);
  introTimer = setTimeout(() => { setHidden(intro.el, true); videoBirak(); }, 260);
  showSecim();
}

// Modun açıklaması simgeye tıklayınca açılır; yeniden tıklamak, dışına tıklamak ya da Esc kapatır.
{
  const simge = $("mod-simge"), kutu = simge.parentElement;
  const ac = (v) => {
    setHidden($("mod-not"), !v);
    simge.setAttribute("aria-expanded", String(v));
  };
  simge.addEventListener("click", () => ac($("mod-not").hidden));
  document.addEventListener("pointerdown", (e) => { if (!kutu.contains(e.target)) ac(false); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") ac(false); });
}

// ── Mod seçimi: ikiye bölünmüş ekran. Seçilen taraf bütün pencereyi kaplar ve uygulamanın teması olur. ──
const secim = { el: $("secim"), normal: $("sc-normal"), ghost: $("sc-ghost"), z1: 0, z2: 0 };
const secimGorunur = () => !secim.el.hidden && !secim.el.classList.contains("leaving");
function secimKapat() {
  clearTimeout(secim.z1);
  clearTimeout(secim.z2);
  setHidden(secim.el, true);
  secim.el.classList.remove("leaving", "bitti");
  for (const b of [secim.normal, secim.ghost]) b.classList.remove("sonuk");
}
function showSecim() {
  if (inCall) return toast("Görüşme sürerken mod değiştirilemez", "warn");
  if (baglaniyor) return toast("Bağlanırken geri dönülemez", "warn");
  if (testing) setTesting(false);
  secimKapat();
  setHidden(secim.el, false);
  document.body.classList.add("intro-acik");
  muzikGuncelle();
  (ghost ? secim.ghost : secim.normal).focus({ focusVisible: false });
}
function modSec(g) {
  if (secim.el.classList.contains("bitti")) return;
  secim.el.classList.add("bitti");
  (g ? secim.normal : secim.ghost).classList.add("sonuk");
  sfx(g ? "ghost" : "normal");
  if (g !== ghost) setPrivacy(g); // aynı moda dönülünce yazılan oda adı silinmesin
  secim.z1 = setTimeout(() => {
    secim.el.classList.add("leaving");
    document.body.classList.remove("intro-acik");
    window.scrollTo(0, 0);
    muzikGuncelle();
    focusSetup();
    secim.z2 = setTimeout(secimKapat, 360);
  }, 520);
}
secim.normal.addEventListener("click", () => modSec(false));
secim.ghost.addEventListener("click", () => modSec(true));
$("sc-geri").addEventListener("click", showIntro);
secim.el.addEventListener("keydown", (e) => {
  if (secim.el.classList.contains("bitti")) return;
  if (e.key === "ArrowLeft") secim.normal.focus();
  else if (e.key === "ArrowRight") secim.ghost.focus();
  else if (e.key === "Escape") showIntro();
});
intro.devam.addEventListener("click", closeIntro);
intro.ad.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); closeIntro(); } });
intro.ad.addEventListener("input", () => { if (!$("g-hata").hidden) introErr(""); });
$("profil").addEventListener("click", showSecim);
$("g-github").addEventListener("click", () => invoke("github_ac").catch(() => toast("GitHub açılamadı", "warn")));

// ── Sponsorlar: giriş ekranındaki sekme, aşağı doğru açılan bir parşömen açar ──
// Liste GitHub'dan imzalı gelir (Rust: sponsor.rs); hiç alınamadıysa aşağıdaki gömülü liste gösterilir.
const SPONSOR_GOMULU = [
  { kademe: "altin", ad: "Gül Halı Perde", site: "instagram.com", gorsel: "img/sponsor/gul-hali.webp" },
  { kademe: "gumus", ad: "Loop Guy", site: "steamcommunity.com", gorsel: "img/sponsor/loop-guy.webp" },
  { kademe: "bronz", ad: "50cr4735", site: "github.com", gorsel: "img/sponsor/50cr4735.webp" },
];
const KADEME_AD = { altin: "Altın Sponsor", gumus: "Gümüş Sponsor", bronz: "Bronz Sponsor" };
// Parıltılar: [x %, y %, boy px, gecikme sn]. Hepsi kartın parıldama anında, 50 ms'lik adımlarla yanar (bkz. style.css).
const YILDIZ = {
  altin: [[8, 22, 16, 0], [88, 18, 13, .15], [16, 70, 11, .3], [84, 66, 15, .1], [30, 12, 10, .4], [70, 40, 9, .25]],
  gumus: [[10, 26, 12, .05], [86, 22, 11, .2], [18, 72, 9, .35], [82, 70, 12, .15]],
  bronz: [[12, 30, 10, .1], [86, 62, 10, .3], [78, 18, 8, .2]],
};
const svgKullan = (sinif, ad) => `<svg class="${sinif}"><use href="#${ad}"/></svg>`;
let sponsorSurum = -1;
function sponsorCiz(liste, surum) {
  if (surum === sponsorSurum) return;
  sponsorSurum = surum;
  const kap = $("ps-kademeler");
  kap.replaceChildren();
  for (const sp of liste) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `ps-sponsor ${sp.kademe}`;
    b.dataset.git = sp.kademe;
    b.innerHTML =
      `<span class="ps-isikalan"><span class="ps-isik"></span></span>` +
      [1, 2, 3, 4].map((k) => svgKullan(`ps-kose k${k}`, "i-kose")).join("") +
      `<span class="ps-yildizlar">${YILDIZ[sp.kademe].map(() => svgKullan("ps-yildiz", "i-yildiz")).join("")}</span>` +
      `<span class="ps-kurdele">${svgKullan("", "i-crown")}<span></span>${svgKullan("", "i-crown")}</span>` +
      `<span class="ps-madalyon"><span class="ps-isinlar"></span>${svgKullan("ps-defne", "i-laurel")}` +
      `<span class="ps-cerceve"><img alt="" decoding="async"></span>${sp.kademe === "bronz" ? "" : `<span class="ps-tac">${svgKullan("", "i-crown")}</span>`}</span>` +
      `<b class="ps-ad" translate="no"></b><span class="ps-git"><span translate="no"></span>${svgKullan("", "i-open")}</span>`;
    // Konumlar CSSOM ile verilir: uygulamanın içerik güvenliği politikası satır içi style="" özniteliğini engeller
    b.querySelectorAll(".ps-yildiz").forEach((y, i) => {
      const [x, yy, boy, g] = YILDIZ[sp.kademe][i];
      for (const [k, v] of [["--x", `${x}%`], ["--y", `${yy}%`], ["--b", `${Math.round(boy * 1.9)}px`], ["--g", `${g}s`]]) y.style.setProperty(k, v);
    });
    b.querySelector(".ps-kurdele > span").textContent = KADEME_AD[sp.kademe];
    b.querySelector("img").src = sp.gorsel;
    b.querySelector(".ps-ad").textContent = sp.ad;
    b.querySelector(".ps-git > span").textContent = sp.site;
    b.title = sp.site;
    b.addEventListener("click", () => invoke("sponsor_ac", { hedef: sp.kademe }).catch(() => toast("Bağlantı açılamadı.", "warn")));
    kap.append(b);
  }
}
// Kartlar parşömen ilk açılınca çizilir; liste değişmediyse Rust görselleri yeniden göndermez (bilinen sürüm).
async function sponsorlariYukle(yenile) {
  try {
    const v = await invoke("sponsorlar", { yenile, bilinen: sponsorSurum > 0 ? sponsorSurum : null });
    if (v && v.sponsorlar.length) sponsorCiz(v.sponsorlar, v.surum);
  } catch {}
}

const parsomen = $("parsomen");
const ps = {
  tomar: parsomen.querySelector(".ps-tomar"), kagit: parsomen.querySelector(".ps-kagit"), golge: parsomen.querySelector(".ps-golge"),
  acilim: parsomen.querySelector(".ps-acilim"), sayfa: parsomen.querySelector(".ps-sayfa"),
  alt: parsomen.querySelector(".ps-rulo.alt"), perde: parsomen.querySelector(".ps-perde"),
  acik: false, animler: [],
};
// Web Animations ile: Windows'ta "animasyon efektleri" kapalı olsa da oynar (istenerek açılan, kısa bir süsleme).
function psOynat(el, kareler, secenek) {
  const a = el.animate(kareler, { fill: "both", ...secenek });
  ps.animler.push(a);
  return a;
}
function psTemizle() {
  for (const a of ps.animler) a.cancel();
  ps.animler = [];
}
// Kâğıdın açıklığı: 0 (sarılı) … 1 (açık). Hepsi transform: kâğıt bir kez çizilir, açılırken yeniden boyanmaz.
// .ps-acilim kâğıdın penceresini aşağıdan kırpar, .ps-sayfa ters yönde kayıp yerinde durur; gölge boyla uzar.
function psKareler(h, yol, a) {
  const kap = h * (1 - a); // kâğıdın henüz açılmamış (gizli) alt kısmı
  return {
    acilim: { transform: `translateY(${-kap}px)` }, sayfa: { transform: `translateY(${kap}px)` },
    alt: { transform: `translateY(${-(1 - a) * yol}px)` }, golge: { transform: `scaleY(${Math.max(.06, a)})` },
  };
}
function psAcilma(h, yol, bas, son, sure, gecikme, egri) {
  const k0 = psKareler(h, yol, bas), k1 = psKareler(h, yol, son);
  const s = { duration: sure, delay: gecikme, easing: egri };
  for (const ad of ["acilim", "sayfa", "alt", "golge"]) psOynat(ps[ad], [k0[ad], k1[ad]], s);
}
function parsomenAc(ac) {
  if (ac === ps.acik) return;
  ps.acik = ac;
  $("g-sponsor").setAttribute("aria-expanded", String(ac));
  psTemizle();
  const EGRI = "cubic-bezier(.45, .05, .2, 1)";
  if (ac) {
    if (sponsorSurum < 0) sponsorCiz(SPONSOR_GOMULU, 0);
    parsomen.hidden = false;
    parsomen.classList.add("acik");
    parsomen.querySelector(".ps-ic").scrollTop = 0;
    // Kapalı tomar (iki rulo üst üste) yukarıdan iner, sonra alt rulo kâğıdı aça aça aşağı yuvarlanır.
    const h = ps.kagit.getBoundingClientRect().height;
    const yol = Math.max(0, h - 14);
    const sure = Math.min(1500, 650 + yol * 1.4);
    psOynat(ps.perde, [{ opacity: 0 }, { opacity: 1 }], { duration: 350 });
    psOynat(ps.tomar, [{ transform: "translateY(-60px)", opacity: 0 }, { transform: "translateY(4px)", opacity: 1, offset: .75 }, { transform: "none", opacity: 1 }],
      { duration: 420, easing: "ease-out" });
    psAcilma(h, yol, 0, 1, sure, 380, EGRI);
    // Alt rulo yere oturunca hafif bir sekme
    const sekme = psOynat(ps.tomar, [{ transform: "none" }, { transform: "translateY(3px)" }, { transform: "none" }], { duration: 260, delay: 380 + sure - 40, easing: "ease-out", composite: "add" });
    // Açılış bitince animasyonlar bırakılır: son halleri zaten öğelerin kendi halidir (katmanlar ve bellek serbest kalır)
    sekme.finished.then(() => { if (ps.acik) psTemizle(); }).catch(() => {});
    setTimeout(() => { if (ps.acik) parsomen.querySelector(".ps-kapat").focus({ preventScroll: true }); }, 400);
    sponsorlariYukle(!ghost);
  } else {
    parsomen.classList.remove("acik");
    const h = ps.kagit.getBoundingClientRect().height;
    const yol = Math.max(0, h - 14);
    const sure = Math.min(900, 400 + yol * .8);
    psAcilma(h, yol, 1, 0, sure, 0, EGRI);
    psOynat(ps.tomar, [{ transform: "none", opacity: 1 }, { transform: "translateY(-60px)", opacity: 0 }], { duration: 300, delay: sure, easing: "ease-in" });
    const son = psOynat(ps.perde, [{ opacity: 1 }, { opacity: 0 }], { duration: 300, delay: sure });
    son.finished.then(() => {
      if (ps.acik) return;
      parsomen.hidden = true;
      psTemizle();
    }).catch(() => {});
  }
}
$("g-sponsor").addEventListener("click", () => parsomenAc(!ps.acik));
ps.perde.addEventListener("click", () => parsomenAc(false));
parsomen.querySelector(".ps-kapat").addEventListener("click", () => { parsomenAc(false); $("g-sponsor").focus({ preventScroll: true }); });
parsomen.addEventListener("keydown", (e) => {
  if (e.key === "Escape") { e.stopPropagation(); parsomenAc(false); $("g-sponsor").focus({ preventScroll: true }); }
});
for (const b of parsomen.querySelectorAll(".ps-diger[data-git], .ps-baglantilar [data-git]")) {
  b.addEventListener("click", () => invoke("sponsor_ac", { hedef: b.dataset.git }).catch(() => toast("Bağlantı açılamadı.", "warn")));
}
$("g-devam").addEventListener("click", () => { if (ps.acik) parsomenAc(false); });
$("marka").addEventListener("click", showIntro);
$("marka").addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); showIntro(); } });

// ── Uygulama sesleri ─────────────────────────────────────────
// Bildirim sesleri Rust'ta üretilip çalınır: görüşmede seçili kulaklıktan, pencere tepsideyken bile.
// (Katılma/ayrılma/mesaj sesleri doğrudan Rust'taki olaylardan çalar; buradakiler düğmelerin sesleri.)
const efekt = { acik: store.get("efektSes", true) };
function sfx(ad) {
  if (efekt.acik) invoke("ses_cal", { ad }).catch(() => {});
}
function sesAyar() {
  invoke("ses_ayar", { acik: efekt.acik, cikis: ui.cikis.value || null }).catch(() => {});
}
// Sohbet ekranda ve pencere öndeyse mesaj sesi çalmaz (zaten görüyorsun).
let sohbetGorunurSon = null;
function chatGorunur() {
  sohbet.gorunenSoyle();
  const v = inCall && chat.tab && !gorunmuyor() && document.hasFocus();
  if (v === sohbetGorunurSon) return;
  sohbetGorunurSon = v;
  invoke("sohbet_gorunuyor", { acik: v }).catch(() => {});
}

// Fon müziğini Rust çalar (gui/src/muzik.rs); buradan yalnızca hangisinin çalacağı söylenir. Giriş ve mod seçiminde
// giriş müziği, sonra seçilen modun müziği; görüşmede, ses denemesinde ve kapalıyken hiçbiri.
const muzik = { acik: store.get("muzik", true), parca: null, gorunur: true };
const introGorunur = () => !intro.el.hidden && !intro.el.classList.contains("leaving");
function muzikHedef() {
  if (!muzik.acik || inCall || testing || window.GOS_CAGRI) return null; // GOS_CAGRI: telefon.js, basla()
  if (introGorunur() || secimGorunur()) return "giris";
  return ghost ? "ghost" : "normal";
}
/** Çalan müziği duruma uydurur. `bastan`: giriş videosu oynamaya başladı, film müziği de onunla başlasın. */
function muzikGuncelle(bastan = false) {
  const parca = muzikHedef(), gorunur = !gorunmuyor();
  const film = bastan && parca === "giris" && introGorunur() && !intro.bitti ? intro.video.currentTime : null;
  if (film === null && parca === muzik.parca && gorunur === muzik.gorunur) return;
  muzik.parca = parca;
  muzik.gorunur = gorunur;
  invoke("muzik", { parca, film, gorunur }).catch(() => {});
}
function muzikDugme() {
  const acik = muzik.acik;
  $("muzik").checked = acik;
  for (const b of document.querySelectorAll(".muzik-dugme")) {
    b.setAttribute("aria-pressed", String(acik));
    b.title = tx(acik ? "Fon müziğini kapat" : "Fon müziğini aç");
    b.setAttribute("aria-label", b.title);
    b.querySelector("use").setAttribute("href", acik ? "#i-volume" : "#i-volume-off");
  }
}
function muzikAyarla(acik) {
  muzik.acik = acik;
  store.set("muzik", acik);
  muzikDugme();
  muzikGuncelle();
}
for (const b of document.querySelectorAll(".muzik-dugme")) b.addEventListener("click", () => muzikAyarla(!muzik.acik));
$("muzik").addEventListener("change", (e) => muzikAyarla(e.target.checked));
$("efekt-ses").checked = efekt.acik;
$("efekt-ses").addEventListener("change", (e) => {
  efekt.acik = e.target.checked;
  store.set("efektSes", efekt.acik);
  sesAyar();
});
ui.cikis.addEventListener("change", sesAyar);
document.addEventListener("dil", muzikDugme);

// ── Güncelleme: GitHub'daki son sürümü denetler, varsa indirip kurar ──
// Uygulama açılınca bir kez kendiliğinden denetler (ayarlardan kapatılabilir). Yeni sürüm varsa üstte bir bildirim
// çıkar; kurmak kullanıcının kararıdır. Bildirim görüşme sırasında gösterilmez.
const gun = { yazi: $("g-guncel-yazi"), btn: $("g-guncel-btn") };
let gunAdim = "denetle"; // düğmenin yapacağı iş: denetle | guncelle | sayfa
let gunSayfa = "";
let gunTimer = 0;
function gunYaz(text, kind = "") {
  put(gun.yazi, text);
  if ((gun.yazi.dataset.kind || "") !== kind) gun.yazi.dataset.kind = kind;
  gun.yazi.title = text; // sayfa çevirir (i18n.js), dil değişince de
}
function gunBtn(adim, label, primary = false) {
  gunAdim = adim;
  setHidden(gun.btn, !adim);
  if (!adim) return;
  put(gun.btn, label);
  gun.btn.classList.toggle("primary", primary);
  gun.btn.disabled = false;
}
const ys = { el: $("yeni-surum"), baslik: $("ys-baslik"), yazi: $("ys-yazi"), cubuk: $("ys-cubuk"), dugmeler: $("ys-dugmeler"), bekliyor: false };
function ysYaz(text, kind = "") {
  put(ys.yazi, text);
  ys.yazi.dataset.kind = kind;
}
function gunKartGoster() {
  if (ys.bekliyor && !inCall) setHidden(ys.el, false);
}
function gunKartGizle() { setHidden(ys.el, true); }
async function gunDenetle(oto = false) {
  gun.btn.disabled = true;
  gunYaz("Denetleniyor…");
  try {
    const d = await invoke("guncelleme_denetle");
    if (!d.son) { gunYaz(`Henüz yayımlanmış sürüm yok (${d.simdiki})`); gunBtn("denetle", "Yeniden denetle"); }
    else if (!d.yeni) { gunYaz(`En son sürümü kullanıyorsun (${d.simdiki})`, "ok"); gunBtn("denetle", "Yeniden denetle"); }
    else {
      gunYaz(`Yeni sürüm var: ${d.son}`, "new");
      gunSayfa = d.sayfa || "";
      if (d.indirilebilir) gunBtn("guncelle", "Güncelle", true);
      else gunBtn(gunSayfa ? "sayfa" : "denetle", gunSayfa ? "Sayfayı aç" : "Tekrar dene");
      // İmzası henüz yayımlanmamış sürüm kurulamaz: onu kendiliğinden duyurma.
      if (oto && d.indirilebilir && d.imzali) {
        put(ys.baslik, `Yeni sürüm var: ${d.son}`);
        ysYaz(ANDROID ? `Sende ${d.simdiki} yüklü. Güncellersen indirilir; kurmak için Android senden onay ister.`
          : `Sende ${d.simdiki} yüklü. Güncellersen indirilir ve uygulama yeniden başlar.`);
        ys.bekliyor = true;
        gunKartGoster();
      }
    }
  } catch (e) {
    if (oto) { // internet yoksa açılışta hata gösterme
      const v = await invoke("surum").catch(() => "");
      gunYaz(v ? `Sürüm ${v}` : "");
      return gunBtn("denetle", "Güncellemeleri denetle");
    }
    gunYaz(`Denetlenemedi: ${e}`, "err");
    gunBtn("denetle", "Tekrar dene");
  }
}
function gunHata(e) {
  gunYaz(`Güncellenemedi: ${e}`, "err");
  gunBtn("denetle", "Tekrar dene");
  ysYaz(`Güncellenemedi: ${e}`, "err");
  setHidden(ys.cubuk, true);
  setHidden(ys.dugmeler, false);
  put($("ys-guncelle").firstElementChild, "Tekrar dene");
}
async function gunKur() {
  gun.btn.disabled = true;
  try {
    await invoke("guncelle");
  } catch (e) {
    return gunHata(e);
  }
  setHidden(gun.btn, true);
  setHidden(ys.dugmeler, true);
  setHidden(ys.cubuk, false);
  clearInterval(gunTimer);
  gunTimer = setInterval(async () => {
    let p;
    try { p = await invoke("guncelleme_ilerleme"); } catch { return; }
    if (p.durum === "iniyor") {
      const yuzde = p.toplam ? Math.min(99, Math.floor((p.inen / p.toplam) * 100)) : 0;
      gunYaz(`İndiriliyor… ${i18n.pct(yuzde)}`, "new");
      ysYaz(`İndiriliyor… ${i18n.pct(yuzde)}`);
      meter(ys.cubuk.firstElementChild, yuzde / 100);
    } else if (p.durum === "bekliyor") {
      const s = ANDROID ? "Güncelleme hazır; görüşme bitince kurulacak" : "Güncelleme hazır; görüşme bitince yeniden başlayacak";
      gunYaz(s, "ok");
      ysYaz(s);
    } else if (p.durum === "bitti") {
      clearInterval(gunTimer);
      const s = ANDROID ? "İndirildi. Android'in açtığı pencerede güncellemeyi onayla." : "Güncellendi, yeniden başlatılıyor…";
      gunYaz(s, "ok");
      ysYaz(s);
      if (ANDROID) { // o pencerede vazgeçilebilir: yeniden açılabilsin (dosya bir daha inmez)
        gunBtn("guncelle", "Kurulumu aç", true);
        setHidden(ys.cubuk, true);
        setHidden(ys.dugmeler, false);
        put($("ys-guncelle").firstElementChild, "Kurulumu aç");
      }
    } else if (p.durum === "hata") {
      clearInterval(gunTimer);
      gunHata(p.hata || "");
    }
  }, 300);
}
gun.btn.addEventListener("click", () => {
  if (gunAdim === "guncelle") gunKur();
  else if (gunAdim === "sayfa") invoke("guncelleme_sayfasi").catch(() => toast("GitHub açılamadı", "warn"));
  else gunDenetle();
});
$("ys-guncelle").addEventListener("click", gunKur);
$("ys-sonra").addEventListener("click", () => { ys.bekliyor = false; gunKartGizle(); });
$("ys-neler").addEventListener("click", () => invoke("guncelleme_sayfasi").catch(() => toast("GitHub açılamadı", "warn")));
$("oto-guncel").checked = store.get("otoGuncelleme", true);
$("oto-guncel").addEventListener("change", (e) => store.set("otoGuncelleme", e.target.checked));
// ── Ekran görüntüsünün, video kaydının ve kameranın kalitesi (gui/src/anlik_ayar.rs, kamera.rs) ──
/** Seçilen ayarlarla kaydın bir dakikası (`KayitAyari::hiz` ile aynı hesap) */
function kayitNotu() {
  const en = screen.width * devicePixelRatio, boy = screen.height * devicePixelRatio;
  const k = Math.min(1, (+$("kayit-boy").value || Infinity) / (ANDROID ? Math.min(en, boy) : boy));
  const oran = en * boy * k * k * +$("kayit-fps").value / (1920 * 1080 * 60);
  const kbps = { en_iyi: 24000, yuksek: 12000, kucuk: 5000 }[$("kayit-kalite").value] * (oran > 1 ? oran ** 0.8 : Math.max(oran, 0.25));
  put($("kayit-not"), t("Bu ayarlarla bir dakikalık kayıt en çok {0} MB kadar yer tutar.", Math.round(kbps * 60 / 8000)));
}
for (const [id, ad, ilk] of [["goruntu-boy", "goruntu_boy", 0], ["goruntu-kalite", "goruntu_kalite", "yuksek"], ["kayit-boy", "kayit_boy", 1080],
  ["kayit-fps", "kayit_fps", 60], ["kayit-kalite", "kayit_kalite", "yuksek"], ["kamera-kalite", "kamera_kalite", "1080p60"]]) {
  const s = $(id);
  s.value = String(store.get(ad, ilk));
  if (s.selectedIndex < 0) s.value = String(ilk);
  s.addEventListener("change", () => { store.set(ad, typeof ilk === "number" ? +s.value : s.value); kayitNotu(); });
}
$("kayit-ses").checked = store.get("kayit_ses", true);
$("kayit-ses").addEventListener("change", (e) => store.set("kayit_ses", e.target.checked));
document.addEventListener("dil", kayitNotu);
kayitNotu();

// ── Kısayollar: ekran görüntüsü ve video kaydı (gui/src/anlik.rs) ──────────────
// Tuş { vk: Windows sanal tuş kodu, mod: 1 Alt · 2 Ctrl · 4 Shift · 8 Win, ad: gösterilen ad }; false: kapalı.
const TUS_VARSAYILAN = { goruntu: { vk: 123, mod: 0, ad: "F12" }, kayit: { vk: 121, mod: 0, ad: "F10" } };
const tuslar = { goruntu: store.get("kisayol-goruntu", TUS_VARSAYILAN.goruntu), kayit: store.get("kisayol-kayit", TUS_VARSAYILAN.kayit) };
const tusNot = $("tus-not").textContent;
const tusOdakNot = "Masaüstün genel kısayolları desteklemiyor: kısayollar yalnızca GOS'un bir penceresi öndeyken çalışır.";
let tusBekleyen = null; // yeni tuşu bekleyen düğmenin adı
function tusCiz(alinan = {}) {
  for (const k of ["goruntu", "kayit"]) {
    const b = $("tus-" + k), v = tuslar[k];
    b.classList.toggle("bekliyor", tusBekleyen === k);
    b.classList.toggle("kapali", !v && tusBekleyen !== k);
    b.classList.toggle("alinamadi", !!v && alinan[k] === false);
    const yazi = tusBekleyen === k ? "Bir tuşa bas…" : v ? "" : "Kapalı";
    b.setAttribute("translate", yazi ? "yes" : "no"); // tuşun adı (Pause, Home…) çevrilmez
    if (yazi) put(b, yazi); else putRaw(b, v.ad);
  }
}
async function kisayollariUygula() {
  const tus = (v) => (v ? { vk: v.vk, mod: v.mod } : null);
  try {
    const d = await invoke("kisayol_ayarla", { goruntu: tus(tuslar.goruntu), kayit: tus(tuslar.kayit) });
    tusCiz(d);
    const sorun = [!d.goruntu && "Ekran görüntüsü", !d.kayit && "Video kaydı"].filter(Boolean);
    put($("tus-not"), sorun.length ? "Bu tuşu başka bir program kullanıyor; başka bir tuş seç." : d.genel ? tusNot : tusOdakNot);
    $("tus-not").classList.toggle("uyari", sorun.length > 0);
  } catch (e) {
    tusCiz();
    put($("tus-not"), String(e));
    $("tus-not").classList.add("uyari");
  }
}
// Tuşun adı: değiştiriciler + tuş (F12, Ctrl+Shift+S, Alt+F10…)
function tusAdi(e) {
  const ad = /^F\d{1,2}$/.test(e.key) ? e.key : e.code.startsWith("Key") ? e.code.slice(3) : e.code.startsWith("Digit") ? e.code.slice(5)
    : e.code.startsWith("Numpad") ? "Num " + e.code.slice(6) : { PrintScreen: "PrtSc", ScrollLock: "ScrLk", Pause: "Pause", Insert: "Ins", Home: "Home", End: "End",
      PageUp: "PgUp", PageDown: "PgDn", Delete: "Del" }[e.code] || (e.key.length === 1 ? e.key.toLocaleUpperCase() : e.code);
  return [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && (LINUX ? "Super" : "Win"), ad].filter(Boolean).join("+");
}
for (const k of ["goruntu", "kayit"]) {
  $("tus-" + k).addEventListener("click", () => { tusBekleyen = tusBekleyen === k ? null : k; tusCiz(); });
  $("tus-" + k).addEventListener("blur", () => { if (tusBekleyen === k) { tusBekleyen = null; tusCiz(); } });
}
document.addEventListener("keydown", (e) => {
  if (!tusBekleyen) {
    // GOS penceresi öndeyken sistemden gelmeyen kısayolu pencere bildirir (gui/src/anlik.rs). Rust yalnızca böyle
    // dinlenen tuşu işler; sistemden doğrudan alınan tuş buraya zaten gelmez.
    if (!inCall || e.repeat) return;
    const mod = (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
    if (Object.values(tuslar).some((v) => v && v.vk === e.keyCode && v.mod === mod)) {
      e.preventDefault();
      invoke("kisayol_tus", { vk: e.keyCode, degistirici: mod }).catch(() => {});
    }
    return;
  }
  e.preventDefault();
  e.stopPropagation();
  if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return; // yalnız değiştirici: asıl tuşu bekle
  const k = tusBekleyen;
  tusBekleyen = null;
  if (e.key === "Escape") return tusCiz();
  let v = false;
  if (e.key !== "Backspace") {
    v = { vk: e.keyCode, mod: (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0), ad: tusAdi(e) };
    const diger = tuslar[k === "goruntu" ? "kayit" : "goruntu"];
    if (diger && diger.vk === v.vk && diger.mod === v.mod) { toast("İki kısayol aynı tuş olamaz.", "warn"); return tusCiz(); }
    // Tek başına harf, rakam ya da boşluk her yerde yazmayı bozardı
    if (!v.mod && (e.key.length === 1 || e.key === "Enter" || e.key === "Tab")) { toast("Harf, rakam ya da Enter tek başına kısayol olamaz; Ctrl, Alt ya da Shift ile birlikte bas.", "warn"); return tusCiz(); }
  }
  tuslar[k] = v;
  store.set("kisayol-" + k, v);
  kisayollariUygula();
}, true);

// Windows ile (telefonda: telefon açılınca) başlama: varsayılan açık. Her açılışta yeniden yazılır (uygulama taşınmış olabilir).
const otoBaslat = $("oto-baslat");
const otoBaslatNot = $("oto-baslat-not").textContent;
async function otoBaslatUygula(acik, kullanici) {
  let hal;
  try { hal = await invoke("otomatik_baslat", { acik, kullanici }); } catch (e) { otoBaslat.checked = false; return toast(String(e), "warn"); }
  otoBaslat.checked = hal === "acik";
  otoBaslat.disabled = hal === "yok";
  const kapatilmis = LINUX ? "Masaüstünün başlangıç uygulamaları ayarından kapatılmış; buradan yeniden açabilirsin" : "Windows'un başlangıç uygulamaları ayarından kapatılmış; buradan yeniden açabilirsin";
  put($("oto-baslat-not"), hal === "windows" ? kapatilmis : otoBaslatNot);
  if (hal === "acik" && !kullanici && store.get("otoBaslat", null) === null) {
    store.set("otoBaslat", true);
    if (!ANDROID) toast("GOS artık bilgisayar açılınca başlar. Giriş ekranındaki ayarlardan kapatabilirsin.");
  }
}
otoBaslat.addEventListener("change", (e) => {
  store.set("otoBaslat", e.target.checked);
  otoBaslatUygula(e.target.checked, true);
});

invoke("surum").then((s) => gunYaz(`Sürüm ${s}`)).catch(() => gunYaz("")).then(() => {
  if (store.get("otoGuncelleme", true)) gunDenetle(true);
});

// ── Başlangıç ────────────────────────────────────────────────
chatKur();
sohbet.basla();
ui.bitrate.value = store.get("bitrate", "40");
ui.gurultu.checked = store.get("gurultu", true);
ui.agc.checked = store.get("agc", true);
ui.yanki.checked = store.get("yanki", true);
setVolume(store.get("ses", 100), false);
kullaniciAdi = String(store.get("ad", "") || "").trim();
syncProfil();
syncGorsel().catch((e) => { if (String(e) === "Bu görsel kullanılamadı") gorselYaz("").catch(() => {}); });
ui.oda.value = store.get("oda", "");
setPrivacy(false);
setMode(mode);
intro.ad.value = kullaniciAdi;
document.body.classList.add("intro-acik");
if (!ANDROID) intro.ad.focus();
muzikDugme();
if (ANDROID) telefon.basla();
else if (!pencereGizli) {
  playIntro();
  prepare();
}
otoBaslatUygula(store.get("otoBaslat", true), false);
kisayollariUygula();
ekipBasla();
veriBasla();
loadDevices().then(sesAyar);
loadEffects();
