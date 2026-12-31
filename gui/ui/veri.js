// Sohbet geçmişi ve kullanıcının verileri: dışa aktar, içe aktar, "Varlığını Yok Et". Dosyalar ve şifreleme Rust'tadır
// (gui/src/veri.rs, gui/src/gecmis.rs). app.js'ten önce yüklenir; `veriBasla()` onun sonunda çağrılır.
"use strict";

const gz = {
  ayar: { acik: false, dosyalar: true, gun: 0 },
  jeton: 0, // görüşme ya da açık konuşma değişince artar: geç gelen yanıtlar yok sayılır
  akis: null, // geçmiş penceresindeki mesajlar (sohbet.js, Akis)
  acik: null, // geçmiş penceresinde açık konuşmanın kimliği
  hedef: null, // o konuşma bir ekibin ya da kişininse yazışması (sohbet.js)
};
const GECMIS_AD = { ekip: "Ekip", oda: "Buluşma Noktası", kurulan: "Oda", hat: "Doğrudan arama" };
const gecmisTur = (o) => GECMIS_AD[o.tur] || "Bire bir";

// ── Pencereler ───────────────────────────────────────────────
/** Kapatma düğmesi ve dışına tıklama, uygulamadaki bütün pencerelerde aynı çalışır. */
function pencereKur(d) {
  d.querySelector(".ua-kapat")?.addEventListener("click", () => d.close());
  d.addEventListener("mousedown", (e) => {
    const k = d.getBoundingClientRect();
    if (e.target === d && (e.clientX < k.left || e.clientX > k.right || e.clientY < k.top || e.clientY > k.bottom)) d.close();
  });
}

/** Geri alınamayan işlerden önce sorar. `tur`: "soru" bir şey silmeyen soru, "bilgi" tek düğmeli ileti. */
function onayla(baslik, yazi, dugme, tur = "sil") {
  const d = $("onay"), bilgi = tur === "bilgi";
  put($("onay-baslik"), baslik);
  put($("onay-yazi"), yazi);
  put($("onay-evet"), dugme);
  put($("onay-hayir"), tur === "soru" ? "Şimdi değil" : "Vazgeç");
  setHidden($("onay-hayir"), bilgi);
  $("onay-evet").className = bilgi ? "btn soft tam" : tur === "soru" ? "btn primary" : "btn danger";
  d.returnValue = "";
  d.showModal();
  $(tur === "sil" ? "onay-hayir" : "onay-evet").focus();
  return new Promise((r) => d.addEventListener("close", () => r(d.returnValue === "evet"), { once: true }));
}

function alanHata(id, msg) {
  put($(id), msg);
  setHidden($(id), !msg);
}

// ── Saklanan mesajların çizimi ───────────────────────────────
const gunAdi = (ms) => new Date(ms).toLocaleDateString(i18n.locale(), { day: "numeric", month: "long", year: "numeric" });

// Saklanan görseller ekrana yaklaşınca okunur: uzun bir yazışma açılınca hepsi birden belleğe alınmaz.
const gorselBekci = new IntersectionObserver((l) => {
  for (const e of l) if (e.isIntersecting) { gorselBekci.unobserve(e.target); e.target.yukle(); }
}, { rootMargin: "500px", scrollMargin: "500px" });

function saklananDosya(m, urls) {
  const f = m.dosya, card = el("div", "file"), row = el("div", "file-row"), info = el("div", "fi"), btns = el("div", "fbtns");
  row.innerHTML = `<svg><use href="#i-file"/></svg>`;
  const ad = el("div", "fname", f.ad);
  ad.title = f.ad;
  ad.setAttribute("translate", "no");
  info.append(ad, el("div", "fsub", fmtSize(f.boyut) + (m.kopya ? "" : " · " + t("kopyası saklanmadı"))));
  row.append(info, btns);
  card.append(row);
  if (!m.kopya) return card;
  btns.append(iconBtn("i-download", "Farklı kaydet", async () => {
    try { if (await invoke("gecmis_dosya_kaydet", { kopya: m.kopya, ad: f.ad })) toast("Dosya kaydedildi."); } catch (e) { toast(String(e), "warn"); }
  }));
  if (f.gorsel) {
    // Yeri baştan ayrılır: geç yüklenen görsel okunan yeri kaydırmasın
    const cerceve = el("div", "fimg");
    cerceve.innerHTML = `<svg><use href="#i-image"/></svg>`;
    card.prepend(cerceve);
    cerceve.yukle = () => invoke("gecmis_dosya_bayt", { kopya: m.kopya }).then((b) => {
      if (!cerceve.isConnected) return; // bu arada kapatıldı
      const url = URL.createObjectURL(new Blob([b], { type: f.mime }));
      urls.push(url);
      const img = new Image();
      img.alt = "";
      img.onload = () => cerceve.replaceChildren(img);
      img.src = url;
    }).catch(() => {});
    gorselBekci.observe(cerceve);
  }
  return card;
}

/** Geçmişin bir sayfasını listenin başına koyar. `id` null: süren görüşmenin, başlamadan önceki mesajları */
async function eskiSayfa(akis, id, once, gecerli) {
  const s = await invoke("gecmis_oku", { id, once });
  if (!gecerli()) return;
  if (akis === gz.akis) gz.hedef = s.kim ? { tur: s.tur, kim: s.kim } : null;
  akis.basa(s.mesajlar, s.once ? (g) => eskiSayfa(akis, id, s.once, g) : null, s.fotolar);
}

// ── Görüşmede: önceki mesajlar ───────────────────────────────
async function gecmisGoster() {
  const j = ++gz.jeton, a = chat.akis, y = sohbet.gorusmeYazismasi(), gecerli = () => j === gz.jeton && inCall;
  setHidden($("gecmis-serit"), true);
  put($("sohbet-bos-yazi"), ghost
    ? "Henüz mesaj yok. Yazdıkların, gönderdiğin görseller ve dosyalar yalnızca bu görüşmedekilere gider; kimse kaydetmez."
    : room?.ekip ? "Henüz mesaj yok. Yazdıklarını, görüşmede olsun olmasın ekipteki herkes görür; dosyalar ve görseller yalnızca bu görüşmedekilere gider."
    : "Henüz mesaj yok. Yazdıkların, gönderdiğin görseller ve dosyalar yalnızca bu görüşmedekilere gider; sunucuda saklanmaz. Sohbet geçmişini açmış olanların kendi cihazında kalır.");
  if (ghost) return; // Ghost sohbeti asla kaydedilmez
  a.ayikla((m) => m.canli);
  try { await (y ? sohbet.yazismaSayfa(a, y, gecerli) : eskiSayfa(a, null, null, gecerli)); } catch {}
  if (!gecerli()) return;
  const eski = a.s.some((k) => !k.m.canli);
  setHidden($("gecmis-serit"), !eski && !gz.ayar.acik);
  put($("gecmis-serit-yazi"), gz.ayar.acik ? "Sohbet bu cihaza kaydediliyor" : "Önceki mesajlar gösteriliyor");
  ui.sohbetBos.hidden = a.s.length > 0;
  a.asagi();
  if (y) sohbet.tikle(a, y);
}

async function buSohbetiSil() {
  if (!(await onayla("Bu sohbetin geçmişi silinsin mi?", "Bu konuşmanın bu cihazdaki kayıtlı mesajları ve dosya kopyaları silinir. Geri alınamaz; karşıdakilerin kayıtlarını etkilemez.", "Sil"))) return;
  try {
    await invoke("gecmis_sil", { id: null });
    gz.jeton++;
    chat.akis.ayikla((m) => m.canli);
    ui.sohbetBos.hidden = chat.akis.s.length > 0;
    toast("Sohbet geçmişi silindi.");
  } catch (e) { toast(String(e), "warn"); }
}

// ── Geçmiş penceresi ─────────────────────────────────────────
const gecmisBirak = () => sohbet.bosalt(gz.akis);

async function gecmisListe() {
  gz.acik = null;
  gecmisBirak();
  setHidden($("gp-konusma"), true);
  setHidden($("gp-geri"), true);
  $("gp-baslik").removeAttribute("translate");
  put($("gp-baslik"), "Sohbet geçmişi");
  let l = [];
  try { l = await invoke("gecmis_liste"); } catch (e) { toast(String(e), "warn"); }
  $("gp-liste").replaceChildren(...l.map((o) => {
    const b = el("button", "gp-satir"), ad = el("b", "", o.ad || t("Bağlantı kodu görüşmeleri"));
    b.type = "button";
    ad.setAttribute("translate", "no");
    b.append(ad, el("time", "", o.son ? gunAdi(o.son) : ""), el("small", "", [tx(gecmisTur(o)), t("{0} mesaj", o.adet), fmtSize(o.boyut)].join(" · ")));
    b.addEventListener("click", () => gecmisAc(o));
    return b;
  }));
  setHidden($("gp-liste"), !l.length);
  setHidden($("gp-bos"), !!l.length);
  setHidden($("gp-temizle"), !l.length);
}

async function gecmisAc(o) {
  gz.acik = o.id;
  gz.akis.temizle();
  $("gp-baslik").setAttribute("translate", "no");
  putRaw($("gp-baslik"), o.ad || t("Bağlantı kodu görüşmeleri"));
  for (const x of ["gp-liste", "gp-bos", "gp-temizle"]) setHidden($(x), true);
  for (const x of ["gp-konusma", "gp-geri"]) setHidden($(x), false);
  try { await eskiSayfa(gz.akis, o.id, null, () => gz.acik === o.id); } catch (e) { toast(String(e), "warn"); }
  gz.akis.asagi();
}

/** Sohbet geçmişinin ayrı ayrı açılıp kapanan görüşme türleri */
const GECMIS_TURLER = ["oda", "ekip", "hat", "kod"];

async function gecmisBoyutYaz() {
  try {
    const d = await invoke("veri_durum");
    gz.ayar = d.gecmis;
    $("gecmis-acik").checked = d.gecmis.acik;
    $("gecmis-dosya").checked = d.gecmis.dosyalar;
    $("gecmis-sure").value = String(d.gecmis.gun);
    for (const k of GECMIS_TURLER) $("gecmis-" + k).checked = d.gecmis[k];
    for (const x of ["gecmis-dosya", "gecmis-sure", ...GECMIS_TURLER.map((k) => "gecmis-" + k)]) $(x).disabled = !d.gecmis.acik;
    put($("gecmis-ac").lastElementChild, d.gecmis_boyut ? t("Geçmişi aç ({0})", fmtSize(d.gecmis_boyut)) : t("Geçmişi aç"));
    $("gecmis-ac").disabled = !d.gecmis_boyut;
    gz.boyut = d.gecmis_boyut;
    putRaw($("veri-yol"), d.yol);
    return d;
  } catch { return null; }
}

async function gecmisAyarla() {
  const yeni = { acik: $("gecmis-acik").checked, dosyalar: $("gecmis-dosya").checked, gun: Number($("gecmis-sure").value) };
  for (const k of GECMIS_TURLER) yeni[k] = $("gecmis-" + k).checked;
  const eski = gz.ayar.gun;
  if (gz.boyut && yeni.gun && (!eski || yeni.gun < eski)
    && !(await onayla("Eski mesajlar silinsin mi?", t("{0} günden eski kayıtlı mesajlar ve dosyaları şimdi silinir. Geri alınamaz.", yeni.gun), "Sil"))) yeni.gun = eski;
  try { await invoke("gecmis_ayar", { ayar: yeni }); } catch (e) { toast(String(e), "warn"); }
  await gecmisBoyutYaz();
}

// ── Dışa / içe aktarma ───────────────────────────────────────
async function disaAktar() {
  const a = $("da-parola").value, b = $("da-parola2").value;
  if ([...a].length < 8) return alanHata("da-hata", "Parola en az 8 karakter olmalı");
  if (a !== b) return alanHata("da-hata", "Parolalar aynı değil");
  alanHata("da-hata", "");
  const dugme = $("da-kaydet");
  dugme.disabled = true;
  dugme.classList.add("loading");
  try {
    const yol = await invoke("veri_disa_aktar", { parola: a, sohbet: $("da-sohbet").checked && gz.saklanan });
    if (yol) {
      $("disa").close();
      toast("Yedek kaydedildi. Parolayı unutma: onsuz açılamaz.");
    }
  } catch (e) { alanHata("da-hata", String(e)); }
  dugme.disabled = false;
  dugme.classList.remove("loading");
}

async function iceSec() {
  let ad;
  try { ad = await invoke("veri_sec"); } catch (e) { return toast(String(e), "warn"); }
  if (!ad) return;
  putRaw($("ia-dosya"), ad);
  alanHata("ia-hata", "");
  $("ia-parola").value = "";
  $("ice").showModal();
  $("ia-parola").focus();
}

async function iceAktar() {
  const dugme = $("ia-al");
  if (dugme.disabled) return;
  alanHata("ia-hata", "");
  dugme.disabled = true;
  dugme.classList.add("loading");
  try {
    await invoke("veri_ice_aktar", { parola: $("ia-parola").value });
    toast("Bilgilerin geldi, GOS yeniden başlıyor…"); // buradan sonra uygulama kapanır
  } catch (e) {
    alanHata("ia-hata", String(e));
    dugme.disabled = false;
    dugme.classList.remove("loading");
    $("ia-parola").focus();
  }
}

// ── Varlığını Yok Et ─────────────────────────────────────────
const yokSozu = () => t("YOK ET");
const yokYazildi = () => $("yo-soz").value.trim().toLocaleUpperCase(i18n.locale()) === yokSozu();

function yokAc() {
  $("yo-soz").value = "";
  $("yo-soz").placeholder = yokSozu();
  put($("yo-soz-ad"), t("Onaylamak için {0} yaz", yokSozu()));
  alanHata("yo-hata", "");
  setHidden($("yo-ghost"), !(ghost && ek.d.ekipler.length));
  $("yo-et").disabled = true;
  $("yoket").showModal();
}

async function yokEt() {
  if (!yokYazildi()) return;
  const b = $("yo-et");
  b.disabled = true;
  b.classList.add("loading");
  put(b.lastElementChild, "Yok ediliyor");
  try { await invoke("veri_yok_et", { modeller: $("yo-model").checked, inenler: $("yo-inen").checked }); } catch (e) {
    alanHata("yo-hata", String(e));
    b.disabled = false;
    b.classList.remove("loading");
    put(b.lastElementChild, "Varlığımı yok et");
  }
}

async function veriBasla() {
  gz.akis = new sohbet.Akis($("gp-liste-mesaj"), {
    kaydir: $("gp-mesajlar"),
    gun: () => true,
    kaynak: (m) => (m.kopya ? { tur: "gecmis", kim: m.kopya } : null),
    foto: (m) => sohbet.yazanFotosu(gz.hedef, m),
    tepki: () => null,
    dosya: (m, a) => saklananDosya(m, a.urls),
  });
  for (const d of document.querySelectorAll("dialog")) pencereKur(d);
  $("g-ayar").addEventListener("click", () => { gecmisBoyutYaz(); $("uyg-ayar").showModal(); });
  for (const x of ["gecmis-acik", "gecmis-dosya", "gecmis-sure", ...GECMIS_TURLER.map((k) => "gecmis-" + k)]) $(x).addEventListener("change", gecmisAyarla);
  $("gecmis-ac").addEventListener("click", () => { gecmisListe(); $("gecmis").showModal(); });
  $("gecmis").addEventListener("close", () => { gz.acik = null; gecmisBirak(); gecmisBoyutYaz(); });
  $("gp-geri").addEventListener("click", gecmisListe);
  $("gp-sil").addEventListener("click", async () => {
    const id = gz.acik;
    if (!(await onayla("Bu sohbetin geçmişi silinsin mi?", "Bu konuşmanın bu cihazdaki kayıtlı mesajları ve dosya kopyaları silinir. Geri alınamaz; karşıdakilerin kayıtlarını etkilemez.", "Sil"))) return;
    try { await invoke("gecmis_sil", { id }); toast("Sohbet geçmişi silindi."); } catch (e) { toast(String(e), "warn"); }
    gecmisListe();
  });
  const temizle = async (yalniz_dosyalar) => {
    const tamam = yalniz_dosyalar
      ? await onayla("Saklanan dosyalar silinsin mi?", "Geçmişteki bütün dosya ve görsel kopyaları silinir, mesajlar kalır. İndirilenler klasöründeki dosyalara dokunulmaz.", "Sil")
      : await onayla("Bütün sohbet geçmişi silinsin mi?", "Bütün konuşmaların kayıtlı mesajları ve dosya kopyaları bu cihazdan silinir. Geri alınamaz.", "Tümünü sil");
    if (!tamam) return;
    try { await invoke("gecmis_temizle", { yalnizDosyalar: yalniz_dosyalar }); toast(yalniz_dosyalar ? "Saklanan dosyalar silindi." : "Sohbet geçmişi silindi."); } catch (e) { toast(String(e), "warn"); }
    gecmisListe();
  };
  $("gp-dosya-sil").addEventListener("click", () => temizle(true));
  $("gp-hepsi-sil").addEventListener("click", () => temizle(false));
  $("gecmis-serit-sil").addEventListener("click", buSohbetiSil);

  $("veri-disa").addEventListener("click", async () => {
    gz.saklanan = !!gz.boyut || (await invoke("cikartmalarim").catch(() => [])).length > 0;
    for (const x of ["da-parola", "da-parola2"]) $(x).value = "";
    alanHata("da-hata", "");
    setHidden($("da-sohbet-satir"), !gz.saklanan);
    $("disa").showModal();
    $("da-parola").focus();
  });
  $("da-kaydet").addEventListener("click", disaAktar);
  $("da-parola2").addEventListener("keydown", (e) => { if (e.key === "Enter" && !$("da-kaydet").disabled) disaAktar(); });
  $("veri-ice").addEventListener("click", iceSec);
  $("ia-al").addEventListener("click", iceAktar);
  $("ia-parola").addEventListener("keydown", (e) => { if (e.key === "Enter") iceAktar(); });
  $("veri-yok").addEventListener("click", yokAc);
  $("yo-soz").addEventListener("input", () => { $("yo-et").disabled = !yokYazildi(); });
  $("yo-et").addEventListener("click", yokEt);
  document.addEventListener("dil", gecmisBoyutYaz);
  const d = await gecmisBoyutYaz();
  if (d && d.uyari) onayla("Verilerin", d.uyari, "Tamam", "bilgi");
}
