//! Shared between the file-manager helper and the tray app: the context-menu registration
//! and the local IPC protocol (named pipe on Windows, Unix socket on Linux).

use serde::{Deserialize, Serialize};

/// Message the file-manager helper sends to the tray app, one JSON object per line.
#[derive(Debug, Serialize, Deserialize)]
pub struct SendRequest {
    pub files: Vec<String>,
}

#[cfg(windows)]
/// Per-user pipe name, so two Windows accounts never talk to each other's tray app.
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
    let user: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    format!(r"\\.\pipe\QuickSend-{user}")
}

/// Socket of the tray app, in the per-user runtime directory (only its owner can enter it).
#[cfg(unix)]
pub fn socket_path() -> std::path::PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(quicksend_core::default_data_dir)
        .join("quicksend.sock")
}

#[cfg(unix)]
pub mod context_menu {
    //! KDE service menu: Dolphin shows it for files and folders. Per-user, no root.

    use anyhow::Result;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    fn menu_file() -> PathBuf {
        quicksend_core::xdg_dir("XDG_DATA_HOME", ".local/share").join("kio/servicemenus/quicksend.desktop")
    }

    fn exec_line(helper_exe: &Path) -> String {
        format!("Exec=\"{}\" %F", helper_exe.display())
    }

    /// `_icon` is only used on Windows; here the icon comes from the installed icon theme.
    pub fn install(helper_exe: &Path, _icon: &Path) -> Result<()> {
        let file = menu_file();
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let exec = exec_line(helper_exe);
        std::fs::write(
            &file,
            format!(
                "[Desktop Entry]\n\
                 Type=Service\n\
                 MimeType=application/octet-stream;inode/directory;\n\
                 X-KDE-Protocols=file\n\
                 X-KDE-Priority=TopLevel\n\
                 Actions=sendToPhone;\n\n\
                 [Desktop Action sendToPhone]\n\
                 Name=Send to Phone\n\
                 Name[es]=Enviar al teléfono\n\
                 Icon=quicksend\n\
                 {exec}\n"
            ),
        )?;
        // Plasma ignores per-user service menus that are not executable.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        match std::fs::remove_file(menu_file()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Installed and pointing at `helper_exe`.
    pub fn is_installed_for(helper_exe: &Path) -> bool {
        let exec = exec_line(helper_exe);
        std::fs::read_to_string(menu_file()).is_ok_and(|s| s.lines().any(|l| l == exec))
    }

    pub fn is_installed() -> bool {
        menu_file().exists()
    }
}

#[cfg(windows)]
pub mod context_menu {
    //! Classic static verbs under `HKCU\Software\Classes\{*,Directory}\shell`. Per-user, no admin.
    //! On Windows 11 they show under "Show more options"; the modern menu entry comes from the
    //! sparse package (`win11-menu/`), which reads the `Enabled` flag written here.
    //! Recent Windows 11 builds also show classic verbs in the modern menu, so when the package
    //! is registered (`ModernMenu` = 1, set by `win11-menu.ps1`) the classic verbs are left out
    //! to avoid a duplicate entry.

    use anyhow::Result;
    use std::path::Path;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const KEYS: [&str; 2] = [r"Software\Classes\*\shell\QuickSend", r"Software\Classes\Directory\shell\QuickSend"];
    /// `Enabled` (DWORD): 0 hides the Windows 11 modern menu entry too.
    pub const SETTINGS_KEY: &str = r"Software\QuickSend";

    pub fn install(helper_exe: &Path, icon: &Path) -> Result<()> {
        if modern_menu() {
            remove_classic()?;
            set_enabled(true)?;
            notify_shell();
            return Ok(());
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for path in KEYS {
            let (key, _) = hkcu.create_subkey(path)?;
            key.set_value("MUIVerb", &"Send to Phone")?;
            key.set_value("Icon", &format!("\"{}\",0", icon.display()))?;
            // Multi-selection: one helper process per item, all funneled into the tray app.
            key.set_value("MultiSelectModel", &"Player")?;
            let (cmd, _) = key.create_subkey("command")?;
            cmd.set_value("", &format!("\"{}\" \"%1\"", helper_exe.display()))?;
        }
        set_enabled(true)?;
        notify_shell();
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        remove_classic()?;
        set_enabled(false)?;
        notify_shell();
        Ok(())
    }

    fn remove_classic() -> Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for path in KEYS {
            match hkcu.delete_subkey_all(path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn flag(name: &str) -> Option<u32> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY).ok()?.get_value(name).ok()
    }

    /// The Windows 11 sparse package is registered.
    fn modern_menu() -> bool {
        flag("ModernMenu") == Some(1)
    }

    fn set_enabled(on: bool) -> Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY)?;
        key.set_value("Enabled", &u32::from(on))?;
        Ok(())
    }

    /// Installed and pointing at `helper_exe`.
    pub fn is_installed_for(helper_exe: &Path) -> bool {
        if modern_menu() {
            return flag("Enabled") != Some(0);
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        KEYS.iter().all(|path| {
            hkcu.open_subkey(format!(r"{path}\command"))
                .and_then(|k| k.get_value::<String, _>(""))
                .map(|cmd| cmd.to_lowercase().contains(&helper_exe.display().to_string().to_lowercase()))
                .unwrap_or(false)
        })
    }

    pub fn is_installed() -> bool {
        if modern_menu() {
            return flag("Enabled") != Some(0);
        }
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEYS[0]).is_ok()
    }

    fn notify_shell() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }
}
