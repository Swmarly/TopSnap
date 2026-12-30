use std::{ffi::OsStr, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::{
    core::w,
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

fn launch(path: &Path, verb: *const u16) -> bool {
    let path: Vec<u16> = OsStr::new(path).encode_wide().chain([0]).collect();
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb,
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

pub fn run() -> bool {
    let Some(program_files) = std::env::var_os("ProgramFiles") else {
        return false;
    };
    let installed = Path::new(&program_files).join(r"TopSnap\current	opsnap.exe");
    if installed.is_file() {
        return launch(&installed, w!("open"));
    }

    let Ok(current) = std::env::current_exe() else {
        return false;
    };
    let setup = current.with_file_name("TopSnap-Machine-Setup.exe");
    if setup_matches_release(&setup) {
        return launch(&setup, w!("runas"));
    }
    false
}

fn setup_matches_release(path: &Path) -> bool {
    let Some(expected) = option_env!("TOPSNAP_MIGRATION_SETUP_SHA256") else {
        return false;
    };
    std::fs::read(path)
        .map(|bytes| crate::updates::matches_sha256(&bytes, expected))
        .unwrap_or(false)
}
