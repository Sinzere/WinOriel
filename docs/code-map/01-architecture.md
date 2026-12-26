# 01 架构与运行骨架

> 配套图：`diagrams/system-context.mmd`、`diagrams/module-dependency.mmd`、`diagrams/event-loop-sequence.mmd`

## 1. 项目定位与入口

- **单一 binary crate**：`Cargo.toml` 包名 `winoriel`、版本 `0.0.1`、Rust 2021；入口只有 `src/main.rs`，无 `lib.rs`（`Cargo.toml:1-7`，`src/main.rs:1-55`）。
- **GUI 子系统**：`#![windows_subsystem = "windows"]`，无控制台；panic 日志写到配置目录 `panic.log`（`src/main.rs:5,906-913`）。
- **平台硬约束**：Windows 11 x64；发布用 GNU target，避免依赖 MSVC runtime（`README.md:61-115`，`.github/workflows/release.yml:28-33`）。
- **直接依赖**：
  - 运行时：`tiny-skia`（软件绘制）、`serde_json`、`windows-core`、`windows`（大量 Win32/WinRT feature）（`Cargo.toml:9-89`）。
  - 构建：`embed-manifest`（`Cargo.toml:98-99`）。
  - 运行期动态 DLL：`winsqlite3.dll`（`src/badges.rs:49-69`）、`nvml.dll`（`src/power.rs:268-293`）。
- **编译资源**：GNU target 下 `build.rs` 自行生成 COFF `.rsrc`，嵌入 PerMonitorV2 manifest 与 `VERSIONINFO`；其他 target 回退 `embed_manifest`（`build.rs:17-34,68-101`）。
- **Release profile**：`opt-level=3`、LTO、`codegen-units=1`、`panic=abort`、`strip`（`Cargo.toml:91-96`）。

## 2. 启动 / 运行 / 退出顺序

### 2.1 启动（`src/main.rs:899-1022`）

1. `--restore` 快速路径：恢复 Explorer 任务栏与系统动画后直接返回，不创建窗口（`src/main.rs:900-905`，`src/taskbar.rs:168-181`）。
2. 安装 panic hook：创建配置目录、捕获 backtrace 写 `panic.log`、恢复任务栏（`src/main.rs:906-913`）。
3. 单实例互斥量 `WinOriel.Singleton`：`--restart` 时最多尝试 200 次 × 100ms；以 `WaitForSingleObject(0)` 判定拥有权，`WAIT_ABANDONED` 也算可接管（`src/main.rs:914-939`）。
4. `menubar::heal_login()` 修复登录启动项；`Config::load()`；`i18n::set`；`gfx::set_interface_font`（`src/main.rs:940-943`）。
5. 低完整性检查，弹出提示说明无法保留工作区或写配置（`src/main.rs:944-957`）。
6. Per-monitor DPI awareness V2、COM STA、OLE 初始化（拖放需要）（`src/main.rs:958-962`）。
7. 若 `DockStyle=="capsule"` 且 `sync_windows_taskbar_pins()` 返回有变化，立即 `cfg.save()`（`src/main.rs:963-965`；`src/config.rs:537-548`）。
8. 可选隐藏任务栏（`HideTaskbar`）（`src/main.rs:966-968`，`src/taskbar.rs:138-159`）。
9. 创建主 dock 窗口、注册 OLE 拖放；按配置创建 Genie、可选 MenuBar；启动 AI usage（`src/main.rs:969-982`）。
10. 记录 `started = [menu_bar, desktop_widgets, app_switcher, claude_usage_oauth]` 供设置窗口提示“需重启”（`src/main.rs:983-986`）。
11. 创建 `App`，应用 genie 时长；经典 Launchpad 预热 backdrop；先启动菜单栏占顶栏、再启动主 dock、`reconcile_displays()` 创建副屏 dock；然后启动桌面组件、Alt+Tab、fan、picker、Win 键、雪、更新清理/检查、hang watchdog、`--settings` 面板、genie（`src/main.rs:986-1018`）。
12. 注册全局 WinEventHook：`FOREGROUND`、`MOVESIZEEND`、`MINIMIZESTART`（`src/main.rs:1019-1022`）。

### 2.2 主循环（`src/main.rs:1024-1087`）

- 空闲判定 `App::awake()`：主 dock awake、任一副屏 dock awake、genie busy、flyout 或 Settings 窗口 animating（`src/main.rs:156-162,1028-1040`）。
- 空闲时阻塞 `GetMessageW`；否则 `PeekMessageW` 排空系统消息；`WM_HOTKEY` 转 `Ev::Spotlight`（`src/main.rs:1024-1051`）。
- 内层循环 `EVENTS.drain(..)` 逐条调用 `App::handle(e)`，返回 `false` 即退出主循环（`src/main.rs:1052-1063`）。
- 若有动画（`app.awake()`）：分别绘制主/副屏 dock、推进 flyout 动画、genie frame，并 `DwmFlush()` 与合成器同步；记录 hang breadcrumb 与 genie 时间（`src/main.rs:1064-1086`）。

### 2.3 退出与恢复（`src/main.rs:1088-1118`）

- 卸载 WinEventHook、停止 genie、关闭菜单栏、销毁副屏 dock、关闭主 dock、注销 OLE、恢复任务栏、销毁主窗口（`src/main.rs:1088-1102`）。
- 释放并关闭单实例互斥量（`src/main.rs:1103-1114`）。
- 最终用 `TerminateProcess(GetCurrentProcess(), 0)` 退出，避免从 `main` 返回触发驱动 `DLL_PROCESS_DETACH` 卡死；注释记录了 2025-11-25 的实际事故（`src/main.rs:1103-1118`）。
- 被强杀后任务栏仍隐藏的逃生通道：`winoriel.exe --restore`（`README.md:121-123`；`src/main.rs:900-905`）。

## 3. 线程与事件契约

- **UI 单线程模型**：所有窗口过程只把输入包装成 `Ev` 入队；实际状态修改在 `App::handle`，绘制在 `Dock::frame` / flyout `anim_tick` / genie `frame`（`src/main.rs:1-3,585-720,1024-1087`）。
- **线程本地队列**：`EVENTS: RefCell<Vec<Ev>>` 是 `thread_local!`，`push` 只能从 UI 线程（窗口过程）调用（`src/main.rs:85-106`）。
- **后台线程回主线程方式**：
  - 方法 A：`PostMessageW(hwnd, WM_APP + N, ...)`，窗口过程收到后 `push(Ev::...)`（例：`src/fly_wifi.rs:70-76`；`src/flyout.rs:22,596-630`；`src/backdrop.rs:37,167-196,215,330`）。
  - 方法 B：后台 worker 写入 `Mutex`/原子变量结果，UI 定时器或 `handle` 轮询取走（例：`src/dock.rs:1799-1809` 的 toast job；`src/update.rs:19-43` 的 `OUTCOME`）。
- **禁止**：worker 直接调用 `crate::push` 改 UI 状态；会写进 worker 自己的 thread-local 队列而 UI 永远收不到。
- **主要后台线程/异步任务清单**：
  - Live Glass capture / D3D11（`src/backdrop.rs:84,167,196`）。
  - Genie 恢复、并行 mesh 栅格化、mouse-hook、snapshot 持久化（`src/genie.rs:90,314,402,581,742,945,1021`）。
  - 窗口 fan / picker 独立窗口线程（`src/fan.rs:661-662`；`src/picker.rs:814-815`）。
  - 菜单栏网络监听与更新 worker（`src/menubar.rs:226-239,1166-1170`）。
  - Alt+Tab switcher 图标加载与 pacer 线程（`src/switcher.rs:245,263,546,919,966`）。
  - Wi-Fi/CC/电池 flyout worker（`src/fly_wifi.rs:70-75`；`src/fly_cc.rs:189`；`src/fly_battery.rs:44-52`）。
  - 桌面组件媒体/天气 worker（`src/widget_data.rs:104-151,253`）。
  - AI usage 轮询（`src/ai_usage.rs:144-166`）、更新检查（`src/update.rs:201-206`）、无线设备（`src/wireless.rs:98,125`）、启动台/Spotlight 图标加载（`src/launchpad.rs:201`；`src/spotlight.rs:131,173`）、任务栏托盘宿主（`src/tray.rs`）、雪（`src/snow.rs:230`）、hang watchdog（`src/hang.rs:43-69`）。

## 4. 模块清单（48 个源文件）

> 按领域分组；完整文件卡片见 `modules/*.md`。

| 领域 | 文件 | 职责摘要 | 关键入口/符号 |
| --- | --- | --- | --- |
| 入口 | `src/main.rs` | `Ev` 队列、`App` 状态、启动/主循环/退出、设置分发 | `Ev` 71、`push` 104、`on_settings` 422、`handle` 585、`main` 899 |
| 入口/诊断 | `src/hang.rs` | UI 卡死看门狗；2s 未答采样 UI/worker 栈写 `hang.log` | `watch` 43、`mark` 36、`report_threads` 192 |
| 入口/任务栏 | `src/taskbar.rs` | 隐藏/恢复 Explorer 任务栏；验证 `Shell_TrayWnd` 归属 | `hide` 138、`keep_hidden` 162、`restore` 169 |
| 入口/显示器 | `src/display.rs` | 物理像素、DPI、显示器枚举、dock 归属屏幕 | `Display` 8、`dock_monitor` 88、`home` 93 |
| Dock | `src/dock.rs` | 主 dock/胶囊绘制、放大、命中、拖拽、配置、预览、缓存 | `DockEv` 80、`Act` 112、`Dock` 538、`fit_window` 1769、`frame_key` 2937、`handle` 3682 |
| Dock/胶囊 | `src/capsule.rs` | 胶囊几何、状态槽位、应用/资源/状态胶囊绘制 | `StatusSlot` 53、`StatusAction` 68、`status_width` 285、`status_slots` 291、`draw_status_capsule` 598 |
| Dock/积雪 | `src/dock_snow.rs` | 圣诞积雪沿 dock 顶边的堆积/铲雪模拟 | `Pile` 39、`Plate` 56 |
| Dock/拖放 | `src/dropfiles.rs` | OLE drop target、落点区域、open-with / recycle | `register` 117、`open_with` 165、`recycle` 187 |
| Dock/菜单 | `src/menu.rs` | 自绘 macOS 风格弹出菜单（模态消息循环） | `Entry` 17、`Anchor` 55、`popup` 181、`bar_popup` 188 |
| 菜单栏 | `src/menubar.rs` | 顶栏窗口、状态项、`Extra`/`BarAct`、网络/更新/托盘入口 | `BarEv` 50、`BarAct` 63、`Extra` 84、`MenuBar` 440 |
| Flyout 壳 | `src/flyout.rs` | 弹出面板窗口、`Content` trait、`FlyEv`/`Cmd`、立即模式 `Ui` | `FlyEv` 100、`Cmd` 117、`Content` 510、`Flyout` 666 |
| Flyout/设置 | `src/fly_settings.rs` | 设置窗口、49 个 `Key`、`apply`、Reset、49 项 UI | `Key` 20、`Change` 84、`apply` 116、`Settings` 446 |
| Flyout/组件编辑 | `src/fly_widgets.rs` | 桌面组件增删/排序/尺寸/颜色/选项编辑 | `EditWidgets` 35 |
| Flyout/控制中心 | `src/fly_cc.rs` | 连接/外观/电源/显示/声音/媒体控制中心 | `ControlCenter` 98 |
| Flyout/Wi-Fi | `src/fly_wifi.rs` | Wi-Fi 开关、扫描、连接、密码输入；worker | `adapter` 31、`spawn` 70、`WifiFly` 120 |
| Flyout/电池 | `src/fly_battery.rs` | 电池飞窗、功耗分解展示 | `BatteryFly` 22 |
| Flyout/日历 | `src/fly_cal.rs` | 月历、通知/时间设置入口、圣诞倒计时 | `days_to_christmas` 41、`CalFly` 65 |
| Flyout/托盘 | `src/fly_tray.rs` | `^` 托盘图标网格面板 | `TrayFly` 22 |
| Flyout/AI | `src/fly_ai.rs` | Claude/Codex 速率、24h、限额展示 | `AiFly` 60 |
| Flyout/键盘布局 | `src/fly_layout.rs` | 键盘布局/输入法 profile 枚举与激活（新改动） | `LayoutProfile` 23、`KeyboardLayoutFly` 159 |
| 页面 | `src/apps.rs` | macOS 26 风格 Apps 窗口 | `Apps` 124 |
| 页面 | `src/launchpad.rs` | 全屏 Launchpad 网格、搜索、分页、手势 | `Launchpad` 247 |
| 页面 | `src/spotlight.rs` | 搜索胶囊：计算、应用、设置页、最近文件、Web | `Spotlight` 310 |
| 绘制 | `src/gfx.rs` | 分层窗口 Surface、圆角、壁纸、GDI 文本、模糊、缩放 | `Surface` 23、`Font` 387、`set_interface_font` 428、`blur` 786 |
| 绘制/图标 | `src/tile.rs` | Windows 图标转 Tahoe squircle tile | `make` 36、`fit` 165 |
| 绘制/Live Glass | `src/backdrop.rs` | Windows.Graphics.Capture 捕获 dock 后方窗口 + D3D11 | `WM_BACKDROP` 37、`Backdrop` 475 |
| 绘制/genie | `src/genie.rs` | Genie 最小化/恢复动画、快照、mesh、鼠标钩子 | `GenieEv` 38、`Pour` 246、`R` 136、`Genie` 838 |
| 绘制/genie GPU | `src/genie_gpu.rs` | D3D11 + DirectComposition swap chain strip mesh | `Look` 69、`Gpu` 86 |
| 绘制/雪 | `src/snow.rs` | 菜单栏飘雪独立线程窗口 | `set` 216、`pause` 257 |
| Shell | `src/shell.rs` | 窗口/进程身份、图标、快捷方式、启动、激活、新窗口策略 | `normalize_path` 63、`taskbar_pin_specs` 131、`launch` 555、`new_window_plan` 715 |
| Shell/托盘 | `src/tray.rs` | 临时注册自己的 `Shell_TrayWnd` 宿主托盘图标 | `running` 107、`owns_window` 112、`start` 116、`stop` 145 |
| Shell/角标 | `src/badges.rs` | 标题 `(N)` 前缀 + Action Center SQLite toast 角标 | `from_title` 13、`toasts` 51、`Seen` 114 |
| 系统/功耗 | `src/power.rs` | 电池状态、CPU 能源计量、NVML、功耗估算 | `Reading` 20、`Sample` 304、`PowerMeter` 320 |
| 系统/控制 | `src/sysctl.rs` | 音量、亮度、蓝牙、深色模式、电源模式、音频输出、显示器 | `volume` 26、`set_dark` 171、`power_mode` 216、`monitors` 430 |
| 系统/无线电池 | `src/wireless.rs` | 无线鼠标/键盘/耳机电池协议与 tile 绘制 | `Kind` 34、`Device` 57、`devices` 104、`card` 975 |
| 系统/采样 | `src/system_stats.rs` | CPU/内存/电池/时钟及输入法采样 | `SystemStats` 43、`InputMethod` 33、`toggle_ime_mode` 240、`Sampler` 83 |
| 系统/Win 键 | `src/winkey.rs` | 单击 Win 键拦截并打开 Spotlight / Start | `open_start` 31、`set` 39 |
| 系统/更新 | `src/update.rs` | GitHub 最新版本检查、下载 exe + sha256、替换重启 | `Release` 12、`check` 59、`install` 94、`start` 201 |
| 系统/Claude OAuth | `src/claude_oauth.rs` | Claude 凭据读取、Anthropic usage 查询、共用 WinHTTP helper | `Window` 16、`fetch` 24、`parse` 45 |
| 系统/AI 用量 | `src/ai_usage.rs` | 本地 Claude Code / Codex 日志解析、限速/限额汇总 | `Limit` 28、`Provider` 40、`Summary` 94、`start` 144 |
| 预览 | `src/fan.rs` | 悬停窗口 fan 卡片窗口/线程 | `Request` 25、`WM_FAN_PICK` 44、`start` 661 |
| 预览 | `src/picker.rs` | 窗口实时预览条、DWM 缩略图、关闭按钮 | `WM_DOCK_REFRESH` 28、`start` 814 |
| 预览/切换器 | `src/switcher.rs` | macOS 风格 Alt+Tab、Alt+`、按窗口/按屏选项 | `set_backtick` 913、`start` 918 |
| 组件 | `src/widgets.rs` | 桌面组件窗口、12 种组件绘制与交互 | `set_raised` 68、`pause` 88、`start` 1665 |
| 组件/配置 | `src/widget_cfg.rs` | Widgets v2 schema、旧 WidgetItems 迁移、网格 pack | `WidgetCfg` 126、`from_config` 165、`to_value` 226、`save` 243、`pack` 265 |
| 组件/数据 | `src/widget_data.rs` | 媒体会话、Open-Meteo 天气、notes/tasks 文件 | `WM_WIDGET_DATA` 16、`weather` 238、`notes` 322、`tasks` 397 |
| 配置 | `src/config.rs` | `config.json` schema、默认值、clamp、迁移、保存、pin 合并 | `Config` 6、`load` 394、`from_value` 404、`sync_windows_taskbar_pins` 540、`save` 615、`save_key` 652 |
| 国际化 | `src/i18n.rs` | en / id / zh-CN、`t`/`fill`/`fmt!`、Windows 时间格式 | `Lang` 7、`LANGUAGES` 14、`t` 50、`fmt!` 59-69、`hm` 919 |
