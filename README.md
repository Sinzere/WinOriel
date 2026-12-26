# WinOriel

**A macOS-style dock, capsule taskbar and menu bar for Windows 11.**

> **Source / 来源：** WinOriel originates from and is a modification of [MacDock](https://github.com/GodrezJr2/MacDock), originally created by [Jayson Christopher Lim (@GodrezJr2)](https://github.com/GodrezJr2).  
> WinOriel 项目源自 [MacDock](https://github.com/GodrezJr2/MacDock)，是在 MacDock 的基础上修改而来的版本。

WinOriel is built in Rust on plain Win32. It replaces the Windows taskbar while it runs and restores it when you quit. No Windhawk, no Explorer patching, no runtime to install.

## Features

### Two dock styles

- **Capsule taskbar** (default, `DockStyle: "capsule"`): three compact floating capsules (38 DIP tall, 22 DIP icons) along the bottom of the screen:
  - an app icon capsule with a Windows 11 Start button, hover magnification and live window previews;
  - a resource capsule showing CPU and memory usage;
  - a device status capsule with the tray chevron `^`, IME Chinese/English toggle, keyboard layout/IME icon, optional AI usage, battery, Wi-Fi, Apps, Search, a Settings gear and the clock.

  The top menu bar is hidden in this mode, and status flyouts open upward from the clicked slot. On startup, capsule mode mirrors the apps pinned to the original Windows taskbar; WinOriel-only pins are kept and duplicates are merged. When metrics or the clock change text length, capsule widths and item positions ease smoothly to their new values and hit-testing follows the displayed positions, so clicks do not land on a neighbouring icon.

  **Capsule status flyouts are self-drawn, styled after Windows 11's native panels** (they never call UI Automation or reposition Explorer's taskbar, so they stay instant even while the native taskbar is hidden):
  - Wi-Fi and battery slots open a self-drawn **Quick Settings** card: Wi-Fi (with a chevron to the real Wi-Fi network list), Bluetooth, Dark Mode, Power Mode and Display Settings tiles, brightness and volume sliders, plus battery and Windows Settings footer buttons. Wi-Fi, battery and Windows Settings tiles open their matching `ms-settings:` pages. Clicking the same slot again closes the panel.
  - The clock slot opens a self-drawn **Notification Center**: system toast notification cards with app icon, text and time on top, and a month calendar with today highlight and date/time settings below.
  - The `^` tray chevron opens a compact tray icon grid with hover-name tooltips; clicking icons forwards left/right clicks to the owning app.
  - The keyboard layout/IME icon opens a compact input switcher listing enabled profiles with the exact active profile highlighted and a Language Settings shortcut. The Chinese/English mode button switches directly without opening a panel, and shows a small cross instead of disappearing when conversion mode is temporarily unavailable (for example while a system panel owns foreground).
  - The **gear button** opens WinOriel's own Settings window, and clicking it again closes Settings.
- **Classic dock** (`DockStyle: "classic"`): a macOS-style dock that can sit at the bottom, left or right edge of the screen:
  - pointer-following magnification, genie minimize and restore, launch and attention bounce;
  - running dots, hover labels and red unread badges;
  - drag to reorder, drag out to remove, right-click menus for windows, Keep in Dock, Show in Explorer and Quit;
  - squircle icon tiles, custom icon images, auto-hide and edge-aware shrinking;
  - file drops on app icons to open with that app, or on the Trash to recycle;
  - recent apps, a Downloads stack, and a wireless-battery tile;
  - live Liquid Glass that shows the windows behind the plate, with optional tint colors.

### Menu bar and system flyouts

Used in classic dock mode (capsule taskbar mode hides the top menu bar and uses the self-drawn panels above):

- App menus for the window in front (**File / Edit / View / Window / Help**) that send real shortcuts to that app.
- System menu with dock visibility, quit, settings and update checks.
- Battery flyout with charge, wear, cycles and power draw breakdown: CPU package power from Windows' energy meter, NVIDIA GPU power from NVML, and the rest.
- Control Center with Wi-Fi and Bluetooth radios, Dark Mode, Windows power mode, brightness, volume and now-playing media.
- Wi-Fi scanning and joining, notification-area icons behind the `^` tray item, and a calendar/clock flyout.
- AI usage for Claude Code and Codex, read from local logs, with optional Anthropic usage limits through Claude Code's existing login.

### Apps, search and windows

- **Apps window** (default) or full-screen Launchpad, with search, categories, recent apps and every installed app.
- **Spotlight**: press `Alt+Space` (or optionally the Windows key) for a glass search capsule with apps first and then web search.
- **Alt+Tab** in one-icon-per-app style, most recent first, with `Esc` cancel, `Q` quit, `H` minimize and quick-tap switching to the previous app.
- `Alt+\`` cycles through the windows of the app in front while the app switcher is enabled.
- **Window fan or preview row** on hover: cards above a bottom dock, beside a side dock, or live previews with titles and close buttons.
- Multiple windows of one app: middle click or Shift+click for a new window; an app menu with New Window, Show All Windows, Minimize All and Close All Windows; optional per-window dots and click-to-cycle windows.
- **Desktop widgets**: analog clock, date, battery ring and CPU / memory / disk bars at the top right of the desktop, on frosted glass made from the wallpaper.

### Settings

- Floating settings window with options for dock style and position, animations, magnification, auto-hide, glass, widgets, Alt+Tab, AI usage, language and more.
- Interface languages: English, Indonesian and Simplified Chinese, or follow Windows automatically.
- Changes apply immediately where possible; restart-only options say so in the window.

### Stays out of the way

- Dock and menu bar reserve screen space as proper AppBars, so maximized windows stop at them.
- Exclusive full-screen games hide both, put the render loop to sleep and remove the mouse hook.
- With `FullscreenReveal`, resting the pointer on the dock's screen edge brings it up over a full-screen window.
- With `MenuBarFullscreen`, the menu bar stays visible over full-screen windows.
- Nothing redraws unless something is moving or changing.
- Optional seasonal touches (snow and festive dots) in December, or forced on/off in settings.

## Install

**Download:** grab `winoriel.exe` from the [latest release](https://github.com/Sinzere/WinOriel/releases/latest) and run it. Windows 11 x64 only; nothing else to install.

**Build from source on Windows:** you need Windows 11 and Rust from [rustup.rs](https://rustup.rs).

1. Switch to the GNU toolchain so Visual Studio Build Tools are not required:
   ```powershell
   rustup default stable-x86_64-pc-windows-gnu
   ```
2. Open a new terminal, then build and run:
   ```powershell
   git clone https://github.com/Sinzere/WinOriel.git
   cd WinOriel
   cargo build --release
   .\target\release\winoriel.exe
   ```

The first build takes a few minutes while dependencies compile. The result is a single self-contained exe with no runtime to install.

**Build from Ubuntu on WSL:** the checkout can live in WSL2 while WinOriel runs on the Windows desktop.

1. Install the MinGW linker and Rust, then add the Windows target:
   ```bash
   sudo apt update
   sudo apt install -y gcc-mingw-w64-x86-64
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   . "$HOME/.cargo/env"
   rustup target add x86_64-pc-windows-gnu
   ```
2. Point Cargo at that linker in `~/.cargo/config.toml` (your user config, not this repository):
   ```toml
   [target.x86_64-pc-windows-gnu]
   linker = "x86_64-w64-mingw32-gcc"
   ```
3. Build and start the exe:
   ```bash
   cargo build --release --locked --target x86_64-pc-windows-gnu
   ./target/x86_64-pc-windows-gnu/release/winoriel.exe
   ```

Copy the exe to a normal Windows folder such as `%LOCALAPPDATA%\Programs\WinOriel` if you turn on **Open WinOriel at Login**; a `\\wsl$\` path is a poor login target.

```bash
dest="$(wslpath "$(cmd.exe /c 'echo %LOCALAPPDATA%' | tr -d '\r')")/Programs/WinOriel"
mkdir -p "$dest"
cp target/x86_64-pc-windows-gnu/release/winoriel.exe "$dest/"
"$dest/winoriel.exe"
```

Run the test suite with:

```bash
cargo test --locked --target x86_64-pc-windows-gnu
```

Many tests are logic-only; the ignored ones need a live Windows desktop.

## Usage

WinOriel hides the Windows taskbar while it runs and restores it when you quit.

- **Quit:** use WinOriel's system menu or Settings.
- **If it was killed** and the taskbar is still hidden: `winoriel.exe --restore`
- **Open Settings directly:** `winoriel.exe --settings`
- **Start with Windows:** turn on **Open WinOriel at Login** in Settings. The login entry points at the running exe path, so copy `winoriel.exe` to a stable folder such as `%LOCALAPPDATA%\Programs\WinOriel` first and run it from there.
- **Uninstall:** quit WinOriel (the taskbar comes back), turn off **Open WinOriel at Login** first if enabled, then delete `winoriel.exe` and the `%APPDATA%\WinOriel` folder. It installs no services, drivers or registry keys beyond the optional login entry.

## Configure

Settings live in `%APPDATA%\WinOriel\config.json`, created on first run. Most options are also available in the Settings window.

| Key | Default | What it does |
| --- | --- | --- |
| `Pinned` | Explorer, Apps, Chrome, Outlook, Terminal, VS Code, Discord, Settings | Dock items: `shell:AppsFolder\<AppID>`, a `.lnk`, an `.exe`, a folder, or `winoriel:apps` for the Apps item |
| `DockStyle` | `"capsule"` | `"capsule"` (compact capsule taskbar) or `"classic"` (macOS-style dock); applies without restarting |
| `DockPosition` | `"bottom"` | Classic dock edge: `"left"`, `"bottom"` or `"right"` |
| `DockGap` | `0` | Gap between the dock and the screen edge, in DIPs |
| `IconSize` | `52` | Icon size at rest, in pixels |
| `Magnify` | `1.75` | Size of the icon under the pointer relative to rest |
| `AutoHide` | `false` | Slide the dock away until the pointer touches its screen edge |
| `Genie` | `true` | Genie minimize and restore animation |
| `IconTiles` | `true` | Put every icon on a squircle tile |
| `Badges` | `true` | Red unread badges from window titles and Action Center toasts |
| `MenuBar` | `true` | Show the top menu bar in classic mode |
| `TrayIcons` | `true` | Host notification-area icons behind the `^` item |
| `HideTaskbar` | `true` | Hide the Windows taskbar while WinOriel runs |
| `DesktopWidgets` | `true` | Clock, date, battery and system widgets on the desktop |
| `DownloadsStack` | `true` | Downloads folder item next to the Trash |
| `DockBatteries` | `true` | Wireless battery charge tile in the dock |
| `ShowRecents` | `true` | The last 3 apps you quit, after a divider |
| `SecondaryDocks` | `true` | Bottom dock on every monitor; left/right docks stay on their outer monitor |
| `LaunchpadStyle` | `"apps"` | What the Apps icon opens: `"apps"` (Apps window) or `"classic"` (full-screen Launchpad) |
| `AppSwitcher` | `true` | macOS-style Alt+Tab; off restores the Windows switcher |
| `SwitcherPerWindow` | `false` | List each window separately in Alt+Tab instead of one icon per app |
| `AltBacktick` | `true` | `Alt+\`` cycles the windows of the app in front |
| `FullscreenReveal` | `false` | Resting on the dock's screen edge brings it up over a full-screen app |
| `MenuBarFullscreen` | `false` | Keep the menu bar visible over full-screen windows |
| `WindowFan` | `true` | Show window previews when hovering a running app |
| `WindowPreview` | `"fan"` | `"fan"` (hand of cards) or `"picker"` (row of live previews) |
| `WindowDots` | `false` | One running dot per window, up to three |
| `ClickCycles` | `false` | Clicking the icon of the app in front goes to its next window |
| `LiveGlass` | `true` | Live window capture for the dock's glass; off uses the wallpaper only |
| `DockTint` | `"none"` | Glass tint: `"none"`, `"auto"`, `"dark"`, `"light"` or `"color"` |
| `Language` | `"auto"` | Interface language: `"auto"`, `"en"`, `"id"` or `"zh-CN"` |
| `AiUsage` | `true` | Claude Code / Codex usage item (shown once either has logs) |
| `ClaudeUsageOAuth` | `false` | Read Claude's real 5-hour / weekly limits with Claude Code's login |
| `ClaudeLimit5h` | `null` | Tokens per 5-hour Claude block that count as 100%, for a local estimate |
| `UpdateCheck` | `true` | Check GitHub for a newer release at start and every 6 hours |
| `IconOverrides` | `{}` | Item to image or exe used as its icon (right-click Change Icon) |

A crash writes `%APPDATA%\WinOriel\panic.log` and still puts the taskbar back.

## How it works

<details>
<summary><b>Liquid Glass without a blur API</b></summary>

Windows ignores window regions for layered windows, so accent blur behind a rounded plate can show up as a black or grey square. WinOriel draws the glass itself: the windows under the plate are captured live with Windows Graphics Capture, with the wallpaper where there is none. The plate shows them nearly sharp, bent inward near the rim like a lens, with a light edge on top. Captures repaint at most 30 times a second.

</details>

<details>
<summary><b>A genie with no flash</b></summary>

For a title-bar minimize, a low-level mouse hook sees the press on the minimize button and WinOriel pre-draws the first frame from a fresh snapshot; on release the overlay is shown from the hook itself, so the animation is already up when the window disappears. The mesh is drawn into a DirectComposition swap chain, and animation time comes from DWM's vblank clock rather than when the frame happened to run, so frames stay evenly paced. Snapshots of minimized windows are saved to disk, so windows minimized before a restart still animate on restore.

</details>

<details>
<summary><b>Unread badges</b></summary>

The taskbar keeps app badges to itself, so the count is the larger of a `(N)` prefix in the window title and the Action Center toasts that arrived since you last had the app in front, read from the notification database through the system's own `winsqlite3.dll`.

</details>

<details>
<summary><b>Battery power on a laptop that does not report it</b></summary>

The battery driver only knows the battery side. On battery its discharge rate is the whole system's draw; on the adapter nothing measures the input. WinOriel reads CPU package energy through Windows' Energy Meter Interface and GPU power through NVML, and learns the rest (screen, RAM, SSD, fans) while unplugged. Sensors are read off the UI thread, and a sleeping NVIDIA GPU is left asleep instead of being woken every second.

</details>

## Known limits

- Windows 11 x64 only. Other setups may show rough edges.
- The menu bar lives on the primary monitor. A bottom dock appears on other monitors when `SecondaryDocks` is on; a left dock is only on the leftmost monitor and a right dock only on the rightmost.
- While the `^` tray flyout is open, a WinUI 3 app started at that moment can fail to start, because the tray host registers its own `Shell_TrayWnd`. The host only runs while that flyout is open.
- GPU power needs an NVIDIA GPU; without one the breakdown shows CPU and the rest.
- Live glass relies on Windows Graphics Capture; disable `LiveGlass` if a driver has trouble with it.

## Privacy

WinOriel has no telemetry and no account. It only goes online for these, each of which can be turned off in `%APPDATA%\WinOriel\config.json`:

- **Update check** (`UpdateCheck`, on by default): asks `api.github.com` for the latest WinOriel release at start and every 6 hours. Nothing is downloaded or installed unless you click **Update Available**.
- **Weather widget** (only when you add one): sends the city you typed to `open-meteo.com` for its forecast.
- **Claude limits** (`ClaudeUsageOAuth`, off by default): asks `api.anthropic.com` for your own Claude Code usage, with Claude Code's existing login on this PC.

The AI usage meter, battery, Wi-Fi and every other reading stay on your machine.

## Origin

WinOriel is based on [MacDock](https://github.com/GodrezJr2/MacDock), a macOS-style dock and menu bar for Windows 11 created by [Jayson Christopher Lim (@GodrezJr2)](https://github.com/GodrezJr2).

- Original project: [MacDock](https://github.com/GodrezJr2/MacDock)
- Original copyright: `Copyright (c) 2026 Jayson Christopher Lim`
- License: MIT. The original copyright notice and permission notice are preserved unchanged in [LICENSE](LICENSE).
