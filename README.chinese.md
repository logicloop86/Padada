<p align="right"><a href="README.md">English</a> · <b>简体中文</b></p>

<p align="center">
  <img src="docs/readme/hero-zh.png" alt="拍嗒 padada：截图、标注、贴图，轻快且本地优先，支持 Windows 与 macOS" width="100%">
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/logicloop86/Padada?style=flat-square&color=F97316&label=release"></a>
  <a href="https://github.com/logicloop86/Padada/releases"><img alt="下载量" src="https://img.shields.io/github/downloads/logicloop86/Padada/total?style=flat-square&color=374151"></a>
  <a href="https://github.com/logicloop86/Padada/stargazers"><img alt="Star 数" src="https://img.shields.io/github/stars/logicloop86/Padada?style=flat-square&color=374151"></a>
  <img alt="支持平台" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-374151?style=flat-square">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-374151?style=flat-square&logo=rust">
  <a href="LICENSE"><img alt="MIT 许可" src="https://img.shields.io/badge/license-MIT-374151?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://gitee.com/myspace1111/padada/releases"><img alt="国内下载（Gitee）" src="https://img.shields.io/badge/%E5%9B%BD%E5%86%85%E4%B8%8B%E8%BD%BD-Gitee-C71D23?style=for-the-badge&logo=gitee&logoColor=white"></a>
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="下载 Windows 版" src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Windows%20x64-F97316?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="下载 macOS 版" src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-macOS%20Universal-111827?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>

<p align="center">
  <b>双击 <kbd>Ctrl</kbd>，框选、标注、复制，一气呵成。</b><br>
  用 Rust 编写的原生截图工具：不用 Electron，没有遥测，所有处理都在本机完成。
</p>

<p align="center">
  <img src="docs/readme/editor-showcase.png" alt="拍嗒编辑器：截取代码窗口，带序号标注、箭头，以及标注工具条和操作竖栏" width="100%">
</p>

<!-- 演示 GIF 占位：docs/readme/demo.gif 就绪后取消注释
<p align="center">
  <img src="docs/readme/demo.gif" alt="拍嗒演示：双击 Ctrl、框选、标注并复制" width="100%">
</p>
-->

开始截图的瞬间冻结屏幕，大屏、多屏下选区依然清晰稳定。矩形、箭头、序号、文字、马赛克、聚光灯随手标注，然后复制、保存或钉在屏幕上。

## 功能

<p align="center">
  <img src="docs/readme/features-zh.png" alt="功能一览：滚动长截图、悬浮贴图、文字识别与翻译、区域录屏、一键美化、本地历史" width="100%">
</p>

此外还有：窗口吸附、全屏截图、像素放大镜与实时取色、撤销/重做、旋转与裁剪、上传到自己的图床（S3、R2、自定义 HTTP 等），以及带签名校验的自动更新。

## 浅色与深色

<p align="center">
  <img src="docs/readme/themes.png" alt="拍嗒设置窗口：左为浅色主题，右为深色主题" width="100%">
</p>
<p align="center"><sub>默认跟随系统，也可在<b>设置 → 通用</b>里固定为浅色或深色。</sub></p>

## 下载与运行

| | Windows 10/11 x64 | macOS 13+（Intel 与 Apple Silicon） |
|---|---|---|
| **安装包** | `padada-<版本>-win64.zip`（绿色版，约 7 MB） | `padada-<版本>-macos-universal.dmg` / `.zip` |
| **运行** | 解压到任意目录，双击 `padada.exe`，程序常驻托盘 | 打开 DMG（或解压 ZIP），把 Padada.app 移到「应用程序」 |
| **首次启动** | 未签名，SmartScreen 可能拦截：点 **更多信息 → 仍要运行** | ad-hoc 签名、未公证：右键 → **打开** |

国内用户推荐从 [Gitee Releases](https://gitee.com/myspace1111/padada/releases) 下载，海外用户可用[GitHub Releases](https://github.com/logicloop86/Padada/releases/latest)，两边是同一个构建。请核对[发布说明](docs/RELEASE_NOTES.md)里的 SHA256。

- Windows 无需安装，也不需要 Rust 或 VC++ 运行库（MSVC CRT 已静态链接）。
- Windows 数据目录为 `%LOCALAPPDATA%\padada`；不写注册表（手动开启“开机启动”除外）。
- macOS 首次使用需授予「屏幕录制」与「辅助功能」权限；区域录屏需要 macOS 15 及以上。

## 快捷键

| 动作 | 默认键 |
|---|---|
| 截图（框选） | 双击 <kbd>Ctrl</kbd> |
| 截全屏 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>3</kbd> |
| 快捷钉图 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd> |
| 录制 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>5</kbd> |
| 历史面板 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>6</kbd> |
| 文字识别 / 截图翻译 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>2</kbd> |
| 复制 / 确认 | <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Enter</kbd> / 双击选区 |
| 保存 · 取消 | <kbd>Ctrl</kbd>+<kbd>S</kbd> · <kbd>Esc</kbd> |

所有快捷键都可在设置里修改。完整的编辑器与工具键位见 [docs/SHORTCUTS.md](docs/SHORTCUTS.md)。

## 隐私

截图与标注全部在本机处理。云端 OCR、翻译与图床上传只在你主动使用时才会联网；凭据只保存在本机，不会写入日志。没有遥测。

## 开发者信息

<details>
<summary><b>自动更新</b></summary>

启动几秒后检查签名清单 `updates/latest.json`（ed25519 验签，Gitee raw 主源、GitHub raw 回退），24 小时内最多一次；也可在 **设置 → 关于 → 检查更新** 随时手动检查。新版本可在后台下载，经 SHA256 与签名校验后原地替换，失败自动回滚；设置与历史不受影响。详见 [docs/AUTO-UPDATE.md](docs/AUTO-UPDATE.md) 与 [docs/MACOS-UPDATE.md](docs/MACOS-UPDATE.md)。

</details>

<details>
<summary><b>技术架构</b></summary>

Windows 画布预览使用 **wgpu** 硬件加速，失败自动回退 CPU；其他平台保持纯 CPU。截图导出始终由 CPU 光栅化，保证结果确定。

六个 Rust crate，一个可执行文件：

```
padada-core      几何/标注/文档撤销/导出光栅/设置/快捷键padada-platform  抓屏、窗口、剪贴板、热键、托盘、录屏、存储padada-render    CPU 光栅后端（三角形、纹理、脏矩形）padada-shell     winit 事件循环 + egui-winit + softbuffer 呈现padada-ui        主题、布局、控件、编辑器与设置视图padada-app       状态机与用例（capture/output/pin/record/edit/settings/tray）
```

依赖单向：`core ← platform ← app`、`core ← ui ← app`、`render ← shell ← app`。

</details>

<details>
<summary><b>从源码构建</b></summary>

要求：Rust stable **≥ 1.95**；Windows 需 MSVC 工具链，macOS 需 Xcode Command Line Tools。

```bash
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --release -p padada-app --locked
# 调试运行（Windows，不请求管理员权限）
target/release/padada.exe --no-elevate
```

绿色包：`tools/package.ps1` 生成 `padada-<version>-win64.zip` 与 SHA256。macOS 打包见 [docs/PACKAGING.md](docs/PACKAGING.md)。

</details>

开发进度与各平台状态：**[docs/ROADMAP.chinese.md](docs/ROADMAP.chinese.md)** · 发布说明：[docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md)

## 贡献与反馈

欢迎在 [Gitee](https://gitee.com/myspace1111/padada/issues)（国内）或 [GitHub](https://github.com/logicloop86/Padada/issues) 提 Issue 与 PR。反馈请附系统版本、复现步骤与截图；错误日志在「设置 → 关于 → 错误日志」。

## 许可

MIT © 2026 padada contributors，见 [LICENSE](LICENSE)。

## 致谢

特别感谢 [CapCap](https://github.com/realskyrin/capcap) 的灵感与交互参考；拍嗒是独立实现，与 CapCap 无隶属关系。

同时感谢原版 [padada](https://github.com/realskyrin/padada)。使用 [egui](https://github.com/emilk/egui)、[winit](https://github.com/rust-windowing/winit)、[image](https://github.com/image-rs/image) 与 [tiny-skia](https://github.com/RazrFalcon/tiny-skia) 构建。
