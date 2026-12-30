<a id="readme-top"></a>

[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![MIT License][license-shield]][license-url]

<br />
<div align="center">
  <img src=".github/topsnap.svg" alt="TopSnap icon" width="96" height="96" />
  <h1>TopSnap</h1>
  <p>
    Drag a window to the top to maximize it. Keep the sides and corners free.
    <br /><br />
    <a href="https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Setup-x64.exe"><strong>Download Setup</strong></a>
    &middot;
    <a href="https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Portable-x64.zip"><strong>Download Portable</strong></a>
    <br /><br />
    <a href="https://github.com/Swmarly/TopSnap/releases">All Releases</a>
    &middot;
    <a href="https://github.com/Swmarly/TopSnap/issues/new?labels=bug">Report Bug</a>
    &middot;
    <a href="https://github.com/Swmarly/TopSnap/issues/new?labels=enhancement">Request Feature</a>
  </p>
</div>

<details>
  <summary>Table of Contents</summary>
  <ol>
    <li><a href="#about-the-project">About the Project</a>
      <ul><li><a href="#built-with">Built With</a></li></ul>
    </li>
    <li><a href="#getting-started">Getting Started</a>
      <ul>
        <li><a href="#prerequisites">Prerequisites</a></li>
        <li><a href="#installation">Installation</a></li>
      </ul>
    </li>
    <li><a href="#usage">Usage</a>
      <ul>
        <li><a href="#tray-controls">Tray Controls</a></li>
        <li><a href="#updates">Updates</a></li>
        <li><a href="#windows-settings-and-recovery">Windows Settings and Recovery</a></li>
      </ul>
    </li>
    <li><a href="#build-from-source">Build from Source</a></li>
    <li><a href="#roadmap">Roadmap</a></li>
    <li><a href="#contributing">Contributing</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#contact">Contact</a></li>
    <li><a href="#acknowledgments">Acknowledgments</a></li>
  </ol>
</details>

## About the Project

TopSnap is a lightweight, open-source Windows 11 tray utility for people who want to drag windows between monitors without snapping them to the sides or corners. It keeps one mouse gesture: **release at the top edge to maximize**.

Windows still handles dragging, restoring, title-bar double-clicks, and the maximize and restore buttons. TopSnap adds no previews, overlays, or animations. Each monitor has its own top edge, even when displays use different resolutions, scaling, or vertical positions.

### Built With

- [Rust](https://www.rust-lang.org/)
- [Win32 APIs](https://learn.microsoft.com/windows/win32/) via [windows-rs](https://github.com/microsoft/windows-rs)
- [Velopack](https://velopack.io/) for installation and updates

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Getting Started

### Prerequisites

Windows 11 x64. The standard Setup and Portable editions run with your normal Windows permissions.

### Installation

Choose one edition and run only one at a time.

| Edition | How to start | Updates |
| --- | --- | --- |
| [Setup][setup-url] | Run `TopSnap-Setup-x64.exe` to install for your Windows account. | In-app |
| [Portable][portable-url] | Extract `TopSnap-Portable-x64.zip` and launch `topsnap.exe`. | Manual, no update checks |

### Elevated windows

The signed UIAccess Setup supports windows running as administrator. Windows asks for administrator approval when Setup installs TopSnap under Program Files. Later launches, including Start with Windows, use UIAccess without a UAC prompt.

The built-in updater migrates earlier per-user installations to the signed Setup. Accept the update and approve the Windows administrator prompt. Existing shortcuts and startup entries forward to the new installation. Windows may ask for administrator approval when a later update replaces files in Program Files.

Look for the **up arrow** icon in the Windows notification area. If it's not visible, open the hidden icons menu.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Usage

1. Drag a window by its title bar until the pointer touches the top edge of a monitor, away from the corners.
2. Release the left mouse button to maximize. To keep the current size, move the pointer away from the edge before releasing.
3. Drag the maximized title bar down to restore the window and continue moving it.

### Tray Controls

Click the TopSnap tray icon to open the menu.

| Command | Action |
| --- | --- |
| **Disable / Enable** | Switch between your usual Windows settings and TopSnap without closing the app. |
| **Start with Windows** | Launch TopSnap when you sign in. |
| **Check for updates** | Check for a new release now (Setup only). |
| **Exit** | Restore your Windows settings and close TopSnap. |

### Updates

**Setup** checks GitHub Releases at launch and every 12 hours. When prompted, approve the download and restart to update. TopSnap verifies the package's SHA-256 hash before applying it.

**Portable** users can exit TopSnap and replace `topsnap.exe` with the copy from the [latest ZIP][portable-url]. Keep it in the same folder to preserve the **Start with Windows** shortcut.

### Windows Settings and Recovery

You can leave **Snap windows** off in Windows Settings. While active, TopSnap enables native window arrangement and drag-to-restore and disables mouse edge docking for the current desktop session. Disable TopSnap before changing these settings yourself.

A small recovery process restores your previous settings if the tray app stops unexpectedly. If both processes stop, reopen TopSnap and choose **Exit**, or run this command in PowerShell from the folder containing `topsnap.exe`:

```powershell
.\topsnap.exe --reset
```

The command restores only pending changes. It does not reset your preferences to Windows defaults.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Build from Source

Install stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools, and the Windows SDK. Then run:

```powershell
git clone https://github.com/Swmarly/TopSnap.git
cd TopSnap
cargo test --locked
cargo build --release --locked
```

The portable executable is `target\release\topsnap.exe`.

To package both editions, install the .NET 10 SDK and run:

```powershell
.\scripts\package.ps1
```

The script writes the installer, portable ZIP, update feed, and checksums to `target\dist\<version>\`.

For the UIAccess Setup, use a trusted Authenticode code-signing certificate in the build user's certificate store:

```powershell
.\scripts\package.ps1 -UiAccessSigningThumbprint <thumbprint>
```

This writes to `target\dist\<version>-uiaccess\`. The output includes both update feeds. The original feed carries the migration installer for earlier versions, and the UIAccess feed serves the Program Files installation. The release workflow uses the repository secrets `TOPSNAP_SIGNING_PFX` (base64-encoded PFX) and `TOPSNAP_SIGNING_PASSWORD` to sign the published release.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Roadmap

Browse [open issues][issues-url] for proposed features and reported bugs.

## Contributing

For a window-management bug, include your Windows build, the affected app, your monitor layout and scaling, and the steps to reproduce it.

To contribute code, fork the repository, create a feature branch, and open a pull request. Include the results of `cargo test --locked` and describe any window gestures you tested.

## License

Distributed under the [MIT License][license-url].

## Contact

[Swmarly](https://github.com/Swmarly) &middot; [TopSnap on GitHub](https://github.com/Swmarly/TopSnap) &middot; [Issue tracker][issues-url]

## Acknowledgments

- [Best-README-Template](https://github.com/othneildrew/Best-README-Template)
- [Shields.io](https://shields.io/)

<p align="right">(<a href="#readme-top">back to top</a>)</p>

[contributors-shield]: https://img.shields.io/github/contributors/Swmarly/TopSnap.svg?style=for-the-badge
[contributors-url]: https://github.com/Swmarly/TopSnap/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/Swmarly/TopSnap.svg?style=for-the-badge
[forks-url]: https://github.com/Swmarly/TopSnap/forks
[stars-shield]: https://img.shields.io/github/stars/Swmarly/TopSnap.svg?style=for-the-badge
[stars-url]: https://github.com/Swmarly/TopSnap/stargazers
[issues-shield]: https://img.shields.io/github/issues/Swmarly/TopSnap.svg?style=for-the-badge
[issues-url]: https://github.com/Swmarly/TopSnap/issues
[license-shield]: https://img.shields.io/github/license/Swmarly/TopSnap.svg?style=for-the-badge
[license-url]: https://github.com/Swmarly/TopSnap/blob/main/LICENSE
[setup-url]: https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Setup-x64.exe
[portable-url]: https://github.com/Swmarly/TopSnap/releases/latest/download/TopSnap-Portable-x64.zip
