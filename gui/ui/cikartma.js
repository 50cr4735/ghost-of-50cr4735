// GOS'la gelen çıkartmalar: çizimleri (SVG) ve kıpırtıları (style.css'te .c-…). Karşıya yalnızca adları gider
// (src/chat.rs), sesleri Rust'ta üretilir (src/cikartma/ses.rs). Çıkartmayı bilmeyen eski sürüm yerine emojiyi görür.
"use strict";

const CIKARTMALAR = (() => {
  const K = "#17323d", AK = "#f7fcff", GOLGE = "#c6e3ee"; // çizgi, gövde, gövdenin gölgesi
  const KIRMIZI = "#ff4d63", SARI = "#ffcf4a", MAVI = "#5cc8f7", MOR = "#a487ff", YESIL = "#41d092", TURUNCU = "#ff8f35";

  // ── Parçalar ──
  const cizgi = (d, renk = K, en = 3.6) => `<path d="${d}" fill="none" stroke="${renk}" stroke-width="${en}" stroke-linecap="round" stroke-linejoin="round"/>`;
  const dolu = (d, renk = AK, en = 3.6) => `<path d="${d}" fill="${renk}" stroke="${K}" stroke-width="${en}" stroke-linecap="round" stroke-linejoin="round"/>`;
  const leke = (d, renk) => `<path d="${d}" fill="${renk}"/>`;
  const g = (cls, ic, yer = "") => `<g${cls ? ` class="${cls}"` : ""}${yer ? ` transform="${yer}"` : ""}>${ic}</g>`;
  const GOVDE = "M26 101q9.5 16 19 0 9.5 16 19 0 9.5 16 19 0 9.5 16 19 0V52a38 38 0 0 0-76 0z";
  const govde = (renk = AK, golge = GOLGE) => leke(GOVDE, renk) + leke("M72 15a38 38 0 0 1 30 37v49q-4.7 8-9.5 8V57C92.5 37 86 23 72 15z", golge)
    + leke("M36 45c2-9 8-16 16-19 4-1 5 3 2 5-6 3-10 8-12 15-2 4-7 3-6-1z", "#fff") + cizgi(GOVDE);
  const goz = (x, y, r = 5) => `<ellipse cx="${x}" cy="${y}" rx="${r}" ry="${r * 1.35}" fill="${K}"/><circle cx="${x - r * 0.3}" cy="${y - r * 0.55}" r="${r * 0.38}" fill="#fff"/>`;
  const gozler = goz(50, 55) + goz(78, 55);
  const iriGozler = goz(49, 56, 8) + goz(79, 56, 8) + `<circle cx="52" cy="61" r="2" fill="#fff"/><circle cx="82" cy="61" r="2" fill="#fff"/>`;
  const mutluGoz = cizgi("M43 58q7-9 14 0M71 58q7-9 14 0");
  const kapaliGoz = cizgi("M43 55q7 7 14 0M71 55q7 7 14 0");
  const yanak = `<g fill="#ff9db1" opacity=".8"><ellipse cx="40" cy="68" rx="6" ry="3.5"/><ellipse cx="88" cy="68" rx="6" ry="3.5"/></g>`;
  const gulus = cizgi("M56 68q8 8 16 0");
  const kahkaha = dolu("M50 66h28q1 21-14 21T50 66z", "#8f2338") + leke("M55 80q9-7 18 0-3 5.5-9 5.5T55 80z", "#ff8093");
  const kolSol = dolu("M28 68c-9 2-16 9-15 16 7 4 13 0 17-6");
  const kolSag = dolu("M100 68c9 2 16 9 15 16-7 4-13 0-17-6");
  const KALP = "M0 11C-14 2-14-9-6-11-3-11 0-9 0-6 0-9 3-11 6-11 14-9 14 2 0 11z";
  const kalp = (x, y, b, renk = KIRMIZI) => `<path d="${KALP}" transform="translate(${x} ${y}) scale(${b})" fill="${renk}" stroke="${K}" stroke-width="${3.2 / b}" stroke-linejoin="round"/>`;
  const parilti = (x, y, b, renk = SARI) => `<path d="M0-9q1.3 7.7 9 9-7.7 1.3-9 9-1.3-7.7-9-9 7.7-1.3 9-9z" transform="translate(${x} ${y}) scale(${b})" fill="${renk}"/>`;
  const damla = (x, y, b = 1) => `<path d="M0-8C5-1 6 1 6 4A6 6 0 0 1-6 4C-6 1-5-1 0-8z" transform="translate(${x} ${y}) scale(${b})" fill="${MAVI}" stroke="${K}" stroke-width="${2.6 / b}" stroke-linejoin="round"/>`;
  const nota = (x, y, renk) => `<g transform="translate(${x} ${y})" fill="${renk}"><ellipse cx="-4" cy="8" rx="4.6" ry="3.6"/><path d="M-1.6 8.5V-9l11-3v13" fill="none" stroke="${renk}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><ellipse cx="7" cy="4.5" rx="4.6" ry="3.6"/></g>`;
  const basparmak = dolu("M86 88c1-8 8-12 8-22 0-8 12-8 13 1 .5 6-1.5 9-2.5 13H117c7 0 8 8 3 9.5 4 2 3.5 8-1 9 3 2.5 2 7.5-2.5 8 1.5 4-1 7-5.5 7H96c-6 0-10-3-10-8z")
    + cizgi("M120 89.5h-9M119 98.5h-8M116.5 106.5h-7", K, 2.6);

  // ── Çıkartmalar: adı → [emoji, sesli mi, çizim] ──
  const l = {
    selam: ["👋", false, g("c-salla", dolu("M94 74c12-5 15-16 15-30 0-8 13-8 13 1 0 21-10 34-27 41z")) + govde() + gozler + yanak + gulus + kolSol
      + g("c-parla", cizgi("M109 26q-1-7-6-11M122 27q3-6 1-13", SARI))],
    gulme: ["😂", true, g("c-titre", govde() + cizgi("M42 48l13 7-13 7M86 48l-13 7 13 7") + yanak + kahkaha + kolSol + kolSag)
      + g("c-sol", damla(20, 52, 1.1)) + g("c-sag", damla(108, 52, 1.1))],
    sevgi: ["😍", false, govde() + g("c-nabiz", kalp(49, 54, 0.95)) + g("c-nabiz", kalp(79, 54, 0.95)) + dolu("M53 71h22q0 13-11 13T53 71z", "#8f2338") + kolSol + kolSag
      + g("c-yuksel", kalp(16, 34, 0.6)) + g("c-yuksel c-2", kalp(112, 26, 0.75))],
    kalp: ["❤️", true, govde() + mutluGoz + yanak + g("c-nabiz", kalp(64, 90, 2.35) + leke("M43 77c1-6 5-9 10-9 3 0 3 4 0 5-3 .6-5 3-6 6-1 2-4 1-4-2z", "#ffb3bd"))
      + dolu("M27 76c8-3 17 0 18 7 0 6-9 8-18 5z") + dolu("M101 76c-8-3-17 0-18 7 0 6 9 8 18 5z")],
    uzgun: ["😢", true, govde() + cizgi("M40 45q8-1 13-6M88 45q-8-1-13-6") + iriGozler + cizgi("M56 79q8-8 16 0") + kolSol + kolSag + g("c-dus", damla(40, 76, 1.05)) + g("c-dus c-2", damla(88, 76, 1.05))],
    kizgin: ["😡", true, g("c-puf", dolu("M13 24c-5-1-7-8-1-10 1-6 10-6 12-1 6 0 7 8 1 10-3 3-9 4-12 1z", "#e8f3f8", 3)) + g("c-puf", dolu("M103 24c-5-1-7-8-1-10 1-6 10-6 12-1 6 0 7 8 1 10-3 3-9 4-12 1z", "#e8f3f8", 3))
      + g("c-titre", govde("#ff8574", "#e55f51") + cizgi("M39 43l17 9M89 43l-17 9", K, 4.6) + goz(50, 60, 4.6) + goz(78, 60, 4.6)
      + dolu("M50 75q0-5 5-5h18q5 0 5 5v4q0 5-5 5H55q-5 0-5-5z", "#fff", 3.2) + cizgi("M50 77h28M59.5 70v14M68.5 70v14", K, 2.4) + dolu("M28 70c-10 0-16 7-14 14 7 4 14-1 17-7", "#ff8574") + dolu("M100 70c10 0 16 7 14 14-7 4-14-1-17-7", "#ff8574"))],
    saskin: ["😮", true, g("c-sicra", govde() + cizgi("M40 37q8-6 15-3M88 37q-8-6-15-3") + `<g fill="#fff" stroke="${K}" stroke-width="3.2"><circle cx="49" cy="54" r="9.5"/><circle cx="79" cy="54" r="9.5"/></g><g fill="${K}"><circle cx="49" cy="54" r="3.6"/><circle cx="79" cy="54" r="3.6"/></g>`
      + `<ellipse cx="64" cy="80" rx="7.5" ry="10" fill="#8f2338" stroke="${K}" stroke-width="3.4"/>` + dolu("M28 84c-9-2-13-10-10-17 8-1 14 4 16 11") + dolu("M100 84c9-2 13-10 10-17-8-1-14 4-16 11"))
      + g("c-parla", cizgi("M14 20l7 13M114 20l-7 13M6 40l12 5M122 40l-12 5", SARI, 4.4))],
    uyku: ["😴", false, g("c-nefes", govde() + kapaliGoz + yanak + `<ellipse cx="64" cy="75" rx="4.5" ry="5.5" fill="#8f2338" stroke="${K}" stroke-width="3"/>` + kolSol + kolSag)
      + g("c-balon", `<circle cx="80" cy="77" r="9" fill="#bfe9ff" fill-opacity=".85" stroke="${K}" stroke-width="2.6"/><path d="M75 74q1-3 4-4" fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round"/>`)
      + g("c-yuksel", cizgi("M100 34h10l-10 12h10", MOR, 4)) + g("c-yuksel c-2", cizgi("M113 11h12l-12 14h12", MOR, 4.6))],
    kutlama: ["🎉", true, g("", govde() + mutluGoz + yanak + kahkaha + kolSol + kolSag + dolu("M40 25L70-9 89 21q-25-9-49 4z", MOR) + leke("M57 9l17-10 5 8-31 12zM45 22l38-9 4 6q-22-7-44 5z", SARI) + cizgi("M40 25L70-9 89 21q-25-9-49 4z")
      + `<circle cx="70" cy="-9" r="6" fill="${KIRMIZI}" stroke="${K}" stroke-width="3"/>`, "translate(0 17) scale(.98)")
      + g("c-dokul", leke("M12 22l7-3 3 7-7 3z", KIRMIZI) + leke("M104 14l8 2-2 8-8-2z", SARI) + leke("M20 48l6-5 5 6-6 5z", YESIL)) + g("c-dokul c-2", leke("M112 44l7 4-4 7-7-4z", MAVI) + leke("M30 6l8 1-1 8-8-1z", SARI) + leke("M96 34l6 5-5 6-6-5z", KIRMIZI) + cizgi("M8 66q5-4 3 3t4 3M118 68q-5-3-2 3t-3 4", MOR, 3.4))],
    onay: ["👍", false, govde() + goz(50, 55) + cizgi("M71 57q7-8 14 0") + yanak + cizgi("M54 68q9 10 19 0") + kolSol + g("c-onay", basparmak)],
    olmaz: ["👎", false, g("c-hayir", govde() + cizgi("M41 44h14M73 44h14") + gozler + cizgi("M55 76q9-7 18 0") + kolSol) + g("c-olmaz", g("", basparmak, "matrix(1 0 0 -1 0 178)"))],
    havali: ["😎", false, govde() + yanak + cizgi("M56 76q9 6 17-3") + kolSol + kolSag
      + g("c-gozluk", leke("M33 45h62l-1 7c-1 11-7 16-14 16-8 0-12-6-13-13-1-3-5-3-6 0-1 7-5 13-13 13-7 0-13-5-14-16z", K) + cizgi("M42 52l6 10M50 52l4 7M75 52l6 10M83 52l4 7", "#6f94a6", 2.6)) + g("c-parla", parilti(98, 38, 1))],
    dusunen: ["🤔", false, govde() + cizgi("M41 45q7-3 13 1M73 39q8-5 14 1") + `<g fill="#fff" stroke="${K}" stroke-width="3"><circle cx="50" cy="57" r="7.5"/><circle cx="79" cy="55" r="7.5"/></g><g fill="${K}"><circle cx="52.5" cy="54.5" r="3.4"/><circle cx="81.5" cy="52.5" r="3.4"/></g>`
      + cizgi("M57 76q7-4 14 0") + dolu("M42 101c-4-9 1-16 9-15 1-5 8-5 9 0l7 1c5 1 5 7 0 7h-8c-2 8-11 12-17 7z") + g("c-nabiz", cizgi("M103 17c1-9 16-9 16 1 0 7-8 7-8 14", MOR, 5) + `<circle cx="111" cy="42" r="3.4" fill="${MOR}"/>`)],
    kahve: ["☕", false, govde() + mutluGoz + yanak + gulus + g("c-buhar", cizgi("M55 76q-5-5 0-9M66 76q-5-5 0-9M77 76q-5-5 0-9", "#8fb4c4", 3.4), "translate(-2 3)")
      + dolu("M44 82h40v16q0 11-11 11H55q-11 0-11-11z", TURUNCU) + dolu("M84 87h5q8 0 8 7t-8 7h-5") + leke("M47 85h34v4H47z", "#6b3a1c") + dolu("M27 82c8-4 17-1 18 6 0 6-9 8-18 5z") + dolu("M101 80c-6-3-12-1-12 4s6 7 12 6z")],
    oyun: ["🎮", true, govde() + cizgi("M41 44l13 5M87 44l-13 5") + gozler + cizgi("M56 69h16") + leke("M60 70h8v4q0 4-4 4t-4-4z", "#ff8093")
      + dolu("M42 82h44c9 0 12 6 14 15 2 11-2 15-7 15-6 0-8-10-14-10H49c-6 0-8 10-14 10-5 0-9-4-7-15 2-9 5-15 14-15z", "#39486b") + cizgi("M44 92h10M49 87v10", "#fff", 3.4)
      + g("c-tus", `<circle cx="78" cy="87" r="3.2" fill="${SARI}"/><circle cx="84" cy="93" r="3.2" fill="${KIRMIZI}"/>`) + g("c-tus c-2", `<circle cx="72" cy="93" r="3.2" fill="${YESIL}"/><circle cx="78" cy="98" r="3.2" fill="${MAVI}"/>`)
      + dolu("M22 48c-7 0-7 18 0 18h6V48z", KIRMIZI) + dolu("M106 48c7 0 7 18 0 18h-6V48z", KIRMIZI) + cizgi("M24 47C22-2 106-2 104 47", K, 5)],
    muzik: ["🎧", true, g("c-salin", govde() + kapaliGoz + yanak + gulus + kolSol + kolSag + dolu("M22 45c-9 0-9 23 0 23h7V45z", MOR) + dolu("M106 45c9 0 9 23 0 23h-7V45z", MOR) + cizgi("M24 45C22-4 106-4 104 45", K, 8) + cizgi("M24 45C22-4 106-4 104 45", MOR, 3))
      + g("c-yuksel", nota(13, 26, KIRMIZI)) + g("c-yuksel c-2", nota(114, 20, YESIL))],
    ates: ["🔥", false, g("c-alev", dolu("M64 122C22 122 8 96 14 70c2-11 10-14 10-28 7 4 10 9 11 15 5-14 3-29 17-49 2 13 10 18 14 28 3-5 4-10 3-16 12 11 14 24 14 36 4-4 5-8 5-14 14 12 26 26 26 42 0 24-18 38-50 38z", TURUNCU) + leke("M64 117c-30 0-41-18-37-38 6 1 9 5 11 9 2-14 6-20 14-30 2 9 8 12 12 20 3-4 5-8 5-13 9 7 11 15 12 24 5-2 7-6 8-10 9 20 0 38-25 38z", SARI))
      + g("", govde() + cizgi("M39 43l15 6M89 43l-15 6", K, 4.2) + gozler + dolu("M52 68h24q0 15-12 15T52 68z", "#fff", 3.2) + cizgi("M52.5 73h23M60 68v14M68 68v14", K, 2), "translate(21 34) scale(.67)")],
    alkis: ["👏", true, govde() + mutluGoz + yanak + dolu("M55 66h18q0 11-9 11T55 66z", "#8f2338") + g("c-alkis", dolu("M30 80c4-6 10-6 14-2l18 8c5 3 4 8 0 9 2 5-1 9-6 8-1 5-7 6-12 4-9-3-16-15-14-27z"))
      + g("c-alkis c-karsi", dolu("M98 80c-4-6-10-6-14-2l-18 8c-5 3-4 8 0 9-2 5 1 9 6 8 1 5 7 6 12 4 9-3 16-15 14-27z")) + g("c-parla", cizgi("M14 84l-9-3M16 98l-9 5M114 84l9-3M112 98l9 5", SARI, 4.4))],
    bo: ["👻", true, g("c-bo", dolu("M30 66C16 62 8 48 13 36c3-6 11-3 10 3 0 5 4 9 9 10") + dolu("M98 66c14-4 22-18 17-30-3-6-11-3-10 3 0 5-4 9-9 10") + govde()
      + `<g fill="${K}"><ellipse cx="50" cy="50" rx="8" ry="11"/><ellipse cx="78" cy="50" rx="8" ry="11"/></g><g fill="${KIRMIZI}"><circle cx="51" cy="52" r="3"/><circle cx="77" cy="52" r="3"/></g>`
      + `<ellipse cx="64" cy="81" rx="13" ry="15" fill="${K}"/><path d="M55 70l4 8 4-9zM65 69l4 9 4-8z" fill="#fff"/><path d="M56 89q8-6 16 0-3 6-8 6t-8-6z" fill="${KIRMIZI}"/>`)],
    sus: ["🤫", true, govde() + cizgi("M41 44q7-4 13 0M73 41q8-4 14 1") + gozler + yanak + `<ellipse cx="64" cy="74" rx="5" ry="4.5" fill="#8f2338" stroke="${K}" stroke-width="3"/>` + kolSol
      + g("c-sus", dolu("M58 98V69c0-7 11-7 11 0v17l13 2c8 1 10 6 8 13-2 9-9 12-17 12-9 0-15-5-15-15z") + cizgi("M69 87v8M79 90v7", K, 2.6)) + g("c-parla", cizgi("M100 60q5 5 0 11M109 54q9 11 0 23", "#8fb4c4", 3.8))],
    bekle: ["⏳", false, govde() + cizgi("M42 50h15M71 50h15", K, 4) + leke("M44 52h11q0 9-5.5 9T44 52zM73 52h11q0 9-5.5 9T73 52z", K) + cizgi("M57 74h14") + kolSol
      + g("c-kum", dolu("M83 72h28v6c0 9-8 12-10 16 2 4 10 7 10 16v6H83v-6c0-9 8-12 10-16-2-4-10-7-10-16z", "#e4f5fc") + leke("M88 80h18c-2 5-7 7-9 11-2-4-7-6-9-11zM97 101c5 2 9 5 10 11H87c1-6 5-9 10-11z", SARI) + cizgi("M81 71h32M81 117h32", TURUNCU, 5.4))],
    gece: ["🌙", false, `<path d="M92 12C46 2 6 34 10 78c4 38 46 54 80 34C46 110 38 44 92 12z" fill="${SARI}" stroke="${K}" stroke-width="3.6" stroke-linejoin="round"/><path d="M30 44c-10 18-10 40 4 56" fill="none" stroke="#ffe69a" stroke-width="5" stroke-linecap="round"/>`
      + g("c-nefes", g("", govde() + kapaliGoz + yanak + gulus + dolu("M27 42C30 4 78-10 112 22c4 5 0 10-5 8-6-3-10-3-13-2 5 5 8 9 8 14-22-10-52-10-75 0z", MAVI) + dolu("M25 45c22-13 56-13 78 0l-1 8c-22-12-54-12-76 0z", "#fff") + `<circle cx="111" cy="27" r="7" fill="#fff" stroke="${K}" stroke-width="3.4"/>`, "translate(44 40) scale(.62)"))
      + g("c-parla", parilti(108, 22, 0.9)) + g("c-parla c-2", parilti(119, 46, 0.6) + parilti(22, 14, 0.6))],
    rica: ["🙏", false, govde() + cizgi("M40 43q7-1 12-5M88 43q-7-1-12-5") + iriGozler + yanak + cizgi("M58 73q6-5 12 0") + g("c-rica", dolu("M64 78c-3-3-7-1-7 3l-3 12c-5 2-9 8-9 15l10 5 11-7 11 7 10-5c0-7-4-13-9-15l-3-12c0-4-4-6-7-3z") + cizgi("M64 78v28", K, 2.8))
      + g("c-parla", parilti(108, 28, 0.9) + parilti(18, 36, 0.7))],
    guc: ["💪", false, govde() + leke("M27 38q37-14 74 0v9q-37-13-74 0z", KIRMIZI) + cizgi("M27 38q37-14 74 0M27 47q37-13 74 0", K, 3) + cizgi("M41 52l14 5M87 52l-14 5", K, 4) + goz(50, 62, 4.4) + goz(78, 62, 4.4) + cizgi("M55 76q9 6 18 0") + kolSol
      + g("c-guc", dolu("M92 98c8 5 21 4 27-3 6-8 5-22 1-32l-2-14c6-2 7-9 3-12 0-6-7-9-11-6-5-2-10 1-10 5-5 3-4 11 2 13l1 15c1 5 0 7-2 8-6 3-10 7-11 12") + cizgi("M103 43l5 1M102 37l6 1M101 80c5-6 13-5 16 1", K, 2.6))],
  };
  for (const [ad, x] of Object.entries(l)) l[ad] = { ad, emoji: x[0], sesli: x[1], ic: x[2] };
  return l;
})();

/** Çıkartmanın çizimi; bilinmiyorsa (daha yeni bir GOS'tan) null. */
function cikartmaCiz(ad) {
  const c = Object.hasOwn(CIKARTMALAR, ad) && CIKARTMALAR[ad];
  if (!c) return null;
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 128 128");
  s.setAttribute("class", "cikartma-svg");
  s.setAttribute("role", "img");
  s.setAttribute("aria-label", c.emoji);
  s.innerHTML = c.ic;
  return s;
}

/** Çıkartma birkaç kez kıpırdar, sonra durur: süren animasyon işlemciyi boşuna çalıştırır. */
function cikartmaOynat(svg) {
  svg.classList.remove("oynar");
  void svg.getBoundingClientRect(); // baştan başlasın
  svg.classList.add("oynar");
  clearTimeout(svg.durdur);
  svg.durdur = setTimeout(() => svg.classList.remove("oynar"), 4200);
}
