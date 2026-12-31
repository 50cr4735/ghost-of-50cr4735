// Sohbetlerin ortak yüzü: mesaj listesi (Akis), emoji ve tepkiler, sesli mesaj, çıkartmalar, yazı kutusu (Yazar) ve
// görüşme gerektirmeyen yazışma penceresi (doğrudan mesajlar, ekip sohbeti). Görüşmenin sohbeti app.js'te, geçmiş
// penceresi veri.js'tedir; onların mesajlarını da buradakiler çizer. Arka uç: gui/src/yazisma.rs.
"use strict";

const sohbet = (() => {
  const GORUSME = { tur: "gorusme", kim: "" };
  const ayni = (a, b) => !!a && !!b && a.tur === b.tur && a.kim === b.kim;
  const uyar = (e) => toast(String(e), "warn");

  const betikler = new Map();
  /** Gerekince yüklenen betik (emoji listesi, çıkartma yapma penceresi) */
  function betik(yol) {
    if (!betikler.has(yol)) {
      betikler.set(yol, new Promise((tamam, hata) => {
        const s = document.createElement("script");
        s.src = yol;
        s.onload = tamam;
        s.onerror = () => { betikler.delete(yol); hata(new Error(yol)); };
        document.head.append(s);
      }));
    }
    return betikler.get(yol);
  }

  function simge(ad) {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    s.innerHTML = `<use href="#${ad}"/>`;
    return s;
  }
  function simgeYaz(kap, ad) {
    const u = kap.querySelector("use");
    if (u.getAttribute("href") !== "#" + ad) u.setAttribute("href", "#" + ad);
  }
  function dugme(sinif, ad, baslik, is) {
    const b = el("button", sinif);
    b.type = "button";
    b.title = tx(baslik);
    b.setAttribute("aria-label", b.title);
    b.append(simge(ad));
    if (is) b.addEventListener("click", is);
    return b;
  }

  // ── Bir öğenin yanında açılan küçük kutu ─────────────────────
  let ucan = null;
  function ucanKapat() {
    if (!ucan) return false;
    const u = ucan;
    ucan = null;
    u.kutu.remove();
    if (u.kapaninca) u.kapaninca();
    return true;
  }
  /** `yan`: yanında açılacağı öğe; `saga`: sağ kenarları hizalanır. Dışına basınca, Esc ile ve öğe ekrandan çıkınca kapanır. */
  function ucanAc(ic, yan, { saga = false, sinif = "", kapaninca = null } = {}) {
    ucanKapat();
    const kutu = el("div", "ucan " + sinif);
    kutu.append(ic);
    (yan.closest("dialog") || document.body).append(kutu);
    ucan = { kutu, yan, saga, kapaninca };
    ucanYerles();
    return kutu;
  }
  function ucanYerles() {
    const { kutu, yan, saga } = ucan, y = yan.getBoundingClientRect(), k = kutu.getBoundingClientRect();
    const x = saga ? y.right - k.width : y.left;
    const ust = y.top - k.height - 6;
    kutu.style.left = Math.max(8, Math.min(x, innerWidth - k.width - 8)) + "px";
    kutu.style.top = (ust >= 8 ? ust : Math.max(8, Math.min(y.bottom + 6, innerHeight - k.height - 8))) + "px";
  }
  document.addEventListener("pointerdown", (e) => { if (ucan && !ucan.kutu.contains(e.target)) ucanKapat(); }, true);
  // Yeni mesaj gelince liste kayar: kutu mesajıyla birlikte gider
  document.addEventListener("scroll", (e) => {
    if (!ucan || !e.target.contains(ucan.yan)) return;
    const y = ucan.yan.getBoundingClientRect(), l = e.target === document ? { top: 0, bottom: innerHeight } : e.target.getBoundingClientRect();
    if (!ucan.yan.isConnected || y.bottom < l.top || y.top > l.bottom) ucanKapat(); else ucanYerles();
  }, true);
  addEventListener("resize", () => { if (ucan) ucanYerles(); }); // telefonda emoji ararken klavye açılır
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    if (ucanKapat() || panelKapat()) { e.preventDefault(); e.stopPropagation(); }
  }, true);

  // ── Emoji ────────────────────────────────────────────────────
  const TONLAR = ["", "🏻", "🏼", "🏽", "🏾", "🏿"];
  const HIZLI = ["👍", "❤️", "😂", "😮", "😢", "🙏"];
  const EMOJI = /\p{Regional_Indicator}{2}|[0-9#*]\uFE0F?\u20E3|\p{Extended_Pictographic}(?:\p{Emoji_Modifier}|\uFE0F)?(?:[\u{E0020}-\u{E007E}]+\u{E007F})?(?:\u200D\p{Extended_Pictographic}(?:\p{Emoji_Modifier}|\uFE0F)?)*/gu;
  /** Yazı yalnızca emojiyse (en çok 6) kaç tane; değilse 0 */
  function yalnizEmoji(s) {
    if (s.length > 120) return 0;
    const n = (s.match(EMOJI) || []).length;
    return n <= 6 && !s.replace(EMOJI, "").trim() ? n : 0;
  }
  // "🤝" yalnızca tek başınayken renklenir; el ele tutuşanlarda renklenen kişilerdir
  const tonla = (e, ton) => (ton ? e.replace(/(\p{Emoji_Modifier_Base})\uFE0F?/gu, (x, c) => (c === "🤝" && e !== c ? x : c + TONLAR[ton])) : e);

  /** Yazı tipinde bu emojinin renkli ve tek parça çizimi var mı? (Windows'ta ülke bayrakları iki harf olarak çizilir.) */
  function emojiVar(e) {
    const k = document.createElement("canvas");
    k.width = 64;
    k.height = 24;
    const c = k.getContext("2d", { willReadFrequently: true });
    c.font = '18px "Segoe UI Emoji", "Noto Color Emoji", sans-serif';
    c.textBaseline = "top";
    c.fillText(e, 0, 2);
    const d = c.getImageData(0, 0, 64, 24).data;
    let renkli = false, son = 0;
    for (let i = 0; i < d.length; i += 4) {
      if (d[i + 3] < 60) continue;
      son = Math.max(son, (i / 4) % 64);
      if (Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]) > 30) renkli = true;
    }
    return renkli && son < 34;
  }

  const emj = { kutu: null, sec: null, bolumler: null, sozluk: {}, ton: 0, son: [], arama: 0 };
  async function emojiYukle() {
    await betik("emoji/liste.js");
    if (emj.bolumler) return;
    emj.ton = Number(store.get("emojiTon", 0)) || 0;
    const s = store.get("emojiSon", []);
    emj.son = Array.isArray(s) ? s.filter((e) => typeof e === "string" && yalnizEmoji(e) === 1) : [];
    const surum = {};
    const var_ = (ad, e) => (surum[ad] ??= emojiVar(e));
    let no = 0;
    emj.bolumler = GOS_EMOJI.bolumler.map(([ad, simge, l]) => ({ ad, simge, l: l.split(" ").map((x) => {
      const [, e, ton, s] = /^(.+?)(\+?)(?:@([\d.]+))?$/u.exec(x);
      return { e, ton: !!ton, s, no: no++ };
    }).filter((x) => {
      if (/^\p{Regional_Indicator}/u.test(x.e)) return var_("ulke", "🇹🇷");
      if (/\u{E007F}/u.test(x.e)) return var_("bolge", x.e);
      return !x.s || var_(x.s, x.e);
    }) }));
  }

  const duzle = (s) => s.toLocaleLowerCase(i18n.locale()).normalize("NFD").replace(/\p{M}/gu, "").replaceAll("ı", "i").replaceAll("ß", "ss");
  /** Aranan sözcüklerle başlayan adlar ve sözcükler; adı uyanlar önce */
  async function emojiAra(soru) {
    const dil = i18n.lang;
    await betik(`emoji/${dil}.js`);
    const adlar = (emj.sozluk[dil] ??= GOS_EMOJI.ad[dil].map((s) => " " + duzle(s).replace(/[|:,()-]+/g, " ")));
    const bas = dil === "zh" ? "" : " ";
    const q = duzle(soru).split(/\s+/).filter(Boolean).map((x) => bas + x);
    if (!q.length) return null;
    const l = [];
    for (const b of emj.bolumler) for (const x of b.l) {
      const s = adlar[x.no];
      if (q.every((k) => s.includes(k))) l.push([s.startsWith(q[0]) ? 0 : s.includes(q[0] + " ") ? 1 : 2, x]);
    }
    return l.sort((a, b) => a[0] - b[0]).slice(0, 150).map((x) => x[1]);
  }

  function emojiBolum(baslik, l) {
    const s = el("section", "emj-bolum");
    if (baslik) s.append(el("h4", "", tx(baslik)));
    const iz = el("div", "emj-izgara");
    iz.append(...l.map((x) => {
      const b = el("button", "", typeof x === "string" ? x : x.ton ? tonla(x.e, emj.ton) : x.e);
      b.type = "button";
      return b;
    }));
    s.append(iz);
    return s;
  }
  function emojiDoldur() {
    const k = emj.kutu;
    k.bolum = [emojiBolum("Son kullanılanlar", emj.son), ...emj.bolumler.map((b) => emojiBolum(b.ad, b.l))];
    k.bolum[0].hidden = !emj.son.length;
    k.liste.replaceChildren(...k.bolum);
    k.sekme.firstChild.hidden = !emj.son.length;
    putRaw(k.ton, tonla("👋", emj.ton));
    k.ton.title = tx("Ten rengi");
    k.ara.placeholder = tx("Emoji ara");
  }
  /** Emoji seçici (tek tanedir, nerede gerekirse oraya taşınır). `sec(emoji)` */
  function emojiSecici(sec) {
    emj.sec = sec;
    if (emj.kutu) {
      emj.kutu.ara.value = "";
      if (emj.kutu.araniyor) { emj.kutu.araniyor = false; emojiDoldur(); }
      return emj.kutu;
    }
    const k = (emj.kutu = el("div", "emj"));
    k.setAttribute("translate", "no"); // emojiler ve adları; başlıkları kendimiz çeviririz
    k.ara = el("input");
    k.ara.type = "search";
    k.ara.spellcheck = false;
    k.ton = el("button", "emj-ton", "👋");
    k.ton.type = "button";
    const ust = el("div", "emj-ust");
    ust.append(k.ara, k.ton);
    k.sekme = el("div", "emj-sekme");
    k.liste = el("div", "emj-liste");
    k.append(ust, k.sekme, k.liste);
    const sekme = (ad, ic, i) => {
      const b = el("button", "", ic);
      b.type = "button";
      b.title = tx(ad);
      b.addEventListener("click", () => { k.liste.scrollTop = k.bolum[i].offsetTop - k.liste.offsetTop; });
      return b;
    };
    emojiYukle().then(() => {
      const son = sekme("Son kullanılanlar", "", 0);
      son.append(simge("i-saat"));
      k.sekme.append(son, ...emj.bolumler.map((b, i) => sekme(b.ad, b.simge, i + 1)));
      emojiDoldur();
    }).catch(() => k.liste.replaceChildren(el("p", "chat-empty", tx("Emoji listesi yüklenemedi."))));
    k.liste.addEventListener("click", (e) => {
      const b = e.target.closest(".emj-izgara button");
      if (!b) return;
      const x = b.textContent;
      emj.son = [x, ...emj.son.filter((y) => y !== x)].slice(0, 27);
      store.set("emojiSon", emj.son);
      emj.sec(x);
    });
    k.ton.addEventListener("click", () => {
      const satir = el("div", "emj-tonlar");
      satir.setAttribute("translate", "no");
      TONLAR.forEach((_, i) => {
        const b = el("button", i === emj.ton ? "secili" : "", tonla("👋", i));
        b.type = "button";
        b.addEventListener("click", () => {
          store.set("emojiTon", (emj.ton = i));
          satir.remove();
          k.ara.value = "";
          emojiDoldur();
        });
        satir.append(b);
      });
      const eski = k.querySelector(".emj-tonlar");
      if (eski) eski.remove(); else ust.after(satir);
    });
    k.ara.addEventListener("input", async () => {
      const no = ++emj.arama, soru = k.ara.value;
      const l = await emojiAra(soru).catch(() => null);
      if (no !== emj.arama || !emj.bolumler) return;
      k.araniyor = !!l;
      if (!l) return emojiDoldur();
      k.liste.replaceChildren(l.length ? emojiBolum("", l) : el("p", "chat-empty", tx("Emoji bulunamadı.")));
      k.liste.scrollTop = 0;
    });
    k.ara.addEventListener("keydown", (e) => {
      if (e.key === "Enter") { e.preventDefault(); if (k.araniyor) k.liste.querySelector(".emj-izgara button")?.click(); }
    });
    document.addEventListener("dil", () => {
      if (!emj.bolumler) return;
      emojiDoldur();
      ["Son kullanılanlar", ...emj.bolumler.map((b) => b.ad)].forEach((ad, i) => { k.sekme.children[i].title = tx(ad); });
    });
    return k;
  }

  // ── Tepkiler ─────────────────────────────────────────────────
  /** Kişinin yeni tepkisi eskisinin yerine geçer (src/chat.rs, Tepki::uygula ile aynı). Değişmediyse false. */
  function tepkiUygula(l, t) {
    const i = l.findIndex((x) => x.kim === t.kim || (x.benim && t.benim));
    if (i < 0) l.push(t);
    else if (l[i].an > t.an || (l[i].an === t.an && l[i].e === t.e)) return false;
    else l[i] = t;
    return true;
  }
  const tepkim = (m) => m.tepkiler?.find((x) => x.benim)?.e || "";
  const tepkiVer = (akis, m, e) => akis.o.tepki(m)(tepkim(m) === e ? "" : e).catch(uyar);

  /** Mesajın yanında açılan kutu: hızlı tepkiler, kopyala, çıkartmayı al */
  function mesajKutusuAc(akis, k) {
    const m = k.m, ver = akis.o.tepki(m), ic = el("div", "m-islem");
    if (ver) {
      const satir = el("div", "m-tepki");
      satir.setAttribute("translate", "no");
      for (const e of HIZLI) {
        const b = el("button", tepkim(m) === e ? "secili" : "", e);
        b.type = "button";
        b.addEventListener("click", () => { ucanKapat(); tepkiVer(akis, m, e); });
        satir.append(b);
      }
      const arti = dugme("m-arti", "i-plus", "Başka bir emoji", () => {
        ucanAc(emojiSecici((e) => { ucanKapat(); tepkiVer(akis, m, e); }), k.govde, { saga: m.benim, sinif: "ucan-emoji" });
      });
      satir.append(arti);
      ic.append(satir);
    }
    const isler = [];
    if (m.metin && !m.cikartma) {
      isler.push(["i-copy", "Kopyala", () => {
        const s = getSelection();
        copyText((k.box.contains(s.anchorNode) && String(s)) || m.metin, null, "Mesaj kopyalandı.");
      }]);
    }
    if (m.dosya?.ozel?.tur === "cikartma") isler.push(["i-plus", "Çıkartmalarıma ekle", () => cikartmaAl(akis.o.kaynak(m), m.dosya.id)]);
    for (const [s, ad, is] of isler) {
      const b = el("button", "m-is");
      b.type = "button";
      b.append(simge(s), el("span", "", ad));
      b.addEventListener("click", () => { ucanKapat(); is(); });
      ic.append(b);
    }
    if (!ic.childElementCount) return;
    k.box.classList.add("secili");
    ucanAc(ic, k.govde, { saga: m.benim, kapaninca: () => k.box.classList.remove("secili") });
  }

  /** Kim hangi tepkiyi bırakmış */
  function tepkiListesi(akis, k, yan) {
    const ul = el("ul", "t-liste");
    ul.setAttribute("translate", "no");
    for (const t of k.m.tepkiler.filter((x) => x.e)) {
      const li = el("li");
      li.append(el("span", "t-e", t.e), el("b", "", t.benim ? tx("Sen") : t.ad));
      if (t.benim && akis.o.tepki(k.m)) {
        const b = el("button", "btn link", tx("Geri al"));
        b.type = "button";
        b.addEventListener("click", () => { ucanKapat(); tepkiVer(akis, k.m, t.e); });
        li.append(b);
      }
      ul.append(li);
    }
    ucanAc(ul, yan, { saga: k.m.benim });
  }

  // ── Mesaj listesi ────────────────────────────────────────────
  const mesajAn = (m) => m.geldi ?? m.zaman; // yazanın saati yanlışsa bize ulaştığı an
  const ayniGun = (a, b) => new Date(mesajAn(a)).toDateString() === new Date(mesajAn(b)).toDateString();
  const yazan = (m) => (m.benim ? "" : m.kimden);
  const devamMi = (once, m) => !!once && yazan(once) === yazan(m) && mesajAn(m) - mesajAn(once) < 120000 && ayniGun(once, m);
  const anahtar = (m) => m.kimden + "|" + m.zaman;

  /** Bir sohbetin mesajları. Süren görüşmenin kendi satırlarında `m.canli` vardır. `o`:
   *  kaydir: kaydırılan öğe; kaynak(m): içeriğinin yeri (yazisma.rs, Hedef) ya da null; tepki(m): tepki bırakan işlev ya da
   *  null; foto(m): yazanın fotoğrafının adresi ya da null; dosya(m, akis): dosya kartı; gun(m): önüne gün başlığı konabilir mi; simdi(): eskilerle görüşmenin satırları
   *  arasına "Bu görüşme" konsun mu; kuruldu(k): kutusu yeni kuruldu; iste(m): içeriği henüz inmemiş */
  class Akis {
    constructor(kap, o) {
      Object.assign(this, { kap, o, kaydir: o.kaydir || kap, l: new Map(), s: [], urls: [], no: 0, dahaDugme: null, boy: 0 });
      // Eski görüşmelerde yazanların saklanan fotoğrafları (kimden → kopyası) ve içerikleri
      this.kopyalar = {};
      this.sakli = new Fotolar((kopya) => invoke("gecmis_dosya_bayt", { kopya }), () => this.fotolar());
      // Sağ tık; telefonda basılı tutma
      kap.addEventListener("contextmenu", (e) => {
        const k = this.l.get(e.target.closest(".msg")?.dataset.k);
        if (!k || e.target.closest("textarea, input")) return;
        e.preventDefault();
        mesajKutusuAc(this, k);
      });
      // Listenin boyu kısalınca (yazı kutusu uzar, emoji paneli ya da telefonun klavyesi açılır) en alttaysak öyle kalır
      new ResizeObserver(() => {
        const m = this.kaydir, b = m.clientHeight;
        if (b && this.boy > b && m.scrollHeight - m.scrollTop - this.boy < 80) this.asagi();
        this.boy = b;
      }).observe(this.kaydir);
    }
    temizle() {
      this.no++;
      for (const u of this.urls) URL.revokeObjectURL(u);
      this.urls.length = 0;
      this.sakli.temizle();
      this.kopyalar = {};
      this.l.clear();
      this.s = [];
      this.dahaDugme = null;
      this.kap.replaceChildren();
    }
    sonda() { const m = this.kaydir; return m.scrollHeight - m.scrollTop - m.clientHeight < 80; }
    asagi() { this.kaydir.scrollTop = this.kaydir.scrollHeight; }
    get ilk() { return this.s[0]?.m; }
    get son() { return this.s.at(-1)?.m; }

    /** Mesajın kutusunu kurar; yeniyse true (sıraya girmesi ayrı iş). Görüşmenin kendi satırı, geçmişe yazılmış eşinin yerini alır. */
    koy(m) {
      const eski = this.l.get(anahtar(m));
      if (eski && (eski.m.canli || !m.canli)) {
        for (const t of m.tepkiler || []) this.tepki(t);
        return false;
      }
      const k = this.kutu({ ...m, tepkiler: m.tepkiler || eski?.m.tepkiler });
      this.l.set(anahtar(m), k);
      if (!eski) return true;
      k.box.classList.toggle("cont", eski.box.classList.contains("cont"));
      this.foto(k);
      eski.box.replaceWith(k.box);
      this.s[this.s.indexOf(eski)] = k;
      return false;
    }
    /** `k`den önce araya girecekler: gün başlığı, "Bu görüşme". `k` yoksa listenin sonu. */
    ara(once, k) {
      const a = [];
      if (this.o.simdi?.() && once && !once.canli && (!k || k.m.canli)) a.push(el("div", "gun-ayrac simdi", "Bu görüşme"));
      else if (k && this.o.gun(k.m) && (!once || !ayniGun(once, k.m))) a.push(el("div", "gun-ayrac", gunAdi(mesajAn(k.m))));
      if (k) {
        k.box.classList.toggle("cont", !a.length && devamMi(once, k.m));
        this.foto(k);
      }
      return a;
    }
    /** Yazanın fotoğrafı (yoksa adının baş harfleri): arka arkaya yazdıklarının ilkinin yanında */
    foto(k) {
      if (k.box.classList.contains("cont")) { k.foto?.remove(); k.foto = null; return; }
      const { m } = k, bos = () => { if (k.foto) putRaw(k.foto, initials(m.ad)); };
      if (!k.foto) {
        k.foto = el("div", "avatar m-foto");
        k.foto.setAttribute("translate", "no");
        k.foto.setAttribute("aria-hidden", "true");
        k.foto.style.setProperty("--h", hue(m.ad));
        bos();
        k.box.prepend(k.foto);
      }
      const kopya = this.kopyalar[m.kimden];
      setAvatar(k.foto, m.benim ? gorselim.url : this.o.foto(m) || this.sakli.url(kopya, kopya), bos);
    }
    fotolar() { for (const k of this.s) this.foto(k); }
    /** Listeyi sıradan yeniden dizer; kutular aynı kalır (çalan ses, inen dosya). */
    diz() {
      const p = this.dahaDugme ? [this.dahaDugme] : [];
      let once;
      for (const k of this.s) {
        p.push(...this.ara(once, k), k.box);
        once = k.m;
      }
      this.kap.replaceChildren(...p, ...this.ara(once, null));
    }
    /** Arka uçtan sırasıyla okunan mesajlar: eldekiler yerinde kalır, eksikler dizideki bir öncekinin arkasına girer. */
    yerlestir(mesajlar) {
      let i = 0;
      for (const m of mesajlar) {
        const yeni = this.koy(m), k = this.l.get(anahtar(m));
        if (yeni) this.s.splice(i++, 0, k); else i = this.s.indexOf(k) + 1;
      }
      this.diz();
    }
    /** Yeni mesaj: sona */
    ekle(m) {
      const sonda = this.sonda(), once = this.son;
      if (this.koy(m)) {
        const k = this.l.get(anahtar(m));
        this.kap.append(...(this.kap.lastElementChild?.classList.contains("simdi") ? [] : this.ara(once, k)), k.box);
        this.s.push(k);
      }
      if (sonda || m.benim) this.asagi();
    }
    /** Görüşmenin baştan okunan satırları (sayfa yeniden açıldı): geçmişte eşi olmayan, zamanına göre araya girer. */
    zamanla(mesajlar) {
      for (const m of mesajlar) {
        if (!this.koy(m)) continue;
        let i = this.s.length;
        if (!this.o.simdi()) while (i && mesajAn(this.s[i - 1].m) > mesajAn(m)) i--;
        this.s.splice(i, 0, this.l.get(anahtar(m)));
      }
      this.diz();
      this.asagi();
    }
    /** Daha eski bir sayfa. `dahasi`: ondan da eskileri getiren işlev (yoksa null); `fotolar`: kimden → saklanan kopyası */
    basa(mesajlar, dahasi, fotolar) {
      Object.assign(this.kopyalar, fotolar);
      const y = this.kaydir, yer = y.scrollHeight - y.scrollTop, sonda = this.sonda();
      this.dahaDugme = null;
      if (dahasi) {
        const b = (this.dahaDugme = el("button", "btn link", "Daha eski mesajlar"));
        b.type = "button";
        b.addEventListener("click", async () => {
          b.disabled = true;
          const no = this.no;
          try { await dahasi(() => no === this.no); } catch (e) { uyar(e); }
          b.disabled = false;
        });
      }
      this.yerlestir(mesajlar);
      if (sonda) this.asagi(); else y.scrollTop = y.scrollHeight - yer; // okunan yer ekranda sabit kalsın
    }
    /** Yeniden okunan son sayfa: eksikler eklenir, tepkiler güncellenir. Eldekilerle ortak mesajı yoksa arada boşluk kalırdı: false. */
    yenile(mesajlar, fotolar) {
      Object.assign(this.kopyalar, fotolar);
      if (this.s.length && mesajlar.length && !mesajlar.some((m) => this.l.has(anahtar(m)))) return false;
      const sonda = this.sonda(), ust = this.kaydir.scrollTop;
      this.yerlestir(mesajlar);
      if (sonda) this.asagi(); else this.kaydir.scrollTop = ust;
      return true;
    }
    /** Yalnızca bunlar kalsın */
    ayikla(kalsin) {
      this.s = this.s.filter((k) => kalsin(k.m));
      this.l = new Map(this.s.map((k) => [anahtar(k.m), k]));
      this.dahaDugme = null;
      this.diz();
    }
    /** Mesajı listede yoksa beklenmez: mesaj, tepkileriyle birlikte gelir. */
    tepki(t) {
      const k = this.l.get(anahtar(t));
      if (!k || !tepkiUygula((k.m.tepkiler ??= []), t)) return;
      const sonda = this.sonda();
      this.tepkiCiz(k);
      if (sonda) this.asagi();
    }
    /** İçeriği sonradan gelen sesli mesaj ya da çıkartma */
    ek(id) {
      for (const k of this.s) if (k.m.dosya?.id === id) k.govde.geldi?.();
    }

    kutu(m) {
      const box = el("div", "msg " + (m.benim ? "mine" : "theirs"));
      const meta = el("div", "meta");
      if (!m.benim) {
        const b = el("b", "", m.ad);
        b.setAttribute("translate", "no");
        b.style.setProperty("--h", hue(m.ad));
        meta.append(b);
      }
      meta.append(el("time", "", fmtClock(mesajAn(m))));
      const k = { m, box, govde: this.govde(m), tepkiler: null };
      const sira = el("div", "m-sira");
      sira.append(k.govde);
      if (this.o.tepki(m) && !ANDROID) sira.append(dugme("m-ver", "i-emoji", "Tepki ver", () => mesajKutusuAc(this, k))); // telefonda basılı tutulur
      box.append(meta, sira);
      box.dataset.k = anahtar(m);
      this.tepkiCiz(k);
      this.o.kuruldu?.(k);
      return k;
    }
    govde(m) {
      const ozel = m.dosya?.ozel;
      if (ozel && !this.o.kaynak(m)) return el("div", "bubble bilinmez", (ozel.tur === "ses" ? "Sesli mesaj" : "Çıkartma") + " · kopyası saklanmadı");
      if (ozel?.tur === "ses") return sesKutusu(this.o.kaynak(m), m.dosya.id, ozel, () => this.o.iste?.(m));
      if (ozel) return cikartmaKutusu(this, m);
      if (m.dosya) return this.o.dosya(m, this);
      const hazir = m.cikartma && hazirCikartma(m.cikartma);
      if (hazir) return hazir;
      const n = m.metin ? yalnizEmoji(m.metin) : 0;
      const b = el("div", "bubble" + (n ? ` iri iri-${Math.min(n, 4)}` : ""), m.metin || "Bu mesaj daha yeni bir GOS sürümünden geldi. Görmek için GOS'u güncelle.");
      if (m.metin) b.setAttribute("translate", "no"); // kullanıcının yazdığı, çevrilmez
      else b.classList.add("bilinmez");
      return b;
    }
    tepkiCiz(k) {
      const say = new Map();
      for (const t of k.m.tepkiler || []) if (t.e) say.set(t.e, [...(say.get(t.e) || []), t]);
      if (!say.size) { k.tepkiler?.remove(); k.tepkiler = null; return; }
      if (!k.tepkiler) {
        k.tepkiler = el("div", "tepkiler");
        k.tepkiler.setAttribute("translate", "no");
        k.box.querySelector(".m-sira").after(k.tepkiler);
      }
      k.tepkiler.replaceChildren(...[...say].map(([e, l]) => {
        const b = el("button", l.some((t) => t.benim) ? "benim" : "", e);
        b.type = "button";
        if (l.length > 1) b.append(el("i", "", String(l.length)));
        b.title = l.map((t) => (t.benim ? tx("Sen") : t.ad)).join(", ");
        b.addEventListener("click", () => tepkiListesi(this, k, b));
        return b;
      }));
    }
  }

  // ── Çıkartmalar ──────────────────────────────────────────────
  // Hareketli çıkartma ekrana gelince birkaç kez kıpırdar; tıklayınca yeniden (sesliyse sesiyle).
  const cikBekci = new IntersectionObserver((l) => {
    for (const e of l) if (e.isIntersecting) { cikBekci.unobserve(e.target); cikartmaOynat(e.target); }
  }, { threshold: 0.6 });

  function hazirCikartma(ad) {
    const s = cikartmaCiz(ad);
    if (!s) return null;
    const { sesli } = CIKARTMALAR[ad], b = el("button", "cikartma");
    b.type = "button";
    b.append(s);
    if (sesli) b.append(simge("i-volume"));
    b.addEventListener("click", () => {
      cikartmaOynat(s);
      if (sesli) invoke("cikartma_cal", { hedef: { tur: "", kim: "" }, id: ad }).catch(uyar);
    });
    cikBekci.observe(s);
    return b;
  }

  /** Çıkartma dosyasında ses var mı (src/cikartma.rs: RIFF içindeki "GOSs" parçası) */
  function cikartmaSesli(b) {
    const v = new DataView(b), ad = (i) => String.fromCharCode(v.getUint8(i), v.getUint8(i + 1), v.getUint8(i + 2), v.getUint8(i + 3));
    if (v.byteLength < 20 || ad(0) !== "RIFF") return false;
    for (let i = 12; i + 8 <= v.byteLength; i += 8 + v.getUint32(i + 4, true) + (v.getUint32(i + 4, true) & 1)) if (ad(i) === "GOSs") return true;
    return false;
  }

  /** Çıkartmanın resmi. `yuklendi(sesli)`. Yeniden oynatmak için resim baştan yüklenir. */
  function cikartmaResmi(baytlar, urls) {
    const img = new Image();
    img.alt = "";
    img.draggable = false;
    let url = null;
    img.oynat = () => {
      if (url) URL.revokeObjectURL(url);
      urls.push((url = URL.createObjectURL(new Blob([baytlar]))));
      img.src = url;
    };
    img.oynat();
    return img;
  }

  function cikartmaKutusu(akis, m) {
    const b = el("button", "cikartma bekliyor");
    b.type = "button";
    b.append(simge("i-cikartma"));
    let resim = null, sesli = false, istendi = false;
    const yukle = async () => {
      if (resim || istendi) return;
      istendi = true;
      const no = akis.no;
      try {
        const v = new Uint8Array(await invoke("cikartma_bayt", { hedef: akis.o.kaynak(m), id: m.dosya.id })).buffer;
        if (no !== akis.no) return; // liste bu arada değişti
        sesli = cikartmaSesli(v);
        resim = cikartmaResmi(v, akis.urls);
        b.classList.remove("bekliyor");
        b.replaceChildren(resim, ...(sesli ? [simge("i-volume")] : []));
      } catch (e) {
        if (bekler(e)) akis.o.iste?.(m); else b.title = tx(String(e));
      }
      istendi = false;
    };
    b.geldi = yukle;
    b.yukle = yukle; // veri.js, gorselBekci: ekrana yaklaşınca
    gorselBekci.observe(b);
    b.addEventListener("click", () => {
      if (!resim) return yukle();
      resim.oynat();
      if (sesli) sesSustur().then(() => invoke("cikartma_cal", { hedef: akis.o.kaynak(m), id: m.dosya.id })).then(sesYokla).catch(uyar);
    });
    return b;
  }

  async function cikartmaAl(hedef, id) {
    try {
      await invoke("cikartma_al", { hedef, id });
      cik.degisti = true;
      toast("Çıkartmalarına eklendi.");
    } catch (e) { uyar(e); }
  }

  /** İçerik daha gelmedi; gelince haber verilir (Akis.ek) */
  const bekler = (e) => ["BEKLE", "Dosya henüz hazır değil"].includes(String(e));

  // ── Sesli mesaj: çalma ───────────────────────────────────────
  const HIZLAR = [1, 1.5, 2];
  const cal = { kutu: null, z: 0 };
  let sesHizi = null; // en son seçilen hız
  const sureYaz = (ms) => { const s = Math.floor(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };

  /** Ses düzeyi çizgisi: 48 harf (0–v) → SVG yolu, 192×28 */
  function dalgaYolu(d) {
    return [...d].map((c, i) => { const y = 1.2 + parseInt(c, 32) / 31 * 11.6; return `M${i * 4 + 2} ${(14 - y).toFixed(1)}V${(14 + y).toFixed(1)}`; }).join("");
  }

  /** Çalınabilen sesli mesaj. `hedef`: içeriğinin yeri; `ozel`: { sure, dalga }; `iste`: içeriği yoksa çağrılır */
  function sesKutusu(hedef, id, ozel, iste) {
    const k = el("div", "bubble ses"), yol = dalgaYolu(ozel.dalga);
    const btn = dugme("ses-cal", "i-play", "Çal", () => sesBas(k));
    const cizgi = el("div", "ses-dalga");
    cizgi.innerHTML = `<svg viewBox="0 0 192 28" preserveAspectRatio="none"><path d="${yol}"/></svg><svg class="dolu" viewBox="0 0 192 28" preserveAspectRatio="none"><path d="${yol}"/></svg>`;
    cizgi.tabIndex = 0;
    cizgi.setAttribute("role", "slider");
    cizgi.setAttribute("aria-label", tx("Sesli mesaj"));
    cizgi.setAttribute("aria-valuemax", String(Math.round(ozel.sure / 1000)));
    const alt = el("div", "ses-alt"), sure = el("time", "mono"), hiz = el("button", "ses-hiz");
    hiz.type = "button";
    hiz.title = tx("Çalma hızı");
    alt.append(sure, hiz);
    k.append(btn, cizgi, alt);
    Object.assign(k, { hedef, id, iste, sure: ozel.sure, ms: 0, caliyor: false, bekliyor: false });
    k.ciz = () => {
      simgeYaz(btn, k.caliyor ? "i-pause" : "i-play");
      btn.title = tx(k.caliyor ? "Duraklat" : "Çal");
      btn.setAttribute("aria-label", btn.title);
      const p = Math.min(1, k.ms / k.sure);
      cizgi.lastElementChild.style.clipPath = `inset(0 ${((1 - p) * 100).toFixed(1)}% 0 0)`;
      cizgi.setAttribute("aria-valuenow", String(Math.round(k.ms / 1000)));
      putRaw(sure, sureYaz(k.ms || k.sure));
      hiz.hidden = !k.caliyor && !k.ms;
      putRaw(hiz, sesHiz().toLocaleString(i18n.locale()) + "×");
      k.classList.toggle("bekliyor", k.bekliyor);
    };
    const git = (ms) => {
      k.ms = Math.max(0, Math.min(k.sure - 50, ms));
      if (cal.kutu === k) invoke("sesli_kumanda", { ne: "atla", deger: k.ms }).catch(() => {});
      k.ciz();
    };
    const yer = (e) => { const r = cizgi.getBoundingClientRect(); k.ms = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * k.sure; k.ciz(); };
    cizgi.addEventListener("pointerdown", (e) => { if (e.button) return; cizgi.setPointerCapture(e.pointerId); k.suruklenen = true; yer(e); });
    cizgi.addEventListener("pointermove", (e) => { if (k.suruklenen) yer(e); });
    for (const ad of ["pointerup", "pointercancel"]) cizgi.addEventListener(ad, () => { if (k.suruklenen) { k.suruklenen = false; git(k.ms); } });
    cizgi.addEventListener("keydown", (e) => {
      const adim = { ArrowLeft: -3000, ArrowRight: 3000 }[e.key];
      if (adim) { e.preventDefault(); git(k.ms + adim); }
      if (e.key === " " || e.key === "Enter") { e.preventDefault(); sesBas(k); }
    });
    hiz.addEventListener("click", () => {
      sesHizi = HIZLAR[(HIZLAR.indexOf(sesHiz()) + 1) % HIZLAR.length];
      store.set("sesHizi", sesHizi);
      if (cal.kutu === k) invoke("sesli_kumanda", { ne: "hiz", deger: sesHizi }).catch(() => {});
      k.ciz();
    });
    k.geldi = () => { if (k.bekliyor) { k.bekliyor = false; sesCal(k); } };
    k.ciz();
    return k;
  }
  const sesHiz = () => (sesHizi ??= HIZLAR.includes(store.get("sesHizi", 1)) ? store.get("sesHizi", 1) : 1);

  function sesBas(k) {
    if (cal.kutu !== k) return sesCal(k);
    invoke("sesli_kumanda", { ne: k.caliyor ? "dur" : "sur", deger: null }).then(sesYokla).catch(uyar);
  }
  async function sesCal(k) {
    const once = cal.kutu;
    if (once && once !== k) sesBirak(once);
    clearTimeout(cal.z);
    cal.kutu = k;
    k.bekliyor = true;
    k.ciz();
    try {
      await invoke("sesli_cal", { hedef: k.hedef, id: k.id, bas: Math.round(k.ms), hiz: sesHiz() });
      if (cal.kutu !== k) return;
      k.bekliyor = false;
      k.caliyor = true;
      k.ciz();
      sesYokla();
    } catch (e) {
      if (cal.kutu === k) cal.kutu = null;
      if (bekler(e)) return void k.iste?.(); // gelince çalar (k.geldi)
      k.bekliyor = false;
      k.ciz();
      uyar(e);
    }
  }
  function sesBirak(k) {
    k.caliyor = k.bekliyor = false;
    k.ms = 0;
    k.ciz();
  }
  /** Çalan sesli mesajı susturur. */
  async function sesSustur() {
    clearTimeout(cal.z);
    const k = cal.kutu;
    cal.kutu = null;
    if (k) sesBirak(k);
    if (k) await invoke("sesli_kumanda", { ne: "sus", deger: null }).catch(() => {});
  }
  async function sesYokla() {
    clearTimeout(cal.z);
    const k = cal.kutu;
    let d = null;
    try { d = await invoke("sesli_durum"); } catch {}
    if (k !== cal.kutu) return;
    if (!k) { // sesli çıkartma: bitene dek bakılır, sonra müzik döner
      if (d) cal.z = setTimeout(sesYokla, 500);
      return;
    }
    if (!d || d.id !== k.id) {
      cal.kutu = null;
      sesBirak(k);
      if (!d) sesSiradaki(k);
      return;
    }
    if (!k.suruklenen) k.ms = d.ms;
    k.caliyor = d.caliyor;
    k.ciz();
    if (d.caliyor) cal.z = setTimeout(sesYokla, gorunmuyor() ? 1000 : 200);
  }
  /** Arka arkaya gelen sesli mesajlar kendiliğinden sürer. */
  function sesSiradaki(k) {
    const box = k.isConnected && k.closest(".msg.theirs");
    let s = box && box.nextElementSibling;
    while (s && s.classList.contains("gun-ayrac")) s = s.nextElementSibling;
    const yeni = s && s.classList.contains("theirs") && s.querySelector(".ses");
    if (yeni) sesCal(yeni);
  }

  // ── Sesli mesaj: kayıt ───────────────────────────────────────
  const KISA = 350, IPTAL = 90, EN_UZUN = 300000;
  // hal: "yok" | "basili" (parmak düğmede: bırakınca gider) | "eller" (serbest) | "bitiyor" | "taslak" (dinlenebilir)
  const kayit = { hal: "yok", yazar: null, basladi: null, bas: 0, x: 0, iptal: false, seviye: [], z: 0, no: 0, taslak: null };

  function kayitBasla(y, hal, x = 0) {
    if (kayit.hal !== "yok") return;
    panelKapat();
    sesSustur();
    Object.assign(kayit, { hal, yazar: y, x, bas: performance.now(), iptal: false, seviye: [] });
    kayitCiz(0, 0);
    const no = ++kayit.no;
    kayit.basladi = invoke("sesli_basla", { ayarlar: settings() }).then(() => true, (e) => {
      if (no !== kayit.no) return false;
      uyar(e);
      kayitKapat();
      return false;
    });
    kayit.basladi.then((v) => { if (v && no === kayit.no) kayitYokla(); });
  }
  async function kayitYokla() {
    clearTimeout(kayit.z);
    if (kayit.hal !== "basili" && kayit.hal !== "eller") return;
    const no = kayit.no;
    let d = null;
    try { d = await invoke("sesli_kayit"); } catch {}
    if (no !== kayit.no || (kayit.hal !== "basili" && kayit.hal !== "eller")) return;
    if (!d) return kayitBitir("taslak"); // mikrofon kapandı, görüşme bitti…
    kayitCiz(d.ms, d.seviye);
    if (d.ms >= EN_UZUN - 300) {
      toast("Sesli mesaj en çok 5 dakika olabilir.", "warn");
      return kayitBitir("taslak");
    }
    kayit.z = setTimeout(kayitYokla, 100);
  }
  /** `ne`: "gonder" | "taslak" | "at" */
  async function kayitBitir(ne) {
    if (kayit.hal === "taslak") {
      if (ne === "at") { await sesSustur(); invoke("sesli_bitir", { at: true }).catch(() => {}); kayitKapat(); }
      if (ne === "gonder") kayitGonder();
      return;
    }
    if (kayit.hal !== "basili" && kayit.hal !== "eller") return;
    kayit.hal = "bitiyor";
    clearTimeout(kayit.z);
    const no = kayit.no;
    if (!(await kayit.basladi) || no !== kayit.no) return;
    let t = null;
    try { t = await invoke("sesli_bitir", { at: ne === "at" }); } catch (e) { uyar(e); }
    if (no !== kayit.no) return;
    if (!t) {
      if (ne !== "at") toast("Sesli mesaj için biraz daha uzun konuş.", "warn");
      return kayitKapat();
    }
    kayit.taslak = t;
    if (ne === "gonder") return kayitGonder();
    kayit.hal = "taslak";
    kayitCiz(t.sure, 0);
  }
  async function kayitGonder() {
    const y = kayit.yazar, hedef = y.o.hedef();
    sesSustur();
    kayit.hal = "bitiyor";
    try {
      const s = await invoke("sesli_gonder", { hedef });
      kayitKapat();
      y.o.gonderildi(s);
    } catch (e) {
      kayit.hal = "taslak"; // kayıt durur: yeniden gönderilebilir, dinlenebilir, silinebilir
      kayitCiz(kayit.taslak.sure, 0);
      uyar(e);
    }
  }
  function kayitKapat() {
    clearTimeout(kayit.z);
    kayit.no++;
    const y = kayit.yazar;
    Object.assign(kayit, { hal: "yok", yazar: null, taslak: null });
    y?.kayitCiz(null);
  }
  function kayitCiz(ms, seviye) {
    if (kayit.hal === "basili" || kayit.hal === "eller") kayit.seviye = [...kayit.seviye, seviye].slice(-60);
    kayit.yazar.kayitCiz({ ms, hal: kayit.hal, iptal: kayit.iptal, seviye: kayit.seviye, taslak: kayit.taslak });
  }
  // Sayfa gizlenince telefon mikrofonu kapatır: o ana kadarki kayıt taslak olur
  document.addEventListener("visibilitychange", () => { if (document.hidden && ANDROID && !inCall) kayitBitir("taslak"); });

  // ── Yazı kutusu ──────────────────────────────────────────────
  let acikPanel = null;
  function panelKapat() {
    if (!acikPanel) return false;
    const y = acikPanel;
    acikPanel = null;
    y.panel.hidden = true;
    y.emoji.classList.remove("acik");
    return true;
  }

  /** `kap`: içinde textarea ve gönder düğmesi (.send) olan .composer. `o`: { hedef(): nereye yazılıyor,
   *  gonderildi(satir): ekranda gösterilecek satır (görüşmede null) } */
  class Yazar {
    constructor(kap, o) {
      Object.assign(this, { kap, o, yazi: kap.querySelector("textarea"), btn: kap.querySelector(".send") });
      this.panel = el("div", "yz-panel");
      this.panel.hidden = true;
      kap.before(this.panel);
      this.emoji = dugme("icon-btn yz-emoji", "i-emoji", "Emoji ve çıkartma", () => this.panelAc());
      kap.prepend(this.emoji);
      this.kayitKur();
      this.yazi.addEventListener("input", () => this.buyut());
      this.yazi.addEventListener("focus", () => {
        this.sinirla();
        if (ANDROID && acikPanel === this) panelKapat(); // yerini klavye alır
      });
      this.yazi.addEventListener("keydown", (e) => {
        if (e.key === "Enter" && !ANDROID && !e.shiftKey && !e.isComposing) { e.preventDefault(); this.gonder(); }
      });
      // Düğmeye basmak odağı yazı kutusundan almasın: telefonda klavye her mesajda kapanıyordu.
      this.btn.addEventListener("mousedown", (e) => e.preventDefault());
      this.serbest = -Infinity;
      this.btn.addEventListener("click", (e) => {
        if (e.detail && e.timeStamp - this.serbest < 300) return; // kaydı başlatan dokunuşun kendi tıklaması
        if (this.yazi.value.trim()) return this.gonder();
        if (kayit.yazar === this) { if (kayit.hal === "eller" || kayit.hal === "taslak") kayitBitir("gonder"); }
        else if (!e.detail && kayit.hal === "yok") kayitBasla(this, "eller"); // klavyeyle basıldı
      });
      this.btn.addEventListener("pointerdown", (e) => {
        if (e.button || this.yazi.value.trim() || kayit.hal !== "yok") return;
        this.btn.setPointerCapture(e.pointerId);
        this.basan = e.pointerId;
        kayitBasla(this, "basili", e.clientX);
      });
      this.btn.addEventListener("pointermove", (e) => {
        if (e.pointerId !== this.basan || kayit.hal !== "basili") return;
        const iptal = kayit.x - e.clientX > IPTAL;
        if (iptal === kayit.iptal) return;
        kayit.iptal = iptal;
        this.kap.classList.toggle("iptal", iptal);
        this.dugmeCiz();
      });
      const birak = (e) => {
        if (e.pointerId !== this.basan) return;
        this.basan = null;
        if (kayit.yazar !== this || kayit.hal !== "basili") return;
        if (kayit.iptal) return kayitBitir("at");
        // Kısa dokunuş: eller serbest. İzin penceresi araya girdiyse de öyle.
        if (e.type === "pointercancel" || performance.now() - kayit.bas < KISA) {
          kayit.hal = "eller";
          this.serbest = e.timeStamp;
          return kayitCiz(0, 0);
        }
        kayitBitir("gonder");
      };
      this.btn.addEventListener("pointerup", birak);
      this.btn.addEventListener("pointercancel", birak);
      this.buyut();
    }
    /** Görüşmenin sohbeti daha uzun yazı taşır (src/chat.rs, src/parca.rs). */
    sinirla() { this.yazi.maxLength = this.o.hedef()?.tur === "gorusme" ? 4000 : 2000; }
    buyut() {
      this.yazi.style.height = "auto";
      this.yazi.style.height = Math.min(140, this.yazi.scrollHeight + 2) + "px";
      this.dugmeCiz();
    }
    dugmeCiz() {
      const gonder = !!this.yazi.value.trim() || (kayit.yazar === this && kayit.hal !== "basili");
      simgeYaz(this.btn, gonder ? "i-send" : kayit.yazar === this && kayit.iptal ? "i-cop" : "i-mic");
      const ad = gonder ? "Gönder (Enter)" : "Sesli mesaj (basılı tut ya da bir kez bas)";
      if (this.ad !== ad) { this.ad = ad; this.btn.title = ad; this.btn.setAttribute("aria-label", ad); }
    }
    yaz(metin) { this.yazi.value = metin; this.buyut(); }
    async gonder() {
      const metin = this.yazi.value.trim();
      if (!metin) return;
      this.yaz("");
      try { this.o.gonderildi(await invoke("yazisma_yaz", { hedef: this.o.hedef(), metin })); } catch (e) {
        if (!this.yazi.value) this.yaz(metin);
        uyar(e);
      }
    }
    /** Emojiyi imlecin yerine koyar. */
    koy(e) {
      const y = this.yazi;
      if (y.value.length + e.length > y.maxLength) return;
      y.setRangeText(e, y.selectionStart, y.selectionEnd, "end");
      this.buyut();
    }

    // Emoji ve çıkartma paneli: yazı kutusunun üstünde açılır
    panelAc(sekme = null) {
      if (acikPanel === this && !sekme) { panelKapat(); if (!ANDROID) this.yazi.focus(); return; }
      if (acikPanel !== this) panelKapat();
      acikPanel = this;
      this.sinirla();
      if (ANDROID) this.yazi.blur();
      sekme ??= store.get("panelSekme", "emoji") === "cikartma" ? "cikartma" : "emoji";
      store.set("panelSekme", sekme);
      const bas = el("div", "yz-sekme");
      bas.setAttribute("role", "tablist");
      for (const [k, s, ad] of [["emoji", "i-emoji", "Emoji"], ["cikartma", "i-cikartma", "Çıkartma"]]) {
        const b = el("button");
        b.type = "button";
        b.setAttribute("role", "tab");
        b.setAttribute("aria-selected", String(k === sekme));
        b.append(simge(s), el("span", "", ad));
        b.addEventListener("click", () => this.panelAc(k));
        bas.append(b);
      }
      this.panel.replaceChildren(bas, sekme === "emoji" ? emojiSecici((e) => this.koy(e)) : cikartmaPaneli(this));
      this.panel.hidden = false;
      this.emoji.classList.add("acik");
    }

    kayitKur() {
      const k = (this.kayitKutu = el("div", "yz-kayit"));
      const at = dugme("icon-btn k-sil", "i-cop", "Kaydı sil", () => kayitBitir("at"));
      this.kSure = el("time", "mono");
      const canli = el("div", "k-canli");
      canli.innerHTML = '<i class="k-nokta"></i><svg viewBox="0 0 240 28" preserveAspectRatio="xMaxYMid slice"><path d=""/></svg>';
      canli.insertBefore(this.kSure, canli.lastChild);
      this.kDalga = canli.querySelector("path");
      this.kNot = el("span", "k-not");
      const dur = dugme("icon-btn k-dur", "i-dur", "Durdur ve dinle", () => kayitBitir("taslak"));
      this.kTaslak = el("div", "k-taslak");
      k.append(at, canli, this.kNot, this.kTaslak, dur);
      this.kap.insertBefore(k, this.btn);
    }
    /** Süren kayıt ya da taslak; null: yok */
    kayitCiz(d) {
      this.kap.classList.toggle("kayitta", !!d);
      this.kap.classList.toggle("iptal", !!d && d.iptal);
      this.kap.dataset.hal = d ? d.hal : "";
      this.dugmeCiz();
      if (!d) { this.kTaslak.replaceChildren(); return; }
      if (d.hal === "taslak") {
        if (!this.kTaslak.firstChild) this.kTaslak.append(sesKutusu({ tur: "taslak", kim: "" }, "taslak", d.taslak));
        return;
      }
      putRaw(this.kSure, sureYaz(d.ms));
      const bas = 60 - d.seviye.length;
      this.kDalga.setAttribute("d", d.seviye.map((s, i) => { const y = 1 + Math.max(0, level(s) - 0.3) * 17; return `M${(bas + i) * 4 + 2} ${(14 - y).toFixed(1)}V${(14 + y).toFixed(1)}`; }).join(""));
      put(this.kNot, d.iptal ? "Bırakınca silinir" : d.hal === "basili" ? "‹ İptal için sola kaydır" : inCall ? "Görüşmedekiler şu an seni duymuyor" : "");
    }
  }

  // ── Çıkartma paneli ──────────────────────────────────────────
  const cik = { liste: null, degisti: true, urls: [], resimler: new Map() };
  const cikGonder = (y, komut, veri) => {
    panelKapat();
    return invoke(komut, { hedef: y.o.hedef(), ...veri }).then((s) => y.o.gonderildi(s)).catch(uyar);
  };
  function cikartmaPaneli(y) {
    const p = el("div", "cik-panel"), benim = el("div", "cik-izgara"), hazir = el("div", "cik-izgara");
    const yap = el("button", "cik-yap");
    yap.type = "button";
    yap.append(simge("i-plus"), el("span", "", "Çıkartma yap"));
    yap.addEventListener("click", () => betik("cikartma-yap.js").then(() => cikartmaYap(() => { cik.degisti = true; if (acikPanel === y) y.panelAc("cikartma"); })).catch(uyar));
    benim.append(yap);
    p.append(el("h4", "", "Çıkartmaların"), benim, el("h4", "", "GOS çıkartmaları"), hazir);
    for (const c of Object.values(CIKARTMALAR)) {
      const b = el("button"), s = cikartmaCiz(c.ad);
      b.type = "button";
      b.title = c.emoji;
      b.append(s);
      if (c.sesli) b.append(simge("i-volume"));
      b.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") cikartmaOynat(s); });
      b.addEventListener("click", () => cikGonder(y, "yazisma_cikartma", { ad: c.ad, emoji: c.emoji }));
      hazir.append(b);
    }
    hazir.setAttribute("translate", "no");
    (async () => {
      if (cik.degisti) { cik.liste = await invoke("cikartmalarim"); cik.degisti = false; }
      for (const c of cik.liste) {
        const b = el("button", "cik-benim");
        b.type = "button";
        const sil = el("span", "cik-sil");
        sil.title = tx("Çıkartmayı sil");
        sil.append(simge("i-x"));
        b.append(...(c.sesli ? [simge("i-volume")] : []), sil);
        b.addEventListener("click", (e) => (sil.contains(e.target) ? cikartmaSil(y, c) : cikGonder(y, "yazisma_cikartmam", { id: c.id })));
        b.addEventListener("contextmenu", (e) => { e.preventDefault(); cikartmaSil(y, c); });
        benim.append(b);
        cikResim(c.id).then((img) => b.prepend(img)).catch(() => b.classList.add("bozuk"));
      }
    })().catch(uyar);
    return p;
  }
  async function cikResim(id) {
    let v = cik.resimler.get(id);
    if (!v) cik.resimler.set(id, (v = new Uint8Array(await invoke("cikartma_bayt", { hedef: { tur: "cikartma", kim: "" }, id })).buffer));
    return cikartmaResmi(v, cik.urls);
  }
  async function cikartmaSil(y, c) {
    if (!(await onayla("Çıkartma silinsin mi?", "Çıkartma yalnızca senin çıkartmalarından kalkar; gönderdiğin sohbetlerde kalır.", "Sil"))) return;
    try { await invoke("cikartma_sil", { id: c.id }); } catch (e) { uyar(e); }
    cik.degisti = true;
    cik.resimler.delete(c.id);
    if (acikPanel === y) y.panelAc("cikartma");
  }

  // ── Yazışma penceresi: doğrudan mesajlar ve ekip sohbeti ─────
  const yz = { hedef: null, akis: null, yazar: null, jeton: 0, taslak: new Map() };
  const ekibi = (h) => (h?.tur === "ekip" ? ek.d.ekipler.find((e) => e.id === h.kim) : null);
  const kisisi = (h) => (h?.tur === "hat" ? hat.d?.sohbetler.find((s) => s.no === h.kim) : null);
  const yazismaAdi = (h) => (h.tur === "ekip" ? ekibi(h)?.ad : kisiAdi(h.kim) || kisisi(h)?.ad) || h.kim;

  /** Yazışmada bırakılan tepkiyi o kişi ya da ekipteki herkes görür. Ekip görüşmesinde gönderilmiş dosyayı ekip bilmez: null. */
  function yazismaTepki(hedef, m) {
    if (hedef.tur === "ekip" && !m.ekip) return null;
    return (e) => invoke("yazisma_tepki", { hedef, kimden: m.kimden, zaman: m.zaman, benim: m.benim, ekip: !!m.ekip, e });
  }

  /** Yazışmanın bir sayfasını okuyup listenin başına koyar. */
  async function yazismaSayfa(akis, hedef, gecerli) {
    const s = await invoke("yazisma_oku", { hedef, once: akis.ilk ? [akis.ilk.kimden, akis.ilk.zaman] : null });
    if (gecerli()) akis.basa(s.mesajlar, s.dahasi ? (g) => yazismaSayfa(akis, hedef, g) : null, s.fotolar);
  }

  /** Yazışmada (`h` null olabilir) mesajı yazanın fotoğrafı: doğrudan mesajlarda karşıdaki kişi, ekipte o üye */
  function yazanFotosu(h, m) {
    if (h?.tur === "hat") return hatFoto(h.kim);
    const e = ekibi(h), u = e?.uyeler.find((x) => x.id === m.kimden);
    return u ? ekipGorseli(e, u) : null;
  }
  /** Birinin fotoğrafı geldi ya da değişti. */
  function fotolar() {
    for (const a of [yz.akis, chat.akis, gz.akis]) a?.fotolar();
    if (yz.hedef) yazismaFoto();
  }
  function yazismaFoto() {
    const h = yz.hedef, av = $("yz-avatar"), url = h.tur === "hat" ? hatFoto(h.kim) : null, bos = () => putRaw(av, initials(yazismaAdi(h)));
    av.style.setProperty("--h", hue(yazismaAdi(h)));
    if (!url) bos();
    setAvatar(av, url, bos);
  }

  async function yazismaAc(hedef) {
    if (ghost) return;
    if (inCall && ayni(gorusmeYazismasi(), hedef)) return setCallTab(true); // zaten görüşmenin sohbetinde
    const d = $("yz-pencere"), e = hedef.tur === "ekip";
    if (d.open && ayni(yz.hedef, hedef)) { yz.akis.asagi(); return yenile(); }
    yazismaBirak(); // açık pencere öteki yazışmaya geçer: kapatılsaydı "close" olayı ancak bir sonraki çizimde gelir, yenisini boşaltırdı
    yz.hedef = hedef;
    for (const x of ["yz-ara", "yz-goruntulu", "yz-kisi"]) setHidden($(x), e);
    for (const x of ["yz-gir", "yz-sessiz"]) setHidden($(x), !e);
    put($("yz-aciklama"), e ? "Uçtan uca şifreli. Yazdıklarını, görüşmede olsun olmasın ekipteki herkes görür; GOS'u kapalı olanlar açınca görür."
      : "Uçtan uca şifreli; sunucuda saklanmaz. Karşındaki GOS'u açınca ulaşır, o zamana kadar seninki açık kalmalı.");
    yazismaCiz();
    yz.yazar.yaz(yz.taslak.get(hedef.tur + hedef.kim) || "");
    if (!d.open) d.showModal();
    if (!ANDROID) yz.yazar.yazi.focus();
    await yazismaYukle();
    gorunenSoyle();
  }
  async function yazismaYukle() {
    const j = ++yz.jeton;
    bosalt(yz.akis);
    try { await yazismaSayfa(yz.akis, yz.hedef, () => j === yz.jeton); } catch (e) { uyar(e); }
    if (j !== yz.jeton) return;
    setHidden($("yz-bos"), yz.akis.s.length > 0);
    tikle(yz.akis, yz.hedef);
    yz.akis.asagi();
  }
  function yazismaBirak() {
    if (!yz.hedef) return;
    yz.taslak.set(yz.hedef.tur + yz.hedef.kim, yz.yazar.yazi.value);
    yz.jeton++;
    yz.hedef = null;
    birak(yz.yazar, yz.akis);
    gorunenSoyle();
  }
  function yazismaEkle(s) {
    setHidden($("yz-bos"), true);
    yz.akis.ekle(s);
    tikle(yz.akis, yz.hedef);
  }
  /** Sohbet ekrandan kalkıyor: süren kayıt atılır, çalan ses susar, liste boşalır. */
  function birak(yazar, akis) {
    if (kayit.yazar === yazar) kayitBitir("at");
    if (acikPanel === yazar) panelKapat();
    ucanKapat();
    bosalt(akis);
  }
  /** Listeyi boşaltır; içinde çalan sesli mesaj susar. */
  function bosalt(akis) {
    if (cal.kutu && akis.kap.contains(cal.kutu)) sesSustur();
    akis.temizle();
  }

  /** Başlık, düğmeler ve uyarı */
  function yazismaCiz() {
    const h = yz.hedef;
    if (!h) return;
    const not = $("yz-not"), ad = yazismaAdi(h);
    let alt = h.kim, uyari = "";
    if (h.tur === "ekip") {
      const e = ekibi(h);
      if (!e) return $("yz-pencere").close(); // ekipten çıkıldı
      const gorusmede = e.uyeler.filter((u) => u.oda).length, cevrimici = e.uyeler.filter((u) => u.hal !== "yok").length;
      alt = gorusmede ? t("{0} kişi görüşmede", gorusmede) : t("{0}/{1} çevrimiçi", cevrimici, e.uyeler.length);
      const s = $("yz-sessiz");
      simgeYaz(s, e.sessiz ? "i-bell-off" : "i-bell");
      s.title = tx(e.sessiz ? "Bildirimleri aç" : "Bildirimleri sustur");
      s.setAttribute("aria-label", s.title);
      s.setAttribute("aria-pressed", String(e.sessiz));
      const eski = e.uyeler.filter((u) => u.eski).map((u) => u.ad);
      if (eski.length) uyari = t("Bu sohbeti göremiyor, GOS'u güncellemesi gerek: {0}", eski.join(", "));
    } else {
      const kb = $("yz-kisi"), kayitli = kisiAdi(h.kim);
      kb.title = tx(kayitli ? "Düzenle" : "Rehbere kaydet");
      kb.setAttribute("aria-label", kb.title);
      simgeYaz(kb, kayitli ? "i-gear" : "i-user");
      $("yz-ara").disabled = $("yz-goruntulu").disabled = inCall && !!room?.hat;
      if (hat.d?.eski.includes(h.kim)) uyari = "Karşındaki eski bir GOS sürümü kullanıyor: sesli mesajların ve kendi yaptığın çıkartmalar onda açılmaz.";
    }
    yazismaFoto();
    putRaw($("yz-ad"), ad);
    putRaw($("yz-alt"), alt);
    $("yz-alt").classList.toggle("mono", h.tur === "hat");
    put(not, uyari);
    setHidden(not, !uyari);
    tikle(yz.akis, h);
  }

  /** Yazdıklarımızın altındaki durum: ulaşmayanlar "bekliyor"; doğrudan mesajlarda en son ulaşan "iletildi". */
  function tikle(akis, h) {
    const bekleyen = new Set(h.tur === "ekip" ? ekibi(h)?.bekleyen : hat.d?.bekleyen.filter((b) => b.no === h.kim).map((b) => b.z));
    let son = null;
    for (const k of akis.s) {
      if (!k.m.benim || k.m.canli || (h.tur === "ekip" && !k.m.ekip)) continue;
      const b = bekleyen.has(k.m.zaman);
      if (!b) son = k;
      tikYaz(k, b ? "kismen" : "", b ? "ulaşmadı · bekliyor" : "");
    }
    if (son && h.tur === "hat") tikYaz(son, "iletildi", "✓ iletildi");
  }
  function tikYaz(k, d, yazi) {
    if (!yazi) { k.tik?.remove(); k.tik = null; return; }
    if (!k.tik) k.box.append((k.tik = el("span", "tick")));
    k.tik.dataset.d = d;
    put(k.tik, yazi);
  }

  // ── Haberler ─────────────────────────────────────────────────
  /** Görüşmenin sohbeti hangi yazışmanın devamı (ekip görüşmesi, doğrudan arama); öteki görüşmelerde null */
  function gorusmeYazismasi() {
    if (!room || ghost) return null;
    return room.ekip ? { tur: "ekip", kim: room.ekip } : room.no ? { tur: "hat", kim: room.no } : null;
  }
  let gorunenSon = null;
  /** Ekranda hangi yazışmanın açık olduğu: ona gelen mesaj okunmuş sayılır, sesi çalmaz. */
  function gorunenSoyle() {
    const bakiyor = !gorunmuyor() && document.hasFocus();
    const h = !bakiyor ? null : yz.hedef || (inCall && chat.tab ? gorusmeYazismasi() : null);
    if (h === gorunenSon || ayni(h, gorunenSon)) return;
    gorunenSon = h;
    invoke("yazisma_gorunen", { hedef: h }).then(ekipYenile).catch(() => {});
  }

  function haber(h) {
    if (ayni(yz.hedef, h) && h.satir) yazismaEkle(h.satir);
    if (inCall && ayni(gorusmeYazismasi(), h) && h.satir) gorusmeMesaji(h.satir);
    for (const a of [ayni(yz.hedef, h) && yz.akis, inCall && ayni(gorusmeYazismasi(), h) && chat.akis]) {
      if (a && h.tepki) a.tepki(h.tepki);
      if (a && h.ek) a.ek(h.ek);
    }
  }
  /** Pencere yeniden göründü: gizliyken gelenler sayfaya bildirilmemişti. */
  function yenile() {
    for (const [hedef, akis] of [[yz.hedef, yz.akis], [inCall && gorusmeYazismasi(), chat.akis]]) {
      if (!hedef) continue;
      const no = akis.no;
      invoke("yazisma_oku", { hedef, once: null }).then((s) => {
        if (no !== akis.no) return;
        if (!akis.yenile(s.mesajlar, s.fotolar)) return akis === yz.akis ? yazismaYukle() : gecmisGoster();
        if (akis === yz.akis) setHidden($("yz-bos"), akis.s.length > 0);
        tikle(akis, hedef);
      }).catch(() => {});
    }
  }

  /** Mesajın tek satırlık özeti (bildirimler) */
  const OZET = { ses: "Sesli mesaj", cikartma: "Çıkartma" };
  function ozet(m) {
    if (m.dosya) return m.dosya.ozel ? tx(OZET[m.dosya.ozel.tur]) : "📎 " + m.dosya.ad;
    return m.cikartma ? `${m.metin} ${tx(OZET.cikartma)}` : (m.metin || "…").slice(0, 70);
  }
  /** Ekranda olmayan bir yazışmaya mesaj geldi (gui/src/ekip.rs, Bildirim) */
  function bildir(b) {
    const h = { tur: b.tur === "mesaj" ? "hat" : "ekip", kim: b.kim };
    if (ayni(yz.hedef, h)) return;
    const kim = b.tur === "mesaj" ? kisiAdi(b.kim) || b.ad : `${b.ekip} · ${b.ad}`;
    toast(`${kim}: ${b.ne ? tx(OZET[b.ne]) : b.metin || "…"}`, "", true, () => yazismaAc(h));
  }

  /** Ekiplerin ya da rehberin durumu değişti (ekip.js, ekipYenile) */
  function durumDegisti() {
    if (gorunmuyor()) return;
    yazismaCiz();
    fotolar();
    const simdiki = inCall ? gorusmeYazismasi() : null;
    if (simdiki) tikle(chat.akis, simdiki);
    // Görüşmedeyken ekip ve kişi listeleri görünmez: bekleyen mesajlar tek satırda
    const l = !inCall || ghost ? [] : [
      ...ek.d.ekipler.filter((e) => !e.sessiz).map((e) => ({ tur: "ekip", kim: e.id, n: e.okunmamis })),
      ...(hat.d?.sohbetler || []).map((s) => ({ tur: "hat", kim: s.no, n: s.okunmamis })),
    ].filter((x) => x.n && !ayni(x, simdiki) && !ayni(x, yz.hedef));
    const b = $("obur-mesaj");
    setHidden(b, !l.length);
    if (!l.length) return;
    b.hedef = l[0];
    putRaw($("obur-ad"), l.map(yazismaAdi).join(", "));
    const n = l.reduce((a, x) => a + x.n, 0);
    put($("obur-sayi"), n === 1 ? "Yeni mesaj" : t("{0} yeni mesaj", n));
  }

  function basla() {
    yz.akis = new Akis($("yz-liste"), {
      kaydir: $("yz-mesajlar"),
      gun: () => true,
      kaynak: () => yz.hedef,
      foto: (m) => yazanFotosu(yz.hedef, m),
      tepki: (m) => yazismaTepki(yz.hedef, m),
      dosya: (m, a) => saklananDosya(m, a.urls),
    });
    yz.yazar = new Yazar($("yz-pencere").querySelector(".composer"), {
      hedef: () => yz.hedef,
      gonderildi: (s) => { if (s && yz.hedef) yazismaEkle(s); ekipYenile(); },
    });
    $("yz-pencere").addEventListener("close", (e) => { if (!e.target.open) yazismaBirak(); });
    for (const [id, goruntulu] of [["yz-ara", false], ["yz-goruntulu", true]]) {
      $(id).addEventListener("click", () => { const no = yz.hedef.kim; $("yz-pencere").close(); hatAra(no, goruntulu); });
    }
    $("yz-gir").addEventListener("click", () => { const id = yz.hedef.kim; $("yz-pencere").close(); ekipGir(id); });
    $("yz-sessiz").addEventListener("click", () => { const e = ekibi(yz.hedef); invoke("ekip_sessiz", { id: e.id, acik: !e.sessiz }).then(ekipYenile).catch(uyar); });
    $("yz-kisi").addEventListener("click", () => {
      const no = yz.hedef.kim, ad = kisiAdi(no);
      kisiPencere({ no, ad: ad || kisisi(yz.hedef)?.ad || "" }, !!ad);
    });
    $("yz-sil").addEventListener("click", async () => {
      const h = yz.hedef;
      const yazi = h.tur === "ekip" ? "Ekip sohbeti ve ekip görüşmelerindeki sohbet bu cihazdan silinir. Geri alınamaz; ekiptekilerin kayıtlarını etkilemez."
        : "Bu kişiyle yazışmalar ve görüşmelerdeki sohbet bu cihazdan silinir; henüz ulaşmamış mesajların gönderilmez. Geri alınamaz; karşındakinin kayıtlarını etkilemez.";
      if (!(await onayla("Yazışma silinsin mi?", yazi, "Sil"))) return;
      try { await invoke("yazisma_sil", { hedef: h }); } catch (e) { uyar(e); }
      if (ayni(h, yz.hedef)) yazismaYukle();
      ekipYenile();
    });
    $("obur-mesaj").addEventListener("click", (e) => yazismaAc({ tur: e.currentTarget.hedef.tur, kim: e.currentTarget.hedef.kim }));
    try { window.__TAURI__.event.listen("yazisma", (e) => haber(e.payload)); } catch {}
    document.addEventListener("dil", yazismaCiz);
  }

  return {
    basla, Akis, Yazar, GORUSME, birak, bosalt, yazismaAc, yazismaSayfa, yazismaTepki, gorusmeYazismasi, gorunenSoyle, yenile, tikle, ozet, bildir,
    durumDegisti, yazanFotosu, fotolar,
    /** Telefonun geri tuşu: açık kutu, panel ya da süren kayıt kapanır. */
    geri: () => ucanKapat() || panelKapat() || (kayit.hal !== "yok" && (kayitBitir("at"), true)),
  };
})();
