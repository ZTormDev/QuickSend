//! Wire protocol. Every request uses its own bidirectional QUIC stream:
//!
//! ```text
//! opener -> other : [u32 BE len][JSON Request]
//! File only       : [size bytes of content][32-byte BLAKE3 of content]
//! other -> opener : [u32 BE len][JSON Response]
//! ```
//!
//! The PC always opens the connection, but either side opens streams on it to send files.
//!
//! Several files are sent concurrently on separate streams of one connection.

use anyhow::{bail, Result};
use quinn::{RecvStream, SendStream};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const ALPN: &[u8] = b"quicksend/1";
const MAX_MESSAGE: usize = 64 * 1024;

/// Application error codes used when resetting/stopping a stream.
pub const ERR_REJECTED: u32 = 1;
pub const ERR_CANCELLED: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// PC -> phone during pairing. The phone answers with [`Response::PairProof`].
    Pair { name: String },
    /// PC -> phone, right after connecting: "I can receive files over this connection".
    /// Phone -> PC: checks that the connection is alive. Answered with [`Response::Done`].
    Hello { name: String },
    /// A file follows on the same stream.
    File(FileHeader),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileHeader {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub mime: Option<String>,
    #[serde(default)]
    pub modified_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// Proves the phone saw the QR code: HMAC(token, pc_fp || phone_fp).
    PairProof { name: String, mac: String },
    /// File stored and verified.
    Done,
    Rejected { reason: String },
}

pub async fn write_msg<T: Serialize>(send: &mut SendStream, msg: &T) -> Result<()> {
    let body = serde_json::to_vec(msg)?;
    let mut frame = Vec::with_capacity(4 + body.len());
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(&body);
    send.write_all(&frame).await?;
    Ok(())
}

pub async fn read_msg<T: DeserializeOwned>(recv: &mut RecvStream) -> Result<T> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_MESSAGE {
        bail!("message too large ({len} bytes)");
    }
    let mut body = vec![0u8; len];
    recv.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

/// Pairing proof. The token only ever travels inside the QR code shown on the PC screen,
/// so a device on the LAN impersonating the phone cannot compute this.
pub fn pair_mac(token: &str, pc_fp: &str, phone_fp: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token.as_bytes());
    let mut ctx = ring::hmac::Context::with_key(&key);
    ctx.update(b"quicksend-pair-v1\0");
    ctx.update(pc_fp.as_bytes());
    ctx.update(b"\0");
    ctx.update(phone_fp.as_bytes());
    hex::encode(ctx.sign().as_ref())
}

pub fn verify_pair_mac(token: &str, pc_fp: &str, phone_fp: &str, mac: &str) -> bool {
    let Ok(mac) = hex::decode(mac) else { return false };
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token.as_bytes());
    let mut msg = Vec::new();
    msg.extend_from_slice(b"quicksend-pair-v1\0");
    msg.extend_from_slice(pc_fp.as_bytes());
    msg.push(0);
    msg.extend_from_slice(phone_fp.as_bytes());
    ring::hmac::verify(&key, &msg, &mac).is_ok()
}

/// Makes a received file name safe to create: no directories, no reserved characters.
pub fn sanitize_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "file".to_string()
    } else {
        shorten(trimmed, 200)
    }
}

/// Cuts a file name to `max` bytes (file systems allow 255), keeping its extension.
fn shorten(name: String, max: usize) -> String {
    if name.len() <= max {
        return name;
    }
    let ext = name.rfind('.').map(|i| &name[i..]).filter(|e| e.len() <= 16).unwrap_or("");
    let mut end = max - ext.len();
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ext}", &name[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_roundtrip() {
        let mac = pair_mac("tok", "pc", "phone");
        assert!(verify_pair_mac("tok", "pc", "phone", &mac));
        assert!(!verify_pair_mac("other", "pc", "phone", &mac));
        assert!(!verify_pair_mac("tok", "pc", "attacker", &mac));
    }

    #[test]
    fn sanitize() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name("C:\\x\\a:b.txt"), "a_b.txt");
        assert_eq!(sanitize_file_name(".."), "file");
        let long = sanitize_file_name(&format!("{}.jpg", "ñ".repeat(300)));
        assert!(long.len() <= 200 && long.ends_with("ñ.jpg"));
    }
}
