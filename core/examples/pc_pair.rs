//! PC-side pairing from the command line (the tray app does the same from its UI).
//! Writes the pairing URI to `<dir>/pair-uri.txt`, then waits for a phone over mDNS.
//!
//!   cargo run -p quicksend-core --features mdns --example pc_pair -- <data dir>

use quicksend_core::pairing::{complete_on_pc, PairingTicket};
use quicksend_core::{sender::Sender, Identity, PeerStore};
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("data dir"));
    let identity = Identity::load_or_create(&dir)?;
    let ticket = PairingTicket::new(&identity, "Test PC")?;
    std::fs::write(dir.join("pair-uri.txt"), ticket.to_uri())?;
    println!("{}", ticket.to_uri());
    let sender = Sender::new(identity.clone())?;
    let phone = complete_on_pc(sender.endpoint(), &identity, &ticket, Duration::from_secs(60)).await?;
    println!("paired with {} at {:?}", phone.name, phone.addr);
    let mut peers = PeerStore::load(&dir)?;
    peers.clear()?;
    peers.upsert(phone)?;
    Ok(())
}
