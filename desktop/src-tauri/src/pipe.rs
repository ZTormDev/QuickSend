//! Local IPC server: receives file paths from the file-manager helper (`quicksend-shell`),
//! over a named pipe on Windows and a Unix socket on Linux.

use crate::state::AppState;
use anyhow::Result;
use quicksend_shell::SendRequest;
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = serve(app).await {
            log::error!("pipe server stopped: {e:#}");
        }
    });
}

#[cfg(unix)]
async fn serve(app: AppHandle) -> Result<()> {
    let path = quicksend_shell::socket_path();
    // Only one instance gets here (single-instance plugin), so an existing socket is stale.
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path)?;
    loop {
        let (client, _) = listener.accept().await?;
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = handle(app, client).await {
                log::warn!("socket client failed: {e:#}");
            }
        });
    }
}

#[cfg(windows)]
async fn serve(app: AppHandle) -> Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;

    let name = quicksend_shell::pipe_name();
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

async fn handle(app: AppHandle, client: impl AsyncRead + AsyncWrite + Unpin) -> Result<()> {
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
