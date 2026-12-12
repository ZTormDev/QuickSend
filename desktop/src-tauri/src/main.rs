#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pipe;
mod state;

use state::{AppState, PairingView, UiState};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};

type AppStateRef<'a> = State<'a, Arc<AppState>>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command]
fn get_state(state: AppStateRef) -> UiState {
    state.ui_state()
}

#[tauri::command]
fn start_pairing(state: AppStateRef) -> Result<PairingView, String> {
    state.start_pairing().map_err(err)
}

#[tauri::command]
fn cancel_pairing(state: AppStateRef) {
    state.cancel_pairing();
}

#[tauri::command]
async fn unpair(state: AppStateRef<'_>) -> Result<(), String> {
    state.unpair().await.map_err(err)
}

#[tauri::command]
fn send_files(state: AppStateRef, paths: Vec<String>) -> Result<(), String> {
    if state.phone().is_none() {
        return Err("Pair your phone first".into());
    }
    state.send_files(paths);
    Ok(())
}

#[tauri::command]
async fn check_phone(state: AppStateRef<'_>) -> Result<(), String> {
    state.inner().check_phone().await;
    Ok(())
}

#[tauri::command]
fn clear_finished(state: AppStateRef) {
    state.clear_finished();
}

#[tauri::command]
fn set_context_menu(state: AppStateRef, enabled: bool) -> Result<(), String> {
    state.set_context_menu(enabled).map_err(err)
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open QuickSend", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("QuickSend")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn main() {
    let start_hidden = std::env::args().any(|a| a == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let state = AppState::init(app.handle().clone())?;
            app.manage(state.clone());
            build_tray(app)?;
            pipe::spawn(app.handle().clone());
            // Warm up: find the phone now so the first send starts instantly.
            tauri::async_runtime::spawn(async move { state.check_phone().await });
            if !start_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps QuickSend in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            start_pairing,
            cancel_pairing,
            unpair,
            send_files,
            check_phone,
            clear_finished,
            set_context_menu,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickSend");
}
