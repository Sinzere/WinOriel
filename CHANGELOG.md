# Changelog

All notable changes to WinOriel are listed here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).
Each release on GitHub uses its section from this file as its notes.

## [Unreleased]

## [0.0.1] - 2026-12-26

First standalone release of WinOriel, a single-file Windows 11 x64 taskbar and dock written in Rust on Win32.

### Added

- **Capsule taskbar** (default, `DockStyle: "capsule"`): three slim floating capsules (38 DIP height, 22 DIP app icons)
  with smooth width and position easing when content changes length and click targets that follow the displayed icons:
  - an app capsule with a Windows 11 Start button, hover magnification, running dots and live window previews;
  - a resource capsule showing CPU and memory usage;
  - a device status capsule with the tray chevron, Chinese/English IME mode toggle, keyboard layout/IME icon, optional
    AI usage meter, battery, Wi-Fi, Apps, Search, Settings gear and clock.
- **Self-drawn Windows 11–styled status panels** for capsule mode, opened instantly above the clicked slot without
  UI Automation or touching Explorer's taskbar (they work cleanly while the native taskbar is hidden):
  - Wi-Fi and battery slots open Quick Settings with toggle tiles, brightness and volume sliders and settings shortcuts;
  - the clock slot opens Notification Center with system toast cards above a month calendar;
  - the `^` slot opens a compact tray overflow grid with hover-name tooltips and forwarded app clicks/menus;
  - the keyboard layout/IME icon opens an input switcher with the exact active profile highlighted;
  - the gear button opens and closes WinOriel's own Settings window.
- IME indicator support: third-party IME icons, stable mode/layout sampling, and a small cross placeholder when
  Chinese/English conversion mode is temporarily unavailable so the capsule length stays constant.
- Capsule mode mirrors apps pinned to the Windows taskbar on startup (de-duplicated and resolved through the shell).
- **Classic dock** (`DockStyle: "classic"`) with a macOS-style dock, optional top menu bar and the classic flyouts
  (Control Center, Wi-Fi, battery, calendar and tray).
- Launchpad / Apps window, Spotlight (`Alt+Space`), Alt+Tab switcher, window fan / live preview row and desktop widgets.
- Single self-contained GNU-toolchain executable with embedded manifest and VERSIONINFO; config at
  `%APPDATA%\WinOriel\config.json`; hides Explorer's taskbar while running and restores it on quit (`winoriel.exe
  --restore` after an unexpected kill).
