//! Launched by the "Send to Phone" entry of Explorer or Dolphin with file or folder paths. Shows nothing on success.
//! Folders are sent as "<name> (folder).zip".
//!
//! 1. Hands the path to the running tray app over a named pipe or Unix socket (~ms; the tray app keeps
//!    a warm QUIC connection to the phone).
//! 2. If the tray app is not running, sends the file itself.
//! 3. Only on failure, shows a message box (a notification on Linux).
//!
//! Extra commands: `--register` / `--unregister` (context menu).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("--register") => register(),
        Some("--unregister") => unregister(),
        _ => send(args.into_iter().map(PathBuf::from).collect()),
    };
    if let Err(e) = result {
        show_error(&format!("{e:#}"));
        std::process::exit(1);
    }
}

#[cfg(unix)]
fn register() -> Result<()> {
    let exe = std::env::current_exe()?;
    quicksend_shell::context_menu::install(&exe, &exe)
}

#[cfg(windows)]
fn register() -> Result<()> {
    let exe = std::env::current_exe()?;
    // Prefer the app's icon when installed next to QuickSend.exe.
    let app = exe.with_file_name("QuickSend.exe");
    let icon = if app.exists() { app } else { exe.clone() };
    quicksend_shell::context_menu::install(&exe, &icon)
}

fn unregister() -> Result<()> {
    quicksend_shell::context_menu::uninstall()
}

fn send(files: Vec<PathBuf>) -> Result<()> {
    if files.is_empty() {
        return Err(anyhow!("No file to send."));
    }
    let files: Vec<PathBuf> = files.into_iter().map(|f| std::path::absolute(&f).unwrap_or(f)).collect();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    rt.block_on(async {
        match hand_to_tray(&files).await {
            Ok(()) => Ok(()),
            Err(e) => {
                log_line(&format!("tray app unavailable ({e:#}); sending directly"));
                send_directly(&files).await
            }
        }
    })
}

async fn hand_to_tray(files: &[PathBuf]) -> Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let request = quicksend_shell::SendRequest {
        files: files.iter().map(|f| f.display().to_string()).collect(),
    };
    let mut line = serde_json::to_vec(&request)?;
    line.push(b'\n');

    #[cfg(windows)]
    let pipe = tokio::net::windows::named_pipe::ClientOptions::new().open(quicksend_shell::pipe_name())?;
    #[cfg(unix)]
    let pipe = tokio::net::UnixStream::connect(quicksend_shell::socket_path()).await?;
    let mut pipe = BufReader::new(pipe);
    pipe.get_mut().write_all(&line).await?;
    let mut reply = String::new();
    tokio::time::timeout(std::time::Duration::from_secs(3), pipe.read_line(&mut reply))
        .await
        .map_err(|_| anyhow!("tray app did not answer"))??;
    match reply.trim() {
        "ok" => Ok(()),
        other => Err(anyhow!("{other}")),
    }
}

async fn send_directly(files: &[PathBuf]) -> Result<()> {
    use quicksend_core::{sender, Identity, PeerStore};

    let dir = quicksend_core::default_data_dir();
    let mut peers = PeerStore::load(&dir)?;
    let phone = peers
        .first()
        .cloned()
        .ok_or_else(|| anyhow!("No phone is paired yet. Open QuickSend and pair your phone first."))?;
    let identity = Identity::load_or_create(&dir)?;
    let sender = sender::Sender::new(identity)?;
    let (conn, addr) = sender.connect(&phone).await.context("Could not reach your phone")?;
    let _ = peers.set_addr(&phone.fp, addr);

    let mut tasks = Vec::new();
    for file in files.iter().cloned() {
        let conn = conn.clone();
        tasks.push(tokio::spawn(async move {
            let (path, _zip) = if file.is_dir() {
                let dir = file.clone();
                let zip = tokio::task::spawn_blocking(move || quicksend_core::folder::zip_folder(&dir, |_| {})).await??;
                (zip.path.clone(), Some(zip))
            } else {
                (file.clone(), None)
            };
            sender::send_file(&conn, &path, |_| {}).await.with_context(|| format!("{}", file.display()))
        }));
    }
    for task in tasks {
        task.await??;
    }
    conn.close(0u32.into(), b"done");
    sender.endpoint().wait_idle().await;
    Ok(())
}

fn log_line(msg: &str) {
    use std::io::Write;
    let dir = quicksend_core::default_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("shell.log")) {
        let _ = writeln!(f, "[{}] {msg}", quicksend_core::now_ms());
    }
}

#[cfg(unix)]
fn show_error(msg: &str) {
    log_line(msg);
    eprintln!("{msg}");
    if std::env::var_os("QUICKSEND_QUIET").is_some() {
        return;
    }
    let _ = std::process::Command::new("notify-send")
        .args(["--app-name=QuickSend", "--icon=quicksend", "--urgency=critical", "--", "QuickSend", msg])
        .status();
}

#[cfg(windows)]
fn show_error(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    log_line(msg);
    if std::env::var_os("QUICKSEND_QUIET").is_some() {
        eprintln!("{msg}");
        return;
    }
    let text: Vec<u16> = msg.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "QuickSend".encode_utf16().chain(Some(0)).collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}
