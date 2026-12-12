//! Phone side: a QUIC server that accepts files only from paired PCs.

use crate::identity::Identity;
use crate::pairing::PairingTicket;
use crate::peers::{Peer, PeerStore};
use crate::proto::{
    pair_mac, read_msg, sanitize_file_name, write_msg, FileHeader, Request, Response, ERR_REJECTED,
};
use crate::tls::{peer_fingerprint, Allowed};
use crate::transport::server_endpoint;
use anyhow::{anyhow, bail, Context, Result};
use bytes::{Bytes, BytesMut};
use quinn::{Endpoint, RecvStream, SendStream};
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const WRITE_BUFFER: usize = 1024 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone)]
pub struct IncomingFile {
    pub id: u64,
    pub from_fp: String,
    pub from_name: String,
    pub name: String,
    pub size: u64,
    pub mime: Option<String>,
    pub modified_ms: Option<i64>,
}

/// Platform glue: where received files are written and how the user is told.
pub trait ReceiveHandler: Send + Sync + 'static {
    /// Opens the destination for a new file. Returning an error rejects it.
    fn open(&self, file: &IncomingFile) -> Result<std::fs::File>;
    fn progress(&self, _file: &IncomingFile, _received: u64) {}
    /// Called once per file. On error the handler should delete the partial output.
    fn finished(&self, file: &IncomingFile, result: Result<(), String>);
    fn paired(&self, _pc: &Peer) {}
}

struct Pending {
    pc_fp: String,
    pc_name: String,
    token: String,
    done: Option<oneshot::Sender<Peer>>,
}

struct Inner {
    identity: Identity,
    device_name: RwLock<String>,
    peers: Mutex<PeerStore>,
    allowed: Allowed,
    pending: Mutex<Option<Pending>>,
    handler: Arc<dyn ReceiveHandler>,
    next_id: AtomicU64,
    endpoint: Mutex<Option<Endpoint>>,
}

#[derive(Clone)]
pub struct ReceiverNode {
    inner: Arc<Inner>,
}

impl ReceiverNode {
    pub fn new(data_dir: &Path, device_name: String, handler: Arc<dyn ReceiveHandler>) -> Result<Self> {
        let identity = Identity::load_or_create(data_dir)?;
        let peers = PeerStore::load(data_dir)?;
        let allowed: HashSet<String> = peers.list().iter().map(|p| p.fp.clone()).collect();
        Ok(Self {
            inner: Arc::new(Inner {
                identity,
                device_name: RwLock::new(device_name),
                peers: Mutex::new(peers),
                allowed: Arc::new(RwLock::new(allowed)),
                pending: Mutex::new(None),
                handler,
                next_id: AtomicU64::new(1),
                endpoint: Mutex::new(None),
            }),
        })
    }

    pub fn identity(&self) -> &Identity {
        &self.inner.identity
    }

    pub fn set_device_name(&self, name: String) {
        *self.inner.device_name.write().unwrap() = name;
    }

    pub fn peers(&self) -> Vec<Peer> {
        self.inner.peers.lock().unwrap().list().to_vec()
    }

    pub fn unpair(&self, fp: &str) -> Result<()> {
        self.inner.peers.lock().unwrap().remove(fp)?;
        self.inner.allowed.write().unwrap().remove(fp);
        Ok(())
    }

    /// Starts listening. Must be called inside a tokio runtime. If `port` is taken,
    /// a free one is used. Returns the bound port.
    pub fn start(&self, port: u16) -> Result<u16> {
        self.stop();
        let inner = &self.inner;
        let endpoint = server_endpoint(&inner.identity, inner.allowed.clone(), port)
            .or_else(|_| server_endpoint(&inner.identity, inner.allowed.clone(), 0))?;
        let bound = endpoint.local_addr()?.port();
        *inner.endpoint.lock().unwrap() = Some(endpoint.clone());
        tokio::spawn(accept_loop(inner.clone(), endpoint));
        Ok(bound)
    }

    pub fn stop(&self) {
        if let Some(endpoint) = self.inner.endpoint.lock().unwrap().take() {
            endpoint.close(0u32.into(), b"stopped");
        }
    }

    /// Accepts pairing from the PC whose QR code was scanned. Resolves when the PC
    /// connects and receives our proof, or fails after `timeout`.
    pub async fn pair(&self, qr: &str, timeout: Duration) -> Result<Peer> {
        let ticket = PairingTicket::parse(qr)?;
        let (tx, rx) = oneshot::channel();
        {
            *self.inner.pending.lock().unwrap() = Some(Pending {
                pc_fp: ticket.pc_fp.clone(),
                pc_name: ticket.pc_name.clone(),
                token: ticket.token.clone(),
                done: Some(tx),
            });
            self.inner.allowed.write().unwrap().insert(ticket.pc_fp.clone());
        }
        let result = tokio::time::timeout(timeout, rx).await;
        *self.inner.pending.lock().unwrap() = None;
        match result {
            Ok(Ok(peer)) => Ok(peer),
            _ => {
                let still_paired = self.inner.peers.lock().unwrap().get(&ticket.pc_fp).is_some();
                if !still_paired {
                    self.inner.allowed.write().unwrap().remove(&ticket.pc_fp);
                }
                bail!("the PC did not connect in time; make sure both devices are on the same network")
            }
        }
    }
}

async fn accept_loop(inner: Arc<Inner>, endpoint: Endpoint) {
    while let Some(incoming) = endpoint.accept().await {
        let inner = inner.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_connection(inner, incoming).await {
                log::debug!("connection ended: {e:#}");
            }
        });
    }
}

async fn handle_connection(inner: Arc<Inner>, incoming: quinn::Incoming) -> Result<()> {
    let conn = incoming.await?;
    let fp = peer_fingerprint(&conn).ok_or_else(|| anyhow!("client sent no certificate"))?;
    loop {
        let (send, recv) = match conn.accept_bi().await {
            Ok(streams) => streams,
            Err(quinn::ConnectionError::ApplicationClosed(_))
            | Err(quinn::ConnectionError::LocallyClosed)
            | Err(quinn::ConnectionError::TimedOut) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let inner = inner.clone();
        let fp = fp.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_stream(inner, fp, send, recv).await {
                log::debug!("stream failed: {e:#}");
            }
        });
    }
}

async fn handle_stream(inner: Arc<Inner>, fp: String, mut send: SendStream, mut recv: RecvStream) -> Result<()> {
    match read_msg::<Request>(&mut recv).await? {
        Request::Pair { name } => handle_pair(&inner, fp, name, send).await,
        Request::File(header) => {
            let from = inner.peers.lock().unwrap().get(&fp).cloned();
            let Some(from) = from else {
                let _ = recv.stop(ERR_REJECTED.into());
                write_msg(&mut send, &Response::Rejected { reason: "not paired".into() }).await?;
                send.finish()?;
                return Ok(());
            };
            receive_file(&inner, from, header, send, recv).await
        }
    }
}

async fn handle_pair(inner: &Arc<Inner>, fp: String, pc_name: String, mut send: SendStream) -> Result<()> {
    let outcome = {
        let mut pending = inner.pending.lock().unwrap();
        match pending.as_mut() {
            Some(p) if p.pc_fp == fp => {
                let mac = pair_mac(&p.token, &p.pc_fp, inner.identity.fingerprint());
                let name = if pc_name.trim().is_empty() { p.pc_name.clone() } else { pc_name };
                let peer = Peer { fp: fp.clone(), name, addr: None, paired_at_ms: crate::now_ms() };
                Some((mac, peer, p.done.take()))
            }
            _ => None,
        }
    };
    let Some((mac, peer, done)) = outcome else {
        write_msg(&mut send, &Response::Rejected { reason: "not in pairing mode".into() }).await?;
        send.finish()?;
        return Ok(());
    };

    inner.peers.lock().unwrap().upsert(peer.clone())?;
    let device_name = inner.device_name.read().unwrap().clone();
    write_msg(&mut send, &Response::PairProof { name: device_name, mac }).await?;
    send.finish()?;
    inner.handler.paired(&peer);
    if let Some(done) = done {
        let _ = done.send(peer);
    }
    Ok(())
}

async fn receive_file(
    inner: &Arc<Inner>,
    from: Peer,
    header: FileHeader,
    mut send: SendStream,
    mut recv: RecvStream,
) -> Result<()> {
    let name = sanitize_file_name(&header.name);
    let file = IncomingFile {
        id: inner.next_id.fetch_add(1, Ordering::Relaxed),
        from_fp: from.fp,
        from_name: from.name,
        mime: header
            .mime
            .or_else(|| mime_guess::from_path(&name).first().map(|m| m.essence_str().to_string())),
        name,
        size: header.size,
        modified_ms: header.modified_ms,
    };

    let out = match inner.handler.open(&file) {
        Ok(out) => out,
        Err(e) => {
            let _ = recv.stop(ERR_REJECTED.into());
            let reason = format!("{e:#}");
            write_msg(&mut send, &Response::Rejected { reason: reason.clone() }).await?;
            send.finish()?;
            inner.handler.finished(&file, Err(reason));
            return Ok(());
        }
    };

    let result = stream_to_file(inner, &file, &mut recv, out).await;
    let response = match &result {
        Ok(()) => Response::Done,
        Err(e) => Response::Rejected { reason: format!("{e:#}") },
    };
    inner.handler.finished(&file, result.map_err(|e| format!("{e:#}")));
    let _ = write_msg(&mut send, &response).await;
    let _ = send.finish();
    Ok(())
}

/// Network reads stay on the async side; disk writes and hashing run on a blocking thread.
async fn stream_to_file(
    inner: &Arc<Inner>,
    file: &IncomingFile,
    recv: &mut RecvStream,
    out: std::fs::File,
) -> Result<()> {
    let (tx, mut rx) = mpsc::channel::<Bytes>(8);
    let writer = tokio::task::spawn_blocking(move || -> std::io::Result<[u8; 32]> {
        let mut out = out;
        let mut hasher = blake3::Hasher::new();
        while let Some(chunk) = rx.blocking_recv() {
            hasher.update(&chunk);
            out.write_all(&chunk)?;
        }
        out.flush()?;
        Ok(*hasher.finalize().as_bytes())
    });

    let read_result: Result<()> = async {
        let mut remaining = file.size;
        let mut received = 0u64;
        let mut buf = BytesMut::with_capacity(WRITE_BUFFER);
        let mut last = Instant::now();
        while remaining > 0 {
            let max = remaining.min(WRITE_BUFFER as u64) as usize;
            let chunk = recv
                .read_chunk(max, true)
                .await?
                .ok_or_else(|| anyhow!("sender closed the stream early"))?;
            let n = chunk.bytes.len() as u64;
            remaining -= n;
            received += n;
            buf.extend_from_slice(&chunk.bytes);
            if buf.len() >= WRITE_BUFFER {
                tx.send(buf.split().freeze()).await.map_err(|_| anyhow!("disk writer stopped"))?;
                buf.reserve(WRITE_BUFFER);
            }
            if last.elapsed() >= PROGRESS_INTERVAL {
                inner.handler.progress(file, received);
                last = Instant::now();
            }
        }
        if !buf.is_empty() {
            tx.send(buf.freeze()).await.map_err(|_| anyhow!("disk writer stopped"))?;
        }
        inner.handler.progress(file, received);
        Ok(())
    }
    .await;
    drop(tx);

    let written = writer.await.context("disk writer task")?;
    read_result?;
    let local_hash = written.context("writing file")?;

    let mut remote_hash = [0u8; 32];
    recv.read_exact(&mut remote_hash).await.context("reading checksum")?;
    if local_hash != remote_hash {
        bail!("checksum mismatch");
    }
    Ok(())
}
