# Changelog

All notable changes to WinOriel are listed here, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).
Each release on GitHub uses its section from this file as its notes.

## [Unreleased]

### Added

- Capsule popups now share the active capsule plate style: status capsule flyouts (Quick Settings, Notification
  Center, tray overflow, keyboard layout, Wi-Fi) and app-icon right-click menus are equal in width to and aligned
  with their capsule, joined as one bubble with rounded top corners and no seam at the connection. Glass mode
  samples the same live frosted backdrop continuously across popup and capsule; text and highlights adapt between
  light and dark ink on light backgrounds. The app capsule context menu is non-modal, so hover magnification and
  capsule animations keep running while it is open; right-clicking the app capsule again closes it, and open popups
  follow their capsule's width and position as it moves, resizes or changes scale.

- Settings → Dock now has a **Capsule size** slider in capsule mode (`CapsuleScale`, 75%–150%, default 100%), scaling all
  three capsules — height, app icons, status/resource icons and text, spacing and hover pills — together. The classic
  Size slider (`IconSize`) is unchanged for classic dock mode.
- **Show Desktop** button in the far-right slot of the status capsule, after the clock/date, drawn as a white ring icon;
  clicking toggles Windows' native Show Desktop (`Win+D` behaviour, second click restores window order).
- Settings → General now has an **Open WinOriel at Login** switch backed by the Windows `HKCU\...\Run` key; it reflects
  and clears Task Manager's Startup apps disabled mark and stays independent of `config.json`.

- Capsule app capsule now uses `Config.Pinned` as its single pin source: native Windows taskbar pins are imported once
  (existing `Pinned` order kept first, new native pins appended, duplicate app identities merged) and never overwrite
  the list afterwards. Drag to reorder within the pinned apps, drag an unpinned app icon into the pinned area or drop a
  `.lnk`/`.exe` onto the app capsule to pin, and drag a pinned icon out of the capsule to unpin. Capsule right-click
  menu now offers **Pin to Taskbar** / **Unpin from Taskbar** using the exact same logic.
- Settings gains a dedicated **Style** page for capsule plates: seven preset combinations (**Classic Black**,
  **Graphite**, **Deep Blue**, **Night Purple**, **Clear Glass**, **Cream Frost**, **Mist Glass**), a **Glass background**
  switch (frosted live backdrop) vs solid fill, colour swatches with a custom colour picker, and an opacity slider
  (solid mode) or colour strength slider (glass mode). Text and vector status icons switch between white and dark
  automatically to stay readable on light backgrounds.

### Changed

- The capsule taskbar is now the only dock style: legacy `DockStyle` values (`"classic"`) load as `"capsule"`, and
  classic-only settings (Dock style, classic size, Downloads stack / wireless battery dock tiles, icon tiles, dock
  glass tint, top menu bar switch) are removed from Settings. Status capsule switches (battery percentage, tray
  icons, AI usage) remain available regardless of the legacy `MenuBar` setting.

### Fixed

- Tray overflow (`^`) no longer shows Explorer / shell system icons such as the speaker (volume), network, battery or
  stray `explorer.exe` icons. Shell hosts are skipped when rebroadcasting `TaskbarCreated` and filtered on arrival,
  while third-party and regular app notification icons remain listed.
- Settings persistence is hardened across restarts: `config.json` is never replaced with defaults when an existing
  file is momentarily locked or unreadable (retried on load, last-good `.bak` fallback, atomic rename retries); saves
  merge only changed keys onto the current disk contents; external edits to `config.json` are detected on the primary
  dock's refresh tick and applied live without being overwritten by stale in-memory state.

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
