"""Emoji seçicisinin listesini ve arama sözcüklerini Unicode'un verisinden üretir (gui/ui/emoji/).

Ubuntu/Debian'da, depo kökünde:
    sudo apt install unicode-data unicode-cldr-core
    python3 araclar/emoji_listesi.py
"""
import re
import xml.etree.ElementTree as ET
from pathlib import Path

VERI = Path("/usr/share/unicode")
HEDEF = Path("gui/ui/emoji")
DILLER = ["tr", "en", "de", "ru", "zh"]
# Seçicideki bölüm: (adı, simgesi, emoji-test.txt'teki grupları)
BOLUMLER = [
    ("Yüzler ve kişiler", "😀", ["Smileys & Emotion", "People & Body"]),
    ("Hayvanlar ve doğa", "🐻", ["Animals & Nature"]),
    ("Yiyecek ve içecek", "🍔", ["Food & Drink"]),
    ("Etkinlikler", "⚽", ["Activities"]),
    ("Seyahat ve yerler", "🚗", ["Travel & Places"]),
    ("Nesneler", "💡", ["Objects"]),
    ("Simgeler", "❤️", ["Symbols"]),
    ("Bayraklar", "🏁", ["Flags"]),
]
# unicode-data paketi 15.1'de kaldı; sonrakiler: (emoji, sürümü, hangisinin ardından)
YENILER = [
    ("🫩", 16, "😴"), ("🫪", 17, "🤯"), ("🫯", 17, "💥"), ("🫆", 16, "👣"), ("🫈", 17, "🧌"),
    ("🫍", 17, "🐋"), ("🪾", 16, "🍄"), ("🫜", 16, "🫛"), ("🫟", 16, "🎨"), ("🛘", 17, "🌋"),
    ("🪉", 16, "🪈"), ("🪊", 17, "🎺"), ("🪎", 17, "🗝️"), ("🪏", 16, "⛏️"), ("🇨🇶", 16, "🇨🇵"),
]
TON = "\U0001F3FD"
TONLAR = [chr(c) for c in range(0x1F3FB, 0x1F400)]


def yalin(e):
    """CLDR'nin anahtarlarında görünüm seçicisi (FE0F) yoktur."""
    return e.replace("\ufe0f", "")


def oku():
    """Grup → [(emoji, sürümü)], ten rengi verilebilenler"""
    gruplar, tonlu, grup = {}, set(), None
    for s in (VERI / "emoji/emoji-test.txt").read_text(encoding="utf-8").splitlines():
        if m := re.match(r"# group: (.+)", s):
            grup = gruplar.setdefault(m[1], [])
        elif m := re.match(r"([0-9A-F ]+?)\s*; fully-qualified\s*# \S+ E([\d.]+)", s):
            e = "".join(chr(int(k, 16)) for k in m[1].split())
            tonlar = {c for c in e if c in TONLAR}
            if not tonlar:
                grup.append((e, float(m[2])))
            elif tonlar == {TON}:
                tonlu.add(yalin(e.replace(TON, "")))
    return gruplar, tonlu


def adlar(dil):
    """emoji → adı ve arama sözcükleri ("ad|sözcük|…")"""
    ad, soz = {}, {}
    for klasor in ["annotations", "annotationsDerived"]:
        for a in ET.parse(VERI / f"cldr/common/{klasor}/{dil}.xml").iter("annotation"):
            (ad if a.get("type") == "tts" else soz).setdefault(a.get("cp"), a.text)
    return {e: "|".join(dict.fromkeys([a, *(x.strip() for x in soz.get(e, "").split("|") if x.strip())])) for e, a in ad.items()}


gruplar, tonlu = oku()
bolumler = []
for ad, simge, gl in BOLUMLER:
    l = [x for g in gl for x in gruplar[g]]
    for e, surum, sonra in YENILER:
        yer = next((i for i, x in enumerate(l) if x[0] == sonra), None)
        if yer is not None:
            l.insert(yer + 1, (e, surum))
    bolumler.append((ad, simge, l))
hepsi = [e for *_, l in bolumler for e, _ in l]
assert all(e in hepsi for e, *_ in YENILER) and len(set(hepsi)) == len(hepsi)

HEDEF.mkdir(exist_ok=True)
BAS = "// araclar/emoji_listesi.py üretir, elle değiştirme. Veri: Unicode (LICENSE.txt)\n"
with open(HEDEF / "liste.js", "w", encoding="utf-8", newline="\n") as f:
    f.write(BAS + "// \"+\": ten rengi verilebilir; \"@16\": Unicode'un o sürümüyle geldi, eski yazı tiplerinde yoktur\n")
    f.write("window.GOS_EMOJI = { ad: {}, bolumler: [\n")
    for ad, simge, l in bolumler:
        satir = " ".join(e + ("+" if yalin(e) in tonlu else "") + (f"@{s:g}" if s >= 13 else "") for e, s in l)
        f.write(f'  ["{ad}", "{simge}", "{satir}"],\n')
    f.write("] };\n")
for dil in DILLER:
    a = adlar(dil)
    eksik = [e for e in hepsi if yalin(e) not in a]
    with open(HEDEF / f"{dil}.js", "w", encoding="utf-8", newline="\n") as f:
        f.write(BAS + "// Listedeki sırayla: adı|arama sözcükleri\n")
        f.write(f"GOS_EMOJI.ad.{dil} = `" + "\n".join(a.get(yalin(e), "") for e in hepsi) + "`.split(\"\\n\");\n")
    print(dil, (HEDEF / f"{dil}.js").stat().st_size, "eksik:", eksik)
lisans = Path("/usr/share/doc/unicode-cldr-core/copyright").read_text(encoding="utf-8")
lisans = re.search(r"^Copyright: (.+?)$.*?License:   Unicode-License-V3\n(.+?)(?=^\S|\Z)", lisans, re.S | re.M)
metin = re.sub(r"^ \.?", "", lisans[2], flags=re.M).strip()
(HEDEF / "LICENSE.txt").write_text(f"UNICODE LICENSE V3\n\nCOPYRIGHT AND PERMISSION NOTICE\n\nCopyright © {lisans[1]}\n\n{metin}\n", encoding="utf-8")
print(len(hepsi), "emoji;", [len(l) for *_, l in bolumler])
