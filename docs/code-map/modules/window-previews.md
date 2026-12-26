# 模块卡片：窗口预览与切换器

> 来源：`src/fan.rs`, `src/picker.rs`, `src/switcher.rs`；先读 `docs/LESSONS.md:24-32`（fan/picker 线程与单窗口条件）。

```mermaid
flowchart LR
  Dock[dock.rs<br/>fan_hover / FAN_DWELL / preview mode] --> Fan[fan.rs<br/>WM_FAN_PICK / 窗口线程]
  Dock --> Picker[picker.rs<br/>DWM thumbnails / 窗口线程]
  Picker -->|WM_FAN_PICK / WM_DOCK_REFRESH| Dock
  Fan --> Genie[genie.rs]
  Picker --> Fan
  Picker --> Genie
  Fan --> Gfx[gfx.rs]
  Picker --> Gfx
  Switcher[switcher.rs<br/>Alt+Tab / Alt+`] --> Tile[tile.rs]
  Switcher --> Genie
  Switcher --> Flyout[flyout.rs]
  Switcher --> Shell[shell.rs]
  Switcher --> Config[config.rs]
  Main[main.rs] --> Fan
  Main --> Picker
  Main --> Switcher
```

## `src/fan.rs`

- **职责**：鼠标悬停 dock 图标时把该应用 1+ 个窗口的缩略图以扇形卡片展开（手牌形弧线）；悬停卡片抬起/置前，点击通过 dock 唤起窗口（最小化则走 genie），支持侧边 dock 竖直卡片和滚动/缩放（`src/fan.rs:1-3`）。
- **关键符号/行号**：`Request` 25；`WM_FAN_PICK` 44；`WM_FAN_SHOW/HIDE` 45-46；`show` 76、`hide` 87、`is_open` 93、`open_for` 98；卡片图片 `thread::scope` 397；picker 点击回投 629；独立窗口线程 `start` 661-662；`WM_FAN_PICK` 通知 dock `src/dock.rs` 处理；测试 722-871。
- **直接依赖**：`config`（1）、`genie`（1）、`gfx`（1）；通过 `WM_FAN_PICK` 与 `dock.rs` 交互；被 `main.rs` 无条件启动（`src/main.rs:1003-1005`）和 `dock.rs` `show`/`hide` 调用。
- **被依赖**：`dock.rs`、`picker.rs`。
- **共享/风险**：独立线程+独立窗口；生命周期不能绑 `AppSwitcher`（`docs/LESSONS.md:24-27`）；单窗口也需支持（`docs/LESSONS.md:29-32`）；卡片角度/悬停重叠命中/侧 dock 几何均有单测；CPU 截图/缩放性能。
- **测试**：7 tests / 1 ignored：角度居中/限幅 727、抬卡外移 736、fan_snapshot ignored 748、重叠卡片不交换 783、侧 dock 竖直卡片 818、resize 保色/平均 853、shrink 减半至尺寸 867。

## `src/picker.rs`

- **职责**：悬停 dock 图标时在图标上方/侧边显示窗口实时预览条（DWM 缩略图，视频继续播放，最小化窗口用缓存图），显示标题与关闭按钮 ×；点击通过 dock 恢复窗口（最小化走 genie），支持左右边 dock、多窗口缩小/裁剪、在预览条与 dock 之间移动保持打开（`src/picker.rs:1-3`）。
- **关键符号/行号**：`WM_DOCK_REFRESH` 28、`WM_PICK_SHOW/HIDE` 29-30；`running` 73、`show` 103、`hide` 114、`is_open` 120、`open_for` 125；通知 dock 刷新 565；点击回投 `WM_FAN_PICK` 774；独立窗口线程 `start` 814-815；测试 876-1100。
- **直接依赖**：`fan`（3，`hide`/`WM_FAN_PICK`）、`genie`（1）、`gfx`（1）、`shell`（1）；被 `main.rs` 启动（`src/main.rs:1003-1005`）和 `dock.rs` `show`/`hide`。
- **共享/风险**：独立线程+窗口；DWM 缩略图与关闭按钮命中；几何（上方/侧边/边缘/多窗口缩到丢出/保持打开路径）是主要不变量；`docs/LESSONS.md:29-32` 要求单/多窗口双分支。
- **测试**：11 tests / 1 ignored：线程结束无 stale 句柄 881、面板居中上方 909、边缘不出屏 926、多窗口缩格并丢弃 937、短行留窗 953、图片适配不放大 971、侧 dock 路径保持打开 1000、关最后一个不关闭指针下 picker 1022、关闭按钮与 cell 分离命中 1040、下到 dock 保持打开 1057、snapshot ignored 1075。

## `src/switcher.rs`

- **职责**：macOS 风格 Alt+Tab 应用切换面板：一个 app 一个大图标、最近使用优先、Esc 取消、Q 退出、H 最小化、快速点按切上一个；`Alt+`` 切换当前应用窗口（`Alt+Shift+`` 反向）；可选按窗口列出（`SwitcherPerWindow`）与仅当前屏（`SwitcherThisScreen`）（`src/switcher.rs:1-3`）。
- **关键符号/行号**：WM `WM_SW_TAB/MOVE/COMMIT/CANCEL/QUIT/HIDE/ICON/FRAME/CYCLE` 58-66；`pacer` 260-272；图标加载线程 245,545；`WM_SW` 投递 775；`set_backtick` 913；`start` 918；热键/窗口线程 919,966；测试 978-1060。
- **直接依赖**：`config`（1）、`flyout`（2）、`genie`（1）、`gfx`（1）、`i18n`（1）、`shell`（1）、`tile`（3）；被 `main.rs` 启动与设置 `AltBacktick` 时调用（`src/main.rs:464,999-1002`）。
- **共享/风险**：全局 Alt+Tab 钩子/替换系统切换器（关闭时恢复 Windows switcher）；图标异步加载/帧 pacer 线程；`SwitcherThisScreen`/`SwitcherPerWindow` 通过 `config::switcher_this_screen()`/`switcher_per_window()` 每次读取磁盘以即时生效（`src/config.rs:636-644`）；列表筛选/名称布局测试。
- **测试**：4 tests / 1 ignored：switcher_snapshot ignored 986、`listed_keeps_current_desktop_and_optionally_this_screen` 1028、长名称边界 1044、短名称居中/边界 1054。
