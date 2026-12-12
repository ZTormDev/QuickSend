use crate::identity::write_atomic;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// A paired device, identified by its certificate fingerprint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Peer {
    pub fp: String,
    pub name: String,
    /// Last address the device was reached at (PC side: the phone's QUIC address).
    #[serde(default)]
    pub addr: Option<SocketAddr>,
    #[serde(default)]
    pub paired_at_ms: i64,
}

/// Paired devices persisted as `peers.json`.
pub struct PeerStore {
    path: PathBuf,
    peers: Vec<Peer>,
}

impl PeerStore {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join("peers.json");
        let peers = match std::fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { path, peers })
    }

    /// Re-reads the file (another process may have changed it).
    pub fn reload(&mut self) -> Result<()> {
        let dir = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        *self = Self::load(&dir)?;
        Ok(())
    }

    pub fn list(&self) -> &[Peer] {
        &self.peers
    }

    pub fn get(&self, fp: &str) -> Option<&Peer> {
        self.peers.iter().find(|p| p.fp == fp)
    }

    pub fn first(&self) -> Option<&Peer> {
        self.peers.first()
    }

    pub fn upsert(&mut self, peer: Peer) -> Result<()> {
        match self.peers.iter_mut().find(|p| p.fp == peer.fp) {
            Some(existing) => *existing = peer,
            None => self.peers.push(peer),
        }
        self.save()
    }

    pub fn set_addr(&mut self, fp: &str, addr: SocketAddr) -> Result<()> {
        if let Some(p) = self.peers.iter_mut().find(|p| p.fp == fp) {
            if p.addr != Some(addr) {
                p.addr = Some(addr);
                return self.save();
            }
        }
        Ok(())
    }

    pub fn remove(&mut self, fp: &str) -> Result<()> {
        self.peers.retain(|p| p.fp != fp);
        self.save()
    }

    pub fn clear(&mut self) -> Result<()> {
        self.peers.clear();
        self.save()
    }

    fn save(&self) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_atomic(&self.path, &serde_json::to_vec_pretty(&self.peers)?)
    }
}
