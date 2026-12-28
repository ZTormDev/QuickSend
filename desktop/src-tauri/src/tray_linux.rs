//! Tray icon on Linux, speaking StatusNotifierItem over D-Bus directly. Tauri's own tray needs
//! libappindicator installed and does not report left clicks.

use crate::show_main;
use ksni::menu::StandardItem;
use ksni::{MenuItem, TrayMethods};
use tauri::AppHandle;

struct Tray {
    app: AppHandle,
    icon: Vec<ksni::Icon>,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "quicksend".into()
    }

    fn title(&self) -> String {
        "QuickSend".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        show_main(&self.app);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Open QuickSend".into(),
                activate: Box::new(|tray: &mut Self, _token| show_main(&tray.app)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|tray: &mut Self, _token| tray.app.exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let icon = app.default_window_icon().map(|icon| ksni::Icon {
        width: icon.width() as i32,
        height: icon.height() as i32,
        // RGBA -> ARGB
        data: icon.rgba().chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect(),
    });
    let tray = Tray { app: app.handle().clone(), icon: icon.into_iter().collect() };
    tauri::async_runtime::spawn(async move {
        // At login the panel may start after us: keep the icon waiting for it.
        match tray.assume_sni_available(true).spawn().await {
            // The icon lives as long as its handle.
            Ok(handle) => std::mem::forget(handle),
            Err(e) => eprintln!("tray icon unavailable: {e}"),
        }
    });
    Ok(())
}
