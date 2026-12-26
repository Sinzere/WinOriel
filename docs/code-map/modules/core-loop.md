# 模块卡片：核心入口与运行时

> 来源：`src/main.rs`, `src/hang.rs`, `src/taskbar.rs`, `src/display.rs`；配套图 `diagrams/event-loop-sequence.mmd`、`core-classes.mmd`。

```mermaid
flowchart LR
  main[main.rs<br/>App/Ev/main loop] --> Dock[dock.rs]
  main --> MenuBar[menubar.rs]
  main --> Flyout[flyout.rs]
  main --> Settings[fly_settings.rs]
  main --> Genie[genie.rs]
  main --> Taskbar[taskbar.rs]
  main --> Display[display.rs]
  main --> Hang[hang.rs]
  main --> Config[config.rs]
  main --> I18n[i18n.rs]
  main --> Widgets[widgets.rs]
  main --> Switcher[switcher.rs]
  main --> Fan[fan.rs]
  main --> Picker[picker.rs]
  main --> Update[update.rs]
  main --> AI[ai_usage.rs]
  main --> SysStats[system_stats.rs]
  main --> FlyLayout[fly_layout.rs]
  Hang -.->|backdrop 注册 worker| Backdrop[backdrop.rs]
  Display -.->|dock_monitor| Config
  Taskbar -.->|explorer/tray 身份| Tray[tray.rs]
```

## `src/main.rs`

- **职责**：唯一 crate 根；声明 47 个子模块（`src/main.rs:9-55`）；定义 `Ev`（71-83）、线程本地 `EVENTS` 与 `push`（85-106）、`App`（135-153）、`App::act`/`update_fullscreen`/`toggle_flyout_at`/`on_settings`/`reconcile_displays`/`sync_config`/`handle`（165-721）、窗口枚举/全屏判定/热键注册（793-897）、`restart`/`low_integrity`（764-791）、`main`（899-1119）。
- **关键符号**：`Ev` 71、`push` 104、`ensure_no_activate` 109、`App` 135、`on_settings` 422、`reconcile_displays` 537、`sync_config` 563、`handle` 585、`restart` 765、`main` 899。
- **直接依赖（语义分发）**：`dock`、`config`、`display`、`dropfiles`、`taskbar`、`genie`、`menubar`、`flyout`、`fly_settings`、`fly_widgets`、`i18n`、`gfx`（字体）、`ai_usage`、`widgets`、`switcher`、`fan`、`picker`、`winkey`、`snow`、`update`、`hang`、`shell`、`system_stats`、`fly_*`（通过 `toggle_flyout_at` 构造，含 `fly_ai`/`fly_battery`/`fly_cc`/`fly_cal`/`fly_tray`/`fly_wifi`/`fly_layout`）、`apps`/`launchpad`/`spotlight`。
- **被依赖**：根入口；`winkey.rs` 通过 `crate::push`/`Ev` 回主线程。
- **共享状态/风险**：单实例互斥量、`EVENTS` thread-local 队列、`App` 全局状态、关闭时的 `TerminateProcess`、panic hook 恢复任务栏、启动时 `sync_windows_taskbar_pins` 写配置（`963-965`）；任何 worker 若直接 `push` 会写错线程本地队列。
- **测试**：1 个 ignored 多屏测试（`729-761`，需扩展显示器）；主循环/窗口过程/退出无自动化测试。
- **必读**：退出路径原因注释 `1103-1108`；启动顺序 `899-1022`；停止/重启/任务栏恢复见 `README.md:117-125`。

## `src/hang.rs`

- **职责**：UI 卡死看门狗。worker 每秒 ping 主窗口 `WM_NULL`，2 秒未响应则暂停 UI 线程采样栈（含其他登记线程），写 `%APPDATA%\WinOriel\hang.log`（`src/hang.rs:1-5,43-69,124-152`）。
- **关键符号**：阶段常量 `IDLE..FLUSH` 23-28、`mark` 36-40、`watch` 43-70、`sample` 76-107、`module_of` 109-122、`write_report` 124-152、`THREADS`/`register` 155-166、`report_threads` 192-202、`append` 204-210。
- **直接依赖**：`config::dir`（写日志路径）；被 `backdrop.rs` 引用（3 处）注册 worker；`main.rs` 调 `hang::watch`/`hang::mark`。
- **共享状态/风险**：会 `SuspendThread` UI 线程（诊断）；日志最后保留约 60k 字符；无测试。
- **改动提示**：新增可能被 UI 等待的 worker 要 `hang::register`（`157-166`）；不要在主循环高频调用重分配函数以免影响 breadcrumb。

## `src/taskbar.rs`

- **职责**：隐藏/恢复 Explorer 任务栏，保持原始 AppBar 状态；验证 `Shell_TrayWnd`/`Shell_SecondaryTrayWnd` 属于窗口 shell 所有者进程；事件钩子阻止 Explorer 重新显示（`src/taskbar.rs:1-31,33-61`）。
- **关键符号**：`is_bar` 26-31、`on_show` 35-39、`watch` 41-51、`unwatch` 53-61、`shell_identity` 63-76、`main_bar` 78-93、`explorer_taskbar` 96、`explorer_pid` 101、`appbar_message` 107-114（仅允许 Explorer 或已验证 tray host 作为 receiver）、`bars` 116-132、`hide` 138-159、`keep_hidden` 162-166、`restore` 169-181。
- **直接依赖**：`tray::owns_window`（`taskbar.rs:112`）；被 `main.rs`、`dock.rs`（AppBar/refresh）、`menubar.rs`、`tray.rs` 使用。
- **共享状态/风险**：`thread_local! HIDDEN/ORIGINAL/WATCH`（16-21）；`ShowWindowAsync` 避免 Explorer 卡住 dock；恢复必须 `--restore` 兜底；进程被强杀后任务栏可能保持隐藏。无测试，必须实机验证。
- **改动提示**：任何对 `hide`/`restore` 或 AppBar 消息的改动都要验证正常退出 + `--restore` + Explorer 重启/全屏切换（`src/main.rs:598-613,1100`）。

## `src/display.rs`

- **职责**：物理显示器坐标、每屏 DPI（`GetDpiForMonitor`）、枚举显示器；决定 bottom dock 在主屏、left/right dock 在最外屏（`src/display.rs:1-13,72-104`）。
- **关键符号**：`Display` 7-13、`read` 16-24、`primary` 26-31、`dimensions` 33-35、`bottom/left/right_strip` 37-41、`at_*` 43-56、`cursor_work_area` 60-70、`secondary` 72-74、`all` 76-84、`dock_monitor` 88-90、`home` 93-104。
- **直接依赖**：`config::DockEdge`（89-102）；被 `main.rs`、`dock.rs`、`gfx.rs`、`apps.rs` 使用。
- **共享状态/风险**：DPI/负坐标（左侧副屏）容易出错；`Display::rect` 用物理像素，DIP 换算由 `dimensions()` 处理。
- **测试**：2 个纯逻辑测试 `secondary_above_left_with_mixed_dpi`（110-123）、`a_side_dock_sits_on_the_outer_monitor_and_the_bottom_one_stays_on_the_primary`（129-143）。
