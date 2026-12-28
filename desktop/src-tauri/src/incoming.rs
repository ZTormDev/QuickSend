//! Files sent by the phone: saved in the inbox folder and listed with the other transfers.

use crate::state::AppState;
use anyhow::{Context, Result};
use quicksend_core::inbox::Inbox;
use quicksend_core::receiver::{IncomingFile, ReceiveHandler};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

struct Active {
    transfer: u64,
    saved: Option<PathBuf>,
}

pub struct PcReceiver {
    app: AppHandle,
    inbox: Inbox,
    active: Mutex<HashMap<u64, Active>>,
}

impl PcReceiver {
    pub fn new(app: AppHandle, dir: PathBuf) -> Self {
        Self { app, inbox: Inbox::new(dir), active: Mutex::new(HashMap::new()) }
    }

    fn state(&self) -> Option<Arc<AppState>> {
        self.app.try_state::<Arc<AppState>>().map(|s| s.inner().clone())
    }
}

impl ReceiveHandler for PcReceiver {
    fn open(&self, file: &IncomingFile) -> Result<File> {
        let state = self.state().context("QuickSend is still starting")?;
        let transfer = state.incoming_started(&file.name, file.size);
        self.active.lock().unwrap().insert(file.id, Active { transfer, saved: None });
        self.inbox.open(file)
    }

    fn progress(&self, file: &IncomingFile, received: u64) {
        let transfer = self.active.lock().unwrap().get(&file.id).map(|a| a.transfer);
        if let (Some(id), Some(state)) = (transfer, self.state()) {
            state.incoming_progress(id, received);
        }
    }

    fn publish(&self, file: &IncomingFile) -> Result<()> {
        let path = self.inbox.publish(file)?;
        if let Some(a) = self.active.lock().unwrap().get_mut(&file.id) {
            a.saved = Some(path);
        }
        Ok(())
    }

    fn finished(&self, file: &IncomingFile, result: Result<(), String>) {
        self.inbox.discard(file.id); // no-op once published
        let active = self.active.lock().unwrap().remove(&file.id);
        if let (Some(active), Some(state)) = (active, self.state()) {
            let result = result.and_then(|()| active.saved.ok_or_else(|| "the file was not saved".to_string()));
            state.incoming_finished(active.transfer, result);
        }
    }
}
