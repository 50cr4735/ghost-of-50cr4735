"""RVC v2 (768 boyutlu HuBERT, NSF) çıkarım ağı — yalnızca çıkarım için, ONNX'e uygun yeniden yazım.

Mimari RVC projesindeki SynthesizerTrnMs768NSFsid ile aynıdır (MIT), parametre adları onun durum
sözlüğüyle eşleşir. Farklar: maske yok (tek örnek, tam uzunluk), göreli konum dikkat terimi
gather ile hesaplanır (dinamik uzunlukta ONNX'e aktarılabilsin), weight_norm yüklenirken birleştirilir.
"""
import math
import torch
from torch import nn
import torch.nn.functional as F


class LN(nn.Module):  # kanal ekseninde katman normu, [b, c, t]
    def __init__(s, c):
        super().__init__()
        s.c = c
        s.gamma = nn.Parameter(torch.ones(c))
        s.beta = nn.Parameter(torch.zeros(c))

    def forward(s, x):
        return F.layer_norm(x.transpose(1, -1), (s.c,), s.gamma, s.beta, 1e-5).transpose(1, -1)


class RelAttn(nn.Module):
    def __init__(s, c, heads, window=10):
        super().__init__()
        s.h, s.k, s.w = heads, c // heads, window
        s.conv_q, s.conv_k, s.conv_v, s.conv_o = (nn.Conv1d(c, c, 1) for _ in range(4))
        s.emb_rel_k = nn.Parameter(torch.zeros(1, 2 * window + 1, s.k))
        s.emb_rel_v = nn.Parameter(torch.zeros(1, 2 * window + 1, s.k))

    def rel_index(s, L, device):
        i = torch.arange(L, device=device)
        d = i.unsqueeze(0) - i.unsqueeze(1)  # [i, j] = j - i
        return d

    def forward(s, x):
        b, c, L = x.shape
        q = s.conv_q(x).view(b, s.h, s.k, L).transpose(2, 3) / math.sqrt(s.k)
        k = s.conv_k(x).view(b, s.h, s.k, L).transpose(2, 3)
        v = s.conv_v(x).view(b, s.h, s.k, L).transpose(2, 3)
        scores = q @ k.transpose(-2, -1)  # [b, h, L, L]
        d = s.rel_index(L, x.device)
        inside = (d.abs() <= s.w)
        # Göreli anahtar terimi: q_i · E_k[j - i] (pencere dışı 0).
        R = q @ s.emb_rel_k[0].transpose(0, 1)  # [b, h, L, 2w+1]
        R = torch.cat([R, torch.zeros_like(R[..., :1])], -1)
        idx = torch.where(inside, d + s.w, torch.full_like(d, 2 * s.w + 1))
        scores = scores + torch.gather(R, -1, idx.expand(b, s.h, L, L))
        p = F.softmax(scores, -1)
        out = p @ v
        # Göreli değer terimi: Σ_j p[i, j] · E_v[j - i]
        r = torch.arange(2 * s.w + 1, device=x.device)
        i = torch.arange(L, device=x.device)
        j = i.unsqueeze(1) + r.unsqueeze(0) - s.w  # [L, 2w+1]
        valid = ((j >= 0) & (j < L)).to(p.dtype)
        P = torch.gather(p, -1, j.clamp(0, L - 1).expand(b, s.h, L, 2 * s.w + 1)) * valid
        out = out + P @ s.emb_rel_v[0]
        return s.conv_o(out.transpose(2, 3).reshape(b, c, L))


class FFN(nn.Module):
    def __init__(s, c, f, k):
        super().__init__()
        s.conv_1 = nn.Conv1d(c, f, k)
        s.conv_2 = nn.Conv1d(f, c, k)
        s.pad = ((k - 1) // 2, k // 2)

    def forward(s, x):
        x = torch.relu(s.conv_1(F.pad(x, s.pad)))
        return s.conv_2(F.pad(x, s.pad))


class Encoder(nn.Module):
    def __init__(s, c, f, heads, layers, k):
        super().__init__()
        s.attn_layers = nn.ModuleList(RelAttn(c, heads) for _ in range(layers))
        s.norm_layers_1 = nn.ModuleList(LN(c) for _ in range(layers))
        s.ffn_layers = nn.ModuleList(FFN(c, f, k) for _ in range(layers))
        s.norm_layers_2 = nn.ModuleList(LN(c) for _ in range(layers))

    def forward(s, x):
        for a, n1, f, n2 in zip(s.attn_layers, s.norm_layers_1, s.ffn_layers, s.norm_layers_2):
            x = n1(x + a(x))
            x = n2(x + f(x))
        return x


class TextEncoder(nn.Module):
    def __init__(s, inp=768, out=192, hid=192, filt=768, heads=2, layers=6, k=3):
        super().__init__()
        s.hid, s.out = hid, out
        s.emb_phone = nn.Linear(inp, hid)
        s.emb_pitch = nn.Embedding(256, hid)
        s.encoder = Encoder(hid, filt, heads, layers, k)
        s.proj = nn.Conv1d(hid, out * 2, 1)

    def forward(s, phone, pitch):
        x = (s.emb_phone(phone) + s.emb_pitch(pitch)) * math.sqrt(s.hid)
        x = F.leaky_relu(x, 0.1).transpose(1, -1)
        x = s.encoder(x)
        m, logs = torch.split(s.proj(x), s.out, dim=1)
        return m, logs


class WN(nn.Module):
    def __init__(s, hid, k, layers, gin):
        super().__init__()
        s.hid = hid
        s.cond_layer = nn.Conv1d(gin, 2 * hid * layers, 1)
        s.in_layers = nn.ModuleList(nn.Conv1d(hid, 2 * hid, k, padding=(k - 1) // 2) for _ in range(layers))
        s.res_skip_layers = nn.ModuleList(nn.Conv1d(hid, 2 * hid if i < layers - 1 else hid, 1) for i in range(layers))

    def forward(s, x, g):
        out = torch.zeros_like(x)
        g = s.cond_layer(g)
        n = len(s.in_layers)
        for i, (a, r) in enumerate(zip(s.in_layers, s.res_skip_layers)):
            z = a(x) + g[:, i * 2 * s.hid:(i + 1) * 2 * s.hid, :]
            acts = torch.tanh(z[:, :s.hid]) * torch.sigmoid(z[:, s.hid:])
            rs = r(acts)
            if i < n - 1:
                x = x + rs[:, :s.hid]
                out = out + rs[:, s.hid:]
            else:
                out = out + rs
        return out


class Coupling(nn.Module):
    def __init__(s, ch=192, hid=192, k=5, layers=3, gin=256):
        super().__init__()
        s.half = ch // 2
        s.pre = nn.Conv1d(s.half, hid, 1)
        s.enc = WN(hid, k, layers, gin)
        s.post = nn.Conv1d(hid, s.half, 1)

    def reverse(s, x, g):
        x0, x1 = x[:, :s.half], x[:, s.half:]
        m = s.post(s.enc(s.pre(x0), g))
        return torch.cat([x0, x1 - m], 1)


class Flow(nn.Module):
    def __init__(s, n=4):
        super().__init__()
        # RVC'de çift indeksler birleştirme katmanı, tekler parametresiz "Flip".
        s.flows = nn.ModuleList()
        for _ in range(n):
            s.flows.append(Coupling())
            s.flows.append(nn.Identity())

    def reverse(s, x, g):
        for f in reversed(s.flows):
            x = torch.flip(x, [1]) if isinstance(f, nn.Identity) else f.reverse(x, g)
        return x


class ResBlock1(nn.Module):
    def __init__(s, ch, k, dil):
        super().__init__()
        s.convs1 = nn.ModuleList(nn.Conv1d(ch, ch, k, dilation=d, padding=(k * d - d) // 2) for d in dil)
        s.convs2 = nn.ModuleList(nn.Conv1d(ch, ch, k, padding=(k - 1) // 2) for _ in dil)

    def forward(s, x):
        for c1, c2 in zip(s.convs1, s.convs2):
            x = x + c2(F.leaky_relu(c1(F.leaky_relu(x, 0.1)), 0.1))
        return x


class Source(nn.Module):
    """NSF kaynak sinyali: f0'dan sinüs (ötümsüzde gürültü), tek doğrusal katman + tanh."""

    def __init__(s, sr):
        super().__init__()
        s.sr = sr
        s.l_linear = nn.Linear(1, 1)

    def forward(s, f0, upp):  # f0 [b, T]
        f0 = f0.unsqueeze(-1)  # [b, T, 1]
        rad = f0 / s.sr * torch.arange(1, upp + 1, device=f0.device, dtype=f0.dtype)  # [b, T, upp]
        rad2 = torch.fmod(rad[..., -1:] + 0.5, 1.0) - 0.5
        acc = torch.fmod(torch.cumsum(rad2, 1), 1.0)
        rad = rad + F.pad(acc, (0, 0, 1, -1))
        rad = rad.reshape(f0.shape[0], -1, 1)
        sine = torch.sin(2 * math.pi * rad) * 0.1
        uv = (f0 > 0).to(f0.dtype)
        uv = uv.repeat_interleave(upp, dim=1) if False else uv.expand(-1, -1, upp).reshape(f0.shape[0], -1, 1)
        noise_amp = uv * 0.003 + (1 - uv) * 0.1 / 3
        sine = sine * uv + noise_amp * torch.randn_like(sine)
        return torch.tanh(s.l_linear(sine)).transpose(1, 2)  # [b, 1, N]


class GeneratorNSF(nn.Module):
    def __init__(s, sr, inter=192, rk=(3, 7, 11), rd=((1, 3, 5),) * 3, ur=(12, 10, 2, 2), uic=512, uk=(24, 20, 4, 4), gin=256):
        super().__init__()
        s.upp = math.prod(ur)
        s.m_source = Source(sr)
        s.conv_pre = nn.Conv1d(inter, uic, 7, padding=3)
        s.ups = nn.ModuleList()
        s.noise_convs = nn.ModuleList()
        s.resblocks = nn.ModuleList()
        s.nk = len(rk)
        for i, (u, k) in enumerate(zip(ur, uk)):
            c = uic // 2 ** (i + 1)
            s.ups.append(nn.ConvTranspose1d(uic // 2 ** i, c, k, u, padding=(k - u) // 2))
            if i + 1 < len(ur):
                sf = math.prod(ur[i + 1:])
                s.noise_convs.append(nn.Conv1d(1, c, sf * 2, sf, padding=sf // 2))
            else:
                s.noise_convs.append(nn.Conv1d(1, c, 1))
            for kk, dd in zip(rk, rd):
                s.resblocks.append(ResBlock1(c, kk, dd))
        s.conv_post = nn.Conv1d(c, 1, 7, padding=3, bias=False)
        s.cond = nn.Conv1d(gin, uic, 1)

    def forward(s, x, f0, g):
        har = s.m_source(f0, s.upp)
        x = s.conv_pre(x) + s.cond(g)
        for i, (up, nc) in enumerate(zip(s.ups, s.noise_convs)):
            x = up(F.leaky_relu(x, 0.1))
            x = x + nc(har)
            xs = None
            for j in range(s.nk):
                y = s.resblocks[i * s.nk + j](x)
                xs = y if xs is None else xs + y
            x = xs / s.nk
        return torch.tanh(s.conv_post(F.leaky_relu(x)))


class RVC(nn.Module):
    """Girdi: phone [1, U, 768], pitch [1, U] (1..255), pitchf [1, T] Hz, sid [1], rnd [1, 192, U]; T ≤ U.
    Kodlayıcı ve akış U karenin tamamını görür, ses yalnızca son T kareden üretilir. Çıktı: [1, 1, T * 480] (48 kHz)."""

    def __init__(s, sr=48000, n_spk=109, **gen):
        super().__init__()
        s.enc_p = TextEncoder()
        s.flow = Flow()
        s.dec = GeneratorNSF(sr, **gen)
        s.emb_g = nn.Embedding(n_spk, 256)

    def forward(s, phone, pitch, pitchf, sid, rnd):
        g = s.emb_g(sid).unsqueeze(-1)
        m, logs = s.enc_p(phone, pitch)
        z_p = m + torch.exp(logs) * rnd * 0.66666
        z = s.flow.reverse(z_p, g)
        return s.dec(z[:, :, -pitchf.shape[1]:], pitchf, g)


def merge_weight_norm(sd):
    """weight_g / weight_v çiftlerini tek ağırlığa çevirir (normu 0. eksen dışında)."""
    # Yeni PyTorch biçimi: parametrizations.weight.original0/1 → weight_g/weight_v
    sd = {k.replace("parametrizations.weight.original0", "weight_g").replace("parametrizations.weight.original1", "weight_v"): v
          for k, v in sd.items()}
    out = {}
    for k, v in sd.items():
        if k.endswith("weight_v"):
            continue
        if k.endswith("weight_g"):
            base = k[: -len("weight_g")]
            vv = sd[base + "weight_v"].float()
            dims = list(range(1, vv.dim()))
            out[base + "weight"] = v.float() * vv / vv.norm(dim=dims, keepdim=True)
        else:
            out[k] = v
    return out


CONFIGS = {
    48000: dict(ur=(12, 10, 2, 2), uk=(24, 20, 4, 4)),
    40000: dict(ur=(10, 10, 2, 2), uk=(16, 16, 4, 4)),
    32000: dict(ur=(10, 8, 2, 2), uk=(20, 16, 4, 4)),
}


def load(path, sr=None):
    """RVC v2 kontrol noktası: eğitimden çıkan "weights/*.pth" ({"weight", "config", "sr", ...}) ya da
    ön-eğitimli üreteç ({"model"}). Örnekleme hızı verilmezse dosyadan okunur."""
    ck = torch.load(path, map_location="cpu", weights_only=True)
    sd = ck.get("model", ck.get("weight", ck))
    sd = {k: v for k, v in sd.items() if not k.startswith("enc_q.")}
    sd = merge_weight_norm(sd)
    if sd["enc_p.emb_phone.weight"].shape[1] != 768:
        raise ValueError("Bu bir RVC v1 (256) modeli; yalnızca v2 (768) modelleri destekleniyor.")
    if sd.get("dec.m_source.l_linear.weight") is None:
        raise ValueError("Perdesiz (f0'sız) model; yalnızca perdeli RVC modelleri destekleniyor.")
    if sr is None:
        cfg = ck.get("config")
        if isinstance(cfg, (list, tuple)) and isinstance(cfg[-1], int):
            sr = cfg[-1]
        else:
            # Ön-eğitimli üreteçlerde yapılandırma yok: ilk yukarı örnekleme çekirdeğinin boyundan anla.
            sr = {24: 48000, 16: 40000, 20: 32000}[sd["dec.ups.0.weight"].shape[-1]]
    n_spk = sd["emb_g.weight"].shape[0]
    net = RVC(sr, n_spk, **CONFIGS[sr])
    missing, unexpected = net.load_state_dict({k: v.float() for k, v in sd.items()}, strict=False)
    return net.eval(), missing, unexpected
