# 改动经验与避坑清单（Capsule Taskbar 阶段）

这份文档记录胶囊任务栏开发过程中出现过的问题，以及后续改 Dock / 胶囊 / 预览功能前应检查的耦合点。

## 核心结论

一个功能失效，通常不是新功能直接和旧功能冲突，而是破坏了旧代码依赖的**隐式不变量**：

- 某个 `Item` 一定有 `launch` / 一定是 pinned / 一定是真实应用。
- 某个线程（fan / picker）一定已经启动。
- 某个功能一定存在顶部菜单栏或经典底板。
- 布局一定只有两个胶囊，或者图标一定是居中锚定。
- 配置里的 pinned 列表就是当前画面实际显示的列表。
- 帧缓存 key 已经覆盖所有可能影响绘制的状态。

## 本次实际踩过的坑

### 1. 开始按钮丢失：合成 `Item` 被 `apply_display()` 清空图标
- 开始按钮是运行时插入的合成项，没有 `launch`。
- `apply_display()` 重新加载图标时默认所有普通项都有 `launch`，于是把它当成“没有启动目标的图标”并置空。
- 只留下布局占位，表现为图标消失。
- 规则：新增合成 `Item`（开始按钮、同步项、系统项）时，必须检查所有遍历 `items` 的路径：`apply_display`、`refresh` 的 leaving 流程、`is_app`、`click`、`context_menu`、`update_badges`、dropfiles、拖拽、布局和宽度计算。

### 2. 扇形预览不显示：`fan::start()` 绑定了无关的 AppSwitcher 开关
- `picker::start()` 无条件启动，`fan::start()` 放在 `if AppSwitcher { ... }` 里。
- 关闭 Alt+Tab 切换器后，预览模式正常，扇形模式根本没有创建 `WinOrielFan` 窗口，`fan::show()` 直接返回。
- 规则：窗口预览（fan / picker）的生命周期不能依赖 Alt+Tab 切换器。新增/调整后台窗口线程时，检查启动条件是否真的属于该功能本身。

### 3. 单窗口预览：共享分发入口影响两种模式
- `fan_tick()` 同时决定打开 fan 还是 picker。
- 将候选条件从 `wins.len() >= 2` 放宽到 `wins.len() >= 1` 时，要确认两种模式都支持单窗口布局、点击和关闭逻辑。
- 规则：修改共享调度条件时，至少验证 fan / picker 两条分支和单窗口 / 多窗口两种输入。

### 4. 顶部菜单栏迁入胶囊：假设 `MenuBar` 一定存在
- 胶囊模式不再创建 `MenuBar` 后，`toggle_flyout`、`OpenWifi`、全屏、AI 暂停、AppBar 预留等都需要无 bar 分支。
- 原代码常见写法是 `let Some(b) = self.bar.as_mut() else { return };`，在胶囊模式下会静默什么都不做。
- 规则：隐藏/删除一个窗口或组件前，先搜索所有依赖它的调用路径，并提供替代锚点/生命周期分支。

### 5. 胶囊布局从两胶囊改为三胶囊：几何被多处复用
- 绘制、点击命中、状态悬停、自动隐藏、`fit_window`、`frame_key`、飞窗锚点都依赖胶囊位置。
- 只改渲染会导致点击区域、悬停范围、飞窗弹出位置或重绘缓存不同步。
- 规则：胶囊位置与宽度优先保持单一数据源；修改胶囊数量或顺序时同步检查：
  - `fit_window`
  - 自动隐藏的 `hover_l` / `hover_r`
  - `status_slot_at_cursor`、`status_flyout_anchor`
  - `frame_key`
  - 应用悬停放大范围
  - 资源/状态胶囊的窗口尺寸预留

### 6. 悬停放大：图标锚点变化会影响周围所有元素
- 胶囊图标改为底部锚定、向上放大后，悬停背景、运行指示条、名称标签、点击区域、预览锚点和窗口预留高度都要跟着算。
- 规则：修改图标坐标系/锚点时，把它当作全局几何变更处理，而不是只改绘制函数。

### 7. 帧缓存：新状态没进入 `frame_key` 就不会刷新
- Dock 使用 `drawn` / `frame_key` 跳过相同帧。
- 新增视觉状态（状态胶囊 hover、网络状态、AI 代次、foreground app、resource/status 位置、缩放等）必须进入 key 或显式 `wake()`；否则逻辑变了但画面不更新。
- 同样检查 `apply_display()`、`settings_changed()`、`persist()` 等重建路径。

### 8. 配置文件与运行时显示要分开
- `winoriel:apps` 仍在配置 `Pinned` 中，但胶囊模式要隐藏应用胶囊里的九宫格图标，只保留状态胶囊里的启动台按钮。
- 直接删配置会影响经典模式；正确做法是胶囊模式渲染/刷新时过滤，并处理旧项离开流程。
- 同步 Windows 任务栏固定应用时，需要：
  - 身份去重（AUMID / exe / 名称），避免 File Explorer、Chrome 重复；
  - 迁移 marker 版本化，防止每次启动覆盖用户后续操作；
  - 不丢未知配置键，并保留 WinOriel 原有固定项。

### 9. 图标重复/错配：手动解析快捷方式和原始路径匹配太脆弱
- 只读 `.lnk` 路径并写入配置后不再同步，Windows 任务栏固定项变化会留下旧项；不同来源的同一应用可能保留两份。
- 手动从属性猜测目标程序/身份，遇到 AppsFolder、环境变量、短路径、大小写、启动器、升级路径或缺少 AUMID 的快捷方式时容易匹配失败，运行中的窗口就另起一个图标。
- 修复方式：用 Windows 原生 Known Folder 定位任务栏固定项目录，`IShellLinkW::GetPath` 解析目标，属性存储读取 AUMID，`IShellItemImageFactory` 获取快捷方式实际图标；路径用 `ExpandEnvironmentStringsW` + `GetLongPathNameW` 规范化；按 AUMID / 规范化 exe / profile 去重，并在 Dock 构建固定项时再做一次运行时去重，避免 `best_pinned_match` 因重复项产生 tie 而把运行窗口拆成第二个图标。

### 10. 默认值/模式切换会影响另一套路径
- 默认 `DockStyle` 改为 `capsule` 后，所有只在经典 Dock 成立的逻辑都需要明确分支。
- 改动一个全局设置时，要把 `capsule` 和 `classic` 两种模式都过一遍。

### 11. 原生面板追窗口与胶囊长度抖动（胶囊模式自绘替代原生面板的经验）
- **系统原生弹窗在隐藏任务栏下不可靠**：`Shell_TrayWnd` 被 `SW_HIDE` 后 UIA 子树为空（0 个按钮）；对自动隐藏任务栏调用 `SetWindowPos` 移到屏幕外会被 Explorer 在调用内部直接拒绝并重新隐藏；`ms-actioncenter:` 没有标准 `shell\open\command` 协议处理器。原生窗口靠 UIA/协议打开后再用 `SetWindowPos` 追赶定位，会同时带来启动延迟和落点跳动。最终方案是胶囊模式走 WinOriel 自绘面板（`Flyout::open_above` 一次按槽位锚点定位），经典模式保留原自绘。
- **内容长度变化必须同时动画“外框与内部槽位”并统一命中源**：CPU 百分比、时钟数字等文本宽度变化时，若只缓动胶囊外宽而内部槽位瞬移，或绘制用一套坐标、点击命中用目标布局，都会出现点错位。正确做法：缓动外宽/位置以及每个 item 的局部 `(x, w)`（`step_status_boxes` / `step_xy_boxes`），绘制、悬停高亮、点击命中（`slot_at_in_boxes`）和飞窗锚点（`slot_right_in_boxes`）全部读同一份当前帧动画坐标；动画中不收敛时 `awake` 保持 `true`，收敛后休眠；新动画值必须进 `frame_key` 且保持 `backdrop_gen` 为最后一项。
- **临时禁用状态项不要直接删槽位**：打开系统面板导致 IME conversion mode 暂不可读（`input_method.mode == None`）时，直接删 `ImeMode` item 会缩短胶囊并左移后面的图标。保持槽位常驻，用基准字符宽度锁定槽宽并画叉占位。
- **同语言多个输入法不能只用 `langid` 判断选中项**：微信输入法和微软拼音的 `langid` 都是 `0x0804`，按 `langid` 找第一个永远误选第一个。TSF 输入法（`ProfileData.hkl == 0`）要按 `description` 匹配，纯键盘布局按 HKL 匹配。

## 改动前检查清单

1. 列出本次会影响的共享结构：`Item`、`Dock` 字段、`Config`、布局、预览线程、Flyout。
2. 搜索所有假设，而非只改当前函数：
   - `launch` / `start` / `trash` / `stack` / `batteries` / `pinned`
   - `wins.len() >= 2`、`bar.is_some()`
   - `plate_left` / `plate_w` / `status_left` / `resource_left`
3. 新增视觉或状态时，把状态加进 `frame_key`，确认会 `wake()` 和重绘。
4. 修改几何时，同时核对绘制、命中、飞窗锚点、自动隐藏、窗口尺寸和悬停范围。
5. 修改配置迁移时，保留未知键，使用版本化 marker，兼容经典模式。
6. 修改后台窗口（fan / picker / switcher / tray）启动条件时，检查是否被其他功能开关意外控制。
7. 编译测试通过后，实际运行并截图验证关键场景；不要只依赖单元测试。

## 建议重点回归的组合场景

- Fan 模式 + 单窗口 / 多窗口
- Picker 模式 + 单窗口 / 多窗口
- `AppSwitcher` 关闭 + 使用 Fan 预览
- 显示器 DPI / 分辨率变化后开始按钮仍在
- Capsule ↔ Classic 运行时切换
- 三胶囊布局下状态胶囊点击、飞窗、自动隐藏
- Windows 任务栏固定应用同步去重、保留 macOS 应用按钮与经典模式
- 删除/隐藏一个胶囊或图标后，所有点击区域与缓存同步

## Release 构建注意

Windows 上如果正在运行旧的 `winoriel.exe`，release 构建会因文件被占用失败。先停止进程，执行一次 `winoriel.exe --restore` 恢复被隐藏的 Windows 任务栏，再构建并启动新 exe。
