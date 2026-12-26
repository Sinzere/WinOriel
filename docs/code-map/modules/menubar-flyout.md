# 模块卡片：菜单栏与 Flyout 壳

> 来源：`src/menubar.rs`, `src/flyout.rs`；配套图 `diagrams/core-classes.mmd`、`diagrams/event-loop-sequence.mmd`。

```mermaid
flowchart LR
  main[main.rs] --> MenuBar[menubar.rs]
  main --> Flyout[flyout.rs]
  MenuBar -->|Extra / BarAct| Flyout
  MenuBar --> Menu[menu.rs]
  MenuBar --> Update[update.rs]
  MenuBar --> AI[ai_usage.rs]
  MenuBar --> Taskbar[taskbar.rs]
  Capsule[capsule.rs] -->|Extra / Net| MenuBar
  Dock[dock.rs] -->|status_flyout_anchor| MenuBar
  Flyout --> Gfx[gfx.rs]
  Flyout --> I18n[i18n.rs]
  FlySettings[fly_settings.rs] --> Flyout
  FlyLayout[fly_layout.rs] --> Flyout
  FlyCC[fly_cc.rs] --> Flyout
```

## `src/menubar.rs`

- **职责**：主屏顶部 macOS 风格菜单栏（经典模式；胶囊模式不创建）；Windows logo 菜单、当前 app 名/通用 app 菜单发送真实快捷键、状态项（tray chevron、AI、battery、network、search、CC、clock）、时钟；AppBar 预留顶栏；仅在变化时重绘（`src/menubar.rs:1-4`）。
- **关键符号/行号**：`BarEv` 50-60；`BarAct` 63-74；`BarOpt` 77-81；`Extra` 84-95；`centred`/`is_window` 97-107；`Item` 109-122；`Slot` 124-128；`Net` 143-152；`net` 模块 154+；`start_net_watch` 246；`network_now` 251；`key` 284；`heal_login` 380；`create_window` 419；`MenuBar` 440；`start` 496；`set_over_app` 584；`set_hidden` 593；`set_solid_option` 778；`set_reduce_motion` 787；`set_option` 838；`set_open_extra` 856；`extra_span` 附近（当前 `KeyboardLayout` 映射约 877-878）；`draw_wifi` 1536；`draw_bang` 1564；`draw_wifi_slashed` 1579；`draw_battery` 1629；测试 1684-1700。
- **直接依赖**：`gfx`（4）、`menu`、`shell`、`ai_usage`（3）、`fly_ai`、`flyout`（2）、`dock`（2）、`taskbar`（4）、`update`（11）、`sysctl`、`i18n`（18）。
- **被依赖**：`main.rs`（创建/handle/BarAct/AppBar 回调）、`capsule.rs`（`Extra`/`Net`）、`dock.rs`（`Extra`/`Net`）、`flyout.rs`（`kind: Extra`）、`fly_cc.rs`、`fly_wifi.rs`。
- **共享状态/风险**：`Extra` 枚举是跨文件穷举契约（新增 `KeyboardLayout` 需同步 main/capsule/dock/menubar/fly_layout）；`heal_login` 修改登录启动项（启动时 `main.rs:940` 调用）；`net` WinRT 调用；`key` 通过 `keybd_event`/SendInput 向 app 发快捷键；`bar_popup` 模态菜单。当前工作树已改 `Extra::KeyboardLayout` 与 `extra_span`。
- **测试**：1 个 ignored snapshot `net_icons_snapshot`（`1692`）；无逻辑单测，菜单/状态项/全屏 solid 需实机。

## `src/flyout.rs`

- **职责**：菜单栏/胶囊飞窗壳：深色圆角 panel、窗口面板（Settings 普通窗口可最小化/拖拽）、全屏 stage（Launchpad）、Liquid Glass 窗口（Apps/Spotlight）；立即模式 `Ui` 每帧画 `Content` 并登记 `Spot` 命中；处理焦点/Esc/失焦/动画/worker 数据（`src/flyout.rs:1-5`）。
- **关键符号/行号**：常量 `MARGIN` 17、`ACCENT/ACCENT4` 19-20、`WM_FLY_DATA` 22、动画时长 24-32、`GLASS_R` 32；`MOTION` 35、`set_motion` 37、`motion` 41、`BACKDROP` 46、`forget_backdrop` 49、`warm_backdrop` 54、`stage_backdrop` 65；`rgba` 92、`white` 96；`FlyEv` 100-114；`Cmd` 117-133；`SCALED` 缓存 135-166；`Ui` 169-?（`fill` 267、`text_w` 317、`text` 322、`text_mid` 373、`text_wrap` 494）；`Spot` 185；`Content` 510-594；`wndproc` 596-630；`create_window` 632-653；`work_bottom_px` 656-664；`Flyout` 666；`handle` 825-910；`snapshot_stage` 1265；`snapshot_glass` 1278；`snapshot` 1298；测试 1264-1360。
- **直接依赖**：`gfx`（4）、`i18n`、`menubar`（6，`Extra`/`draw_*`）、`shell`（1，标题/settings）；被 12 个面板 `impl Content` 及 main/`menubar`/`tray`/`fly_cc`/`widget_data` 等使用（`WM_FLY_DATA`）。
- **共享状态/风险**：
  - `Content` trait 是面板统一契约（510-594），任何默认/签名变动影响 12 个实现；
  - `Ui`/`Spot` 命中与绘制必须一致（立即模式）；`spots` 坐标/裁剪在 `Ui::layer` 中计算（`202-220`）；
  - `wndproc` 只 `push(Ev::Fly(...))`（596-630）；worker 用 `WM_FLY_DATA`（22）通知 `FlyEv::Data`（626,910）；
  - `SCALED` 缓存 300 项上限（160-163）；全屏 backdrop `BACKDROP` 缓存与 `forget_backdrop` 生命周期；
  - 面板窗口样式 `WS_EX_LAYERED|APPWINDOW`（window=true Settings）vs `TOOLWINDOW|TOPMOST`（flyout）（`645-650`）。
- **测试**：2 tests / 1 ignored：`smooth_labels_measure...`（1327）、`glass_cut_time` ignored（1344）；无窗口生命周期/焦点自动化测试。
