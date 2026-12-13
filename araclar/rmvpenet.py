"""RMVPE perde bulucu — yalnızca çıkarım için, kendi yeniden yazımımız.

Mimari RMVPE (MIT; RVC projesindeki E2E(4, 1, (2, 2))) ile aynıdır, parametre adları onun durum sözlüğüyle eşleşir.
Girdi: log-mel [1, 128, T] (T, 32'nin katı). Çıktı: [1, T, 360] (20 sentlik basamaklar)."""
import numpy as np
import torch
from torch import nn


class Blok(nn.Module):
    def __init__(s, a, b):
        super().__init__()
        s.conv = nn.Sequential(nn.Conv2d(a, b, 3, padding=1, bias=False), nn.BatchNorm2d(b), nn.ReLU(),
                               nn.Conv2d(b, b, 3, padding=1, bias=False), nn.BatchNorm2d(b), nn.ReLU())
        s.shortcut = nn.Conv2d(a, b, 1) if a != b else nn.Identity()

    def forward(s, x):
        return s.conv(x) + s.shortcut(x)


class Dizi(nn.Module):  # art arda 4 blok
    def __init__(s, a, b, n=4):
        super().__init__()
        s.conv = nn.ModuleList(Blok(a if i == 0 else b, b) for i in range(n))

    def forward(s, x):
        for c in s.conv:
            x = c(x)
        return x


class Kodlayici(nn.Module):
    def __init__(s):
        super().__init__()
        s.bn = nn.BatchNorm2d(1)
        s.layers = nn.ModuleList(Dizi(1 if i == 0 else 8 << i, 16 << i) for i in range(5))

    def forward(s, x):
        x, ara = s.bn(x), []
        for k in s.layers:
            x = k(x)
            ara.append(x)
            x = nn.functional.avg_pool2d(x, 2)
        return x, ara


class Orta(nn.Module):
    def __init__(s):
        super().__init__()
        s.layers = nn.ModuleList(Dizi(256 if i == 0 else 512, 512) for i in range(4))

    def forward(s, x):
        for k in s.layers:
            x = k(x)
        return x


class CozBlok(nn.Module):
    def __init__(s, a):
        super().__init__()
        b = a // 2
        s.conv1 = nn.Sequential(nn.ConvTranspose2d(a, b, 3, 2, 1, output_padding=1, bias=False), nn.BatchNorm2d(b), nn.ReLU())
        s.conv2 = nn.ModuleList(Blok(a if i == 0 else b, b) for i in range(4))

    def forward(s, x, y):
        x = torch.cat([s.conv1(x), y], 1)
        for c in s.conv2:
            x = c(x)
        return x


class Cozucu(nn.Module):
    def __init__(s):
        super().__init__()
        s.layers = nn.ModuleList(CozBlok(512 >> i) for i in range(5))

    def forward(s, x, ara):
        for k, y in zip(s.layers, reversed(ara)):
            x = k(x, y)
        return x


class Unet(nn.Module):
    def __init__(s):
        super().__init__()
        s.encoder, s.intermediate, s.decoder = Kodlayici(), Orta(), Cozucu()

    def forward(s, x):
        x, ara = s.encoder(x)
        return s.decoder(s.intermediate(x), ara)


class Gru(nn.Module):
    def __init__(s):
        super().__init__()
        s.gru = nn.GRU(384, 256, batch_first=True, bidirectional=True)

    def forward(s, x):
        return s.gru(x)[0]


class RMVPE(nn.Module):
    def __init__(s):
        super().__init__()
        s.unet, s.cnn = Unet(), nn.Conv2d(16, 3, 3, padding=1)
        s.fc = nn.Sequential(Gru(), nn.Linear(512, 360))

    def forward(s, mel):
        x = s.cnn(s.unet(mel.transpose(1, 2).unsqueeze(1)))
        return torch.sigmoid(s.fc(x.transpose(1, 2).flatten(2)))


def yukle(yol):
    n = RMVPE()
    n.load_state_dict({k: v.float() for k, v in torch.load(yol, map_location="cpu", weights_only=True).items()})
    return n.eval()


def mel_suzgec(sr=16000, n=1024, m=128, a=30.0, b=8000.0):
    """librosa.filters.mel(htk=True, norm="slaney") ile aynı"""
    h = lambda f: 2595 * np.log10(1 + f / 700)
    k = 700 * (10 ** (np.linspace(h(a), h(b), m + 2) / 2595) - 1)
    f = np.fft.rfftfreq(n, 1 / sr)
    r = k[:, None] - f[None]
    d = np.diff(k)
    w = np.maximum(0, np.minimum(-r[:-2] / d[:-1, None], r[2:] / d[1:, None]))
    return (w * (2.0 / (k[2:] - k[:-2]))[:, None]).astype("f4")


MEL = mel_suzgec()


class Perde(nn.Module):
    """16 kHz ses [1, N] → perde [1, N / 160 + 1] (Hz, 0 = ötümsüz); k. değer k · 160. örneğin çevresidir.
    Ağ 16 bit, öncesi ve sonrası 32 bit çalışır."""

    def __init__(s, net, esik=0.03):
        super().__init__()
        s.net, s.esik = net, esik
        pen = np.hanning(1025)[:1024]
        d = np.exp(-2j * np.pi * np.outer(np.arange(513), np.arange(1024)) / 1024) * pen
        s.register_buffer("dft", torch.from_numpy(np.concatenate([d.real, d.imag]).astype("f4"))[:, None])
        s.register_buffer("mel", torch.from_numpy(mel_suzgec()))
        s.register_buffer("sent", torch.from_numpy(np.pad(20 * np.arange(360) + 1997.3794084376191, 4).astype("f4")))

    def forward(s, x):
        z = nn.functional.conv1d(nn.functional.pad(x[:, None], (512, 512), mode="reflect"), s.dft, stride=160)
        guc = torch.sqrt(z[:, :513] ** 2 + z[:, 513:] ** 2)
        m = torch.log(torch.clamp(s.mel @ guc, min=1e-5))
        h = s.net(m.to(next(s.net.parameters()).dtype)).float()[0]
        c = h.argmax(1, keepdim=True)
        ix = c + torch.arange(9)[None]
        w = torch.gather(nn.functional.pad(h, (4, 4)), 1, ix)
        f = 10 * 2 ** ((w * s.sent[ix]).sum(1) / w.sum(1) / 1200)
        return (f * (h.amax(1) > s.esik)).unsqueeze(0)


def kucult(m):
    """Büyük 16 bitlik ağırlıkları kanal başına ölçekli 8 bite indirir; açılışta geri açılır (dosya yarıya iner)."""
    from onnx import TensorProto, helper, numpy_helper
    bas = []
    for t in list(m.graph.initializer):
        a = numpy_helper.to_array(t)
        if a.dtype != np.float16 or a.size < 4096:
            continue
        a = a.astype("f4")
        olcek = np.maximum(np.abs(a).max(-1 if a.ndim == 3 else tuple(range(1, a.ndim)), keepdims=True) / 127, 1e-7)
        m.graph.initializer.remove(t)
        m.graph.initializer.extend([numpy_helper.from_array(np.round(a / olcek).astype("i1"), t.name + ".q"),
                                    numpy_helper.from_array(olcek.astype("f4"), t.name + ".o")])
        bas += [helper.make_node("Cast", [t.name + ".q"], [t.name + ".f"], to=TensorProto.FLOAT),
                helper.make_node("Mul", [t.name + ".f", t.name + ".o"], [t.name + ".c"]),
                helper.make_node("Cast", [t.name + ".c"], [t.name], to=TensorProto.FLOAT16)]
    dugum = bas + list(m.graph.node)
    del m.graph.node[:]
    m.graph.node.extend(dugum)
    return m


if __name__ == "__main__":  # rmvpe.pt çıktı.onnx
    import sys
    import onnx
    x = torch.randn(1, 31 * 160) * 0.1  # 32 kare
    torch.onnx.export(Perde(yukle(sys.argv[1]).half()), x, sys.argv[2], input_names=["x"], output_names=["f0"],
                      opset_version=17, dynamo=False)
    onnx.save(kucult(onnx.load(sys.argv[2])), sys.argv[2])
