use crate::Result;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_ProgramFilesX64, SHGetKnownFolderPath},
};

pub fn program_files() -> Result<PathBuf> {
    let mut path = null_mut();
    unsafe {
        if SHGetKnownFolderPath(&FOLDERID_ProgramFilesX64, 0, null_mut(), &mut path) < 0 {
            return Err("Could not locate Program Files.");
        }
        let count = (0..).take_while(|&index| *path.add(index) != 0).count();
        let value = OsString::from_wide(std::slice::from_raw_parts(path, count));
        CoTaskMemFree(path.cast());
        Ok(value.into())
    }
}

#[cfg(any(feature = "migrate-install", feature = "setup-wrapper"))]
pub fn installed_exe() -> Result<PathBuf> {
    Ok(protected_root()?.join(r"App\current\topsnap.exe"))
}

pub fn protected_root() -> Result<PathBuf> {
    Ok(program_files()?.join("TopSnap Installed"))
}

#[cfg(any(feature = "machine-install", feature = "setup-wrapper"))]
pub fn system_dir() -> Result<PathBuf> {
    let mut path = [0; 260];
    let count = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            path.as_mut_ptr(),
            path.len() as u32,
        )
    } as usize;
    if count == 0 || count >= path.len() {
        return Err("Could not locate the Windows system directory.");
    }
    Ok(OsString::from_wide(&path[..count]).into())
}
