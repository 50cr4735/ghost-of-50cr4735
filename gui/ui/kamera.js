"use strict";
// Görüntülü görüşme penceresi (gui/src/kamera.rs). Görüşmedeki herkes bir kutudur: kamerası açıksa görüntüsü, değilse
// görseli. Kareler arka uçtan H.264 olarak gelir, WebCodecs ile çözülür ve gecikmesin diye tampon tutulmadan gösterilir.
// Linux'ta kareleri arka uç çözüp kutulara çizer (gui/src/duvar.rs): sayfa ona yalnızca kutuların yerini bildirir.

const { invoke } = window.__TAURI__.core;
const win = window.__TAURI__.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);
const ANDROID = !!window.GOS_ANDROID;
const { ac: AC, ghost: GHOST, yerel: YEREL } = window.GOS_KAMERA || {};
if (ANDROID) document.documentElement.classList.add("android");
if (YEREL) document.documentElement.classList.add("yerel");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const simge = (el, ad) => el.querySelector("use").setAttribute("href", "#" + ad);

let durum = null; // arka ucun son yanıtı
let surer = true;

// ── Görüntü çözme ────────────────────────────────────────────

/** Anahtar karedeki SPS'ten çözücü kimliği: avc1.PPCCLL (profil, kısıtlar, seviye) */
function kimlik(d) {
  for (let i = 0; i + 6 < d.length; i++) {
    if (d[i] === 0 && d[i + 1] === 0 && d[i + 2] === 1) {
      if ((d[i + 3] & 31) === 7) return "avc1." + [d[i + 4], d[i + 5], d[i + 6]].map((b) => b.toString(16).padStart(2, "0")).join("");
      i += 2;
    }
  }
  return null;
}

/** Bir kişinin görüntüsü: çözücü ve onu gösteren öğe */
class Goruntu {
  constructor(id, kutu) {
    this.id = id;
    this.kutu = kutu;
    this.bekle = true; // anahtar kare bekleniyor
    this.istendi = 0; // son istendiği an
    this.geride = 0; // çözücüde çok kare birikmeye başladığı an
    this.hatalar = [];
    this.boyut = [0, 0];
    if (window.MediaStreamTrackGenerator) {
      const uretec = new MediaStreamTrackGenerator({ kind: "video" });
      this.iz = uretec.writable.getWriter();
      this.oge = document.createElement("video");
      Object.assign(this.oge, { muted: true, autoplay: true, playsInline: true, disablePictureInPicture: true, srcObject: new MediaStream([uretec]) });
    } else {
      this.oge = document.createElement("canvas");
      this.cizim = this.oge.getContext("2d", { alpha: false, desynchronized: true });
    }
    kutu.prepend(this.oge);
    this.yeniCozucu();
  }

  yeniCozucu() {
    if (this.dec && this.dec.state !== "closed") try { this.dec.close(); } catch {}
    this.dec = new VideoDecoder({ output: (f) => this.goster(f), error: () => this.hata() });
    this.codec = "";
  }

  hata() {
    const simdi = performance.now();
    this.hatalar = this.hatalar.filter((t) => simdi - t < 20000).concat(simdi);
    this.anahtarIste(true);
  }

  /** Görüntü anahtar kareden yeniden başlar. */
  anahtarIste(yeni) {
    this.bekle = true;
    this.istendi = performance.now();
    if (yeni) this.yeniCozucu();
    invoke("kamera_anahtar", { id: this.id }).catch(() => {});
  }

  async kare(data, anahtar, ts) {
    // Bazı ekran kartları her karenin önüne ayırıcı birim (AUD) koyar. Çözmek için gerekmez, kimi çözücü ise görüntünün
    // boyutunu yalnızca SPS en öndeyse okuyor (görüntü yeşil kalıyordu): atılır.
    if (!data[0] && !data[1] && !data[2] && data[3] === 1 && (data[4] & 31) === 9 && data[6] === 0 && data[7] === 0) data = data.subarray(6);
    if (anahtar) {
      const c = kimlik(data);
      if (c && (c !== this.codec || this.dec.state !== "configured")) {
        if (this.dec.state === "closed") this.yeniCozucu();
        // Ekran kartı bu görüntüyü çözemediyse işlemciyle (telefonlarda öylesi yok: yine donanımla)
        const yollar = [this.hatalar.length > 1 ? "prefer-software" : "prefer-hardware", "no-preference"];
        for (const hardwareAcceleration of yollar) {
          const cfg = { codec: c, optimizeForLatency: true, hardwareAcceleration };
          const { supported } = await VideoDecoder.isConfigSupported(cfg).catch(() => ({}));
          if (this.bitti) return; // beklerken kamerasını kapattı
          if (!supported) continue;
          this.dec.configure(cfg);
          this.codec = c;
          break;
        }
      }
      if (this.codec) this.bekle = false;
    }
    if (this.bekle) {
      // İlk kareler kutusu yokken geldiyse ya da istenen anahtar kare gelmediyse
      if (performance.now() - this.istendi > 1000) this.anahtarIste(false);
      return;
    }
    // Yetişilemiyorsa birikenler atlanır, yeni bir anahtar kareden ve daha küçük bir görüntüyle sürer. Sayfa bir an
    // donunca da kareler topluca gelir: çözücüye onları eritecek süre tanınır.
    if (this.dec.decodeQueueSize <= 20) this.geride = 0;
    else if (!this.geride) this.geride = performance.now();
    else if (!anahtar && performance.now() - this.geride > 700) {
      this.geride = 0;
      invoke("kamera_yetmiyor", { id: this.id }).catch(() => {});
      return this.anahtarIste(false);
    }
    try {
      this.dec.decode(new EncodedVideoChunk({ type: anahtar ? "key" : "delta", timestamp: ts * 1000, data }));
    } catch {
      this.hata();
    }
  }

  goster(f) {
    const { displayWidth: en, displayHeight: boy } = f;
    if (en !== this.boyut[0] || boy !== this.boyut[1]) {
      this.boyut = [en, boy];
      if (this.cizim) [this.oge.width, this.oge.height] = this.boyut;
      sigdir();
    }
    if (this.iz) this.iz.write(f).catch(() => f.close());
    else {
      this.cizim.drawImage(f, 0, 0, en, boy);
      f.close();
    }
    if (!this.canli) {
      this.canli = true;
      this.kutu.classList.add("canli");
      sigdir();
    }
  }

  kapat() {
    this.bitti = true;
    if (this.dec.state !== "closed") try { this.dec.close(); } catch {}
    if (this.iz) this.iz.close().catch(() => {});
    this.oge.srcObject = null;
    this.oge.remove();
    this.kutu.classList.remove("canli", "doldur");
  }
}

/** Linux: görüntüsünü arka ucun çizdiği kişi */
class YerelGoruntu {
  constructor(kutu, boyut) {
    this.kutu = kutu;
    this.boyut = boyut;
    this.canli = true;
    kutu.classList.add("canli");
  }
  kapat() { this.kutu.classList.remove("canli", "doldur"); }
}

function yerelGuncelle(k, boyut) {
  const [en, boy] = boyut || [0, 0];
  const eski = k.goruntu ? k.goruntu.boyut : [0, 0];
  if (en === eski[0] && boy === eski[1]) return;
  if (k.goruntu) k.goruntu.kapat();
  k.goruntu = en ? new YerelGoruntu(k.li, [en, boy]) : null;
}

/** Linux: kutuların ve görüntülerin üstüne gelen yazıların, düğmelerin yeri ve köşe yuvarlaklığı arka uca bildirilir. */
let bildirilen = "";
function yerelBildir() {
  if (!YEREL) return;
  const alan = (el) => {
    const { x, y, width: en, height: boy } = el.getBoundingClientRect();
    return [x, y, en, boy, Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, en / 2, boy / 2)];
  };
  const tek = $("sahne").classList.contains("tek"), gorunur = !document.body.classList.contains("gizli");
  const yerler = [], ustler = [];
  for (const li of $("sahne").children) {
    const k = [...kutular.values()].find((x) => x.li === li);
    const [x, y, en, boy, yaricap] = alan(li), c = li.classList, kose = c.contains("kose");
    yerler.push({ id: k.id, x, y, en, boy, yaricap, kose, doldur: c.contains("doldur"), ayna: c.contains("ayna"), halka: c.contains("konusuyor") && (kose || !tek) });
    // Köşedeki kutunun görüntüsü yoksa kendisi büyük görüntünün üstüne gelir
    if (kose ? !c.contains("canli") : gorunur || !tek) ustler.push(alan(kose ? li : k.ad));
  }
  for (const el of [...(gorunur ? [$("denetim"), $("sure")] : []), $("durum-yazi"), $("bildirim")]) if (el.getClientRects().length) ustler.push(alan(el));
  if ($("soru").open) ustler.push([0, 0, innerWidth, innerHeight, 0]);
  const yeni = JSON.stringify([yerler, ustler]);
  if (yeni === bildirilen) return;
  bildirilen = yeni;
  invoke("kamera_yerler", { yerler, ustler }).catch(() => { bildirilen = ""; });
}

async function kareler() {
  while (surer) {
    let b;
    try {
      b = new Uint8Array(await invoke("kamera_kare"));
    } catch {
      await sleep(300);
      continue;
    }
    const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
    for (let i = 0; i + 17 <= b.length;) {
      const kim = Array.from(b.subarray(i, i + 8), (x) => x.toString(16).padStart(2, "0")).join("");
      const n = dv.getUint32(i + 8);
      const k = kutular.get(kim);
      if (k) {
        k.goruntu ||= new Goruntu(kim, k.li);
        // Birinin görüntüsündeki hata ötekileri durdurmasın
        await k.goruntu.kare(b.subarray(i + 17, i + 17 + n), b[i + 12] === 1, dv.getUint32(i + 13)).catch(() => {});
      }
      i += 17 + n;
    }
  }
}

// ── Kutular ──────────────────────────────────────────────────

/** kimlik → { li, goruntu, … }; kendi görüntümüz de buradadır */
const kutular = new Map();
let buyukBen = false; // tek kişiyle: kendi görüntümüz büyük, karşınınki köşede

function renk(ad) {
  let h = 0;
  for (const c of ad) h = (h * 31 + c.codePointAt(0)) >>> 0;
  return h % 360;
}

function kutuYap(id) {
  const li = document.createElement("div");
  li.className = "kutu";
  const yok = document.createElement("div"); yok.className = "yok";
  const av = document.createElement("div"); av.className = "av"; av.setAttribute("translate", "no");
  const not = document.createElement("small");
  yok.append(av, not);
  const ad = document.createElement("div"); ad.className = "ad"; ad.setAttribute("translate", "no");
  li.append(yok, ad);
  li.addEventListener("click", () => {
    if (!li.classList.contains("kose")) return;
    buyukBen = !buyukBen;
    yerlestir();
  });
  const k = { id, li, av, not, ad, goruntu: null, gorsel: null, url: null, konustu: -1e9, istek: "", isteZaman: 0 };
  kutular.set(id, k);
  return k;
}

function kutuSil(k) {
  if (k.goruntu) k.goruntu.kapat();
  if (k.url) URL.revokeObjectURL(k.url);
  clearTimeout(k.isteZaman);
  k.li.remove();
  kutular.delete(k.id);
}

const yaz = (el, metin) => { if (el.textContent !== metin) el.textContent = metin; };

/** `kisi` arka uçtan gelir; kendimiz için { ben: true, … } */
function kutuGuncelle(kisi) {
  const k = kutular.get(kisi.id) || kutuYap(kisi.id);
  k.ben = !!kisi.ben;
  yaz(k.ad, kisi.ad);
  k.li.classList.toggle("ben", k.ben);
  k.li.classList.toggle("ayna", k.ben && durum.ayna);
  // Çerçeve hecelerin arasında sönüp yanmasın
  const simdi = performance.now();
  if (kisi.seviye > 0.02 && !kisi.sessiz) k.konustu = simdi;
  k.li.classList.toggle("konusuyor", simdi - k.konustu < 500);
  if (YEREL) yerelGuncelle(k, kisi.kamera ? kisi.yerel : null);
  else if (!kisi.kamera && k.goruntu) {
    k.goruntu.kapat();
    k.goruntu = null;
  }
  i18n.yaz(k.not, kisi.kamera ? (kisi.dogrudan === false ? "Doğrudan bağlantı kurulamadığı için görüntüsü gelemiyor; sesi geliyor." : "Görüntü bekleniyor…") : kisi.bagli === false ? "Bağlanıyor…" : "Kamerası kapalı");
  k.av.style.setProperty("--h", renk(kisi.ad));
  if (!k.av.querySelector("img")) yaz(k.av, i18n.basHarf(kisi.ad));
  if (kisi.gorsel && kisi.gorsel !== k.gorsel) {
    k.gorsel = kisi.gorsel;
    invoke("kisi_gorsel", { id: kisi.id }).then((b) => {
      const img = new Image();
      const url = URL.createObjectURL(new Blob([b], { type: "image/webp" }));
      img.alt = "";
      img.onload = () => { k.av.replaceChildren(img); if (k.url) URL.revokeObjectURL(k.url); k.url = url; };
      img.src = url;
    }).catch(() => { k.gorsel = null; });
  }
  return k;
}

/** Kimin kutusu nerede: tek kişiyle biri büyük biri köşede, kalabalıkta ızgara */
let dizilis = "";
function yerlestir() {
  const oteki = [...kutular.values()].filter((k) => !k.ben);
  const ben = [...kutular.values()].find((k) => k.ben);
  const tek = oteki.length <= 1;
  let sira = [...oteki, ...(ben ? [ben] : [])];
  let kose = null;
  if (tek && oteki.length && ben) {
    kose = buyukBen ? oteki[0] : ben;
    sira = sira.filter((k) => k !== kose);
  }
  const s = $("sahne");
  const imza = [sira.map((k) => k.id), kose && kose.id, tek].join("|");
  if (imza !== dizilis) {
    dizilis = imza;
    s.classList.toggle("tek", tek);
    for (const k of kutular.values()) k.li.classList.toggle("kose", k === kose);
    s.append(...sira.map((k) => k.li), ...(kose ? [kose.li] : []));
    for (const k of kutular.values()) if (k.goruntu && k.goruntu.oge && k.goruntu.oge.play) k.goruntu.oge.play().catch(() => {}); // taşınan öğe durur
  }
  sigdir();
}

const BOYLAR = [240, 360, 480, 720, 1080];

/** Kutunun gösterebileceğinden büyük görüntü istenmez: göndereni de hattı da boşuna yormasın. */
function istenenOlcu(k, r) {
  const [gw, gh] = k.goruntu.boyut[0] ? k.goruntu.boyut : [16, 9];
  const [a, b] = [r.width / gw, r.height / gh];
  const olcek = k.li.classList.contains("doldur") ? Math.max(a, b) : Math.min(a, b);
  const gerek = Math.min(gw, gh) * olcek * devicePixelRatio * 0.85; // bu kadar büyütme görünmez
  const kisa = BOYLAR.find((x) => x >= gerek) || 1080, fps = kisa >= 720 ? 60 : 30;
  const yeni = kisa + "p" + fps;
  if (yeni === k.istek) return;
  k.istek = yeni;
  // Pencere boyutlanırken her adımda istenmesin
  clearTimeout(k.isteZaman);
  k.isteZaman = setTimeout(() => invoke("kamera_iste", { id: k.id, kisa, fps }).catch(() => { k.istek = ""; }), 400);
}

/** Izgaranın sütun sayısı (görüntülerin toplam alanı en büyük olsun) ve görüntülerin kutuya yerleşimi */
function sigdir() {
  const s = $("sahne");
  const kirp = s.classList.contains("tek") ? 1.5 : 1.8;
  const oranlar = [...kutular.values()].filter((k) => !k.li.classList.contains("kose")).map((k) => (k.goruntu && k.goruntu.canli ? k.goruntu.boyut[0] / k.goruntu.boyut[1] : 1));
  const n = Math.max(1, oranlar.length);
  const W = s.clientWidth, H = s.clientHeight;
  let en = 1, alan = 0;
  for (let c = 1; c <= n; c++) {
    const w = W / c, h = H / Math.ceil(n / c);
    const a = oranlar.reduce((t, g) => { const o = Math.max(g * h / w, w / h / g); return t + (o < kirp ? w * h : w * h / o); }, 0);
    if (a > alan * 1.02) [en, alan] = [c, a];
  }
  s.style.setProperty("--s", en);
  s.style.setProperty("--r", Math.ceil(n / en));
  for (const k of kutular.values()) {
    if (!k.goruntu || !k.goruntu.canli) continue;
    const [gw, gh] = k.goruntu.boyut;
    if (k.li.classList.contains("kose")) k.li.style.setProperty("--oran", `${gw}/${gh}`);
    const r = k.li.getBoundingClientRect();
    if (!r.width || !r.height || !gw) continue;
    // Kenarlardan biraz kırpılarak kutuyu dolduruyorsa doldurur, değilse (dik telefon, yatay pencere) tamamı görünür.
    const o = (gw / gh) / (r.width / r.height);
    k.li.classList.toggle("doldur", Math.max(o, 1 / o) < kirp);
    istenenOlcu(k, r);
  }
  yerelBildir();
}
addEventListener("resize", sigdir);

// ── Durum ────────────────────────────────────────────────────

const sureYaz = (ms) => {
  const s = Math.floor(ms / 1000), p = (x) => String(x).padStart(2, "0");
  return (s >= 3600 ? Math.floor(s / 3600) + ":" : "") + p(Math.floor(s / 60) % 60) + ":" + p(s % 60);
};

let sonHata = null;
let cozulemez = false;
const COZUCU_YOK = "Bu bilgisayarda H.264 çözücü yok. GStreamer'ın libav eklentisini (gstreamer1.0-libav) kurup GOS'u yeniden aç.";
function ciz(d) {
  durum = d;
  const kisiler = d.kisiler.map((k) => ({ ...k }));
  if (d.kamera) kisiler.push({ id: d.ben, ad: t("Sen"), ben: true, kamera: true, seviye: d.seviye, sessiz: d.sessiz, yerel: d.yerel });
  const var_ = new Set(kisiler.map((k) => k.id));
  for (const k of [...kutular.values()]) if (!var_.has(k.id)) kutuSil(k);
  for (const k of kisiler) kutuGuncelle(k);
  yerlestir();

  const yazi = d.kisiler.length ? "" : d.araniyor ? "Aranıyor…" : "Karşı taraf bekleniyor…";
  $("durum").hidden = !yazi;
  if (yazi) i18n.yaz($("durum-yazi"), yazi);
  $("sure").hidden = !d.sure_ms;
  if (d.sure_ms) yaz($("sure"), sureYaz(d.sure_ms));

  $("mik").setAttribute("aria-pressed", String(d.sessiz));
  simge($("mik"), d.sessiz ? "i-mic-off" : "i-mic");
  $("mik").title = d.sessiz ? "Mikrofonu aç (M)" : "Mikrofonu sustur (M)";
  $("kam").setAttribute("aria-pressed", String(!d.kamera));
  $("kam").disabled = d.aciliyor;
  simge($("kam"), d.kamera ? "i-video" : "i-video-off");
  $("kam").title = d.kamera ? "Kamerayı kapat (V)" : "Kamerayı aç (V)";
  $("cevir").hidden = !d.kamera || liste.length < 2;
  if (d.hata && d.hata !== sonHata) bildir(d.hata, true);
  sonHata = d.hata;
  if (d.cozulemez && !cozulemez) bildir(COZUCU_YOK, true);
  cozulemez = d.cozulemez;
  if (!goruntuVar()) uyandir();
  yerelBildir();
}

const goruntuVar = () => [...kutular.values()].some((k) => k.goruntu && k.goruntu.canli);

async function durumDongusu() {
  let imza = null;
  while (surer) {
    try {
      const d = await invoke("kamera_durum", { imza });
      if (!d.aktif) { surer = false; break; } // görüşme bitti: pencereyi arka uç kapatır
      imza = d.imza;
      ciz(d);
      if (document.hidden) await sleep(1000);
    } catch {
      await sleep(1000);
    }
  }
}

let bildirimZaman = 0;
function bildir(metin, uyari = false) {
  const b = $("bildirim");
  i18n.yaz(b, metin);
  b.classList.toggle("uyari", uyari);
  b.hidden = false;
  clearTimeout(bildirimZaman);
  bildirimZaman = setTimeout(() => { b.hidden = true; yerelBildir(); }, uyari ? 7000 : 2500);
  yerelBildir();
}

/** Bir şey sorar; onaylandıysa `true` */
async function sor(baslik, metin, evet) {
  const s = $("soru");
  if (s.open) return false;
  i18n.yaz($("soru-baslik"), baslik);
  i18n.yaz($("soru-metin"), metin);
  i18n.yaz($("soru-evet"), evet);
  s.returnValue = "";
  s.showModal();
  yerelBildir();
  await new Promise((r) => s.addEventListener("close", r, { once: true }));
  yerelBildir();
  return s.returnValue === "evet";
}

// ── Kamera ───────────────────────────────────────────────────

let liste = [];
let onay = !GHOST; // Ghost'ta kamera açılmadan bir kez sorulur

async function kameraAc(kamera = null) {
  onay ||= await sor("Kameran açılsın mı?", "Ghost modunda adresin gizli kalır ama kamera açılınca yüzün ve bulunduğun yer görünür. Ses değiştirici görüntüyü gizlemez.", "Kamerayı aç");
  if (!onay) return;
  $("kam").disabled = true;
  try {
    await invoke("kamera_ac", { acik: true, kamera });
    liste = await invoke("kamera_listesi");
    if (kamera && !GHOST && !ANDROID) invoke("veri_yaz", { ad: "kamera", deger: kamera }).catch(() => {});
  } catch (e) {
    sonHata = String(e);
    bildir(sonHata, true);
  }
  $("kam").disabled = false;
  if (durum) ciz(durum);
}

function kameraDegistir() {
  if (!durum || durum.aciliyor) return;
  if (!durum.kamera) return kameraAc();
  invoke("kamera_ac", { acik: false, kamera: null }).catch(() => {});
}

async function sonrakiKamera() {
  if (liste.length < 2 || !durum || durum.aciliyor) return;
  const i = Math.max(0, liste.findIndex((k) => k.id === durum.secili));
  const k = liste[(i + 1) % liste.length];
  $("cevir").disabled = true;
  await kameraAc(k.id);
  $("cevir").disabled = false;
  if (!ANDROID) bildir(k.ad);
}

function mikDegistir() {
  if (durum) invoke("sustur", { sessiz: !durum.sessiz }).catch(() => {});
}

// ── Denetimler ───────────────────────────────────────────────

let gizleZaman = 0;
function gizle(g) {
  if (document.body.classList.toggle("gizli", g) !== oncekiGizli) sigdir(); // boşalan yer görüntülere kalır
  oncekiGizli = g;
}
let oncekiGizli = false;
function uyandir() {
  gizle(false);
  clearTimeout(gizleZaman);
  gizleZaman = setTimeout(() => {
    if (goruntuVar() && (dokunus || !$("denetim").matches(":hover")) && !$("soru").open) gizle(true);
  }, 3500);
}
// Dokunmatik ekranda gizli düğmeler parmağın altında belirip basılmasın: gizliyken dokunuş bitince uyanılır. ":hover" da
// dokunmada sayılmaz, son dokunulan düğmede takılı kalır.
let dokunus = ANDROID;
for (const o of ["pointerdown", "pointermove"]) document.addEventListener(o, (e) => {
  dokunus = e.pointerType === "touch";
  if (dokunus && !oncekiGizli) uyandir();
}, true);
document.addEventListener("mousemove", () => { if (!dokunus) uyandir(); });
for (const o of ["click", "keydown"]) document.addEventListener(o, uyandir);

async function tamEkran() {
  if (ANDROID) return;
  const tam = !(await win.isFullscreen());
  await win.setFullscreen(tam);
  simge($("tam"), tam ? "i-unfull" : "i-full");
  $("tam").title = tam ? "Tam ekrandan çık (Esc)" : "Tam ekran (F ya da çift tıkla)";
}

$("mik").addEventListener("click", mikDegistir);
$("kam").addEventListener("click", kameraDegistir);
$("cevir").addEventListener("click", sonrakiKamera);
$("tam").addEventListener("click", tamEkran);
$("yazis").addEventListener("click", () => {
  window.__TAURI__.event.emitTo("main", "sohbet-ac").catch(() => {});
  invoke("kamera_kapat").catch(() => {});
});
$("bitir").addEventListener("click", () => { $("bitir").disabled = true; invoke("bitir").catch(() => { $("bitir").disabled = false; }); });
$("sahne").addEventListener("dblclick", (e) => { if (!e.target.closest(".kose")) tamEkran(); });
document.addEventListener("contextmenu", (e) => e.preventDefault());

// Ekran görüntüsü / kayıt kısayolu: pencere öndeyken sistemden gelmeyen tuşları pencere bildirir (gui/src/anlik.rs).
let kisayollar = [];
const kisayolTazele = () => invoke("kisayollar").then((k) => { kisayollar = k.filter(Boolean); }).catch(() => {});
kisayolTazele();
addEventListener("focus", kisayolTazele);
document.addEventListener("keydown", async (e) => {
  if (e.repeat) return;
  const mod = (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
  if (kisayollar.some((k) => k.vk === e.keyCode && k.mod === mod)) {
    e.preventDefault();
    return invoke("kisayol_tus", { vk: e.keyCode, degistirici: mod }).catch(() => {});
  }
  if (mod || $("soru").open) return;
  const tus = e.key.toLowerCase();
  if (tus === "m") mikDegistir();
  else if (tus === "v") kameraDegistir();
  else if (tus === "f") tamEkran();
  else if (e.key === "Escape" && !ANDROID && (await win.isFullscreen())) tamEkran();
});

// Pencere görünmüyorken kimsenin görüntüsü istenmez; kendi kameramız sürer. Kısa geçişlerde kesilmesin diye beklenir.
let gizli = false;
let gizliZaman = 0;
document.addEventListener("visibilitychange", () => {
  clearTimeout(gizliZaman);
  const haber = (g) => { gizli = g; invoke("kamera_gizli", { gizli: g }).catch(() => {}); };
  if (document.hidden) gizliZaman = setTimeout(haber, 3000, true);
  else if (gizli) haber(false);
});

(async () => {
  if (!YEREL && typeof VideoDecoder === "undefined") {
    i18n.yaz($("durum-yazi"), ANDROID ? "Telefonundaki Android System WebView görüntü çözmeyi desteklemiyor. Play Store'dan güncelle." : "Bu bilgisayardaki WebView2 sürümü video çözmeyi desteklemiyor. Microsoft Edge WebView2'yi güncelle.");
    return;
  }
  document.title = t("Görüntülü görüşme") + " · Ghost of 50cr4735";
  try {
    await invoke("kamera_basla");
  } catch (e) {
    i18n.yaz($("durum-yazi"), String(e));
    return;
  }
  const dinle = (ad, f) => window.__TAURI__.event.listen(ad, f).catch(() => {});
  dinle("kamera-ac", () => { if (durum && !durum.kamera) kameraAc(); });
  dinle("kamera-izni", async () => { // Android izni artık sormuyor
    if (await sor("Kamera izni kapalı", "Görüntülü konuşmak için kamera izni gerekiyor. Android artık sormuyor: açılacak sayfada İzinler bölümünden kameraya izin ver, sonra yeniden dene.", "Ayarları aç")) invoke("android_ayar", { ne: "uygulama" }).catch(() => {});
  });
  uyandir();
  durumDongusu();
  if (!YEREL) kareler();
  if (AC) kameraAc();
  else liste = await invoke("kamera_listesi").catch(() => []);
})();

addEventListener("beforeunload", () => { surer = false; });
