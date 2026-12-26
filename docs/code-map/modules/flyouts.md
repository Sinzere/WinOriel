# 模块卡片：Flyout 内容面板

> 来源：`src/fly_settings.rs`, `src/fly_widgets.rs`, `src/fly_cc.rs`, `src/fly_wifi.rs`, `src/fly_battery.rs`, `src/fly_cal.rs`, `src/fly_tray.rs`, `src/fly_ai.rs`, `src/fly_layout.rs`。
>
> 所有面板都实现 `flyout::Content`（`src/flyout.rs:510-594`），通过 `Cmd` 回传动作；窗口由 `Flyout` 创建/管理。

```mermaid
flowchart LR
  Flyout[flyout.rs<br/>Content / Cmd / Ui]
  Settings[fly_settings.rs] --> Config[config.rs]
  Settings --> Update[update.rs]
  EditWidgets[fly_widgets.rs] --> WidgetCfg[widget_cfg.rs]
  EditWidgets --> Widgets[widgets.rs]
  EditWidgets --> WidgetData[widget_data.rs]
  CC[fly_cc.rs] --> Sysctl[sysctl.rs]
  CC --> Wireless[wireless.rs]
  CC --> Wifi[fly_wifi.rs]
  Wifi --> Menubar[menubar.rs]
  Battery[fly_battery.rs] --> Power[power.rs]
  Cal[fly_cal.rs] --> Config
  TrayFly[fly_tray.rs] --> Tray[tray.rs]
  Ai[fly_ai.rs] --> AI[ai_usage.rs]
  Layout[fly_layout.rs] --> Stats[system_stats.rs]
  Layout --> I18n[i18n.rs]
  Settings --> Flyout
  EditWidgets --> Flyout
  CC --> Flyout
  Wifi --> Flyout
  Battery --> Flyout
  Cal --> Flyout
  TrayFly --> Flyout
  Ai --> Flyout
  Layout --> Flyout
```

## `src/fly_settings.rs`

- **职责**：单窗口设置面板，边改边应用；窗口持自己的配置副本用于绘制，把改动以 `Ev::Settings(Change)` 发给 App；唯一保存到 dock config；启动时项提示需重启（`src/fly_settings.rs:1-7`）。
- **关键符号/行号**：`Key` 20-82（49 项）；`Change` 84-95；选项常量 97-113；`apply` 116-257；`reset_animations` 259-268；`defaults_differing` 271-277；`needs_restart` 280-282；`restart_state` 285-287；`Row` 289-295；`ID_*` 303-335；`Settings` 446；`set_started` 462；`value_of` 670；`ALL: [Key;49]` 731；`id_of` 740；slider/button helpers 747-790；`impl Content for Settings` 816；测试 1028-1149。
- **直接依赖**：`config`、`flyout`（3）、`gfx`（10）、`i18n`（7）、`shell`（1）、`update`（1）；被 `fly_widgets.rs`（1）、`widgets.rs`（4）、`main.rs` 使用（`on_settings` 422-535，`open_settings` 350-366）。
- **共享状态/风险**：新增设置必须同步 `Config` 字段/`from_value`/`to_value`、`Key`/`ALL`/`id_of`/`value_of`/`apply`、UI `Row`、`main::on_settings` 侧效应、i18n、测试；`ALL.len() < ID_RESTART` 约束（测试 `every_key_has_an_id` 1118）。`apply` 中字体/语言/样式返回 early 需保持 changed 逻辑。
- **测试**：8 tests / 1 ignored：tint colour 1033、switches/sliders clamp 1044、font menu 1068、reset all 1076、DockStyle round-trip 1094、DockGap 1108、every key has id 1118、snapshot ignored 1129。

## `src/fly_widgets.rs`

- **职责**：Edit Widgets 窗口：增加/删除/排序/调整桌面组件尺寸、颜色、倒计时/天气选项、网格列数/缩放/玻璃/位置；改动即时保存并显示到桌面（`src/fly_widgets.rs:1-4`）。
- **关键符号/行号**：`EditWidgets` 35；`impl Content` 317；测试模块 550-574。
- **直接依赖**：`flyout`（3）、`gfx`（2）、`i18n`（3）、`widget_cfg`（1）、`widget_data`（1）、`widgets`（1）、`fly_settings`（1）。
- **被依赖**：`main.rs` `open_widget_editor` 构造（`src/main.rs:369-384`）；`widgets.rs` 通过 `Change::EditWidgets` 打开（`src/widgets.rs:1401,1526-1534`）。
- **共享状态/风险**：修改 `WidgetCfg::save` 会通过 `config::save_key("Widgets")` 写真实配置；`Config::save` 保存前需保留磁盘 4 个 widget key（`src/config.rs:615-632`）；多窗口用 `widget_cfg::saves()` 检测同步（`src/widget_cfg.rs:254-259`）。
- **测试**：1 ignored snapshot `edit_widgets_snapshot`（556）。

## `src/fly_cc.rs`

- **职责**：控制中心：Wi-Fi/蓝牙开关、深色模式、电源模式/节能、显示器亮度、音量/输出、正在播放媒体；部分 WinRT/WMI 操作在 worker（`src/fly_cc.rs:1-?`）。
- **关键符号/行号**：`ControlCenter` 98；`impl Content` 287；worker/轮询 `thread::spawn`/sleep 189,279,374,400,457；测试 817-863。
- **直接依赖**：`flyout`（2）、`gfx`（2）、`i18n`（45）、`shell`、`sysctl`、`wireless`、`menubar`、`fly_wifi`（切换 Wi-Fi 面板）。
- **被依赖**：`main.rs` `toggle_flyout_at` 构造（`src/main.rs:300`）；`widget_data.rs` 读取媒体控制（2 引用）。
- **共享状态/风险**：大量异步 worker 修改状态/请求刷新；`ControlCenter` 是 `Extra::ControlCenter` 对应面板；高 i18n 引用（45）。
- **测试**：1 ignored snapshot（825）。

## `src/fly_wifi.rs`

- **职责**：Wi-Fi 面板：开关、当前连接、附近网络、密码输入加入；所有阻塞 WinRT 调用放 worker，经 `WM_FLY_DATA` 回 UI（`src/fly_wifi.rs:1-2,70-75`）。
- **关键符号/行号**：`adapter` 31、`is_on` 53、`set_on` 61、`spawn` 70、`WifiFly` 120、`impl Content` 319、测试 550-596。
- **直接依赖**：`flyout`（2）、`gfx`（1）、`i18n`（14）、`menubar`（网络状态/动作）。
- **被依赖**：`main.rs` `Extra::Wifi` 构造（`src/main.rs:299`）；`fly_cc.rs` 操作 Wi-Fi 行；`menubar.rs` net 状态共享 `Net`。
- **共享状态/风险**：worker/轮询线程（`290,358,372`）；`set_on` 修改 radios；需要管理员/驱动支持；测试多为 ignored。
- **测试**：2 ignored：ethernet_only_flyout（555/556）、wifi_snapshot（575/576）。

## `src/fly_battery.rs`

- **职责**：电池飞窗：电量、电源流（适配器输入、总耗电、电池份额）、CPU/GPU/其余分解（`src/fly_battery.rs:1-2`）。
- **关键符号/行号**：`BatteryFly` 22；worker 采样线程 44-52；`impl Content` 96。
- **直接依赖**：`flyout`（1）、`i18n`（19）、`power`（1）。
- **被依赖**：`main.rs` `Extra::Battery` 构造（`src/main.rs:298`）。
- **共享/风险**：依赖 `power.rs` 的 NVML 动态加载与估算模型；worker 结果经 `WM_FLY_DATA`；无逻辑测试（仅 scan 未列 test）。
- **测试**：无 `#[test]` 在源文件中（测试统计未包含）。

## `src/fly_cal.rs`

- **职责**：时钟/日历飞窗：月历、切换月份、回到今天、通知中心/日期时间设置入口、圣诞倒计时（`src/fly_cal.rs:1-2`）。
- **关键符号/行号**：`days_to_christmas` 41、`christmas_line` 53、`CalFly` 65、`impl Content` 84、测试 201-213。
- **直接依赖**：`config`（1）、`flyout`（1）、`i18n`（6）。
- **被依赖**：`main.rs` `Extra::Calendar` 构造（`src/main.rs:303`）。
- **共享/风险**：`config::festive()` / 季节设置影响倒计时显示；无 worker；低风险。
- **测试**：1 test `christmas_countdown`（206）。

## `src/fly_tray.rs`

- **职责**：`^` 托盘图标网格；打开时启动托盘宿主，关闭时停止（`src/fly_tray.rs:1-2`）。
- **关键符号/行号**：`TrayFly` 22、`impl Content` 45。
- **直接依赖**：`flyout`（1）、`i18n`（4）、`tray`（1）。
- **被依赖**：`main.rs` `Extra::Tray` 构造（`src/main.rs:298`）。
- **共享/风险**：`tray::start` 注册临时 `Shell_TrayWnd` 并广播 `TaskbarCreated`；只应在 flyout 打开期间持有，关闭 `tray::stop`；与任务栏隐藏逻辑强耦合；实机托盘图标兼容需验证。
- **测试**：无 `#[test]`（`tray.rs` 本身有 2 个协议/状态测试）。

## `src/fly_ai.rs`

- **职责**：AI 用量飞窗：Claude Code / Codex token 速率（5/30min）、24h、各 provider 限额与 pace（`src/fly_ai.rs:1-3`）。
- **关键符号/行号**：`CLAUDE` 10、`CODEX` 11、`level` 18、`AiFly` 60、`impl Content` 231、测试 347-410。
- **直接依赖**：`ai_usage`（5）、`config`（1）、`flyout`（2）、`gfx`（1）、`i18n`（41）。
- **被依赖**：`main.rs` `Extra::Ai` 构造（`src/main.rs:302`）；`capsule.rs` 读取 `fly_ai` 的徽标/限额展示（1 引用）；`ai_usage.rs` 数据。
- **共享/风险**：高度依赖 `ai_usage` 采样状态；AI 用量启动/暂停由 `main.rs`（`reconcile_menubar` 324-346、`on_settings` 504-515）控制；数据只读本地日志。
- **测试**：2 ignored snapshot/snap-shape（360,372）。

## `src/fly_layout.rs`（当前未提交新文件）

- **职责**：键盘布局/输入法选择飞窗（胶囊右侧输入法按钮打开的 `Extra::KeyboardLayout`）；用 TSF `ITfInputProcessorProfileMgr` 枚举当前用户语言下启用 profile，点击激活 profile 并关闭，底部提供“更多键盘设置”跳转（`src/fly_layout.rs:1-3,84-157,183-237`）。
- **关键符号/行号**：`LayoutProfile` 23-33；`locale_display_name` 35；`layout_detail` 45；`profile_badge` 56（微信/拼/五笔/首字符徽标）；`keeps_profile` 78（flag bit 0x2 启用）；`enumerate_profiles` 84-139；`activate_profile` 141-157；`KeyboardLayoutFly` 159；`pick_with` 173；`impl Content` 183；`draw` 192；`click` 229；测试 240-289。
- **直接依赖**：`flyout`（1）、`i18n`（4）、`system_stats`（2，`input_layout_label`）；`Cargo.toml:38-39` 启用 `Win32_UI_Input_Ime` + `Win32_UI_TextServices`。
- **被依赖**：`main.rs:26` `mod fly_layout`；`main.rs:307` `Extra::KeyboardLayout => Box::new(KeyboardLayoutFly::new())`。
- **共享/风险**：新文件未跟踪（工作树 `?? src/fly_layout.rs`），全部属于当前活跃改动；COM TSF 调用返回空 profile 时显示“未找到键盘布局”；`click(ID_SETTINGS)` 打开 `ms-settings:regionlanguage`；修改 `Extra::KeyboardLayout` 需同步 `menubar.rs:94,877-878`、`capsule.rs:53-94`、`dock.rs:669-686,2982`、`main.rs:297-308`。
- **测试**：3 tests：`badge_matches_native_layout_style` 259、`only_enabled_profiles_for_user_languages_are_listed` 266、`choosing_a_layout_activates_it_and_closes_the_popup` 274。
