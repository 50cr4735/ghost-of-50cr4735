"""RVC'nin ön eğitimli üreteçlerinden (f0G40k.pth, f0G48k.pth) perde tablosunun izini çıkarır: src/rvc/perde_izi.bin

Eğitim, yalnızca kayıtlarda geçen perdelerin satırlarını değiştirir. Uygulama modelin satırlarını bu izle karşılaştırıp
modelin hangi perdeleri öğrendiğini bulur. Her satırın 192 sayısı 8 öbekte toplanır; tablo geri elde edilemez.
Kullanım: python rvc_perde_izi.py <ön eğitimli dosyaların klasörü> <çıktı>"""
import sys, numpy as np, torch


def emb(yol):
    c = torch.load(yol, map_location="cpu", weights_only=True)
    return c.get("model", c.get("weight", c))["enc_p.emb_pitch.weight"].float().numpy()


def iz(e):
    return e.reshape(256, 24, 8).sum(1)


if __name__ == "__main__":
    b = [np.c_[np.linalg.norm(e, axis=1), iz(e)] for e in (emb(f"{sys.argv[1]}/f0G{k}k.pth") for k in (40, 48))]
    np.concatenate(b).astype("<f4").tofile(sys.argv[2])
