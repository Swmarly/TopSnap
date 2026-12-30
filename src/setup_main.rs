#![windows_subsystem = "windows"]

mod install_path;
mod scheduled;

use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::Path,
    process::Command,
    ptr::null_mut,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS},
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SetFileSecurityW,
            DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
            PROTECTED_DACL_SECURITY_INFORMATION, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{CreateDirectoryW, GetFileAttributesW, FILE_ATTRIBUTE_REPARSE_POINT},
        UI::WindowsAndMessaging::{
            FindWindowW, IsWindow, MessageBoxW, PostMessageW, MB_ICONERROR, WM_CLOSE,
        },
    },
};

type Result<T> = std::result::Result<T, &'static str>;

fn protect_install_parent(path: &Path) -> Result<()> {
    let error = "Could not secure the TopSnap installation folder.";
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut descriptor = null_mut();
        // Owner Rights prevents inherited objects from granting the creating user implicit WRITE_DAC.
        let sddl =
            w!("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;GRGX;;;BU)(A;OICI;GRGX;;;OW)");
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl,
            1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(error);
        }
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let created = CreateDirectoryW(path.as_ptr(), &security) != 0;
        let already_exists = !created && GetLastError() == ERROR_ALREADY_EXISTS;
        let result = created
            || (already_exists
                && GetFileAttributesW(path.as_ptr()) & FILE_ATTRIBUTE_REPARSE_POINT == 0
                && SetFileSecurityW(
                    path.as_ptr(),
                    OWNER_SECURITY_INFORMATION
                        | DACL_SECURITY_INFORMATION
                        | PROTECTED_DACL_SECURITY_INFORMATION,
                    descriptor,
                ) != 0);
        LocalFree(descriptor);
        if result {
            Ok(())
        } else {
            Err(error)
        }
    }
}

fn close_running_copy() -> Result<()> {
    unsafe {
        let window = FindWindowW(w!("TopSnap.Tray.v1"), std::ptr::null());
        if window.is_null() {
            return Ok(());
        }
        if PostMessageW(window, WM_CLOSE, 0, 0) != 0 {
            for _ in 0..50 {
                if IsWindow(window) == 0 {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    Err("TopSnap is still running. Setup could not close it.")
}

fn install() -> Result<()> {
    let inner = include_bytes!(env!("TOPSNAP_INNER_SETUP"));
    let protected = install_path::protected_root()?;
    protect_install_parent(&protected)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Could not prepare TopSnap Setup.")?
        .as_nanos();
    let staging = protected.join(format!("Setup {} {stamp}", std::process::id()));
    fs::create_dir(&staging).map_err(|_| "Could not prepare TopSnap Setup in Program Files.")?;
    let setup = staging.join("TopSnap Installer.exe");
    let root = protected.join("App");
    let result = (|| {
        close_running_copy()?;
        fs::write(&setup, inner).map_err(|_| "Could not stage the TopSnap installer.")?;
        let status = Command::new(&setup)
            .arg("--silent")
            .arg("--installto")
            .arg(&root)
            .current_dir(&staging)
            .status()
            .map_err(|_| "Could not open the TopSnap installer.")?;
        if !status.success() || !install_path::installed_exe()?.is_file() {
            return Err("TopSnap did not finish installing.");
        }
        scheduled::register()?;
        scheduled::launch()
    })();
    let _ = fs::remove_file(&setup);
    let _ = fs::remove_dir(&staging);
    result
}

fn main() {
    if let Err(error) = install() {
        let message: Vec<_> = error.encode_utf16().chain([0]).collect();
        unsafe {
            MessageBoxW(
                null_mut(),
                message.as_ptr(),
                w!("TopSnap Setup"),
                MB_ICONERROR,
            )
        };
        std::process::exit(1);
    }
}
