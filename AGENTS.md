# AGENTS.md — ccWin 项目开发宪法

> 本文件是本项目的**最高约束**。任何一次开发、重构、修复，都必须先读本文件，并严格按此执行。
> 与本文件冲突的做法一律作废；如确需变更规则，必须先修改本文件并说明理由。

---

## 0. 项目目标（不可偏离）

用 **Rust + egui/eframe** 从零实现一套与 `https://github.com/realskyrin/capcap`（macOS 原生截图工具）
**功能一致、交互一致、界面 UI 一致**的截图软件。

- 对标基准：capcap 的实际行为（README、CHANGELOG、源码目录行为），不是"看起来差不多"。
- 技术栈锁定：Rust + egui 0.37 + eframe 0.37。**禁止**改用 C#/WPF/Electron/Qt/Tauri。
- **平台策略（强制）**：
  | 平台 | 定位 | 要求 |
  |---|---|---|
  | Windows 10/11 | 主战场 | 功能完整，`x86_64-pc-windows-msvc`，每个功能必须真机跑通 |
  | macOS | 一等支持 | 必须能 `cargo check` 通过、界面可运行；平台能力按优先级逐步接入 |
  | Linux | **预留，暂不实现** | 必须能 `cargo check` 通过；接口齐备，接入时只补平台目录、不改上层 |
- 交付形态：单进程常驻，双击 Ctrl 唤起，全屏冻结框选 → 标注编辑 → 复制/保存/钉图。
- **任何时候，整仓在三个平台都必须能 `cargo check --workspace` 通过。** 这是不可协商的底线。

---

## 1. 铁律（违反即返工）

### 铁律一：一个功能一个功能地做，禁止一次性铺开

- 每次只推进**一个功能单元**（一个可独立描述、独立验收的行为）。
- 禁止"先把所有模块骨架铺满再统一修编译"这种做法。
- 一个功能完成的定义（缺一不可）：
  1. 行为已实现，且与原版一致；
  2. `cargo check --workspace` 通过、无新增 warning；
  3. 该功能有自己的验收路径，且已手动跑通一次；
  4. 独立提交（commit message 形如 `feat(capture): 窗口自动吸附`）。
- 下一 个功能开始前，先确认上一个功能已验收；不允许并行推进多个未验收功能。

### 铁律二：公共代码 / 公共功能必须抽成唯一实现

- **同一个功能，全项目只允许存在一份实现。** 只要发现第二处做了同样的事，就是缺陷，必须立即抽取合并。
- 判断标准：如果同一段意图在两个地方出现，即使代码字面不同，也算重复。
- 抽取位置按"谁最该拥有它"决定，不按"哪里方便"决定：
  - 纯数据/纯算法（几何、命中文档、渲染光栅化、i18n、设置模型）→ `capcap-core`
  - 操作系统能力（抓屏、窗口枚举、热键、剪贴板、文件存储）→ `capcap-platform`
  - 视图与绘制（主题、图标、控件、纹理上传、坐标映射、各视图布局）→ `capcap-ui`
  - 状态机与编排（模式切换、输入路由、用例串联）→ `capcap-app`
- **已登记的公共实现（只能调用，不许重写）：**

  | 能力 | 唯一实现位置 |
  |---|---|
  | 点/矩形几何、归一化、手柄、裁剪 | `capcap-core::geometry` |
  | 选区宽高比约束、预设循环 | `capcap-core::aspect` |
  | 标注模型、命中测试 | `capcap-core::annotation` |
  | 文档 + 撤销快照 | `capcap-core::document` |
  | 导出光栅化（文字、马赛克、模糊） | `capcap-core::export` |
  | 中英文案 | `capcap-core::i18n` |
  | 设置模型与边界钳制 | `capcap-core::settings` |
  | 快捷键动作表、绑定序列化、默认绑定 | `capcap-core::shortcut` |
  | 历史上限/时间格式 | `capcap-core::history` |
  | 多屏抓屏与虚拟桌面 | `capcap-platform::portable::screen` |
  | 顶层窗口枚举与命中 | `capcap-platform::portable::window` |
  | 剪贴板图片/文本 | `capcap-platform::portable::clipboard` |
  | 设置/历史落盘 | `capcap-platform::storage` |
  | 双击 Ctrl 触发 | `win::hotkey` / `macos::hotkey`，统一走 `HotkeyBackend` |
  | 开机自启 | `win::autostart` / `macos::autostart`，统一走 `AutoStartBackend` |
  | 字体文件定位 + **字面索引**（`FontFile`） | `win|macos::fonts`，取字节与缓存只在 `assembly::cjk_font/cjk_bold_font/symbol_font` |
  | 平台装配（**全项目唯一出现 `#[cfg(target_os)]` 的地方**） | `capcap-platform::assembly` |
  | 配色 token、字号标度、字体注入、全局 Style | `capcap-ui::theme` |
  | **全部几何常量**（窗口/侧栏/内容面板/卡片/行/控件/快捷键） | `capcap-ui::layout` |
  | 控件原语（开关、卡片、行、分隔线、胶囊、chip、弹出选择、图标底衬） | `capcap-ui::widgets` |
  | egui 按键 → `core::shortcut::Trigger` 的唯一翻译层 | `capcap-ui::keymap` |
  | 设置侧栏 12 个彩色导航图标 + 各自色值 | `capcap-ui::nav_icons`（`NavIcon::tint()` 是图标色唯一来源） |
  | 图标矢量绘制 | `capcap-ui::icons` |
| 侧栏图标位图（SF Symbols 预渲染） | `capcap-ui/assets/symbols/*.png` + `capcap-ui::nav_icons`（生成：`tools/gen_symbols.py`） |
  | 图片 → egui 纹理 | `capcap-ui::tex` |
  | 屏幕坐标 ⇄ 图像坐标映射 | `capcap-ui::map` |
  | 框选遮罩绘制 | `capcap-ui::overlay` |
| 渐变填充（竖/横，唯一 mesh 实现） | `capcap-ui::widgets::paint_gradient`（对外 `paint_vertical_gradient` / `paint_horizontal_gradient`） |
| 渐变矩形四角削圆 | `capcap-ui::widgets::paint_corner_arcs` |
| 两色线性插值 | `capcap-ui::theme::mix` |
| 侧栏面板底色（渐变） | `Palette::panel_side_top/bottom` + `widgets` 两步绘制，只许在 `settings_panel::show` 用一次 |
| 顶栏底色（横向渐变） | `Palette::titlebar_bg/titlebar_bg_right` |
  | 编辑器布局与控件 | `capcap-ui::editor` |
  | 设置面板布局与控件 | `capcap-ui::settings_panel` |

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

- 依赖方向**单向**，禁止反向与横向乱依赖：
  ```
  capcap-core  ←  capcap-platform  ←  capcap-ui  ←  capcap-app
  ```
  - `core`：零 GUI、零平台调用，可纯单测。
  - `platform`：只封装 OS 能力，不含界面、不含业务判断。
  - `ui`：只做"把数据画成界面"，**不持有业务状态**，不读写磁盘、不抓屏。
  - `app`：唯一持有可变业务状态的地方，负责状态机与输入路由。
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
- 所有坐标一律**物理像素**；换算只允许发生在视图边界，且必须用 `capcap-ui::map` 的唯一实现。

### 铁律五：每一项开发都必须按跨平台设计（Windows + macOS，Linux 预留）

**从 2026-12-05 起，新增或修改任何功能，第一件事不是写代码，而是判断它要不要碰操作系统。**

1. **先判断，再动手**：这个功能是否需要向操作系统索取数据，或改变操作系统状态？
   - 不需要（纯计算、纯绘制、纯业务）→ 放 `core` / `ui` / `app`，天然跨平台，不必关心本条。
   - 需要 → 必须走下面的"能力路由"流程。

2. **能力路由三步（顺序不可颠倒）**：
   1. 在 `capcap-platform/src/api/` 里加 trait 方法或新 trait（**该目录禁止出现任何 `#[cfg]`**）；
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
     入口优先级 `--skin=` → 环境变量 `CCWIN_SKIN` → `<数据目录>/theme.json`；
   - 换肤失败（键名错、文件坏）**不许改当前皮肤**，只提示，不崩。

3. **改完必须复测，而且只许"加对"，不许"改坏别处"**。
   - 每次改完 UI 代码，先 `cargo test -p capcap-ui`（layout 不变量），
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
        画成"卡中卡"就是错。见 `docs/capcap-设置界面规格.md` 的面板一节。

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
     `capcap` 与 `ccwin` **各扫一次**，周期、首格位置一致后才按 34×44 裁图放大。
   - 背景：曾把笔记里「图标左边 x=299」直接当格子中心，裁出半格错位图，
     据此误判「图标只有 10px」「网格整体左移 11px」，差点改坏本来已对齐的布局。
   - 同一张图里的行 top 也要复核：实测 2026-12-05 滚 249 时 cap 行 top 144/196/248、
     我方 146/198/250（整体低 2px，已在容差内，但要记录而不是假装一致）。

---

## 2. 目录与模块职责（现状基线）

```
/Users/admin/Doubao/chats/2026-12-05/new-chat/ccWin
├── Cargo.toml                     # workspace（版本、依赖、profile 统一锁死）
├── AGENTS.md                      # 本文件
├── capcap-Windows-复刻方案.md      # 功能全景与平台映射参考（技术栈章节已作废）
└── crates
    ├── capcap-core       # 纯逻辑，可单测，无 GUI/无 OS
    │   ├── geometry.rs           Pt / Rect
    │   ├── annotation.rs         Tool / AnnotationKind / Annotation / 命中测试
    │   ├── document.rs           Doc / 快照撤销
    │   ├── export.rs             光栅化导出
    │   ├── i18n.rs               Lang / tr / tr!
    │   ├── settings.rs           Settings / clamp
    │   └── history.rs            HistoryEntry / 时间格式
    ├── capcap-platform   # OS 能力封装（唯一平台边界）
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
    │   │   └── clipboard.rs      arboard 剪贴板
    │   ├── storage.rs            通用存储逻辑（JSON/历史/缩略图），目录由平台给
    │   ├── win/                  仅 Windows 编译
    │   │   ├── paths.rs          LOCALAPPDATA / USERPROFILE\Pictures
    │   │   ├── hotkey.rs         GetAsyncKeyState 双击 Ctrl
    │   │   └── autostart.rs      HKCU Run
    │   ├── macos/                仅 macOS 编译
    │   │   ├── paths.rs          ~/Library/Application Support、~/Pictures
    │   │   ├── hotkey.rs         占位（待接 CGEventTap，需辅助功能授权）
    │   │   └── autostart.rs      占位（待接 LaunchAgent）
    │   └── stub/                 兜底 = Linux 预留位（XDG 目录已按规范写好）
    ├── capcap-ui         # 纯视图层
    │   ├── theme.rs              颜色 / 字体 / Style
    │   ├── icons.rs              23 个矢量图标
    │   ├── tex.rs                图片→纹理（唯一实现）
    │   ├── map.rs                坐标映射（唯一实现）
    │   ├── overlay.rs            框选遮罩视图
    │   ├── editor.rs             编辑器视图
    │   └── settings_panel.rs     设置面板视图
    └── capcap-app        # 状态机 + 编排（bin: ccwin）
        ├── main.rs               启动参数
        ├── app.rs                App 聚合 + eframe 调度（薄）
        ├── mode.rs               Mode / Drag 状态类型
        ├── window.rs             窗口形态（Hidden/Capture/Edit/Settings）
        ├── capture.rs            框选用例
        ├── edit.rs               编辑用例
        ├── output.rs             复制/保存/钉图/历史写入
        ├── pin.rs                贴图窗口
        └── settings_mode.rs      设置用例
```

> `app.rs` 已完成拆分（2026-12-04）：现在只保留字段聚合与 `eframe::App` 调度，业务用例在 `capture/edit/output/pin/settings_mode/window/toast` 各模块。
> 新增用例必须新建模块，禁止往 `app.rs` 里塞业务代码。

**依赖版本（锁死，不得擅自升级）：**
- `egui = "=0.37.0"`、`eframe = "=0.37.0"`（`eframe::App` 入口是 `fn ui(&mut self, ui: &mut egui::Ui, frame)`，`fn update` 已不存在）。
- `egui::Id::new` / `Ui::id` 在 0.37 已弃用：分别用 `Id::unique` / `Ui::scope_id`。


---

## 3. 开发流程（每个功能都走一遍）

0. **开分支**：从 `master` 拉一个只做这一个功能的分支（见「分支纪律」）。**禁止在 `master` 上直接提交功能代码。**
1. **对齐原版**：在 capcap 源码/README/CHANGELOG 里确认该功能的真实行为、快捷键、视觉细节。
2. **落到功能清单**：在 `docs/FEATURES.md`（若不存在则新建）中登记一条，含"原版行为 / 验收方式 / 所属模块"。
3. **判归属**：按铁律二判断该功能属于 core / platform / ui / app 哪一层；先查"已登记公共实现"表，避免重写。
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
- [ ] 坐标换算只经过 `capcap-ui::map`，没有第二套换算公式。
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
| 20 | 工具栏页刚接上时卡片高度错一帧、9 列算成别的列数，第二帧才正常 | `ui.available_width()` 在首帧拿到的是"未布局"的值，我直接用它算列数 | `CCWIN_DEBUG_LAYOUT=1` 打印锚点自检；列数只由 `layout::tool_grid::columns_for(可用宽)` 决定，且布局按"先量宽再算高"的顺序写 |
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
| 42 | 用 `--scroll=330` 跑拖拽脚本，`hovered()` 全为 false、拖拽全失败，误以为是 `Sense` 或 `interact` 坏了 | 脚本里的格子坐标是我按 layout 日志推的，滚动越界被 clamp 后实际位置与日志首帧不一致；换成 `--scroll=249` 立刻正常 | 交互脚本（点击/拖拽）的坐标只允许取**已实测过的基准滚位**（0 或 249），新滚位必须先截一张图肉眼确认格子位置再跑脚本；`CCWIN_DEBUG_LAYOUT` 的首帧值与稳定帧值可能不同，取**最后几行** |
| 43 | 右键菜单第一行文字比真机高 4.5px（墨迹中心 421 vs 425.5），菜单整体也偏大 | 用 `painter.text(.., Align2::LEFT_CENTER, ..)` —— 它居中的是**行盒**不是墨迹，中文字体行盒上下留白不对称；菜单高度又按"56 均分两行"当 28，而真机是 4+24+24+4 | 垂直居中一律走 `widgets::text_ink_centered` / `widgets::text_ink_left`（按 `mesh_bounds` 居中）；量行距要量**两行墨迹中心差**（真机 24），不要用"总高÷行数" |
| 44 | 右键菜单底色画成了纯白，在深色皮肤上像一块灯箱 | 往 `Palette` 加字段时用 `python replace` 一次性插值，锚点是 `preview_bar`，但 dark/light 两个调色板各有一份同名键 → 白色那对插进了 `dark()`，深色那对根本没插进去 | 改 `Palette` 一律**先定位函数区间再替换**（`s.index("pub fn dark()")..s.index("pub fn light()")`），改完必须 `grep` 每个字段**逐条核对两个调色板都有值**；新增颜色字段要同步 `set()`（否则换肤改不动） |
| 45 | 菜单开着按 Esc，设置窗口连同菜单一起被关掉 | UI 层用 `key_pressed(Escape)` 判菜单关闭，app 层同一帧也在看 Esc 并执行"关窗口"，事件没被消费 | 菜单关 Esc 必须 `input_mut(consume_key(..))`，把事件吃掉；app 侧再补一条 `toolbar_menu.is_none()` 作为二道防线 |



## 6. 明确禁止

- 禁止一次性把多个功能混在一起提交。
- 禁止在 `ui` 层或 `app` 层的绘制代码里复制一份 core/platform 已有逻辑。
- 禁止跨层反向依赖（如 core 依赖 egui、ui 依赖 storage）。
- 禁止用"临时复制一份改改"解决依赖问题；必须走接口。
- 禁止硬编码颜色/尺寸散落在各处；颜色进 `theme`，尺寸进视图常量。
- 禁止为了赶进度跳过手动验收，直接把"未验证"标成"已完成"。
- 禁止把 `PixiJS` 引入本项目（用户明确要求过滤该技术）。
- 禁止在 `capcap-platform/src/api/` 目录里写任何 `#[cfg]`。
- 禁止在 `capcap-platform/src/win/` 与 `macos/` 里重复实现同一段逻辑（可移植的必须进 `portable/`）。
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
- `cargo build -p capcap-app` 成功，`ccwin.exe` 启动运行 5 秒未崩溃。

**平台层重构（2026-12-05 完成，铁律五的落地基线）**：
- `capcap-platform` 已拆为 `api/ + portable/ + win/ + macos/ + stub/ + assembly.rs`。
- 原有 4 个平台文件（`screen/windows/hotkey/clipboard.rs`）全部搬迁，**未新增一份重复实现**：
  屏幕/窗口/剪贴板进 `portable/` 由 Win 与 mac 共用；只有目录、全局按键、开机自启分平台。
- `app` / `ui` 层代码**零改动**即完成迁移，证明接口兼容性守住了。
- Windows：0 error / 0 warning；macOS：待验证（下一次在 Mac 环境跑 `cargo check --workspace`）。

**未实现（按单功能顺序推进）**：长截图（滚动拼接）、美化（圆角/阴影/渐变背景/内边距）、
图片合并、OCR、翻译、图床上传、区域录屏、文本二维码、钉图缩放与跨应用拖拽、
剪贴板文件进历史、托盘图标与右键菜单、单实例唤起设置、Agent CLI、自动更新、其余 6 种语言。

> 每次开工前先读第 6 节，只挑**一个**未实现项推进。
52. **`ui.scope_builder` 会把父 Ui 光标推到控件底部**：用它画"绝对坐标的卡片内容"，下一张卡片会叠到上一张里。
    绝对定位的控件一律 `ui.interact(rect, id, sense)`（不碰父光标）；`allocate_rect` 只用于**占据空间**的卡片外框。
53. **同一页多个同类控件必须传不同 id**：`ui.interact(rect, ui.scope_id().with("countdown-slider"), ..)`。
    漏了就在右侧弹红字 "First use of widget with same id"，而且交互全乱。
54. **开关语义不许按"合理设计"推理**：capcap「窗口截图阴影」关掉后**只有投影消失**，圆角与标题栏照旧。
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

61. **手工"近似"系统图标等于白做（2026-12-05）**：capcap 是 AppKit 应用，侧栏图标本身就是 SF Symbols。
    先用"粗圆环 + 8 根短线"凑齿轮、"矩形 + 圆"堆云、"框 + 角标"凑截图图标，逐项 10 倍放大对比了
    **14 轮**仍然差一档：齿轮读成同心圆、云读成房子/心形、crop 的交叉方向整个是反的。
    正解：`tools/gen_symbols.py` 在 macOS 上把符号预渲染成**白色 alpha 蒙版 PNG**（15pt/regular/30px），
    存进 `crates/capcap-ui/assets/symbols/`，运行时上传纹理 + `tint` 着色。位图与平台无关，
    Windows/Linux 共用同一份资源，不违反铁律五。
    **以后凡"真机图标看起来像系统图标"，先怀疑是 SF Symbol，不许手绘。**

62. **图标要和"字形"垂直居中，不是"行框"居中（2026-12-05）**：`rect.center()` 给的是行框中心，
    汉字字形在行框里偏上 2~3px。图标按行框居中就会整体低一档（实测 chip 中心差 2px、icon ink 差 1px），
    肉眼就是"图标比文字矮半格"。统一走 `layout::side::ICON_DY`（当前 -3.0）。
    任何"图标 + 中文"的行都必须按字形对齐。

63. **改图标位置前先量"三件套"**：真机每个导航项有 chip 中心、icon ink bbox、文字 bbox 三个锚点，
    三者关系是「chip 与 icon 同心、chip 与文字**字形**居中对齐」。只量其中一个就动手，
    必然出现"修好图标又压到文字"的连带问题（本项目 2026-12-05 踩过：调完 ICON_LEFT 忘了 ICON_DY）。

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
