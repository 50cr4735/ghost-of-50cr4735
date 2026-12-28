// Rehber: kişiler istenen adla kaydedilir, tek tıkla aranır ya da mesaj atılır (yazışma penceresi: sohbet.js).
// `ekip_durum`daki `hat` bölümünden çizilir; hat.js'teki `hatCiz` çağırır.
"use strict";

const rh = {
  cizilen: "",
  kp: null, // düzenlenen kişi (kişi penceresi)
};

/** Rehberdeki adı; kayıtlı değilse null. */
function kisiAdi(no) {
  const k = hat.d && hat.d.kisiler.find((x) => x.no === no);
  return k ? k.ad : null;
}

/** Listede gösterilecekler: okunmamışı olanlar, sonra rehber (ada göre), sonra rehberde olmayan yazışmalar. */
function rehberListe(d) {
  const yazisma = new Map(d.sohbetler.map((s) => [s.no, s]));
  const kisiler = d.kisiler.map((k) => ({ no: k.no, ad: k.ad, kayitli: true, s: yazisma.get(k.no) }));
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
  const mesaj = iconBtn("i-chat", "Mesaj gönder", () => sohbet.yazismaAc({ tur: "hat", kim: x.no }));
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

function rehberBasla() {
  $("rehber-ekle").addEventListener("click", () => {
    const h = $("hat-hedef").value.trim();
    kisiPencere(h ? { no: h, ad: "" } : null, false);
  });
  $("kp-form").addEventListener("submit", kisiKaydet);
  $("kp-sil").addEventListener("click", kisiSil);
  for (const id of ["kp-ad", "kp-no"]) $(id).addEventListener("input", () => alanHata("kp-hata", ""));
  document.addEventListener("dil", () => { rh.cizilen = ""; if (hat.d) rehberCiz(hat.d); });
}
