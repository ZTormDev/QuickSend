//! "Send to Phone" in the Windows 11 modern context menu.
//!
//! Explorer only shows `IExplorerCommand` handlers from apps that have package identity, so this
//! DLL is registered through a sparse MSIX package (see `package/AppxManifest.xml`) whose external
//! location is the QuickSend install folder. Invoking it starts `quicksend-shell.exe` (next to
//! this DLL) with the selected paths; the helper hands them to the tray app in milliseconds.
//! The entry hides itself when `HKCU\Software\QuickSend\Enabled` is 0 (the app's toggle).

#![cfg(windows)]
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::core::{implement, w, Interface, Ref, BOOL, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOTIMPL, HMODULE, S_FALSE, S_OK};
use windows::Win32::System::Com::{IBindCtx, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, PROCESS_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray, SHStrDupW, ECF_DEFAULT,
    ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH,
};

/// Must match the CLSID in `package/AppxManifest.xml`.
pub const CLSID_SEND_TO_PHONE: GUID = GUID::from_u128(0x10e95ed2_ab37_40c0_8099_8538a46e7ad4);

static LOCKS: AtomicIsize = AtomicIsize::new(0);

#[implement(IExplorerCommand)]
struct SendToPhone;

impl IExplorerCommand_Impl for SendToPhone_Impl {
    fn GetTitle(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        unsafe { SHStrDupW(w!("Send to Phone")) }
    }

    fn GetIcon(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        let icon = module_dir().join("QuickSend.exe");
        let spec = wide(&format!("{},0", icon.display()));
        unsafe { SHStrDupW(PCWSTR(spec.as_ptr())) }
    }

    fn GetToolTip(&self, _items: Ref<IShellItemArray>) -> windows::core::Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> windows::core::Result<GUID> {
        Ok(CLSID_SEND_TO_PHONE)
    }

    fn GetState(&self, _items: Ref<IShellItemArray>, _ok_to_be_slow: BOOL) -> windows::core::Result<u32> {
        Ok(if enabled() { ECS_ENABLED.0 as u32 } else { ECS_HIDDEN.0 as u32 })
    }

    fn Invoke(&self, items: Ref<IShellItemArray>, _ctx: Ref<IBindCtx>) -> windows::core::Result<()> {
        let items = items.ok()?;
        let mut paths = Vec::new();
        unsafe {
            for i in 0..items.GetCount()? {
                let item = items.GetItemAt(i)?;
                if let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    paths.push(name.to_string().unwrap_or_default());
                    windows::Win32::System::Com::CoTaskMemFree(Some(name.0 as *const c_void));
                }
            }
        }
        if !paths.is_empty() {
            launch_helper(&paths)?;
        }
        Ok(())
    }

    fn GetFlags(&self) -> windows::core::Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> windows::core::Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<windows::core::IUnknown>,
        riid: *const GUID,
        object: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        unsafe { *object = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let command: IExplorerCommand = SendToPhone.into();
        unsafe { command.query(riid, object).ok() }
    }

    fn LockServer(&self, lock: BOOL) -> windows::core::Result<()> {
        LOCKS.fetch_add(if lock.as_bool() { 1 } else { -1 }, Ordering::SeqCst);
        Ok(())
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(clsid: *const GUID, riid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    unsafe {
        if object.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        *object = std::ptr::null_mut();
        if *clsid != CLSID_SEND_TO_PHONE {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = Factory.into();
        factory.query(riid, object)
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LOCKS.load(Ordering::SeqCst) > 0 { S_FALSE } else { S_OK }
}

/// `HKCU\Software\QuickSend\Enabled`; missing means enabled.
fn enabled() -> bool {
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\QuickSend"),
            w!("Enabled"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    status.is_err() || value != 0
}

fn launch_helper(paths: &[String]) -> windows::core::Result<()> {
    let helper = module_dir().join("quicksend-shell.exe");
    let mut cmd = quote(&helper.display().to_string());
    for p in paths {
        cmd.push(' ');
        cmd.push_str(&quote(p));
    }
    let mut cmd = wide(&cmd);
    let app = wide(&helper.display().to_string());
    let startup = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(app.as_ptr()),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            None,
            &startup,
            &mut info,
        )?;
        let _ = windows::Win32::Foundation::CloseHandle(info.hProcess);
        let _ = windows::Win32::Foundation::CloseHandle(info.hThread);
    }
    Ok(())
}

/// Folder holding this DLL (the QuickSend install folder).
fn module_dir() -> PathBuf {
    unsafe {
        let mut module = HMODULE::default();
        let _ = GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(module_dir as *const () as *const u16),
            &mut module,
        );
        let mut buf = vec![0u16; 1024];
        let n = GetModuleFileNameW(Some(module), &mut buf) as usize;
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
        path.parent().map(PathBuf::from).unwrap_or_default()
    }
}

/// Quotes one argument for `CommandLineToArgvW`-style parsing.
fn quote(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                out.push('"');
                slashes = 0;
                continue;
            }
            _ => {}
        }
        if c != '\\' {
            out.extend(std::iter::repeat_n('\\', slashes));
            slashes = 0;
            out.push(c);
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}
