# 模块卡片：配置、国际化、网络与 AI 用量 + 测试总表

> 来源：`src/config.rs`, `src/i18n.rs`, `src/update.rs`, `src/claude_oauth.rs`, `src/ai_usage.rs`；配套图 `diagrams/config-migration.mmd`。

```mermaid
flowchart LR
  Config[config.rs<br/>schema/migration/save]
  Shell[shell.rs] -->|pin specs / identity| Config
  I18n[i18n.rs<br/>t/fill/fmt!/hm]
  Update[update.rs] --> ClaudeOAuth[claude_oauth.rs<br/>WinHTTP + Anthropic]
  Update --> I18n
  ClaudeOAuth --> AI[ai_usage.rs]
  ClaudeOAuth --> I18n
  AI --> ClaudeOAuth
  AI --> I18n
  WidgetData[widget_data.rs] --> ClaudeOAuth
  Config --> I18n
  All[28 files] --> I18n
```

## `src/config.rs`

- **职责**：`%APPDATA%\WinOriel\config.json` schema/默认值/clamp/迁移/序列化；未知键 `extra` 保留；原子写；`save_key` 单键写；任务栏固定项同步与身份去重（`src/config.rs:1,5-121,229-241,383-402,404-529,537-548,550-661`）。
- **关键符号/行号**：`Config` 6-121；范围常量 124-130；`POSITIONS`/`DOCK_STYLES` 133-136；`DockEdge` 140-175；几何 helper `along_centers` 178、`icon_cross` 191；`ease`/`festive`/`snowing`/`genie_secs` 199-226；`dir` 229、`path` 239；`APPS_ITEM` 244；`TINTS`/`TINT_COLORS` 247-250；`tint_rgb` 279、`dock_tint_rgba` 293；`Default` 308-381；`write_atomic` 385-391；`load` 394-402；`from_value` 404-529；`extra_str` 533；`sync_windows_taskbar_pins` 540-548；`to_value` 550-613；`save` 615-632；`switcher_this_screen` 637、`switcher_per_window` 642；`read_disk` 647；`save_key` 652-661；`pin_identity` 665-690；`same_identity` 692-708；`merge_taskbar_pins_with` 714-746；tests 748-940。
- **直接依赖**：`shell`（7：`taskbar_pin_specs`、`is_taskbar_pin_spec`、`link_target`、`shortcut_identity`、`item_aumid`、`normalize_path`）、`i18n`（`LANGUAGES` 校验）；被 14 个文件使用（见 03 耦合表）。
- **共享/风险**：真实用户配置由 `save`/`save_key` 修改；`from_value` 缺 `AppsInDock` 会在读取时 `save()`（`527`），所以测试必须走 `winoriel-test-<pid>`；`sync_windows_taskbar_pins` 在启动时可能重排 `Pinned`（`src/main.rs:963-965`）；`save` 与 widget 独立写 key 通过读盘合并 4 键（`615-627`）；`extra` 不丢未知键（`119-120,519,550-552`）。
- **测试**：13 tests 全非 ignored（748-940）：tint 256、round-trip 753/768、测试目录隔离 799、字体 806、语言 814、SecondaryDocks 823、MenuBarSolid 838、DockPosition 846、pin 合并 864、DockStyle/未知键 888、cross-axis 908、LiveGlass/DockLiquidGlass 929。

## `src/i18n.rs`

- **职责**：界面语言：英文源码为 key，印尼语/简体中文查找表；缺失回退英文；`auto` 跟随 Windows UI 语言；`fill` 单占位符模板；`fmt!` 编译期检查英文/中文格式化串；`hm` 读取 Windows 区域短时间格式（`src/i18n.rs:1-2`）。
- **关键符号/行号**：`Lang` 7-11；`LANGUAGES` 14；`LANG` AtomicU8 16；`resolve` 19-26；`from_windows_ui_language` 28-35；`set` 37、`lang` 41；`t` 50-56；`localized_format!` 59-67（`fmt` re-export 69）；`fill` 72-74；`id()` 76+；`zh()`；`hm` 919-929；`format_hm` 932-949；tests 865-915、951-964。
- **直接依赖**：无 `crate::` 模块依赖；被 28 文件 255 处引用（最高 fan-in）。
- **共享/风险**：新增文案必须同时加 `id()`/`zh()` 并补测试；`t` 对缺失 key 静默英文回退；`fmt!` 宏只判断 `ZhCn`，印尼语走英文格式串（`59-67`）——已知契约缺口；`LANG` 全局 Atomic 状态在测试中需 `set("en")` 复位（测试 `903-914` 有设置）。
- **测试**：5 tests 全非 ignored：自动识别中文脚本 870、窗口/全屏词条翻译 882、Dock 样式词条 895、缺失回退英文 903、Windows 时间格式 955。

## `src/update.rs`

- **职责**：自更新检查：启动后 20s 首次检查，之后每 6h；向 GitHub 查最新 release，有新版本时菜单栏显示更新项；点击后下载 `winoriel.exe` 和 `.sha256`，校验并替换当前 exe，随后重启（`src/update.rs:1-4,58-74,91-129,201-206`）。
- **关键符号/行号**：`REPO` 9、`CURRENT` 10；`Release` 12-17；`LATEST` 19；`INSTALLING`/`OUTCOME`/`begin_install`/`finish_install`/`take_install` 21-43；`parse` 46、`newer` 50；`check` 59-74（GitHub API `/repos/Sinzere/WinOriel/releases/latest`）；`available` 77；`beside` 85、`install` 94-129（`winoriel.exe` + `.sha256`，SHA-256 校验，PE MZ/64KiB，`.update-new`/`.update-old` 原子替换与回滚）；`cleanup` 132；`hex` 148、`sha256` 153；`start` 201；tests 211-257。
- **直接依赖**：`claude_oauth`（6：共用 `get`/`get_bytes`）、`i18n`（10）；被 `menubar.rs`（11，更新菜单/`WM_UPDATE_DONE`）、`fly_settings.rs`（1，显示当前版本/更新页）使用。
- **共享/风险**：替换正在运行的 exe（Windows 允许 rename 不允许 delete）；失败必须回滚 `.update-old`，否则可导致无法恢复；`begin_install` 原子锁防重复点击（`27-36`）；网络错误用 i18n `fmt!`（印尼语显示英文兜底）；测试 live ignored；改动需手动校验 SHA-256/重启用例。
- **测试**：4 tests / 2 ignored：`sha256_known_answers` 216、`live_download` ignored 227、`compares_versions` 240、`live_check` ignored 252。

## `src/claude_oauth.rs`

- **职责**：Claude 真实 5h/周限额（opt-in `ClaudeUsageOAuth`）：读 `%USERPROFILE%\.claude\.credentials.json` 的 OAuth accessToken（不刷新），请求 Anthropic 非公开 `/api/oauth/usage`，解析各窗口 utilization/reset；同时提供全局 WinHTTP GET helper 给 GitHub/Open-Meteo/Anthropic 共用（`src/claude_oauth.rs:1-7,77-105`）。
- **关键符号/行号**：`Window` 16-21（label/window_min/used/resets_at）；`fetch` 24-43；`parse` 45-64（`five_hour`, `seven_day`, `seven_day_opus`, `seven_day_sonnet`）；`H` RAII WinHTTP handle 66-75；`get` 78-81；`get_bytes` 85-?（443、自动代理、4×10s timeout、跟随重定向、上限）；tests 128-152。
- **直接依赖**：`i18n`（17）、`ai_usage`（3：`parse_iso`）；被 `ai_usage.rs`（1）、`update.rs`（6）、`widget_data.rs`（1）使用。
- **共享/风险**：读取用户 Claude 凭据（只在发往 `api.anthropic.com` 的请求头使用）；endpoint 未文档化，字段可能变化，全部 soft fail（401/403/429 特定提示）；不刷新 token；`get_bytes` 响应大小限制（1MiB 默认/更新 64MiB）；测试 live 调用需 Jay 登录。
- **测试**：2 tests / 1 ignored：`parses_usage` 133、`oauth_live` ignored 145。

## `src/ai_usage.rs`

- **职责**：从本机 Claude Code / Codex 日志估算 AI 用量：Claude Code `.claude\projects\**\*.jsonl` 每行 API 消息 `message.usage`；提供 Provider/Session/Summary/Limit 汇总、5/30 分钟速率、24h 历史、模型名短名；后台轮询（电池 30s/插电 10s），提供 `set_paused` 给全屏菜单栏隐藏时暂停（`src/ai_usage.rs:1-2,144-166`）。
- **关键符号/行号**：`Limit` 28、`Provider` 40、`Session` 73、`Summary` 94、`summary` 127、`generation` 132、`set_paused` 137、`start` 144-?、`now` 189、`parse_iso` 203、`model_name` 641、`compact` 755、`span` 776；tests 788-847。
- **直接依赖**：`i18n`（9）、`claude_oauth`（1）；被 `capsule.rs`（2）、`claude_oauth.rs`（3）、`dock.rs`（1）、`fly_ai.rs`（5）、`menubar.rs`（3）、`widgets.rs`（5）引用。
- **共享/风险**：只读本地日志，不上传；日志格式/时区解析脆弱；后台轮询线程需避免与 UI 阻塞；`set_paused` 在菜单栏全屏隐藏时暂停（`src/main.rs:252-255`）；`start` 参数 `claude_limit_5h`/`claude_usage_oauth` 来自配置，修改需同步 main 的调用点（`src/main.rs:334-335,513-515,980-982,671-673`）。
- **测试**：6 tests / 1 ignored：速率低于 1 token/s 仍能检测 793、ISO 803、names 810、blocks 818、codex deltas 828、`ai_real` ignored 840（读真实日志）。

## 测试总表（全仓 167 tests / 39 ignored / 36 文件）

> 运行：`cargo test --locked --target x86_64-pc-windows-gnu`（`README.md:109-115`）。无发布 CI 测试 job（`.github/workflows/release.yml:37-47`）。

| 文件 | tests | ignored | 首个测试行/关键覆盖 |
| --- | ---: | ---: | --- |
| `ai_usage.rs` | 6 | 1 | 793；日志解析/速率 |
| `apps.rs` | 5 | 1 | 684；分类/最近/滚动/snapshot |
| `capsule.rs` | 12 | 1 | 706；宽度/槽位/IME/inset |
| `claude_oauth.rs` | 2 | 1 | 133；usage 解析 |
| `config.rs` | 13 | 0 | 256；schema/roundtrip/pin 合并 |
| `display.rs` | 2 | 0 | 110；多屏/DPI/dock_monitor |
| `dock_snow.rs` | 2 | 1 | 398；积雪模拟 |
| `dock.rs` | 12 | 3 | 3973；glass key/窗口循环/身份/snapshot |
| `fan.rs` | 7 | 1 | 727；扇面几何/悬停/缩放 |
| `fly_ai.rs` | 2 | 2 | 360；snapshot/live |
| `fly_cal.rs` | 1 | 0 | 206；圣诞倒计时 |
| `fly_cc.rs` | 1 | 1 | 825；snapshot |
| `fly_layout.rs` | 3 | 0 | 259；badge/profile 过滤/激活 |
| `fly_settings.rs` | 8 | 1 | 1033；apply/clamp/reset/id/snapshot |
| `fly_widgets.rs` | 1 | 1 | 556；snapshot |
| `fly_wifi.rs` | 2 | 2 | 556；snapshot/live |
| `flyout.rs` | 2 | 1 | 1327；文本测量/glass cut |
| `genie.rs` | 9 | 7 | 1590；side funnel/identity + live/bench ignored |
| `gfx.rs` | 6 | 0 | 1030；ICO 选帧/blur/PNG/文本 |
| `i18n.rs` | 5 | 0 | 870；语言解析/回退/时间格式 |
| `launchpad.rs` | 7 | 1 | 766；搜索/分页/滑动 |
| `main.rs` | 1 | 1 | 735；多屏 secondary toggle（需扩展屏） |
| `menubar.rs` | 1 | 1 | 1692；网络图标 snapshot |
| `picker.rs` | 11 | 1 | 881；线程/几何/命中/关闭/快照 |
| `shell.rs` | 8 | 2 | 188；profile/新窗口/命令行/图标 |
| `snow.rs` | 2 | 1 | 273；snapshot/回收 |
| `spotlight.rs` | 6 | 1 | 731；排序/计算/设置页/最近文件 |
| `switcher.rs` | 4 | 1 | 986；列表过滤/名称布局 |
| `system_stats.rs` | 8 | 0 | 311；格式/clamp/IME 切换 |
| `tray.rs` | 2 | 0 | 378；图标 cell 更新/状态 |
| `update.rs` | 4 | 2 | 216；SHA-256/版本比较 + live ignored |
| `widget_cfg.rs` | 2 | 0 | 309；pack/v1 迁移/roundtrip |
| `widget_data.rs` | 3 | 1 | 423；tasks/weather URL/live |
| `widgets.rs` | 3 | 2 | 1718；日期/snapshot |
| `winkey.rs` | 1 | 0 | 114；单次 tap |
| `wireless.rs` | 3 | 1 | 1023；协议/方形 tile/live |

**无 `#[test]` 的源文件**：`backdrop.rs`、`badges.rs`、`dropfiles.rs`、`genie_gpu.rs`（仅 cfg(test) 辅助）、`hang.rs`、`menu.rs`、`power.rs`、`sysctl.rs`、`taskbar.rs`、`tile.rs`、`fly_battery.rs`、`fly_tray.rs`。无测试模块的上述路径属于高危实机回归区（见 `03-coupling-risk.md`）。
