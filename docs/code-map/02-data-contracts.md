# 02 数据模型与接口契约

> 配套图：`diagrams/core-classes.mmd`、`diagrams/config-migration.mmd`

## 1. 配置 Schema（`%APPDATA%\WinOriel\config.json`）

### 1.1 路径与测试隔离

- 配置目录：非测试为 `%APPDATA%\WinOriel`，配置路径 `…\config.json`（`src/config.rs:229-241`）。
- `cfg!(test)` 下目录改为 `%TEMP%\winoriel-test-<pid>`，防止测试中的 `from_value`/`save` 覆盖真实配置（`src/config.rs:230-235`，测试 `src/config.rs:799-803`）。
- 与旧 C# 构建共用 PascalCase key、默认值（`src/config.rs:1`）。
- 文件可以使用 UTF-8 BOM；`load`/`read_disk` 读取时 `trim_start_matches('\u{feff}')`（`src/config.rs:394-395,647-648`）。

### 1.2 `Config` 字段总表

`Config` 结构：`src/config.rs:5-121`；默认值：`src/config.rs:308-381`；解析：`src/config.rs:404-529`；序列化：`src/config.rs:550-613`。

| 分组 | JSON key / 字段 | 默认值 / 约束 | 解析与保存 |
| --- | --- | --- | --- |
| 固定项/图标 | `Pinned` (`pinned`) | Explorer、Apps、Chrome、Outlook、Terminal、VS Code、Discord、Settings（`src/config.rs:311-323`） | 只保留字符串元素（`src/config.rs:507-509`）；保存 `Pinned`（`src/config.rs:553`） |
| 图标/尺寸 | `IconSize`, `Magnify`, `DockGap` | 52 / 1.75 / 6.0；clamp `16..128`, `1..3`, `0..24`（`src/config.rs:124-130,324-326`） | `src/config.rs:510-518` |
| Dock 布局 | `DockStyle`, `DockPosition` | `"capsule"`, `"bottom"`；允许 `capsule|classic`、`left|bottom|right`（`src/config.rs:132-136,327-328`） | 非法值回退默认（`src/config.rs:490-499`）；测试 `src/config.rs:846-905` |
| 行为开关 | `HideTaskbar`, `MenuBar`, `Genie`, `IconTiles`, `AutoHide`, `Badges`, `TrayIcons`, `MenuBarSolidWhenMaximized`, `AiUsage`, `ClaudeUsageOAuth`, `ShowRecents`, `UpdateCheck`, `WindowFan`, `WinKeySpotlight`, `SpotlightHotkey`, `Snow`, `DownloadsStack`, `DockBatteries`, `BatteryPercent`, `SecondaryDocks`, `DesktopWidgets`, `AppSwitcher`, `SwitcherThisScreen`, `SwitcherPerWindow`, `AltBacktick`, `ReduceMotion`, `LiveGlass`, `LaunchBounce`, `BounceUntilOpened`, `FullscreenReveal`, `WindowDots`, `ClickCycles`, `MenuBarFullscreen` | 见 `Config::default`（`src/config.rs:329-377`） | 用局部闭包 `b(key, &mut bool)` 读取布尔（`src/config.rs:407-446`） |
| AI / Claude | `ClaudeLimit5h`, `ClaudeUsageOAuth`, `AiUsage` | `ClaudeLimit5h=None`，只有 >0 的 u64 生效 | `src/config.rs:421,503` |
| 覆盖/最近/修订 | `IconOverrides`, `Recent` | `{}` / `[]`；`Recent` 保留含 `Key` 字符串的对象 | `src/config.rs:500-506,504-505` |
| 动画/时间 | `GenieDuration`, `MagnifySpeed`, `AutoHideDelay`, `AutoHideSpeed` | `560`, `1.0`, `350`, `1.0`；clamp GENIE_MS / SPEED / HIDE_DELAY_MS（`src/config.rs:126-128,358-361`） | `src/config.rs:452-460` |
| 季节主题 | `Seasonal`, `Snow` | `"auto"`, `true`；`Seasonal` 只认 `auto|on|off`（`src/config.rs:210-221,347-348`） | `src/config.rs:447-451` |
| 字体/语言 | `InterfaceFont`, `Language` | `"auto"`；语言值必须存在于 `i18n::LANGUAGES`（`src/config.rs:462-469`） | 测试 `src/config.rs:806-820` |
| 玻璃/着色 | `LiveGlass`, `DockTint`, `DockTintColor`, `DockTintStrength` | 默认 `LiveGlass=true`、`DockTint="none"`、color=`"blue"`、strength=`0.35`；color 支持命名色或 `#RRGGBB`（`src/config.rs:247-250,279-289,363-368`） | `DockLiquidGlass` 别名兼容（`src/config.rs:438-440`）；测试 `src/config.rs:255-275,929-940` |
| 窗口/全屏 | `WindowPreview`, `WindowDots`, `ClickCycles`, `MenuBarFullscreen`, `FullscreenReveal` | `"fan"`, `false`…；`WindowPreview` 只认 `fan|picker`（`src/config.rs:372-377`） | `src/config.rs:443-446,485-489`；测试 `src/config.rs:768-796` |
| 启动台 | `LaunchpadStyle` | `"apps"`；只认 `apps|classic`（`src/config.rs:371,480-484`） | 测试 `src/fly_settings.rs:1094-1107` |
| 未知键 | `extra: Map<String, Value>` | 读取时保留磁盘的未知 key；`to_value` 先克隆 `extra` 再写入已知字段 | `src/config.rs:119-120,519,550-552`；测试 `FutureSetting` 保留 `src/config.rs:901-904` |

### 1.3 范围常量

| 常量 | 范围 | 定义 |
| --- | --- | --- |
| `ICON_SIZE` | 16..128 | `src/config.rs:124` |
| `MAGNIFY` | 1..3 | `src/config.rs:125` |
| `GENIE_MS` | 150..1500 | `src/config.rs:126` |
| `HIDE_DELAY_MS` | 0..2000 | `src/config.rs:127` |
| `SPEED` | 0.25..4.0 | `src/config.rs:128` |
| `DOCK_GAP` | 0..24 DIP | `src/config.rs:130` |
| `DockTintStrength` | 0..1 | `src/config.rs:303,461` |

### 1.4 写入与并发规则

- `write_atomic`：写 `<path>.tmp` 后 rename；rename 失败则删 tmp 并直接写目标（`src/config.rs:383-391`）。
- `Config::save`：先 `to_value()`；再 `read_disk()`，用磁盘中的 `Widgets`、`WidgetItems`、`WidgetPosition`、`WidgetOffset` 覆盖/删除本地副本，保护组件窗口独立写入的布局；最后 pretty JSON 原子写（`src/config.rs:615-632`）。
- `save_key(key, value)`：读取磁盘当前配置为基底（不存在则默认配置），只改一个顶层键后原子写（`src/config.rs:652-661`）。
- `WidgetCfg::save` 用 `save_key("Widgets", ...)` 并递增全局 `SAVES` 计数供多窗口检测（`src/widget_cfg.rs:243-259`）。
- 多屏 dock：每个 dock 持有 `cfg` 副本；`Dock::update_config` 修改后 `persist()` 并置 `config_dirty=true`；`App::sync_config` 把源 dock 配置镜像给其他 dock（`src/dock.rs:1010-1025`；`src/main.rs:562-574`）。

## 2. Widgets v2 Schema（`config.json` 的 `"Widgets"` 对象）

- 顶层：`WidgetCfg { tiles: Vec<Tile>, columns, scale, glass, position, offset }`（`src/widget_cfg.rs:125-146`）。
- `Tile { kind, size, accent, text, date }`（`src/widget_cfg.rs:95-105`）。
- `kind` 12 种：`clock`, `digital_clock`, `date`, `month`, `battery`, `system`, `countdown`, `now_playing`, `ai_usage`, `notes`, `tasks`, `weather`（`src/widget_cfg.rs:8-21`）。
- `Size`: `s`/`small`=1×1，`w`/`wide`=2×1，`l`/`large`=2×2；1 列时宽/大 tile 降为小（`src/widget_cfg.rs:54-93,265-276`）。
- `Accent`: 0 = kind 默认色，其余索引 `ACCENTS`（11 色）；非法值 clamp `ACCENTS.len()-1`（`src/widget_cfg.rs:28-51,112-117,176`）。
- `Glass`: `frosted|clear|dark|tinted|vivid`（`src/widget_cfg.rs:120`）；`Position`: `top-left|top-right|bottom-left|bottom-right|custom`（`src/widget_cfg.rs:122`）；`Scale` clamp 0.7..1.4（`src/widget_cfg.rs:123,187-189`）；`Columns` clamp 1..4（`src/widget_cfg.rs:184-186`）；tiles 最多 24（`src/widget_cfg.rs:181`）。
- 序列化 key：`Tiles`, `Columns`, `Scale`, `Glass`, `Position`, `Offset`（`src/widget_cfg.rs:226-240`）。
- 迁移：没有 `Widgets` 时读旧 `WidgetItems` 数组（`"none"` 跳过，`"calendar"` 映射 `"date"`），再读 `WidgetPosition`/`WidgetOffset`；`custom` 但缺 offset 回退 `top-right`（`src/widget_cfg.rs:197-219`；测试 `src/widget_cfg.rs:329-350`）。

## 3. 核心运行时类型/接口契约

### 3.1 事件队列（`src/main.rs`）

`Ev`（`src/main.rs:71-83`）：

| 变体 | 负载 | 产生方/去向 |
| --- | --- | --- |
| `Dock(HWND, DockEv)` | 窗口句柄 + dock 事件 | dock 窗口过程、dropfiles、App 内部 refresh |
| `Genie(GenieEv)` | genie 事件 | genie 窗口过程 |
| `Bar(BarEv)` | 菜单栏事件 | 菜单栏窗口过程 |
| `Fly(isize, FlyEv)` | flyout 窗口句柄 + 输入 | flyout 窗口过程；由 `App::handle` 按 `fly`/`win` 句柄分发 |
| `Foreground(isize)` / `MinimizeStart(isize)` / `MoveSizeEnd(isize)` | 前台窗口句柄 | 全局 WinEventHook `on_win_event`（`src/main.rs:118-133`） |
| `Settings(Change)` | 设置变化 | fly_settings / widgets 发往 App；`on_settings` 应用 |
| `Spotlight` | 无 | `WM_HOTKEY`（Alt+Space） |

- `push(Ev)` 在 `EVENTS` thread-local 中入队（`src/main.rs:85-106`）。
- `App` 字段与生命周期：`dock`、`secondary`、`genie`、`bar`、`fly`、`win`、`win_widgets`、`fullscreen`、`fs_window`、`bar_away`、`explorer_pid`、`started`（`src/main.rs:135-153`）。
- `App::handle` 处理所有事件并返回是否继续运行（`src/main.rs:585-720`）；`on_settings` 把 `Change` 写入配置并分发副作用（`src/main.rs:422-535`）。

### 3.2 Dock 契约（`src/dock.rs`）

- `DockEv`（`src/dock.rs:80-109`）：`Wake`, `Down`, `Up`, `RightUp`, `MiddleUp`, `Refresh`, `DisplayChanged`, `DisplaySettled`, `Edge`, `Toasts`, `Wallpaper*`, `Flash`, `AppBar`, `Backdrop*`, `DragFiles`, `DropFiles`, `FanPick`。
- `Act`（`src/dock.rs:112-127`）：`Quit`, `Fullscreen`, `Minimize{fg,wins}`, `Restore{front,minimized}`, `OpenSettings`, `OpenLaunchpad`, `OpenStart`, `ToggleImeMode`, `Flyout(BarExtra,right,top)`。
- `Dock` 状态（`src/dock.rs:538-637`）：配置/显示/`shell/items/icons/surface/drawn/frost/glass/backdrop/behind/plate_base`、几何 `plate_left/w/status_left/w/resource_left/w`、`status_hover`、`stats/stats_sampler/net`、auto-hide、拖拽、badges、fan_hover、spring、snow、battery/tile 缓存等。
- 关键方法：`start` 886、`shutdown` 916、`update_config` 1012、`persist` 1018、`mirror_config` 1023、`settings_changed` 1041、`apply_display` 1217、`refresh` 1509、`fit_window` 1769、`frame_key` 2937、`render_capsule` 3008、`handle` 3682。
- 帧缓存不变量：`frame_key` 最后一项必须始终是 `backdrop_gen`（`src/dock.rs:2991`）；`render_capsule` 通过 `key.pop()` 去掉 backdrop 维度再比较 `drawn`（`src/dock.rs:3086-3091`）；经典渲染用 `only_backdrop` 假设最后一项只是 backdrop，从而只重绘/推送 glass 区域（`src/dock.rs:3254-3260,3299-3446`）。新增影响绘制的状态必须进入 `frame_key` 且不能挪动 `backdrop_gen` 位置（新版 `AGENTS.md` 明确硬约束）。

### 3.3 菜单栏契约（`src/menubar.rs`）

- `BarEv`（`src/menubar.rs:50-60`）：`UpdateDone`, `Move(i32)`, `Leave`, `Up(i32)`, `RightUp(i32)`, `Timer`, `AppBar`, `Display`, `Wallpaper`。
- `BarAct`（`src/menubar.rs:63-74`）：`Quit`, `Restart`, `ToggleAutoHide`, `Fullscreen`, `Option(BarOpt,bool)`, `Flyout(Extra,right,top)`, `OpenSettings`。
- `BarOpt`（`src/menubar.rs:76-81`）：`BatteryPercent`, `AiUsage`, `TrayIcons`。
- `Extra`（`src/menubar.rs:83-95`）：`Tray`, `Ai`, `Battery`, `Wifi`, `ControlCenter`, `Calendar`, `Settings`, `Launchpad`, `Spotlight`, `KeyboardLayout`；`centred()`/`is_window()`（`src/menubar.rs:97-107`）。
- `Net`（`src/menubar.rs:143-152`）：`Wifi(bars 0-3)`, `Wired`, `WifiLimited`, `WiredLimited`, `Off`；`net::current()` 用 WinRT `NetworkInformation` 读取（`src/menubar.rs:154-160`）。
- `MenuBar`（`src/menubar.rs:440`）：`start` 496、`set_over_app` 584、`set_hidden` 593、`set_solid_option` 778、`set_reduce_motion` 787、`set_option` 838、`set_open_extra` 856。

### 3.4 Flyout 内容接口（`src/flyout.rs`）

- `FlyEv`（`src/flyout.rs:100-114`）：`Move`, `Leave`, `Down`, `Up`, `RightUp`, `Wheel`, `HWheel`, `Char`, `Key`, `Deactivated`, `Tick`, `Data`。
- `Cmd`（`src/flyout.rs:117-133`）：`None`, `Close`, `Launch(String)`, `OpenWifi`, `Pin(String)`, `Copy(String)`, `Minimize`, `Zoom`, `Settings`。
- `Content` trait（`src/flyout.rs:510-594`）：`width`, `padding`, `draw(&mut Ui)->f32`, `click_at/click/right_click/press/drag/release/hover/wheel/hwheel/char/key`, `period_ms/tick`, `data`, `placed`, `closing`, `opened`, `drag_area`, `stage`, `animating`, `motion`, `glass`, `centered_work_area`, `glass_top`, `escape`。
- `Flyout`（`src/flyout.rs:666`）持有窗口、`Extra kind`、`Box<dyn Content>`、DPR/锚点、`spots` 命中列表、`surface/stage_pm/glass/under` 缓存等；窗口过程在 `src/flyout.rs:596-630`。
- 12 个 `impl Content`：`Apps`、`BatteryFly`、`AiFly`、`KeyboardLayoutFly`、`ControlCenter`、`CalFly`、`Settings`、`TrayFly`、`EditWidgets`、`WifiFly`、`Launchpad`、`Spotlight`（分别位于 `src/apps.rs:485`、`src/fly_battery.rs:96`、`src/fly_ai.rs:231`、`src/fly_layout.rs:183`、`src/fly_cc.rs:287`、`src/fly_cal.rs:84`、`src/fly_settings.rs:816`、`src/fly_tray.rs:45`、`src/fly_widgets.rs:317`、`src/fly_wifi.rs:319`、`src/launchpad.rs:500`、`src/spotlight.rs:582`）。

### 3.5 设置契约（`src/fly_settings.rs` / `src/main.rs`）

- `Key` 49 个变体（`src/fly_settings.rs:20-82`），`ALL: [Key; 49]`（`src/fly_settings.rs:731`），`id_of(k)`（`src/fly_settings.rs:740`）。
- `Change`（`src/fly_settings.rs:84-95`）：`Set(Key, f64, bool)`（第三参 `done` 表示滑块已结束/非拖拽中）、`ResetAnimations`、`ResetAll`、`Restart`、`OpenConfig`、`Open`、`EditWidgets(usize)`。
- `apply(&mut Config, Key, f64) -> bool`（`src/fly_settings.rs:116-257`）：对每类 Key 解析索引/开关/数值，clamp 并返回是否改变；`InterfaceFont`/`Language`/`LaunchpadStyle`/`Seasonal`/`WindowPreview`/`DockPosition`/`DockStyle` 等返回 early。
- `reset_animations`（`src/fly_settings.rs:259-268`）；`defaults_differing`（`src/fly_settings.rs:271-277`）；`needs_restart` 只包括 `MenuBar`/`Widgets`/`Switcher`/`ClaudeOAuth`（`src/fly_settings.rs:279-287`）；`restart_state`（`src/fly_settings.rs:285-287`）。
- `Settings` 的 `Content` 实现（`src/fly_settings.rs:816`）；UI 行布局使用 `Row` 枚举（`src/fly_settings.rs:289-295`）。
- `main::on_settings`（`src/main.rs:422-535`）：应用配置后处理语言、字体、任务栏、AI usage、菜单栏、DockStyle/MenuBar 重建、副屏重建、同步配置、genie 时长、雪等。

### 3.6 Genie 契约（`src/genie.rs`）

- `GenieEv`（`src/genie.rs:38-44`）：`Timer(usize)`, `Captured`, `Down(i32,i32)`, `Up`, `Display`。
- `Then`（`src/genie.rs:69-73`）：`Nothing`, `Minimize(Vec<HWND>)`, `Restore(HWND, Vec<HWND>)`。
- `R` 矩形（`src/genie.rs:136`），`Pour` 方向（`src/genie.rs:246`：Left/Right/Down），`shape_toward` mesh 计算（`src/genie.rs:273`），`window_picture`（`src/genie.rs:549`）。
- `Genie`（`src/genie.rs:838`）：`start` 873、`restore` 1495、`handle`、`frame`。

### 3.7 显示器 / 系统状态 / 胶囊

- `Display`（`src/display.rs:7-13`）：`id: HMONITOR`, `rect: RECT`, `scale`, `primary`；`dimensions`、`bottom/left/right_strip`、`at_*` 命中（`src/display.rs:33-57`）；`cursor_work_area`（60）、`secondary`（72）、`dock_monitor`（88）、`home`（93）。
- `SystemStats`（`src/system_stats.rs:42-51`）：CPU/内存/电量/时钟/输入法；`InputMethod`（`src/system_stats.rs:32-40`）：`mode: Option<String>`, `layout: String`, `lang: u32`, `conversion: Option<u32>`；标签推导 `input_mode_label`/`input_layout_label`（158-182）、`input_method_from`（184-191）、`current_input_method`（194-197）、`foreground_input`（199-232）、`toggle_conversion_mode`（234-236）、`toggle_ime_mode`（240-261）；`Sampler::sample`（268-289）。
- `StatusSlot`（`src/capsule.rs:53-65`）与 `StatusAction`（`src/capsule.rs:68-73`）：`Flyout(Extra)` 或 `ToggleImeMode`；`StatusSlot::extra()`/`action()`（`src/capsule.rs:75-94`）。
- 胶囊几何 API：`CAPSULE_HEIGHT=48`, `CAPSULE_GAP=12`, `APPS_CAPSULE_PAD=14`, `CAPSULE_ICON=30`, `CAPSULE_ICON_GAP=9`（`src/capsule.rs:14-24`）；`resource_width` 275、`status_width` 285、`status_slots` 291、`status_slot_at` 307、绘制 `draw_capsule` 552 / `draw_resource_capsule` 562 / `draw_status_capsule` 598。

### 3.8 Shell / Pinned / 新窗口契约（`src/shell.rs`）

- Pinned 元素：`shell:AppsFolder\...`、`.lnk`、`.exe`、文件夹、`winoriel:apps`（`README.md:133`；`src/config.rs:244`）。
- 任务栏固定项：从 KnownFolder `QuickLaunch\User Pinned\TaskBar\*.lnk` 读取，返回 `Option<Vec<String>>`（不能读时返回 `None` 避免清空现有 pins）（`src/shell.rs:118-147`）；`is_taskbar_pin_spec` 判定路径含 `\user pinned\taskbar\` 的 `.lnk`（`src/shell.rs:149-153`）。
- 身份规范化：`normalize_path` 展开环境变量、取长路径、去掉 `\\?\`（`src/shell.rs:61-91`）；`link_target`（109）、`item_aumid`（114）、`shortcut_identity`（196）、`window_identity`（218）、`window_aumid`（225）、`display_name`（229）、`icon`（244）。
- 启动/窗口：`launch`（555）、`minimize`（596）、`restore`（606）、`copy_text`（618）；`NewWindow { Switch(exe,args), Relaunch(exe,args), Launch(target) }`（`src/shell.rs:702-712`）；`new_window_plan`（715-730）优先规则：非 web app 的浏览器/编辑器开关 + profile；否则窗口 relaunch command；否则 launch/exe 重新启动；`new_window`（733-739）。
- AppWindow/Shell 类型与窗口枚举/匹配逻辑：`AppWindow`（`src/shell.rs:388`）、`Shell`（401）。

### 3.9 菜单栏 / Flyout 外的关键模块公共入口

- `ai_usage`: `Limit`（`src/ai_usage.rs:28`）、`Provider`（40）、`Session`（73）、`Summary`（94）、`summary`（127）、`start`（144）、`now`（189）、`parse_iso`（203）。
- `claude_oauth`: `Window`（`src/claude_oauth.rs:16`）、`fetch`（24）、`parse`（45）。
- `update`: `Release`（`src/update.rs:12`）、`begin_install`（27）、`take_install`（37）、`newer`（50）、`check`（59）、`install`（94）、`start`（201）。
- `widget_cfg`: `KINDS`（`src/widget_cfg.rs:8`）、`Size`（55）、`Tile`（96）、`WidgetCfg`（126）、`from_config`（165）、`to_value`（226）、`save`（243）、`pack`（265）。
- `widget_data`: `WM_WIDGET_DATA`（`src/widget_data.rs:16`）、`Media`（49）、`Weather`（159）、`weather`（238）、`notes_path`/`tasks_path`（293/297）、`parse_tasks`（357）、`tasks`（397）。
- `wireless`: `Kind`（`src/wireless.rs:34`）、`Device`（57）、`want`（94）、`devices`（104）、`card_wide`（839）、`square`（953）、`card`（975）。
- `power`: `Reading`（`src/power.rs:20`）、`Sample`（304）、`PowerMeter`（320）。
- `sysctl`: `volume`/`set_volume`（`src/sysctl.rs:26/35`）、`brightness`/`set_brightness`（68/107）、`bluetooth`/`set_radio`（137/146）、`system_dark`/`set_dark`（158/171）、`power_mode`/`set_power_mode`（216/240）、`audio_outputs`/`set_audio_output`（274/329）、`monitors`/`set_monitor_brightness`（430/440）。

## 4. 外部 API / 网络与本地数据契约

| 对端 | 契约 | 代码依据 |
| --- | --- | --- |
| 通用 HTTPS | WinHTTP `GET`，443，4×10s 超时，自动系统代理，跟随重定向；`get` body 上限 1 MiB；`get_bytes` 自定义上限（exe 64 MiB, sha 4 KiB） | `src/claude_oauth.rs:66-105` |
| GitHub 更新 | `GET api.github.com/repos/Sinzere/WinOriel/releases/latest`（headers `Accept: application/vnd.github+json`, `User-Agent: WinOriel`），读 `tag_name`/`html_url`，按 `parse` 数字比较 | `src/update.rs:9-17,45-73` |
| 更新下载 | `GET github.com/Sinzere/WinOriel/releases/download/{tag}/winoriel.exe` + `.sha256`；校验 64 位 hex SHA-256 和 `MZ`、>=64 KiB；写 `.update-new`、把当前 exe rename 为 `.update-old`、新文件 rename 到位；失败回滚 | `src/update.rs:81-129` |
| Anthropic 用量（opt-in） | 从 `%USERPROFILE%\.claude\.credentials.json` 读 `claudeAiOauth.accessToken`/`expiresAt`；`GET https://api.anthropic.com/api/oauth/usage`，header `Authorization: Bearer ...`, `anthropic-beta: oauth-2025-04-20`, `Accept: application/json`；401/403/429/非200 错误文本；解析 `five_hour`/`seven_day`/`seven_day_opus`/`seven_day_sonnet` 的 `utilization` + `resets_at` | `src/claude_oauth.rs:1-63` |
| Open-Meteo 天气 | `geocoding-api.open-meteo.com/v1/search?name=...&count=1&language=...&format=json` → `api.open-meteo.com` 预报；无 key | `src/widget_data.rs:207-236` |
| Spotlight Web | 回退打开 `https://www.google.com/search?q=<encoded>` | `src/spotlight.rs:481` |
| 本地 AI 日志 | 只读 Claude Code `%USERPROFILE%\.claude\projects\**\*.jsonl` 与 Codex 本地日志；不上传 | `src/ai_usage.rs:1-2` |
| Action Center 角标 | `%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`（及 `-wal`）；长度/mtime 签名不变复用缓存；动态加载 `winsqlite3.dll`；只读打开，busy timeout 200；SQL `select h.PrimaryId, n.ArrivalTime ... where n.Type = 'toast'` | `src/badges.rs:27-64,66-100` |
| 本地 notes/tasks | `widget_data.rs` 返回配置文件目录旁的文件路径，读取 mtime 缓存；任务语法首行 header | `src/widget_data.rs:293-300,335-360` |
| `ms-settings:` 跳转 | 键盘布局 flyout 的“更多键盘设置”返回 `Cmd::Launch("ms-settings:regionlanguage")`；设置/通知/时间等内容同理经 `Cmd::Launch` 打开 | `src/fly_layout.rs:229-232` |
| 隐私边界 | 无遥测；网络仅 GitHub 更新、可选 Open-Meteo、可选 Anthropic；`README.md:210-218` | `README.md:210-218` |

## 5. 迁移与兼容规则

| 迁移/兼容 | 机制 | 依据 |
| --- | --- | --- |
| `AppsInDock` marker | 旧配置缺 marker 时插入 `winoriel:apps` 并保存 `AppsInDock=true`；之后用户删除不会重新加回 | `src/config.rs:395-399,520-528` |
| 任务栏固定项同步 marker | `sync_windows_taskbar_pins()` 移除 `TaskbarPinsSynced`；按 AUMID / 规范化 exe / profile / special 身份合并去重，保留 WinOriel 自有项 | `src/config.rs:537-548,663-746` |
| `DockLiquidGlass` 别名 | 旧名读取映射到 `live_glass`，`LiveGlass` 优先；保存只写 `LiveGlass` | `src/config.rs:438-440,928-940` |
| Widgets v1 → v2 | 旧 `WidgetItems` 4 槽位 + `WidgetPosition`/`WidgetOffset` 迁移为 `Widgets` 对象，`calendar`→`date`，未知 kind 丢弃 | `src/widget_cfg.rs:1-3,197-219`；测试 `src/widget_cfg.rs:329-350` |
| 配置保存保护 Widgets | `Config::save` 从磁盘保留 4 个 widget key，避免旧副本覆盖新布局；`save_key` 只改一个键 | `src/config.rs:615-632,652-661`；`src/widget_cfg.rs:243-244` |
| Unknown keys | 未知顶层键保存在 `extra` 并写回 | `src/config.rs:119-120,519,550-552` |
| 测试目录隔离 | `cfg!(test)` 使用 `winoriel-test-<pid>`，避免测试触发 `from_value` 的 `save()` 覆盖真实配置 | `src/config.rs:229-235` |
| MacDock → WinOriel 更名 | CHANGELOG 记录应用名/配置目录改为 WinOriel；当前 `config::dir()` 只读写 `%APPDATA%\WinOriel`，源码未见旧 MacDock 目录自动迁移 | `CHANGELOG.md:36-40`；`src/config.rs:229-241` |
