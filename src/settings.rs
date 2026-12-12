use crate::{wide, Result};
use std::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Registry::*, RemoteDesktop::ProcessIdToSessionId},
        UI::WindowsAndMessaging::*,
    },
};

pub fn read() -> Result<[bool; 4]> {
    let mut result = [false; 4];
    for (slot, action) in result.iter_mut().zip([
        SPI_GETDOCKMOVING,
        SPI_GETDRAGFROMMAXIMIZE,
        SPI_GETWINARRANGING,
        SPI_GETSNAPSIZING,
    ]) {
        let mut value = 0i32;
        if unsafe { SystemParametersInfoW(action, 0, (&raw mut value).cast(), 0) } == 0 {
            return Err("Could not query Windows snapping settings.");
        }
        *slot = value != 0;
    }
    Ok(result)
}
const ACTIVE: [bool; 3] = [false, true, true];
const SETTERS: [u32; 3] = [
    SPI_SETDOCKMOVING,
    SPI_SETDRAGFROMMAXIMIZE,
    SPI_SETWINARRANGING,
];

fn changes(before: [bool; 4]) -> u32 {
    let mut mask = 0;
    for index in 0..ACTIVE.len() {
        if before[index] != ACTIVE[index] {
            mask |= 1 << index;
        }
    }
    mask
}

#[test]
fn recovery_mask_tracks_only_changed_settings() {
    assert_eq!(changes([true, true, true, true]), 1);
    assert_eq!(changes([true, true, false, true]), 5);
    assert_eq!(changes([false, true, true, false]), 0);
    assert_eq!(changes([true, false, false, false]), 7);
}

fn apply(mut expected: [bool; 4], mask: u32, restoring: bool) -> Result<()> {
    let order = if restoring { [2, 1, 0] } else { [0, 1, 2] };
    let mut failed = false;
    for index in order {
        let desired = ACTIVE[index] ^ restoring;
        if mask & (1 << index) == 0 || expected[index] == desired {
            continue;
        }
        expected[index] = desired;
        let success =
            unsafe { SystemParametersInfoW(SETTERS[index], desired as u32, null_mut(), 0) };
        let actual = read()?;
        if success == 0 || actual != expected {
            failed = true;
            if !restoring {
                break;
            }
            expected = actual;
        }
    }
    if failed {
        return Err("Windows could not verify the requested snapping settings. Exit TopSnap and run topsnap.exe --reset.");
    }
    Ok(())
}
const ERROR: &str = "Recovery record inaccessible. Exit and run topsnap.exe --reset.";
fn journal() -> Result<Vec<u16>> {
    let mut session = 0;
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 {
        return Err(ERROR);
    }
    Ok(wide(&format!(r"Volatile Environment\TopSnap-{session}")))
}
pub fn restore() -> Result<()> {
    let path = journal()?;
    let mut value = 0u32;
    let mut bytes = 4;
    match unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            w!("RestoreDockMoving"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut bytes,
        )
    } {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(()),
        ERROR_SUCCESS if (1..=7).contains(&value) => (),
        _ => return Err(ERROR),
    }
    apply(read()?, value, true)?;
    if unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, path.as_ptr()) } != ERROR_SUCCESS {
        return Err(ERROR);
    }
    Ok(())
}
pub fn enable() -> Result<()> {
    restore()?;
    let before = read()?;
    let marker = changes(before);
    if marker == 0 {
        return Ok(());
    }
    let path = journal()?;
    unsafe {
        let mut key = null_mut();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            REG_OPTION_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        ) != ERROR_SUCCESS
        {
            return Err(ERROR);
        }
        let status = RegSetValueExW(
            key,
            w!("RestoreDockMoving"),
            0,
            REG_DWORD,
            (&raw const marker).cast(),
            4,
        );
        RegCloseKey(key);
        if status != ERROR_SUCCESS {
            return Err(ERROR);
        }
    }
    if let Err(error) = apply(before, marker, false) {
        restore()?;
        return Err(error);
    }
    Ok(())
}
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
#[cfg(feature = "installed")]
pub fn remove_owned_startup() {
    let Ok(command) = startup_command() else {
        return;
    };
    let mut buffer = [0u16; 260];
    let mut bytes = 520;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            w!("TopSnap"),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        ) == ERROR_SUCCESS
            && buffer.get(..bytes as usize / 2) == Some(command.as_slice())
        {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("TopSnap"));
        }
    }
}
pub fn startup() -> bool {
    let mut bytes = 0;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            w!("TopSnap"),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        ) == ERROR_SUCCESS
    }
}
fn startup_command() -> Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let path = std::env::current_exe().map_err(|_| "Cannot resolve executable path.")?;
    Ok([34]
        .into_iter()
        .chain(path.as_os_str().encode_wide())
        .chain([34, 0])
        .collect())
}
pub fn toggle_startup() -> Result<()> {
    let error = "Cannot update the current user's TopSnap startup entry.";
    let status = if startup() {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("TopSnap")) }
    } else {
        let command = startup_command()?;
        if command.len() > 260 {
            return Err(error);
        }
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                w!("TopSnap"),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    };
    if status != ERROR_SUCCESS {
        return Err(error);
    }
    Ok(())
}
