//! QuickSend core: identity, pinned-TLS QUIC transport, pairing and file transfer.
//!
//! Roles:
//! - The **phone** runs a [`receiver::ReceiverNode`]: a QUIC server that only accepts
//!   connections from paired PCs (mutual TLS, certificate fingerprints pinned).
//! - The **PC** runs a [`sender::Sender`]: a QUIC client that pushes files to the paired
//!   phone. The PC never listens on the network.
//!
//! Files travel both ways over that one connection. When the phone wants to send and no
//! connection is open, it "rings": it advertises [`RING_TYPE`] over mDNS for a moment, and the
//! PC, which is browsing for it, connects.

#[cfg(feature = "folder")]
pub mod folder;
pub mod identity;
pub mod inbox;
pub mod pairing;
pub mod peers;
pub mod proto;
pub mod receiver;
pub mod sender;
pub mod tls;
pub mod transport;

#[cfg(feature = "mdns")]
pub mod discovery;

pub use identity::Identity;
pub use quinn;
pub use peers::{Peer, PeerStore};

/// mDNS service type the phone advertises.
pub const SERVICE_TYPE: &str = "_quicksend._udp.local.";
/// mDNS service type a phone advertises briefly to ask its PC to connect.
pub const RING_TYPE: &str = "_quicksend-tx._udp.local.";
/// Default UDP port the phone listens on.
pub const DEFAULT_PORT: u16 = 47820;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Default per-user data directory on Windows: `%APPDATA%\QuickSend`
/// (overridable with `QUICKSEND_DATA_DIR`, used by tests).
#[cfg(windows)]
pub fn default_data_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("QUICKSEND_DATA_DIR") {
        return dir.into();
    }
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    base.join("QuickSend")
}

/// Default per-user data directory on Linux: `$XDG_DATA_HOME/quicksend`, normally
/// `~/.local/share/quicksend` (overridable with `QUICKSEND_DATA_DIR`, used by tests).
#[cfg(not(windows))]
pub fn default_data_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("QUICKSEND_DATA_DIR") {
        return dir.into();
    }
    xdg_dir("XDG_DATA_HOME", ".local/share").join("quicksend")
}

/// An XDG base directory: `$var` when it is an absolute path, else `$HOME/<fallback>`.
#[cfg(not(windows))]
pub fn xdg_dir(var: &str, fallback: &str) -> std::path::PathBuf {
    use std::path::PathBuf;
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into()).join(fallback))
}
