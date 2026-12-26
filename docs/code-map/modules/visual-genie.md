# 模块卡片：绘制、Live Glass、Genie、雪

> 来源：`src/gfx.rs`, `src/tile.rs`, `src/backdrop.rs`, `src/genie.rs`, `src/genie_gpu.rs`, `src/snow.rs`。

```mermaid
flowchart LR
  Gfx[gfx.rs<br/>Surface/Font/Pixmap]
  Tile[tile.rs] --> Gfx
  Backdrop[backdrop.rs<br/>WGC+D3D11] --> Gfx
  Backdrop --> Hang[hang::register]
  Genie[genie.rs<br/>mesh/hook] --> Gpu[genie_gpu.rs<br/>D3D11+DirectComposition]
  Genie --> Gfx
  Genie --> Config[config.rs]
  Gpu --> Gfx
  Snow[snow.rs] --> Gfx
  Snow --> Dock[dock.rs]
  All[Dock/Menubar/Flyout/Widgets/...] --> Gfx
  Dock --> DockSnow[dock_snow.rs] --> Gfx
```

## `src/gfx.rs`

- **职责**：绘制基础库：layered-window `Surface`、premultiplied BGRA、圆角/阴影、壁纸 frost、GDI 字体与文本 mask、模糊/缩放、PNG 保存（`src/gfx.rs:1-3`）。
- **关键符号/行号**：`Surface` 23；`set_alpha` 123；`capture_screen` 131；`rrect` 156；`wallpaper` 174；`wallpaper_on` 182；`wallpaper_sig` 212；`forget_desktop` 240；`Font` 387；`interface_fonts` 396；`interface_font_index` 424；`set_interface_font` 428；`ui_face` 433；`ICONS` 440；`measure` 454；`text_ex` 496；`smooth_text` 501；`smooth_text_width` 505；`shadow` 585；`rrect_shadow` 607；`blit_over` 638；`white_wash` 659；`shade_wash` 683；`take_rect` 706；`put_rect` 720；`over_sparse` 733；`soften` 752；`blur` 786；`shrink` 880；`resize_area` 902；`save_png` 1092；tests 1028-1400。
- **直接依赖**：`display`（1）、`i18n`（2）、`shell`（1）；被 27 个文件引用（见 03-coupling-risk.md）。
- **共享状态/风险**：所有颜色约定为 premultiplied BGRA（注释 `2-3`）；壁纸缓存/字体全局状态；性能热点（blur/shrink/缩放），过去有 blur 与 box blur 等价测试；界面字体通过 `gfx::set_interface_font` 由 main 设置。
- **测试**：6 tests：ICO 选帧 1030（使用 fixture `tests/fixtures/icon-sizes.ico`）、blur 等价 1177、desktop 颜色 1192、wallpaper 加载 1200、PNG roundtrip 1207、菜单宽度 1370。

## `src/tile.rs`

- **职责**：把 Windows 图标变为统一 macOS Tahoe squircle tile；方形 tile 裁切/掩码，圆/齿轮/文件夹等放在浅色 tile 上约 70% 居中（`src/tile.rs:1-3`）。
- **关键符号/行号**：`make` 36、`fit` 165。
- **直接依赖**：`gfx`（1）；被 `shell.rs`（图标提取）、`dock.rs`（tile 生成）、`switcher.rs`（3）引用。
- **共享/风险**：图标像素缓存/输出尺寸与 DPI 相关；无测试（`gfx.rs` 的 ICO 选帧测试在 gfx 中）。

## `src/backdrop.rs`（高风险、无测试）

- **职责**：Live Glass 捕获 dock plate 后方的各应用窗口：Windows.Graphics.Capture 每窗口一个 capture，D3D11 纹理合成；没有窗口时用壁纸；帧线程只拷贝到 GPU 纹理再由 UI 取条带（`src/backdrop.rs:1-4,37,47,153-196`）。
- **关键符号/行号**：`WM_BACKDROP` 37；COM 指针/D3D11 设备 `Device` 106、`Backdrop` 475；`take` 536；`watch` 548；capture worker 线程 84,167,196,215,330。
- **直接依赖**：`gfx`（1）、`hang`（3，register 线程）；被 `dock.rs` 持有并消费 `DockEv::Backdrop*`（`src/dock.rs:559-569,2937-2993`）；`Dock::settings_changed` 在 `live_glass` 开关时 clear/`backdrop_gen += 1`（`src/dock.rs:1042-1051`）。
- **共享状态/风险**：WGC + D3D11 + 多线程 COM，注释说设备设置 multithread protected（47）；窗口变化/冷暖启动需重试；无 `#[cfg(test)]`，只能实机/驱动回归；`LiveGlass=false` 时降级壁纸（`README.md:208`）。
- **验收提示**：改捕获/绘制后必须检查 `hang.log` 是否出现 capture 线程卡 UI，并做实机三胶囊截图对比。

## `src/genie.rs`（高风险）

- **职责**：Genie 最小化/恢复：保留最近窗口快照，最小化/从 dock 恢复时把快照弯进 dock 图标（128 行 strip mesh，CPU 全核栅格化到 click-through layered overlay；或走 `genie_gpu`）；标题栏最小化用低层鼠标钩子预捕获；快照可持久化磁盘（`src/genie.rs:1-4`）。
- **关键符号/行号**：`ROWS=128` 27、`MAX_SNAPS=8` 28、`MAX_MINIMIZED=6` 29、WM `33-35`；`GenieEv` 38-44；`minimize_all` 48、`restore_all` 56、`Then` 69-73、`restore_async` 88、`restore_system_animation` 108、`set_min_animate` 126、`R` 136、`Pour` 246、`shape_toward` 273、`window_picture` 549、`loop_times` 674、`start_mouse_hook` 738-744、`Genie` 838、`start` 873、`restore` 1495、`persist` 1021；测试 1585-1872。
- **直接依赖**：`genie_gpu`（1）、`gfx`（9）、`config`（1）、`shell`（顶部 `use crate::{push, shell, Ev}`，`src/genie.rs:23`）、`main`/`push`（`Ev`/`GenieEv`）。注：静态 `crate::` 扫描不会统计 `use crate::{...}` 成组导入，本卡已按源码补全。
- **被依赖**：`main.rs` 创建/暂停/恢复/帧循环，`dock.rs` `Act::Minimize/Restore` 调 `minimize_from_dock`/`restore`，`fan.rs`/`picker.rs` 通过 genie 恢复窗口，`switcher.rs` 通过 genie 恢复，`genie_gpu.rs` 互相引用。
- **共享/风险**：低层鼠标钩子 `WH_MOUSE_LL` 线程（738-744）；多线程快照（90,314,402,581,945,1021）；GPU/CPU 双路径；`loop_times` 提供给主循环；多数测试为 ignored live/bench（1613-1812），仅 `side_funnel_lands_on_the_inward_edge`（1590）与 `identity_matches_texture`（1852）非 ignored。
- **测试**：9 tests / 7 ignored（见 `graph.json` 节点）。

## `src/genie_gpu.rs`（高风险）

- **职责**：Genie GPU 路径：快照上传一次纹理，每帧只绘制 48 行 strip mesh（98 顶点）到 D3D11 + DirectComposition swap chain，不做 CPU 拷贝（`src/genie_gpu.rs:1-3`）。
- **关键符号/行号**：`Look` 69；`Gpu` 86-104（D3D11 device/context/shaders/layout/vbuf/cbuf/sampler/raster/blend/msaa/tex）；`set_area` 216；`texture` 244；渲染 Map/Draw/swap 290-337；`#[cfg(test)]` 辅助 277（无 `#[test]`）。
- **直接依赖**：`genie`（1）、`gfx`（1）；被 `genie.rs` 使用。
- **风险**：需要 D3D11/DirectComposition 设备可用；驱动差异；无自动化测试，仅 genie ignored GPU snapshot/bench。

## `src/snow.rs`

- **职责**：菜单栏条带飘雪：独立线程/独立 layered topmost click-through 窗口，不抢焦点（`src/snow.rs:1-2`）。
- **关键符号/行号**：WM `WM_SNOW_RUN/QUIT/LAYOUT` 24-27；`set` 216；`pause` 257；worker 线程 230。
- **直接依赖**：`gfx`（2）、`dock`（1）；被 `main.rs` 在启动、设置雪开关、全屏时 `snow::set`/`pause` 调（`src/main.rs:242,533,617,1007`）。
- **共享/风险**：独立线程 + `PostMessageW` 消息；暂停/恢复与全屏状态同步；测试 2（snapshot ignored 273、`flakes_recycle` 295）。
