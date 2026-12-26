# 04 事件流、线程协议与状态机

> 配套图：`diagrams/event-loop-sequence.mmd`

## 1. 事件模型总览

```text
任何窗口过程 (dock/menubar/flyout/genie/snow/switcher/fan/picker/tray...)
        │  仅构造事件并入队
        ▼
push(Ev)  →  thread_local EVENTS: Vec<Ev>  (src/main.rs:85-106)
        ▲
        │ 后台 worker 先 PostMessageW(WM_APP+N) 到 UI 窗口，由 UI 窗口过程转 push
        │
主循环 drain → App::handle(Ev) → 分发 Dock/Bar/Fly/Genie/Settings/Foreground/...
                               → 必要时绘制/更新配置/PostMessage 其他窗口
```

- 事件枚举与字段：`src/main.rs:71-83`；`ev_kind` 用于 `hang.log` 分类 1 Dock .. 9 Spotlight（`src/main.rs:89-102`）；`push` 104-106。
- 事件队列是在 UI 线程的 `thread_local!`，因此**任何线程直接调用 `push` 只会写自己的本地队列**。后台线程正确模式见 `src/fly_wifi.rs:70-76` 与 `src/flyout.rs:596-630`。
- `App::handle`（`src/main.rs:585-720`）主要分支：
  - `Ev::Dock`：区分主/副屏 dock；`DisplaySettled`/`DisplayChanged` 触发 `reconcile_displays`；`Backdrop(true)` 同步副屏；`Refresh` 检查 Explorer 重启、重设 AppBar 预留、更新全屏与雪；随后调 `Dock::handle`，拿回 `Act` 交给 `App::act`，再 `sync_config`。
  - `Ev::Foreground`：更新全屏、通知所有 dock/menubar/genie、`keep_over_desktop`。
  - `Ev::MinimizeStart` / `MoveSizeEnd`：genie 预捕获/移动结束通知。
  - `Ev::Bar`：菜单栏动作 → Quit/Restart/AutoHide/Fullscreen/Option/Flyout/OpenSettings。
  - `Ev::Fly`：按句柄区分 Settings 窗口与普通 flyout；普通 flyout 收到 `Cmd` 后 close 并执行 Launch/Copy/Pin/Settings/OpenWifi。
  - `Ev::Settings`：交给 `on_settings` 返回是否继续循环。
  - `Ev::Spotlight` / `Ev::Genie`。

## 2. `WM_APP + N` 消息协议

各模块自行定义 `WM_APP + offset`，避免冲突；新增消息必须查本表：

| 常量值 | 定义位置 | 用途 |
| --- | --- | --- |
| `WM_APP + 1` | `src/dock.rs:38` (`CB_APPBAR`) | 主 dock AppBar 通知回调 |
| `WM_APP + 21` | `src/menubar.rs:33` (`CB_APPBAR`) | 菜单栏 AppBar 通知回调 |
| `WM_APP + 22` | `src/menubar.rs:35` (`WM_UPDATE_DONE`) | 浏览器/更新 worker 完成（`src/menubar.rs:1166-1170`） |
| `WM_APP + 5/6/7` | `src/genie.rs:33-35` | genie `WM_CAPTURED` / `WM_HOOK_DOWN` / `WM_HOOK_UP` |
| `WM_APP + 7` | `src/widget_data.rs:16` | 桌面组件 worker 数据到达（媒体/天气） |
| `WM_APP + 20` | `src/backdrop.rs:37` | Live Glass capture worker 通知 UI |
| `WM_APP + 30` | `src/flyout.rs:22` (`WM_FLY_DATA`) | 任意 flyout 内容 worker 数据到达；tray 也复用（`src/tray.rs:311`） |
| `WM_APP + 40` | `src/fan.rs:44` (`WM_FAN_PICK`) | fan/picker 被点击的窗口句柄送回 dock |
| `WM_APP + 41` | `src/picker.rs:28` (`WM_DOCK_REFRESH`) | picker 请求 dock 刷新 |
| `WM_APP + 1..+9` | `src/switcher.rs:58-66` | 切换器 Tab/移动/提交/取消/退出/隐藏/图标/帧/Alt+` 循环 |
| `WM_APP + 1..+3` | `src/snow.rs:24-27` | 雪线程运行/退出/布局 |
| `WM_APP + 1/+2` | `src/fan.rs:45-46` | `WM_FAN_SHOW` / `WM_FAN_HIDE` |
| `WM_APP + 1/+2` | `src/picker.rs:29-30` | `WM_PICK_SHOW` / `WM_PICK_HIDE` |

## 3. 后台 worker 与回主线程方式

| 模块 | worker/异步机制 | 回主线程/交付方式 | 依据 |
| --- | --- | --- | --- |
| `backdrop` | WGC frame 线程 + `capture-close` 线程，D3D11 设备设 multithread protected | `PostMessageW(WM_BACKDROP)` → dock `DockEv::Backdrop*` → 读取结果 | `src/backdrop.rs:47,84,167-196,215,330` |
| `genie` | `genie-restore`、mesh 并行 `thread::scope`、mouse-hook 线程、persist 线程 | 结果写回共享状态/`PostMessageW(WM_HOOK_*)`/`WM_CAPTURED`，UI 定时器 | `src/genie.rs:90,314,402,581,721-744,945-953,1021` |
| `fan` / `picker` | 各自拥有独立窗口和线程；picker 用 DWM 缩略图 | `PostMessageW(WM_FAN_PICK / WM_DOCK_REFRESH)` 到 dock 窗口 | `src/fan.rs:44,629,661`；`src/picker.rs:28,565,774,814` |
| `fly_wifi` | 阻塞 WinRT 调用放 worker | `PostMessageW(WM_FLY_DATA)` 到 flyout 窗口 → `FlyEv::Data` → `Content::data` | `src/fly_wifi.rs:70-75`；`src/flyout.rs:22,553-559,626,910` |
| `fly_cc` | 部分启动/控制操作 `thread::spawn`；媒体/亮度轮询线程 | 共享状态/`WM_FLY_DATA` | `src/fly_cc.rs:189,279,374,400,457` |
| `fly_battery` | 功耗采样线程 | `PostMessageW(WM_FLY_DATA)` | `src/fly_battery.rs:44-52` |
| `menubar` | `net-watch`、更新 worker、solid 动画 tick | `PostMessageW(WM_UPDATE_DONE)`/`BarEv` 队列 | `src/menubar.rs:226-239,1166-1170` |
| `switcher` | 图标加载线程、pacer 线程、热键线程 | `PostMessageW(WM_SW_*)`；`WM_SW_FRAME` 驱动帧 | `src/switcher.rs:245,263,546,775,919,966` |
| `tray` | 托盘宿主消息循环/回调 | `PostMessageW(WM_FLY_DATA)` 通知 fly_tray | `src/tray.rs:107-145,311` |
| `snow` | 独立线程窗口 | `PostMessageW(WM_SNOW_*)` | `src/snow.rs:194-230` |
| `widget_data` | media worker（2s）、weather worker（按需/30min cache）、文件 mtime cache | `PostMessageW(WM_WIDGET_DATA)` 到 widgets 窗口 → `widgets` 拉取 | `src/widget_data.rs:16,35,104-151,253` |
| `launchpad` / `spotlight` | 图标/应用数据后台加载 | `PostMessageW(WM_FLY_DATA)` 或共享 `Arc` + notify | `src/launchpad.rs:138,201`；`src/spotlight.rs:131,173` |
| `ai_usage` | 后台线程按时间轮询本地日志（电池 30s / 插电 10s） | 写共享状态；UI 通过 `ai_usage::now`/菜单栏刷新读取 | `src/ai_usage.rs:144-166,189` |
| `update` | `start` 启动 20s 后检查，此后每 6h；`install` 在 worker 执行 | 写 `LATEST`/`OUTCOME` Mutex；`PostMessageW(WM_UPDATE_DONE)` 到菜单栏 | `src/update.rs:19-43,59-74,138-145,201-206`；`src/menubar.rs:35,1166-1170` |
| `wireless` | 设备枚举/电池查询线程，2s 轮询 | 共享设备列表，dock/cc 读取 | `src/wireless.rs:94-155` |
| `hang` | 1s ping UI 线程；2s 无响应采样 UI 栈并写 `hang.log`；`report_threads` 异步 | 原子阶段标记 + 线程注册表 | `src/hang.rs:36-69,154-210` |

## 4. 状态机

### 4.1 Flyout 生命周期（`src/flyout.rs`）

- 输入事件 `FlyEv`（`src/flyout.rs:100-114`）经 `Flyout::handle` 分派（`src/flyout.rs:825-910`）：
  - `Move`/`Leave` 更新 hover/鼠标位置；`Down/Up/RightUp/Wheel` 命中 `spots` 并调用 `Content::click/right_click` 等返回 `Cmd`。
  - `Key(0x1B)` 在全屏 stage 先退出全屏，否则 `Content::escape()`，默认 `Cmd::Close`。
  - `Deactivated` 处理失活关闭（窗口面板/面板各有策略）。
  - `Tick` 调 `Content::tick()`；`Data` 调 `Content::data()`。
- `Flyout::open` 选择窗口模式（`Extra::is_window` 用于 Settings 普通窗口，其余 `WS_EX_LAYERED|TOOLWINDOW|TOPMOST`），`open_above` 支持胶囊向上弹出（`src/flyout.rs:632-674`；`src/main.rs:291-321`）。
- 动画由 `anim_tick()` 推进，`App::awake()` 纳入动画判定（`src/main.rs:160-161,1071-1076`）。

### 4.2 胶囊状态槽位 / 输入法按钮（当前活跃改动）

- 状态槽位由 `capsule::status_slots(stats, opts, net, dpi)` 生成，顺序由 `items()` 决定：Tray → [ImeMode 若 `mode.is_some()`] → KeyboardLayout → AI → Battery → Wifi → Apps → Search → ControlCenter → Calendar（`src/capsule.rs:53-65,169-195,291-305`）。
- 点击命中：`dock.rs` 用 `status_slot_at_cursor` 查槽位 → `StatusAction`：
  - `StatusAction::ToggleImeMode` → `Act::ToggleImeMode` → `App::act` 调 `system_stats::toggle_ime_mode()`，成功则 `push(DockEv::Refresh)`（`src/dock.rs:1962-1975`；`src/capsule.rs:75-94`；`src/main.rs:201-205`；`src/system_stats.rs:240-261`）。
  - `StatusAction::Flyout(kind)` → `status_flyout_anchor(kind)` → `Act::Flyout` → `App::toggle_flyout_at` → `Flyout::open_above`（`src/dock.rs:1962-1975,669-686`；`src/main.rs:291-321`）。
- 键盘布局 flyout：`KeyboardLayoutFly::new()` 时 TSF 枚举 profile（`enumerate_profiles` `src/fly_layout.rs:84-139`），`click` 选择 profile 调 `activate_profile` 激活并返回 `Cmd::Close`，`ID_SETTINGS` 返回 `Cmd::Launch("ms-settings:regionlanguage")`（`src/fly_layout.rs:141-181,229-237`）。

### 4.3 Dock 全屏 / 桌面切换状态

- `App::update_fullscreen`：通过 `fullscreen_window`（`src/main.rs:832-847`）和 `fullscreen_rect`（`src/main.rs:849-883`）判断前台是否全屏；每个 dock 调 `set_fullscreen`；全屏开关切换时暂停 genie/snow/widgets，退出全屏时 `taskbar::keep_hidden()`；菜单栏根据 `MenuBarFullscreen` 与 `shell::exclusive_fullscreen()` 决定隐藏（`src/main.rs:226-273`）。
- `App::keep_over_desktop`：Win+D/桌面被升起时把 dock/菜单栏重新置顶、widgets 下放（`src/main.rs:175-192`）。
- `Dock` 全屏 reveal 状态字段 `fs_edge_since`、`fullscreen`、`hidden`（`src/dock.rs:594-601`）；`set_fullscreen` `src/dock.rs:1296`。
- 显示变化：`Ev::Dock(_, DisplayChanged)` 主屏也处理、`DisplaySettled` 触发 `reconcile_displays`（`src/main.rs:587-594`）；`display::dock_monitor` 决定主/副屏归属（`src/display.rs:86-104`）。
