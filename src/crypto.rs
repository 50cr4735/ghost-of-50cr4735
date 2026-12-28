//! Parola tabanlı şifreleme (ChaCha20-Poly1305). Görüşmede yalnızca el sıkışma ve buluşma duyuruları bu
//! anahtarla şifrelenir; ses, sohbet, dosya ve görüntü `keyring` içindeki görüşmeye özel anahtarlarla.
//!
//! Paket biçimi: [gönderen_id: 4][sayaç: 8][şifreli veri + 16 bayt etiket]
//! Nonce = gönderen_id || sayaç  ->  her paket için benzersiz.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};

pub struct Crypto {
    cipher: ChaCha20Poly1305,
    sender_id: [u8; 4],
    counter: u64,
    /// Test modunda kendi paketlerimizi de kabul ederiz.
    pub allow_self: bool,
}

/// Paroladan anahtar: Argon2id. Her deneme 64 MB (Ghost modunda 256 MB) bellek ve onlarca ms ister;
/// ekran kartıyla saniyede milyarlarca parola denemek imkânsız hâle gelir.
/// `salt`: oda adı gibi, aynı parolanın farklı yerlerde farklı anahtar vermesini sağlar.
pub fn stretch(password: &str, salt: &str, ghost: bool) -> [u8; 32] {
    use argon2::{Algorithm, Argon2, Params, Version};
    let (m_kib, t) = if ghost { (256 * 1024, 4) } else { (64 * 1024, 3) };
    let params = Params::new(m_kib, t, 1, Some(32)).expect("argon2 ayarı");
    let salt: [u8; 32] = Sha256::digest(salt.as_bytes()).into();
    let mut out = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &salt, &mut out)
        .expect("argon2");
    out
}

fn sub_key(k: &[u8; 32], label: &str) -> [u8; 32] {
    let mut d = Sha256::new();
    d.update(k);
    d.update(label.as_bytes());
    d.finalize().into()
}

/// Oda adı karşılaştırması büyük/küçük harf ve fazla boşluklara duyarsız olsun.
pub fn normalize_room(room: &str) -> String {
    room.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Bir odanın anahtarları: ses paketleri, buluşma duyuruları ve buluşma konusu ayrı anahtarlardan.
pub struct RoomKeys {
    pub audio: [u8; 32],
    pub signal: [u8; 32],
    /// MQTT konusu (oda adını ve parolayı açığa vurmaz)
    pub topic: String,
    /// Ghost odasının gizli (.onion) adresinin tohumu
    pub onion: [u8; 32],
}

/// Oda anahtarları. Ghost odaları normal odalardan tamamen ayrıdır (aynı ad ve parola bile başka oda olur).
pub fn room_keys(room: &str, password: &str, ghost: bool) -> RoomKeys {
    anahtarlar(room, password, if ghost { "ghost" } else { "normal" }, ghost)
}

/// Normal modda birinin kurduğu odanın ("Oda Kur") anahtarları: aynı ad ve parolalı Buluşma Noktası'ndan ayrıdır.
pub fn kurulan_keys(room: &str, password: &str) -> RoomKeys {
    anahtarlar(room, password, "kurulan", false)
}

fn anahtarlar(room: &str, password: &str, mode: &str, ghost: bool) -> RoomKeys {
    let k = stretch(password, &format!("g50-oda-v2:{mode}:{}", normalize_room(room)), ghost);
    let t = sub_key(&k, "konu");
    RoomKeys {
        audio: sub_key(&k, "ses"),
        signal: sub_key(&k, "sinyal"),
        topic: format!("g50/v2/{}", t[..16].iter().map(|b| format!("{b:02x}")).collect::<String>()),
        onion: sub_key(&k, "onion"),
    }
}

/// Ekibin anahtarları. Ekip anahtarı zaten 256 bit rastgeledir, Argon2 gerekmez.
pub struct EkipKeys {
    pub id: [u8; 8],
    /// MQTT konusu
    pub konu: String,
    pub mesaj: [u8; 32],
    /// Ortak sohbetin konusu ve anahtarı
    pub sohbet: String,
    pub sohbet_anahtar: [u8; 32],
    /// Ekibin görüşme odası
    pub oda: RoomKeys,
}

pub fn ekip_keys(k: &[u8; 32]) -> EkipKeys {
    let konu = |ad: &str| sub_key(k, ad)[..16].iter().map(|b| format!("{b:02x}")).collect::<String>();
    EkipKeys {
        id: sub_key(k, "ekip-kimlik")[..8].try_into().unwrap(),
        konu: format!("g50/e1/{}", konu("ekip-konu")),
        mesaj: sub_key(k, "ekip-mesaj"),
        sohbet: format!("g50/e2/{}", konu("ekip-sohbet-konu")),
        sohbet_anahtar: sub_key(k, "ekip-sohbet"),
        oda: RoomKeys {
            audio: sub_key(k, "ekip-oda-ses"),
            signal: sub_key(k, "ekip-oda-sinyal"),
            topic: format!("g50/v2/{}", konu("ekip-oda-konu")),
            onion: sub_key(k, "ekip-oda-onion"),
        },
    }
}

impl Crypto {
    /// Bire bir (kodla) görüşme parolası.
    pub fn new(password: &str, ghost: bool) -> Self {
        Self::from_key(&stretch(password, if ghost { "g50-kod-v2:ghost" } else { "g50-kod-v2:normal" }, ghost))
    }

    pub fn from_key(key: &[u8; 32]) -> Self {
        let cipher = ChaCha20Poly1305::new(Key::from_slice(key));

        // Her oturumda rastgele gönderen kimliği -> iki taraf aynı nonce'u (pratikte) asla üretmez.
        let sender_id = crate::keyring::random_bytes::<4>();

        Crypto { cipher, sender_id, counter: 0, allow_self: false }
    }

    pub fn seal(&mut self, plain: &[u8], out: &mut Vec<u8>) {
        self.counter += 1;
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&self.sender_id);
        nonce[4..].copy_from_slice(&self.counter.to_be_bytes());
        let ct = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce), plain)
            .expect("şifreleme başarısız");
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
    }

    pub fn open(&self, data: &[u8]) -> Option<Vec<u8>> {
        if data.len() < 12 + 16 {
            return None;
        }
        let (nonce, ct) = data.split_at(12);
        if !self.allow_self && nonce[..4] == self.sender_id {
            // Kendi paketimiz (yansıma) — yok say.
            return None;
        }
        self.cipher.decrypt(Nonce::from_slice(nonce), ct).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oda_anahtari_modlara_gore_ayri() {
        let t = std::time::Instant::now();
        let n = room_keys("Oda  Bir", "parola", false);
        let n_ms = t.elapsed().as_millis();
        let t = std::time::Instant::now();
        let g = room_keys("oda bir", "parola", true);
        let g_ms = t.elapsed().as_millis();
        println!("anahtar türetme: normal {n_ms} ms, ghost {g_ms} ms");
        assert_eq!(n.audio, room_keys("oda bir", "parola", false).audio);
        assert_ne!(n.audio, g.audio);
        assert_ne!(n.topic, g.topic);
        assert_ne!(n.audio, room_keys("oda bir", "parolA", false).audio);
    }
}
