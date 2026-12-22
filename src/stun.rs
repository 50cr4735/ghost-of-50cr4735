//! Minimal STUN istemcisi (RFC 5389): bu bilgisayarın internetten görünen
//! adresini (dış IP:port) öğrenir ve NAT türünü kabaca belirler.
//!
//! Aynı UDP soketi hem STUN hem ses için kullanılır; böylece modemin açtığı
//! eşleme (dış port) görüşme boyunca aynı kalır ve karşı taraf oraya ulaşabilir.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

const MAGIC: u32 = 0x2112_A442;

/// Herkese açık, ücretsiz STUN sunucuları (yalnızca adres öğrenmek için; ses buradan geçmez).
pub const SERVERS: &[&str] = &[
    "stun.l.google.com:19302",
    "stun.cloudflare.com:3478",
    "stun1.l.google.com:19302",
    "stun.nextcloud.com:3478",
];

fn txid() -> [u8; 12] {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut id = [0u8; 12];
    let bytes = (t ^ ((std::process::id() as u128) << 64)).to_le_bytes();
    id.copy_from_slice(&bytes[..12]);
    id
}

pub fn request(id: &[u8; 12]) -> [u8; 20] {
    let mut r = [0u8; 20];
    r[0..2].copy_from_slice(&0x0001u16.to_be_bytes()); // Binding Request
    r[2..4].copy_from_slice(&0u16.to_be_bytes());
    r[4..8].copy_from_slice(&MAGIC.to_be_bytes());
    r[8..20].copy_from_slice(id);
    r
}

/// STUN Binding Response'tan dış adresi çıkarır.
pub fn parse_response(b: &[u8], id: &[u8; 12]) -> Option<SocketAddr> {
    if b.len() < 20 || b[0..2] != [0x01, 0x01] || b[4..8] != MAGIC.to_be_bytes() || &b[8..20] != id {
        return None;
    }
    let len = u16::from_be_bytes([b[2], b[3]]) as usize;
    let attrs = b.get(20..20 + len)?;
    let mut i = 0;
    let mut plain: Option<SocketAddr> = None;
    while i + 4 <= attrs.len() {
        let t = u16::from_be_bytes([attrs[i], attrs[i + 1]]);
        let l = u16::from_be_bytes([attrs[i + 2], attrs[i + 3]]) as usize;
        let v = attrs.get(i + 4..i + 4 + l)?;
        if v.len() >= 8 && v[1] == 0x01 {
            let port = u16::from_be_bytes([v[2], v[3]]);
            let ip = [v[4], v[5], v[6], v[7]];
            match t {
                0x0020 => {
                    // XOR-MAPPED-ADDRESS
                    let m = MAGIC.to_be_bytes();
                    let port = port ^ (MAGIC >> 16) as u16;
                    let ip = Ipv4Addr::new(ip[0] ^ m[0], ip[1] ^ m[1], ip[2] ^ m[2], ip[3] ^ m[3]);
                    return Some(SocketAddr::new(IpAddr::V4(ip), port));
                }
                0x0001 => plain = Some(SocketAddr::new(IpAddr::V4(ip.into()), port)),
                _ => {}
            }
        }
        i += 4 + ((l + 3) & !3);
    }
    plain
}

fn resolve(server: &str) -> Option<SocketAddr> {
    server.to_socket_addrs().ok()?.find(|a| a.is_ipv4())
}

/// Tek bir sunucuya sorar. Soketin okuma zaman aşımı kısa olmalı.
fn query(sock: &UdpSocket, server: SocketAddr) -> Option<SocketAddr> {
    let id = txid();
    let req = request(&id);
    let mut buf = [0u8; 512];
    let deadline = Instant::now() + Duration::from_millis(1500);
    let mut next_send = Instant::now();
    while Instant::now() < deadline {
        if Instant::now() >= next_send {
            let _ = sock.send_to(&req, server);
            next_send = Instant::now() + Duration::from_millis(400);
        }
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            if from == server {
                if let Some(a) = parse_response(&buf[..n], &id) {
                    return Some(a);
                }
            }
        }
    }
    None
}

pub enum NatKind {
    /// İki sunucu aynı dış portu gördü: NAT delme büyük ihtimalle çalışır.
    Friendly,
    /// Dış port sunucuya göre değişiyor (simetrik NAT): delme zor.
    Symmetric,
    /// Sadece bir sunucu yanıt verdi: belirlenemedi.
    Unknown,
}

pub struct Discovery {
    pub public: SocketAddr,
    pub nat: NatKind,
    /// Eşlemeyi canlı tutmak için kullanılacak sunucu.
    pub keepalive_server: SocketAddr,
}

/// Dış adresi bulur ve NAT türünü belirler. Soketin read_timeout'u ayarlı olmalı.
pub fn discover(sock: &UdpSocket) -> Option<Discovery> {
    let mut results: Vec<(SocketAddr, SocketAddr)> = Vec::new(); // (sunucu, dış adres)
    for s in SERVERS {
        let Some(server) = resolve(s) else { continue };
        // Farklı IP'deki iki sunucu yeterli.
        if results.iter().any(|(sv, _)| sv.ip() == server.ip()) {
            continue;
        }
        if let Some(addr) = query(sock, server) {
            results.push((server, addr));
            if results.len() == 2 {
                break;
            }
        }
    }
    let (server, public) = *results.first()?;
    let nat = match results.get(1) {
        Some((_, b)) if *b == public => NatKind::Friendly,
        Some(_) => NatKind::Symmetric,
        None => NatKind::Unknown,
    };
    Some(Discovery { public, nat, keepalive_server: server })
}

/// Modemdeki eşlemeyi canlı tutmak için yanıt beklemeden istek gönderir. Yanıtı tanımak için isteğin kimliğini döner.
pub fn send_keepalive(sock: &UdpSocket, server: SocketAddr) -> [u8; 12] {
    let id = txid();
    let _ = sock.send_to(&request(&id), server);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xor_mapped_address() {
        // RFC 5769 örnek yanıtından IPv4 XOR-MAPPED-ADDRESS: 192.0.2.1:32853
        let id = [0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae];
        let mut b = vec![0x01, 0x01, 0x00, 0x0c];
        b.extend_from_slice(&MAGIC.to_be_bytes());
        b.extend_from_slice(&id);
        b.extend_from_slice(&[0x00, 0x20, 0x00, 0x08, 0x00, 0x01, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43]);
        assert_eq!(parse_response(&b, &id), Some("192.0.2.1:32853".parse().unwrap()));
    }
}
