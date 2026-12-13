# padada（拍嗒）

用 **Rust + egui** 从零实现的 Windows 截图与标注工具，交互和界面对齐 macOS 版
[padada](https://github.com/realskyrin/padada)。

单进程常驻托盘：双击 Ctrl 唤起 → 全屏冻结帧框选 → 标注编辑 → 复制 / 保存 / 钉图。
Windows 10/11 是主战场；macOS 为一等支持（部分原生能力在独立分支，见下）；Linux 预留。

## 核心功能

- **捕捉**：多屏冻结帧框选、窗口悬停吸附、8 向手柄、宽高比锁定、放大镜、取色。
- **标注**：矩形 / 椭圆 / 直线 / 箭头 / 画笔 / 高亮 / 马赛克 / 模糊 / 聚光灯 / 序号 /
  文字 / 橡皮 / 插入图片等；撤销重做、旋转裁剪、多选缩放与旋转。
- **输出**：复制 PNG、保存、钉图（图内工具栏、拖出 PNG）、历史记录（含剪贴板文件）、
  图片合并、文本二维码。
- **滚动截图**：手动 / 自动滚动，行签名重叠匹配拼接，P 预览长图，拼完直接进编辑器。
- **录屏**：区域录制 MP4（Windows：WGC + Media Foundation；macOS 15+：ScreenCaptureKit），
  系统声音与麦克风可分别开关。
- **文字能力**：本机 OCR（Windows 走 WinRT 系统识别；macOS Vision 在分支）、截图翻译
  （Apple 端侧 / OpenAI / DeepSeek / DeepL / DeepLX / 自定义 OpenAI 兼容 / Claude）、
  图床上传（腾讯云 COS / 七牛 Kodo / 阿里云 OSS / Amazon S3 / Cloudflare R2 / 自定义 HTTP）。
- **设置**：12 页（通用 / 快捷键 / 工具栏 / 截图与贴图 / 录制 / 历史 / 文件 / 图床 /
  文字识别 / 翻译 / 权限 / 关于），深色与浅色两套皮肤，中英双语。

> 各功能的实现与验收状态以 [`docs/FEATURES.md`](docs/FEATURES.md) 为准；
> 平台能力差异以 [`docs/PLATFORM_CAPABILITIES.md`](docs/PLATFORM_CAPABILITIES.md) 为准。
> macOS 的全局热键、菜单栏图标、Vision OCR、麦克风、跨桌面贴图与拖出已分别实现在
> `feat/mac-*` 分支，尚未合并到 `master`。

## 下载与运行（Windows 绿色版）

从 Releases 下载 `padada-0.1.0-win64.zip`，解压到任意目录，双击 `padada.exe`
（或 `padada.cmd`）。程序常驻托盘，双击 Ctrl 截图；数据在
`%LOCALAPPDATA%\padada`，不写注册表（手动开启开机启动除外）。

- 系统要求：Windows 10/11 x64，无需安装 Rust 或额外运行库。
- 未签名，首次运行可能有 SmartScreen 提示（更多信息 → 仍要运行）。
- 完整说明与 SHA256 见 [`docs/RELEASE_NOTES.md`](docs/RELEASE_NOTES.md)。

## 技术栈

- **Rust**（edition 2021）；`rust-version = 1.95`（下限来自 `egui` / `epaint` 0.37，
  `image` 0.25 要求 ≥ 1.88）。
- **egui 0.37**（锁定 `=0.37.0`）+ `winit 0.30` + `egui-winit`；窗口与呈现由
  `padada-shell` 用 **softbuffer + 自绘 CPU 光栅**承担，**不使用 eframe/OpenGL**。
- 导出光栅化：`tiny-skia`、`fontdue`；图像编解码：`image`；剪贴板：`arboard`；
  窗口/屏幕：`xcap` + Windows 原生 API（`windows` / `windows-sys`）。
- 网络：`ureq`（翻译、图床上传）；二维码：`qrcode`。

## 目录与 crate 职责

```
crates/
├── padada-core      纯逻辑：几何/标注模型/文档撤销/导出光栅化/设置/快捷键/i18n/
│                    历史/工具栏模型/滚动拼接/图床与翻译模型。零 GUI、零 OS，可纯单测。
├── padada-platform  OS 能力唯一边界：api/ 契约 + portable/ 共用实现 + win/、macos/、
│                    stub/ 分平台实现 + assembly。抓屏、窗口枚举、剪贴板、热键、托盘、
│                    录屏、字体、存储、权限都只在这里碰系统。
├── padada-render    CPU 光栅化后端：三角形填充、纹理表、脏矩形；只依赖 egui。
├── padada-shell     winit 事件循环 + egui-winit 输入 + softbuffer 呈现，不做业务判断。
├── padada-ui        纯视图层：主题/布局/控件/图标/编辑器/设置 12 页；不持有业务状态。
└── padada-app       状态机与用例（capture/output/pin/recording/edit/settings_mode/tray/
                     toast），唯一二进制 `padada`。
```

依赖方向（单向）：

```
padada-core  ←  padada-platform  ←  padada-app
padada-core  ←  padada-ui        ←  padada-app
padada-render ← padada-shell     ←  padada-app
```

## 构建与运行

前置：Windows 10/11 x64 + MSVC 工具链，Rust stable **≥ 1.95**（`Cargo.toml` 的
`rust-version = 1.95`；下限来自 `egui` / `epaint` 0.37，`image` 0.25 要求 ≥ 1.88）。
macOS / Linux 要求整仓能通过 `cargo check --workspace`（Linux 平台能力暂用 `stub/`）。

```bash
# 编译检查（三平台底线：0 error / 0 新增 warning）
cargo check --workspace

# 单元测试
cargo test --workspace --locked

# 构建 release 二进制（target/release/padada.exe）
cargo build --release -p padada-app --locked

# 调试运行（--no-elevate 跳过自动请求管理员权限，脚本/调试用）
cargo run -p padada-app -- --no-elevate
```

常用启动参数（开发/验收用，正常启动不带参数）：

```text
padada --settings                 直接打开设置窗口
padada --settings --tab=shortcuts 打开设置并定位到某一页
padada --capture                  直接进入框选态
padada --tray                     以托盘/后台形态启动（开机自启用）
padada --bench                    每 2 秒输出一帧耗时
padada --no-elevate               本次不请求管理员权限
```

启动时默认请求管理员权限（任务管理器等提权窗口在前台时，非提权进程收不到按键）；
用户取消则本次以普通权限运行。`--tray`、`--bench`、`--capture*`、`--perf-*` 与
`--no-elevate` 不触发提权。

数据目录：`%LOCALAPPDATA%\padada`（`settings.json`、`history/`）。还有两处不在这个目录里：

- **开机自启**：开启时会在 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 写入 `padada`
  项（关掉「开机自动启动」开关时由程序删除）；
- **截图/录制保存**：默认目录是 `%USERPROFILE%\Documents\screenshots`，删数据目录不会删掉
  已经保存的图片或录像。

要彻底清理：关掉开机自启、清空历史、再删 `%LOCALAPPDATA%\padada`；已保存的截图另需自行处理。
UI 回归脚本 `tools/ui_check.py` 支持 macOS 与 Windows（macOS 用 Quartz / `screencapture`，
Windows 用 user32 + Pillow），用于像素级回归；静态规则 `tools/ui_check_static.py`
任何平台都能单独跑。Windows 上目前有 2 项已知偏差（D14 侧栏第 7 行基准、图标 ink
的 2x 折回量测），脚本仍会 exit 1；布局/配色/滚动条/工具栏预览/网格均可用。
跑之前必须先退出托盘里的 padada，或在管理员终端运行。

## 开发规范

**先读 [`AGENTS.md`](AGENTS.md)**：它是本项目的最高约束（铁律二/三/五/六、提交自检清单、
已犯错误档案）。要点：

- 一个功能一个分支、一个提交，禁止一次性铺开；
- 同一能力全项目只允许一份实现，公共逻辑归位到 `core` / `platform` / `ui`；
- 所有平台差异只能出现在 `padada-platform::assembly`，`api/` 里不许出现 `#[cfg]`；
- 颜色只进 `theme::Palette`，几何只进 `ui::layout`，文案只走 `i18n`；
- 提交前 `cargo check --workspace` 0 error / 0 新增 warning，并完成手动验收。

进度与差异记录：

- [`docs/FEATURES.md`](docs/FEATURES.md)：功能登记表，唯一进度依据（最后对账 2026-12-12）。
- [`docs/PLATFORM_CAPABILITIES.md`](docs/PLATFORM_CAPABILITIES.md)：各平台能力与降级行为。
- [`docs/NEXT.md`](docs/NEXT.md)、[`docs/PACKAGING.md`](docs/PACKAGING.md)：待办与打包说明。

## 分支与合并

- 主干：`master`；**禁止**在 `master` 上直接提交功能代码。
- 分支命名：`feat/<模块>-<功能>`、`fix/<模块>-<问题>`、`docs/<主题>`、`chore/<主题>`；
  一律从最新 `master` 拉出，一个分支只做一件事。
- 完成条件：编译 0 warning + 手动验收；涉及 UI 的改动再做像素回归（`tools/ui_check.py`，
  macOS 与 Windows 都能跑）；审查通过后 `git merge --no-ff` 合回 `master`，再删除已合并分支。
- 当前仓库没有配置远程，走本地分支流程，不开 GitHub PR。

## 许可

MIT，见 [LICENSE](LICENSE)。
