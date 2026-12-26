# 05 典型改动配方与验收清单

> 每条配方列出“主改文件 → 联动文件 → 必读/必测 → 红线”。同步机器可读版本见 `routes.json`。

## 0. 所有改动的通用前置/收尾（来自新版 `AGENTS.md`）

### 动手前

1. 先读 `docs/LESSONS.md` 与根目录 `AGENTS.md`（Dock/胶囊/图标/预览/菜单栏布局改动强制）。
2. 执行 `git status` / `git diff` 确认基线并保留用户未提交改动；不得覆盖/回退/重排无关文件。
3. 列出允许修改文件清单、禁止改动的区域，以及共享结构影响面：`Item` 顺序、状态槽位枚举、`frame_key`、`Pinned`/`Recent` 配置、图标缓存、几何计算等。
4. 需求不明确先停下来问用户，不自行假设行为。

### 真实环境隔离（涉及启动 exe 的实机验证）

- **禁止**把真实 `%APPDATA%\WinOriel\config.json` 当测试数据；验证前必须备份并记录 SHA-256，验证后逐字节比对并恢复原文件（`src/config.rs:229-241` 是真实路径）。
- 预期启动/退出副作用：`src/main.rs:963-965` 在 capsule 模式下调用 `sync_windows_taskbar_pins()`，有变化就 `cfg.save()`，会重排并写回 `Pinned`（`src/config.rs:537-548`）；`Recent`、`seen.json` 也可能变化。必须显式核对差异并还原非预期变化。
- 禁止盲坐标合成鼠标/键盘事件在真实桌面乱点；实机交互只能使用**精确目标坐标**，且必须避开应用列表胶囊图标、拖拽区、分隔条、右键菜单；不得点击/拖拽/升级/移除任何应用图标。
- 停止正在运行的 WinOriel 前先正常退出或 `--restore` 恢复任务栏；禁止把强杀进程当常规测试步骤。验证后恢复桌面、任务栏、鼠标位置和应用运行状态。
- 发现误改非目标区域或用户配置：立即停止后续改动，先恢复现场，再在最终回复明确写事故、影响范围、恢复结果。

### 完成前验收（缺一不可）

1. `cargo test --locked --target x86_64-pc-windows-gnu` 全部通过。
2. `cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets` 不新增告警。
3. 实机验证做**改动前后截图对比**，逐一检查三块胶囊：
   - 应用列表胶囊：每个图标顺序、图标、名称/tooltip、运行点、无空白槽位、无重复/错位、无 `shell:AppsFolder\` 原始路径；
   - 资源胶囊（CPU/内存）；
   - 状态胶囊（含新增区域）。
   - 只测新功能不算验收。
4. 对比验证前后 `%APPDATA%\WinOriel\config.json`，确认 `Pinned`、`Recent` 和所有未知键完全一致；不一致立即还原并在交付说明原因。
5. `git diff` / `git status` 复核只修改目标文件，无无关改动。

---

## 1. 新增设置项（`add-setting`）

**主改**：
- `src/config.rs`：在 `Config` 结构加字段（`src/config.rs:5-121`）、默认值（`308-381`）、`from_value` 读取/clamp（`404-529`）、`to_value` 写出（`550-613`）。
- `src/fly_settings.rs`：`Key` 加变体（`20-82`）、`ALL` 数组（`731`）、`id_of`（`740`）、`apply` 分支（`116-257`）、`value_of`（`670`）、设置 UI `Row`/`draw`/`click`（`289-295,816+`）、必要时 `needs_restart`/`restart_state`（`279-287`）。
- `src/main.rs::on_settings`：加入运行时副作用分发（`422-535`）。
- `src/i18n.rs`：新增英文/印尼/中文文案（`id()`/`zh()`，`50-74`）；注意 `fmt!` 只有 en/zh 两分支（`59-69`）。
- `CHANGELOG.md`：记到 `[Unreleased]`。

**联动**：
- 若设置影响绘制/几何/缓存：加入 `Dock::frame_key`（`src/dock.rs:2937-2993`，保持 `backdrop_gen` 最后一项）与 `settings_changed` 分支（`1041-1104`）。
- 若涉及多屏/配置持久化：`App::sync_config` / `Dock::mirror_config` 检查（`src/main.rs:562-574`；`src/dock.rs:1023-1033`）。
- 若涉及默认/重置：`defaults_differing`/`reset_animations`（`src/fly_settings.rs:259-277`）。

**测试**：
- `src/config.rs` round-trip/default/clamp/unknown-key 测试（`748-940`）。
- `src/fly_settings.rs`：`every_key_has_an_id`（`1118`）、`switches_toggle_and_sliders_clamp`（`1044`）、`reset_all_brings_every_setting_back`（`1076`）；若新增 UI 截图对比 ignored `snapshot`（`1129`）。

## 2. 新增/修改胶囊状态槽（`capsule-status-slot` / `capsule-input-method`）

**主改**：
- `src/system_stats.rs`：若引入新采样字段，扩展 `SystemStats`/`Sampler::sample`（`src/system_stats.rs:42-51,268-289`）；当前输入法实现看 `InputMethod`（32-40）、标签/切换（158-261）。
- `src/capsule.rs`：`StatusSlot`（`53-65`）、`StatusAction`（`68-73`）、`StatusSlot::extra/action`（`75-94`）、`items()`（169-195）、`item_width`、绘制 `draw_status_capsule`（598）、`status_width`/`status_slots`/`status_slot_at`（285-312）。
- `src/dock.rs`：点击命中 `status_slot_at_cursor`（`657`）、`status_flyout_anchor`（`669-686`）、点击动作（`1962-1975`）、悬停 `status_hover`、`frame_key` 的槽位与状态字段（`2937-2993`，含 2971-2991）、`fit_window`（`1769-1794`）、`render_capsule`（`3008-3114`）。
- 若对应菜单栏入口：`src/menubar.rs::Extra`（`84-95` 及所有 match）、`src/main.rs` `toggle_flyout_at`（`297-308`）、`src/fly_layout.rs` 或对应 `fly_*.rs`。

**红线**：
- 不得改变应用列表胶囊 `items` 顺序、图标解析/缓存/命中/悬停/`frame_key` 语义（新版 `AGENTS.md`）。
- 新增视觉状态必须进 `frame_key`；`backdrop_gen` 必须保持最后一项（`src/dock.rs:2991,3086-3091,3254-3260`）。
- 同步检查绘制、点击命中、悬停、飞窗锚点、自动隐藏、`fit_window`、资源/状态胶囊宽度及窗口预留（`docs/LESSONS.md:39-52`）。

**测试**：
- `src/capsule.rs:684-864`：槽位覆盖、宽度/最小高度、IME 按钮顺序/命中/action、英文布局隐藏 mode 但保留 layout（788-826）。
- `src/system_stats.rs:294-400`：标签/中英切换/状态变化使帧失效。
- `src/fly_layout.rs:240-289`：profile 过滤/激活/设置页跳转。
- 实机：**三块胶囊全量截图对比** + config 差异核对。

## 3. 新增菜单栏 Extra / 面板（`add-menubar-extra`）

1. `src/menubar.rs`：`Extra` 加变体（`84-95`）；`centred()`/`is_window()`（`97-107`）；所有 `match Extra` 的槽位/菜单绘制/点击（参考 `src/menubar.rs:877-878` 的 `KeyboardLayout` 分支和 `extra_span`）。
2. `src/main.rs`：`App::toggle_flyout_at` 面板构造（`297-308`）；`open_settings`/窗口类面板模式参考（`350-384`）。
3. `src/capsule.rs`：`StatusSlot`/`StatusAction` 映射（`53-95`）、`items()` 根据配置/状态插入条目（`169-195`）。
4. `src/dock.rs`：`status_flyout_anchor` 映射（`669-686`）、点击分发（`1962-1975`）、`frame_key` hover_code/槽位（`2971-2991`）。
5. `src/flyout.rs`：新面板实现 `Content`（`510-594`）；面板文件 `src/fly_*.rs` 作为独立文件在 `src/main.rs` 声明 `mod`（`src/main.rs:22-33`）。
6. `src/flyout.rs` 的 `Flyout::open`/`open_above` 与窗口模式（`632-674`）。

**测试**：`capsule.rs:772-816`（槽位覆盖/命中/action）；若面板有快照测试加 ignored snapshot；新枚举必须编译通过全部穷尽 `match`（Rust 编译器即第一道契约）。

## 4. 修改胶囊/经典布局几何（`dock-capsule-geometry`）

- 先读 `docs/LESSONS.md:39-57`。涉及文件：
  - `src/capsule.rs` 常量/`resource_width`/`status_width`/`status_slots`/`status_slot_at`/三段绘制（`14-24,275-312,552-598`）。
  - `src/dock.rs` 几何字段 `plate_left/w`、`status_left/w`、`resource_left/w`（`579-584`），`status_width_now`/`status_slot_at_cursor`/`status_flyout_anchor`（`645-686`），`fit_window`（`1769-1794`），自动隐藏 hover/`Edge`（`2593` 附近、`1146+`），`frame_key`（`2937-2993`），`render_capsule`（`3008-3114`），`drawn` 缓存。
  - `src/dropfiles.rs` `set_zones` 通过 `items` 几何发布落点（`src/dock.rs:2756` 附近；`src/dropfiles.rs:38`）。
- 检查清单：绘制 ↔ 命中 ↔ hover ↔ 飞窗锚点 ↔ 自动隐藏 ↔ `fit_window` ↔ `frame_key` ↔ 资源/状态胶囊宽度/窗口预留全部一致（`docs/LESSONS.md:39-52`）。

## 5. 修改窗口预览（`window-previews`）

- 先读 `docs/LESSONS.md:24-32`。
- 主改：`src/dock.rs` 预览入口/`FAN_DWELL`/`SPRING_DWELL`/`fan_hover`/`spring` 字段（`src/dock.rs:62-65,624-627`，`handle` 中 `DockEv::FanPick`/`Refresh`）；`src/fan.rs`（`Request` 25、`WM_FAN_PICK` 44、`start` 661、几何/命中/绘制）；`src/picker.rs`（`WM_DOCK_REFRESH` 28、`start` 814、DWM 缩略图/关闭按钮）；`src/genie.rs` 恢复入口。
- 线程注意：fan/picker 有独立窗口线程（`src/fan.rs:661-662`；`src/picker.rs:814-815`），`main.rs` 无条件启动两者（`src/main.rs:1003-1005`）；不要让预览生命周期误绑 `AppSwitcher`（`docs/LESSONS.md:24-27`）。
- 测试：`src/fan.rs:722-871`、`src/picker.rs:876-1074`；忽略的 snapshot 需实机。

## 6. 修改图标 / `Pinned` / 任务栏固定项（`pinned-icons`）

- 涉及文件：`src/shell.rs`（`normalize_path` 61-91、`taskbar_pin_specs` 118-147、`is_taskbar_pin_spec` 149-153、`shortcut_identity` 196、`window_identity` 218、`icon` 244、`display_name` 229）；`src/config.rs`（`sync_windows_taskbar_pins` 540-548、`pin_identity` 663-690、`same_identity` 692-708、`merge_taskbar_pins_with` 714-746）；`src/dock.rs`（`Item`/`icons` 缓存、`apply_display` 1217、`refresh` 1509、`reload_icon`、`best_pinned_match` 相关）；`src/capsule.rs` 应用胶囊绘制/过滤（`README.md:14-15`，`CHANGELOG.md:16-20`）。
- 红线：不得通过修改用户配置来修显示；启动时 `sync_windows_taskbar_pins` 会写 `Pinned`（`src/main.rs:963-965`），实机验证必须备份/核对/恢复配置；不得改变非目标胶囊图标的顺序/tooltip/缓存。
- 测试：`src/config.rs:863-885`（pin 合并顺序/去重）；`src/dock.rs:4106-4165`（AUMID 优先、共享 exe 歧义、profile 匹配、launcher 回退）；`src/shell.rs:742-925`。

## 7. 新增/修改文案（`i18n`）

- `src/i18n.rs`：英文源码串为 key，添加到 `id()` 与 `zh()` 表（`src/i18n.rs:50-56,76+`）；`fmt!` 宏仅 `ZhCn` vs 英文，印尼语目前走英文格式分支（`src/i18n.rs:59-69`）；`fill` 处理单 `{}` 模板（`72-74`）。
- 调用方需统一用 `i18n::t`/`fmt!`/`fill`；`t` 找不到时回退英文（`src/i18n.rs:1-2`）。
- 测试：`src/i18n.rs:865-915`（至少抽查新 key 在 id/zh 存在）、`951-964`（时间格式）。
- 注意：28 文件 / 255 引用，改函数签名或返回类型影响面大。

## 8. 修改桌面组件（`widgets`）

- schema/迁移：`src/widget_cfg.rs`（`KINDS` 8-21、`Tile`/`WidgetCfg` 95-146、`from_config` 165-220、`to_value` 226-240、`pack` 265-302）。
- 绘制/交互：`src/widgets.rs`（`start` 1665、`set_raised` 68、`reload` 79、`pause` 88、绘制/右键菜单/编辑入口）。
- 编辑窗口：`src/fly_widgets.rs`（`EditWidgets` 35、`impl Content` 317）；通过 `Ev::Settings(Change::EditWidgets)` 打开（`src/widgets.rs:1401,1526-1534`）。
- 保存：`WidgetCfg::save` → `config::save_key("Widgets")`（`src/widget_cfg.rs:243-244`；`src/config.rs:652-661`）；`Config::save` 保存前保护 4 个 widget key（`src/config.rs:617-627`）。
- 数据：`src/widget_data.rs`（媒体/天气/notes/tasks）；网络只走 Open-Meteo 可关闭。
- 测试：`src/widget_cfg.rs:304-350`、`src/widget_data.rs:418-450`、`src/widgets.rs:1713-1785`（多数 ignored snapshot/live）。

## 9. 修改更新/网络（`update-network`）

- `src/update.rs`：GitHub check/install 下载校验/替换（`src/update.rs:59-129,201-206`）；版本比较 `parse`/`newer`（`45-56`）；SHA-256（`153+`）；测试仅 SHA-256 已知向量 + 版本比较非 ignored，live 下载/检查 ignored（`211-255`）。
- `src/claude_oauth.rs`：Claude 凭据/usage API/共用 WinHTTP（`src/claude_oauth.rs:1-105`）；token 只在请求头发给 `api.anthropic.com`，不刷新 token。
- `src/widget_data.rs`：Open-Meteo（`src/widget_data.rs:207-236`）；`src/spotlight.rs:481` Google 搜索。
- `src/menubar.rs`/`src/fly_settings.rs` 读取 `update::available`/`take_install` 展示与重启（`src/main.rs` `BarAct::Restart`/`Change::Restart` 走 `restart()` `src/main.rs:764-769`）。
- 隐私边界：无遥测，只这三类网络 + 用户点击 Web 搜索（`README.md:210-218`）。

## 10. 修改任务栏 / 退出 / watchdog（`taskbar-exit`）

- `src/taskbar.rs`：识别 Explorer 所有者、`Shell_TrayWnd`/`Shell_SecondaryTrayWnd`、AppBar 消息验证、`hide`/`keep_hidden`/`restore`（`26-31,63-93,105-181`）。
- `src/main.rs`：panic hook 恢复任务栏（`906-913`）、`--restore`（`900-905`）、单实例/restart（`914-939`）、启动隐藏（`966-968`）、退出恢复+`TerminateProcess`（`1088-1118`）。
- `src/hang.rs`：UI 卡死 2s 采样写 `hang.log`（`1-5,43-69,124-210`）；`backdrop` 等 worker 调 `hang::register`（`src/hang.rs:154-166`）。
- 风险：无法自动化验证；实机必须正常退出/恢复任务栏，禁止常规强杀；改动后检查 `--restore` 路径与桌面状态。

## 11. 测试与验收速查（`test-map`）

- 命令：`cargo test --locked --target x86_64-pc-windows-gnu`（`README.md:109-115`）。
- 总计 **167 tests / 39 ignored / 36 文件**；按文件分布见 `modules/config-i18n-test.md` 与 `graph.json`。
- 发布工作流仅构建发布（`.github/workflows/release.yml:37-47`），无自动测试 job；不要依赖 CI 发现回归。
- 测试缺口：`backdrop.rs`、`taskbar.rs`、`hang.rs`、`power.rs`、`sysctl.rs`、`badges.rs`、`dropfiles.rs`、`menu.rs`、`tile.rs` 无 `#[test]`；`genie_gpu.rs` 仅测试辅助；genie 多数 live/bench ignored。
