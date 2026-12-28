//! Sending files (both sides), and the PC side: one warm QUIC connection to the paired phone,
//! used to push files and to receive the ones the phone sends back.

use crate::identity::Identity;
use crate::peers::Peer;
use crate::proto::{read_msg, write_msg, FileHeader, Request, Response};
use crate::receiver::{receive_file, FileReceiver};
use crate::tls::ServerPin;
use crate::transport::{client_config, client_endpoint, SERVER_NAME};
use anyhow::{anyhow, bail, Context, Result};
use bytes::BytesMut;
use quinn::{Connection, Endpoint};
use std::io::Read;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::sync::{mpsc, Mutex};

/// Read size for files: large chunks keep syscalls and channel hops low.
const CHUNK: usize = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

pub struct Sender {
    endpoint: Endpoint,
    identity: Identity,
    conn: Mutex<Option<(String, Connection)>>,
    /// How received files are handled and the name we introduce ourselves with.
    incoming: Option<(FileReceiver, String)>,
}

impl Sender {
    /// Must be called inside a tokio runtime.
    pub fn new(identity: Identity) -> Result<Self> {
        Ok(Self { endpoint: client_endpoint()?, identity, conn: Mutex::new(None), incoming: None })
    }

    /// Also accepts files from the phone on the connections this sender opens.
    pub fn with_receiver(identity: Identity, name: String, files: FileReceiver) -> Result<Self> {
        Ok(Self { incoming: Some((files, name)), ..Self::new(identity)? })
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Returns a live connection to `phone`, reusing the warm one when possible.
    /// The returned address is where the phone was reached (persist it for next time).
    pub async fn connect(&self, phone: &Peer) -> Result<(Connection, SocketAddr)> {
        let mut guard = self.conn.lock().await;
        if let Some((fp, conn)) = guard.as_ref() {
            if *fp == phone.fp && conn.close_reason().is_none() {
                return Ok((conn.clone(), conn.remote_address()));
            }
        }
        let conn = self.establish(phone).await?;
        let addr = conn.remote_address();
        *guard = Some((phone.fp.clone(), conn.clone()));
        if let Some((files, name)) = &self.incoming {
            tokio::spawn(serve_phone(conn.clone(), phone.clone(), files.clone()));
            let (conn, name) = (conn.clone(), name.clone());
            tokio::spawn(async move {
                if let Err(e) = hello(&conn, &name).await {
                    log::debug!("hello failed: {e:#}");
                }
            });
        }
        Ok((conn, addr))
    }

    /// The phone asked us to connect, so it sees no usable connection: check the cached one
    /// (it may be a leftover from another network) and open a new one if needed.
    pub async fn reconnect(&self, phone: &Peer) -> Result<(Connection, SocketAddr)> {
        let cached = self.conn.lock().await.as_ref().map(|(_, conn)| conn.clone());
        if let (Some(conn), Some((_, name))) = (cached, &self.incoming) {
            if !matches!(tokio::time::timeout(CONNECT_TIMEOUT, hello(&conn, name)).await, Ok(Ok(()))) {
                conn.close(0u32.into(), b"stale");
            }
        }
        self.connect(phone).await
    }

    /// Drops the cached connection (e.g. after unpairing).
    pub async fn disconnect(&self) {
        if let Some((_, conn)) = self.conn.lock().await.take() {
            conn.close(0u32.into(), b"bye");
        }
    }

    async fn establish(&self, phone: &Peer) -> Result<Connection> {
        let config = client_config(&self.identity, ServerPin::Fingerprint(phone.fp.clone()))?;

        // Fast path: last known address.
        if let Some(addr) = phone.addr {
            match self.try_connect(&config, addr).await {
                Ok(conn) => return Ok(conn),
                Err(e) => log::debug!("cached address {addr} failed: {e:#}"),
            }
        }

        // Slow path: find the phone on the LAN by its fingerprint.
        #[cfg(feature = "mdns")]
        {
            let found = crate::discovery::browse(Some(&phone.fp), Duration::from_secs(4)).await?;
            for service in found {
                for addr in service.addrs {
                    match self.try_connect(&config, addr).await {
                        Ok(conn) => return Ok(conn),
                        Err(e) => log::debug!("discovered address {addr} failed: {e:#}"),
                    }
                }
            }
        }

        bail!("{} is not reachable on this network", phone.name)
    }

    async fn try_connect(&self, config: &quinn::ClientConfig, addr: SocketAddr) -> Result<Connection> {
        let connecting = self.endpoint.connect_with(config.clone(), addr, SERVER_NAME)?;
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, connecting)
            .await
            .map_err(|_| anyhow!("timed out"))??;
        Ok(conn)
    }
}

/// Introduces ourselves on a connection and waits for the answer.
pub(crate) async fn hello(conn: &Connection, name: &str) -> Result<()> {
    let (mut send, mut recv) = conn.open_bi().await?;
    write_msg(&mut send, &Request::Hello { name: name.to_string() }).await?;
    send.finish()?;
    match read_msg::<Response>(&mut recv).await? {
        Response::Done => Ok(()),
        other => bail!("unexpected response: {other:?}"),
    }
}

/// PC side: handles the streams the phone opens. The phone's certificate is already pinned.
async fn serve_phone(conn: Connection, phone: Peer, files: FileReceiver) {
    while let Ok((mut send, mut recv)) = conn.accept_bi().await {
        let (phone, files) = (phone.clone(), files.clone());
        tokio::spawn(async move {
            let result = async {
                match read_msg::<Request>(&mut recv).await? {
                    Request::File(header) => return receive_file(&files, phone, header, send, recv).await,
                    Request::Hello { .. } => write_msg(&mut send, &Response::Done).await?,
                    Request::Pair { .. } => {
                        write_msg(&mut send, &Response::Rejected { reason: "not supported".into() }).await?
                    }
                }
                send.finish()?;
                Ok::<_, anyhow::Error>(())
            }
            .await;
            if let Err(e) = result {
                log::debug!("stream from phone failed: {e:#}");
            }
        });
    }
}

/// Streams one file over its own QUIC stream. `progress` receives bytes sent so far.
pub async fn send_file(
    conn: &Connection,
    path: &Path,
    progress: impl FnMut(u64) + Send,
) -> Result<()> {
    let meta = tokio::fs::metadata(path)
        .await
        .with_context(|| format!("reading {}", path.display()))?;
    if !meta.is_file() {
        bail!("{} is not a file", path.display());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let header = FileHeader {
        name,
        size: meta.len(),
        mime: mime_guess::from_path(path).first().map(|m| m.essence_str().to_string()),
        modified_ms: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64),
    };

    let path = path.to_path_buf();
    let file = tokio::task::spawn_blocking(move || {
        std::fs::File::open(&path).with_context(|| format!("reading {}", path.display()))
    })
    .await??;
    send_open_file(conn, file, header, progress).await
}

/// Like [`send_file`] for an already open file, read from its current position.
pub async fn send_open_file(
    conn: &Connection,
    mut file: std::fs::File,
    header: FileHeader,
    mut progress: impl FnMut(u64) + Send,
) -> Result<()> {
    let size = header.size;
    let (mut send, mut recv) = conn.open_bi().await?;
    write_msg(&mut send, &Request::File(header)).await?;

    // Disk reads and hashing run on a blocking thread, overlapped with network sends.
    let (tx, mut rx) = mpsc::channel(8);
    let reader = tokio::task::spawn_blocking(move || -> Result<[u8; 32]> {
        let mut hasher = blake3::Hasher::new();
        let mut remaining = size;
        while remaining > 0 {
            let want = remaining.min(CHUNK as u64) as usize;
            let mut buf = BytesMut::zeroed(want);
            let mut filled = 0;
            while filled < want {
                let n = file.read(&mut buf[filled..])?;
                if n == 0 {
                    bail!("file shrank while sending");
                }
                filled += n;
            }
            hasher.update(&buf);
            remaining -= want as u64;
            if tx.blocking_send(buf.freeze()).is_err() {
                bail!("transfer cancelled");
            }
        }
        Ok(*hasher.finalize().as_bytes())
    });

    let mut sent = 0u64;
    let mut last = Instant::now();
    progress(0);
    while let Some(chunk) = rx.recv().await {
        sent += chunk.len() as u64;
        if let Err(e) = send.write_chunk(chunk).await {
            drop(rx);
            let _ = reader.await;
            return Err(e).context("the other device stopped the transfer");
        }
        if last.elapsed() >= PROGRESS_INTERVAL {
            progress(sent);
            last = Instant::now();
        }
    }
    let hash = reader.await.context("reader task")??;
    send.write_all(&hash).await?;
    send.finish()?;
    progress(sent);

    match read_msg::<Response>(&mut recv).await.context("waiting for confirmation")? {
        Response::Done => Ok(()),
        Response::Rejected { reason } => bail!("the other device rejected the file: {reason}"),
        other => bail!("unexpected response: {other:?}"),
    }
}
