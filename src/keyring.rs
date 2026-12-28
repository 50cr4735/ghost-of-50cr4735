//! Görüşmeye özel anahtarlar: **ileri gizlilik** (forward secrecy) ve anahtar yenileme.
//!
//! Oda parolasından türeyen anahtar yalnızca el sıkışmayı (ping/pong/ayrılma) korur. Ses, sohbet, dosya ve
//! görüntü her kişinin kendi **gönderici anahtarıyla** şifrelenir:
//! - Her kişi görüşme başında rastgele bir X25519 anahtar çifti üretir (diske hiç yazılmaz).
//! - Gönderici anahtarı rastgeledir; her karşı tarafa, iki kişinin X25519 ortak sırrından (ve oda
//!   anahtarından) HKDF ile türetilen anahtarla sarılıp ping içinde gönderilir.
//! - Gönderici anahtarı belirli aralıklarla yenilenir (normal: 30 dk, Ghost: 2 dk); eskisi silinir.
//!
//! Sonuç: Görüşme bittikten sonra parola ele geçse bile, kaydedilmiş trafik çözülemez; çünkü geçici
//! X25519 anahtarları bellekten silinmiştir. Parolayı bilen biri araya girip anahtarları değiştirirse
//! (ortadaki adam), iki tarafın gördüğü **güvenlik kodu** farklı olur.
//!
//! Paket: `[anahtar no:4][sayaç:8][şifreli veri + 16 bayt etiket]`, nonce = anahtar no ‖ sayaç.

use crate::crypto::Crypto;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroize;

/// Ping içindeki bir sarılmış anahtar: `[alıcı:8][anahtar no:4][şifreli anahtar 32 + etiket 16]`
pub const WRAP_LEN: usize = 8 + 4 + 32 + 16;
/// Yeni anahtar duyurulduktan bu kadar sonra kullanılmaya başlar (herkes almış olsun diye).
/// Uzun tutulur: kayıplı hatta üst üste birkaç ping düşse bile kimse sessiz kalmasın.
const SWITCH_AFTER: Duration = Duration::from_secs(8);
/// Kullanılmayan karşı taraf anahtarları bu süre sonra silinir.
const FORGET_AFTER: Duration = Duration::from_secs(90);

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("işletim sisteminin rastgele sayı kaynağı");
    b
}

struct Own {
    id: [u8; 4],
    key: [u8; 32],
    cipher: ChaCha20Poly1305,
    counter: u64,
    since: Instant,
}

impl Own {
    fn new() -> Own {
        let key = random_bytes::<32>();
        Own { id: random_bytes::<4>(), cipher: ChaCha20Poly1305::new(Key::from_slice(&key)), key, counter: 0, since: Instant::now() }
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

pub struct Keyring {
    room: Crypto,
    room_key: [u8; 32],
    secret: StaticSecret,
    public: [u8; 32],
    cur: Own,
    next: Option<Own>,
    rotate_every: Duration,
    /// Karşı tarafların gönderici anahtarları: anahtar no → (şifre, son kullanım, sahibinin açık anahtarı)
    known: HashMap<[u8; 4], (ChaCha20Poly1305, Instant, [u8; 32])>,
    /// Duyurduğumuz anahtarın (numarası `sarili_no`) kişilere sarılmış hâli: kişi → (açık anahtarı, sarma).
    /// Anahtar değişene dek aynı kalır; ping saniyede dört kez hazırlanır, X25519 her seferinde hesaplanmasın.
    sarili: HashMap<u64, ([u8; 32], [u8; WRAP_LEN])>,
    sarili_no: [u8; 4],
    allow_self: bool,
}

impl Drop for Keyring {
    fn drop(&mut self) {
        self.room_key.zeroize();
    }
}

impl Keyring {
    /// `ghost`: anahtar 2 dakikada bir yenilenir (normalde 30 dakikada bir).
    pub fn new(room_key: &[u8; 32], ghost: bool, allow_self: bool) -> Keyring {
        let mut room = Crypto::from_key(room_key);
        room.allow_self = allow_self;
        let secret = StaticSecret::from(random_bytes::<32>());
        let public = PublicKey::from(&secret).to_bytes();
        let mut k = Keyring {
            room,
            room_key: *room_key,
            secret,
            public,
            cur: Own::new(),
            next: None,
            rotate_every: Duration::from_secs(if ghost { 120 } else { 30 * 60 }),
            known: HashMap::new(),
            sarili: HashMap::new(),
            sarili_no: [0; 4],
            allow_self,
        };
        if allow_self {
            k.known.insert(k.cur.id, (k.cur.cipher.clone(), Instant::now(), public));
        }
        k
    }

    pub fn public(&self) -> [u8; 32] {
        self.public
    }

    /// El sıkışma paketleri (oda anahtarıyla).
    pub fn seal_room(&mut self, plain: &[u8], out: &mut Vec<u8>) {
        self.room.seal(plain, out);
    }

    pub fn open_room(&self, data: &[u8]) -> Option<Vec<u8>> {
        self.room.open(data)
    }

    fn rotate(&mut self) {
        let now = Instant::now();
        if self.next.as_ref().is_some_and(|n| now - n.since >= SWITCH_AFTER) {
            self.cur = self.next.take().unwrap(); // eskisi düşerken sıfırlanır
        } else if self.next.is_none() && now - self.cur.since >= self.rotate_every {
            let n = Own::new();
            if self.allow_self {
                self.known.insert(n.id, (n.cipher.clone(), now, self.public));
            }
            self.next = Some(n);
        }
    }

    /// Görüşme verisi (kendi gönderici anahtarımızla).
    pub fn seal(&mut self, plain: &[u8], out: &mut Vec<u8>) {
        self.rotate();
        let c = &mut self.cur;
        c.counter += 1;
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&c.id);
        nonce[4..].copy_from_slice(&c.counter.to_be_bytes());
        let ct = c.cipher.encrypt(Nonce::from_slice(&nonce), plain).expect("şifreleme başarısız");
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
    }

    /// Kendi gönderici anahtarımız hemen yenilenir: odadan çıkarılan kişi bundan sonrasını çözemez.
    pub fn yenile(&mut self) {
        self.next = Some(Own::new());
    }

    /// Bu kişinin gönderici anahtarları silinir: paketleri artık açılmaz.
    pub fn unut(&mut self, sahip: &[u8; 32]) {
        self.known.retain(|_, k| k.2 != *sahip);
    }

    /// Çözülen veri ve gönderenin geçici açık anahtarı
    pub fn open(&mut self, data: &[u8]) -> Option<(Vec<u8>, [u8; 32])> {
        if data.len() < 12 + 16 {
            return None;
        }
        let id: [u8; 4] = data[..4].try_into().unwrap();
        let (cipher, last, sahip) = self.known.get_mut(&id)?;
        let p = cipher.decrypt(Nonce::from_slice(&data[..12]), &data[12..]).ok()?;
        *last = Instant::now();
        Some((p, *sahip))
    }

    /// İki kişi arasındaki sarma anahtarı (yön başına ayrı).
    fn wrap_cipher(&self, from_pub: &[u8; 32], to_pub: &[u8; 32], peer_pub: &[u8; 32]) -> Option<ChaCha20Poly1305> {
        let shared = self.secret.diffie_hellman(&PublicKey::from(*peer_pub));
        if !shared.was_contributory() {
            return None; // geçersiz (düşük dereceli) açık anahtar
        }
        let hk = Hkdf::<Sha256>::new(Some(&self.room_key), shared.as_bytes());
        let mut info = b"g50-sarma-v2".to_vec();
        info.extend_from_slice(from_pub);
        info.extend_from_slice(to_pub);
        let mut k = [0u8; 32];
        hk.expand(&info, &mut k).ok()?;
        let c = ChaCha20Poly1305::new(Key::from_slice(&k));
        k.zeroize();
        Some(c)
    }

    /// Duyurduğumuz gönderici anahtarını `to` kişisine sarar (ping içine konur).
    pub fn wrap_for(&mut self, to: u64, to_pub: &[u8; 32]) -> Option<[u8; WRAP_LEN]> {
        self.rotate();
        let own = self.next.as_ref().unwrap_or(&self.cur);
        if self.sarili_no != own.id || self.sarili.len() >= 64 {
            self.sarili_no = own.id;
            self.sarili.clear();
        }
        if let Some((_, w)) = self.sarili.get(&to).filter(|(p, _)| p == to_pub) {
            return Some(*w);
        }
        let c = self.wrap_cipher(&self.public, to_pub, to_pub)?;
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&own.id);
        let ct = c.encrypt(Nonce::from_slice(&nonce), Payload { msg: &own.key, aad: &to.to_be_bytes() }).ok()?;
        let mut out = [0u8; WRAP_LEN];
        out[..8].copy_from_slice(&to.to_be_bytes());
        out[8..12].copy_from_slice(&own.id);
        out[12..].copy_from_slice(&ct);
        self.sarili.insert(to, (*to_pub, out));
        Some(out)
    }

    /// Bize sarılmış bir anahtar geldi: çöz ve öğren. `me`: bizim kimliğimiz.
    pub fn learn(&mut self, me: u64, from_pub: &[u8; 32], w: &[u8]) -> bool {
        if w.len() != WRAP_LEN || w[..8] != me.to_be_bytes() {
            return false;
        }
        let id: [u8; 4] = w[8..12].try_into().unwrap();
        if self.known.contains_key(&id) {
            return true;
        }
        let Some(c) = self.wrap_cipher(from_pub, &self.public.clone(), from_pub) else { return false };
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&id);
        let Ok(mut key) = c.decrypt(Nonce::from_slice(&nonce), Payload { msg: &w[12..], aad: &me.to_be_bytes() }) else {
            return false;
        };
        let now = Instant::now();
        self.known.retain(|_, k| now - k.1 < FORGET_AFTER);
        self.known.insert(id, (ChaCha20Poly1305::new(Key::from_slice(&key)), now, *from_pub));
        key.zeroize();
        true
    }

    /// Bu kişiyle aramızdaki güvenlik kodu: iki tarafta aynı görünmeli (ör. sesli okuyarak karşılaştırın).
    pub fn safety_code(&self, peer_pub: &[u8; 32]) -> String {
        safety_code(&self.public, peer_pub)
    }
}

pub fn safety_code(a: &[u8; 32], b: &[u8; 32]) -> String {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    let mut h = Sha256::new();
    h.update(b"g50-guvenlik-kodu-v2");
    h.update(x);
    h.update(y);
    let d = h.finalize();
    let n = u64::from_be_bytes(d[..8].try_into().unwrap()) % 1_000_000_000_000;
    let s = format!("{n:012}");
    format!("{} {} {} {}", &s[0..3], &s[3..6], &s[6..9], &s[9..12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anahtar_degisimi_ve_ileri_gizlilik() {
        let rk = [7u8; 32];
        let mut a = Keyring::new(&rk, false, false);
        let mut b = Keyring::new(&rk, false, false);
        // Henüz anahtar paylaşılmadı: çözülemez
        let mut p = Vec::new();
        a.seal(b"merhaba", &mut p);
        assert!(b.open(&p).is_none());
        // a → b anahtarını sarar, b öğrenir
        let w = a.wrap_for(2, &b.public()).unwrap();
        assert!(b.learn(2, &a.public(), &w));
        assert_eq!(b.open(&p), Some((b"merhaba".to_vec(), a.public())));
        // Başkası (aynı oda anahtarı, farklı geçici anahtar) çözemez
        let mut c = Keyring::new(&rk, false, false);
        assert!(!c.learn(2, &a.public(), &w));
        assert!(c.open(&p).is_none());
        // Saklanan sarma aynıdır; kişinin açık anahtarı değişince yenisi yapılır
        assert_eq!(a.wrap_for(2, &b.public()), Some(w));
        let w2 = a.wrap_for(2, &c.public()).unwrap();
        assert!(w2 != w && c.learn(2, &a.public(), &w2) && c.open(&p).is_some());
        // Kimliği tutmayan sarma reddedilir
        assert!(!c.learn(3, &a.public(), &w));
        // Odadan çıkarılanın anahtarı unutulur; bizimki de yenilenir
        c.unut(&a.public());
        assert!(c.open(&p).is_none());
        a.yenile();
        assert!(a.wrap_for(2, &b.public()).unwrap()[8..12] != w[8..12]);
        // Güvenlik kodu iki tarafta aynı, üçüncü kişiyle farklı
        assert_eq!(a.safety_code(&b.public()), b.safety_code(&a.public()));
        assert_ne!(a.safety_code(&b.public()), a.safety_code(&c.public()));
    }

    #[test]
    fn anahtar_yenilenir() {
        let rk = [1u8; 32];
        let mut a = Keyring::new(&rk, true, false);
        let mut b = Keyring::new(&rk, true, false);
        let first = a.cur.id;
        assert_eq!(a.wrap_for(9, &b.public()).unwrap()[8..12], first);
        a.rotate_every = Duration::from_millis(0);
        let w = a.wrap_for(9, &b.public()).unwrap(); // yeni anahtar duyurulur
        assert_ne!(w[8..12], first);
        assert!(b.learn(9, &a.public(), &w));
        let mut p = Vec::new();
        a.seal(b"x", &mut p);
        assert_eq!(&p[..4], &first); // henüz eskisiyle
        a.next.as_mut().unwrap().since -= SWITCH_AFTER;
        a.seal(b"y", &mut p);
        let mut q = Vec::new();
        a.seal(b"z", &mut q);
        assert_ne!(&q[..4], &first);
        assert_eq!(b.open(&q).unwrap().0, b"z");
    }
}
