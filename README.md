# TopSnap

Experimental Windows 11 x64 tray utility. The intended gesture is a native title-bar move followed by left-button release on the top pixel row of a display, excluding its two corner pixels. No administrator rights required. Physical mouse behavior is not yet validated end to end.

## Choose a download

- **TopSnap-Portable-x64.zip**: extract and run `topsnap.exe`. No installer, network update checks or updater dependencies. Exit before replacing it manually.
- **TopSnap-Setup-x64.exe**: per-user Velopack installation. Checks public GitHub releases on launch, every 12 hours, and via **Check for updates**. Approve the prompt to download, verify, exit and restart. Declining leaves the current version in place. Automatic connection failures are quiet; use the tray command to retry.

Run only one edition at a time. Turn off Start with Windows and exit before switching editions. Both builds are unsigned. Updates trust the configured GitHub repository and HTTPS; SHA-256 checks detect corruption but do not authenticate a compromised publisher. The JSON and NUPKG release assets support the installed updater; do not launch them directly.

## Use

Run `topsnap.exe` from a stable location. Click the upward arrow in the notification area for Disable/Enable, Start with Windows, or Exit. Disable lasts until you enable again or restart the program. Startup is opt-in and uses only the TopSnap value under the current user's Run key. Uncheck it before moving or deleting the executable.

You can leave Windows Snap switched off. While enabled, TopSnap temporarily turns off DockMoving and enables DragFromMaximize and WinArranging for native title-bar dragging. This can also activate other Windows arrangement features if the master switch was off. SnapSizing is not written. Disable TopSnap before changing Windows snapping preferences. The changes are session-wide and verified on activation and restoration, not continuously.

## Recovery

Exit or disable restores only the switches TopSnap changed. A second copy of the same binary waits on a session mutex, without polling, to restore the settings if the tray process dies. A volatile recovery record lives under `HKCU\Volatile Environment\TopSnap-<session ID>`. If both processes are terminated, relaunch TopSnap or run from PowerShell:

```powershell
Start-Process .\topsnap.exe -ArgumentList '--reset' -Wait -PassThru | Select-Object ExitCode
```

Exit the tray instance first. Exit code 0 means restored or no outstanding change; 1 means busy or failed. This does not force Windows defaults or remove the startup entry. The SPI setter never requests a persistent profile write. Sign out and back in if recovery is unavailable.

## How it works

- `SPI_SETDOCKMOVING` uses `uiParam` with flags zero. TopSnap reads DockMoving, DragFromMaximize, WinArranging and SnapSizing before and after a change, and attempts rollback on mismatch. On build 26300.10248 a probe using only `pvParam` returned success without re-enabling docking. Independent readback with `uiParam` worked. This is not proof that every shell snap feature honors the flag.
- Out-of-context `SetWinEventHook` observes move/size start and end. Those events alone do not distinguish resizing, cancellation, or exact mouse-up coordinates. Pass-through `WH_MOUSE_LL` and `WH_KEYBOARD_LL` observers record button transitions and invalidate gestures on cancellation keys. They always chain to the next hook. No input injection, logging, pointer clipping, manual window positioning, rendering or refresh-based timers.
- A deferred, time-bounded `WM_NCHITTEST` must return `HTCAPTION`. TopSnap checks event order, foreground window, thread, actual translation, size, DPI, maximized state, monitor ownership and button state before posting `WM_SYSCOMMAND / SC_MAXIMIZE`. Windows handles the command. Positions are physical pixels under per-monitor v2 awareness.
- Conservative exclusions: apps that implement dragging in client areas, hung or elevated apps, windows still mostly on another monitor, or down coordinates outside signed 16-bit hit-test range may not trigger. A tab that impersonates a caption and issues native moves cannot be distinguished reliably. Out-of-context event timing and cross-process command delivery are asynchronous; cancellation and fast re-presses cannot be guaranteed race-free. Windows can remove a timed-out low-level hook. TopSnap does not suppress shell UI or change SnapSizing, keyboard shortcuts, monitor transition settings or native animations.

## Build and checks

Use stable Rust for `x86_64-pc-windows-msvc` and Visual Studio C++ build tools with the Windows SDK. Build from the repository root so Cargo picks up `.cargo/config.toml` for static CRT linkage.

```powershell
cargo build --release --locked
cargo test --locked -- --nocapture
cargo clippy --all-targets --locked -- -D warnings
.\tests\smoke.ps1
```

The smoke test temporarily changes live snapping settings, launches and kills its own tray instance and checks restoration. Run only with TopSnap closed and no active drag. The test sends tray commands, not mouse input.

On Windows 11 build 26300.10248, nine tests passed, including a hidden custom Win32 title-bar fixture and real display queries (2560x1440 at 120 DPI, 1920x1080 at 96 DPI with a negative X origin, 2560x1440 at 120 DPI). Fast timing, DPI changes, restore geometry, cancellation and resize rejection use simulated state, not physical drags. A hidden window test checks the queued native maximize command, not its visible result. With Windows Snap initially off, the portable smoke test passed duplicate launch, toggle, exit, forced tray termination and no-op reset. The original portable build measured 2.98 MiB private bytes, 17.05 MiB summed working set including shared pages, and zero measured CPU seconds in one five-second idle sample. The 5 MB working-set target was not met. These measurements do not cover Setup.

## Packaging and GitHub Releases

Run `./scripts/package.ps1` in PowerShell with the Windows build tools above and .NET 10 SDK. The script installs a pinned Velopack CLI under `target/tools` if missing. It tests and builds both editions separately, packages the installer and portable ZIP, checks the generated feed and runs a local update test against it. Find the five release assets in `target/dist/<version>/`. The feed test simulates an older installation and checks version selection, package download, corrupted cache rejection and the no-update case. It does not install or replace the running application.

1. Push source to the default branch. This does not publish a release. For a fork, change `package.repository` in `Cargo.toml` to the fork's public GitHub URL first; the installed build uses it for updates.
2. Run **Actions > Windows release > Run workflow** for a build-only artifact. Test the unsigned installer on a disposable Windows account or VM. To test live upgrades, use two successive published versions and verify prompt, restart, startup registration and settings recovery.
3. Keep `0.1.0` for all test builds leading up to the first release. For subsequent releases, choose a higher stable `major.minor.patch` in `Cargo.toml`, refresh `Cargo.lock` with `cargo check`, and commit both.
4. Push the matching tag (for example `git tag v0.1.0` then `git push origin v0.1.0`). This **publishes** a GitHub Release after successful builds and checks. Only the publishing job has `contents: write`. Protect release tags and the default branch. Never replace a published package under the same version.
5. Keep `releases.win.json` and `TopSnap-<version>-full.nupkg` together on each stable GitHub Release. The Setup client ignores prereleases. `SHA256SUMS.txt` is for manual verification.

## Still requires physical testing

1. Drag a standard window slowly and rapidly. Hold at the top, retreat, then release. Repeat releasing exactly at the top. Confirm only the second release maximizes and Restore returns a native normal window.
2. Test each side, bottom, all corners, and one pixel below the top. Check for native snap previews, layout bars, resistance or unwanted resizing.
3. Cross each monitor seam both ways at different speeds, scales, refresh rates and vertical offsets. Include stacked displays and a window straddling a boundary. Check which monitor owns the window at release.
4. Drag a maximized window down and across displays. Verify native restoration, double-click, maximize/restore buttons, Win+Arrow, and ordinary title clicks with and without TopSnap.
5. Resize from every border and corner. Press Escape mid-drag at the top, then release. Test Alt+Tab, capture loss, quick re-press and keyboard moves.
6. Test browser tabs, tab tear-off, blank browser caption space, custom title bars, elevated windows and different app DPI modes. Check actual tray selection, Explorer restart and sign-in startup separately.

## Microsoft references

[SystemParametersInfoW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-systemparametersinfow), [SetWinEventHook](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwineventhook), [event constants](https://learn.microsoft.com/windows/win32/winauto/event-constants), [WM_NCHITTEST](https://learn.microsoft.com/windows/win32/inputdev/wm-nchittest), [LowLevelMouseProc](https://learn.microsoft.com/windows/win32/winmsg/lowlevelmouseproc), [WM_SYSCOMMAND](https://learn.microsoft.com/windows/win32/menurc/wm-syscommand).
