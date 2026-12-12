# TopSnap

**Drag a window to the top of your screen to maximize it. Leave the sides and corners free.**

TopSnap is a lightweight, open-source tray utility for Windows 11 x64. It keeps Windows in charge of moving and restoring windows, without adding snap previews, overlays, or its own animations.

[Download Setup](https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Setup-x64.exe) | [Download Portable](https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Portable-x64.zip) | [All releases](https://github.com/Swmarly/TopSnap/releases)

## Getting started

- **Setup** installs TopSnap for your Windows account and includes in-app updates.
- **Portable** runs without installation. Extract the ZIP and launch `topsnap.exe`. This edition makes no update checks.

Neither edition requires administrator privileges. Run one edition at a time.

## Move and maximize windows

1. Grab a window by its title bar and drag it to the top of a monitor.
2. Release the left mouse button with the pointer on the top edge to maximize. Move away before releasing to keep the window at its current size.
3. Drag the maximized title bar down to restore the window and keep moving it.

TopSnap uses each monitor's own top edge, including on displays with different resolutions, scaling, or vertical positions. It leaves the corners out of the maximize gesture. Double-clicking the title bar and using the maximize and restore buttons stay native to Windows.

## Tray controls

Click the **up arrow** icon in the Windows notification area. If you don't see it, open the hidden icons menu.

| Command | Action |
| --- | --- |
| **Disable / Enable** | Switch between your Windows settings and TopSnap without closing the app. |
| **Start with Windows** | Launch TopSnap when you sign in. |
| **Check for updates** | Look for a new release now. Setup edition only. |
| **Exit** | Restore your Windows settings and close TopSnap. |

## Updates

The Setup edition checks GitHub Releases at launch and every 12 hours. When a new version is available, you can approve the download and restart from the prompt. TopSnap checks the package's SHA-256 hash before applying the update.

For Portable, exit TopSnap and replace `topsnap.exe` with the copy from the latest ZIP. Keeping it in the same folder preserves the **Start with Windows** shortcut.

## Windows settings and recovery

You can leave **Snap windows** off in Windows Settings. While active, TopSnap turns on native window arrangement and drag-to-restore, and turns off mouse edge docking for your desktop session. Disable TopSnap before changing these settings yourself.

A small recovery process restores the previous settings if the tray app stops unexpectedly. If both processes are closed, relaunch TopSnap and choose **Exit**, or run this command in PowerShell from the folder containing the executable:

```powershell
.\topsnap.exe --reset
```

The reset command restores pending changes only. It does not overwrite your preferences with Windows defaults.

## Build from source

TopSnap is written in Rust using native Win32 APIs. Install stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools, and the Windows SDK. From the repository root, run:

```powershell
cargo test --locked
cargo build --release --locked
```

The portable executable is `target\release\topsnap.exe`. To package both editions, install the .NET 10 SDK and run `.\scripts\package.ps1`. The script writes the installer, portable ZIP, update feed, and checksums to `target\dist\<version>\`.

## License

[MIT](https://github.com/Swmarly/TopSnap/blob/main/LICENSE)
