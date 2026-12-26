# WinOriel 项目地图 / Project Code Map

本目录把 WinOriel 的 48 个源文件、核心类型、事件/数据契约、测试映射和高风险共享结构组织成可查询的网络图。目标：**AI 或开发者拿到一个改动需求时，先定位入口文件，再沿着图找出联动文件、测试和红线区域，而不是盲改。**

> 快照时间：2026-12-26；基线：分支 `winoriel`，HEAD `6d40fb6`，工作树含未提交输入法/键盘布局改动。所有行号以当前工作树为准，改代码后请同步更新对应卡片与 `graph.json`。

## 推荐查询顺序（给 AI 的最短路径）

1. **先看任务路由**：`routes.json` —— 按“新增设置 / 新增胶囊状态槽 / 改菜单栏 Extra / 改窗口预览 / 改图标或固定项 / 改文案 / 改任务栏或退出 / 改网络更新”查主改文件、联动文件和必测项。
2. **再看全局结构**：`01-architecture.md` + `diagrams/system-context.mmd`、`diagrams/module-dependency.mmd`。
3. **确认契约**：`02-data-contracts.md` + `diagrams/core-classes.mmd`、`diagrams/config-migration.mmd`。
4. **确认危险面**：`03-coupling-risk.md` + `diagrams/capsule-geometry.mmd`，强制结合 `docs/LESSONS.md` 与根目录 `AGENTS.md`。
5. **确认事件与线程**：`04-events-and-state.md` + `diagrams/event-loop-sequence.mmd`。
6. **进入文件卡片**：`modules/*.md`，每张卡片列职责、关键符号行号、直接依赖、被依赖、共享状态、测试。
7. **按清单改动**：`05-change-recipes.md`，含新版 `AGENTS.md` 的隔离与验收检查表。

## 目录

```text
docs/code-map/
├─ README.md                    # 本文件：使用入口与维护规则
├─ graph.json                   # 机器可读网络图：48 个文件节点 + 直接依赖边 + 语义耦合边
├─ routes.json                  # 任务/症状 -> 主改文件、联动文件、测试、红线区域
├─ 01-architecture.md           # 入口、启动/退出、线程模型、模块分层
├─ 02-data-contracts.md         # Config/Widgets schema、核心类型接口、外部 API、迁移
├─ 03-coupling-risk.md          # fan-in、共享结构影响矩阵、高风险模块排行
├─ 04-events-and-state.md       # Ev 队列、WM_APP 协议、Flyout/Capsule 状态与生命周期
├─ 05-change-recipes.md         # 典型需求的改动配方与完成前验收
├─ diagrams/
│  ├─ system-context.mmd        # 系统边界 / 外部依赖
│  ├─ module-dependency.mmd     # 模块依赖总图（高耦合节点突出）
│  ├─ core-classes.mmd          # 核心类型 UML 类图
│  ├─ event-loop-sequence.mmd   # 输入事件与后台线程回主线程时序
│  ├─ config-migration.mmd      # 配置加载 / 迁移 / 保存 / Pin 同步数据流
│  └─ capsule-geometry.mmd      # 胶囊槽位几何与绘制/命中/缓存关联
└─ modules/
   ├─ core-loop.md              # main / hang / taskbar / display
   ├─ dock-capsule.md           # dock / capsule / menu / dropfiles / dock_snow
   ├─ menubar-flyout.md         # menubar / flyout
   ├─ flyouts.md                # fly_* 各面板
   ├─ visual-genie.md           # gfx / tile / backdrop / genie / genie_gpu / snow
   ├─ shell-system.md           # shell / tray / badges / power / sysctl / wireless / system_stats
   ├─ window-previews.md        # fan / picker / switcher / winkey
   ├─ widgets-apps.md           # widgets / widget_cfg / widget_data / apps / launchpad / spotlight
   └─ config-i18n-test.md       # config / i18n / update / claude_oauth / ai_usage / 测试地图
```

## 关键查询示例

- **“改输入法状态胶囊”**：`src/system_stats.rs` → `src/capsule.rs` → `src/dock.rs`（`frame_key`、`fit_window`、命中、锚点）→ `src/fly_layout.rs` → `src/menubar.rs` / `src/main.rs`。见 `routes.json` 的 `capsule-input-method`。
- **“加一个设置项”**：`src/config.rs` 结构/默认/解析/保存 → `src/fly_settings.rs` 的 `Key`/`apply`/`ALL`/UI → `src/main.rs::on_settings` → `src/i18n.rs` → 测试 → `CHANGELOG.md`。见 `add-setting`。
- **“加菜单栏面板”**：`src/menubar.rs::Extra` 的每个穷举 `match` → `src/main.rs` 面板构造 → `src/capsule.rs` 槽位 → `src/dock.rs` 锚点/命中 → `src/flyout.rs::Content` → `src/fly_*.rs`。见 `add-menubar-extra`。
- **“改窗口预览”**：`src/dock.rs` 预览入口 → `src/fan.rs` / `src/picker.rs` → `src/genie.rs`；先读 `docs/LESSONS.md`。见 `window-previews`。
- **“改图标 / 任务栏固定项 / pinned”**：`src/shell.rs` 身份与快捷方式 → `src/config.rs::sync_windows_taskbar_pins` / `merge_taskbar_pins` → `src/dock.rs` 图标缓存与 `apply_display`。见 `pinned-icons`。

## 图例

- 节点粗体/红色：高 fan-in 或高风险共享模块。
- 边：实线 = 类型/调用依赖；虚线 = 共享状态/配置/几何；粗线 = 强耦合或高风险链路。
- `graph.json` 边类型：`depends_on`、`orchestrates`、`implements`、`shares_state`、`event_flow`、`writes_config`、`ui_geometry`、`risk_related`、`test_covers`。
- 风险标签：`god-object`、`ui-main-thread`、`threads`、`frame-cache`、`geometry`、`config-write`、`user-config`、`os-hook`、`d3d11`、`wgc`、`network`、`i18n`、`no-tests`、`live-only-tests`、`dirty-worktree` 等。

## 维护规则

1. 新增/删除/重命名 `src/*.rs`：必须更新 `graph.json` 的 `nodes`、`README.md` 目录、`01-architecture.md` 模块表、对应 `modules/*.md` 卡片。
2. 修改公共类型、枚举变体、配置键、迁移 marker、WM_APP 常量：同步更新 `02-data-contracts.md`、`04-events-and-state.md`、`graph.json` 的 `coupling_edges`。
3. 修改共享几何、`frame_key`、图标缓存、配置保存或线程入口：同步更新 `03-coupling-risk.md` 与 `05-change-recipes.md` 的检查清单。
4. 行号变更：至少更新该文件的 `modules/*.md` 卡片关键行号与 `graph.json` 中该节点的 `symbols`；`graph.json` 的语义耦合边 `evidence` 行号也应复核。
5. 本地图是说明文档，不能替代 `docs/LESSONS.md` 与 `AGENTS.md` 的硬约束；动 Dock/胶囊/图标/预览/菜单栏布局前必须先读它们。
