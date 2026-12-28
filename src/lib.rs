//! Mokoko — basit ama etkili P2P sesli görüşme çekirdeği (bire bir ya da 8 kişiye kadar oda).
//!
//! Akış:
//!   Mikrofon → 48 kHz → DeepFilterNet3 → AGC → Opus (20 ms) + kayıp varsa önceki karenin yedeği → şifrele → herkese UDP
//!   UDP → çöz → kişiye özel jitter tamponu → Opus çözme / PLC → hız ayarı (gecikme) → karıştır → ses düzeyi → hoparlör
//!   Odada birbirini bulma: `room` + `signal` (MQTT üzerinden şifreli adres duyurusu)

pub mod agc;
pub mod ai;
pub mod aimodel;
pub mod chat;
pub mod cikartma;
pub mod audio;
pub mod beatrice;
pub mod codec;
pub mod crypto;
pub mod cue;
pub mod denoise;
mod dfn;
pub mod ekip;
pub mod engine;
pub mod esnek;
pub mod fon;
pub mod gecmis;
pub mod hat;
pub mod jitter;
pub mod kasa;
pub mod keyring;
pub mod oncelik;
pub mod parca;
pub mod plc;
#[cfg(target_os = "linux")]
pub mod pulse;
pub mod portre;
pub mod resample;
pub mod room;
#[cfg_attr(target_os = "android", path = "rvc/yok.rs")]
pub mod rvc;
pub mod saat;
pub mod sesli;
pub mod signal;
pub mod stun;
pub mod temiz;
pub mod tor;
pub mod video;
pub mod voice;
#[cfg(target_os = "linux")]
pub mod webp;
pub mod yanki;
pub mod yonet;
#[cfg(test)]
mod hiz;
