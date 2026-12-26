# 模块卡片：Shell 与系统能力

> 来源：`src/shell.rs`, `src/tray.rs`, `src/badges.rs`, `src/power.rs`, `src/sysctl.rs`, `src/wireless.rs`, `src/system_stats.rs`, `src/winkey.rs`。

```mermaid
flowchart LR
  Shell[shell.rs<br/>identity/icon/launch] --> Gfx[gfx.rs]
  Shell --> Tile[tile.rs]
  Shell --> I18n[i18n.rs]
  Tray[tray.rs<br/>Shell_TrayWnd host] --> Shell
  Tray --> Taskbar[taskbar.rs]
  Tray --> Flyout[flyout.rs WM_FLY_DATA]
  TrayFly[fly_tray.rs] --> Tray
  Badges[badges.rs] --> Config[config.rs]
  Power[power.rs<br/>NVML optional] --> FlyBattery[fly_battery.rs]
  Sysctl[sysctl.rs] --> Shell
  Sysctl --> I18n
  Wireless[wireless.rs] --> Gfx
  Wireless --> I18n
  Stats[system_stats.rs<br/>CPU/mem/battery/clock/IME] --> Capsule[capsule.rs]
  Stats --> FlyLayout[fly_layout.rs]
  WinKey[winkey.rs] --> Main[main.rs]
```

## `src/shell.rs`

- **职责**：Shell 胶水：枚举应用窗口、进程/窗口身份、AUMID、显示名、快捷方式解析、图标、启动、最小化/恢复、剪贴板、新窗口策略、激活/关闭、Explorer 显示、exclusive fullscreen 检查、图标文件选择（`src/shell.rs:1-2`）。
- **关键符号/行号**：`wide` 30、`eq_ic` 39、`normalize_path` 63、`shortcut_target` 94、`link_target` 109、`item_aumid` 114、`taskbar_pin_dir` 119、`taskbar_pin_specs` 131、`is_taskbar_pin_spec` 150、`profile_directory` 156、`shortcut_identity` 196、`window_identity` 218、`window_aumid` 225、`display_name` 229、`icon` 244、`AppWindow` 388、`Shell` 401、`friendly_name` 538、`launch` 555、`has_handler` 576、`minimize` 596、`restore` 606、`copy_text` 618、`new_window_switch` 646、`split_command` 659、`quote_arg` 676、`run` 695、`NewWindow` 704、`new_window_plan` 715、`new_window` 733、`raise` 823、`bring_up` 832、`activate` 850、`close` 924、`show_in_explorer` 931、`run_hidden` 939、`exe_name` 947、`exclusive_fullscreen` 962、`window_pid` 967、`pick_icon_file` 974；tests 185-?（helper）, 742-1025。
- **直接依赖**：`gfx`（2）、`i18n`（3）、`tile`（1）；被 16 个文件引用（`config.rs` pin 解析/身份、`dock.rs`、`dropfiles.rs`、`fly_cc.rs`、`fly_settings.rs`、`flyout.rs`、`launchpad.rs`、`menubar.rs`、`picker.rs`、`spotlight.rs`、`switcher.rs`、`sysctl.rs`、`tray.rs`、`widget_data.rs`、`widgets.rs`、`gfx.rs`）。
- **共享/风险**：路径规范化 `\\?\`/环境变量/长路径/短路径/大小写；AppsFolder AUMID；Chromium profile 参数只取显式 profile 并保持引号；`new_window_plan` 优先级；`launch` 对无文件关联文件回退 Notepad 避免 30s 挂起（562-567）；UIPI 限制/提权窗口恢复 fallback（602-613）。`docs/LESSONS.md:67-70` 记录身份匹配事故。
- **测试**：8 tests / 2 ignored：Chromium profile 参数解析 188、browsers/editors new-window 策略 747、profile 单参数 779、其他 app relaunch/start 792、命令行 split 814、MyTerm 图标 ignored 882、packaged 图标 896、unassociated file 打开 Notepad ignored 1003。

## `src/tray.rs`

- **职责**：通知区托盘宿主：任务栏隐藏时托盘图标不可达，所以在 `^` flyout 打开期间临时注册自己的 `Shell_TrayWnd` 在 Explorer 之上并广播 `TaskbarCreated`，让应用重新把图标注册过来；关闭时停止（`src/tray.rs:1-3`）。
- **关键符号/行号**：`Icon` 20；`running` 107；`owns_window` 112；`start` 116；`stop` 145；`with_icons` 156；`send_mouse` 351；`WM_FLY_DATA` 通知 311。
- **直接依赖**：`shell`（6）、`gfx`（1）、`taskbar`（2）、`flyout`（1）；被 `fly_tray.rs`、`taskbar.rs` 使用。
- **共享/风险**：注册同名 `Shell_TrayWnd` 的已知限制：打开该 flyout 时启动的 WinUI 3 应用可能因 tray host 抢窗口而失败（`README.md:206`）；必须只在 flyout 打开期间运行；`taskbar::appbar_message` 只允许已验证 tray host（`src/taskbar.rs:107-114`）。
- **测试**：2 tests：`transient_updates_keep_the_icon_cell`（378）、`lively_is_not_told`（410）；托盘兼容实机验证。

## `src/badges.rs`

- **职责**：dock 图标红色未读角标：窗口标题 `(N)` 前缀 + Action Center 未读 toast；Windows 隐藏任务栏后无法读取任务栏角标，只从应用暴露信息重建（`src/badges.rs:1-4`）。
- **关键符号/行号**：`from_title` 13-25（`(12) Inbox`/`(99+) Chats` 规则）；`DbSig` 38、`db_sig` 41、`LAST` 缓存 46、`toasts` 51-64（DB/WAL 长度+mtime 不变直接返回缓存）；`read_toasts` 66-100（动态加载 `winsqlite3.dll`，只读打开，200ms busy timeout，SQL 见 96）；`Seen` 114、`load` 129、`now_filetime` 123。
- **直接依赖**：`config`（2，配置目录/seen 文件）；被 `dock.rs` 调用（`poll_toasts`/`update_badges`，`src/dock.rs:1799-1836`）。
- **共享/风险**：动态 SQLite 符号 transmute；数据库在被读取时可能写锁/损坏（只读/busy 处理）；标题解析严格只认 `"(N) "` 或 `"\t"`；无测试（仅标题/DB 逻辑未单测）。
- **改动提示**：SQL/表名依赖 Windows 通知数据库内部结构，改动需考虑版本差异；必须停在 worker/轮询，不在 UI 阻塞。

## `src/power.rs`

- **职责**：电池状态与笔记本功耗去向：电池驱动只测电池侧；电池供电时放电率是全系统；适配器供电时读取 CPU package energy（Windows Energy Meter）、NVIDIA GPU（NVML 动态加载）、学习其余（屏幕/RAM/SSD/风扇）在断电池时（`src/power.rs:1-?`）。
- **关键符号/行号**：`Reading` 20；`Nvml` 268、`Nvml::open` 276-293（先 `nvml.dll` 再 `C:\Windows\System32\nvml.dll`）；`Sample` 304；`PowerMeter` 320、`gpu: Option<Nvml>` 323、刷新 371。
- **直接依赖**：无 `crate::` 依赖；被 `fly_battery.rs` 引用；`main`? 仅通过 fly_battery。
- **共享/风险**：NVML 缺失/GPU 休眠处理；传感器读数需离 UI 线程（fly_battery worker）；无测试，硬件（笔记本/独显）实机验证。

## `src/sysctl.rs`

- **职责**：控制中心底层系统操作：主音量、面板亮度、蓝牙 radio、深色模式、Windows 电源模式/节能、音频输出设备切换、显示器亮度（`src/sysctl.rs:1-2`）。
- **关键符号/行号**：`volume` 26、`set_volume` 35、`brightness` 68、`set_brightness` 107、`bluetooth` 137、`set_radio` 146、`dark` 154、`system_dark` 158、`set_dark` 171、`POWER_MODES` 189、`power_mode` 216、`power_saver` 221、`energy_saver_on` 229、`set_power_mode` 240、`AudioOut` 253、`audio_outputs` 274、`set_audio_output` 329、`Monitor` 339、`monitors` 430、`set_monitor_brightness` 440、`BtDevice` 457、`bt_paired` 464。
- **直接依赖**：`i18n`（1）、`shell`（2）；被 `apps.rs`、`dock.rs`、`fly_cc.rs`、`menubar.rs` 使用。
- **共享/风险**：WMI/COM/音频策略接口/DDC/CI；慢操作需在 worker（文件注释）；权限/驱动差异易失败；无测试。
- **改动提示**：系统级副作用（音量/亮度/蓝牙/深色/电源模式），实机验证后恢复原状态（AGENTS 要求恢复鼠标/桌面/应用状态）。

## `src/wireless.rs`

- **职责**：无线设备（鼠标/键盘/耳机）电池：设备协议、读取、层级颜色、dock Batteries tile 的宽/方形卡片绘制（`src/wireless.rs:1-?`）。
- **关键符号/行号**：`Kind` 34、`Device` 57、`want` 94（按 dock 配置请求式启动 worker）、`devices` 104、`level_rgb` 800、`card_wide` 839、`square` 953、`card` 975、`label` 1010；tests 1018-1093。
- **直接依赖**：`gfx`（1）、`i18n`（12）；被 `dock.rs`（16 引用，Batteries tile/侧 dock 方形）和 `fly_cc.rs`（蓝牙设备）使用。
- **共享/风险**：设备协议/蓝牙/WinRT 线程轮询 2s；dock 底部宽 chip vs 侧 dock 方形 tile 的几何分支（测试覆盖）；worker 数据缓存与 `batt_drawn`（`src/dock.rs:630-631`）。无设备时返回空。
- **测试**：3 tests / 1 ignored：`request_and_answer` 1023、`side_dock_battery_tile_is_square_and_the_bottom_one_stays_wide` 1046、batteries_live ignored 1066。

## `src/system_stats.rs`（当前活跃改动）

- **职责**：胶囊任务栏实时系统状态采样：CPU（`GetSystemTimes` 差分）、内存（`GlobalMemoryStatusEx`）、电池（`GetSystemPowerStatus`）、本地时钟、前台窗口输入法/键盘布局；文本格式化（`src/system_stats.rs:1-2,53-81`）。
- **关键符号/行号**：`InputIcon` 39（第三方 IME 图标文件 + 索引）、`InputMethod` 45-55（mode/layout/lang/conversion/icon）、`SystemStats` 58-66、`Sampler` 97（含 `last_input` 防止前台切到 shell 弹窗时输入法栏闪空）、`sample` 282-320、`input_mode_label` 158-173（中文 中/英、日文 あ/カ/A、韩文 가/A）、`input_layout_label` 176-182（中文 IME `拼` 否则 ISO 语言码）、`input_switch` 202-267（`IInputSwitchControl::GetCurrentProfile`，读取当前 TSF profile 的本地化名称与 IconFile/IconIndex）、`is_builtin_icon_path` 307、`active_input_profile` 319、`input_method_from` 339、`current_input_method` 352、`foreground_input` 199-232（`GetKeyboardLayout`、`ImmIsIME`、`ImmGetDefaultIMEWnd`、`SendMessageTimeoutW(WM_IME_CONTROL, IMC_GETCONVERSIONMODE, 80ms)`）、`toggle_conversion_mode` 234、`toggle_ime_mode` 240-261（`IMC_SETCONVERSIONMODE`）。
- **直接依赖**：Win32 Globalization/IME/Keyboard/WindowsAndMessaging/Com/Environment/Memory；被 `capsule.rs`（5）、`dock.rs`（1）、`fly_layout.rs`（2）使用。
- **共享/风险**：`foreground_input` 只读前台窗口线程键盘布局；IME 超时 80ms 防挂；`toggle_ime_mode` 会改变用户输入法状态，实机验证需恢复；`IInputSwitchControl` 是 Windows 输入切换器 COM 接口，需在 UI 线程 STA 上创建并依赖消息循环刷新；Windows 内置 IME（ResourceDll/ime 路径）保留文字徽标，第三方 IME 使用其注册图标；`SystemStats` 实现 `PartialEq`，输入法变化（含 icon 文件/索引）必须让 `frame_key` 变化（`src/dock.rs:3154-3155`）。
- **测试**：10 tests 全非 ignored（294-430）：文本格式化 311、日期 320、百分比 clamp 330、缺省电池/内存 343、默认 sampler 352、IME 标签 358、内置图标路径 371、第三方图标状态 380、点击切中英 389、Win+Space/Shift 变化使状态帧失效 401。

## `src/winkey.rs`

- **职责**：可选的 Windows 键单击打开 Spotlight 而非 Start：只有单独 tap（按下到松开无其他键）才算，默认关闭由 `WinKeySpotlight` 配置（`src/winkey.rs:1-?`）。
- **关键符号/行号**：`open_start` 31、`set` 39；测试 109-120。
- **直接依赖**：`main.rs`（`crate::push`/`Ev` 或打开 logic）；被 `main.rs` 启动/设置变更调用（`src/main.rs:462,1006`）。
- **共享/风险**：全局键盘钩子/线程，可能影响 Win 键系统行为；需 fallback `open_start` 模拟/调用开始菜单。
- **测试**：1 test `only_a_lone_tap_counts` 114。
