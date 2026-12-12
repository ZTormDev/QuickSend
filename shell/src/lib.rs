//! Shared between the Explorer helper exe and the tray app:
//! the context-menu registration and the local IPC (named pipe) protocol.

use serde::{Deserialize, Serialize};

/// Message the Explorer helper sends to the tray app, one JSON object per line.
#[derive(Debug, Serialize, Deserialize)]
pub struct SendRequest {
    pub files: Vec<String>,
}

/// Per-user pipe name, so two Windows accounts never talk to each other's tray app.
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
    let user: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    format!(r"\\.\pipe\QuickSend-{user}")
}

#[cfg(windows)]
pub mod context_menu {
    //! Classic static verb under `HKCU\Software\Classes\*\shell`. Per-user, no admin.
    //! On Windows 11 it shows under "Show more options" (Shift+F10).

    use anyhow::Result;
    use std::path::Path;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const KEY: &str = r"Software\Classes\*\shell\QuickSend";

    pub fn install(helper_exe: &Path, icon: &Path) -> Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(KEY)?;
        key.set_value("MUIVerb", &"Send to Phone")?;
        key.set_value("Icon", &format!("\"{}\",0", icon.display()))?;
        // Multi-selection: one helper process per file, all funneled into the tray app.
        key.set_value("MultiSelectModel", &"Player")?;
        let (cmd, _) = key.create_subkey("command")?;
        cmd.set_value("", &format!("\"{}\" \"%1\"", helper_exe.display()))?;
        notify_shell();
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        match hkcu.delete_subkey_all(KEY) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        notify_shell();
        Ok(())
    }

    /// Installed and pointing at `helper_exe`.
    pub fn is_installed_for(helper_exe: &Path) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(format!(r"{KEY}\command"))
            .and_then(|k| k.get_value::<String, _>(""))
            .map(|cmd| cmd.to_lowercase().contains(&helper_exe.display().to_string().to_lowercase()))
            .unwrap_or(false)
    }

    pub fn is_installed() -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).is_ok()
    }

    fn notify_shell() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }
}
