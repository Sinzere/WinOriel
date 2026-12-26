# 模块卡片：桌面组件、Apps/Launchpad/Spotlight

> 来源：`src/widgets.rs`, `src/widget_cfg.rs`, `src/widget_data.rs`, `src/apps.rs`, `src/launchpad.rs`, `src/spotlight.rs`。

```mermaid
flowchart LR
  Widgets[widgets.rs<br/>桌面组件窗口] --> WidgetCfg[widget_cfg.rs<br/>schema/migration]
  Widgets --> WidgetData[widget_data.rs<br/>media/weather/notes/tasks]
  Widgets --> AI[ai_usage.rs]
  Widgets --> FlySettings[fly_settings.rs<br/>EditWidgets Change]
  Widgets --> Menu[menu.rs]
  Widgets --> Shell[shell.rs]
  Widgets --> Config[config.rs]
  WidgetCfg -. save_key/read_disk .-> Config
  FlyWidgets[fly_widgets.rs] --> WidgetCfg
  FlyWidgets --> Widgets
  FlyWidgets --> WidgetData
  WidgetData --> ClaudeOAuth[claude_oauth.rs<br/>HTTP helper]
  WidgetData --> Shell
  WidgetData --> Config
  Spotlight[spotlight.rs] --> Apps[apps.rs]
  Spotlight --> Launchpad[launchpad.rs]
  Spotlight --> Flyout[flyout.rs]
  Spotlight --> Shell
  Apps --> Flyout
  Apps --> Launchpad
  Apps --> Config
  Launchpad --> Shell
  Launchpad --> Flyout
```

## `src/widgets.rs`

- **职责**：桌面组件窗口：三种尺寸 tile（小/宽/大）打包到 1..4 列网格；12 种组件（模拟/数字时钟、日期、月历、电量、系统、倒计时、正在播放、AI 用量、笔记、每日任务、天气）绘制与交互；右键菜单/编辑入口；将媒体/天气 worker 结果接入（`src/widgets.rs:1-3`）。
- **关键符号/行号**：`set_raised` 68、`reload` 79、`pause` 88、`civil` 245、`countdown_target` 265、`start` 1665；编辑入口 `crate::push(Ev::Settings(Change::EditWidgets(i)))` 1401,1526-1534；测试 1713-1793。
- **直接依赖**：`widget_cfg`（7）、`widget_data`（1）、`ai_usage`（5）、`fly_settings`（4）、`menu`（3）、`shell`（5）、`config`（2）、`gfx`（1）、`i18n`（22）；被 `fly_widgets.rs`（1 引用）触发 reload，被 `main.rs` 启动/pause/set_raised（`src/main.rs:191,243,983-997`）。
- **共享/风险**：组件布局由 `WidgetCfg` 单一来源；媒体/天气 worker 需要通知窗口；保存走 `save_key`（与 `Config::save` 的 key 保留逻辑配合）；`pause` 与全屏状态同步（`src/main.rs:242-243`）；右键菜单模态；i18n 22 处。
- **测试**：3 tests / 2 ignored：`dates` 1718、`weather_snapshot` ignored 1771、`widgets_snapshot` ignored 1784。

## `src/widget_cfg.rs`

- **职责**：Widget 布局 v2 schema：有序 tile 列表（kind/size/accent/text/date）、列数/缩放/玻璃/位置/偏移；旧版 `WidgetItems` 4 槽位迁移；网格 pack 算法（先找最上方最左空位，宽块在高块旁填隙）；提供 `save`（`src/widget_cfg.rs:1-3,8-146,165-302`）。
- **关键符号/行号**：`KINDS` 8-21、`kind_name` 23、`ACCENTS` 28-40、`default_accent` 43、`Size` 55-93、`Tile` 96-118、`GLASSES` 120、`GLASS_NAMES` 121、`POSITIONS` 122、`SCALE` 123、`WidgetCfg` 126-134、`Default` 136-147、`offset_of` 153、`position_of` 158、`from_config` 165-220、`load` 222、`to_value` 226-240、`save` 243-246、`SAVES`/`saves` 254-260、`pack` 265-302、测试 304-351。
- **直接依赖**：`config`（2：`read_disk`/`save_key`）；被 `fly_widgets.rs`、`widgets.rs` 使用；共享状态风险：`Widgets` 对象与主 config 并发写入由 `save_key` 和 `Config::save` 的磁盘保留逻辑保护（`src/config.rs:615-632,652-661`）。
- **测试**：2 tests：`packs_in_order_filling_gaps` 309、`migrates_old_slots_and_round_trips` 330（含未知 kind 丢弃/列数/scale/accent clamp）。

## `src/widget_data.rs`

- **职责**：桌面组件重数据：正在播放媒体会话（worker 每 2s，仅在存在 Now Playing tile 时）、Open-Meteo 天气（worker 按城市缓存 30min 最多）、notes/tasks 纯文本文件（配置文件旁）及 mtime 缓存；`WM_WIDGET_DATA` 通知 widgets 拉取（`src/widget_data.rs:1-3,16,104-151,238-255,293-360`）。
- **关键符号/行号**：`WM_WIDGET_DATA` 16；`set_notify` 22、`set_paused` 27；`Media` 49、`media` 129、`media_cmd` 138；`Weather` 159、`next_rain` 174、`enc` 201、`fetch_weather` 207-236、`weather` 238；`describe` 267；`notes_path` 293、`tasks_path` 297；`mtime` 301、`cached` 309、`notes` 322、`edit_file` 327、`tasks_header` 335、`parse_task` 343、`parse_tasks` 357、`set_task` 362、`tasks` 397、`toggle_task` 411；测试 418-451。
- **直接依赖**：`claude_oauth`（1，复用 WinHTTP `get`）、`config`（3，配置目录/路径）、`fly_cc`（2，媒体控制）、`gfx`（1）、`i18n`（5）、`shell`（2）；被 `widgets.rs`、`fly_widgets.rs` 使用。
- **共享/风险**：媒体 worker 只在需要时启动（`media(want)`/`media_worker` 104-132）；天气网络请求只在添加天气组件/缓存过期时；notes/tasks 可写本地文件（`edit_file`/`set_task`/`toggle_task`）；天气码映射测试。
- **测试**：3 tests / 1 ignored：`tasks_parse_and_tick` 423、`weather_codes_and_urls` 435、`weather_live` ignored 446。

## `src/apps.rs`

- **职责**：macOS 26 风格 Apps 窗口：浮动 Liquid Glass 窗口展示所有已安装应用、最近打开首行、分类 chips、标题搜索、垂直滚动/键盘箭头/Enter/右键固定；替代旧 Launchpad 为默认（`src/apps.rs:1-3`）。
- **关键符号/行号**：`Apps` 124；`impl Content` 485；测试 671-777。
- **直接依赖**：`config`（3）、`display`（2）、`flyout`（4）、`gfx`（2）、`i18n`（2）、`launchpad`（2）、`sysctl`（2）；被 `main.rs` `all_apps()` 选择构造（`src/main.rs:412-420`）和 `spotlight.rs` 复用应用列表/搜索（2）。
- **共享/风险**：依赖 `launchpad` 的应用枚举/搜索；`Content::glass()` 决定浮动窗口模式（`src/flyout.rs:577-589`）；滚动/分类/搜索状态；右键菜单固定走 `Cmd::Pin`。
- **测试**：5 tests / 1 ignored：分类 684、最近优先+分类过滤 698、quarter 布局/theme 716、滚动范围 738、`apps_snapshot` ignored 759。

## `src/launchpad.rs`

- **职责**：全屏 Launchpad：已安装应用（shell AppsFolder）可搜索/分页网格，输入过滤、方向键/Enter 启动、右键固定到 dock、触控板滑动分页（`src/launchpad.rs:1-3`）。
- **关键符号/行号**：`#[cfg(test)]` 辅助 184；后台加载线程 201；`Launchpad` 247；`impl Content` 500；`WM_FLY_DATA` 通知 138；测试 754-918。
- **直接依赖**：`flyout`（2）、`gfx`（1）、`i18n`（1）、`shell`（5）；被 `apps.rs`、`spotlight.rs` 复用/引用，被 `main.rs` `all_apps()`（`LaunchpadStyle=="classic"`）构造（`src/main.rs:412-420`）。
- **共享/风险**：`stage()` 全屏路径依赖 flyout 的 backdrop 预热（`src/main.rs:988-990`；`src/flyout.rs:54-89`）；应用列表枚举与图标加载在 worker 线程；搜索/分页/手势/键盘交互状态。
- **测试**：7 tests / 1 ignored：搜索前缀优先 766、设置/搜索开设置 776、缩写/近似匹配 797、跳过 junk 815、分页/选择 823、触控板滑动吸附 856、snapshot ignored 903。

## `src/spotlight.rs`

- **职责**：Spotlight：屏幕上部的 Liquid Glass 搜索胶囊，随输入增长；先给应用结果（同 Apps 窗口列表、最近打开优先），再给 Windows 设置页（英文/印尼词）、最近文件、算术结果（可复制）、Web 搜索；支持本地文件索引/图标加载线程（`src/spotlight.rs:1-?`）。
- **关键符号/行号**：`WM_FLY_DATA` 通知 131,173；`Spotlight` 310；`impl Content` 582；Web 搜索 URL 481；测试 708-852。
- **直接依赖**：`apps`（2）、`launchpad`（2）、`flyout`（2）、`gfx`（1）、`i18n`（1）、`shell`（2）；被 `main.rs` 通过 `Extra::Spotlight` 或 `Alt+Space` 打开（`src/main.rs:306,386-399,711`）。
- **共享/风险**：`Content::glass_top` 需求（flyout 585-589）；搜索/计算/文件索引；`Cmd::Launch`/`Cmd::Copy` 语义；全局热键由 `App::set_spotlight_hotkey` 注册（`src/main.rs:885-897`）。
- **测试**：6 tests / 1 ignored：结果排序 Web 收尾 731、最近应用同等优先 751、算术/复制 759、设置页多语言 788、最近文件共享行 814、snapshot ignored 835。
