"use strict";
// İzleme penceresi, Linux (WebKitGTK): kareler ağdan "Annex B" düzeninde gelir (birimler 00 00 01 ile ayrılır).
// Windows'taki WebView2 bunu olduğu gibi çözer; WebKitGTK yalnızca MP4 düzenini kabul eder: her birimin önünde
// uzunluğu, dizi başlıkları da ayrıca `description` içinde. AV1'de dönüşüm gerekmez.
window.webkitKare = (() => {
  /** Annex B → birimler (ayraçsız) */
  function birimler(d) {
    const r = [];
    let b = -1;
    for (let i = 0; i + 2 < d.length; i++) {
      if (d[i] || d[i + 1] || d[i + 2] !== 1) continue;
      if (b >= 0) r.push(d.subarray(b, i > b && !d[i - 1] ? i - 1 : i));
      b = i + 3;
      i += 2;
    }
    if (b >= 0) r.push(d.subarray(b));
    return r;
  }

  const h264Tur = (x) => x[0] & 31;
  const hevcTur = (x) => (x[0] >> 1) & 63;
  const iki = (n) => [n >> 8, n & 255];

  /**
   * H.264 SPS'ine "kareler sırasıyla gelir" bilgisini (VUI bitstream_restriction) yazar. Çoğu kodlayıcı yazmıyor;
   * o zaman çözücü, yeniden sıralama olabilir diye 4-5 kare bekletiyor (ölçülen: 147 ms → 3 ms). Yayınlarımızda
   * B karesi yoktur. Beklenmedik bir SPS'e dokunulmaz.
   */
  function spsSirali(s) {
    const b = [];
    for (let i = 1; i < s.length; i++) {
      if (i > 2 && s[i] === 3 && !s[i - 1] && !s[i - 2]) continue; // kaçış baytı
      for (let j = 7; j >= 0; j--) b.push((s[i] >> j) & 1);
    }
    let k = 0;
    const u = (n) => { let v = 0; while (n--) { if (k >= b.length) throw new Error("SPS"); v = v * 2 + b[k++]; } return v; };
    const ue = () => { let n = 0; while (!u(1)) if (++n > 31) throw new Error("SPS"); return 2 ** n - 1 + u(n); };
    const profil = u(8);
    u(16); ue();
    if ([100, 110, 122, 244, 44, 83, 86, 118, 128].includes(profil)) {
      if (ue() === 3) u(1);
      ue(); ue(); u(1);
      if (u(1)) return s; // ölçekleme tabloları
    }
    ue();
    const poc = ue();
    if (poc === 0) ue();
    else if (poc === 1) { u(1); ue(); ue(); for (let n = ue(); n > 0; n--) ue(); }
    const ref = ue();
    u(1); ue(); ue();
    if (!u(1)) u(1);
    u(1);
    if (u(1)) { ue(); ue(); ue(); ue(); }
    const y = b.slice(0, k);
    const yu = (v, n) => { while (n--) y.push(Math.floor(v / 2 ** n) & 1); };
    const yue = (v) => { const n = Math.floor(Math.log2(v + 1)); yu(0, n); yu(v + 1, n + 1); };
    if (u(1)) {
      // Var olan VUI aynen alınır, yalnızca son bölümü (varsa) değişir
      if (u(1) && u(8) === 255) u(32);
      if (u(1)) u(1);
      if (u(1)) { u(4); if (u(1)) u(24); }
      if (u(1)) { ue(); ue(); }
      if (u(1)) u(65);
      const hrd = () => { if (!u(1)) return 0; const n = ue(); u(8); for (let i = 0; i <= n; i++) { ue(); ue(); u(1); } u(20); return 1; };
      if (hrd() + hrd()) u(1);
      u(1);
      y.push(...b.slice(y.length, k));
    } else {
      y.push(1);
      yu(0, 8);
    }
    yu(3, 2); // bitstream_restriction_flag, motion_vectors_over_pic_boundaries_flag
    yue(0); yue(0); yue(16); yue(16);
    yue(0); yue(ref); // max_num_reorder_frames, max_dec_frame_buffering
    y.push(1);
    while (y.length % 8) y.push(0);
    const o = [s[0]];
    let sifir = 0;
    for (let i = 0; i < y.length; i += 8) {
      const v = y.slice(i, i + 8).reduce((a, x) => a * 2 + x, 0);
      if (sifir >= 2 && v < 4) { o.push(3); sifir = 0; }
      sifir = v ? 0 : sifir + 1;
      o.push(v);
    }
    return new Uint8Array(o);
  }

  const dizi = (l) => l.flatMap((x) => [...iki(x.length), ...x]);

  /** H.264 dizi başlıkları (`avcC`) */
  function avcC(d) {
    const n = birimler(d);
    const sps = n.filter((x) => h264Tur(x) === 7).map((x) => { try { return spsSirali(x); } catch { return x; } });
    const pps = n.filter((x) => h264Tur(x) === 8);
    const s = sps[0];
    return new Uint8Array([1, s[1], s[2], s[3], 255, 224 | sps.length, ...dizi(sps), pps.length, ...dizi(pps)]);
  }

  /** HEVC dizi başlıkları (`hvcC`): 8 bit, 4:2:0 */
  function hvcC(d) {
    const n = birimler(d);
    const s = []; // SPS'in başı (kaçış baytları çıkarılmış): katman bilgisi ve 12 baytlık profil/düzey
    let atla = false;
    for (const b of n.find((x) => hevcTur(x) === 33).subarray(2, 24)) {
      const i = s.length;
      if (b === 3 && i > 1 && !s[i - 1] && !s[i - 2] && !atla) { atla = true; continue; }
      atla = false;
      s.push(b);
    }
    const katman = ((s[0] >> 1) & 7) + 1;
    const bolum = [32, 33, 34].flatMap((t) => { const x = n.filter((y) => hevcTur(y) === t); return [128 | t, ...iki(x.length), ...dizi(x)]; });
    return new Uint8Array([1, ...s.slice(1, 13), 240, 0, 252, 253, 248, 248, 0, 0, (katman << 3) | ((s[0] & 1) << 2) | 3, 3, ...bolum]);
  }

  return {
    /** Anahtar kareden çözücü ayarının `description`ı (AV1'de yok) */
    baslik: (d, codec) => (codec.startsWith("avc1") ? avcC(d) : codec.startsWith("hev1") ? hvcC(d) : undefined),
    /** Karenin MP4 düzenindeki hâli */
    kare(d, codec) {
      if (codec.startsWith("av01")) return d;
      let n = birimler(d);
      // SPS/PPS yalnızca `description`dan okunsun: içeridekinde sıralama bilgisi yok
      if (codec.startsWith("avc1")) n = n.filter((x) => h264Tur(x) !== 7 && h264Tur(x) !== 8);
      const o = new Uint8Array(n.reduce((a, x) => a + 4 + x.length, 0));
      const v = new DataView(o.buffer);
      let i = 0;
      for (const x of n) {
        v.setUint32(i, x.length);
        o.set(x, i + 4);
        i += 4 + x.length;
      }
      return o;
    },
  };
})();
