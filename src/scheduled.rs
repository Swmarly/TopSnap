use crate::{install_path, Result};
use std::{
    ffi::OsString,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    process::Command,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree},
    Security::{
        Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_QUERY,
        TOKEN_USER,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken, CREATE_NO_WINDOW},
};

fn identity() -> Result<String> {
    let error = "Could not read the Windows account SID.";
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(error);
        }
        let mut size = 0;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut size);
        let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size,
            &mut size,
        );
        CloseHandle(token);
        if ok == 0 {
            return Err(error);
        }
        let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let mut text = null_mut();
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(error);
        }
        let count = (0..).take_while(|&index| *text.add(index) != 0).count();
        let value = OsString::from_wide(std::slice::from_raw_parts(text, count));
        LocalFree(text.cast());
        Ok(value.to_string_lossy().into_owned())
    }
}

pub fn launch() -> Result<()> {
    let task = format!("TopSnap-{}", identity()?);
    let status = Command::new(install_path::system_dir()?.join("schtasks.exe"))
        .args(["/Run", "/TN", &task])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if status.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err("Windows could not start the TopSnap task for this account. Run TopSnap Setup again to repair it.")
    }
}

#[cfg(feature = "machine-install")]
pub fn remove() {
    if let (Ok(system), Ok(sid)) = (install_path::system_dir(), identity()) {
        let _ = Command::new(system.join("schtasks.exe"))
            .args(["/Delete", "/TN", &format!("TopSnap-{sid}"), "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

#[cfg(feature = "setup-wrapper")]
pub fn register() -> Result<()> {
    let system = install_path::system_dir()?;
    let path = install_path::installed_exe()?;
    let sid = identity()?;
    let task = format!("TopSnap-{sid}");
    let path = path.to_string_lossy().replace("'", "''");
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
Import-Module ScheduledTasks
$action = New-ScheduledTaskAction -Execute '{path}' -Argument '--scheduled'
$principal = New-ScheduledTaskPrincipal -UserId '{sid}' -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName '{task}' -Action $action -Principal $principal -Settings $settings -Force | Out-Null
$service = New-Object -ComObject 'Schedule.Service'
$service.Connect()
$registered = $service.GetFolder('\').GetTask('{task}')
$registered.SetSecurityDescriptor('D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGX;;;{sid})', 16)
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TopSnap'
if (Test-Path $entry) {{
    $uninstall = '"' + '{path}' + '" --uninstall'
    Set-ItemProperty -LiteralPath $entry -Name UninstallString -Value $uninstall
    Remove-ItemProperty -LiteralPath $entry -Name QuietUninstallString -ErrorAction SilentlyContinue
}}
"#
    );
    let powershell = system.join(r"WindowsPowerShell\v1.0");
    let status = Command::new(powershell.join("powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("PSModulePath", powershell.join("Modules"))
        .current_dir(&system)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if status.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err("Could not register the TopSnap task with Windows Task Scheduler.")
    }
}

#[cfg(feature = "machine-install")]
pub fn uninstall() -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::{
        core::w,
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let path: Vec<_> = install_path::protected_root()?
        .join(r"App\Update.exe")
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("runas"),
            path.as_ptr(),
            w!("--uninstall"),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("Windows did not start the TopSnap uninstaller.")
    }
}
