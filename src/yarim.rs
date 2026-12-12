//! Sinir ağı ağırlıklarını yarı hassasiyette (16 bit) saklayan küçük paket biçimi.
//!
//! DeepFilterNet'in 36 MB'lık modelinin neredeyse tamamı 32 bitlik ağırlıklardır ve bunlar sıkışmaz. Derlemede
//! (`build.rs`) büyük ağırlık tabloları 16 bite indirilir, uygulama açarken yine 32 bite çevirir: hesaplama aynı
//! kalır, yalnızca ağırlıkların son basamakları yuvarlanır. Küçük tablolar (sabitler, 1e-12 gibi değerler) aynen durur.
//!
//! Paket (sıkıştırılmamış hâli), her dosya için:
//! `[ad uzunluğu:1][ad][dosya boyu:4][bölge sayısı:4]{[yer:4][boy:4]}[bölgeler dışındaki baytlar][üst baytlar][alt baytlar]`
//! Bu dosya hem derleme betiğinde hem uygulamada kullanılır.

use half::f16;

/// Bundan küçük tablolar 32 bit kalır.
#[allow(dead_code)]
const EN_KUCUK: usize = 1024;

/// ONNX (protobuf) içinde 32 bitlik ağırlık verisinin bulunduğu bölgeler: (yer, bayt).
#[allow(dead_code)]
fn bolgeler(onnx: &[u8]) -> Vec<(usize, usize)> {
    fn varint(b: &[u8], p: &mut usize) -> Option<u64> {
        let (mut v, mut k) = (0u64, 0);
        loop {
            let x = *b.get(*p)?;
            *p += 1;
            v |= ((x & 0x7f) as u64) << k;
            if x & 0x80 == 0 {
                return Some(v);
            }
            k += 7;
            if k > 63 {
                return None;
            }
        }
    }
    /// (alan no, değer, veri yeri, veri boyu)
    fn alanlar(b: &[u8], bas: usize, son: usize) -> Vec<(u64, u64, usize, usize)> {
        let mut v = Vec::new();
        let mut p = bas;
        while p < son {
            let Some(t) = varint(b, &mut p) else { break };
            match t & 7 {
                0 => {
                    let Some(x) = varint(b, &mut p) else { break };
                    v.push((t >> 3, x, 0, 0));
                }
                1 => p += 8,
                5 => p += 4,
                2 => {
                    let Some(n) = varint(b, &mut p) else { break };
                    if p + n as usize > son {
                        break;
                    }
                    v.push((t >> 3, 0, p, n as usize));
                    p += n as usize;
                }
                _ => break,
            }
        }
        v
    }
    let mut out = Vec::new();
    let mut tensor = |p: usize, n: usize| {
        let a = alanlar(onnx, p, p + n);
        // data_type = 1 (FLOAT), raw_data = 9
        if a.iter().any(|x| x.0 == 2 && x.1 == 1) {
            if let Some(r) = a.iter().find(|x| x.0 == 9) {
                let veri = &onnx[r.2..r.2 + r.3];
                let sigar = veri.chunks_exact(4).all(|c| f32::from_le_bytes(c.try_into().unwrap()).abs() < 65_000.0);
                if r.3 >= EN_KUCUK && r.3 % 4 == 0 && sigar {
                    out.push((r.2, r.3));
                }
            }
        }
    };
    // Model.graph(7) → initializer(5) ve node(1).attribute(5).t(5)
    for g in alanlar(onnx, 0, onnx.len()).into_iter().filter(|x| x.0 == 7) {
        for x in alanlar(onnx, g.2, g.2 + g.3) {
            match x.0 {
                5 => tensor(x.2, x.3),
                1 => {
                    for a in alanlar(onnx, x.2, x.2 + x.3).into_iter().filter(|y| y.0 == 5) {
                        for t in alanlar(onnx, a.2, a.2 + a.3).into_iter().filter(|y| y.0 == 5) {
                            tensor(t.2, t.3);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// Bir dosyayı pakete ekler. Dönen: 16 bite inen veri (bayt).
#[allow(dead_code)]
pub fn ekle(paket: &mut Vec<u8>, ad: &str, veri: &[u8]) -> usize {
    let b = if ad.ends_with(".onnx") { bolgeler(veri) } else { Vec::new() };
    paket.push(ad.len() as u8);
    paket.extend_from_slice(ad.as_bytes());
    paket.extend_from_slice(&(veri.len() as u32).to_le_bytes());
    paket.extend_from_slice(&(b.len() as u32).to_le_bytes());
    for (p, n) in &b {
        paket.extend_from_slice(&(*p as u32).to_le_bytes());
        paket.extend_from_slice(&(*n as u32).to_le_bytes());
    }
    let mut at = 0;
    for (p, n) in &b {
        paket.extend_from_slice(&veri[at..*p]);
        at = p + n;
    }
    paket.extend_from_slice(&veri[at..]);
    let h: Vec<[u8; 2]> = b
        .iter()
        .flat_map(|(p, n)| veri[*p..p + n].chunks_exact(4))
        .map(|c| f16::from_f32(f32::from_le_bytes(c.try_into().unwrap())).to_le_bytes())
        .collect();
    // Üst baytlar (işaret + üs) birbirine benzer: yan yana konunca sıkışır.
    paket.extend(h.iter().map(|x| x[1]));
    paket.extend(h.iter().map(|x| x[0]));
    h.len() * 4
}

/// Paketi açar: (ad, dosya). Bozuksa None.
#[allow(dead_code)]
pub fn ac(mut p: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    fn al<'a>(p: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, b) = p.split_at_checked(n)?;
        *p = b;
        Some(a)
    }
    fn u32le(p: &mut &[u8]) -> Option<usize> {
        Some(u32::from_le_bytes(al(p, 4)?.try_into().ok()?) as usize)
    }
    let mut out = Vec::new();
    while !p.is_empty() {
        let n = al(&mut p, 1)?[0] as usize;
        let ad = std::str::from_utf8(al(&mut p, n)?).ok()?.to_string();
        let boy = u32le(&mut p)?;
        let sayi = u32le(&mut p)?;
        let mut b = Vec::new();
        for _ in 0..sayi {
            b.push((u32le(&mut p)?, u32le(&mut p)?));
        }
        let yarim: usize = b.iter().map(|x| x.1 / 4).sum();
        let mut duz = al(&mut p, boy.checked_sub(yarim * 4)?)?;
        let (ust, alt) = (al(&mut p, yarim)?, al(&mut p, yarim)?);
        let mut v = Vec::with_capacity(boy);
        let mut k = 0;
        for (yer, n) in b {
            v.extend_from_slice(al(&mut duz, yer.checked_sub(v.len())?)?);
            for _ in 0..n / 4 {
                v.extend_from_slice(&f16::from_le_bytes([alt[k], ust[k]]).to_f32().to_le_bytes());
                k += 1;
            }
        }
        v.extend_from_slice(duz);
        out.push((ad, v));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bozuk_paket_cokmez() {
        let mut p = Vec::new();
        ekle(&mut p, "a.ini", b"merhaba");
        assert_eq!(ac(&p).unwrap(), [("a.ini".to_string(), b"merhaba".to_vec())]);
        for n in 1..p.len() {
            assert!(ac(&p[..n]).is_none(), "{n}");
        }
    }
}
