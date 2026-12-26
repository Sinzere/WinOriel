# AGENTS.md

WinOriel 0.8.2 is a macOS-style dock and menu bar for Windows 11, written in Rust on plain Win32. One binary, no runtime. It hides the Windows taskbar while it runs.

This checkout is Ubuntu on WSL2. WSL compiles the exe. The process runs on the Windows desktop.

## Hard constraints

- Windows 11 x64 only. There is no Linux, macOS, or WSLg target. Do not add `#[cfg(target_os = "linux")]` or a Linux build.
- Releases use the GNU toolchain (`x86_64-pc-windows-gnu`) so the exe does not need Visual Studio or `vcruntime140.dll`. Keep that. `build.rs` embeds the manifest and `VERSIONINFO` itself on that target.
- Do not commit a repo `.cargo/config.toml`. A MinGW `linker` setting there breaks the Windows GNU toolchain and CI.
- One instance. The mutex is `WinOriel.Singleton`. A second launch exits immediately.
- While it runs, `HideTaskbar` (default on) hides Explorer's taskbar. Quit restores it. If the process is killed, the taskbar stays hidden until `winoriel.exe --restore`.
- Quit calls `TerminateProcess` after its own cleanup. Returning from `main` lets a graphics driver's `DLL_PROCESS_DETACH` spin and hold the mutex. Leave that exit path in place.
- Config is `%APPDATA%\WinOriel\config.json`, shared with the old C# build (same PascalCase keys). Unknown keys live in `Config.extra` and must survive a save.
- Under `cfg!(test)`, config and logs go to a temp dir `winoriel-test-<pid>`, so a test run does not overwrite a live config.
- No telemetry. Network is limited to the GitHub update check, optional Open-Meteo weather, and optional Anthropic usage when `ClaudeUsageOAuth` is on.

## 强制行为准则（必须遵守，违反任一条视为任务未完成）

### 事故复盘：修改输入法时弄乱应用列表胶囊图标

- 修改状态胶囊输入法指示器时，改动了共享的胶囊/状态槽位/帧缓存代码，但没有先重读 `docs/LESSONS.md` 并完整列出共享结构影响面。
- 实机验证时反复用调试/发布 exe 直接启动在真实桌面上，对着真实的 `%APPDATA%\WinOriel\config.json` 测试；启动流程触发了现有的 `sync_windows_taskbar_pins` / `persist`，把 `Pinned` 重排并写回配置（配置文件的创建/写入时间落在验证期间）。
- 验证时用盲坐标的合成鼠标点击状态胶囊和弹窗，没有把“非目标 UI 不得变化”当作硬性验收项；只检查状态胶囊截图，没有检查应用列表胶囊里每个图标的顺序、空白图标和 tooltip，最终出现空白/缺图标、`shell:AppsFolder\...` 原始路径 tooltip、顺序与预期不一致等回归。
- 根因不是某个单点 bug，而是流程失控：没有环境隔离、没有真实配置备份/还原、没有改动前后全量截图对比、没有检查共享代码对非目标胶囊的副作用。

### 1. 动手前

- 修改 Dock、胶囊、图标、窗口预览、菜单栏布局前，必须先读 `docs/LESSONS.md` 和本文件。
- 先执行 `git status` / `git diff` 确认基线，保留用户已有未提交改动；不得覆盖、回退或重排与本次任务无关的文件。
- 写下本次允许修改的文件清单和禁止改动的区域；列出共享结构影响面（`Item`、状态槽位枚举、`frame_key`、`Pinned`/`Recent` 配置、图标缓存、几何计算等）。
- 需求不明确时先停下来问用户，不自行假设行为。

### 2. 真实环境隔离（硬约束）

- 禁止把真实 `%APPDATA%\WinOriel\config.json` 当测试数据。任何会启动 WinOriel exe 的实机验证前，必须先备份 `config.json` 并记录 SHA-256；验证结束后逐字节比对并恢复原文件。
- 必须预期启动/退出路径的副作用：`sync_windows_taskbar_pins` 会重排并保存 `Pinned`，`Recent`、`seen.json` 也可能变化。验证时必须显式核对配置差异，任何非预期变化都要还原。
- 禁止用盲坐标的合成鼠标/键盘事件在真实桌面上乱点。实机交互验证只能用精确目标坐标，且必须避开应用列表胶囊的图标、拖拽区域、分隔条和右键菜单；不得点击/拖拽/升级/移除任何应用图标。
- 停止正在运行的 WinOriel 前，先正常退出或用 `--restore` 恢复任务栏；禁止把强制杀进程当作常规测试步骤。验证完成后恢复桌面、任务栏、鼠标位置和应用运行状态。

### 3. 改动隔离

- 只改任务目标区域。新增状态胶囊项目不得改变应用列表胶囊的 `items` 顺序、图标解析、缓存、命中、悬停或 `frame_key` 语义；共享代码改动必须有明确必要性。
- 不顺手重构共享枚举、布局、图标加载/缓存和配置迁移逻辑；新增枚举变体必须补全所有穷尽 `match`。
- 新增影响绘制的状态必须纳入 `frame_key`，并保持 `backdrop_gen` 始终是最后一项（`render_capsule` 依赖 `pop()`，经典模式依赖 `only_backdrop` 假设）。
- 修改胶囊几何、槽位顺序或宽度时，同步检查并测试：绘制、点击命中、悬停、飞窗锚点、自动隐藏、`fit_window`、`frame_key`、资源/状态胶囊宽度及窗口预留。
- 不通过修改用户配置来“修复”显示问题；配置加载/保存必须保留未知键，运行时显示与持久化分开。

### 4. 完成前验收（缺一不可）

1. `cargo test --locked --target x86_64-pc-windows-gnu` 全部通过。
2. `cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets` 不新增告警。
3. 实机验证必须做**改动前后截图对比**，逐一检查三块胶囊：应用列表胶囊（每个图标的顺序、图标、名称/tooltip、运行点、无空白槽位、无重复/错位、无 `shell:AppsFolder\` 原始路径）、资源胶囊、状态胶囊（含新增区域）。只测新功能不算验收。
4. 对比验证前后的 `%APPDATA%\WinOriel\config.json`，确认 `Pinned`、`Recent` 和所有未知键完全一致；若不一致，立即还原并在交付中说明原因。
5. 用 `git diff` / `git status` 复核只修改了目标文件，没有无关改动。

### 5. 禁止事项

- 禁止只凭单元测试或只截状态胶囊就宣称完成。
- 禁止在验证过程中改变应用列表胶囊的图标、顺序或配置。
- 禁止不备份、不核对、不恢复真实用户配置。
- 禁止用“重启/强杀再试”代替定位根因。
- 一旦发现误改了非目标区域或用户配置：立即停止后续改动，先恢复现场，再在最终回复中明确写出事故、影响范围和恢复结果。

## Build and run from WSL

Linux host toolchain, Windows target. Do not `rustup default stable-x86_64-pc-windows-gnu` inside Ubuntu.

```bash
sudo apt install -y gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
```

`~/.cargo/config.toml` (user config only):

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

```bash
cargo build --release --locked --target x86_64-pc-windows-gnu
./target/x86_64-pc-windows-gnu/release/winoriel.exe
```

WSL starts that exe on the Windows desktop. Copy it to `%LOCALAPPDATA%\Programs\WinOriel` before turning on **Open WinOriel at Login**. A `\\wsl$\` path is a poor login target.

On Windows itself the README's PowerShell steps apply: `rustup default stable-x86_64-pc-windows-gnu`, then `cargo build --release` and `.\target\release\winoriel.exe`.

`cargo test --locked --target x86_64-pc-windows-gnu` runs the test exe on Windows. Ignored tests need a live desktop, a second monitor, or real hardware. Logic tests still link Win32 because they live in the binary crate.

Other flags: `--settings` opens Settings, `--restart` waits for the previous process to drop the mutex (used by the updater).

## Architecture

`src/main.rs` is the only crate root. There is no `lib.rs`.

Window procedures only queue `Ev` values. `App::handle` drains that queue on one UI thread. While something is animating, the loop draws a frame and paces it with `DwmFlush`. When nothing is moving it sleeps in `GetMessageW`. Do not draw or call Win32 UI from a background thread. Background work (capture, badges, AI logs, updates, power) posts back onto this queue.

`App` owns the primary dock, secondary docks, the genie, the menu bar, and open flyouts.

`DockPosition` is `left`, `bottom`, or `right` (default `bottom`). The menu bar stays on top. A bottom dock is on the primary monitor, and on the others when `SecondaryDocks` is on. A left dock is only on the leftmost monitor, a right dock only on the rightmost (`display::home`). Along the edge is order, separators, drag, and magnification distance. Toward the screen is thickness and growth: left grows in +X, right in −X, bottom in −Y. Running dots stay on the screen-edge side. Context menus, the window fan, and the preview row open inward. The genie pours from the dock edge (`Pour::Left`, `Pour::Right`, `Pour::Down`).

Auto-hide slides the bitmap, not the window: bottom +Y, left −X, right +X. The glass-layer cache key must keep negative coordinates. Casting them with `as u32` collapses every position past the left edge to 0, and the plate stops while the icons keep sliding.

A side dock's wireless-battery tile is one square on the dock's own glass (`wireless::square`). The bottom dock keeps the wide chip. End padding on a vertical plate is the corner radius, so the last icon stays inside the cap.

Paint is software (`tiny-skia`) into layered windows, plus one shared Direct3D 11 device for live glass and the GPU genie. Live glass uses Windows.Graphics.Capture (`backdrop.rs`). The genie mesh is Direct3D 11 + DirectComposition (`genie_gpu.rs`).

## Where to change things

| Area | Files |
| --- | --- |
| Dock, magnification, pins, trash, AppBar | `src/dock.rs` |
| Menu bar, app menus, login Run key | `src/menubar.rs` |
| Flyout shell | `src/flyout.rs` |
| Control Center, Wi-Fi, battery, calendar, tray, AI, widgets | `src/fly_cc.rs`, `fly_wifi.rs`, `fly_battery.rs`, `fly_cal.rs`, `fly_tray.rs`, `fly_ai.rs`, `fly_widgets.rs` |
| Settings window | `src/fly_settings.rs` (`Change` is applied on the UI thread) |
| Genie | `src/genie.rs`, `src/genie_gpu.rs` |
| Live glass | `src/backdrop.rs` |
| Icons, layered windows, squircle tiles | `src/gfx.rs`, `src/tile.rs` |
| Launch, windows, `.lnk`, AppsFolder | `src/shell.rs` |
| Hide and restore the Explorer taskbar | `src/taskbar.rs` |
| Config load/save | `src/config.rs` |
| Monitors and DPI | `src/display.rs` |
| Alt+Tab, Alt+`, Win key | `src/switcher.rs`, `src/winkey.rs` |
| Window fan and live preview row | `src/fan.rs`, `src/picker.rs` |
| Capsule taskbar style and resource/status capsules | `src/capsule.rs`, `src/system_stats.rs`, `src/dock.rs` |
| Capsule self-drawn Windows 11–styled flyouts | `src/fly_win.rs` (`WinQuickSettings`, `WinNotificationCenter`), `new_win()` on `src/fly_tray.rs` and `src/fly_layout.rs` |
| Apps window, Launchpad, Spotlight | `src/apps.rs`, `src/launchpad.rs`, `src/spotlight.rs` |
| Desktop widgets | `src/widgets.rs`, `src/widget_cfg.rs`, `src/widget_data.rs` |
| Power, radios, volume, Bluetooth batteries | `src/power.rs`, `src/sysctl.rs`, `src/wireless.rs` |
| Unread badges (`winsqlite3.dll`) | `src/badges.rs` |
| Strings | `src/i18n.rs` |
| Self-update | `src/update.rs` |
| UI-thread watchdog | `src/hang.rs` |

## Lessons from previous changes

Before changing the Dock, capsules, window previews or the menu-bar-in-capsule layout, read `docs/LESSONS.md` (implicit coupling, synthetic items, fan/picker startup, geometry, frame cache and config migration pitfalls from the capsule taskbar work).

## Adding a setting

1. Add the field on `Config` in `src/config.rs`, with a default in `from_value` and a PascalCase key in `to_value`.
2. Clamp numbers to the ranges next to `ICON_SIZE` / `MAGNIFY` / the other consts.
3. Surface it in `src/fly_settings.rs` and handle the new `Change` in `App::handle`.
4. Add the English string to `src/i18n.rs` for `id` and `zh`. `t("English")` looks the string up; English is the key, and a missing translation falls back to English.
5. Note it under `## [Unreleased]` in `CHANGELOG.md`. A release tag must match `version` in `Cargo.toml`. The release workflow refuses a tag whose section is missing.

Do not drop unknown JSON keys. `extra` is how an older build avoids wiping settings written by a newer one.

## Adding UI copy

User-visible text goes through `i18n::t` or `i18n::fmt`. Languages are `auto`, `en`, `id`, and `zh-CN`. Add the Indonesian and Chinese entries in the same change as the English string.

## Tests

`#[cfg(test)]` modules sit inside the binary. `tests/fixtures/icon-sizes.ico` is the only fixture. Prefer a pure test next to the logic you changed. Mark a test `#[ignore]` when it needs a live desktop, a second monitor, Wi-Fi, or real Claude/Codex logs, and say why.

## Style

Match the file you are editing. Module docs are short `//!` comments that say what the file does. Comments explain a Win32 constraint or a bug that already happened, not the next line of code. Keep changes local to the feature. The release profile is `opt-level = 3`, LTO, `panic = "abort"`, `strip = true`.
