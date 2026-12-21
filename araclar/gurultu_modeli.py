"""Gürültü bastırma modelini (DeepFilterNet3-LL) uygulamanın kendi biçimine çevirir: src/dfn3ll.bin (bkz. src/dfn.rs)

    python araclar/gurultu_modeli.py DeepFilterNet3_ll_onnx.tar.gz src/dfn3ll.bin

Asıl dosya: https://github.com/Rikorose/DeepFilterNet (v0.5.6, MIT/Apache-2.0) → models/DeepFilterNet3_ll_onnx.tar.gz
Yalnızca standart kitaplık gerekir. Aynı girdi hep aynı çıktıyı verir.

Tablolar ağdaki sıralarıyla yazılır. Yinelemeli katmanların (GRU) tabloları 8 bite iner: önce her satırın ölçeği
(32 bit), sonra dörder satır 16 sütunluk dilimler hâlinde iç içe. Ötekiler 16 bitlik kayan noktadır.
"""
import hashlib, io, struct, sys, tarfile

OZET = "5998e58e8ba0e09bb76986ef97b84afa065a571ef282d4a1222f341e3251cf3a"
H = 512  # yinelemeli katman genişliği


def varint(b, p):
    v = k = 0
    while True:
        x = b[p]
        p += 1
        v |= (x & 0x7F) << k
        if not x & 0x80:
            return v, p
        k += 7


def alanlar(b):
    """Protobuf iletisinin (alan no, değer) çiftleri"""
    p = 0
    while p < len(b):
        t, p = varint(b, p)
        if t & 7 == 0:
            v, p = varint(b, p)
        else:
            n = {1: 8, 5: 4}.get(t & 7)
            if n is None:
                n, p = varint(b, p)
            v, p = b[p:p + n], p + n
        yield t >> 3, v


def tensor(b):
    """(ad, boyutlar, 32 bitlik kayan nokta verisi)"""
    ad, boyut, tur, veri = "", [], 0, b""
    for f, v in alanlar(b):
        if f == 1:
            if isinstance(v, int):
                boyut.append(v)
            else:
                p = 0
                while p < len(v):
                    x, p = varint(v, p)
                    boyut.append(x)
        elif f == 2:
            tur = v
        elif f == 8:
            ad = v.decode()
        elif f == 9:
            veri = v
    return ad, boyut, veri if tur == 1 else b""


def tablolar(onnx):
    """Ağdaki sırayla: (katmanın çıktısı, işlem, boyutlar, veri)"""
    cizge = next(v for f, v in alanlar(onnx) if f == 7)
    sabit, dugumler = {}, []
    for f, v in alanlar(cizge):
        if f == 5:
            ad, boyut, veri = tensor(v)
            sabit[ad] = boyut, veri
        elif f == 1:
            giris, cikis, islem = [], "", ""
            for g, x in alanlar(v):
                if g == 1:
                    giris.append(x.decode())
                elif g == 2:
                    cikis = cikis or x.decode()
                elif g == 4:
                    islem = x.decode()
                elif g == 5 and islem == "Constant":
                    for k, t in alanlar(x):
                        if k == 5:
                            sabit[cikis] = tensor(t)[1:]
            dugumler.append((islem, giris, cikis))
    for islem, giris, cikis in dugumler:
        if islem in ("Conv", "ConvTranspose", "GRU", "Einsum", "MatMul", "Add"):
            for g in giris:
                if g in sabit and sabit[g][1]:
                    yield cikis, islem, *sabit[g]


def yaz(cikti, boyut, veri):
    if boyut != [1, 3 * H, H]:
        n = len(veri) // 4
        cikti += struct.pack(f"<{n}e", *struct.unpack(f"<{n}f", veri))
        return
    satirlar, olcekler = [], []
    for i in range(0, len(veri), 4 * H):
        r = struct.unpack(f"<{H}f", veri[i:i + 4 * H])
        # Ölçek dosyada 32 bittir: yuvarlama da o değerle yapılır.
        olcek, = struct.unpack("<f", struct.pack("<f", max(map(abs, r)) / 127))
        olcekler.append(olcek)
        satirlar.append(struct.pack(f"<{H}b", *(max(-127, min(127, round(v / olcek))) for v in r)))
    cikti += struct.pack(f"<{len(olcekler)}f", *olcekler)
    for i in range(0, len(satirlar), 4):
        for k in range(0, H, 16):
            for r in satirlar[i:i + 4]:
                cikti += r[k:k + 16]


def main(kaynak, hedef):
    b = open(kaynak, "rb").read()
    if hashlib.sha256(b).hexdigest() != OZET:
        sys.exit("Beklenen model dosyası değil (SHA-256 farklı).")
    arsiv = tarfile.open(fileobj=io.BytesIO(b))
    cikti, sayi = bytearray(), 0
    for ad in ("enc", "erb_dec", "df_dec"):
        uye = next(m for m in arsiv.getmembers() if m.name.endswith(f"/{ad}.onnx"))
        for katman, _, boyut, veri in tablolar(arsiv.extractfile(uye).read()):
            # lsnr: src/dfn.rs'deki sabitler (−15); df_fc_a: ağın kullanılmayan çıkışı
            if katman == "lsnr" or "df_fc_a" in katman:
                continue
            yaz(cikti, boyut, veri)
            sayi += 1
    open(hedef, "wb").write(cikti)
    print(f"{sayi} tablo, {len(cikti)} bayt, SHA-256 {hashlib.sha256(cikti).hexdigest()}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
