<p align="center">
  <img src="docs/readme/banner-zh.png" alt="拍嗒 padada 应用横幅：跨平台，一套体验；双击 Ctrl，截图、标注、贴图一气呵成；Windows 与 macOS，Linux 规划中" width="760" />
</p>

<h1 align="center">拍嗒 padada</h1>

<p align="center">
  轻量、本地优先的跨平台截图工具：双击 <code>Ctrl</code> 即刻截图、标注、长截图、美化、贴图和上传。
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/logicloop86/Padada?style=flat-square&color=F97316"></a>
  <a href="https://github.com/logicloop86/Padada/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/logicloop86/Padada/total?style=flat-square"></a>
  <a href="https://github.com/logicloop86/Padada/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/logicloop86/Padada?style=flat-square"></a>
  <img alt="平台：Windows 10/11 | macOS 13+" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Linux 规划中" src="https://img.shields.io/badge/Linux-%E8%A7%84%E5%88%92%E4%B8%AD-lightgrey?style=flat-square&logo=linux">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-orange?style=flat-square&logo=rust">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square"></a>
</p>

<p align="center">
  <b>简体中文</b> · <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://gitee.com/myspace1111/padada/releases">下载（国内）</a> ·
  <a href="https://github.com/logicloop86/Padada/releases/latest">下载（GitHub）</a> ·
  <a href="docs/RELEASE_NOTES.md">更新日志</a> ·
  <a href="docs/SHORTCUTS.md">快捷键</a> ·
  <a href="https://gitee.com/myspace1111/padada/issues">问题反馈</a>
</p>

**跨平台的截图工具，为速度而生。** Windows 10/11 与 macOS 共用同一套 Rust 核心和同一套编辑体验（Linux 规划中）。双击 `Ctrl` 即开即用：屏幕瞬间冻结，窗口自动吸附，选区像素级精准；标注、美化、贴图都在同一个浮动编辑器里完成。用 Rust 原生编写，绿色版约 7 MB，常驻托盘，不用 Electron，没有遥测；需要云端 OCR、翻译或图床时，接入你自己的服务即可。

<p align="center">
  <img src="docs/readme/editor-showcase.png" alt="拍嗒标注编辑器：序号、箭头和矩形标注叠在截图上，下方是标注工具条与颜色条，右侧是操作竖栏" width="760" />
</p>

<!-- 演示 GIF 占位：docs/readme/demo.gif 就绪后取消注释
<p align="center">
  <img src="docs/readme/demo.gif" alt="拍嗒演示：双击 Ctrl、框选、标注并复制" width="760" />
</p>
-->

<p align="center">
  <a href="https://gitee.com/myspace1111/padada/releases"><b>下载最新版本</b></a> &nbsp;·&nbsp;
  <a href="https://github.com/logicloop86/Padada/releases/latest">GitHub Releases</a> &nbsp;·&nbsp;
  🪟 <b>Windows 10/11 x64</b>（绿色 ZIP）&nbsp;·&nbsp; 🍎 <b>macOS 13+ Universal</b>（Apple Silicon + Intel）<br>
  🐧 Linux（规划中）
</p>

## 为什么选拍嗒

- **跨平台，一套体验。** 同时发布 Windows 10/11 x64 绿色版与 macOS 13+ Universal 包（Intel 与 Apple Silicon 原生运行）；两个平台共用 Rust 核心，标注、美化、贴图、历史等编辑体验一致，各自使用系统原生能力（如本机 OCR 在 Windows 用 WinRT、在 macOS 用 Apple Vision）。Linux 版规划中，尚未发布。
- **一个快捷键，零学习成本。** 在任何应用里双击 `Ctrl` 即刻截图；全屏、贴图、录制、历史、OCR、翻译也都有独立快捷键，并且全部可以在设置里改。
- **冻结画面，选区精准。** 开始截图的瞬间冻结屏幕，悬停自动吸附窗口，也可以自由拖拽；支持多显示器，自带像素放大镜与实时取色。
- **标注放下后还能改。** 矩形、椭圆、直线、箭头、画笔、荧光笔、马赛克、聚光灯、序号、文字，可以移动、调整、撤销/重做，还能旋转和裁剪。
- **长截图边滚边拼。** 在选区内滚动页面，自动拼接成一张长图并去除重复内容，拼完继续在编辑器里标注。
- **一键美化。** 渐变或壁纸背景、留白、圆角、阴影随手调，内置 Paper、Midnight、Ocean、Sunset 预设。
- **贴图对照。** 把截图钉在所有窗口之上做参考；Windows 上可跟随虚拟桌面，按住 `Ctrl` 拖动即可把 PNG 拖进其他应用。
- **本地历史随取随用。** 每张截图都保存在本机，可再次编辑、收藏、批量导出或批量上传。
- **文字识别与截图翻译。** 调用系统本机 OCR 离线识字；翻译可接 OpenAI、DeepSeek、DeepL、DeepLX、Claude 或自定义服务。
- **上传到自己的图床。** 支持自定义 HTTP、S3、Cloudflare R2、七牛、阿里云 OSS、腾讯云 COS，链接一键复制为 Markdown 或 URL；密钥只保存在本机。
- **区域录屏。** 框选区域录制 MP4，可选系统声音和麦克风；Windows 还可录制 GIF。
- **Rust 原生，小而快。** 不用 Electron，没有遥测；带 ed25519 签名校验的自动更新，失败会自动回滚。

## 功能预览

<table>
<tr>
  <td align="center">
    <img src="docs/readme/settings-dark.png" alt="拍嗒深色设置窗口（CapCap 轻量换肤）" /><br/>
    <sub><b>深色为默认</b><br/>内置深/浅两套皮肤与「跟随系统」，默认深色，可在「通用 → 外观主题」实时切换。</sub>
  </td>
</tr>
<tr>
  <td align="center">
    <img src="docs/readme/history.png" alt="历史记录面板：批量导出、批量上传队列与上传链接列表" width="520" /><br/>
    <sub><b>本地历史与批量上传</b><br/>多选历史一次上传到当前图床，失败可逐项重试；链接可复制为 Markdown 或 URL。</sub>
  </td>
</tr>
</table>

## 下载与运行

| 平台 | 状态 | 安装包 |
|---|---|---|
| Windows 10/11 x64 | ✅ 已发布 | `padada-<版本>-win64.zip` |
| macOS 13+ Universal | ✅ 已发布 | `padada-<版本>-macos-universal.dmg` / `.zip` |
| Linux | 🚧 规划中 | 暂无 |

| | Windows 10/11 x64 | macOS 13+（Intel 与 Apple Silicon） |
|---|---|---|
| **安装包** | `padada-<版本>-win64.zip`（绿色版，约 7 MB） | `padada-<版本>-macos-universal.dmg` / `.zip` |
| **运行** | 解压到任意目录，双击 `padada.exe`，程序常驻托盘 | 打开 DMG（或解压 ZIP），把 Padada.app 移到「应用程序」 |
| **首次启动** | 未签名，SmartScreen 可能拦截：点 **更多信息 → 仍要运行** | ad-hoc 签名、未公证：右键 → **打开** |

国内用户推荐从 [Gitee Releases](https://gitee.com/myspace1111/padada/releases) 下载，海外用户可用 [GitHub Releases](https://github.com/logicloop86/Padada/releases/latest)，两边是同一个构建。请核对[发布说明](docs/RELEASE_NOTES.md)里的 SHA256。

- Windows 无需安装，也不需要 Rust 或 VC++ 运行库（MSVC CRT 已静态链接）。
- Windows 数据目录为 `%LOCALAPPDATA%\padada`；不写注册表（手动开启“开机启动”除外）。
- macOS 首次使用需授予「屏幕录制」与「辅助功能」权限；区域录屏需要 macOS 15 及以上。

## 使用方法

1. 双击 `Ctrl`（或使用托盘菜单）开始截图。
2. 悬停窗口自动吸附，或拖拽选择任意区域。
3. 用底部工具条标注，右侧竖栏可以 OCR、翻译、美化、上传、保存、贴图或录制。
4. 按 `Enter`、`Ctrl+C` 或双击选区复制结果；按 `Esc` 取消。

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

完整的编辑器与工具键位见 [docs/SHORTCUTS.md](docs/SHORTCUTS.md)。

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
padada-core      几何/标注/文档撤销/导出光栅/设置/快捷键
padada-platform  抓屏、窗口、剪贴板、热键、托盘、录屏、存储
padada-render    CPU 光栅后端（三角形、纹理、脏矩形）
padada-shell     winit 事件循环 + egui-winit + softbuffer 呈现
padada-ui        主题、布局、控件、编辑器与设置视图
padada-app       状态机与用例（capture/output/pin/record/edit/settings/tray）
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
