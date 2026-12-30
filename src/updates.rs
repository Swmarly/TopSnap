use crate::{report, wide, Result};
use sha2::{Digest, Sha256};
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use velopack::{
    locator::{auto_locate_app_manifest, LocationContext},
    sources::GithubSource,
    UpdateCheck, UpdateInfo, UpdateManager,
};
use windows_sys::{
    core::w,
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
};

pub const TIMER: usize = 17;
static BUSY: AtomicBool = AtomicBool::new(false);

pub unsafe fn start(window: HWND) {
    SetTimer(window, TIMER, 12 * 60 * 60 * 1000, None);
    check(window, false);
}

pub unsafe fn menu(menu: HMENU) {
    if BUSY.load(Ordering::Acquire) {
        AppendMenuW(menu, MF_GRAYED, 4, w!("Update in progress..."));
    } else {
        AppendMenuW(menu, MF_STRING, 4, w!("Check for updates..."));
    }
}

pub fn check(window: HWND, manual: bool) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let handle = window as usize;
    if std::thread::Builder::new()
        .spawn(move || {
            if let Err(message) = run(handle as HWND, manual) {
                report(message)
            }
            BUSY.store(false, Ordering::Release);
        })
        .is_err()
    {
        BUSY.store(false, Ordering::Release);
        if manual {
            report("Could not start update check.")
        }
    }
}

fn run(window: HWND, manual: bool) -> Result<()> {
    let source = GithubSource::new(env!("CARGO_PKG_REPOSITORY"), None, false);
    let manager = UpdateManager::new(source, None, None)
        .map_err(|_| "TopSnap Setup installation not found.")?;
    if manager.get_is_portable() || manager.get_app_id() != "TopSnap" {
        return Ok(());
    }
    let update = match manager.check_for_updates() {
        Ok(UpdateCheck::UpdateAvailable(update)) => update,
        Ok(UpdateCheck::NoUpdateAvailable) => {
            if manual {
                unsafe {
                    MessageBoxW(
                        null_mut(),
                        w!("TopSnap is up to date."),
                        w!("TopSnap"),
                        MB_ICONINFORMATION,
                    );
                }
            }
            return Ok(());
        }
        _ if !manual => return Ok(()),
        _ => return Err("Cannot check GitHub Releases. Check your connection and try again."),
    };
    validate(&update, cfg!(feature = "machine-install"))?;
    let asset = &update.TargetFullRelease;
    let prompt = wide(&format!(
        "TopSnap {} is available. You have {}.\n\nDownload the update and restart TopSnap now?",
        asset.Version,
        manager.get_current_version_as_string()
    ));
    if unsafe {
        MessageBoxW(
            null_mut(),
            prompt.as_ptr(),
            w!("TopSnap update"),
            MB_YESNO | MB_ICONINFORMATION | MB_DEFBUTTON2,
        )
    } != IDYES
    {
        return Ok(());
    }
    let locator = auto_locate_app_manifest(LocationContext::FromCurrentExe)
        .map_err(|_| "Cannot locate installation.")?;
    download(&manager, &update, &locator.get_packages_dir())?;
    manager
        .wait_exit_then_apply_updates(&*update, false, true, std::iter::empty::<String>())
        .map_err(|_| "Could not start the installer. TopSnap will keep running.")?;
    unsafe {
        PostMessageW(window, WM_CLOSE, 0, 0);
    }
    Ok(())
}

fn validate(update: &UpdateInfo, machine_install: bool) -> Result<()> {
    let asset = &update.TargetFullRelease;
    let channel_suffix = if machine_install { "-win-machine" } else { "" };
    if asset.PackageId != "TopSnap"
        || asset.FileName != format!("TopSnap-{}{channel_suffix}-full.nupkg", asset.Version)
        || !asset
            .Version
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        || asset.SHA256.len() != 64
        || !asset.SHA256.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !update.DeltasToTarget.is_empty()
    {
        return Err("Unexpected update metadata. Update cancelled.");
    }
    Ok(())
}

fn download(
    manager: &UpdateManager,
    update: &UpdateInfo,
    packages: &std::path::Path,
) -> Result<()> {
    let error = "Update download or verification failed. TopSnap will keep running.";
    manager.download_updates(update, None).map_err(|_| error)?;
    let asset = &update.TargetFullRelease;
    let package = packages.join(&asset.FileName);
    let bytes = std::fs::read(&package).map_err(|_| error)?;
    if !matches_sha256(&bytes, &asset.SHA256) {
        let _ = std::fs::remove_file(package);
        return Err(error);
    }
    Ok(())
}

pub(crate) fn matches_sha256(bytes: &[u8], expected: &str) -> bool {
    expected.len() == 64
        && expected.bytes().all(|byte| byte.is_ascii_hexdigit())
        && Sha256::digest(bytes).iter().enumerate().all(|(index, byte)| {
            let offset = index * 2;
            u8::from_str_radix(&expected[offset..offset + 2], 16) == Ok(*byte)
        })
}

#[test]
#[ignore = "requires a packaged local release"]
fn local_release() {
    use std::fs;
    use velopack::{locator::create_config_from_root_dir, sources::FileSource};
    let feed = std::env::var_os("TOPSNAP_TEST_FEED").unwrap();
    let channel = std::env::var("TOPSNAP_TEST_CHANNEL").unwrap_or_else(|_| "win".into());
    let root = std::env::temp_dir().join(format!("topsnap-update-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let config = create_config_from_root_dir(&root);
    fs::create_dir(&config.CurrentBinaryDir).unwrap();
    fs::write(&config.UpdateExePath, []).unwrap();
    let manager_for = |version: &str| {
        fs::write(&config.ManifestPath,format!("<package><metadata><id>TopSnap</id><version>{version}</version><channel>{channel}</channel><mainExe>topsnap.exe</mainExe></metadata></package>")).unwrap();
        UpdateManager::new(FileSource::new(&feed), None, Some(config.clone())).unwrap()
    };
    let manager = manager_for("0.0.1");
    let UpdateCheck::UpdateAvailable(mut update) = manager.check_for_updates().unwrap() else {
        panic!("No release")
    };
    let machine_install = channel == "win-machine";
    validate(&update, machine_install).unwrap();
    download(&manager, &update, &config.PackagesDir).unwrap();
    let package = config.PackagesDir.join(&update.TargetFullRelease.FileName);
    fs::write(&package, b"corrupt").unwrap();
    assert!(download(&manager, &update, &config.PackagesDir).is_err());
    assert!(!package.exists());
    assert!(matches!(
        manager_for(&update.TargetFullRelease.Version)
            .check_for_updates()
            .unwrap(),
        UpdateCheck::NoUpdateAvailable
    ));
    update.TargetFullRelease.PackageId = "Other".into();
    assert!(validate(&update, machine_install).is_err());
    fs::remove_dir_all(root).unwrap();
}
