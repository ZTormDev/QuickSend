//! App state: identity, paired phone, warm connection and transfer history.

use crate::incoming::PcReceiver;
use anyhow::{anyhow, Result};
use quicksend_core::identity::short_fingerprint;
use quicksend_core::pairing::{complete_on_pc, PairingTicket};
use quicksend_core::receiver::FileReceiver;
use quicksend_core::sender::{send_file, Sender};
use quicksend_core::{now_ms, Identity, Peer, PeerStore};
use serde::Serialize;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Semaphore;

/// Launched by the context menu; lives next to this executable.
const HELPER: &str = if cfg!(windows) { "quicksend-shell.exe" } else { "quicksend-shell" };
const MAX_HISTORY: usize = 50;
/// Files sent at the same time (each on its own QUIC stream).
const PARALLEL_FILES: usize = 4;
const PAIRING_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TransferStatus {
    Queued,
    /// Zipping a folder before sending it.
    Preparing,
    Sending,
    Receiving,
    Done,
    Failed,
}

impl TransferStatus {
    fn finished(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: u64,
    /// Sent by the phone (as opposed to sent to it).
    pub incoming: bool,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub sent: u64,
    pub status: TransferStatus,
    pub error: Option<String>,
    pub started_ms: i64,
    pub finished_ms: Option<i64>,
    /// Bytes per second.
    pub speed: f64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PhoneStatus {
    Unknown,
    Checking,
    Online,
    Offline,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneView {
    pub name: String,
    pub code: String,
    pub addr: Option<String>,
    pub paired_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub device_name: String,
    pub code: String,
    pub phone: Option<PhoneView>,
    pub phone_status: PhoneStatus,
    pub transfers: Vec<Transfer>,
    pub context_menu: bool,
    pub helper_found: bool,
    pub inbox_dir: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingView {
    pub qr_svg: String,
    pub uri: String,
    pub code: String,
}

pub struct AppState {
    app: AppHandle,
    pub device_name: String,
    identity: Identity,
    peers: Mutex<PeerStore>,
    sender: Arc<Sender>,
    transfers: Mutex<VecDeque<Transfer>>,
    next_id: AtomicU64,
    pairing: Mutex<Option<JoinHandle<()>>>,
    phone_status: Mutex<PhoneStatus>,
    limiter: Arc<Semaphore>,
    /// Where files from the phone are saved: `Documents/QuickSend`.
    pub inbox_dir: PathBuf,
    /// `stable_id` of the connection behind the "online" status.
    current_conn: AtomicUsize,
    /// Received files not announced yet; a batch gets a single notification.
    unannounced: Mutex<Vec<String>>,
}

#[cfg(windows)]
fn device_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into())
}

#[cfg(not(windows))]
fn device_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Linux PC".into())
}

impl AppState {
    pub fn init(app: AppHandle) -> Result<Arc<Self>> {
        let dir = quicksend_core::default_data_dir();
        let identity = Identity::load_or_create(&dir)?;
        let peers = PeerStore::load(&dir)?;
        let device_name = device_name();
        let documents = app.path().document_dir().or_else(|_| app.path().home_dir())?;
        let inbox_dir = documents.join("QuickSend");
        let files = FileReceiver::new(Arc::new(PcReceiver::new(app.clone(), inbox_dir.clone())));
        let sender = tauri::async_runtime::block_on(async {
            Sender::with_receiver(identity.clone(), device_name.clone(), files)
        })?;
        Ok(Arc::new(Self {
            app,
            device_name,
            identity,
            peers: Mutex::new(peers),
            sender: Arc::new(sender),
            transfers: Mutex::new(VecDeque::new()),
            next_id: AtomicU64::new(1),
            pairing: Mutex::new(None),
            phone_status: Mutex::new(PhoneStatus::Unknown),
            limiter: Arc::new(Semaphore::new(PARALLEL_FILES)),
            inbox_dir,
            current_conn: AtomicUsize::new(0),
            unannounced: Mutex::new(Vec::new()),
        }))
    }

    pub fn phone(&self) -> Option<Peer> {
        self.peers.lock().unwrap().first().cloned()
    }

    pub fn helper_exe() -> PathBuf {
        let exe = std::env::current_exe().unwrap_or_default();
        exe.parent().map(|d| d.join(HELPER)).unwrap_or_default()
    }

    pub fn ui_state(&self) -> UiState {
        let helper = Self::helper_exe();
        UiState {
            device_name: self.device_name.clone(),
            code: short_fingerprint(self.identity.fingerprint()),
            phone: self.phone().map(|p| PhoneView {
                code: short_fingerprint(&p.fp),
                name: p.name,
                addr: p.addr.map(|a| a.to_string()),
                paired_at_ms: p.paired_at_ms,
            }),
            phone_status: *self.phone_status.lock().unwrap(),
            transfers: self.transfers.lock().unwrap().iter().cloned().collect(),
            context_menu: quicksend_shell::context_menu::is_installed_for(&helper),
            helper_found: helper.exists(),
            inbox_dir: self.inbox_dir.display().to_string(),
        }
    }

    fn emit_state(&self) {
        let _ = self.app.emit("state", self.ui_state());
    }

    fn set_phone_status(&self, status: PhoneStatus) {
        let changed = {
            let mut current = self.phone_status.lock().unwrap();
            let changed = *current != status;
            *current = status;
            changed
        };
        if changed {
            self.emit_state();
        }
    }

    /// Opens (or reuses) the connection to the phone, recording where it was found.
    async fn connect(self: &Arc<Self>) -> Result<quicksend_core::quinn::Connection> {
        let phone = self.phone().ok_or_else(|| anyhow!("No phone is paired"))?;
        let result = self.sender.connect(&phone).await;
        self.connected(&phone, result)
    }

    fn connected(
        self: &Arc<Self>,
        phone: &Peer,
        result: Result<(quicksend_core::quinn::Connection, SocketAddr)>,
    ) -> Result<quicksend_core::quinn::Connection> {
        match result {
            Ok((conn, addr)) => {
                let _ = self.peers.lock().unwrap().set_addr(&phone.fp, addr);
                let id = conn.stable_id();
                if self.current_conn.swap(id, Ordering::SeqCst) != id {
                    let (state, conn) = (self.clone(), conn.clone());
                    tauri::async_runtime::spawn(async move {
                        // Idle connections close by themselves; that does not mean "offline".
                        conn.closed().await;
                        if state.current_conn.compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                            state.set_phone_status(PhoneStatus::Unknown);
                        }
                    });
                }
                self.set_phone_status(PhoneStatus::Online);
                Ok(conn)
            }
            Err(e) => {
                self.set_phone_status(PhoneStatus::Offline);
                Err(e)
            }
        }
    }

    pub async fn check_phone(self: &Arc<Self>) {
        let Some(phone) = self.phone() else { return };
        if *self.phone_status.lock().unwrap() != PhoneStatus::Online {
            self.set_phone_status(PhoneStatus::Checking);
        }
        let result = self.sender.reconnect(&phone).await;
        let _ = self.connected(&phone, result);
    }

    /// Connects whenever the paired phone asks for it, which is how it can send us files
    /// without this computer listening on the network.
    pub fn watch_rings(self: Arc<Self>) {
        tauri::async_runtime::spawn(async move {
            loop {
                let state = self.clone();
                let watching = quicksend_core::discovery::watch_rings(move |ring| {
                    let Some(mut phone) = state.phone().filter(|p| ring.fp.as_ref() == Some(&p.fp)) else { return };
                    if let Some(addr) = ring.addrs.first() {
                        phone.addr = Some(*addr);
                    }
                    let state = state.clone();
                    tauri::async_runtime::spawn(async move {
                        let result = state.sender.reconnect(&phone).await;
                        let _ = state.connected(&phone, result);
                    });
                });
                if let Err(e) = watching.await {
                    log::warn!("listening for the phone failed: {e:#}");
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
    }

    // ---------------------------------------------------------------- receiving

    /// Adds a file the phone started sending and returns its transfer id.
    pub fn incoming_started(&self, name: &str, size: u64) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.push_transfer(Transfer {
            id,
            incoming: true,
            name: name.to_string(),
            path: String::new(),
            size,
            sent: 0,
            status: TransferStatus::Receiving,
            error: None,
            started_ms: now_ms(),
            finished_ms: None,
            speed: 0.0,
        });
        id
    }

    pub fn incoming_progress(&self, id: u64, received: u64) {
        self.update(id, |t| {
            t.sent = received;
            let ms = now_ms() - t.started_ms;
            if ms > 50 {
                t.speed = received as f64 * 1000.0 / ms as f64;
            }
        });
    }

    pub fn incoming_finished(self: &Arc<Self>, id: u64, result: Result<PathBuf, String>) {
        let mut name = None;
        self.update(id, |t| {
            t.finished_ms = Some(now_ms());
            match result {
                Ok(path) => {
                    t.name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    t.path = path.display().to_string();
                    t.sent = t.size;
                    t.status = TransferStatus::Done;
                    name = Some(t.name.clone());
                }
                Err(e) => {
                    t.status = TransferStatus::Failed;
                    t.error = Some(e);
                }
            }
        });
        let Some(name) = name else { return };
        self.unannounced.lock().unwrap().push(name);
        let state = self.clone();
        tauri::async_runtime::spawn(async move {
            // Wait for the rest of the batch; the last file announces them all.
            tokio::time::sleep(Duration::from_millis(900)).await;
            if state.transfers.lock().unwrap().iter().any(|t| t.incoming && !t.status.finished()) {
                return;
            }
            let names = std::mem::take(&mut *state.unannounced.lock().unwrap());
            match names.as_slice() {
                [] => {}
                [name] => state.notify(name, "Saved in Documents/QuickSend"),
                many => state.notify(&format!("{} files received", many.len()), "Saved in Documents/QuickSend"),
            }
        });
    }

    /// Desktop notification, unless the user is already looking at the window.
    fn notify(&self, title: &str, body: &str) {
        let focused = self.app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
        if !focused {
            let _ = self.app.notification().builder().title(title).body(body).icon("quicksend").show();
        }
    }

    /// Where the file of a transfer is on this computer.
    pub fn transfer_path(&self, id: u64) -> Option<PathBuf> {
        let list = self.transfers.lock().unwrap();
        list.iter().find(|t| t.id == id && !t.path.is_empty()).map(|t| PathBuf::from(&t.path))
    }

    // ---------------------------------------------------------------- sending

    pub fn send_files(self: &Arc<Self>, paths: Vec<String>) {
        for path in paths {
            let path = PathBuf::from(path);
            let is_dir = path.is_dir();
            let size = if is_dir { 0 } else { std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) };
            let name = if is_dir {
                quicksend_core::folder::zip_name(&path)
            } else {
                path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            };
            let transfer = Transfer {
                id: self.next_id.fetch_add(1, Ordering::Relaxed),
                incoming: false,
                name,
                path: path.display().to_string(),
                size,
                sent: 0,
                status: TransferStatus::Queued,
                error: None,
                started_ms: now_ms(),
                finished_ms: None,
                speed: 0.0,
            };
            self.push_transfer(transfer.clone());
            let state = self.clone();
            tauri::async_runtime::spawn(async move { state.run_transfer(transfer.id, path).await });
        }
    }

    async fn run_transfer(self: Arc<Self>, id: u64, path: PathBuf) {
        let _permit = self.limiter.clone().acquire_owned().await;
        let result = async {
            // Folders go as "<name> (folder).zip"; the temp zip is deleted when `_zip` drops.
            let (path, _zip) = if path.is_dir() { self.zip_folder(id, path).await? } else { (path, None) };
            let conn = self.connect().await?;
            self.update(id, |t| {
                t.status = TransferStatus::Sending;
                t.started_ms = now_ms();
            });
            let started = Instant::now();
            let state = self.clone();
            send_file(&conn, &path, move |sent| {
                let secs = started.elapsed().as_secs_f64();
                state.update(id, |t| {
                    t.sent = sent;
                    if secs > 0.05 {
                        t.speed = sent as f64 / secs;
                    }
                });
            })
            .await
        }
        .await;

        if let Err(e) = &result {
            // Files sent from the file manager have no window that would show the error.
            self.notify("Could not send to your phone", &format!("{e:#}"));
        }
        self.update(id, |t| {
            t.finished_ms = Some(now_ms());
            match &result {
                Ok(()) => {
                    t.status = TransferStatus::Done;
                    t.sent = t.size;
                }
                Err(e) => {
                    t.status = TransferStatus::Failed;
                    t.error = Some(format!("{e:#}"));
                }
            }
        });
    }

    async fn zip_folder(
        self: &Arc<Self>,
        id: u64,
        dir: PathBuf,
    ) -> Result<(PathBuf, Option<quicksend_core::folder::FolderZip>)> {
        use quicksend_core::folder;
        self.update(id, |t| t.status = TransferStatus::Preparing);
        let state = self.clone();
        let zip = tokio::task::spawn_blocking(move || {
            let total = folder::folder_size(&dir);
            state.update(id, |t| t.size = total);
            let mut last = 0u64;
            folder::zip_folder(&dir, |done| {
                // Throttle UI events to every ~8 MB.
                if done - last >= 8 << 20 || done == total {
                    last = done;
                    state.update(id, |t| t.sent = done);
                }
            })
        })
        .await??;
        let size = std::fs::metadata(&zip.path)?.len();
        self.update(id, |t| {
            t.size = size;
            t.sent = 0;
        });
        Ok((zip.path.clone(), Some(zip)))
    }

    fn push_transfer(&self, transfer: Transfer) {
        {
            let mut list = self.transfers.lock().unwrap();
            list.push_front(transfer.clone());
            while list.len() > MAX_HISTORY {
                list.pop_back();
            }
        }
        let _ = self.app.emit("transfer", transfer);
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Transfer)) {
        let updated = {
            let mut list = self.transfers.lock().unwrap();
            list.iter_mut().find(|t| t.id == id).map(|t| {
                f(t);
                t.clone()
            })
        };
        if let Some(t) = updated {
            let _ = self.app.emit("transfer", t);
        }
    }

    pub fn clear_finished(&self) {
        self.transfers
            .lock()
            .unwrap()
            .retain(|t| !t.status.finished());
        self.emit_state();
    }

    // ---------------------------------------------------------------- pairing

    pub fn start_pairing(self: &Arc<Self>) -> Result<PairingView> {
        self.cancel_pairing();
        let ticket = PairingTicket::new(&self.identity, &self.device_name)?;
        let uri = ticket.to_uri();
        let qr = qrcode::QrCode::with_error_correction_level(uri.as_bytes(), qrcode::EcLevel::M)
            .map_err(|e| anyhow!("QR code: {e:?}"))?;
        let qr_svg = qr
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(260, 260)
            .dark_color(qrcode::render::svg::Color("#0b0b12"))
            .light_color(qrcode::render::svg::Color("#ffffff"))
            .quiet_zone(true)
            .build();

        let state = self.clone();
        let handle = tauri::async_runtime::spawn(async move {
            let result =
                complete_on_pc(state.sender.endpoint(), &state.identity, &ticket, PAIRING_TIMEOUT).await;
            match result {
                Ok(phone) => {
                    let stored = {
                        let mut peers = state.peers.lock().unwrap();
                        // One phone at a time for now: pairing replaces the previous one.
                        peers.clear().and_then(|_| peers.upsert(phone.clone()))
                    };
                    state.sender.disconnect().await;
                    match stored {
                        Ok(()) => {
                            let _ = state.app.emit("paired", phone.name.clone());
                            state.emit_state();
                            // Connect right away so the phone can send too.
                            let state = state.clone();
                            tauri::async_runtime::spawn(async move { state.check_phone().await });
                        }
                        Err(e) => {
                            let _ = state.app.emit("pairing-failed", format!("{e:#}"));
                        }
                    }
                }
                Err(e) => {
                    let _ = state.app.emit("pairing-failed", format!("{e:#}"));
                }
            }
            *state.pairing.lock().unwrap() = None;
        });
        *self.pairing.lock().unwrap() = Some(handle);

        Ok(PairingView { qr_svg, uri, code: short_fingerprint(self.identity.fingerprint()) })
    }

    pub fn cancel_pairing(&self) {
        if let Some(handle) = self.pairing.lock().unwrap().take() {
            handle.abort();
        }
    }

    pub async fn unpair(&self) -> Result<()> {
        self.peers.lock().unwrap().clear()?;
        self.sender.disconnect().await;
        *self.phone_status.lock().unwrap() = PhoneStatus::Unknown;
        self.emit_state();
        Ok(())
    }

    // ---------------------------------------------------------------- shell

    pub fn set_context_menu(&self, enabled: bool) -> Result<()> {
        let helper = Self::helper_exe();
        if enabled {
            if !helper.exists() {
                return Err(anyhow!("{HELPER} was not found next to QuickSend"));
            }
            let icon = std::env::current_exe()?;
            quicksend_shell::context_menu::install(&helper, &icon)?;
        } else {
            quicksend_shell::context_menu::uninstall()?;
        }
        self.emit_state();
        Ok(())
    }
}
