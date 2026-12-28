//! Kotlin-facing API of the phone side: receiving files and sending them back to the PC. Generated bindings live in
//! `android/app/src/main/java/uniffi/quicksend_ffi/`.

use quicksend_core::identity::short_fingerprint;
use quicksend_core::pairing::PairingTicket;
use quicksend_core::proto::FileHeader;
use quicksend_core::receiver::{IncomingFile, ReceiveHandler, ReceiverNode};
use quicksend_core::Peer;
use std::sync::Arc;
use std::time::Duration;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum QsError {
    #[error("{msg}")]
    Failed { msg: String },
}

impl From<anyhow::Error> for QsError {
    fn from(e: anyhow::Error) -> Self {
        QsError::Failed { msg: format!("{e:#}") }
    }
}

#[derive(uniffi::Record)]
pub struct IncomingFileInfo {
    pub id: u64,
    pub from_name: String,
    pub name: String,
    pub size: u64,
    pub mime: Option<String>,
    pub modified_ms: Option<i64>,
}

#[derive(uniffi::Record)]
pub struct PeerInfo {
    pub fingerprint: String,
    pub code: String,
    pub name: String,
    pub paired_at_ms: i64,
}

#[derive(uniffi::Record)]
pub struct PairingCodeInfo {
    pub pc_name: String,
    pub code: String,
}

/// A file to send, opened by Kotlin.
#[derive(uniffi::Record)]
pub struct OutgoingFileInfo {
    /// Chosen by Kotlin; comes back in `on_send_progress`.
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub mime: Option<String>,
    pub modified_ms: Option<i64>,
}

fn peer_info(p: &Peer) -> PeerInfo {
    PeerInfo { fingerprint: p.fp.clone(), code: short_fingerprint(&p.fp), name: p.name.clone(), paired_at_ms: p.paired_at_ms }
}

/// Implemented in Kotlin.
#[uniffi::export(callback_interface)]
pub trait ReceiveListener: Send + Sync {
    /// Create the destination (e.g. a pending MediaStore entry) and return a writable file
    /// descriptor detached from its ParcelFileDescriptor. Rust takes ownership. -1 rejects.
    fn open_file(&self, file: IncomingFileInfo) -> i32;
    fn on_progress(&self, id: u64, received: u64, total: u64);
    /// Publish the file on success, delete the partial entry on failure.
    fn on_finished(&self, id: u64, success: bool, error: Option<String>);
    fn on_paired(&self, pc: PeerInfo);
    fn on_send_progress(&self, id: u64, sent: u64);
    /// A PC able to receive files connected or went away.
    fn on_connection_changed(&self, fingerprint: String, connected: bool);
}

/// SAFETY: `fd` must be a detached descriptor that nothing else will close.
#[cfg(unix)]
unsafe fn file_from_fd(fd: i32) -> anyhow::Result<std::fs::File> {
    use std::os::fd::FromRawFd;
    anyhow::ensure!(fd >= 0, "the file could not be opened");
    Ok(std::fs::File::from_raw_fd(fd))
}

#[cfg(not(unix))]
unsafe fn file_from_fd(_fd: i32) -> anyhow::Result<std::fs::File> {
    anyhow::bail!("file descriptors are only supported on Android")
}

struct Bridge(Arc<dyn ReceiveListener>);

impl ReceiveHandler for Bridge {
    fn open(&self, f: &IncomingFile) -> anyhow::Result<std::fs::File> {
        let fd = self.0.open_file(IncomingFileInfo {
            id: f.id,
            from_name: f.from_name.clone(),
            name: f.name.clone(),
            size: f.size,
            mime: f.mime.clone(),
            modified_ms: f.modified_ms,
        });
        if fd < 0 {
            anyhow::bail!("the phone could not create the file");
        }
        // SAFETY: Kotlin hands over a detached fd that nothing else will close.
        unsafe { file_from_fd(fd) }
    }

    fn progress(&self, f: &IncomingFile, received: u64) {
        self.0.on_progress(f.id, received, f.size);
    }

    fn finished(&self, f: &IncomingFile, result: Result<(), String>) {
        let (ok, err) = match result {
            Ok(()) => (true, None),
            Err(e) => (false, Some(e)),
        };
        self.0.on_finished(f.id, ok, err);
    }

    fn paired(&self, pc: &Peer) {
        self.0.on_paired(peer_info(pc));
    }

    fn connection_changed(&self, fp: &str, connected: bool) {
        self.0.on_connection_changed(fp.to_string(), connected);
    }
}

#[derive(uniffi::Object)]
pub struct QuickSendNode {
    rt: tokio::runtime::Runtime,
    node: ReceiverNode,
    listener: Arc<dyn ReceiveListener>,
}

#[uniffi::export]
impl QuickSendNode {
    #[uniffi::constructor]
    pub fn new(data_dir: String, device_name: String, listener: Box<dyn ReceiveListener>) -> Result<Arc<Self>, QsError> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .thread_name("quicksend")
            .enable_all()
            .build()
            .map_err(anyhow::Error::from)?;
        let listener: Arc<dyn ReceiveListener> = Arc::from(listener);
        let node = ReceiverNode::new(std::path::Path::new(&data_dir), device_name, Arc::new(Bridge(listener.clone())))?;
        Ok(Arc::new(Self { rt, node, listener }))
    }

    /// Starts listening (falls back to a free port if `port` is taken). Returns the port.
    pub fn start(&self, port: u16) -> Result<u16, QsError> {
        let _guard = self.rt.enter();
        Ok(self.node.start(port)?)
    }

    pub fn stop(&self) {
        self.node.stop();
    }

    pub fn fingerprint(&self) -> String {
        self.node.identity().fingerprint().to_string()
    }

    pub fn code(&self) -> String {
        short_fingerprint(self.node.identity().fingerprint())
    }

    pub fn set_device_name(&self, name: String) {
        self.node.set_device_name(name);
    }

    pub fn paired_pcs(&self) -> Vec<PeerInfo> {
        self.node.peers().iter().map(peer_info).collect()
    }

    pub fn unpair(&self, fingerprint: String) -> Result<(), QsError> {
        Ok(self.node.unpair(&fingerprint)?)
    }

    /// Blocks until the PC from the scanned QR connects (call off the main thread).
    pub fn pair(&self, qr: String, timeout_secs: u32) -> Result<PeerInfo, QsError> {
        let peer = self.rt.block_on(self.node.pair(&qr, Duration::from_secs(timeout_secs as u64)))?;
        Ok(peer_info(&peer))
    }

    /// Whether the PC is connected and answering. Blocks for up to 2 s.
    pub fn ping(&self, fingerprint: String) -> bool {
        self.rt.block_on(self.node.ping(&fingerprint))
    }

    /// Blocks until the PC connects (after ringing it over mDNS) or the timeout passes.
    pub fn wait_connected(&self, fingerprint: String, timeout_ms: u32) -> bool {
        self.rt.block_on(self.node.wait_connected(&fingerprint, Duration::from_millis(timeout_ms as u64)))
    }

    /// Sends one file to a connected PC and blocks until it is saved there. Takes ownership of
    /// `fd`, which must be detached from its ParcelFileDescriptor.
    pub fn send_file(&self, fingerprint: String, file: OutgoingFileInfo, fd: i32) -> Result<(), QsError> {
        // SAFETY: Kotlin hands over a detached fd that nothing else will close.
        let source = unsafe { file_from_fd(fd) }?;
        let OutgoingFileInfo { id, name, size, mime, modified_ms } = file;
        let header = FileHeader { name, size, mime, modified_ms };
        let progress = |sent| self.listener.on_send_progress(id, sent);
        Ok(self.rt.block_on(self.node.send_file(&fingerprint, source, header, progress))?)
    }
}

/// Reads a scanned QR without pairing, so the UI can show who it belongs to.
#[uniffi::export]
pub fn parse_pairing_code(qr: String) -> Result<PairingCodeInfo, QsError> {
    let t = PairingTicket::parse(&qr)?;
    Ok(PairingCodeInfo { code: short_fingerprint(&t.pc_fp), pc_name: t.pc_name })
}
