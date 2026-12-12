"""Fon müziklerini üretir: gui/ui/ses/ altında giris.ogg (açılış müziğinin devamı), normal.ogg (huzurlu)
ve ghost.ogg (karanlık, gizemli).

Müzik bütünüyle burada hesaplanır; kayıt ya da başkasının eseri kullanılmaz. Derlemek için gerekmez,
yalnızca müziği değiştirmek isteyen çalıştırır:  python araclar/fon_muzigi.py   (numpy, scipy, soundfile)

Parça çevrimseldir (notaların ve yankının kuyruğu başa sarar). Dosyada başa ve sona PAY saniyelik devam
eklenir; uygulama [PAY, PAY + SURE] arasını döndürür: dönüş noktası duyulmaz, kodlayıcının uç boşlukları da.
"""
import sys
from pathlib import Path

import numpy as np
import scipy.signal as sg
import soundfile as sf

SR, PAY = 48_000, 0.5
SURE, N = 64, SR * 64  # her parça kendi süresini aşağıda ayarlar
rng = np.random.default_rng(5047)
NOTA = {n: i for i, n in enumerate("C Db D Eb E F Gb G Ab A Bb B".split())}


def hz(ad):
    return 440.0 * 2 ** ((NOTA[ad[:-1]] - 9) / 12 + int(ad[-1]) - 4)


def yay(buf, bas, ses, pan=0.0, kazanc=1.0):
    """Sesi `bas` saniyesine ekler; sondan taşan kısım başa sarar."""
    i = (int(bas * SR) + np.arange(len(ses))) % N
    a = (pan + 1) * np.pi / 4
    np.add.at(buf[0], i, ses * np.cos(a) * kazanc)
    np.add.at(buf[1], i, ses * np.sin(a) * kazanc)


def zarf(n, giris, cikis):
    t = np.arange(n) / SR
    g = np.clip(t / giris, 0, 1)
    c = np.clip((n / SR - t) / cikis, 0, 1)
    return np.sin(g * np.pi / 2) ** 2 * np.sin(c * np.pi / 2) ** 2


def yasti(f, sure, giris, cikis, harmonik, salinim=0.12):
    """Yumuşak yastık sesi: hafif akortsuz üç kopya, üst harmonikler yavaşça açılıp kapanır."""
    n = int(sure * SR)
    t = np.arange(n) / SR
    y = np.zeros(n)
    for d in (-0.9, 0.0, 1.1):
        ff = f * 2 ** (d * 4 / 1200)
        for k, a in enumerate(harmonik, 1):
            if ff * k > 6000:
                break
            m = 1 + salinim * k * np.sin(2 * np.pi * (0.05 + 0.013 * k) * t + rng.uniform(0, 6.28))
            y += a * m * np.sin(2 * np.pi * ff * k * t + rng.uniform(0, 6.28))
    return y / 3 * zarf(n, giris, cikis)


def zil(f, sure, parlak=1.0, oran=3.5, atak=0.008):
    """FM zil / kalimba arası, sıcak bir nota."""
    n = int(sure * SR)
    t = np.arange(n) / SR
    im = parlak * (1.1 * np.exp(-t / 0.12) + 0.12 * np.exp(-t / 0.9))
    y = np.sin(2 * np.pi * f * t + im * np.sin(2 * np.pi * f * oran * t))
    y += 0.25 * np.sin(2 * np.pi * f * 2.001 * t) * np.exp(-t / 0.7)
    return y * np.clip(t / atak, 0, 1) * np.exp(-t / (sure / 4.5)) * np.clip((sure - t) / 0.2, 0, 1)


def gurultu(alt, ust, us=0.5):
    """Çevrimsel, bant sınırlı gürültü (rüzgâr / su)."""
    out = []
    for _ in range(2):
        f = np.fft.rfftfreq(N, 1 / SR)
        s = np.fft.rfft(rng.standard_normal(N))
        s *= 1 / np.maximum(f, 20) ** us / (1 + (alt / np.maximum(f, 1)) ** 4) / (1 + (f / ust) ** 4)
        y = np.fft.irfft(s, N)
        out.append(y / np.sqrt(np.mean(y ** 2)))
    return np.array(out)


def dalga(tekrar, faz=0.0, us=1.0):
    """Parça boyunca tam `tekrar` kez kabarıp inen, çevrimsel zarf (0..1)."""
    t = np.arange(N) / N
    return (0.5 - 0.5 * np.cos(2 * np.pi * (tekrar * t + faz))) ** us


def yanki(x, sure, tiz, on=0.02):
    """Geniş salon: üstel sönen, tizi zamanla kapanan gürültüyle çevrimsel evrişim."""
    n = int(sure * 1.6 * SR)
    t = np.arange(n) / SR
    out = []
    for c in range(2):
        g = rng.standard_normal(n)
        pes = sg.sosfilt(sg.butter(1, tiz * 0.4, fs=SR, output="sos"), g)
        orta = sg.sosfilt(sg.butter(1, tiz, fs=SR, output="sos"), g)
        ir = (orta * np.exp(-6.9 * t / (sure * 0.55)) + pes * np.exp(-6.9 * t / sure)) * np.clip(t / 0.03, 0, 1)
        ir = np.concatenate([np.zeros(int(on * SR)), ir])
        ir /= np.sqrt(np.sum(ir ** 2))
        out.append(np.fft.irfft(np.fft.rfft(x[c]) * np.fft.rfft(ir, N), N))
    return np.array(out)


def suz(x, tip, f):
    """Çevrimsel süzgeç (faz kaydırmaz, uçlarda iz bırakmaz)."""
    fr = np.fft.rfftfreq(N, 1 / SR)
    h = 1 / np.sqrt(1 + (fr / f) ** 4) if tip == "alcak" else 1 / np.sqrt(1 + (f / np.maximum(fr, 1e-3)) ** 4)
    return np.fft.irfft(np.fft.rfft(x, axis=1) * h, N, axis=1)


def normal():
    kuru, islak = np.zeros((2, N)), np.zeros((2, N))
    # Mi♭ majör; giriş müziğiyle aynı notalar, aydınlık tarafı. Akor başına 8 sn.
    akorlar = [
        ("Eb2", ["Eb3", "Bb3", "D4", "G4"]),
        ("Ab1", ["Ab3", "C4", "Eb4", "Bb4"]),
        ("C2", ["G3", "Bb3", "Eb4", "G4"]),
        ("Bb1", ["F3", "Bb3", "D4", "F4"]),
        ("Eb2", ["G3", "Bb3", "D4", "F4"]),
        ("Ab1", ["Eb3", "Ab3", "C4", "G4"]),
        ("F2", ["Ab3", "C4", "Eb4", "G4"]),
        ("Bb1", ["F3", "Ab3", "Eb4", "F4"]),
    ]
    for k, (bas, ust) in enumerate(akorlar):
        s = k * 8
        yay(kuru, s - 1, yasti(hz(bas), 10.5, 2.5, 3.0, [1, 0.25, 0.06]), 0, 0.30)
        for j, n in enumerate(ust):
            yay(islak, s - 1.5 + j * 0.25, yasti(hz(n), 11.5, 3.5, 4.0, [1, 0.35, 0.16, 0.07, 0.03]), (j - 1.5) * 0.45, 0.115)
    # Seyrek, yukarı bakan ezgi (saniye, nota, süre)
    ezgi = [(0.5, "G5", 5), (3, "Bb5", 5), (5.5, "F5", 4), (8.5, "Eb5", 6), (11.5, "C5", 5), (14, "Eb5", 4), (16.5, "D5", 5), (19, "G5", 6),
            (24.5, "F5", 5), (27, "D5", 5), (29.5, "Bb4", 5), (32.5, "Bb5", 6), (35.5, "G5", 5), (38, "F5", 4), (40.5, "G5", 5), (43, "Eb5", 5),
            (46, "C5", 5), (48.5, "Ab5", 5), (51, "G5", 5), (53.5, "Eb5", 5), (56.5, "F5", 6), (60, "Bb4", 5)]
    for i, (s, n, d) in enumerate(ezgi):
        z = zil(hz(n), d, 0.55)
        yay(islak, s, z, 0.5 * np.sin(i * 2.1), 0.11)
        yay(islak, s + 0.75, z, -0.6 * np.sin(i * 2.1), 0.035)  # uzaktan yanıt
    for i in range(16):  # çok uzakta ince pırıltı
        yay(islak, 2.2 + i * 4 + rng.uniform(-0.5, 0.5), zil(hz(["Eb6", "Bb5", "G6", "F6"][i % 4]), 3, 0.2, atak=0.05), rng.uniform(-0.8, 0.8), 0.016)
    su = gurultu(250, 1500, 0.6) * (0.35 + 0.65 * dalga(5, 0.2)) * 0.011
    y = kuru + islak * 0.45 + yanki(islak, 4.5, 3200) * 0.75 + su
    return suz(suz(y, "yuksek", 32), "alcak", 5200)


def ghost():
    kuru, islak = np.zeros((2, N)), np.zeros((2, N))
    t = np.arange(N) / SR
    # Sürekli uğultu: C1–C2, çok yavaş vuruşan iki ses. Frekanslar çevrime tam sığar.
    tam = lambda f: round(f * SURE) / SURE
    for f, a, p in ((hz("C2"), 0.16, -0.3), (hz("C2") + 0.22, 0.14, 0.3), (hz("C1") * 1.0, 0.16, 0), (hz("G2") - 0.13, 0.05, 0.5), (hz("C3") + 0.31, 0.03, -0.5)):
        s = np.sin(2 * np.pi * tam(f) * t) + 0.22 * np.sin(2 * np.pi * tam(f * 2) * t + 1) + 0.1 * np.sin(2 * np.pi * tam(f * 3) * t + 2)
        s *= 0.7 + 0.3 * np.sin(2 * np.pi * 3 * t / SURE + p * 4)
        yay(kuru, 0, s, p, a)
    # 16 sn'lik karanlık bölümler: Do minör → Re♭ (frig) → La♭/Fa minör → Si eksik
    bolum = [["C3", "Eb3", "G3", "D4"], ["Db3", "F3", "Ab3", "C4"], ["F2", "Ab2", "C3", "B3"], ["B2", "D3", "F3", "Ab3"]]
    for k, akor in enumerate(bolum):
        for j, n in enumerate(akor):
            yay(islak, k * 16 - 2 + j * 0.9, yasti(hz(n), 18.5 - j * 0.9, 6, 6.5, [1, 0.5, 0.28, 0.12, 0.06], 0.16), (j - 1.5) * 0.55, 0.09)
    for s, n in ((15.5, "Db2"), (31.5, "F1"), (47.5, "B1"), (63.5, "C2")):  # bölüm değişiminde derin dalga
        yay(kuru, s - 1, yasti(hz(n), 9, 1.8, 6, [1, 0.5, 0.2, 0.08]), 0, 0.20)
    # Uzak, çatlak çanlar: küçük ikili ve üçlü ton aralıkları
    can = [(3, "G4", 7), (4.1, "Gb4", 7), (11, "Eb5", 6), (18.5, "Ab4", 7), (19.4, "G4", 7), (26, "Db5", 6), (34.5, "C5", 7), (35.7, "B4", 8),
           (42, "F4", 7), (50, "D5", 6), (51.2, "Ab4", 8), (57.5, "B4", 6), (59, "C5", 7)]
    for i, (s, n, d) in enumerate(can):
        yay(islak, s, zil(hz(n), d, 0.8, oran=1.414, atak=0.02), 0.75 * (-1) ** i, 0.09)
    for s, n in ((9, "C5"), (24.5, "Db5"), (40, "B4"), (56, "D5")):  # geriye doğru kabaran sesler
        yay(islak, s, zil(hz(n), 5, 0.7, oran=1.414)[::-1], rng.uniform(-0.6, 0.6), 0.075)
    # Kalp atışı gibi çok derinden iki vuruş, 8 sn'de bir
    v = np.arange(int(0.9 * SR)) / SR
    vurus = np.sin(2 * np.pi * (44 * v + 14 * (1 - np.exp(-v / 0.04)) * 0.04)) * np.exp(-v / 0.2) * np.clip(v / 0.01, 0, 1)
    for k in range(8):
        yay(kuru, k * 8 + 6, vurus, 0, 0.26)
        yay(kuru, k * 8 + 6.42, vurus, 0, 0.17)
    ruzgar = gurultu(180, 520, 0.3) * (0.15 + 0.85 * dalga(3, 0.1, 1.6)) * 0.022
    ruzgar += gurultu(900, 1500, 0.0) * dalga(5, 0.4, 4) * 0.007  # fısıltıya benzer ıslık
    y = kuru + islak * 0.3 + yanki(islak, 7.0, 1900, 0.05) * 0.95 + ruzgar
    return suz(suz(y, "yuksek", 26), "alcak", 3600)


def giris():
    """Açılış videosunun müziği Si♭ akorunda biter; bu parça oradan başlar ve onun havasında (sol minör / mi♭) sürer.
    On iki akor, her biri 8 sn; ezgi kendini tekrar etmez."""
    kuru, islak = np.zeros((2, N)), np.zeros((2, N))
    akorlar = [
        ("Bb1", ["F3", "Bb3", "D4", "F4"]), ("G1", ["D3", "Bb3", "D4", "G4"]),
        ("Eb2", ["G3", "Bb3", "D4", "G4"]), ("C2", ["G3", "Bb3", "Eb4", "D4"]),
        ("Ab1", ["Eb3", "C4", "Eb4", "G4"]), ("Eb2", ["Eb3", "Bb3", "Eb4", "G4"]),
        ("F2", ["C3", "Ab3", "C4", "G4"]), ("G1", ["D3", "G3", "Bb3", "F4"]),
        ("C2", ["G3", "C4", "Eb4", "G4"]), ("Ab1", ["Ab3", "C4", "Eb4", "Bb4"]),
        ("Eb2", ["G3", "Bb3", "F4", "G4"]), ("F2", ["C3", "F3", "Bb3", "Eb4"]),
    ]
    for k, (bas, ust) in enumerate(akorlar):
        s = k * 8
        kabar = 1 + 0.18 * np.sin(2 * np.pi * k / 12 - 0.6)
        yay(kuru, s - 1.2, yasti(hz(bas), 11, 3, 3.5, [1, 0.4, 0.14, 0.05]), 0, 0.34 * kabar)
        for j, n in enumerate(ust):
            yay(islak, s - 2 + j * 0.4, yasti(hz(n), 12.5 - j * 0.4, 4, 4.5, [1, 0.4, 0.2, 0.09, 0.04], 0.15), (j - 1.5) * 0.5, 0.11 * kabar)
    # Seyrek ezgi: aralıkları ve yönü sürekli değişir
    ezgi = [(5, "D5", 5), (9.5, "Bb4", 6), (13, "D5", 5), (14.6, "F5", 6), (19, "G5", 7), (25.5, "Eb5", 5), (28, "D5", 6),
            (34.5, "C5", 6), (38, "G5", 5), (39.4, "Bb5", 7), (45, "G5", 5), (50, "Ab5", 6), (53.5, "G5", 5), (58.5, "F5", 6),
            (61, "D5", 6), (67, "Eb5", 5), (68.3, "G5", 5), (70, "C6", 7), (75.5, "Bb5", 6), (80.8, "G5", 6), (84, "F5", 5),
            (88, "Eb5", 6), (91.5, "C5", 6)]
    for i, (s, n, d) in enumerate(ezgi):
        z = zil(hz(n), d, 0.5, atak=0.012)
        yay(islak, s, z, 0.55 * np.sin(i * 1.9), 0.095)
        yay(islak, s + 0.9, z, -0.6 * np.sin(i * 1.9), 0.03)
    for i in range(14):  # uzak pırıltılar, düzensiz aralıklarla
        yay(islak, 3 + i * 6.7 + rng.uniform(-1.5, 1.5), zil(hz(["D6", "Bb5", "G6", "F6", "Eb6"][i * 3 % 5]), 3.5, 0.2, atak=0.06), rng.uniform(-0.8, 0.8), 0.014)
    hava = gurultu(300, 1600, 0.6) * (0.3 + 0.7 * dalga(4, 0.3)) * 0.01
    y = kuru + islak * 0.4 + yanki(islak, 5.5, 2800, 0.03) * 0.8 + hava
    return suz(suz(y, "yuksek", 32), "alcak", 5000)


def yaz(ad, y, hedef_db):
    # Kulağın duyduğu bandın (60 Hz üstü) ortalama düzeyini eşitle; tepeleri yumuşakça sınırla.
    y = y * 10 ** (hedef_db / 20) / np.sqrt(np.mean(suz(y, "yuksek", 60) ** 2))
    y = np.tanh(y / 0.7) * 0.7
    p = int(PAY * SR)
    dosya = np.concatenate([y[:, -p:], y, y[:, :p]], axis=1).T
    yol = Path(__file__).resolve().parent.parent / "gui/ui/ses" / f"{ad}.ogg"
    yol.parent.mkdir(exist_ok=True)
    sf.write(yol, dosya, SR, format="OGG", subtype="OPUS", compression_level=0.86)
    print(f"{yol.name}: {yol.stat().st_size / 1024:.0f} KB, tepe {20 * np.log10(np.abs(y).max()):.1f} dB")


if __name__ == "__main__":
    for ad, f, db, sure in (("giris", giris, -26.0, 96), ("normal", normal, -27.0, 64), ("ghost", ghost, -26.5, 64)):
        if len(sys.argv) < 2 or ad in sys.argv[1:]:
            SURE, N = sure, SR * sure
            yaz(ad, f(), db)
