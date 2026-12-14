# GPU 分支规则修订
用户要求降低标注 CPU 占用并兼容老电脑。本分支允许 shell 使用 egui-wgpu 硬件呈现，保留 padada-render 作为无硬件加速时的 CPU 回退。下文 CPU 限定相应放宽。

# AGENTS.md — Padada 项目开发宪法

> 本文件是本项目的**最高约束**。任何一次开发、重构、修复，都必须先读本文件，并严格按此执行。
> 与本文件冲突的做法一律作废；如确需变更规则，必须先修改本文件并说明理由。

---

## 0. 项目目标（不可偏离）

用 **Rust + egui + 自绘 CPU 光栅外壳** 从零实现一套与 `https://github.com/realskyrin/padada`（macOS 原生截图工具）
**功能一致、交互一致**的截图软件。

- **UI 基准（2026-12-12 起切换，Q2）**：以仓库内 `docs/ui-redesign-spec.md`
  《Padada UI 改版方案与界面规范》为**唯一 UI 基准**。原「界面 UI 与原版 macOS 逐像素一致」条款、
  `docs/padada-设置界面规格.md` 的 `760×560` 固定不可缩放口径、以及 `docs/ui-reference/*.png`
  的固定坐标断言**全部废止**。详见 §0.1。
- 功能对标基准：padada 的实际行为（README、CHANGELOG、源码目录行为），不是"看起来差不多"。
- 技术栈锁定：Rust + egui 0.37；窗口/输入/呈现由 `padada-shell`（winit + softbuffer + CPU 光栅）承担，**不再使用 eframe**。**禁止**改用 C#/WPF/Electron/Qt/Tauri。
- **平台策略（强制）**：
  | 平台 | 定位 | 要求 |
  |---|---|---|
  | Windows 10/11 | 主战场 | 功能完整，`x86_64-pc-windows-msvc`，每个功能必须真机跑通 |
  | macOS | 一等支持 | 必须能 `cargo check` 通过、界面可运行；平台能力按优先级逐步接入 |
  | Linux | **预留，暂不实现** | 必须能 `cargo check` 通过；接口齐备，接入时只补平台目录、不改上层 |
- 交付形态：单进程常驻，双击 Ctrl 唤起，全屏冻结框选 → 标注编辑 → 复制/保存/钉图。
- **任何时候，整仓在三个平台都必须能 `cargo check --workspace` 通过。** 这是不可协商的底线。

### 0.1 UI 基准切换与旧条款废止（2026-12-12，Q2 定稿）

**继续严格执行的工程铁律（不变）**：

- 技术栈锁定 Rust + egui 0.37 + `padada-shell`（CPU 光栅）；
- 颜色只进 `padada-ui::theme::Palette`，几何只进 `padada-ui::layout`，文案只进 `padada-core::i18n::tr`；
- 跨平台能力路由全部收敛于 `padada-platform::assembly`，UI/App/Core 层零 `#[cfg(target_os)]`；
- UI 帧内零系统调用；半透明颜色一律 `from_rgba_unmultiplied` 并受测试守卫；自绘文字一律走 `text_ink_*` 墨迹对齐；
- 铁律一（一次推进一个独立可验收单元）与铁律二（公共逻辑唯一实现）继续有效。

**明确废止并替换的旧 UI 复刻条款**：

1. 第 0 节「界面 UI 与原版 macOS padada 逐像素一致」→ 改为「以本界面规范 + 自有回归为准」。
2. 《padada 设置界面规格》中固定 `760×560`、不可缩放的窗口口径 → 改为默认 `880×640`、
   可缩放、最小 `780×560`（外壳在 Step 3 落地）。
3. 铁律六中「侧栏强模拟 macOS vibrancy 深蓝渐变」→ 废止，改为中性石墨/雾白语义表面层级。
4. 「下拉菜单必须按 AppKit `NSPopUpButton` 规则向右溢出窗口裁切」→ 废止，改为窗口内防溢出、
   可自动上翻的常规下拉。
5. 「允许跨页卡片右边界 706/723 不统一」→ 废止，改为统一公式
   `layout::grid::card_width(available) = min(available, 620)`。
   **注意**：Step 1 只统一了卡片外沿；页内行高、字段右缩、插图留白等仍沿用旧实测值
   （`layout/{files,imagehost,capture,control}.rs` 里的 706/723 注释即历史来源），
   这些内页几何在 Step 3/4 随页面重做，不在本步返工。
6. 「工具栏预览故意裁切主条只露 9px」→ 废止，改为完整展示选区 + 主条 + 侧条。
7. 「保留 macOS 专属术语与红绿灯预览」→ 废止，文案按平台原生习惯与 `i18n::tr` 输出。
8. `tools/ui_check.py` 不再以 `docs/ui-reference/` 原版截图的固定坐标为断言基准，迁移为
   **对本规范的自有布局不变量（统一卡宽、零越界、零重叠）+ 深/浅双肤对比度守卫 +
   核心交互回归**。D14（侧栏第 7 行锚点）是跨平台的布局基准差异，已随新锚点统一；
   Windows 专属的已知偏差只有 **2x ink 折回**（工具格图标 ink 尺寸不作断言）。
9. D20 目标口径为「彻底隐藏任务栏图标 + 首次隐藏一次性托盘引导 Toast」，
   废止「常驻任务栏按钮保底」旧描述；**该口径在 Step 7 落地**，当前代码与
   `docs/FEATURES.md` 的 D20 条目仍记录现状，Step 7 交付时一起更新。
10. 字阶例外（Step 1 记录）：设置页与 `widgets/field.rs` 已切到 6 级标度；
    `history_panel.rs` 的裸字号留待 Step 7、`overlay.rs` / `editor/*` 留待 Step 5/6 重做时收敛；
    图标：`icons.rs` 本步只登记退役计划，Step 6 编辑器重做时迁入 `tool_icons` 并删除（规范 Step 2 验收同步）。
    `theme::TITLE_INK_DY = -2.0` 是标题按 `LEFT_TOP` 对齐的字体度量特例，不参与比例校正。

---

## 1. 铁律（违反即返工）

### 铁律一：一个功能一个功能地做，禁止一次性铺开

- 每次只推进**一个功能单元**（一个可独立描述、独立验收的行为）。
- 禁止"先把所有模块骨架铺满再统一修编译"这种做法。
- 一个功能完成的定义（缺一不可）：
  1. 行为已实现，且与本界面规范（§0.1）及正常桌面软件行为一致；
  2. `cargo check --workspace` 通过、无新增 warning；
  3. 该功能有自己的验收路径，且已手动跑通一次；
  4. 独立提交（commit message 形如 `feat(capture): 窗口自动吸附`）。
- 下一 个功能开始前，先确认上一个功能已验收；不允许并行推进多个未验收功能。

### 铁律二：公共代码 / 公共功能必须抽成唯一实现

- **同一个功能，全项目只允许存在一份实现。** 只要发现第二处做了同样的事，就是缺陷，必须立即抽取合并。
- 判断标准：如果同一段意图在两个地方出现，即使代码字面不同，也算重复。
- 抽取位置按"谁最该拥有它"决定，不按"哪里方便"决定：
  - 纯数据/纯算法（几何、命中文档、导出光栅化、i18n、设置模型）→ `padada-core`
  - 操作系统能力（抓屏、窗口枚举、热键、剪贴板、文件存储）→ `padada-platform`
  - CPU 光栅化（三角形填充、纹理采样、脏矩形）→ `padada-render`
  - 窗口与呈现（事件循环、viewport、softbuffer）→ `padada-shell`
  - 视图与绘制（主题、图标、控件、纹理上传、坐标映射、各视图布局）→ `padada-ui`
  - 状态机与编排（模式切换、输入路由、用例串联）→ `padada-app`
- **已登记的公共实现（只能调用，不许重写）：**

  | 能力 | 唯一实现位置 |
  |---|---|
  | 拖动标注对齐参考线 | `padada-core::alignment` 计算，`padada-ui::editor` 绘制 |
  | Frozen selection UV | `padada_ui::map::selection_uv` |
  | GPU canvas | `padada-shell::gpu` |
  | Shared texture snapshot | `padada-render::TextureStore::snapshot` |
  | 点/矩形几何、归一化、手柄、裁剪 | `padada-core::geometry` |
  | 选区宽高比约束、预设循环 | `padada-core::aspect` |
  | 标注模型、命中测试 | `padada-core::annotation` |
  | 文档 + 撤销快照 | `padada-core::document` |
  | 导出光栅化（文字、马赛克、模糊、聚光灯） | `padada-core::export` |
  | 折线描边（预览、导出共用 tiny-skia 描边规则） | `padada-core::export::stroke_outline` 与导出共用描边参数，`padada-ui::widgets::stroke` 将轮廓转为预览网格 |
  | 中英文案 | `padada-core::i18n` |
  | 设置模型与边界钳制 | `padada-core::settings` |
  | 快捷键动作表、绑定序列化、默认绑定 | `padada-core::shortcut` |
  | 历史上限/时间格式 | `padada-core::history` |
  | 多屏抓屏与虚拟桌面 | `win::screen`（Windows 单屏：DXGI 桌面复制 + GDI 回退）/ `portable::screen`（macOS/Linux + 虚拟桌面拼接 + 快照组装） |
  | 顶层窗口枚举与命中 | `win::window`（Windows：EnumWindows + DWM 边界 + 真 z 序）/ `portable::window`（macOS/Linux），命中唯一 `api::window_at` |
  | 剪贴板图片/文本 | `padada-platform::portable::clipboard` |
  | 设置/历史落盘 | `padada-platform::storage` |
  | 双击 Ctrl 触发 | `win::hotkey` / `macos::hotkey`，统一走 `HotkeyBackend` |
  | Windows 原生录屏与 MP4 封装 | `win::record::capture`（WGC）、`win::record::native`（会话）和 `win::record::video`（Media Foundation） |
  | macOS 原生录屏与系统声 MP4 | `macos::record`（ScreenCaptureKit） |
  | 录屏停止控件 | `padada-ui::recording`，由 `padada-app::app::recording` 调用 |
  | 开机自启 | `win::autostart` / `macos::autostart`，统一走 `AutoStartBackend` |
  | 管理员权限检测 / 启动自动提权 | `win::elevation`，统一走 `ElevationBackend`；macOS/Linux 共用 `api::UnsupportedElevation` |
  | 菜单栏 / 托盘图标 | `win::tray` / `macos::tray`，统一走 `TrayBackend` |
  | 字体文件定位 + **字面索引**（`FontFile`） | `win|macos::fonts`，取字节与缓存只在 `assembly::cjk_font/cjk_bold_font/symbol_font` |
  | 平台装配（**全项目唯一出现 `#[cfg(target_os)]` 的地方**） | `padada-platform::assembly` |
  | 配色 token、字号标度、字体注入、全局 Style | `padada-ui::theme` |
  | **全部几何常量**（窗口/侧栏/内容面板/卡片/行/控件/快捷键） | `padada-ui::layout` |
  | 控件原语（开关、卡片、行、分隔线、胶囊、chip、弹出选择、图标底衬） | `padada-ui::widgets` |
  | egui 按键 → `core::shortcut::Trigger` 的唯一翻译层 | `padada-ui::keymap` |
  | 设置侧栏 12 个彩色导航图标 + 各自色值 | `padada-ui::nav_icons`（`NavIcon::tint()` 是图标色唯一来源） |
  | 图标矢量绘制 | `padada-ui::icons` |
| 设置侧栏导航图标（自绘线标，按 tint 着色） | `padada-ui::nav_icons` |
  | 品牌应用图标位图 | `padada-ui/assets/brand/app-icon.png` + `widgets::paint_app_icon`（生成：`tools/gen_app_icon.py`） |
  | 图片 → egui 纹理 | `padada-ui::tex` |
  | 屏幕坐标 ⇄ 图像坐标映射 | `padada-ui::map` |
  | 框选遮罩绘制 | `padada-ui::overlay` |
  | 选区外观（绿色虚线框 + 8 个圆手柄 + 尺寸标签） | `padada-ui::widgets`（`paint_selection_border` / `paint_selection_handles` / `selection_handle_points` / `paint_size_chip`，框选态与浮动编辑态共用） |
  | 画笔及荧光笔跨轴缩放（含镜像翻转） | `padada-core::geometry::resize_stroke` |
  | 手柄拖拽算式（角/边、比例约束、边界夹取） | `padada-core::geometry::resize_by_handle` |
| 渐变填充（竖/横，唯一 mesh 实现） | `padada-ui::widgets::paint_gradient`（对外 `paint_vertical_gradient` / `paint_horizontal_gradient`） |
| 渐变矩形四角削圆 | `padada-ui::widgets::paint_corner_arcs` |
| 两色线性插值 | `padada-ui::theme::mix` |
| 侧栏面板底色（渐变） | `Palette::panel_side_top/bottom` + `widgets` 两步绘制，只许在 `settings_panel::show` 用一次 |
| 顶栏底色（横向渐变） | `Palette::titlebar_bg/titlebar_bg_right` |
| 标注横排文字输入 | `padada-ui::editor::annotation_input` |
  | 编辑器布局与控件 | `padada-ui::editor` |
  | 设置面板布局与控件 | `padada-ui::settings_panel` |

- 新增公共能力时，**先登记到上表**，再写实现，再在调用处删除旧代码。

**哪些地方"必须"抽成公共代码（判定清单，命中任意一条就抽）：**

1. **同一串数字出现两次**：任何坐标、宽高、圆角、间距、字号、行高、颜色，第二处出现即为重复 → 进 `layout` 或 `theme`。
2. **同一段绘制逻辑出现两次**（开关、卡片、行、胶囊、箭头、底衬、分隔线）→ 进 `widgets`。
3. **同一个色值出现两次**（包括"差不多"的近色）→ 进 `Palette`，并给语义名（`card_bg`、`content_panel`、`nav_sep`、`icon_chip_on`…），禁止在页面里写字面量 `Color32::from_rgb`。
4. **同一个图标画两遍**（侧栏、工具栏、编辑器共用同一图形）→ 进 `icons`/`nav_icons`，颜色用 `tint()` 集中。
5. **同一句用户可见文案出现两次**（"未设置""录制""退出应用"）→ 进 `i18n::tr`，中英两份。
6. **同一套平台能力在两处调用**（抓屏、剪贴板、窗口枚举、热键）→ 只允许 `platform::api` 契约 + `portable`/`win`/`macos` 实现，业务层永远不 `use xcap`。
7. **同一个状态判断散落多处**（"是否允许保存""是否显示副标题"）→ 收进 `core` 的模型方法或 `ui` 的视图结构体派生函数。
8. **两页布局只差参数**（通用页/快捷键页/即将做的 9 页）→ 共性进 `widgets` + `layout`，页面函数只负责"这一页有哪些行"。

反例（明确禁止）：
- 页面里写 `widgets::card(...)` 之后再自己 `painter().rect_filled(...)` 画第二层底；
- 页面里自己算 `y + 44.0` 之类行高，或自己写 `Color32::from_rgb(0x2A,0x2E,0x37)`；
- 为"这一页稍微不同"复制一份 `card()`/`toggle()` 改参数 —— 参数应该是函数入参，不是新函数。

### 铁律三：功能代码与界面代码分离

- 依赖方向**单向**，禁止反向与横向乱依赖。真实依赖图（以各 crate 的 `[dependencies]` 为准）：

  ```
  padada-core   ←  padada-platform  ←  padada-app
  padada-core   ←  padada-ui        ←  padada-app
  padada-render ←  padada-shell     ←  padada-app
  ```

  - `core`：零 GUI、零平台调用，可纯单测。
  - `platform`：只封装 OS 能力，不含界面、不含业务判断。
  - `render`：CPU 光栅化，只依赖 `egui`，无平台 API。
  - `shell`：winit 事件循环 + egui-winit 输入 + softbuffer 呈现，只负责把帧送上去，不做业务判断。
  - `ui`：只做"把数据画成界面"，**不持有业务状态**，不读写磁盘、不抓屏。
  - `app`：唯一持有可变业务状态的地方，负责状态机与输入路由。
  - `ui` 与 `platform` 之间**没有依赖边**：视图层不直接问系统，平台状态由 `app` 以只读视图结构体传入。
- UI 层与 app 层的通信只允许两种方式：
  1. 只读视图结构体（如 `EditorView`、`OverlayView`）传进去；
  2. 动作枚举（如 `EditorAction`、`SettingsAction`）传出来。
  **禁止** UI 层直接改业务字段、直接调 `storage`/`clipboard`/`screen`。
- 业务规则不得写进绘制代码；绘制代码不得包含业务判断（如"是否允许保存"）。

### 铁律四：符合软件工程学的模块边界

- 一个文件只负责一个功能域；文件超 400 行必须按功能拆分。
- 命名规则：`core` 用领域名词（`Doc`/`Annotation`/`Rect`），`ui` 用视图名词（`EditorView`/`OverlayView`），
  `app` 用用例动名词（`begin_capture`/`confirm_selection`/`apply_editor_actions`）。
- 禁止 `unwrap()`/`expect()` 出现在可恢复路径（抓屏失败、文件缺失、解析失败必须走错误分支 + toast）。
- 所有面向用户的文案必须走 `i18n::tr`，禁止硬编码单语文案。
- 所有坐标一律**物理像素**；换算只允许发生在视图边界，且必须用 `padada-ui::map` 的唯一实现。

### 铁律五：每一项开发都必须按跨平台设计（Windows + macOS，Linux 预留）

**从 2026-12-05 起，新增或修改任何功能，第一件事不是写代码，而是判断它要不要碰操作系统。**

1. **先判断，再动手**：这个功能是否需要向操作系统索取数据，或改变操作系统状态？
   - 不需要（纯计算、纯绘制、纯业务）→ 放 `core` / `ui` / `app`，天然跨平台，不必关心本条。
   - 需要 → 必须走下面的"能力路由"流程。

2. **能力路由三步（顺序不可颠倒）**：
   1. 在 `padada-platform/src/api/` 里加 trait 方法或新 trait（**该目录禁止出现任何 `#[cfg]`**）；
   2. 判断能不能用跨平台 crate 实现（`xcap` / `arboard` 之类）：
      - 能 → 实现放 `portable/`，**Windows 与 macOS 共用一份**；
      - 不能 → 各平台目录各写一份（`win/`、`macos/`），未实现者返回 `Unsupported`；
   3. `assembly.rs` 的 `assemble()` 里接入 —— **全项目唯一允许出现 `#[cfg(target_os)]` 的文件**。

3. **禁止事项**：
   - 禁止在 `ui/`、`app/`、`core/` 中出现 `if cfg!(windows)` 之类的平台判断；
   - 禁止各平台自定义自己的数据类型（`Monitor` / `Window` 等一律定义在 `api/types.rs`）；
   - 禁止在 `win/` 与 `macos/` 里重复实现同一段逻辑 —— 那属于 `portable/`；
   - 禁止为了"先跑起来"把 Windows 专用 crate 直接依赖到 `core` 或 `ui`。

4. **能力缺失必须降级，不许报错、不许编译失败**：
   - 未实现/不支持 → 返回 `PlatformError::Unsupported(capability)`；UI 用
     `capability_available()` 查询后置灰该项，**不弹错误框**；
   - 需要用户授权（如 macOS 屏幕录制、辅助功能）→ 返回 `PlatformError::PermissionDenied`，
     UI 引导去系统设置，并提示授权后需重启进程。

5. **每次提交前必须双平台验证**：
   - Windows：`cargo check --workspace` 0 error / 0 warning；
   - macOS：同样 0 error / 0 warning（可在 Mac 机器上跑，或确认改动只触及非平台层）。

6. **Linux 预留约定**：`stub/` 即 Linux 的落位。将来接入 Linux 只需新建 `linux/`
   并实现 `PathsBackend` / `HotkeyBackend` / `AutoStartBackend` 三个 trait、
   在 `assemble()` 加一个分支；`api/`、`portable/`、`storage`、`ui/`、`app/` 全部零改动。

### 铁律六：视觉一致性、取色纪律、改完必回归、换肤只改一处

> **2026-12-12 基准切换注记**：本节中凡以「复刻原版 macOS 截图」为目的的取色/几何条款，
> 按 §0.1 的废止清单执行；其中「侧栏 vibrancy 渐变」「下拉向右溢出裁切」
> 「跨页卡片右边界不统一」「工具栏预览只露 9px」等已明确作废。
> 取色纪律（颜色只进 Palette、半透明用 unmultiplied）、字体 index、墨迹对齐、
> 几何只进 layout 等工程条款继续有效。

界面是这个项目的交付物本身，不是附属品。以下四条每次动 UI 都要执行。

1. **取色必须多点取中位数，禁止单点采样**。
   - 参考图（`docs/ui-reference/*.png`）是 vibrancy 材质截出来的，桌面壁纸会透上来，
     单点取值会得到"偏蓝的假色"（历史上侧栏被抄成 `rgb(32,45,64)`，照抄后既不像参考也不像纯色）。
   - 正确做法：在目标区域取 **7×7 邻域 → 取各通道中位数**（`tools/ui_check.py::median_patch`），
     一块面上至少取 3 个不同位置，三点一致才认。
   - 结论写进 `theme::Palette`，**不再回头改参考图**；参考图只用来定几何和亮度层级。

2. **颜色只能改 `Palette`，不许在别处写色值**。
   - 任何新增颜色先加到 `Palette` 字段（`dark()` / `light()` 各给一个值），再用 `theme::xxx()` 取；
   - `ui/` 与 `app/` 层禁止出现 `Color32::from_rgb` / 十六进制字面量；
   - 换肤 = 换一份 `Palette`（内置 `dark`/`light`，或 JSON 覆盖若干键），
     入口优先级 `--skin=` → 环境变量 `PADADA_SKIN` → `<数据目录>/theme.json`；
   - 换肤失败（键名错、文件坏）**不许改当前皮肤**，只提示，不崩。

3. **改完必须复测，而且只许"加对"，不许"改坏别处"**。
   - 每次改完 UI 代码，先 `cargo test -p padada-ui`（layout 不变量），
     再 `python3 tools/ui_check.py`（真窗口截图量锚点）；两套都绿才算完成。
   - 锚点（`NAV_ROWS`/`CARD_X`/`SC_ROWS`）是**已验收的既成事实**，容差 2px；
     为了修一处而把另一处推出容差，视为返工，不许提交。
   - 每次改动还要人工看一眼三处易坏点：①文字有没有被裁半截；②文字有没有跑到背景/圆角外；
     ③同层控件色调是否一致（尤其是侧栏图标与底部"退出应用"）。
   - 换肤后再跑一遍 `tools/ui_check.py --skin light`：皮肤可以让**亮度方向反转**，
     但不许让层级塌掉（四个面两两必须可区分）。

4. **半透明颜色禁止写 `from_rgba_premultiplied(r,g,b,a)`**。
   - 预乘色的 `rgb` 分量不得超过 `alpha`，否则 egui 会当成**不透明纯色**渲染。
   - 这条踩过坑：`from_rgba_premultiplied(0xFF,0xFF,0xFF,0x0F)` 想把"极淡白"
     画成图标底衬，结果整条侧栏出现 12 个纯白方块；同理分隔线变成实心白线。
   - 规则：半透明一律 `from_rgba_unmultiplied`；已是预乘值时才用 premultiplied，
     且必须满足 `r,g,b <= a`。

5. **图标不是"一种灰白线稿"，每个图标有自己的色**。
   - 色值集中在 `nav_icons::NavIcon::tint()`，形状在同文件 `paint()`；
   - 底衬方块只允许 `widgets::paint_icon_chip` 画（26×26、圆角 7、1px 描边）；
   - 选中项 = 白底衬 + 图标反色成深色，不许"白图标压白底"。

6. **字体必须带 index，禁止使用裁剪过的字面**。
   - `.ttc` 是字体集合，`index` 决定取哪一面。选字体前**必须**读它的 name 表确认，
     不许按"第 0 面一般是常规"猜。实测：
     - `PingFang.ttc`(AssetsV2)：3=SC Regular，7=SC Medium，11=SC Semibold；
     - `Hiragino Sans GB.ttc`：0=W3，**1=.Hiragino Sans GB Interface W3（裁剪字面，禁用）**，2=W6；
   - 这条踩过坑：把 index 1 当粗体用在页面标题上，字形缺笔画，"通用"两字底部被切平，
     看起来像"只显示了一半"。凡是带 `.Interface` / `.UI` 的字面一律不要。
   7. **换字体/换字号会整体位移，位移只能在字体层校正一次**。
      - 行盒高度随字面变化，页面坐标一处都不许跟着改；
      - 统一用 `theme::TEXT_INK_DY` / `TITLE_INK_DY`（`FontTweak::y_offset`）做字形级校正；
      - 换完字体必须复跑 `ui_check.py`，12 行锚点全部回到原值才算完。

   8. **右侧内容区是"一整块大面板"，不是"标题浮在窗口上 + 单独卡片"**。
      - 面板：`x 265→746`、`y 57→545`、圆角 12、1px 描边（`layout::content::PANEL_*`）；
        底色 `Palette::content_panel`，比窗口底亮、比卡片暗。
      - 页面标题与所有卡片/行都在面板**内部**，左内距 `PANEL_PAD = 7`（标题 x=272）。
      - 层级只允许四级：窗口底 < 侧栏/内容面板 < 卡片 < 控件；卡片只比面板亮 5 个点，
        画成"卡中卡"就是错。见 `docs/padada-设置界面规格.md` 的面板一节。

   9. **文字与控件不许互相越界，也不许被裁掉半个字**。
      - 每一行先定"文字可用宽 = 行宽 − 左内距 − 控件宽 − 间隙"，超宽就截断加省略号，
        不许让文字跑到背景外、也不许压到右侧控件；
      - 裁剪矩形只允许用于标题字形的上下呼吸位（`expand2(0, 8)`），
        **不许**用一个比行还矮的 `clip_rect` 去裁整行；
      - 每次改完必须看一遍：标题、每行主文字、快捷键胶囊、退出应用四处是否完整。
   10. **任何"块"的尺寸必须二维量四条边，禁止用一条线或推算代替。**
       - 步骤固定：①横线定左右（横线要穿过块的中部，不能压在描边上）；
         ②竖线定上下（同理）；③再用**描边列/行扫端点**复核——描边是全图最强的
         1px 局部极大，矩形起止只能由它确认。
       - 真正的边界证据是 **1px 描边**，不是"内部颜色看起来没变"。
         面板与窗口底的色差只有 5 个点，叠上 vibrancy 渐变后，一条落在边缘附近的
         竖线会读到"颜色恒定"，那是噪声，不是边界。
       - **禁止用"内容区/卡片位置"反推容器**。推算只能当假设，必须再用描边验证一次。
       - 断言里的期望值**只能来自测量**，不许把实现里的常量抄进断言——否则实现错、
         断言跟着错，回归全绿反而变成假信心。
       - 新增任何块（面板、卡片、行块、胶囊、按钮底）时，**先把四边写进
         `ui_check.py`，再写绘制代码**（测试先行）。
   11. **自己替换 egui 内置控件 = 必须同时替换它的"全部度量"，一个都不许凭感觉。**
       - 触发条件：只要不用 egui 自带控件而自己画（滚动条、ComboBox、tooltip、
         拖拽条、窗口装饰、单选/多选底），本条立刻生效。
       - 动手前必须量齐 **7 个量**并登记到 `layout` + `Palette`：
         ①横向起止 ②纵向起止 ③宽度 ④圆角 ⑤填充色 ⑥轨道/背景色 ⑦长度或位置规则
         （例如滚动条 handle 高 = 视口高 × 视口高/内容高）。
       - 还要量 **"出现条件"**：原版通用页内容装得下时**没有滚动条**，只有需要滚的页
         才出现；轨道、把手都随之整条消失。
       - 细长控件（滚动条、分隔线、进度条）要**横向、纵向各扫两条平行线**：
         一条容易正好压在描边/抗锯齿上，读出来的"边界"是假的。
       - 上一轮就是反面教材：我自己定 14 宽、内缩 0、最小 24、上下再缩 2，
         实际是 12 宽、右内缩 2、无额外最小、纵向与滚动视口完全重合（94..537）。

   12. **"看到了但先不改"必须当场进清单，否则等于没看到。**
       - 任何已识别、暂不处理的差异，立刻写进 `docs/FEATURES.md` 的
         「已知差异待修」表（写清位置、实测值、期望值、来源截图），标 ⬜；
         修完改 ✅ 并附提交号。
       - 只写在对话里、写在回复末尾的"待办"不算数——下一轮上下文一压缩就丢了。
         滚动条长度这一条上一轮就只写在回复里，结果这一轮又从头发现一遍。

   13. **"容器 + 内容"必须两边都量：容器的四条边 + 内容的 ink bbox。**
       - 判定"内容是否居中"一律用**墨迹（ink）中心**，不是行盒中心、不是图标框中心。
         反例：格子里的角标文字用 `Align2::CENTER_CENTER`（居中行盒），8pt 中文字形
         在行盒里偏上，实测差 4px——格子、角标条、卡片四条边全都量对了，唯独内容偏上，
         所以连续几轮都没发现，用户先看出来的。
       - 自绘文字**只能走 `widgets::text_ink_centered`**（按 `galley.mesh_bounds` 居中），
         禁止在页面里用 `Align2::CENTER_CENTER` / `CENTER_TOP` 手画文字。
       - 图标同理要量 ink 的**宽和高**（不只"有没有画出来"）。反例：矩形工具图标
         实测 14×10，真机 16×15——只核对"有图标"，没核对 ink 尺寸，图标偏小一直没暴露。
       - 每加一种"容器 + 内容"组件，`ui_check.py` 必须同时断 ①容器四边 ②内容 ink 位置/尺寸。
   - 换字体会让所有文字块整体位移（苹方行盒比冬青高，实测整体下移 3px）。
     位移**只在字体层用 `FontTweak::y_offset` 校正一次**（`theme::TEXT_INK_DY`），
     禁止去改页面坐标；改完必须重跑 `ui_check.py` 的 12 行锚点。

7. **几何只认 `ui::layout`，字号只认 `theme::size`**。
   - 坐标/尺寸/间距一律来自 `layout::*` 的常量或派生函数，页面里**不许再写几何字面量**；
   - 新增几何先加常量 + 补一条不变量单测（谁包住谁、不许越界、一屏可见几条），再接线。

8. **对比两张截图前，必须各自量出真实格子 bbox，禁止复用笔记里的单点坐标**。
   - 做法：按工具格底色 `#42434B`（容差 7）扫一行/一列，得到「每格 left/right」与「每行 top」；
     `padada` 与 `ccwin` **各扫一次**，周期、首格位置一致后才按 34×44 裁图放大。
   - 背景：曾把笔记里「图标左边 x=299」直接当格子中心，裁出半格错位图，
     据此误判「图标只有 10px」「网格整体左移 11px」，差点改坏本来已对齐的布局。
   - 同一张图里的行 top 也要复核：实测 2026-12-05 滚 249 时 cap 行 top 144/196/248、
     我方 146/198/250（整体低 2px，已在容差内，但要记录而不是假装一致）。


   16. **`scope_builder` 里放控件，必须把父光标推回本行底边。**
       - `ui.scope_builder(UiBuilder::new().max_rect(右侧控件区), ..)` 里的子 Ui 只要
         `allocate`（`popup_choice` / 按钮都必然 allocate），父光标就会被拽回到**子矩形底边**。
       - 后果极隐蔽：行 `allocate` 明明给了 48，下一行却从 130（下拉框底边）开始，
         整张卡被压掉 13px、所有分隔线提前，而"行高常量"看起来完全正确。
       - 规则：`scope_builder` 之后立刻 `ui.advance_cursor_after_rect(行rect)`；
         凡是"行容器 + 右侧控件"的组件，都要把这一点写成注释，防止下一版被删。

   17. **回归断言只写"可验证的相对关系"，不许写死亮度方向。**
       - 反例：断言写「分隔线暗于卡片」，而真机分隔线**亮于**卡片（#3F4148 vs #33353D）。
         代码按真机改对之后断言反而 FAIL，差点为了"让测试变绿"把正确实现改回去。
       - 规则：颜色断言只允许「谁比谁亮 / 可区分」这类随主题可反转的关系；
         取样用"与卡片底色亮度差最大"那一行，深色与浅色两套皮肤各跑一次。
       - 断言里的期望值只能来自真机测量；把实现常量抄进断言 = 假信心。

   18. **同一页里出现多个"同类控件"时，id 必须带行内唯一量。**
       - 反例：文件页两行都有「选择」「显示」两个按钮，id 都用 `("row-path-btn", 0/1)`，
         两行落在同一个父 scope 里 → egui 立刻在按钮上盖红字
         "First use of widget with same id … Second use…"，第二个按钮干脆不画。
       - 规则：行组件先 `let row_id = ui.next_auto_id();`，行内控件用
         `row_id.with(("名字", i))`；不许用 `ui.scope_id()`（同一父 scope 下它是一样的）。

   19. **行高不是全局常量：控件必须接受行高参数，禁止把 ROW_H 写死在控件内部。**
       - 实测：通用页中间行 37、首行 48、带副标题行 58；
         「文件与输出」页普通行 41、组标题行 38、开关行 57.5。
       同一个 `row_toggle` 在两张卡里高度不同，控件里写死 37 的那一版直接矮 20px。
       - 规则：控件签名带 `h: f32`（`row_toggle_h` / `row_widget_h` / `row_path`），
         页面传 `layout::files::*` 这类**页级**常量；只有"全局唯一行高"才允许用默认值。

   20. **卡片右边界不是常数：滚动条一出现，内容区就窄 17px。**
       - 实测：无滚动条 723，有滚动条 706（真机滚动条**占位**，不是浮层）。
         若按"卡片右 −14"摆放右侧控件，两个基准图会差整整 17px，而且看起来像"控件跑出卡片"。
       - 规则：滚动条占位由内容区统一处理（`layout::scroll::RESERVE`，用上一帧判定），
         **页面层一律禁止再写 `available_width() - N` 去"预留滚动条"**；
         任何页面级 `-N` 都必须能指出"真机上的哪两个像素"，指不出就是猜。

   21. **默认值也是"行为"，必须与真机一致，不能随手填。**
       - 本轮踩到：`ask_save_path` 默认 false（真机默认开）、保存目录 `~/Pictures/ccWin`
         （真机 `~/Documents/screenshots`）、录制目录嵌在 screenshots 下（真机与它并列）。
       - 规则：凡是"开关默认开/关、默认目录、默认数量、默认语言"，都算功能行为，
         要在真机首启状态下确认一次，写进 `Settings::default()` 并在 FEATURES 里标一行。

   22. **操作真机取基准图时，鼠标必须落在"不会被响应的空白"上。**
       - 反例：为滚动文件页把滚轮放在「询问保存位置」那一行，结果把开关点关了；
         前后两张基准图开关一开一关，肉眼分辨不出"是代码错还是真机被我改了"。
       - 规则：滚动只允许落在**卡片之间的缝**（13px 间隙）或内容区左右留白；
         每次滚动后先截图自查"有没有控件状态被我改掉"，发现改了要改回来再继续。

   23. **下拉菜单不许用 `egui::Popup`：文字画不出来、点击还被吞。正解是"独立 Area 只画 + 自己算命中"。**
       - 三条实测（都在这台机器上复现过，别再试回去）：
         1) `Popup::menu` 的子 Ui 里，`painter.text`、`ui.label`、`egui::Button` **三种都不显示文字**，
            只有底色/选中蓝条能画出来；`.width()` / `.frame()` 也被忽略。
         2) 换成 `Area(Order::Foreground)` 后**绘制全部正常**，但层内 widget 的 `hovered()` 恒为 false，
            `clicked()` 永不触发；`interactable(true)`、`movable(false)`、`sense(hover)` 都救不回来。
         3) 在同一个 Area 之上，egui 会把这次点击判成"拖动"，**release 帧 `pointer.any_click()` 也是 false**，
            只有 press 帧的 `pointer.any_pressed()` 一定拿得到。
       - 落地范式（`widgets::popup_choice` 就是唯一实现）：Area 只负责画（`interactable(false)`），
         行的 hover/选中/点击**全部按几何自己算**：`row = floor((p.y - rows_top) / row_h)`，
         用 `any_pressed()` 触发，菜单外 press 关闭，Esc 关闭。
       - 附带坑：Area 打开的那一帧 `area.response.rect` 是 `[[160,160]-[452,364]]` 这种占位值，
         拿它做"点外面关闭"会让菜单**闪一下就消失**，并把这次点击穿透给下层输入框。
       - 附带坑：Area 内 `ui.available_width()` 是整屏宽，行宽必须由调用方显式传入，
         否则菜单撑出窗口后被 constrain 整体左移（表现为"菜单跑到左边、右边被裁"）。

   24. **下拉菜单不是"按钮下方弹出"，而是 AppKit `NSPopUpButton` 行为：当前选中项压在按钮上。**
       - 真机实测（两处互相印证，勿再靠感觉）：
         文件页预设（按钮 `454..684 × 327..346`，选中"简短"= idx 1）→ 菜单 `449..759(被窗口裁) × 297..447`；
         录制页录制格式（按钮 `553..692 × 108..127`，选中"手动选择"= idx 0）→ 菜单 `557..759(裁) × 101..179`。
       - 定式：`菜单左 = 按钮左 − 5`；`菜单顶 = 按钮中心 y − (选中索引+0.5)×24 − 3`；
         `行高 24`、菜单上下 padding 3、行左缩进 4、圆角 10、选中行圆角 8。
       - **行高亮条宽度 = 按钮宽 − 1，靠左**；菜单容器宽 = 按钮宽 × 1.5 只是容器，
         高亮条**不跟着撑满**（这一条曾做错，蓝条一直拖到窗口右边缘）。
       - 菜单允许**溢出窗口右侧被裁**（真机就是裁的），不许收进窗口；也不许用 egui 的自动翻转。
       - 菜单底色 `#222428`、选中蓝 `#558ADF`、文字相对行左 +25.5、勾选相对行左 +9。
       - 绘制方式：`Area(order=Foreground, fixed_pos, interactable(false))` **只用来建立这一层**，
         层内一律 `ui.painter()` 按绝对坐标画，不 allocate、不走 `Frame` 布局（`Frame` 在该 Area 里
         实测画不出内容）。

   25. **"猜一个留白"是最常见的一类错，而且它不报错、只是整页偏移。**
       - 反例：给滚动内容加底部 `14px` 内边距，理由是"真机卡底 523、视口底 537 差 14"，
         结果整个文件页往上顶 14px（输入框 368→354）；改成 0 之后逐项对齐（368/430 → 369/431）。
       - 规则：任何 `add_space` / `- N` / `padding` 必须能说出"真机图上哪两个像素"，说不出来就先量；
         量完发现"该是 0"就写 0 并注释清楚为什么是 0。

   26. **等宽/中性色的控件要单独取色，不能套用卡片的蓝调深灰。**
       - 真机模板输入框底色是**中性** (36,36,36)，不是 `#141416`，也不是卡底 `#33353D`；
         抓错色会让输入框"浮"在卡片上（视觉上像另一层）。
       - 规则：新增控件先取三处色（控件底 / 卡底 / 页面底），确认它们的关系，再写 `theme`。

   27. **新增"要系统时间/时区"的能力，必须按铁律五走平台层，不许在 app 里拼 UTC。**
       - 本轮：文件名 `{date}` / `{time}` 需要**本地**墙上时钟。`std::time` 只有 UTC 秒。
       - 落地方式：`api::ClockBackend`（接口）→ `portable/clock.rs`（Unix 唯一实现，mac 与
         Linux 共用）→ `win/clock.rs`（`GetLocalTime`）/ `macos/clock.rs`、`stub/clock.rs`
         （都只 5 行，转调 portable）→ `assembly.rs` 加进元组与 `Backend`。
       - 教训：即使"只差一个数字"，也不要两平台各抄一遍 `localtime_r`；`portable/` 才是归宿。

   28. **图标画布尺寸只能由真机 ink 实测反推，不许按"16 网格"拍。**
       - 本轮实测：同一屏 9 格，真机墨迹最宽 **18px**（矩形、聚光）、最窄 **11px**（箭头、A 笔）。
         SF Symbol 的墨迹会 **overshoot 设计网格**；把画布定成 16px 会让整套图标系统性偏小 12%
         （矩形 14 vs 18、A 笔 8 vs 12），而且**怎么调单格坐标都补不回来**。
       - 规则：`layout::tool_grid::ICON_SIZE` 当前为 **18**；每格图标改完必须量
         "我方 ink 宽/高 vs 真机 ink 宽/高"，**任一方向差 >2px 视为未完成**，不许提交。
       - 量法：阈值 `sum(rgb) > 300`（或灰度 >95）取 bbox；量器先用已知 42px 格间距自校。

   29. **弧箭头的 from/to 要写明"经过哪几个角度"，V 尖由切线推出。**
       - `arc_arrow(c, r, from, to)` 里角度**递增走下半个圆、递减走上半个圆**（屏幕 y 向下）。
         撤销要"左上→上→右→右下"：必须 **152 → −50**（递减）；写成 152 → 335（递增）
         就会绕到下半圈，图上变成一个"小钩"。
       - 箭头 V 的两条臂 = 弧末端**切线方向**各偏 ±35° 反推，不许手填"一条水平、一条竖直"
         （那样会画成歪钩）。同一图标的 V 与弧必须一起改，改一个必错。

   30. **SF Symbol 的"实心 / 空心"必须逐格 6x 放大判定，不许按系列推断。**
       - 本轮翻车三格：图片框（真机=描边框+框内实心山/太阳，我画成实心块挖空）、
         气泡（真机=空心描边气泡+内部描边"三横一竖"）、双气泡（真机=左右**两个都实心**、
         左里挖 A、右里挖星；我画成"左描边右实心"）。
       - 规则：动手前先裁 6x 放大，判定"内部是深色底还是亮色底"，把结论写进该格代码注释；
         判错的代价是整格重画。

   31. **任何交互测试（拖拽重排 / 点击开关 / 滚动）之后，必须把 `settings.json` 复位成出厂布局。**
       - 本轮真实事故：上一轮测"拖拽重排"，把 `rectangle` 拖到了列表末尾并落盘；
         下一次截图时工具栏第一格变成椭圆，差点被当成"图标绘制 bug"去查绘制路径。
       - 复位内容：`toolbar`（23 primary / 7 side / 0 hidden，顺序见 `ToolbarLayout::default_layout()`）、
         `name_preset = Short`、`image_template = padada-{date}-{time}`、
         `record_template = padada-rec-{date}-{time}`。
       - 更好的办法：给 app 加 `--settings-file <path>` 指向临时文件跑测试；
         在加上之前，**手工复位是提交前自检的必做项**。

   32. **UI 帧内禁止任何系统调用，一个都不许。**
       - 起因（2026-12-05）：设置界面**每一页**都卡。`--bench` 量出来
         `cpu p50 = 21.6ms/帧`、fps 37；把 `permission_states()` 换成常量后
         `cpu p50 = 0.10ms`、fps 82——**差 216 倍**。绘制代码一点都不慢。
       - 根因：`view_settings` 顶部每帧调 `padada_platform::permission::permission_states()`，
         它内部是 `AXIsProcessTrusted()` + `CGPreflightScreenCaptureAccess()` +
         `-[AVCaptureDevice authorizationStatusForMediaType:]`，三次**同步 XPC 到 tccd**。
       - 规则：授权、时钟、目录、剪贴板、屏幕信息这类"问系统"的调用，
         **只能**出现在 ①app 层的一次性初始化、②用户动作的处理函数、③后台线程。
         绝不可以在 `view_*` / `draw_*` / `ui()` 的每帧路径里。
       - 落地：`padada_platform::PermissionWatch`（`permission_watch.rs`）——
         后台线程查、通道回传、主线程 `poll()` 非阻塞读缓存、`request_if_stale(..)` 节流。
         **这是全项目唯一的权限读取入口**。新加任何"要问系统"的状态，照这个形状来。
       - 自动兜底：`tools/ui_check.py` 的「静态规则」段会扫描
         `padada-app/src` 与 `padada-ui/src`，命中即 FAIL。

   33. **性能只能先量再改，且必须区分"绘制重"和"在等"。**
       - `--bench` 输出 `cpu`（本帧构建耗时）与 `gap`（帧间隔）两个数：
         - `cpu ≈ gap` → 真的在算，去优化绘制/布局；
         - `cpu ≪ gap` → 在等 vsync 或合成器，改绘制代码没有任何用。
       - 禁止凭"感觉卡"直接去改绘制。本轮用户猜"是不是没做绘图优化"，
         实测绘制 0.1ms——真凶是一次系统调用。**猜测必须先被数字否定或确认。**
       - 各页都要测：内容多少不该影响"骨架"耗时。若「关于」页和「工具栏」页一样慢，
         问题一定在骨架（全局），不在页面。

   34. **半透明颜色一律 `from_rgba_unmultiplied`，并且必须被测试证明。**
       - `from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x1E)` 看着像"12% 白"，
         实际含义是**每通道都加满白** → 渲染成一块不透明纯白。侧栏 hover 白底就是这么来的。
       - `Color32` 内部是预乘存储，**任一通道 ≤ alpha** 恒成立才算合法。
         这条已写成测试 `theme::tests::premultiplied_channels_never_exceed_alpha`，
         宏 `all_colors()` 自动覆盖全部色值（含新增字段）与两套皮肤。
       - 规则：想要"在底上叠 a 的白"，写 `from_rgba_unmultiplied(255,255,255,a)`，
         且 a 必须来自真机实测反解（例：底 (39,56,76) → 悬停 (50,66,85) ⇒ a≈13）。

   35. **坐标单位必须在"数据结构的文档 + 类型声明"里写死，绝不靠注释或口头约定。**
       - 全项目统一：**几何一律逻辑点（points）**，与 egui 同一单位；**图像一律像素**。
         两者之间的倍率只有一个载体：`Snapshot::image_scale` / `App::screen_scale`。
       - 平台原生单位**并不一致**：macOS 的 `CGDisplayBounds` 给点，Windows 的
         `dmPelsWidth` 给物理像素。所以每个屏幕后端在**构造时**用 `BoundsUnit` 自报单位，
         由 `portable/screen.rs` 归一，上层永远看不到差异。
       - **禁止上层再拿 `pixels_per_point` 换算几何**。历史上 `map::physical_to_points`
         就是被这么用的，已**删除**而不是重构：同一坐标轴上存在第二个换算入口，
         就一定有人用错。
       - 新增平台必须在 `assembly::screen_bounds_unit()` 里显式声明单位，
         不许靠默认值蒙。

   36. **"整块桌面铺一个窗口"在 macOS 上做不到，框选窗口只能铺一块屏。**
       - 实测：3360×1080 的窗口请求摆到 `(-1440,0)`，AppKit 落地成 `(0,180)`；
         同样位置放 400×300 的小窗则纹丝不动。**大于单屏的窗口会被拽回可见区域。**
       - 因此统一口径：**框选窗口铺满指针所在的那块屏**
         （`platform::monitor_under_pointer()`），并只抓这一块屏（`platform::capture_screen`，
         见铁律四十）。单屏时与整屏框选完全等价，真机基准就是单屏。
       - `PointerBackend` 把"指针怎么读、怎么折算"关在平台层：macOS `CGEventGetLocation`
         给点，Windows `GetCursorPos` 给像素且**必须按各屏 scale 折回**（多屏异 DPI 没有
         全局唯一逻辑坐标），兜底平台回退主屏。

   37. **"按下时指针下有窗口"不许直接变成选区，否则拖拽框选永远被吃掉。**
       - 旧实现：`pressed` 帧若 `hover_window` 有值就 `selection = 窗口矩形; drag = None`。
         后果是"从窗口上按下再拖出一个自定义区域"完全做不到——只要鼠标下方有窗口，
         拖到最后都是那个整窗。
       - 正解：`pressed` **一律**进入 `Drag::Creating`；"单击选中窗口"只在 `released`
         且位移 < 4px 时用 `hover_window` 兜底。两条路互不抢占。
       - 这个 bug 长期没暴露，是因为窗口几何本身是错的（窗口只盖住半屏），
         指针在屏幕上碰不到真实窗口。**几何修对之后，交互缺陷才浮出来**——
         这提醒我们：几何类修复后必须把所有依赖指针命中的交互重跑一遍。

   38. **几何算式必须抽成纯函数并被测试钉死，不许内联在 UI 里。**
       - `map::screen_rect_in_image(image, snapshot, screen)` 是"桌面逻辑点 → 快照像素"
         的唯一换算点，已覆盖四种情形：单屏 1x / 单屏 Retina / 双屏异倍率 / 越界夹取。
         框选路径改成按屏抓图（铁律四十）后原点恒为 0，这个函数只服务 `capture_virtual`
         的跨屏拼接；**不许在别处再手写一份同类算式**。
       - 理由：切错一个系数，后果是"框选区整体偏移"，而偏移在缩略图上看不出来，
         肉眼几乎无法发现——只能靠断言。

   39. **改完坐标/尺寸必须"多点验证"，一个点通过不算通过。**
       - 固定四点：主屏 1x、副屏 2x、跨屏边界、越界请求；每点核对
         「窗口 bounds」与「框选→文档像素」两组数字，都对了才算完成。
       - 数值来源必须是日志或 `CGWindowList`，不许从截图肉眼估算。

---

## 2. 目录与模块职责（现状基线）

```
D:\AiProjects\padada
├── Cargo.toml                     # workspace：6 个成员、统一版本/依赖/profile
├── AGENTS.md                      # 本文件
├── padada-Windows-复刻方案.md      # 功能全景与平台映射参考（技术栈章节已作废）
└── crates
    ├── padada-core       # 纯逻辑，可单测，无 GUI/无 OS
    │   ├── geometry.rs           Pt / Rect
    │   ├── annotation.rs         Tool / AnnotationKind / Annotation / 命中测试
    │   ├── document.rs           Doc / 快照撤销
    │   ├── export/               导出光栅化（render / shapes / text / effects / fonts）
    │   ├── i18n.rs               Lang / tr / tr!
    │   ├── settings.rs           Settings / clamp
    │   ├── history.rs            HistoryEntry / 时间格式
    │   ├── shortcut/             快捷键动作表 / 绑定序列化 / 默认键
    │   └── toolbar/              工具栏模型 / 布局 / 持久化
    ├── padada-platform   # OS 能力封装（唯一平台边界）
    │   ├── lib.rs                对外出口 + 三条规则说明
    │   ├── assembly.rs           ★ 装配点：全项目唯一按平台选实现的地方
    │   ├── api/                  ★ 接口契约：零 cfg、零 OS，三平台共用
    │   │   ├── mod.rs            ScreenBackend / WindowBackend / ClipboardBackend
    │   │   │                     HotkeyBackend / AutoStartBackend / PathsBackend
    │   │   ├── types.rs          MonitorInfo / Snapshot / WindowInfo（唯一定义处）
    │   │   └── error.rs          PlatformError / Capability
    │   ├── portable/             ★ 可移植实现：Win 与 mac 共用同一份
    │   │   ├── screen.rs         xcap 多屏抓屏
    │   │   ├── window.rs         xcap 顶层窗口枚举
    │   │   ├── clipboard.rs      arboard 剪贴板
    │   │   ├── clock.rs          本地墙上时钟（文件名 {date}/{time} 用）
    │   │   └── upload.rs         图床上传（Win 与 mac 共用）
    │   ├── storage.rs            通用存储逻辑（JSON/历史/缩略图），目录由平台给
    │   ├── permission_watch.rs   权限状态的唯一后台轮询入口（见铁律六·32）
    │   ├── single_instance.rs    单实例锁
    │   ├── win/                  仅 Windows 编译
    │   │   ├── screen.rs         DXGI 桌面复制 + GDI 回退
    │   │   ├── window.rs         EnumWindows + DWM 边界 + 真 z 序
    │   │   ├── record.rs         WGC 录屏（capture / native / video）
    │   │   ├── hotkey.rs         GetAsyncKeyState 双击 Ctrl
    │   │   ├── paths.rs          LOCALAPPDATA / USERPROFILE\Pictures
    │   │   ├── autostart.rs      HKCU Run
    │   │   └── fonts.rs / tray.rs / input.rs / ocr.rs / d3d.rs …
    │   ├── macos/                仅 macOS 编译（接口齐备，部分实现待接入）
    │   │   ├── record.rs         ScreenCaptureKit（含系统声）
    │   │   ├── hotkey.rs         占位（待接 CGEventTap，需辅助功能授权）
    │   │   ├── paths.rs          ~/Library/Application Support、~/Pictures
    │   │   ├── autostart.rs      占位（待接 LaunchAgent）
    │   │   └── fonts.rs / pointer.rs / ocr.rs / tray.rs …
    │   └── stub/                 兜底 = Linux 预留位（XDG 目录已按规范写好）
    ├── padada-render     # CPU 光栅化后端（只依赖 egui，零平台 API）
    │   ├── raster.rs             三角形填充 + 双线性采样 + premultiplied 混合
    │   ├── renderer.rs           Renderer / FrameStats
    │   ├── texture.rs            纹理表（字体图集 / 图片，全进程共享）
    │   └── damage.rs             脏矩形
    ├── padada-shell      # winit 事件循环 + 输入 + 呈现（不做业务判断）
    │   └── lib.rs                事件循环 / 每个 viewport 一个原生窗口 / softbuffer surface
    ├── padada-ui         # 纯视图层
    │   ├── theme/                Palette（dark/light）/ fonts / style / accessors
    │   ├── layout/               capture / content / row / scroll / tool_grid / editor …
    │   ├── widgets/              card / row / toggle / popup / scrollbar / gradient / text …
    │   ├── icons.rs              23 个矢量图标
    │   ├── nav_icons.rs          设置侧栏 12 个彩色图标（含 tint 色值）
    │   ├── tool_icons/           工具栏图标（每工具一格：draw / icon / tests）
    │   ├── tex.rs                图片→纹理（唯一实现）
    │   ├── map.rs                坐标映射（唯一实现）
    │   ├── overlay.rs            框选遮罩视图
    │   ├── editor/               编辑器视图（annotation / bars / view）
    │   └── settings_panel/       设置面板（一页一个文件 + types / tests）
    └── padada-app        # 状态机 + 编排（唯一的 bin: padada）
        ├── main.rs               启动参数
        ├── app.rs                App 聚合 + 事件循环回调（薄）
        ├── mode.rs               Mode / Drag 状态类型
        ├── window.rs             窗口形态（Hidden/Capture/Edit/Settings）
        ├── capture.rs            框选用例
        ├── output.rs             复制/保存/钉图/历史写入
        ├── pin.rs                贴图窗口
        ├── recording.rs          录屏用例
        ├── tray.rs               托盘
        ├── toast.rs              提示
        ├── edit/                 编辑用例（mod.rs + text_editor.rs）
        └── settings_mode/        设置用例（mod.rs + persist.rs）
```

> `app.rs` 只保留字段聚合与事件回调调度，业务用例在 `capture / output / pin / recording / edit / settings_mode / tray / toast` 各模块。
> 新增用例必须新建模块，禁止往 `app.rs` 里塞业务代码。
> 本树只列每层的主要入口；完整模块清单以 `crates/*/src/lib.rs`（或 `main.rs`）里的 `mod` 声明为准，
> 依赖边以各 crate 的 `[dependencies]` 为准（`cargo tree -p padada-app --depth 1` 可复核）。

**依赖版本（锁死，不得擅自升级）：**
- `egui = "=0.37.0"`；窗口/输入 `winit 0.30` + `egui-winit = "=0.37.0"`，呈现 `softbuffer 0.4`，全部由 `padada-shell` 承担。
- `eframe` **已移除**（`Cargo.lock` 中不存在）：`padada-shell` 用 CPU 光栅 + softbuffer 替代 eframe/OpenGL。新代码不要再写 `eframe::App` / `App::update`。
- `egui::Id::new` / `Ui::id` 在 0.37 已弃用：分别用 `Id::unique` / `Ui::scope_id`。


---

## 3. 开发流程（每个功能都走一遍）

0. **开分支**：从 `master` 拉一个只做这一个功能的分支（见「分支纪律」）。**禁止在 `master` 上直接提交功能代码。**
1. **对齐原版**：在 padada 源码/README/CHANGELOG 里确认该功能的真实行为、快捷键、视觉细节。
2. **落到功能清单**：在 `docs/FEATURES.md`（若不存在则新建）中登记一条，含"原版行为 / 验收方式 / 所属模块"。
3. **判归属**：按铁律二判断该功能属于 core / platform / render / shell / ui / app 哪一层；先查"已登记公共实现"表，避免重写。
4. **写实现**：只改该层；跨层需求通过接口（视图结构体 / 动作枚举）传递。
5. **编译**：`cargo check --workspace`，必须 0 error、0 新增 warning。
6. **手动验收**：实际操作一遍，确认与原版一致（含 Esc、Enter、右键、双击等边界）。
7. **提交**：一个功能一个 commit，`feat(scope): 描述` / `fix(scope): 描述`。
8. **更新文档**：勾掉 FEATURES 条目，若新增公共能力则更新铁律二登记表。
9. **合并回主干**：`git checkout master && git merge --no-ff <分支>`，然后删掉分支。

### 分支纪律（2026-12-05 起强制执行）

| 项 | 规则 |
|---|---|
| 主干名 | `master`（本仓库既有命名，不要改成 `main`） |
| 分支命名 | `feat/<模块>-<功能>`、`fix/<模块>-<问题>`、`docs/<主题>`、`chore/<主题>`，例：`feat/sidebar-material`、`fix/scrollbar-metrics` |
| 起点 | 一律从**最新 `master`** 拉出；开工前先 `git checkout master && git pull`（本地仓库无远程可省 pull） |
| 一个分支只做一件事 | 分支里出现第二个功能的改动就是违规，必须拆 |
| 完成条件 | 编译 0 warning + 手动验收 + `ui_check` 通过，才能合回 `master` |
| 合并方式 | `git merge --no-ff`（保留"这是一个功能"的分支痕迹，便于回溯与回滚） |
| 合并后 | 删除已合并分支；`master` 上只留合并提交 |
| 未验收的分支 | 不许合并，也不许删，留在本地 |

**历史说明**：2026-12-05 之前的 27 个提交是**直接落在 `master`** 上的（当时还没有这条规则）。
已合入的历史不追溯重写（重写会破坏所有已交付的提交号）；**从 `v0.2.0-settings` 这个分界点之后，一律走分支**。

---

## 4. 提交前自检清单（逐条打勾，缺一项不许提交）

- [ ] 只做了本次声明的那一个功能，没有夹带无关改动。
- [ ] 没有出现"同一功能第二份实现"；新增共用逻辑已归位到正确 crate。
- [ ] UI 层没有直接读写磁盘 / 抓屏 / 改业务字段。
- [ ] 用户可见文案全部走 `i18n`，中英双语文案都存在。
- [ ] 可恢复路径没有 `unwrap()`/`expect()`。
- [ ] 坐标换算只经过 `padada-ui::map`，没有第二套换算公式。
- [ ] `cargo check --workspace` 通过；`cargo clippy --workspace` 无 `-D warnings` 级别问题。
- [ ] **跨平台（铁律五）**：涉及 OS 的能力已走 `api/` → `portable/` 或 `win/`+`macos/` → `assembly` 三步，未在 `ui`/`app`/`core` 里写平台判断。
- [ ] **跨平台（铁律五）**：Windows 与 macOS 两端 `cargo check --workspace` 均 0 error / 0 warning。
- [ ] 该功能已真实跑通一次，不是"应该能跑"。

---

## 5. 已犯错误档案（同一错误不许犯第二次）

每条都是真实踩过的，格式：现象 → 真因 → 现在由谁兜住。**新犯的错必须追加到本表。**

| # | 现象 | 真因 | 现在由谁兜住 |
|---|---|---|---|
| 1 | 侧栏出现 12 个纯白方块，分隔线变成实心白线 | 半透明写成 `from_rgba_premultiplied`，rgb > alpha 被当成不透明色 | 铁律六·4；半透明一律 `from_rgba_unmultiplied` |
| 2 | 侧栏图标全是一色灰白线，与原版完全不像 | 凭想象画"线稿体系"，没逐页看图 | `nav_icons::tint()` 每图标一色；`ui_check` 出对照图 |
| 3 | 选中项的图标看不见（白图标压在白底衬上） | 选中态没有反色逻辑 | `paint_nav_item` 里选中 = 白底衬 + `icon_chip_on` 深色 |
| 4 | 标题"通用"像是只显示了一半 | 粗体取了 `Hiragino Sans GB.ttc` 的 index 1（`.Interface` 裁剪字面），字形不全 | 铁律六·6；改用苹方 SC Regular(3)/Medium(7)，`FontFile{path,index}` 贯通 |
| 5 | 换字体后整页 12 行锚点整体下移 3px | 新字面行盒更高，改了页面坐标去凑 | 铁律六·7；只在字体层用 `TEXT_INK_DY` 校正 |
| 6 | 标题字形块比原版高、压到卡片 | 字号凭感觉写 22，实测是 20 | 字号只认 `theme::size`；`ui_check` 断标题块 y 范围 |
| 7 | 右侧内容区"散"在窗口上，没有原版那一整块底 | 只画了标题 + 卡片，漏了内容面板这一层 | 铁律六·8；`layout::content::PANEL_*` + `Palette::content_panel` |
| 8 | 卡片比面板亮太多，像"卡中卡" | 卡片色按旧窗口底（无面板）配的，加了面板后没重算层级 | 卡片只比面板亮 5 点；`ui_check` 断"面板 < 卡片 < 控件" |
| 9 | 侧栏底色取成 `rgb(32,45,64)` 之类怪色 | 全屏 `screencapture` 取色被壁纸透色污染 | 铁律六·1；`screencapture -l <wid> -o` 单窗口 + 7×7 中位数 |
| 10 | 改一处、另一处被顶出容差（反复发生） | 没有"锚点即既成事实"的意识，改完只看当前页 | 铁律六·3；`ui_check` 全量锚点，容差 2px，越界即返工 |
| 11 | 同一页里行高/颜色写死在绘制代码中，改一处漏一处 | 公共量没抽干 | 铁律二判定清单第 1/3 条；一律 `layout` / `Palette` |
| 12 | 下拉选择各页高度、箭头、圆角都不一样 | 各页自己用 `egui::ComboBox` | 铁律二；只许 `widgets::popup_choice` |
| 13 | 侧栏底部"退出应用"被列表盖住 | 列表高度按"剩多少画多少"，没给退出行留位 | `layout::nav_list_bottom()` / `quit_row()` 派生函数 + 不变量单测 |
| 14 | 快捷键胶囊、退出应用文字只显示半截或跑出背景 | 控件宽度写死、文字没算可用宽、clip 裁到行 | 铁律六·9；先算可用宽，控件宽来自 `layout::control` |
| 15 | 通用页与快捷键页各自算一套几何，页间对不齐 | 页面函数里塞了布局代码 | 页面只描述"有哪些行"，几何全在 `layout` |
| 16 | 内容面板尺寸比原版小一圈：做成 x 265..746 / y 57..545，实际是 x 250..746 / y 38..545（左差 15、顶差 19） | 只沿"一条横线 y=300"量了左右，"一条竖线 x=740"量上下；而 x=740 恰好压在面板右描边旁，纵向差值被 vibrancy 渐变淹没，读到"恒定"就当成边界证据；上下边正确的证据是 1px 描边（上 y=38、下 y=545），那两条线都没经过它 | 铁律六·10；`ui_check` 增加"内容面板上下边界"断言 |
| 17 | 改完自己看并排图觉得"面板没问题" | 只做并排肉眼对比 + 单点取色，没有做整块形状比对；15–19px 的整块偏移肉眼看不出来 | 铁律六·10；`ui_check` 的矩形断言即"形状比对"，四边都断 |
| 18 | 滚动条位置/大小/长度全不对：做 14 宽、右内缩 0、上下各缩 2、最小长 24、还在通用页也画一条 | 换成自绘时，几何是**我自己定的**，没有一条来自测量；把"系统控件"排除在"块"之外，四边测量规则没触发；轨道与 handle 的宽度、颜色、出现条件全没量 | 铁律六·11；实测 handle 12 宽、右内缩 2、无额外最小、track 与滚动视口同高（94..537）、有轨道底、内容装得下时整条不画；`ui_check` 增"滚动条 x 与宽度""track 上下"断言 |
| 19 | 上一轮我已在回复里写"滚动条 handle 原版更长"，这一轮却又从头发现一遍 | 已知差异只写在对话里，没进任何清单；上下文一压缩就丢 | 铁律六·12；`docs/FEATURES.md` 必须有「已知差异待修」表 |
| 20 | 工具栏页刚接上时卡片高度错一帧、9 列算成别的列数，第二帧才正常 | `ui.available_width()` 在首帧拿到的是"未布局"的值，我直接用它算列数 | `PADADA_DEBUG_LAYOUT=1` 打印锚点自检；列数只由 `layout::tool_grid::columns_for(可用宽)` 决定，且布局按"先量宽再算高"的顺序写 |
| 21 | 预览图的渐变上方和下方各 12px 是纯色，真机是铺满 | `egui::Mesh` 不支持圆角，我先"避开圆角"只铺中间段，等于用缺角换圆角 | `widgets::paint_vertical_gradient`（铺满）+ `widgets::paint_corner_arcs`（四角用底色补弓形）两步法，别处也走这两个函数 |
| 22 | 滚到底时底部留白总是少一截，footer 贴着卡片底 | `ScrollArea` 只管子 UI 的高度，最后一次 `add_space` 不计入 `content_size` | 底部留白并进最后一次 `allocate_rect` 的高度（写成 `26.0 + 15.0` 并注释来由） |
| 23 | 侧栏"工具栏"图标是红橙粉三色，换肤和选中态都不跟 | 图标绘制函数里写死了 `Color32::from_rgb(...)`，压根没读传进来的 `color` | 铁律二判定第 4 条：所有 `nav_icons`/`icons`/`tool_icons` 的笔画颜色只能来自入参 `color`（再追到 `tint()`），函数内禁止出现颜色字面量 |
| 24 | 工具栏页的卡片比别的页窄 18，我一开始按 452 做，右侧滚动条压住卡片 | 把"其它页的卡片宽"当成全站常量，没有对每页单独量 | 每页卡片宽来自 `layout` 的该页常量（本页 434），`ui_check` 增加分页的卡片边界断言 |
| 25 | 工具格角标文字比真机高 4px，整格内容看起来"靠上"（用户先发现的） | `Align2::CENTER_CENTER` 居中的是**行盒**（含 ascent/descent 空白），8pt 中文字形在行盒里天生偏上 | 铁律六·13；`widgets::text_ink_centered` 按 `galley.mesh_bounds` 居中；`ui_check` 断"角标文字 ink 居中" |
| 26 | 矩形工具图标只有 14×10，真机 16×15，同排其它图标看着"不齐" | 只验证"每个工具都有图标分支"，没有量图标 ink 的宽高；`layout::tool_grid::ICON_SIZE` 也没按 ink 校 | 铁律六·13；`ui_check` 断"格 1 图标 ink 尺寸"；图标改动要连 ink 一起量 |
| 27 | 图标"看着发灰发细"就自行加粗、加填充，结果整条侧栏比真机重一档，且反复来回改 | 凭观感判断风格，没先去真机截图**放大 8 倍**确认是描边还是填充 | 铁律六·14；图标改动前必须先出 6–8 倍放大并排图，按放大图定"线宽/填充/尺寸"三件事，禁止凭观感调 |
| 28 | 选中项图标底衬整块变黑 | `Color32` 内部是**预乘**存储，`c.r()` 拿到的是已乘过 alpha 的值，再乘一次 alpha 就把白 0x38 压成近黑 | 任何 alpha 预混都要走 `to_srgba_unmultiplied()`；`theme::blend_over` 是全项目唯一实现 |
| 29 | 侧栏 12 个图标颜色凭印象配，整体偏紫、偏亮，与真机色调对不上 | 没从真机截图上取色，凭"应该是蓝/红/紫"猜 | 铁律六·15；每个图标的 tint 必须从真机截图该图标区域取**最亮像素**，并在注释里写实测值 |
| 30 | 选中胶囊是深蓝块，真机是亮蓝 | `nav_selected` 没量，沿用早期估计值 #547CDA（真机 #8FA9E6） | 同上：容器色与图标色一样，必须实测，禁止沿用旧估计 |
| 31 | 真机图标里"挖空"的部分（图床云里的上箭头）没法画，因为不知道底色 | 图标函数只有 `color`，没有"我身后是什么颜色" | `nav_icons::paint` 增加 `bg` 参数，值来自 `theme::icon_chip_solid()`（唯一真源），换肤自动正确 |
| 32 | 小圆点在 15px 下画成菱形 | `Painter::circle_filled` 在半径 < 4px 时用极少边数近似 | `nav_icons::smooth_circle` 固定 20 边；任何 < 4px 的圆都必须走它 |
| 33 | 工具栏图标（OCR、截图翻译）变成一整块白，里面的"田字"没了 | 拿 `cut_rect` 当"描边矩形"用 —— 它的语义是**底色实心填充**，把内部整块抹平了 | `tool_icons` 内部一律用 `cut_line` 画描边；要矩形框就画 4 条 `cut_line`，不用 `cut_rect` |
| 34 | 表情、插入图片、彩色吸管、气泡类图标画成空心线框，真机是实心（filled） | 把"细线描边"当成了整个工具栏的统一风格，没逐格判定 outlined / filled | 每个图标先判定 SF Symbols 的 outlined 还是 filled；`Icon` 带 `bg` 字段，filled 变体一律"实心 + `cut_*` 挖空内部" |
| 35 | 撤销/重做画成闭合圆环或 U 形，反复调都调不像 | 屏幕坐标 y 向下，`y = cy - r·sinθ`；角度**递减**会画到上半弧，递增才经过下方 | `arc_arrow` 的角度必须递增；改弧线必须单独 12 倍放大验证，不能看整页图判断 |
| 36 | 棋盘、圆环阵、缝隙等细节画了但看不见 | 16px 图标里 < 1.2px 的细节被抗锯齿吃掉 | 细节尺寸一律 ≥ 1.2px；表达不清就换成实心三角/实心块（星形必须四三角拼，描边星会糊成两条斜线） |
| 37 | 第 1 行后 4 格（Marker/Spotlight/Mosaic/Eraser）此前判为"已对齐"，复核发现整体小 30% | 只比了"形状像不像"，没比"占格比例"；且凭上一轮结论跳过了复核 | 每格必须量**墨迹包围盒占 16 格的比例**；交付前整页总图逐格复核一次，不许凭记忆认为"这格已经过了" |
| 38 | 裁剪对比图时把「图标左边 x=299」当成「格子中心」，裁出来全是半格错位；据此连判三个假问题：mine 图标只有 10px、网格整体左移 11px、列周期算错。差点去改根本没坏的布局代码 | 直接沿用上一轮笔记里的一个**单点**坐标当基准，没有先量出格子 bbox；而且 cap 与 mine 各用一套不同的估算坐标，两边根本不同源 | 铁律六·8：对比前必须对两张图各自做一次**工具格底色扫描**（`#42434B`）拿到每格 bbox 与行 top，两边确认一致后再裁；禁止把笔记里的单点坐标当格子原点，禁止 cap/mine 用不同来源的坐标 |
| 39 | 把工具拖进「隐藏的工具」段，松手后什么都没发生，`settings.json` 的 `hidden` 仍为空 | `segments` 的落点只在 `for items` 循环里收集，而隐藏段为空时**没有任何格子被 interact**，循环体不执行 → 这一段压根没进 `segments`；我据此以为是 `dragged()` 没触发，白打了三轮调试日志 | 落点段的收集必须在**段级别**（`resp.rect` + `resp.columns` + `bucket(section).len()`），与段里有没有工具无关；`tool_grid::show` 对空段也要画占位格并返回 `rect` |
| 40 | 空段的插入指示线画到了第 0 格的**右侧**（紧贴浮起格），看着像插到第 1 个后面 | 插入线算法 `if index >= len { 末格右侧 } else { 该格左侧 }`，`len == 0` 时 `0 >= 0` 成立，走进"末格右侧"分支 | 该分支必须写成 `if len > 0 && index >= len`；单测要覆盖"空段插入位"这一档 |
| 41 | 拖到卡片空白/窗口外松手，工具被"提交"到最后一次经过的位置 | 落点每帧只更新"命中某段时"，没命中就**保留上一帧的旧 target** | 没命中任何段时必须把 `target` 清成 `None`（= 松手即取消）；另有 Esc / 失焦中断，用 `!pointer.any_down() && !pointer.any_released()` 判定并丢弃 `ToolbarDrag`，不落盘 |
| 42 | 用 `--scroll=330` 跑拖拽脚本，`hovered()` 全为 false、拖拽全失败，误以为是 `Sense` 或 `interact` 坏了 | 脚本里的格子坐标是我按 layout 日志推的，滚动越界被 clamp 后实际位置与日志首帧不一致；换成 `--scroll=249` 立刻正常 | 交互脚本（点击/拖拽）的坐标只允许取**已实测过的基准滚位**（0 或 249），新滚位必须先截一张图肉眼确认格子位置再跑脚本；`PADADA_DEBUG_LAYOUT` 的首帧值与稳定帧值可能不同，取**最后几行** |
| 43 | 右键菜单第一行文字比真机高 4.5px（墨迹中心 421 vs 425.5），菜单整体也偏大 | 用 `painter.text(.., Align2::LEFT_CENTER, ..)` —— 它居中的是**行盒**不是墨迹，中文字体行盒上下留白不对称；菜单高度又按"56 均分两行"当 28，而真机是 4+24+24+4 | 垂直居中一律走 `widgets::text_ink_centered` / `widgets::text_ink_left`（按 `mesh_bounds` 居中）；量行距要量**两行墨迹中心差**（真机 24），不要用"总高÷行数" |
| 44 | 右键菜单底色画成了纯白，在深色皮肤上像一块灯箱 | 往 `Palette` 加字段时用 `python replace` 一次性插值，锚点是 `preview_bar`，但 dark/light 两个调色板各有一份同名键 → 白色那对插进了 `dark()`，深色那对根本没插进去 | 改 `Palette` 一律**先定位函数区间再替换**（`s.index("pub fn dark()")..s.index("pub fn light()")`），改完必须 `grep` 每个字段**逐条核对两个调色板都有值**；新增颜色字段要同步 `set()`（否则换肤改不动） |
| 45 | 菜单开着按 Esc，设置窗口连同菜单一起被关掉 | UI 层用 `key_pressed(Escape)` 判菜单关闭，app 层同一帧也在看 Esc 并执行"关窗口"，事件没被消费 | 菜单关 Esc 必须 `input_mut(consume_key(..))`，把事件吃掉；app 侧再补一条 `toolbar_menu.is_none()` 作为二道防线 |
| 46 | 权限页状态徽章比真机宽 2px、低 1px，"贴着标题"却总差一点 | 宽度用「文字宽 + 12」是估的，真机实测是「文字 ink + 2×10」；纵向用「行顶 + 标题基线」定位，而标题是 ink 居中、徽章是实心块，两者视觉重心不同源 | 徽章宽 `g.size().x + 10.0`、中心 `LINK_TITLE_DY - 1.0`；实心块与文字的垂直对齐一律比文字 ink 中心再高 1px |
| 47 | 全部 12 个页面的卡片都"糊"在页底上，没有真机那种清晰的卡边 | `widgets::card()` 只 `Frame::fill` 没给 `stroke`；`Palette::card_stroke` 早就量好了（#3F4049）却没人用。卡底色也停在旧估计 #31333C（真机 #33353D） | 铁律二兜住：`card()` 是唯一卡片实现，补 1px `card_stroke` + 卡底改 (51,53,61)；一处改、全站生效。**新增任何"卡/块/条"容器前先查 `widgets::card` 能不能用**，不许再写第二个 `Frame::new().fill(card_bg())` |
| 48 | 拿 `cap_sb.png` 当「通用页」和我们的通用页并排，据此得出"真机通用页有倒计时/窗口阴影/投影大小三张卡、我方只有一张卡"的假结论，还差点去改通用页结构 | `cap_sb.png` 是**「截取与贴图」页**的名字，我按文件名当成了通用页；两张图裁的是不同页面，比出来的差异全是假的 | 对比图的行标题只能来自**截图里那一行页面标题文字**（`settings_panel` 的标题），禁止按文件名/记忆给截图贴页面标签；并排前先各自确认标题栏文字相同 |
| 49 | 通用页字号比真机大一档、行高偏紧、开关与下拉框偏大、卡内左右边距偏小（用户一眼看出，我方此前一直标"已对齐"） | 「已对齐」的判据只有"这一页存在 + 文案一致 + 大致位置对"，从没量过标题 ink 高度、行距、控件尺寸；页面函数里还留着自定的字号/间距字面量 | 度量单位改成"**每页一张实测表**"：标题 ink 高、行 ink 中心 y 序列、控件 bbox、卡内四边距，逐项进 `layout`；`ui_check` 按页断这些量，不许用"看着像"结项 |



## 6. 明确禁止

- 禁止一次性把多个功能混在一起提交。
- 禁止在 `ui` 层或 `app` 层的绘制代码里复制一份 core/platform 已有逻辑。
- 禁止跨层反向依赖（如 core 依赖 egui、ui 依赖 storage）。
- 禁止用"临时复制一份改改"解决依赖问题；必须走接口。
- 禁止硬编码颜色/尺寸散落在各处；颜色进 `theme`，尺寸进视图常量。
- 禁止为了赶进度跳过手动验收，直接把"未验证"标成"已完成"。
- 禁止把 `PixiJS` 引入本项目（用户明确要求过滤该技术）。
- 禁止在 `padada-platform/src/api/` 目录里写任何 `#[cfg]`。
- 禁止在 `padada-platform/src/win/` 与 `macos/` 里重复实现同一段逻辑（可移植的必须进 `portable/`）。
- 禁止把平台判断 `#[cfg(target_os)]` 写到 `assembly.rs` 以外的地方。
- 禁止各平台自定义自己的 `Monitor` / `Window` 等数据类型。
- 禁止因为"Windows 上能跑"就跳过 macOS 的编译验证。

---

## 7. 当前进度基线（随开发更新）

**已实现**：双击 Ctrl 触发、多屏冻结帧框选、窗口吸附、8 手柄调整、放大镜、取色、
选区比例锁定（R 循环 自由/1:1/4:3/16:9，持久化）、Shift 临时等比、
11 种标注工具 + 撤销重做 + 文字输入浮层、复制/保存/钉图、历史记录（存/读/缩略图/清空/再次编辑）、
设置面板（通用/历史/关于）、中英双语。

**工程基线（2026-12-05 已验证）**：
- `cargo check --workspace`：0 error、0 warning（Windows）。
- `cargo test --workspace`：15 个单测全过（aspect 6 + settings 3 + map 3 + tex 3）。
- `cargo build -p padada-app` 成功，`padada.exe` 启动运行 5 秒未崩溃。

**平台层重构（2026-12-05 完成，铁律五的落地基线）**：
- `padada-platform` 已拆为 `api/ + portable/ + win/ + macos/ + stub/ + assembly.rs`。
- 原有 4 个平台文件（`screen/windows/hotkey/clipboard.rs`）全部搬迁，**未新增一份重复实现**：
  屏幕/窗口/剪贴板进 `portable/` 由 Win 与 mac 共用；只有目录、全局按键、开机自启分平台。
- `app` / `ui` 层代码**零改动**即完成迁移，证明接口兼容性守住了。
- Windows：0 error / 0 warning；`cargo build -p padada-app` 成功，`padada.exe` 启动 6 秒未崩溃。
- macOS：0 error / 0 warning（`cargo check --workspace` 实测通过），15 个单测全过。
- Linux：未验证（环境不具备），接口已按 `stub/` 预留。

**未实现（按单功能顺序推进）**：长截图（滚动拼接）、美化（圆角/阴影/渐变背景/内边距）、
图片合并、OCR、翻译、图床上传、区域录屏、文本二维码、钉图缩放与跨应用拖拽、
剪贴板文件进历史、托盘图标与右键菜单、单实例唤起设置、Agent CLI、自动更新、其余 6 种语言。

> 每次开工前先读第 6 节，只挑**一个**未实现项推进。
52. **`ui.scope_builder` 会把父 Ui 光标推到控件底部**：用它画"绝对坐标的卡片内容"，下一张卡片会叠到上一张里。
    绝对定位的控件一律 `ui.interact(rect, id, sense)`（不碰父光标）；`allocate_rect` 只用于**占据空间**的卡片外框。
53. **同一页多个同类控件必须传不同 id**：`ui.interact(rect, ui.scope_id().with("countdown-slider"), ..)`。
    漏了就在右侧弹红字 "First use of widget with same id"，而且交互全乱。
54. **开关语义不许按"合理设计"推理**：padada「窗口截图阴影」关掉后**只有投影消失**，圆角与标题栏照旧。
    凡涉及"这个开关关掉会怎样"的，必须真机点一次、截图、再实现。
55. **修饰键字形要用 SF Pro（`/System/Library/Fonts/SFNS.ttf`）**：Apple Symbols 的 ⌘⌥⇧⌃ 字形明显偏小偏细，肉眼可辨。
    候选顺序写反了整个软件所有快捷键文案都会"看着怪"。
56. **点真机任何控件前，先截一张图确认当前页面**：曾在「通用」页用「截图与贴图」页的坐标点击，误改了别的开关。
    真机的页面状态在多次操作后并不可靠，坐标只对"当前这一页"有效。
57. **文案不许凭印象写**：把「按住 ⌥ Option 后双击 ⌘」误写成"双击 ⌥"，缩略图看不出来，放大 10 倍才发现。
    每一条快捷键/符号文案都要从真机截图放大核对码位（⌘ U+2318 / ⌥ U+2325 / ⌃ U+2303 / ⇧ U+21E7）。
58. ~~侧栏底色是纯灰、与真机 vibrancy 不符~~ —— 2026-12-05 已修（见 60）。
59. **`ui_check` 的采样基准点不能落在「会被本次改动改色」的色块里**：把顶栏从「等于窗口底」改成「比窗口底暗一档」后，
    脚本里 `bg = getpixel((750,30))` 这一行（原本当窗口底用）变成了顶栏色，`内容面板左右边界` 判据直接退化成
    扫描整个窗口（实测 240..749）。基准点必须取**结构上确实属于该色块**的位置（窗口右边距 (752,300)），
    并在代码里写清为什么取这里；改配色后必须重跑 `ui_check` 深/浅两套。
60. **真机侧栏是 vibrancy 材质，不是单色**：实测纵向 (41,56,78) → (35,49,69)、横向左亮右暗；顶栏是**横向**渐变
    (35,42,55) → (28,34,46)。凡是「真机看着有层次」的大色块，都要多点取样确认是「单色 / 单向渐变 / 双向渐变」，
    再决定用 `rect_filled` 还是 `paint_gradient`；渐变 + 圆角必须走 `paint_gradient` 铺满 + `paint_corner_arcs` 削角
    （egui 的 Mesh 不支持圆角），禁止自己再写第二套折角。

61. **手工"近似"系统图标等于白做（2026-12-05）**：padada 是 AppKit 应用，侧栏图标本身就是 SF Symbols。
    先用"粗圆环 + 8 根短线"凑齿轮、"矩形 + 圆"堆云、"框 + 角标"凑截图图标，逐项 10 倍放大对比了
    **14 轮**仍然差一档：齿轮读成同心圆、云读成房子/心形、crop 的交叉方向整个是反的。
    正解：`tools/gen_symbols.py` 在 macOS 上把符号预渲染成**白色 alpha 蒙版 PNG**（15pt/regular/30px），
    存进 `crates/padada-ui/assets/symbols/`，运行时上传纹理 + `tint` 着色。位图与平台无关，
    Windows/Linux 共用同一份资源，不违反铁律五。
    **2026-12-07 起这条不再适用于设置侧栏。** 侧栏是拍嗒自己的菜单，图标只许走
    `nav_icons::paint` 的自绘线标，不要把 SF Symbol 位图加回去。编辑器工具栏图标仍按
    各自的实测形状画，不从这条回退。

62. **图标要和"字形"垂直居中，不是"行框"居中（2026-12-05）**：`rect.center()` 给的是行框中心，
    汉字字形在行框里偏上 2~3px。图标按行框居中就会整体低一档（实测 chip 中心差 2px、icon ink 差 1px），
    肉眼就是"图标比文字矮半格"。统一走 `layout::side::ICON_DY`（当前 -3.0）。
    任何"图标 + 中文"的行都必须按字形对齐。

63. **改图标位置前先量"三件套"**：真机每个导航项有 chip 中心、icon ink bbox、文字 bbox 三个锚点，
    三者关系是「chip 与 icon 同心、chip 与文字**字形**居中对齐」。只量其中一个就动手，
    必然出现"修好图标又压到文字"的连带问题（本项目 2026-12-05 踩过：调完 ICON_LEFT 忘了 ICON_DY）。

66. **同一行的"右边界"只能有一条基准线，不许每个控件各写一个右内边距（2026-12-05）。**
    文件页这一行里，输入框/下拉按钮右边界是 692（卡右描边 706 − ROW_PAD 13 − 1），
    而我给"变量"胶囊单独写了 `CHIP_RIGHT = 24`，视觉上整排胶囊左缩 12px；
    预设下拉又用了 `PRESET_W = 231`（真机 240），左边短 9px。两处都是"按感觉填常数"。
    规则：一行的右对齐控件必须**共用同一个右基准**（能共用一个常量就共用，不能就用同一个
    表达式推导），禁止一个控件一个魔数。新加控件前先量"它右边界是不是也落在 692"。

65. **验证脚本"连点两次"会切换两次状态，害我把功能误判成"画不出来"整整两轮（2026-12-05）。**
    ccwin 窗口首次点击只激活窗口、不落控件，所以我一直用"点两轮"的脚本；但下拉菜单是**开关**，
    第一轮打开、第二轮关掉，截图时菜单已收起。我据此认定 `Area` / `layer_painter` / `Frame`
    "画不出内容"，白改三版绘制路径。
    规则：凡是被验证的控件带**双向状态**（开关、折叠、菜单、勾选框），脚本**只点一次**；
    窗口激活单独点标题栏空白处完成，绝不靠"重点控件"来激活。截图前先 `print(im.size)` 校验尺寸，
    再确认"该出现的像素出现了"，否则先怀疑脚本而不是渲染。

64. **SF Symbol 不是正方形，铺满矩形画布必然变形。** `keyboard` 符号的 `NSImage.size()` 是
    **23×14**（1.64:1），`gearshape.fill` 是 17×17。若用 `drawInRect(0,0,S,S)` 把图形铺进方形
    画布，扁符号会被横向/纵向拉伸——本项目把键盘画成了"方键盘"（12×13，真机 12×8），
    连续 4 轮以为是"符号选错"。**正解**：画布取固定边长，图形按 `w*SCALE × h*SCALE`
    等比居中绘制（见 `tools/gen_symbols.py`）。
65. **位图图标必须"渲染 pt == 显示 pt"，缩放次数越少越锐。** 15pt 资源画到 15px 框是 1:1；
    若资源是 42px 画布而显示框只有 15px，等于缩放 2.8 倍，`sliders` 的三条滑杆会粘成一块、
    键盘按键会合并。本项目的固定关系是：`layout::side::ICON_GLYPH == CANVAS / SCALE`
    （当前 60/3 = 20）。**改任一常数必须同时改另一个**，否则整排图标等比变大变小。
66. **小尺寸图标一定要 3x 超采样。** 14px 目标是像素极限：1x 渲染细节全丢（键盘按键糊成一坨），
    2x 勉强、3x 再双线性缩小最锐。改 `SCALE` 后必须重新量 ink bbox，不能只看"能看见"。
    实测链（同一张 `cap_sb.png` 基准）：`15pt@2x/画布48` → 齿轮 11×10（偏小）；
    `13pt@2x/画布42+GLYPH21` → 14×14（对）；`13pt@1x` → 糊；`13pt@3x/画布60+GLYPH20` → 14×14 且最锐。

67. **"列表能滚"不等于"会滚到选中项"。** 侧栏 12 项放不下一屏，`ScrollArea` 加上了只是能用手滚；
    用 `--tab=permission` 打开设置时高亮的「权限」根本不在可见区，只有右侧标题变了——用户看到的是
    "点了没反应"。**正解**：tab 变化的那一帧调 `resp.scroll_to_me(Some(Align::Center))`，
    用 `ctx.data` 记上一次的 tab 索引判断"变了"，这样用户手动滚列表不会被拽回去。
68. **"滚到底"的位置也必须逐项对真机，不能只对间距。** 本轮项间距（46+6=52）、组间隔（额外 15）
    早就是对的，但列表视口底边差 7px（`NAV_LIST_GAP` 6 vs 真机 13），导致滚到底时整列比真机
    高/低 4px，越往下误差越大（第 1 项差 0、第 9 项差 7）。**教训**：间距对 ≠ 位置对，
    必须拿"真机滚到底"和"我方滚到底"两张图，量同一批项的 y 逐个比。
| 50 | 通用页整卡被压掉 13px：语言行本该 48 高，下一行却从 130（=右侧下拉框底边）开始，四条分隔线全部提前 | `row_widget_extra` 用 `scope_builder` 放右侧控件，子 Ui 里的 `allocate`（`popup_choice` 必然 allocate）**会把父光标拽回到子矩形底边**；`ui.cursor()`/`min_rect` 都被污染 | 铁律六·16；`scope_builder` 之后必须 `ui.advance_cursor_after_rect(rect)` 把光标推回本行底边；此后再别的地方用 `scope_builder` 放控件，同样要补这一句 |
| 51 | 全站行分隔线比真机短一截（左右各缩 14）、颜色比卡底还暗几乎看不见、并且每张卡片比真机高 N px | `widgets::sep()` 自己 `allocate` 了 1px 高度、两端缩进 `ROW_PAD`、颜色用 `row_sep()`（比卡底暗）。真机是：线**通栏**（与卡片同宽）、**不额外占高**（1px 已含在行高里）、颜色**比卡底亮一档** | 铁律二兜住：`sep()` 是唯一分隔线实现 —— 零高度、通栏、`theme::card_stroke()`；行高里已包含这 1px。任何页面都不许再画第二条分隔线 |
| 53 | 「文件与输出」页卡片比通用页窄 17px，右侧按钮看起来"跑到卡片外" | 两页基准图的卡片右边界本来就不一样：无滚动条 723、有滚动条 706。真机滚动条是**占位**的，我按 overlay 实现，内容宽度不缩 | 铁律六·20；滚动条占位统一在内容区处理（`layout::scroll::RESERVE`，上一帧判定、本帧收窄） |
| 54 | 工具栏页卡片反而比真机窄 17px：断言 `x=706` 两侧都是面板色、预览图右端 674（应 692） | 早先为了"给滚动条让位"在页面里写了 `available_width() - 18`，属于凭感觉猜边距；加上统一占位后同一条边距被扣了两遍 | 铁律六·20；页面级 `-N` 必须指得出真机上的两个像素，指不出就删掉 |
| 55 | 文件页第二行「选择/显示」按钮位置盖着红字、并且没画出来 | 同页多行同名按钮共用一个 id（`ui.scope_id()` 在同一父 scope 下相同），egui 判定为重复控件 | 铁律六·18；行组件先 `ui.next_auto_id()`，行内再 `.with((名字, i))` |
| 56 | 文件页开关行矮 20px、组标题后缺一条分隔线 | 开关行 57.5、组标题行 38 是**这一页**的度量，通用页是 37；控件里写死 `ROW_H` 就必然错 | 铁律六·19；控件接受行高参数，页面传 `layout::files::*` 页级常量 |
| 57 | 下拉菜单展开后 6 项文字全不见，只剩一条蓝色高亮条；换了 Frame+label、Button 都一样 | `egui::Popup::menu` 的子 Ui 在这个版本画不出任何文字（底色能画）；改 Area 后能画，但层内 hovered 恒 false、点击被吞 | 铁律六·23；正解=独立 Area 只画 + 按几何算 hover/点击 + 用 `any_pressed()` |
| 58 | 预设下拉 6 项菜单从按钮**上方**弹出，盖住了「截图质量」卡 | 行高 35 + 上下 margin 8 → 菜单总高 220，`按钮底 346 + 220 + 边距 > 560`，egui 自动翻转方向 | 铁律六·24；行高压到 30（`Margin::symmetric(10,5)`），弹之前先算"放不放得下" |
| 59 | 文件页滚到底时整整一屏比真机高 14px，所有行线统一 +13~14 | 给滚动内容加了"14px 底部内边距"，理由是卡底 523 与视口底 537 差 14；实测真机该值为 **0**，改 0 后输入框 368/430 vs 我方 369/431 | 铁律六·25；padding 必须指得出真机两个像素，指不出就量，量出 0 就写 0 |
| 60 | 模板输入框像"浮"在卡片上，和卡1/卡2 的控件不是一层 | 输入框底色套了 `#141416`，真机是中性灰 (36,36,36)；卡片是带蓝调的 `#33353D` | 铁律六·26；新控件先取三处色再写 theme |
| 61 | 文件名 `{date}/{time}` 差点在 app 里用 `SystemTime` 拼 UTC，本机 8 点会显示 0 点 | 时区属于操作系统，`std::time` 只有 UTC 秒 | 铁律六·27；新增 `api::ClockBackend` + `portable/clock.rs`（Unix 唯一实现）+ win/macos/stub 转调 + assembly 接入 |
| 62 | 工具栏 30 个图标整体比真机小一圈（矩形 14 vs 18、聚光 14 vs 18、A 笔 8 vs 12），怎么调坐标都补不回 | 我把画布 `ICON_SIZE` 按"16 网格"定了 16px，但真机 SF Symbol 的**墨迹会 overshoot**：实测同屏 9 格最宽 18px（矩形、聚光）、最窄 11px（箭头、A 笔）。画布 16 时所有图形被等比压进 16，系统性偏小 12% | 新增铁律六·28：**图标画布尺寸只能由实测 ink bbox 的最大值反推，不能按"16 网格"拍脑袋**。当前 `ICON_SIZE = 18`。任何图标改完必须量"我方 ink 宽度 vs 真机 ink 宽度"，差值 >2px 视为未完成 |
| 63 | 橡皮连续两版四角出现缺口、被画成"两个 L 形箭头"；手算 12 点折线怎么调都对不上 | 圆角多边形必须用**二次贝塞尔倒角**（每顶点取两邻边切点、以顶点为控制点插值）。手算"每角裁掉 d"的折线在 16px 下端点对不齐，必然漏洞 | 铁律二兜住：已在 `tool_icons` 里加唯一实现 `round_path` / `round_poly`。**任何圆角多边形图标一律调用它，禁止图标内手算折线** |
| 64 | 撤销/重做画成"小钩"，只绕了下半圈；同时旋转箭头的谷 V 方向是乱的 | `arc_arrow(from, to)` 中角度**递增走下半圈、递减走上半圈**（屏幕 y 向下）。撤销要的是"左上→上→右→右下"，必须递减（152→-50）；写成递增 152→335 就绕到了下半圈。箭头 V 的两条臂必须按弧末端的**切线方向**各偏 35° 张开，随手写"一条水平一条竖直"会画成歪钩 | 铁律六·29：弧箭头的 from/to 必须写明"经过哪几个角度"并在注释里写清，箭头 V 由切线推出，不许手填 |
| 65 | 图片框、气泡（OCR）、双气泡三格最初全画反了：真机是「空心描边」，我画成「实心块挖空」；双气泡真机两个都是实心，我画成一个描边一个实心 | SF Symbol **同一系列里实心和描边混着用**，不能按"这是 xx 系列所以是实心"推断。必须逐格 6x 放大看清"内部是深色底还是亮色底" | 铁律六·30：每格图标动手前必须先 6x 放大判定实心/描边，把判定写进代码注释；判错的代价是整格重画 |
| 66 | 有一次截图里工具栏第一格突然变成椭圆、`rectangle` 跑到了末尾，差点当成绘制 bug 去查 | 上一轮做"拖拽重排"交互测试时把顺序拖乱了，写进了 `~/Library/Application Support/padada/settings.json` | 铁律六·31：**任何交互测试（拖拽、点击、滚动）之后必须把 `settings.json` 复位成真机出厂布局**，再截图。否则下次截图会被误判成渲染 bug，白烧一轮 |
| 52 | 改对之后 `ui_check` 反而 FAIL：断言写「分隔线暗于卡片」，而真机分隔线是**亮于**卡片 | 早年凭感觉写了"分隔线要比底色暗"这条断言，从没在真机截图里验证过方向；后来代码按真机改对了，断言就把它判死 | 铁律六·17；断言只能写「可验证的相对关系」，不许写死"更暗/更亮"这种方向假设；深色线亮于卡底、浅色线暗于卡底，判据用"与卡底亮度差最大 + 随主题反转" |
| 67 | 鼠标移到左侧菜单项，出现一块"很不协调的白底"，和 Padada 的观感完全不是一个东西 | `theme::tile_hover` 写成 `from_rgba_premultiplied(0xFF,0xFF,0xFF,0x1E)`。`Color32` 是预乘存储，rgb=255 表示"每通道加满白"，alpha 只有 30 也照样糊成不透明纯白。同时 alpha 30 也比真机实测的 13 亮一倍多 | 铁律六·34；新增 `theme::tests` 三条不变式（预乘通道≤alpha / hover 层必须半透明 / 两套皮肤都要过），`all_colors()` 由宏生成所以新字段自动纳入 |
| 68 | 设置窗口"整个都很卡"、左右两栏滚动卡、拖窗口更卡；用户猜是"没做绘图优化" | 不是绘制。`view_settings` 每帧调 `permission_states()`，内部三次**同步 XPC 到 tccd**（AXIsProcessTrusted / CGPreflightScreenCaptureAccess / AVCaptureDevice 授权状态），实测 **21.5ms/帧**；绘制本身只要 **0.1ms**。因为调用写在 `view_settings` 顶部、与 tab 无关，所以「关于」这种空页也一样卡 | 铁律六·32；新增 `--bench` 探针（铁律六·33）+ `PermissionWatch` 后台线程 + `ui_check.py` 静态规则 |
| 70 | 双屏下框选窗口只有 1680×540，只盖住主屏右下角一块，副屏完全没反应 | `portable/screen.rs` 注释谎称"所有坐标均为物理像素"，而 macOS 的 `CGDisplayBounds` 给的是**逻辑点**；上层 `fill_screen` 又用 `ctx.pixels_per_point()`（本机报 2）除了一次，虚拟桌面 3360×1080 被除成 1680×540 | 铁律六·35；平台层用 `BoundsUnit` 自报单位并归一，`map::physical_to_points` 直接删除，`assembly::screen_bounds_unit()` 显式声明 |
| 71 | 窗口尺寸修对后，副屏仍然框不到——3360×1080 请求摆到 `(-1440,0)` 落地成 `(0,180)` | AppKit 会把**大于单块屏**的窗口拽回可见区域；小窗口放同样位置则不动。跨屏大窗在 macOS 上根本摆不出来 | 铁律六·36；改"铺满指针所在屏"+ 冻结帧按屏裁剪，`PointerBackend` 把指针单位差异关进平台层 |
| 72 | 修几何时顺手发现：在窗口上按下再拖，选区总是整窗，自定义框选永远失败 | `pressed` 帧发现 `hover_window` 就直接 `selection=窗口; drag=None`，`Drag::Creating` 从未建立 | 铁律六·37；`pressed` 一律进 Creating，点选窗口只在 `released` 位移<4px 时兜底 |
| 73 | 用脚本验证"200×100 拖拽"时，日志显示选区是 (273,181,1037,848) 的窗口矩形，白查了两轮 | 测试脚本用 `kCGEventMouseMoved` 发拖动，按键按下时该事件被系统忽略，指针位置不更新 → 选区始终为空 → `released` 兜底成悬停窗口。**工具本身错了，不是被测代码错** | 铁律六·39；拖动必须发 `kCGEventLeftMouseDragged`。另：新增 `PADADA_DEBUG_SEL` 一次性日志比反复截图猜快得多 |
| 74 | 一度以为没有 ppp 参与就能"直接搬 bounds"，结果连设置窗口居中都要重算 | `show_settings_window` 里也在除 `pixels_per_point`；改成按逻辑点算 `主屏中心 - 半窗` 后落在 (580,260)，正是 1920×1080 中 760×560 的精确居中位 | 铁律六·35；凡出现 `pixels_per_point` 参与几何的地方都要逐个审，不止抓屏路径 |
| 75 | 双击 Ctrl 截图**完全没反应**，而 Ctrl+Shift+数字 一切正常（同一个后端） | 两个独立原因叠在一起：① Raw Input 对**左侧**修饰键报的是通用码（左 Ctrl=0x11、左 Shift=0x10、左 Alt=0x12），具体码 0xA2/0xA0/0xA4 只有右侧带 E0 时才出现，旧 `mod_bit` 只认具体码 → 一个边沿都收不到；② 键盘 Raw Input 是**进程级、后注册覆盖先注册**，热键线程在 `App::new` 起，和 winit 的 `EventLoop::build()` 抢时序，winit 会把键盘注册到自己窗口上 → 时灵时不灵。**分辨特征**：能收到 `WM_HOTKEY`（RegisterHotKey 那条路）却收不到 `WM_INPUT`，就不是"热键没注册上" | 铁律六·40/41：左侧修饰键的通用码必须映射到左位；热键线程改到**首帧**（`run_app` 之后）启动，并用 `GetRegisteredRawInputDevices` 做归属守卫（`PADADA_DEBUG_HOTKEY=1` 可看每个原始按键） |
| 76 | 同一笔画，预览里拐角是"倒角"、两端是"平头"，画完一提交（导出）却变成圆角圆头，线头和拐角会"挪半格" | 预览用自己拼的 ribbon（miter 上限砍到 1.0 = 倒角、不画 cap），导出用 tiny-skia 的 Round/Round；两边只是"差不多"，没有同形 | 铁律二：`ui::widgets::stroke` 现在按 tiny-skia 的几何拼——内侧交点共用、外侧半径=半宽的圆弧扇面、两端半圆；并加"预览 vs 导出"回归测试（包围盒 ≤1.5px、双向 1px 内、重心 ≤0.5px） |
| 69 | 反复"感觉卡"就想改绘制，改了也没用；一开始连"卡在哪一层"都说不清 | 没有量化工具。`sample` 抓到的都是空闲线程池，看不出问题；真正有用的证据是"把可疑调用换成常量再量一次"的 A/B | 铁律六·33：卡顿一律先用 `--bench` 拿 cpu/gap，再用"替换成常量"做 A/B，禁止先动绘制代码 |
| 77 | 放大镜的镜片环一半长在圆外、外圈反色 hairline 被夹在红环**内部**（截图里是一条白线夹在红环中间） | 把 `painter.circle_stroke(..)` 当成"居中描边"来摆环（传 `radius − ring/2`）。epaint 的 `tessellate_circle` 用的是 `PathStroke::outside()`：描边从给定半径**向外**长，环区间变成 `[r−ring/2, r+ring/2]`，hairline 自然落进环里 | 铁律二：环区间照导出 `[radius−ring, radius]` 画 → 半径传 `radius − ring`；hairline 从 `radius` 起画；断言 `ring_sits_inside_lens_and_hairline_outside` 用 `Shape::Circle` 的 radius/stroke.width 钉死内外位置 |

### 铁律四十：抓图必须按屏取原分辨率，不许"拼整桌再切"

`ScreenBackend::capture_monitor(bounds)` 是框选路径的唯一入口，返回**该屏原分辨率**图像
（Retina 屏 1440×900 点 → 2880×1800 像素，`image_scale=2`）。

`capture_virtual()` 保留给"整张桌面一张图"类需求，其语义是**按主屏倍率统一采样**：
多屏异倍率时，非主屏的图会被重采样到主屏倍率。所以它**不能**用于框选/subregion，
因为那会把 2x 屏的像素直接丢掉一半。

框架设计约束（为什么不能靠上层"凑"）：`Snapshot.image_scale` 只有一个值，而多屏异倍率
时每块屏本该有自己的倍率。一张画布里塞两个倍率就是错的，别去补第三个换算入口。

### 错误 75：副屏 Retina 截图被降成 1x（分辨率减半，肉眼可见糊）

**症状**：在 2x 副屏（1440×900 点）拖 200×100 点，产出 200×100 像素；同操作在主屏
（1x）也是 200×100 像素。表面"两边一致"，实际副屏丢了整整一半像素。

**原因**：`capture_virtual()` 按**主屏** `image_scale`（本机 1.0）建画布，
把副屏 2880×1800 源图 `Triangle` 重采样进 1440×900 的槽位。诊断工具 `monitors_probe`
早就打印过 `snapshot 3360x1080 ... image_scale=1` —— 那行就是证据，但当时只当"信息"看过去了。

**判据（必须跑，别靠眼睛看）**：
1. `monitors_probe` 打印「该屏抓图 WxH image_scale=S」，须满足 `W = bounds.w × 该屏 scale`。
2. 框选 N 点 → 剪贴板像素 = `N × 该屏 scale`（2x 屏必须翻倍）。

**教训**：诊断输出里每一个数字都是断言。看到 `image_scale=1` 而屏 scale=2 时，
这不是"参考信息"，这是 bug。以后凡是探针打印出的倍率/尺寸，都要和显示器声明值比对一遍。

## 铁律四十一～四十五（逐像素复量的方法论，2026-12-05 补）

**四十一 · 一次复量必须同时覆盖三类 ink**：① 分隔线/描边（结构）、② 文字 ink（排版）、
③ 行内居中控件 ink（开关白点、下拉底、箭头）。只比 ①② 就宣布"对齐"是无效验证——
本轮录制页正是靠 ② 的 dy 硬凑把 ① 凑对了，而 ③ 全部偏 1px（开关 172..187 vs 171..186、
下拉 308..327 vs 307..326），肉眼在 760×560 里看不出来，2x 放大立刻暴露。

**四十二 · `card` 的描边会内缩内容 1px，真机不会**：`egui::Frame` 只要带 `stroke`，
内容 rect 就再 shrink 1px（内容从卡顶 +1 起）。真机 AppKit 的描边画在层上、不占内容。
后果：用真机原始行高（46/77/77/46）摆，四行会整体晚 1px，且累积到卡底。
需要 1:1 的页面用 `widgets::card_flat`（描边最后画、纵向不缩、横向缩 1）。

**四十三 · 分隔线不占布局高度，行高 ≠ 线间距**：真机的行分隔线是"覆盖画在行末那一行"，
不推布局。`widgets::sep/sep_at` 已是零占位，但**线画在哪一行**仍要逐条对：
`sep_at(ui, 0)` 画在已用区域底边，`sep_at(ui, -1)` 画在上一行。录制页四条线
140/217/294/340 就是分别用 -1 / -1 / 0 / 描边 得到的，不能一律 0 或一律 -1。
**禁止**把"线间距"（46/77/77/46）直接当行高用——那会每行多 1px。

**四十四 · AppKit 是光学居中，egui 是几何居中**：真机开关滑块 ink 171..186、轨道中心
179.5（滑块比几何中心高 0.5）；chevron ink 114..122、按钮中心 117.5（低 0.5）。
所以居中控件要留 ±0.5 的补偿位，**补偿值和它的实测依据必须写在常量/调用处的注释里**，
否则下一个人（或下一轮的我）会把它当噪声删掉。

**四十五 · 形状与色值也要比，不只比盒子**：本轮漏掉两处——开关滑块是 26×16 的**胶囊**
（不是 ⌀16 圆点）、色 `(227,228,228)`（不是纯白 255）；下拉右侧是**两个独立的小 V**
（上下各 6×4、中间空 1px），不是单个菱形。这两类差异在缩略图上几乎不可见，
必须把控件区裁出来放大 2x 再看 ink。

## 错误 76～78

**错误 76 · 把「线间距」当「行高」**：录制页第一版行高取 46/77/77/46（= 分隔线间距），
落地后四条线变成 141/218/295/341，逐条 +1。根因是 `sep` 当时还占 1px 布局高度，
且 `card` 描边又内缩 1px。教训：**行高要从"行矩形"反推，不能从"线间距"反推**。

**错误 77 · 只复量文字、不复量控件**：文字用 dy 硬凑到像素级后，我宣布"四行全部对齐"，
但开关还偏 1px、滑块形状和色值全错（Circle ⌀16 纯白 vs Pill 26×16 (227,228,228)）。
教训：见铁律四十一，控件 ink 是必检项。

**错误 78 · 没意识到 `sep` 占高度**：`sep` 最初 `allocate(1px)`，等于给每行多加 1px，
12 个页面全部受影响，且被各页的"实测反推常量"吸收掉、看不出来。现已改成零占位覆盖绘制。

---

## 铁律四十六～五十（"为什么没发现问题"的根因沉淀，2026-12-05）

**四十六 · 没有真机同页截图，就不许说"对上了"**：本轮之前几轮的对位是拿"上一版自己画的
截图"当基准，等于自证。真机 padada 一旦没开，我就只能凭记忆/凭常量推断，于是
窗口底色、滚动条占位、工具栏卡宽、红绿灯形态这类"背景件"整批留在错误状态。
**收尾一页前必须**：`open -a /Applications/padada.app` → 点菜单栏「设置」→ 用**坐标点击**
侧栏（AX 树在 SwiftUI 窗口下取不到 children，`axpress` 会静默 not found）→
`screencapture -l <wid> -o`。并用"页面标题 ink 宽度"校验真的切过去了。

**四十七 · 滚动条必须实测「占位 / 不占位」，不能从"这页需要滚"推断**：本轮最贵的错误。
我按 legacy scroller 的常识做了"出现滚动条 → 内容收窄 17px"，而真机八页的卡片右描边
**一律 x=723**（包括需要滚动的页），滚动条浮在 723..746 的留白里。
判据只有一个：**扫目标页卡片右描边的 x**。
同时真机滚动条**常显且有轨道**（track (46,48,55)、handle (162,163,167)、宽 11），
不要自作聪明做成"淡出"。

**四十八 · 同一属性跨页可以不同，禁止统一成全局常量**：工具栏页卡片右边界是 **706**，
其余七页是 **723**。任何"我把它统一了"的改动都要先在真机上逐页量一遍再动手。
常量名要写明适用页：`tool_grid::CARD_RIGHT_INSET`。

**四十九 · 背景件要单独量一遍**：窗口底色 `(33,34,40)`、内容面板底 `(39,42,49)`、
标题栏渐变、红绿灯三点（x 9..22 / 32..45 / 55..68，y 9..22，⌀14，关闭点 (236,103,101)、
另两点禁用灰 (70,78,91)）。这些都不在"卡片对位"的复量范围内，但它们决定整窗观感，
而且错一眼就能被用户看出来。**每页收尾时的复量清单要显式包含"窗口四角 + 面板外圈"**。

**五十 · 差异块统计当作收尾闸门**：`16×16 网格 + 阈值 26 + 单块 >90 像素` 的差异块计数，
本轮从 1651 降到 758。剩余块必须能逐块解释（数据不同 / 字体渲染 / 已知遗留），
解释不了的块就是没发现的 bug。

## 错误 79～83

**错误 79 · 把「显示器 pill」当成窗口装饰**：真机窗口左上角是 macOS 三个圆点，
我照着一个缩略图里的模糊白块画了个显示器图标，一错就是十几轮。根因是**没有把这个
32×32 的区域裁出来放大看**。凡是小于 40px 的装饰件，必须裁出来放大 6x 以上再判读。

**错误 80 · 用 `painter.text + Align2::LEFT_CENTER` 画控件内文字**：egui 居中行盒，
苹方行盒比 ink 高、且字体 tweak 已把整体上挪 3px，结果是下拉值整体偏上 2.5px。
项目里早有 `widgets::text_ink_left/centered`，但新页面又手写了一遍 —— 这就是
"同一功能第二份实现"的典型。控件内文字一律走 ink 函数。

**错误 81 · 字号按"层级"给，不按实测给**：下拉值给了 13（与标题同级），真机是 12；
4 个中文字的 ink 宽度一个是 47、一个是 51，差 4px 在当时被当成"字体渲染差"放过了。
**字形宽度是能反推字号的**：`ink宽 / 字数 ≈ 字号`，4 字 47px 就是 12pt，不是 13pt。

**错误 82 · 侧栏用 `scroll_to_me(Center)` 做 reveal**：打开第 5 项「录制」时把列表
拽到中间，侧栏首项从「通用」变成「快捷键」。`ui.clip_rect()` 在 ScrollArea 的
`show` 闭包里当帧不可靠（改了之后反而变成从「录制」开始）。
正确做法是纯算术：`可见项数 = floor(列表高 / (ITEM_H + ITEM_GAP))`，`索引+1 > 可见项数` 才滚。

**错误 83 · 差异统计不做，靠"我觉得差不多"**：八页并排肉眼看着都"像"，一做
16×16 差异块统计就暴露出滚动条、卡宽、红绿灯三类系统性问题。
**每页收尾必须跑一次差异块统计，并把 top 块的位置打印出来**。

**错误 84 · 开关「开」态被写成石墨灰**：`dark::switch_on` 抄了参考图 04 里
**窗口失焦**状态下的灰色轨道（#4C4E53），结果所有开关打开后都是灰的，用户直接指出
"开关打开之后还是灰色/刷新后又变灰"。铁律六十四早就实测过聚焦态是 (57,123,245)；
两处结论冲突时以**聚焦态实测**为准，参考图取色前必须先确认窗口是不是 key window。
同一时期 SwiftUI 滑杆填充也被写成浅灰 #616367，与模块注释里的「蓝填充」自相矛盾。
现状：`switch_on` 两套皮肤均为 #397BF5，大号/小号开关统一用它；`slider_fill` 同样为
#397BF5。**任何"控件在开/关两态看起来差不多"的观感，必须立刻取像素比对，不许靠印象。**

---

## 铁律五十一～五十三（2026-12-05 第三批：状态、裁剪、控件尺寸）

**五十一 · `insert_temp` / `get_temp` 的类型必须逐字对齐**：写 `insert_temp(k, Option<usize>)`
就必须 `get_temp::<Option<usize>>`。写成 `let v: Option<usize> = get_temp(k)` 等于向类型表要
`usize`，取不到就永远 `None` —— 于是"只在变化时执行一次"的逻辑退化成"每帧都执行"。
本轮它表现为**左侧菜单滚轮一滚就被拽回选中项**（每帧 `scroll_to_me`），静态截图完全看不出来。
凡是"每帧都做某件有副作用的事"，先怀疑状态没存住，打点计数确认"只触发一次"再收工。

**五十二 · 可见高度 ≠ 控件高度（被裁剪是常态）**：工具栏页预览主条 27 高、但在预览的
"截图区"里被裁到只剩 9px，图标只剩底边 1px 残影。任何"这个条应该是 27 高"的推断，
都要先用**颜色判据扫描**确认它在画面上到底占几行。判据：条色 (32,34,35) ±8。

**五十三 · 控件尺寸/字号必须从像素反推，不许按"层级"套**：本轮三处同类错误都出在这——
键帽宽按 58 给（真机 44）、右端距卡边按 12 给（真机 31）、行块标题用 body(14)
（真机 ink 高 12 = 13pt）、键帽底用 palette 的 `capsule_bg`(31,31,33)（真机 65,67,75）。
**字号可以反推**：`ink 高 ≈ 字号 - 1`、`ink 宽 / 字数 ≈ 字号`。控件底色一律取控件中心点实测，
不要复用语义相近的其它字段。

> 这三条都补了同一个教训：**"看起来对"不是验收**。每个控件至少量三样——
> 外接矩形、底色、内部文字 ink。

**五十四 · 自绘控件"画了就得能点"**：`paint_scrollbar` 只画轨道+滑块、没有任何 `interact`，
egui 自带滚动条又被 `AlwaysHidden` 关掉 —— 结果整条滚动条是个"图片"，拖不动、点不动。
凡是 `painter.rect_filled` 画出来的交互元素，同一个函数里必须给出**命中区**，
并且**绘制与命中共用同一份几何**（`scrollbar_thumb()`），否则画的和点的会差几像素。
自检：每个自绘控件问三句——有 `interact` 吗？命中区 = 绘制区吗？指针按下有反馈吗？

**五十五 · 只允许一个实例（且第二个不能白起一个再退出）**：ccWin 是"隐藏窗口常驻 + 全局热键 +
剪贴板轮询"的形态，双开会抢同一个按键、重复写历史、托盘出两个图标。守卫必须放在
**创建窗口、装热键之前**（`main` 的第一件事），用「数据目录 + `.lock` 文件 + 排他锁」实现：
锁由内核持有，进程崩了自动释放，不会像 pid 文件那样留死锁。
第二个实例被拒后不是默默退出，而是写一个 `show-settings.req`，主实例 300ms 内看到时间戳变化
就把设置窗叫到前台并抢焦点——用户点两次图标，看到的必须是**同一扇窗**。
护栏测试：`padada-platform` 的 `second_acquire_is_refused`（同路径第二次必须拿不到锁）。

## 铁律 五十六 · 产品名只有一个来源

改名不是"全局替换一遍字符串"。产品名必须只有一处定义：`padada_core::brand`
（`NAME` 英文/标识符、`NAME_ZH` 中文、`display(lang)` 按语言取），窗口标题、
关于页、钉图窗标题、自启项名、数据目录、锁文件名、日志前缀**全部**引用它。

反面示例（本轮真实踩过）：改名时改了标题和关于页，却把 `ccwin.lock`、
`show-settings.req`、日志前缀 `[ccwin]`、数据目录 `Application Support/ccWin`
留在原地 —— 结果关于页写着「拍嗒」、下面一行数据目录还是 `ccWin`，
单实例锁文件名也和产品名不匹配。

配套要求：
1. 改名必须同时处理**已存在的数据**：新目录不存在、老目录存在时整体 rename 搬过去
   （`platform::storage::adopt_legacy_dir`），不许让用户设置/历史凭空消失。
2. 改名后必须重新验证单实例（旧锁名残留会让"谁是主实例"看起来有两份），
   并在启动时清掉这两个固定名字的遗留文件。
3. 内部 crate 名可以暂留历史命名，但**用户可见的一切**（窗口标题、关于页、
   自启项、数据目录、锁文件、日志前缀）不得残留旧名。

## 铁律 五十七 · 行间距只能算一次

页面里的"行块"高度**不要**包含行间距。设置页的滚动内容统一由
`ui.spacing_mut().item_spacing = vec2(0.0, 12.0)` 负责行间隙；
`allocate_exact_size` 只给块本身的高度。两边都加，实际间距就变成 24，
真机 12 的节奏会整体错位（图床页第一次渲染就是这样：首卡 94..178 对，
之后每行都往下多 12px，六行累计差 70+）。

自检办法：量**第二行**卡顶。真机图床页首卡 94..178、第二行 191..247、
第三行 259..315（行高 56、间隙 12）。如果第二行是 202，就是间距算了两遍。

## 铁律 五十八 · 多行卡里的开关跟整卡居中，单行卡里跟标题居中

同一页里两种对齐规则，别统一：
- 「复制为 Markdown 链接」这种**多行卡**（84 高），开关是**整卡竖直居中**
  （真机滑块 128..143、卡 94..178，中心 136），跟标题差 23px；
- 六个图床这种**单行卡**（56 高），开关跟**标题墨迹对齐**
  （真机滑块 205..220、卡顶 191，中心 21.5），不是卡中心 28。

图床页最初把两种都按标题对齐，首卡开关整体高了 20px，差异块统计里
x=648/664 那两块温差 330 就是它。

## 铁律 五十九 · 字段表必须逐家打开真机核对，不许按命名类推

图床六家的字段**不是同一套模板**，光看 `Localizable.strings` 的字段名猜，
猜错的概率远高于猜对。已实测（2026-12-06）：

| 图床 | 字段顺序（真机） |
| --- | --- |
| 腾讯云 COS | SecretId(明文) / SecretKey(密) / 存储桶 / 地域 / 可选路径 / 可选自定义域名 |
| 七牛云 Kodo | AccessKey(**密**) / SecretKey(密) / **存储空间** / **外链域名** / **可选区域** / 可选路径 |
| 阿里云 OSS | AccessKey Id(明文) / AccessKey Secret(密) / 存储桶 / **Endpoint 地域** / 可选路径 / 可选自定义域名 |

三个反直觉点：
1. 「存储桶」在七牛叫**存储空间**；
2. 七牛没有「地域」，是**可选区域**（占位 `z0 / z1 / z2 / na0 / as0 / cn-east-2`）；
3. 阿里云 OSS 的第三列叫 **Endpoint 地域**，不是「地域」；
4. 七牛的 **AccessKey 也是密文**（真机显示圆点），COS 的 SecretId 反而是明文。

所以：每接一家图床，先在真机把那一行打开、截图、逐框抄标签，再改字段表；
改完补一条"字段键顺序"单测，防止以后被人"顺手统一"成模板。
### 铁律六十：禁用按钮是「无底灰字」，不是「有底暗字」

真机图床页「清空 / 保存 / 设为默认」三个按钮只在**可用**时才有底色（采样 `(62,66,70)`）；
不可用时底色与卡底 `(47,50,57)` 完全一致，只有文字降到峰值 **78**（≈`(75,77,82)`）。

- 早期实现给禁用按钮保留底色、只用 `text_dim`（峰值 172）压字，视觉上仍像可点；
- 正确做法：底色 `None` + 专用色 `theme::text_btn_off()`（dark `0x4B4D52` / light `0x96979C`）；
- 按钮字 10.8pt（NOTE 档）：真机「清空」墨迹 21×10，13pt 会到 24×13；
  且按钮文字**永不换行**（「设为默认」字宽 43 > 框宽 41，传 `rect.width()` 会折两行）。
- 三按钮几何（相对卡右 706）：清空 `529..570`、保存 `579..620`、设为默认 `640..681`，
  间隙 9 / 20，右缩 25，高 20；状态行中心 = 最后一个框底 + 20（不是 +17）。
### 铁律六十一：下拉（popup）不是一种尺寸

真机同一种「弹出式选择」在不同页面尺寸不同，不许统一成一套：

| 位置 | 按钮宽 | 按钮高 | 菜单宽 |
|---|---|---|---|
| 录制页 / 文件页（行内） | 149 | **20** | 按钮 × 1.5（`popup_choice`） |
| 文字识别页（整行） | 451 | **24** | **200（比按钮窄）**（`popup_choice_sized`） |

- 全项目只有 `popup_choice_sized` 一份实现，`popup_choice` 是它的固定尺寸包装；
- 选中行高亮条宽 = `min(按钮宽, 菜单宽) − 1`，两种布局都能对上；
- 文字识别页的 8 个提供商与顺序写死在 `padada-core::ocr::OcrProvider::all()`
  （Apple · 本地识别 / 百度 OCR / 腾讯云 OCR / Google Cloud Vision / Azure AI Vision /
  OCR.space / OpenAI 兼容视觉模型 / Ollama），有单测锁序；
- 这一页没有卡片容器，元素间距是 19 / 30 / 18 的不规则节奏，必须按**绝对坐标**摆放。

### 铁律六十二：翻译页的十条实测口径（2026-12-06）

- 卡右 **706**（比通用/图床等页窄 17）、卡左 272、卡间距 **12**；卡高依次 **84 / 64 / 60 / 181**。
- 卡内标题 **12.5pt 粗体**（13pt 会出 13px ink，真机 12px）：单行卡竖直居中（ink 与真机逐像素一致 286..297），展开卡贴卡顶 **+27**。
- 必须有 `ui.spacing_mut().item_spacing.y = 0.0`：ScrollArea 默认 8 会叠在自绘 12 之上，卡间距变 20、整页越往下越偏。
- 展开卡的 **∧∨ 与开关必须与标题同高**，用整卡中心会把开关塞进字段框里（只在框底露一条蓝边）。
- 字段框 x **406..690**、高 **23**、间距 **5**；标签右端止于框左 **−10**；眼睛**叠在框内右端**（不缩框）。
- 输入框文字 **11pt**（`text_link_sub`）：14pt 时 `base_url` 会提前省略成 `chat/complet…`。
- 「保存」在翻译页**恒为启用态**（有底亮字），与图床页"缺必填置灰"相反——4x 放大图确认，不要统一。
- 同页会画多枚 ∧∨：`chevron_hit` 必须带唯一 key，否则 egui 报 "First use of widget ID" 红条。
- Apple 卡带一行说明（"使用 Apple 设备端模型，可能需要下载语言数据"），其余卡无说明。
- 词典模式说明固定两行断点：`…释义、例句` / `和难度`。

### 铁律六十三：翻译字段表怎么抄、设置反序列化怎么防炸（2026-12-06）

- **字段表不许按名字类推**。可核查的四个来源，按可信度：
  1. 真机偏好 `~/Library/Preferences/cn.skyrin.padada.plist` 里的
     `translation.<id>.config`（JSON 字节串），能直接读出该家**有哪些 key**；
  2. 真机二进制 `strings`：地址、占位符（`e.g. gpt-4o-mini`、`claude-3-5-haiku-latest`、
     `deepseek-v4-flash`、`Auto: api-free.deepl.com for :fx keys`）；
  3. `Localizable.strings`：标签文案（`translationApiKey` / `translationEndpointOptional` 等）；
  4. 真机截图逐框量几何。
  七家字段集：Apple 无字段；OpenAI / DeepSeek / 自定义 / Claude 三字段（key / 模型 / 地址）；
  DeepL 两字段（key / 地址）；DeepLX 两字段（可选 key / 地址）。
- **展开卡高度 = 28n + 96**（48 标题区 + 28n 字段 + 21 间隙 + 20 按钮 + 12 底部），
  n=3 → 180（真机 DeepSeek 339..519），n=2 → 152。不要再写死 181。
- **serde 缺省是硬要求**：`ProviderForm.enabled`、`TranslateSettings.dictionary_mode`
  都必须带 `#[serde(default…)]`。少一个，旧或手写的 settings.json 会让**整个 Settings**
  静默回默认值（实测：lang / expanded 全不生效，排查了很久）。
- **`Lang` 序列化值是 `"Zh"` / `"En"`**（变体名），不是 `"zh"` / `"en"`；写测试配置别写错。
- **`ih_button` 的 id 必须带控件位置**：同页现在有多组「清空 / 保存」，
  只按文字取 id 会撞车并弹 `First use of widget ID` 红条。
- 图床页排版（重校后）：卡标题 **12.5pt**、字段标签 **11pt**、`FIELDS_TOP 42`、
  `LABEL_GAP 11`、展开卡标题墨迹中心 = 卡顶 **+21.5**（开关同高）。

### 铁律六十四：设置文件"存不住"、控件不准（2026-12-06）

- **嵌套结构必须各自带容器级 `#[serde(default)]`**。`Settings` 上有还不够：
  `imagehost` / `translate` 的子结构少一个键（实测少 `markdown_link`），
  整份反序列化失败 → `storage::load_settings` 的 `unwrap_or_default()` 静默回默认值，
  现象是"改了语言/展开态，重启全没了"。回归测试写在 `settings.rs`：
  `嵌套设置缺字段不会让整份配置失效`。
- **egui 的 `Color32` 是预乘的**：`from_rgba_unmultiplied` 造色后再按 alpha 混，
  等于乘两次（实测底色比卡底还暗）。要"半透明叠加"就直接 lerp 分量。
- **状态胶囊**（图床页等）：高 18、圆角 9、底 `status_warn_bg`（暗 #4C403C / 浅 #FBEBE0）、
  圆点 ⌀6 起于 +7、文字 11pt（`text_link_sub`）起于 +20、右内边距 7；
  文字按 `galley.mesh_bounds` 墨迹居中，用 `galley.size()` 会整体偏上 3px。
- **输入框没有描边**：真机是纯色圆角底 (35,34,33)，上下都没有亮线。
  给 `ih_text_field` 加 `rect_stroke` 会让框矮 2px 并多出一道边（六个框一起就"发灰"）。
- **开关三色**：开 #397BF5、关 #414449、滑块 #E3E3E4（实测，不要用 #0A84FF）。
- **状态行与开关无关**：真机 R0 里 COS 开关是关的，状态照样是「无效的配置」。
  只有「有效的配置 / 无效的配置」两态，先前那条「开关关 = 未测试」是我方臆造，已删。
- **卡片底色是横向渐变**（左 #343740 → 右 #2E3137，16 列 6 个色阶）：
  绝对定位的卡片走 `widgets::paint_card`（16 条色带，只有首尾两条带圆角）；
  走 `egui::Frame` 的卡片只能纯色，用 `theme::card_bg_mid()` 取中值。

### 铁律六十五：逐页巡检的口径与关于页（2026-12-06）

- **行内文字别再靠 `Align2::LEFT_CENTER` 补偏移**。快捷键页原来是
  `pos2(x, 块中心 + TEXT_OPTICAL_DY(3))` + `Align2::LEFT_CENTER`，整行比真机低 3~4px；
  改成 `cy = 块中心 - 0.5` 后一律走 `text_ink_left / _centered / _right`，
  标签墨迹 111..122 与真机逐行一致（本页差异块 2445 → 1680）。
- **粗体（`text_label_medium`）比 rect 中心高 3px、常规 13 高 2px**：
  关于页行标签的 rect 取 `cy-6 .. cy+12`、右侧值取 `cy-6 .. cy+10` 才落对行
  （同一页两类文字补偿量不同，不要一个公式套到底）。
- **行分隔线比卡底亮**：关于页实测 (62,64,72) vs 卡底 (50,53,60)，即 `theme::card_stroke()`；
  用 `row_sep(#252830)` 会暗到看不见。线画在 `top + h + 1.5`，画 0.5 会落上一行。
- **关于页卡片比别的页窄**：右沿 706（其它页 723），宽固定 434；
  列表首行 49 高、其余 47。截图里"卡片宽度看着差不多"是错觉，必须按像素量。
- **内置字体没有 emoji**：`⭐` 之类会渲染成空框，要么从文案里去掉，
  要么按 `paint_star` 那样矢量补画。同理不要用系统 emoji 当排版元素。
- **下拉右侧 ⇕ 箭头**：两枚扁平 V，顶点距中线 4、臂末距中线 1、dx 2、笔画 1px、
  颜色 `text().gamma_multiply(0.9)`（真机峰值 219，直接给 text 会到 242）。
  写成 arm=3 会把 V 压成一条横线，arm=2 + 1.2px 笔画会糊成菱形。

## 错误 86～87（2026-12-07：控件一致性）

**错误 86 · 同一控件按"页面 / 行高"换形状**：开关按行高 ≥50 用胶囊把手、否则圆把手，
同一页里就能看到两种形状，用户直接问"怎么形状各异"。**教训**：一个控件只有一个外观，
差异只允许来自"状态"（开 / 关 / hover），不能来自它被放在哪一页、多高的行里。
现由 `widgets::toggle`（唯一实现，44×20 + ⌀16 圆把手）兜住。

**错误 87 · 开关「开」态用灰色，看起来像没开**：`switch_on` 抄了参考图里**窗口失焦**
时的石墨灰 #4C4E53；真机聚焦态实测是 #397BF5。**教训**：参考图若是非前台窗口截的，
控件强调色会整体降饱和——取色前先确认窗口处于聚焦态，或直接用实测聚焦值。

**错误 88 · 纹理 tint 传黑色 = 把整张图画成纯黑**：编辑器背景想"压暗冻结帧"，
写成 `painter.image(tex, full, uv, Color32::from_black_alpha(175))`。egui 的 tint 是
**逐通道相乘**，黑色 tint（rgb=0）会把纹理乘成 0，整屏只剩纯黑（alpha 175 也挡不住）。
正确做法：`Color32::WHITE` 原色画图，再用 `rect_filled(full, 0, Color32::from_black_alpha(140))`
叠一层半透明黑。任何"给图片调色/调亮"都要记得 tint 是乘法，不是叠加。

**错误 89 · 框选完成还要再按一次确认才出工具**：padada 是"松手即出浮动工具栏"，
我们却是松手只画选区，要双击/Enter 才进编辑。用户直接问"绿框拉出来之后设置项是不是
就该出来？"。**教训**：交互流程要与原版逐步对照——README 的三步流程里没有"确认"这一步。
现由 `capture.rs` 的松手分支直接调 `confirm_selection` 兜住，配套把画布改成
"就地贴选区"（`EditorView.preferred_rect`），不再跳到屏幕中央放大。

**错误 90 · 任务管理器在前台时双击 Ctrl 完全没反应**：第一反应会去查热键注册、Raw Input 归属、
`RIDEV_INPUTSINK` 标志，其实都不是。**UIPI 会挡住非提权进程对高完整性前台窗口的输入观察**：
本机探针实测，记事本前台时注入双击 Ctrl，`WM_INPUT` 与 `GetAsyncKeyState` 逐条可见；
任务管理器前台时同一次注入一条都收不到（连合成输入本身都被挡）。`RegisterHotKey` 不受
UIPI 限制，但双击修饰键无法用系统热键表达。**教训**：凡是"只在某个窗口前台时失效"的输入问题，
先怀疑权限/完整性边界，再怀疑注册逻辑；修复走「启动时自动请求管理员权限」
（`api::ElevationBackend` → `win::elevation`，界面不暴露提权开关；
`--tray`（开机自启）、验收脚本参数与 `--no-elevate` 不自动提权）。
**2026-12-14 更正**：整体提权会让 TSF/IMM 输入法无法注入高完整性窗口，中文输入法
完全失效（只能输入英文和数字）。现改为只把全局热键监听放进独立的提权辅助进程
（`win::hotkey_helper`），主界面保持普通权限；标注文字输入组词期间也不得重复
`request_focus`（会触发 `interrupt_ime` 打断中文组合）。
**2026-12-14 补充（标注文字 Area 宽度）**：`Area::show` 的子 Ui `max_rect` 来自上一帧
Area 尺寸，`TextEdit` 的 `desired_width` 会被它压窄；中文组词时每个字被折到下一行，
IME 候选窗逐键下跳，观感就是"一直闪"。输入层须先 `ui.set_width(max_w)`（换行只由
屏幕右边界决定），可见字框另按文本实际宽度画并用它作为点击区；回归测试
`area_keeps_ime_composition_on_one_line` 钉住单行。
**2026-12-14 补充（程序化唤起后的焦点事件丢失）**：从其它应用前台按热键唤起框选时，
窗口经过显示/移动/抬前台，winit 的 `is_active`/`is_focused` 可能只恢复一半，不触发
`WindowEvent::Focused(true)`；egui-winit 的 `RawInput.focused` 保持 false 会让文字标注
输入层每帧 `request_focus()`（进而 `interrupt_ime()`），中文完全打不出来，且只在
"从别的应用唤起"时复现。`raise_to_foreground` 须在 `AttachThreadInput` 区间内补
`SetFocus(hwnd)`；`Shell::sync_root_focus` 再用 Win32 `GetForegroundWindow/GetFocus`
与已上报状态对账、必要时补发 `Focused`（前台仍在但焦点短暂不在本窗口时不误报失焦）。
