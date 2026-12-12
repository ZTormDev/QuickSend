//! Acts as a paired phone on the desktop: listens, advertises over mDNS and saves
//! incoming files to a folder. Usage:
//!
//!   quicksend-fake-phone --out <dir> [--dir <state dir>] [--port <n>] [--pair <quicksend://pair?...>]

use anyhow::{Context, Result};
use quicksend_core::discovery::Advertiser;
use quicksend_core::receiver::{IncomingFile, ReceiveHandler, ReceiverNode};
use quicksend_core::Peer;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

struct SaveToDir(PathBuf);

impl ReceiveHandler for SaveToDir {
    fn open(&self, file: &IncomingFile) -> Result<std::fs::File> {
        println!("<- receiving {} ({} bytes) from {}", file.name, file.size, file.from_name);
        Ok(std::fs::File::create(self.0.join(&file.name))?)
    }
    fn finished(&self, file: &IncomingFile, result: Result<(), String>) {
        match result {
            Ok(()) => println!("OK {} saved", file.name),
            Err(e) => {
                println!("!! {} failed: {e}", file.name);
                let _ = std::fs::remove_file(self.0.join(&file.name));
            }
        }
    }
    fn paired(&self, pc: &Peer) {
        println!("== paired with {} ({})", pc.name, &pc.fp[..12]);
    }
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

#[tokio::main]
async fn main() -> Result<()> {
    let out = PathBuf::from(arg("--out").context("--out <dir> is required")?);
    std::fs::create_dir_all(&out)?;
    let dir = arg("--dir").map(PathBuf::from).unwrap_or_else(|| out.join(".fake-phone"));
    let port: u16 = arg("--port").map(|p| p.parse()).transpose()?.unwrap_or(quicksend_core::DEFAULT_PORT);

    let node = ReceiverNode::new(&dir, "Fake Phone".into(), Arc::new(SaveToDir(out.clone())))?;
    let port = node.start(port)?;
    let fp = node.identity().fingerprint().to_string();
    let _adv = Advertiser::start(&fp, "Fake Phone", port)?;
    println!("listening on UDP {port}, fingerprint {}", &fp[..12]);
    println!("saving to {}", out.display());

    if let Some(uri) = arg("--pair") {
        println!("waiting for the PC to complete pairing...");
        let pc = node.pair(&uri, Duration::from_secs(120)).await?;
        println!("pairing complete: {}", pc.name);
    }
    tokio::signal::ctrl_c().await?;
    Ok(())
}
