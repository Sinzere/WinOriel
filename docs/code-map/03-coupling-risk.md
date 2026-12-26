# 03 耦合、风险与改动影响半径

> 配套图：`diagrams/capsule-geometry.mmd`、`diagrams/module-dependency.mmd`
>
> 强制前置阅读：`docs/LESSONS.md` 全文 + 根目录 `AGENTS.md`（尤其“强制行为准则”与完成前验收）。

## 1. 静态耦合扫描（近似 fan-in）

方法：对 `src/**/*.rs` 扫描 `crate::<module>` 引用，统计“引用该模块的文件数 / 引用次数”。这是静态近似，不含经 `main.rs` 的模块分发与通过 `use` 间接调用，但足以识别高 fan-in 节点。

| 模块 | 文件数 | 引用次数 | 说明 | 关键证据 |
| --- | ---: | ---: | --- | --- |
| `i18n` | 28 | 255 | 所有界面文案经 `t/fmt`；漏词条静默回退英文 | `src/i18n.rs:1-2,50-74` |
| `gfx` | 27 | 58 | 所有绘制依赖 `Surface/Font/Pixmap/blur/text` 约定 | `src/gfx.rs:1-3,387-440` |
| `shell` | 16 | 40 | 窗口身份/图标/启动/快捷方式被 dock、config、widgets 等共用 | `src/shell.rs:61-153,555-571,702-739` |
| `config` | 14 | 30 | 多屏 dock、设置、组件、更新共享配置 schema 与保存 | `src/config.rs:404-632` |
| `flyout` | 15 | 29 | 12 个面板实现 `Content`，统一窗口/命中/动画 | `src/flyout.rs:510-594,666` |
| `menubar` | 5 | 23 | `Extra` 被 main/dock/capsule/flyout 等穷举匹配 | `src/menubar.rs:84-95` |
| `ai_usage` | 6 | 19 | capsule/menubar/fly_ai/widgets 读取同一用量状态 | `src/ai_usage.rs:127-189` |
| `wireless` | 2 | 17 | dock 无线电池 tile 与 fly_cc 共享设备集合 | `src/wireless.rs:94-104,839-975` |
| `update` | 2 | 12 | menubar 与 fly_settings 共享更新状态 | `src/update.rs:19-79,201` |
| `taskbar` | 3 | 10 | dock/menubar/tray 和启动/退出路径共享隐藏状态 | `src/taskbar.rs:138-181` |
| `genie` | 5 | 10 | dock/fan/picker/switcher/genie_gpu 共享动画入口 | `src/genie.rs:38-136,838` |

> 说明：`main.rs` 不通过 `crate::<mod>` 使用多数模块，而是顶层 `mod` + 直接名称，因此上表低估了 `main` 的中心度；`main` 的实际分发面覆盖启动、事件、设置与所有 flyout。

## 2. 共享结构影响矩阵（改动必查）

| 共享结构 | 定义/核心位置 | 读写/消费方 | 失效模式 | 修改必须同步检查 |
| --- | --- | --- | --- | --- |
| `Dock.items` 顺序与图标缓存 | `struct Item` `src/dock.rs:296`; `items` 字段 `src/dock.rs:550`; `apply_display` `src/dock.rs:1217`; `refresh` `src/dock.rs:1509` | `dock.rs`、`config.rs` Pinned、`shell.rs` 图标/身份、`capsule.rs` 应用胶囊绘制 | 空白图标、缺图标、tooltip 显示 `shell:AppsFolder\...`、顺序错乱、运行窗口拆成两个图标 | 实机对比应用列表胶囊每个图标的顺序/图标/tooltip/运行点/空白槽位；核对 `Pinned` 配置未变（新版 `AGENTS.md`） |
| 胶囊状态槽位与几何 | `CAPSULE_*` `src/capsule.rs:14-24`; `StatusSlot` 53; `status_width` 285; `status_slots` 291; `status_slot_at` 307; `draw_status_capsule` 598 | `dock.rs` 绘制/点击/悬停/锚点/`fit_window`/`frame_key`；`menubar.rs::Extra`；`system_stats.rs` | 点击错位、飞窗锚点偏、窗口宽度不足/裁切、自动隐藏 hover 区域错误 | 同步检查绘制、命中、悬停、`status_flyout_anchor`、自动隐藏、`fit_window`、`frame_key`、资源/状态胶囊宽度及窗口预留（`src/dock.rs:645-686,1769-1794,2937-2993,3008-3114`；`docs/LESSONS.md:39-52`） |
| `frame_key` / `drawn` 帧缓存 | `frame_key` `src/dock.rs:2937-2993`; `drawn` 字段 `src/dock.rs:553` | `render_capsule` `src/dock.rs:3086-3091`; 经典渲染 `src/dock.rs:3254-3260,3299-3446` | 状态变了但画面不刷新；或只刷局部时误判 | 新增视觉状态必须纳入 key；`backdrop_gen` 必须保持最后一项；`render_capsule` 依赖 `pop()` 移除最后一项；经典模式依赖 `only_backdrop` 只比较最后一项；`settings_changed`/`apply_display`/`persist` 等重建路径同步（`docs/LESSONS.md:54-57`；新版 `AGENTS.md`） |
| `Config` schema / `Pinned` / `Recent` / `extra` | `Config` `src/config.rs:6-121`; 默认 308; `from_value` 404; `to_value` 550; `save` 615; `save_key` 652 | `dock.rs` `persist`/`update_config`；`main.rs::on_settings`/`sync_config`；`fly_settings.rs`；`widget_cfg.rs`；`hang.rs`/`badges.rs` | 真实用户配置被重排/覆盖、丢未知键、Widgets 布局被旧副本覆盖、多个 dock 副本不一致 | 改动/验证前备份 `%APPDATA%\WinOriel\config.json` 并记 SHA-256；核对 `Pinned`/`Recent`/未知键逐字节一致；注意启动 `sync_windows_taskbar_pins` 会写回 `Pinned`（`src/main.rs:963-965`；`src/config.rs:537-548`） |
| 菜单栏 `Extra` 穷举与 `Content` 接口 | `Extra` `src/menubar.rs:84-95`; `Content` `src/flyout.rs:510-594`; `Cmd` 117 | `main.rs` flyout 构造 `src/main.rs:297-308`; `capsule.rs` 槽位 53-94; `dock.rs` 锚点 669-686 / 点击 1962-1975; `menubar.rs` 槽位 | 新增枚举变体漏改某处 `match` 编译失败或运行时缺失；面板宽度/命中不一致 | 新增/改名 `Extra` 或 `StatusSlot` 时全仓搜索 `Extra::`、`StatusSlot::`、`status_slots`、`status_flyout_anchor`、`toggle_flyout_at`；当前 `KeyboardLayout` 即跨 6 文件（`src/fly_layout.rs`、`main.rs`、`menubar.rs`、`capsule.rs`、`dock.rs`、`Cargo.toml`） |
| `EVENTS` 线程本地 UI 队列 | `EVENTS`/`push` `src/main.rs:85-106`; `App::handle` `src/main.rs:585-720`; 主循环 1024-1087 | 所有窗口过程；后台 worker 经 `PostMessageW(WM_APP+N)` 回投（如 `src/fly_wifi.rs:70-76`、`src/flyout.rs:596-630`、`src/backdrop.rs:37,167-196`） | worker 直接 `push` 导致事件进入错误线程本地队列，UI 无响应或状态竞争 | 新后台任务必须用 `PostMessageW` 到 UI 窗口（或 Mutex+轮询），不得从 worker 直接调用 `push`/Win32 UI；`hang::register` 登记可能被 UI 等待的线程（`src/hang.rs:154-166`） |
| `i18n` 词条与 `fmt!` | `t`/`fill`/`fmt!` `src/i18n.rs:50-74`; `LANGUAGES` 14 | 28 个文件 255 处 | 新增文案漏 id/zh；`fmt!` 只有英文/中文两分支，印尼语走英文格式串 | 新增英文 key 同时在 `id()` 与 `zh()` 加条目；`fmt!` 宏目前仅比较 `ZhCn` 否则英文（`src/i18n.rs:59-67`）；测试补到 `i18n.rs` 列表（`src/i18n.rs:881-900`） |
| 任务栏隐藏/恢复与退出 | `hide` `src/taskbar.rs:138-159`; `keep_hidden` 162; `restore` 169; panic hook `src/main.rs:906-913`; `--restore` 900-905; `TerminateProcess` 1103-1118 | Explorer shell、tray host、全屏切换、更新重启 | 任务栏不恢复/闪烁/被误显示；强杀后桌面无任务栏；退出卡死 | 改动退出/启动路径必须实机验证正常退出与 `--restore`；验证后恢复任务栏/桌面/鼠标/应用状态（新版 `AGENTS.md`；`README.md:119-125`） |
| Shell 身份匹配 | `normalize_path` `src/shell.rs:61-91`; `taskbar_pin_specs` 131; `shortcut_identity` 196; `window_identity` 218; `new_window_plan` 715 | `config.rs` pin 合并、`dock.rs` 图标/窗口映射、`launchpad`/`spotlight`/`widgets` | 同一应用重复图标、运行窗口错配、tooltip 原始路径、新窗口策略错误 | 按 AUMID → 规范化 exe → profile → launcher 规则验证；`docs/LESSONS.md:67-70` 记录过原生解析与身份 tie 事故 |
| genie / backdrop 系统边界 | `genie.rs:1-44,738-744,1021`; `genie_gpu.rs:1-2,88-104`; `backdrop.rs:1-4,37,47,84-196` | GPU/DWM/Windows.Graphics.Capture/WH_MOUSE_LL | 驱动卡死、genie 闪烁/不恢复、Live Glass 黑块或卡顿、强杀残留 | 多数 genie 测试 ignored/live（`src/genie.rs:1613-1812`），backdrop 无单测；改动必须实机验证并检查 hang.log；`LiveGlass` 可关闭降级（`README.md:208`） |

## 3. 高风险模块排行

| 排名 | 模块 | 为什么高风险 | 关键行号 | 测试/验证状态 |
| ---: | --- | --- | --- | --- |
| 1 | `src/dock.rs`（God object） | 同时持有配置、Shell、items/图标缓存、绘制缓存、backdrop、几何、auto-hide、拖拽、badges、fan/spring、snow、tile worker；配置写入、几何、帧缓存多个隐式不变量都汇聚于此 | `src/dock.rs:538-637` 字段；`1041-1104` settings_changed；`1217` apply_display；`1769-1794` fit_window；`2937-2993` frame_key；`3008-3114` render_capsule；`3682` handle | 12 tests，3 ignored；核心 UI/几何很多 ignored snapshot/live（`src/dock.rs:3973-4180`） |
| 2 | `src/main.rs` + `src/config.rs` | 进程级启动/退出/单实例/任务栏恢复/`TerminateProcess`；thread-local 事件队列；手写配置双向映射、迁移、原子写、widget 键合并、多屏配置镜像 | `src/main.rs:71-106,422-574,585-720,899-1118`；`src/config.rs:229-241,383-402,404-529,537-548,550-661` | config 13 tests；main 仅 1 ignored 多屏测试（`src/main.rs:729-761`） |
| 3 | `src/capsule.rs` + `src/menubar.rs` + `src/flyout.rs` + 相关 match | 枚举穷举 + 共享几何 + 面板接口扩散；新增一个状态/Extra 会同时影响绘制、命中、飞窗锚点、fit_window、frame_key、Content 实现 | `src/capsule.rs:53-95,169-195,285-312,598`；`src/menubar.rs:84-95`；`src/flyout.rs:100-133,510-594,666`；`src/dock.rs:657-686,1769-1794,1962-1975,2937-2993` | capsule 12 tests，1 ignored；flyout 2 tests，1 ignored；fly_cc/fly_wifi/fly_widgets 多为 ignored snapshot/live |
| 4 | `src/taskbar.rs` / `src/tray.rs` | 注册/隐藏/恢复 Explorer `Shell_TrayWnd`，tray 临时注册自己的同名窗口并广播 `TaskbarCreated`；与安全/桌面体验直接相关 | `src/taskbar.rs:26-31,63-93,105-114,138-181`；`src/tray.rs:1-3,107-145`；`src/main.rs:900-913,966-968,1100` | 无 `#[cfg(test)]`；只能实机回归，必须正常退出/`--restore` 并恢复桌面 |
| 5 | `src/genie.rs` / `src/genie_gpu.rs` / `src/backdrop.rs` | 低层鼠标钩子、并行栅格化、D3D11/DirectComposition、WGC 捕获、多线程 COM 与帧同步；驱动差异大 | `src/genie.rs:1-44,738-744,873-1021`；`src/genie_gpu.rs:1-2,88-104`；`src/backdrop.rs:1-4,37,47,153-196,475` | genie 9 tests 中 7 ignored；genie_gpu 无测试；backdrop 无测试 |
| 6 | `src/shell.rs` | 窗口/快捷方式身份、图标提取、启动、激活、新窗口策略是很多模块基础；路径/AppsFolder/launcher 边界脆弱 | `src/shell.rs:61-153,196-244,388-401,555-571,702-739` | 8 tests（2 ignored），覆盖 profile 解析、新窗口策略、命令拆分；实机 AppsFolder/快捷方式仍需回归 |
| 7 | `src/i18n.rs` + 测试/发布 | 最高 fan-in；漏翻译静默回退；`fmt!` 印尼语分支缺失；发布 CI 不跑测试，39 个 ignored 测试依赖实机/人工 | `src/i18n.rs:1-2,50-74,881-914`；`.github/workflows/release.yml:5-47` | 5 tests，仅抽查部分词条；发布 job 只有 build 无 test |

## 4. 与新版 `AGENTS.md` 对齐的硬约束摘要

- **动手前**：先读 `docs/LESSONS.md` + `AGENTS.md`；执行 `git status`/`git diff` 保留用户未提交改动；列出允许修改文件、禁止区域、共享结构影响面；需求不清先问。
- **真实环境隔离**：禁止把真实 `%APPDATA%\WinOriel\config.json` 当测试数据；任何启动 exe 的实机验证前备份 config 并记录 SHA-256，结束后逐字节比对并恢复；注意 `sync_windows_taskbar_pins` 会重排并保存 `Pinned`，`Recent`、`seen.json` 也可能变动。
- **禁止盲坐标点击**：实机交互必须使用精确目标坐标，避开应用列表胶囊图标、拖拽区、分隔条、右键菜单；不得点击/拖拽/升级/移除任何应用图标；停进程先正常退出或 `--restore`，禁止把强杀当常规步骤；验证后恢复桌面、任务栏、鼠标位置和应用状态。
- **改动隔离**：新增状态胶囊项不得改变应用列表胶囊 `items` 顺序、图标解析/缓存/命中/悬停/`frame_key` 语义；不顺手重构共享枚举/布局/图标缓存/配置迁移；新增枚举补全所有穷尽 `match`；新增绘制状态进 `frame_key` 且 `backdrop_gen` 保持最后一项；修改胶囊几何同步检查并测试绘制/命中/悬停/飞锚点/自动隐藏/`fit_window`/`frame_key`/资源状态宽度及窗口预留；不靠改用户配置修显示问题，保留未知键。
- **完成前验收（缺一不可）**：① `cargo test --locked --target x86_64-pc-windows-gnu` 全过；② `cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets` 不新增告警；③ 实机改动前后截图对比，逐项检查**三块胶囊**（应用列表胶囊每个图标顺序/图标/名称或 tooltip/运行点/无空白/无重复错位/无 `shell:AppsFolder\` 原始路径；资源胶囊；状态胶囊含新增区），只测新功能不算验收；④ 对比验证前后 `config.json`，`Pinned`、`Recent`、所有未知键完全一致，否则立即还原并交付说明原因；⑤ `git diff`/`git status` 复核只有目标文件变化。
- **禁止事项**：禁止只凭单测或只截状态胶囊宣称完成；禁止验证中改应用列表胶囊图标/顺序/配置；禁止不备份/不核对/不恢复真实配置；禁止用“重启/强杀再试”代替定位根因；发现误改立即停止、先恢复现场，并在最终回复明确事故、影响范围、恢复结果。
