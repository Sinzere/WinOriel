# 模块卡片：Dock 与胶囊

> 来源：`src/dock.rs`, `src/capsule.rs`, `src/menu.rs`, `src/dropfiles.rs`, `src/dock_snow.rs`；配套图 `diagrams/capsule-geometry.mmd`。
>
> **修改前强制**：读 `docs/LESSONS.md` 与根目录 `AGENTS.md`；Dock/胶囊/图标/几何/预览改动必须执行新版 AGENTS 的隔离与验收。

## `src/dock.rs`（God object，最高风险）

- **职责**：主/副屏 dock 窗口；经典 frosted plate / 胶囊三段（应用、资源、状态）；余弦放大、运行点、角标、悬停标签、Trash、拖拽排序/移除、右键菜单、自动隐藏、全屏 reveal、AppBar 预留、badge 轮询、fan/picker 入口、spring loading、Christ­mas 雪、Trash/Downloads tile worker（`src/dock.rs:1-3,538-637`）。
- **关键符号/行号**：`DockEv` 80-109；`Act` 112-127；thread-local `TRACKING/PRIMARY_HWND/SHELLHOOK` 129-133；`glass_key_px` 139-143；`wndproc` 205-?；`create_window` 274；`Item` 296；`start_icon` 449；`Dock` 538-637；`capsule` 641；`status_options` 645；`status_width_now` 649；`status_slot_at_cursor` 657；`status_flyout_anchor` 669-686；`start` 886；`shutdown` 916；`reserve` 948；`update_config` 1012；`persist` 1018；`mirror_config` 1023；`settings_changed` 1041-1104；`set_auto_hide` 1146；`place_on` 1208；`apply_display` 1217；`set_fullscreen` 1296；`refresh` 1509；`fit_window` 1769-1794；`poll_toasts` 1799；`update_badges` 1831；dragging/reorder 1915-1988；`frame_key` 2937-2993；`render_capsule` 3008-3114；经典渲染 `3254-3446`；`on_foreground` 3672；`handle` 3682；`shell_tiles` 3861-3925；测试模块 3968-4180。
- **直接依赖**：`capsule`、`config`、`display`、`menubar`（`Extra`/`Net`）、`system_stats`、`gfx`、`menu`、`shell`、`taskbar`、`tile`、`genie`、`fan`、`picker`、`backdrop`、`dock_snow`、`dropfiles`、`i18n`、`wireless`、`sysctl`、`badges`、`ai_usage`、`main::push`/`Ev`（`src/dock.rs:5-32` + 扫描结果）。
- **被依赖**：`main.rs`、`dropfiles.rs`、`menubar.rs`、`snow.rs`、`picker`?（`picker` 通过 `WM_DOCK_REFRESH` + `fan` 间接）；所有桌面交互最终经由 `Dock::handle`。
- **共享状态/风险**：
  - `items`/`icons` 订单与图标缓存：`Item` 296、字段 550-551、`apply_display` 1217、`refresh` 1509；
  - 胶囊几何字段 `plate_left/w/status_left/w/resource_left/w` 579-584，联动 `capsule::*`、drop zone 2756；
  - `frame_key` 必须包含所有绘制状态，`backdrop_gen` 永远最后一项（`2991`）；`render_capsule` 在 `3086-3091` 做 `key.pop()` 后比较；经典渲染 `3254-3260` 依赖 `only_backdrop`；
  - 配置写入入口多：`update_config`/`persist` 被多处调用（`1012-1021,1148,1595,1988,2141,2152,2160,2372-2413`），会触发 `Config::save`；注意启动/验证可能重排 `Pinned`（`1987` 附近有由 items 重建 `cfg.pinned`）。
  - 后台任务：toast job `poll_toasts` 1799、shell tile worker `shell_tiles` 3861-3925。
- **测试**：12 tests / 3 ignored（`3973-4180`）：左滑 glass key（3973）、Close All 阈值（3986）、点击循环窗口（3999）、环序（4014）、运行点玻璃（4032）、多屏 ignored（4058）、AUMID/共享 exe/profile/launcher 身份（4106-4165）、snapshot ignored（4171/4179）。
- **改动检查**：任何新视觉状态进 `frame_key`；几何变更同步 `fit_window`/hover/锚点/命中/自动隐藏/drop zones；不得改应用列表图标顺序/缓存语义（新版 `AGENTS.md`）。

## `src/capsule.rs`

- **职责**：胶囊任务栏几何与绘制：应用图标胶囊、资源胶囊（CPU/内存）、设备状态胶囊（tray/IME 模式/键盘布局/AI/电池/Wi-Fi/Apps/Search/设置齿轮/Clock）。齿轮槽（沿用内部枚举名 `StatusSlot::ControlCenter`）的图标为齿轮字形、动作为打开/再点关闭 WinOriel 设置窗口（`StatusAction::OpenSettings` → `Act::ToggleSettings`）。
- **关键符号**：常量 `CAPSULE_HEIGHT=38` / `CAPSULE_ICON=22` / `CAPSULE_ICON_GAP=7` / `APPS_CAPSULE_PAD=11` / `CAPSULE_GAP=8`；`StatusSlot` / `StatusAction`（含 `OpenSettings`）与 `action()`；`status_item_boxes` / `resource_item_boxes`（返回胶囊内 item 目标 `(x, w)`）、`status_slots`、`slot_at_in_boxes` / `slot_right_in_boxes`（基于当前显示框的命中与右缘锚点）；绘制 `draw_resource_capsule(pm, base, CapsuleRect, stats, dpi, pos)` 与 `draw_status_capsule(pm, base, &StatusCapsulePaint)` 均接收外部传入的胶囊宽度和各 item 当前位置（`pos` 为空或长度不符时回退静态布局）。`dock.rs` 中 `status_item_boxes` / `resource_item_boxes` 字段缓存当前帧动画框，由 `step_status_boxes` / `step_xy_boxes` 缓动推进；`dock.rs` 的 `status_slot_at_cursor` 和 `status_flyout_anchor` 读取这份缓存框，保证绘制、悬停、命中与锚点一致；新框值已纳入 `frame_key`（位于 `backdrop_gen` 之前）。
- **直接依赖**：`menubar`（`Extra`/`Net`）、`system_stats`（`SystemStats`/`InputMethod`/`InputIcon`）、`ai_usage`、`fly_ai`、`i18n`、`gfx`、Win32 Shell/WindowsAndMessaging（`SHDefExtractIconW`/`DestroyIcon`）。
- **被依赖**：`dock.rs`（宽度/槽位/命中/锚点/绘制/frame_key）。
- **共享状态/风险**：`items()` 顺序决定槽位顺序与宽度；`ImeMode` 槽位始终挂载——输入法 `mode` 为 `None`（如系统面板抢焦点或纯英文键盘）时以 `disabled: true` 显示固定宽度的小叉占位（`item_width` 用 `"中"` 的宽度），不再删槽位导致胶囊变短。第三方 IME 图标按 `(file,index,px)` 线程本地缓存，宽度固定 `ICON_SIZE`。槽位数变化时 `step_*` 一次性对齐数组长度并缓动外宽。
- **测试**：13 tests / 1 ignored（`684-900`）：资源/状态宽度 706-756、空统计、槽位覆盖 772、第三方 IME 图标宽度/槽位、IME 按钮顺序/命中/action 788、英文布局隐藏 mode 808、文本宽度 819、side inset 829、snapshot ignored 840。

## `src/menu.rs`

- **职责**：自绘 macOS 风格弹出菜单；模态消息循环返回 `Entry`/`MenuResult`；支持快捷键提示/对勾/锚点定位（`src/menu.rs:1-3,17-55,175-188`）。
- **关键符号**：`Entry` 17、`Anchor` 55、`MenuResult` 175、`popup` 181、`bar_popup` 188。
- **直接依赖**：`gfx`、`i18n`；被 `dock.rs`（右键菜单）、`menubar.rs`（顶部菜单）、`widgets.rs`（组件菜单）使用。
- **共享/风险**：菜单运行自己的消息循环（模态），不要在菜单回调中做重入状态修改；自绘命中/DPI 与 menu scale 相关。
- **测试**：无 `#[test]`，靠 UI 实机回归。

## `src/dropfiles.rs`

- **职责**：在 dock 窗口注册 OLE drop target；拖入文件经 `Zone` 映射到应用图标/Trash；图标间距/分隔条显示禁止落点；只入队事件由 dock 决定（`src/dropfiles.rs:1-3,28-38,117-187`）。
- **关键符号**：`Zone` 28、`set_zones` 38、`register` 117、`unregister` 124、`open_with` 165、`recycle` 187。
- **直接依赖**：`shell`、`dock`（事件/DockEv），通过 `crate::push(Ev::Dock(...))` 入队（`src/dropfiles.rs:82-108`）。
- **被依赖**：`main.rs` 启动/退出注册注销（`src/main.rs:970,1099`）；`dock.rs` 发布 zones（`src/dock.rs:2756` 附近）。
- **共享/风险**：COM/OLE，必须在 UI 线程（STA）；OLE 注册/注销生命周期与窗口销毁顺序相关；拖到图标/Trash 可能触发 shell 操作。无测试。
- **改动检查**：改动 dock item 几何/顺序时同步 `set_zones`；实机拖放需精确坐标，不得乱点应用图标（AGENTS）。

## `src/dock_snow.rs`

- **职责**：圣诞积雪沿 dock 顶边堆积/渲染/被指针铲雪/慢慢重长（`src/dock_snow.rs:1-3,16-56`）。
- **关键符号**：`GROW_MS` 16、`Pile` 39、`Plate` 56。
- **直接依赖**：`gfx`；被 `dock.rs` 持有 `snow: Pile`（`src/dock.rs:629`）并纳入 `frame_key`（`2957`）。
- **风险/测试**：状态包含 `Pile.gen`，必须影响帧缓存；2 tests / 1 ignored snapshot（`398,447`）。
