//! Asks a server on the internet which address this computer has there. Behind
//! a router, players from outside only reach that one. (STUN, RFC 5389)

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

const BINDING_REQUEST: u16 = 0x0001;
const BINDING_ANSWER: u16 = 0x0101;
const COOKIE: u32 = 0x2112_A442;
const HEADER: usize = 20;
const XOR_MAPPED_ADDRESS: u16 = 0x0020;
const IPV4: u8 = 1;

pub type Ticket = [u8; 12];

pub fn question(ticket: Ticket) -> [u8; HEADER] {
    let mut bytes = [0; HEADER];
    bytes[..2].copy_from_slice(&BINDING_REQUEST.to_be_bytes());
    bytes[4..8].copy_from_slice(&COOKIE.to_be_bytes());
    bytes[8..].copy_from_slice(&ticket);
    bytes
}

/// The address in an answer to the question with this ticket.
pub fn answer(bytes: &[u8], ticket: Ticket) -> Option<SocketAddr> {
    let number = |at: usize| Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
    if number(0)? != BINDING_ANSWER || bytes.get(4..8)? != COOKIE.to_be_bytes() {
        return None;
    }
    if bytes.get(8..HEADER)? != ticket {
        return None;
    }
    let mut at = HEADER;
    loop {
        let (kind, length) = (number(at)?, number(at + 2)? as usize);
        let value = bytes.get(at + 4..at + 4 + length)?;
        if kind == XOR_MAPPED_ADDRESS && length >= 8 && value[1] == IPV4 {
            let port = u16::from_be_bytes([value[2], value[3]]) ^ (COOKIE >> 16) as u16;
            let ip = u32::from_be_bytes(value[4..8].try_into().ok()?) ^ COOKIE;
            return Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port));
        }
        // Each is filled up to whole words.
        at += 4 + length.next_multiple_of(4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_an_answer_and_nothing_else() {
        let ticket = *b"abcdefghijkl";
        let mut bytes = question(ticket).to_vec();
        bytes[..2].copy_from_slice(&BINDING_ANSWER.to_be_bytes());
        // Something unknown of three bytes first.
        bytes.extend([0x80, 0x22, 0, 3, 1, 2, 3, 0]);
        bytes.extend([0, 0x20, 0, 8, 0, IPV4]);
        bytes.extend((5000u16 ^ 0x2112).to_be_bytes());
        bytes.extend((u32::from(Ipv4Addr::new(203, 0, 113, 7)) ^ COOKIE).to_be_bytes());
        assert_eq!(
            answer(&bytes, ticket),
            Some("203.0.113.7:5000".parse().unwrap())
        );
        assert_eq!(answer(&bytes, *b"other ticket"), None);
        for length in 0..bytes.len() {
            assert_eq!(answer(&bytes[..length], ticket), None);
        }
    }
}
