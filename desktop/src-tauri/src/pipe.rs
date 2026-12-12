//! Named-pipe server: receives file paths from the Explorer helper (`quicksend-shell.exe`).

use crate::state::AppState;
use anyhow::Result;
use quicksend_shell::{pipe_name, SendRequest};
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = serve(app).await {
            log::error!("pipe server stopped: {e:#}");
        }
    });
}

async fn serve(app: AppHandle) -> Result<()> {
    let name = pipe_name();
    let mut server = ServerOptions::new().first_pipe_instance(true).create(&name)?;
    loop {
        server.connect().await?;
        let client = server;
        server = ServerOptions::new().create(&name)?;
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = handle(app, client).await {
                log::warn!("pipe client failed: {e:#}");
            }
        });
    }
}

async fn handle(app: AppHandle, client: NamedPipeServer) -> Result<()> {
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let request: SendRequest = serde_json::from_str(&line)?;

    let state = app.state::<Arc<AppState>>().inner().clone();
    let reply = if state.phone().is_some() {
        state.send_files(request.files);
        "ok".to_string()
    } else {
        "No phone is paired yet. Open QuickSend and pair your phone first.".to_string()
    };
    reader.get_mut().write_all(format!("{reply}\n").as_bytes()).await?;
    reader.get_mut().flush().await?;
    Ok(())
}
