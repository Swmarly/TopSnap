#![windows_subsystem = "windows"]
mod drag;
#[cfg(any(feature = "machine-install", feature = "migrate-install"))]
mod install_path;
#[cfg(feature = "migrate-install")]
mod migration;
#[cfg(feature = "machine-install")]
mod scheduled;
mod settings;
mod tray;
#[cfg(feature = "installed")]
mod updates;
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    ptr::null,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};
type Result<T> = std::result::Result<T, &'static str>;
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
fn report(message: &str) {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(message).as_ptr(),
            w!("TopSnap"),
            MB_ICONERROR,
        );
    }
}
const GUARD_ERROR: &str = "Cannot start TopSnap recovery process.";
fn guard() -> Result<Child> {
    let mut child = Command::new(std::env::current_exe().map_err(|_| GUARD_ERROR)?)
        .arg("--guard")
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| GUARD_ERROR)?;
    let mut ready = [0];
    child
        .stdout
        .take()
        .ok_or(GUARD_ERROR)?
        .read_exact(&mut ready)
        .map_err(|_| GUARD_ERROR)?;
    if ready != [1] {
        return Err(GUARD_ERROR);
    }
    Ok(child)
}
unsafe fn run(mode: &str) -> Result<()> {
    if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
        return Err("Per-monitor DPI awareness unavailable.");
    }
    let mutex = CreateMutexW(null(), 0, w!("Local\\TopSnap.Desktop.v1"));
    if mutex.is_null() {
        return Err("Cannot create the TopSnap session mutex.");
    }
    let recovery = mode == "--guard";
    if recovery {
        std::io::stdout()
            .write_all(&[1])
            .and_then(|_| std::io::stdout().flush())
            .map_err(|_| GUARD_ERROR)?;
    }
    match WaitForSingleObject(mutex, if recovery { INFINITE } else { 0 }) {
        WAIT_OBJECT_0 | WAIT_ABANDONED => (),
        WAIT_TIMEOUT if mode.is_empty() => return Ok(()),
        _ => return Err("Exit the running TopSnap instance before resetting."),
    }
    let mut recovery_process = None;
    let result = settings::restore().and_then(|_| match mode {
        "" => tray::run(recovery_process.insert(guard()?)),
        "--guard" | "--reset" => Ok(()),
        _ => Err("Usage: topsnap.exe [--reset]"),
    });
    ReleaseMutex(mutex);
    CloseHandle(mutex);
    if let Some(child) = recovery_process {
        use std::os::windows::io::AsRawHandle;
        WaitForSingleObject(child.as_raw_handle(), 3000);
    }
    result
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    #[cfg(feature = "installed")]
    if !matches!(mode.as_str(), "--guard" | "--reset") {
        velopack::VelopackApp::build()
            .set_auto_apply_on_startup(false)
            .on_before_uninstall_fast_callback(|_| {
                settings::remove_owned_startup();
                #[cfg(feature = "machine-install")]
                scheduled::remove();
            })
            .run();
    }
    #[cfg(feature = "migrate-install")]
    if mode.is_empty() && migration::run() {
        return;
    }
    #[cfg(feature = "machine-install")]
    let mode = match mode.as_str() {
        "--scheduled" => String::new(),
        "--uninstall" => {
            if let Err(error) = scheduled::uninstall() {
                report(error);
            }
            return;
        }
        "" => {
            if let Err(error) = scheduled::launch() {
                report(error);
            }
            return;
        }
        _ => mode,
    };
    if let Err(error) = unsafe { run(&mode) } {
        if mode.is_empty() {
            report(error)
        }
        std::process::exit(1)
    }
}
