//! Pairing: the PC shows a QR code with its certificate fingerprint and a one-time
//! token. The phone scans it, trusts that fingerprint, and waits. The PC then finds
//! the phone on the LAN, connects, and the phone proves it saw the QR by returning
//! HMAC(token, pc_fp || phone_fp). The token never crosses the network.

use crate::identity::Identity;
use crate::peers::Peer;
use crate::proto::{read_msg, verify_pair_mac, write_msg, Request, Response};
use crate::tls::{peer_fingerprint, ServerPin};
use crate::transport::{client_config, SERVER_NAME};
use anyhow::{anyhow, bail, Context, Result};
use quinn::Endpoint;
use std::net::SocketAddr;
use std::time::Duration;

const SCHEME_PREFIX: &str = "quicksend://pair";

#[derive(Debug, Clone, PartialEq)]
pub struct PairingTicket {
    pub pc_fp: String,
    pub pc_name: String,
    pub token: String,
}

impl PairingTicket {
    pub fn new(identity: &Identity, pc_name: &str) -> Result<Self> {
        let mut token = [0u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut token)
            .map_err(|_| anyhow!("system RNG failed"))?;
        Ok(Self {
            pc_fp: identity.fingerprint().to_string(),
            pc_name: pc_name.to_string(),
            token: hex::encode(token),
        })
    }

    /// The string encoded in the QR code.
    pub fn to_uri(&self) -> String {
        let mut url = url::Url::parse(SCHEME_PREFIX).expect("static URL");
        url.query_pairs_mut()
            .append_pair("v", "1")
            .append_pair("fp", &self.pc_fp)
            .append_pair("t", &self.token)
            .append_pair("n", &self.pc_name);
        url.to_string()
    }

    pub fn parse(uri: &str) -> Result<Self> {
        let url = url::Url::parse(uri.trim()).context("not a QuickSend QR code")?;
        if url.scheme() != "quicksend" || url.host_str() != Some("pair") {
            bail!("not a QuickSend pairing code");
        }
        let get = |key: &str| {
            url.query_pairs()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.into_owned())
        };
        let pc_fp = get("fp").ok_or_else(|| anyhow!("pairing code has no fingerprint"))?;
        let token = get("t").ok_or_else(|| anyhow!("pairing code has no token"))?;
        if pc_fp.len() != 64 || !pc_fp.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("invalid fingerprint in pairing code");
        }
        Ok(Self { pc_fp: pc_fp.to_lowercase(), token, pc_name: get("n").unwrap_or_else(|| "PC".into()) })
    }
}

/// PC side: tries to complete pairing with a phone at `addr`.
pub async fn try_pair_at(
    endpoint: &Endpoint,
    identity: &Identity,
    ticket: &PairingTicket,
    addr: SocketAddr,
) -> Result<Peer> {
    let config = client_config(identity, ServerPin::Any)?;
    let connecting = endpoint.connect_with(config, addr, SERVER_NAME)?;
    let conn = tokio::time::timeout(Duration::from_secs(2), connecting)
        .await
        .map_err(|_| anyhow!("timed out"))??;
    let phone_fp = peer_fingerprint(&conn).ok_or_else(|| anyhow!("phone sent no certificate"))?;

    let (mut send, mut recv) = conn.open_bi().await?;
    write_msg(&mut send, &Request::Pair { name: ticket.pc_name.clone() }).await?;
    send.finish()?;
    let response = tokio::time::timeout(Duration::from_secs(5), read_msg::<Response>(&mut recv))
        .await
        .map_err(|_| anyhow!("timed out waiting for proof"))??;
    conn.close(0u32.into(), b"paired");

    match response {
        Response::PairProof { name, mac } => {
            if !verify_pair_mac(&ticket.token, &ticket.pc_fp, &phone_fp, &mac) {
                bail!("invalid pairing proof");
            }
            Ok(Peer { fp: phone_fp, name, addr: Some(addr), paired_at_ms: crate::now_ms() })
        }
        Response::Rejected { reason } => bail!("phone refused pairing: {reason}"),
        other => bail!("unexpected response: {other:?}"),
    }
}

/// PC side: keeps looking for the phone that scanned `ticket` until `timeout`.
#[cfg(feature = "mdns")]
pub async fn complete_on_pc(
    endpoint: &Endpoint,
    identity: &Identity,
    ticket: &PairingTicket,
    timeout: Duration,
) -> Result<Peer> {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        let services = crate::discovery::browse(None, Duration::from_millis(1500)).await?;
        for service in services {
            for addr in &service.addrs {
                match try_pair_at(endpoint, identity, ticket, *addr).await {
                    Ok(peer) => return Ok(peer),
                    Err(e) => log::debug!("pairing attempt at {addr} failed: {e:#}"),
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    bail!("no phone completed pairing in time")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_roundtrip() {
        let t = PairingTicket { pc_fp: "a".repeat(64), pc_name: "My PC & más".into(), token: "abc123".into() };
        assert_eq!(PairingTicket::parse(&t.to_uri()).unwrap(), t);
    }
}
