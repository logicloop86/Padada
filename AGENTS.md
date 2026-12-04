# AGENTS.md — ccWin 项目开发宪法

> 本文件是本项目的**最高约束**。任何一次开发、重构、修复，都必须先读本文件，并严格按此执行。
> 与本文件冲突的做法一律作废；如确需变更规则，必须先修改本文件并说明理由。

---

## 0. 项目目标（不可偏离）

在 **Windows** 平台上，用 **Rust + egui/eframe** 从零实现一套与 `https://github.com/realskyrin/capcap`（macOS 原生截图工具）
**功能一致、交互一致、界面 UI 一致**的截图软件。

- 对标基准：capcap 的实际行为（README、CHANGELOG、源码目录行为），不是"看起来差不多"。
- 技术栈锁定：Rust + egui 0.32 + eframe 0.32。**禁止**改用 C#/WPF/Electron/Qt/Tauri。
- 平台：Windows 10/11，目标三元组 `x86_64-pc-windows-msvc`。
- 交付形态：单进程常驻，双击 Ctrl 唤起，全屏冻结框选 → 标注编辑 → 复制/保存/钉图。

---

## 1. 四条铁律（违反即返工）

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
  | 导出光栅化（含文字、马赛克、模糊） | `capcap-core::export` |
  | 中英文案 | `capcap-core::i18n` |
  | 设置模型与边界钳制 | `capcap-core::settings` |
  | 历史上限/时间格式 | `capcap-core::history` |
  | 多屏抓屏与虚拟桌面 | `capcap-platform::screen` |
  | 顶层窗口枚举与命中 | `capcap-platform::windows` |
  | 双击 Ctrl 触发 | `capcap-platform::hotkey` |
  | 剪贴板图片/文本 | `capcap-platform::clipboard` |
  | 设置/历史落盘 | `capcap-platform::storage` |
  | 主题色、字体注入、全局 Style | `capcap-ui::theme` |
  | 图标矢量绘制 | `capcap-ui::icons` |
  | 图片 → egui 纹理（上传/缩放/编码转换） | `capcap-ui::tex` |
  | 屏幕坐标 ⇄ 图像坐标映射 | `capcap-ui::map` |
  | 框选遮罩绘制 | `capcap-ui::overlay` |
  | 编辑器布局与控件 | `capcap-ui::editor` |
  | 设置面板布局与控件 | `capcap-ui::settings_panel` |

- 新增公共能力时，**先登记到上表**，再写实现，再在调用处删除旧代码。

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

---

## 2. 目录与模块职责（现状基线）

```
D:\AiProjects\ccWin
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
    ├── capcap-platform   # OS 能力封装
    │   ├── screen.rs             显示器枚举 / 虚拟桌面抓屏
    │   ├── windows.rs            顶层窗口枚举 / 命中
    │   ├── hotkey.rs             双击 Ctrl 轮询 / 开机自启
    │   ├── clipboard.rs          arboard 封装
    │   └── storage.rs            %LOCALAPPDATA%\ccWin 读写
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

1. **对齐原版**：在 capcap 源码/README/CHANGELOG 里确认该功能的真实行为、快捷键、视觉细节。
2. **落到功能清单**：在 `docs/FEATURES.md`（若不存在则新建）中登记一条，含"原版行为 / 验收方式 / 所属模块"。
3. **判归属**：按铁律二判断该功能属于 core / platform / ui / app 哪一层；先查"已登记公共实现"表，避免重写。
4. **写实现**：只改该层；跨层需求通过接口（视图结构体 / 动作枚举）传递。
5. **编译**：`cargo check --workspace`，必须 0 error、0 新增 warning。
6. **手动验收**：实际操作一遍，确认与原版一致（含 Esc、Enter、右键、双击等边界）。
7. **提交**：一个功能一个 commit，`feat(scope): 描述` / `fix(scope): 描述`。
8. **更新文档**：勾掉 FEATURES 条目，若新增公共能力则更新铁律二登记表。

---

## 4. 提交前自检清单（逐条打勾，缺一项不许提交）

- [ ] 只做了本次声明的那一个功能，没有夹带无关改动。
- [ ] 没有出现"同一功能第二份实现"；新增共用逻辑已归位到正确 crate。
- [ ] UI 层没有直接读写磁盘 / 抓屏 / 改业务字段。
- [ ] 用户可见文案全部走 `i18n`，中英双语文案都存在。
- [ ] 可恢复路径没有 `unwrap()`/`expect()`。
- [ ] 坐标换算只经过 `capcap-ui::map`，没有第二套换算公式。
- [ ] `cargo check --workspace` 通过；`cargo clippy --workspace` 无 `-D warnings` 级别问题。
- [ ] 该功能已真实跑通一次，不是"应该能跑"。

---

## 5. 明确禁止

- 禁止一次性把多个功能混在一起提交。
- 禁止在 `ui` 层或 `app` 层的绘制代码里复制一份 core/platform 已有逻辑。
- 禁止跨层反向依赖（如 core 依赖 egui、ui 依赖 storage）。
- 禁止用"临时复制一份改改"解决依赖问题；必须走接口。
- 禁止硬编码颜色/尺寸散落在各处；颜色进 `theme`，尺寸进视图常量。
- 禁止为了赶进度跳过手动验收，直接把"未验证"标成"已完成"。
- 禁止把 `PixiJS` 引入本项目（用户明确要求过滤该技术）。

---

## 6. 当前进度基线（随开发更新）

**已实现**：双击 Ctrl 触发、多屏冻结帧框选、窗口吸附、8 手柄调整、放大镜、取色、
选区比例锁定（R 循环 自由/1:1/4:3/16:9，持久化）、Shift 临时等比、
11 种标注工具 + 撤销重做 + 文字输入浮层、复制/保存/钉图、历史记录（存/读/缩略图/清空/再次编辑）、
设置面板（通用/历史/关于）、中英双语。

**工程基线（2026-12-05 已验证）**：
- `cargo check --workspace`：0 error、0 warning。
- `cargo test --workspace`：15 个单测全过（aspect 6 + settings 3 + map 3 + tex 3）。
- `cargo build -p capcap-app` 成功，`ccwin.exe` 启动运行 5 秒未崩溃。

**未实现（按单功能顺序推进）**：长截图（滚动拼接）、美化（圆角/阴影/渐变背景/内边距）、
图片合并、OCR、翻译、图床上传、区域录屏、文本二维码、钉图缩放与跨应用拖拽、
剪贴板文件进历史、托盘图标与右键菜单、单实例唤起设置、Agent CLI、自动更新、其余 6 种语言。

> 每次开工前先读第 6 节，只挑**一个**未实现项推进。
