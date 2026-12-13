<p align="right">
  <a href="README.md">English</a> · <b>简体中文</b>
</p>

<p align="center">
  <img src="docs/readme/hero.png" alt="拍嗒 padada — Windows 轻量本地优先截图标注工具" width="100%">
</p>

<p align="center">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/Windows-10%2F11%20x64-F97316?style=flat-square&labelColor=F3F4F6">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-374151?style=flat-square&labelColor=F3F4F6">
  <img alt="v0.2.1" src="https://img.shields.io/badge/Release-v0.2.1-374151?style=flat-square&labelColor=F3F4F6">
  <img alt="MIT" src="https://img.shields.io/badge/License-MIT-374151?style=flat-square&labelColor=F3F4F6">
</p>

<p align="center">
  <a href="https://gitee.com/myspace1111/padada/releases"><b>下载便携版（Gitee）</b></a> ·
  <a href="https://github.com/logicloop86/Padada/releases">海外下载（GitHub）</a> ·
  <a href="docs/SHORTCUTS.md">快捷键速查</a> ·
  <a href="docs/RELEASE_NOTES.md">更新日志</a> ·
  <a href="https://gitee.com/myspace1111/padada/issues">问题反馈</a>
</p>

## 核心体验

<p align="center">
  <img src="docs/readme/editor.png" alt="拍嗒编辑器：真实代码窗口、标注与 2+1 工具条" width="100%">
</p>

双击 <kbd>Ctrl</kbd>，框选、标注、复制一气呵成。框选前冻结屏幕，大屏与多屏下
选区始终清晰稳定；所有处理默认在本机完成，云端 OCR/翻译/图床只在你主动使用时联网。

## 浅色与深色原生界面

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/readme/settings-light.png" alt="拍嗒浅色设置页，含更新开关与更新源"><br>
      <sub><b>浅色</b> · 跟随系统外观</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/readme/settings-dark.png" alt="拍嗒深色设置页，含更新开关与更新源"><br>
      <sub><b>深色</b> · 低噪专注配色</sub>
    </td>
  </tr>
</table>

## 功能概览

| 模块 | 核心能力 |
|---|---|
| **捕捉与选区** | 区域 / 窗口吸附 / 全屏 / 滚动截图 / 像素放大镜 / 实时取色 |
| **标注与美化** | 矩形 / 箭头 / 序号 / 马赛克 / 聚光灯 / 文字 / 一键美化与预设 |
| **输出与效率** | 悬浮贴图 / 本地历史 / 区域 MP4 & GIF / 本机与云端 OCR / 截图翻译 |
| **轻量与隐私** | Rust + egui，7.2 MB 绿色包，零 Electron，无遥测，凭据仅存本机 |

<details>
<summary>关于页与自动更新</summary>

<p align="center">
  <img src="docs/readme/about.png" alt="拍嗒关于页：版本与检查更新" width="50%">
</p>

</details>

## 下载与运行

**Windows 10/11 x64 · 绿色 ZIP · 无需安装**

1. 下载 `padada-0.2.1-win64.zip`（7.2 MB / 7,200,310 字节）。国内用户从 [Gitee Releases](https://gitee.com/myspace1111/padada/releases)
   下载 `padada-0.2.1-win64.zip`；海外用户可用
   [GitHub Releases](https://github.com/logicloop86/Padada/releases)。
2. 解压到任意目录，双击 `padada.exe`。程序常驻托盘。
3. 双击 <kbd>Ctrl</kbd> 开始截图。

- 无需安装 Rust，也无需额外 VC++ 运行库（MSVC CRT 已静态链接）。
- 数据目录：`%LOCALAPPDATA%\padada`；绿色包不写注册表（手动开启“开机启动”除外）。
- macOS 原生能力已并入源码并在 macOS 真机冒烟通过，但尚未发布安装包；Mac 构建需 Xcode Command Line Tools。
- 当前构建**未签名**，首次运行 Windows SmartScreen 可能提示“Windows 已保护你的
  电脑”，点“更多信息 → 仍要运行”。请核对发布页的 SHA256。

### 更新

自动更新已接入。启动几秒后会检查签名清单 `updates/latest.json`（ed25519 验签，
Gitee raw 主源、GitHub raw 回退），24 小时内最多一次；也可在
**设置 → 关于 → 检查更新** 随时手动检查。发现新版本会显示说明与大小，下载带进度
且可取消；ZIP 经 SHA256 校验、条目白名单检查后原地替换绿色包，失败自动回滚。
`%LOCALAPPDATA%\padada` 下的设置与历史不受影响。

## 开发进度

Windows 与 macOS 0.2.1 是当前公开基线。macOS 原生能力已并入 `master`，并已在 macOS
真机冒烟通过；但**尚未发布 macOS 安装包**。

| 模块 | Windows | macOS |
|---|---|---|
| 捕捉 / 窗口 / 多屏 | ✅ | ✅ 已合入主线，Mac 冒烟通过（未打包） |
| 标注 / 撤销 / 旋转 / 裁剪 | ✅ | ✅ 共用核心 |
| 美化 / 预设 | ✅ | ✅ 共用核心 |
| 钉图 / 历史 | ✅ | ✅ 已合入，跨桌面/拖出冒烟通过（未打包） |
| MP4 录屏 | ✅ | ✅ 已合入，ScreenCaptureKit 冒烟通过（未打包） |
| GIF 录屏 | ✅ | ⬜ |
| 本机 OCR | ✅ WinRT | ✅ Vision 已合入，Mac 冒烟通过（未打包） |
| 云端 OCR / 翻译 / 图床 | ✅ | ✅ 共用 |
| 全局快捷键 | ✅ | ✅ CGEventTap 已合入，Mac 冒烟通过（未打包） |
| 托盘 / 菜单栏 | ✅ | ✅ NSStatusItem 已合入，Mac 冒烟通过（未打包） |
| 自动更新 | ✅ 签名清单、启动+手动检查 | ⬜ 尚未打包 |
| 主窗口真圆角 / 阴影 | ⬜ | ⬜ |
| 设置窗圆角与阴影 | ⬜ | ⬜ |
| 半粗标题字体 | ⬜ | ⬜ |
| 代码签名（SmartScreen） | ⬜ | ⬜ |
| 性能 P1/P2 验收 | 🟡 | 🟡 |
| 第三方录屏可捕获实测 | ⬜ | ⬜ |
| 遥测 | ⬜ | ⬜ |

## 快捷键

| 动作 | 默认键 |
|---|---|
| 截图（框选） | 双击 <kbd>Ctrl</kbd> |
| 截全屏 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>3</kbd> |
| 快捷钉图 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd> |
| 录制 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>5</kbd> |
| 历史面板 | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>6</kbd> |
| 复制 / 确认 | <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Enter</kbd> / 双击选区 |
| 保存 | <kbd>Ctrl</kbd>+<kbd>S</kbd> |
| 取消 | <kbd>Esc</kbd> |

双击 <kbd>Ctrl</kbd> 默认只负责截图，复制不再占用它。完整编辑器与工具键位见
[docs/SHORTCUTS.md](docs/SHORTCUTS.md)。

## 技术架构

Windows 画布预览使用 **wgpu** 硬件加速，失败自动回退 CPU；非 Windows 编译
GPU stub，保持纯 CPU。截图导出仍由 CPU 光栅化，保证结果确定。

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

## 从源码构建

要求：Windows 10/11 x64、MSVC 工具链、Rust stable **≥ 1.95**。

```bash
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --release -p padada-app --locked
# 调试运行（不请求管理员权限）
target/release/padada.exe --no-elevate
```

绿色包：`tools/package.ps1` 生成 `padada-<version>-win64.zip` 与 SHA256。
发布说明见 [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md)。

## 隐私

截图与标注全部在本机处理。云端 OCR、翻译与图床上传只在你主动使用对应功能时
发生；凭据只保存在本机 `%LOCALAPPDATA%\padada`，不会写入日志。

## 贡献与反馈

- GitHub Issues / PR：[logicloop86/Padada](https://github.com/logicloop86/Padada)
- Gitee Issues（国内）：[myspace1111/Padada](https://gitee.com/myspace1111/padada/issues)

反馈请附 Windows 版本、复现步骤与截图。错误日志在「设置 → 关于 → 错误日志」。

## 许可

MIT © 2026 padada contributors，见 [LICENSE](LICENSE)。

## 致谢

特别感谢 [CapCap](https://github.com/realskyrin/capcap) 的灵感与交互参考；拍嗒是
独立的 Windows 实现，与 CapCap 无隶属关系。

同时感谢原版 [padada](https://github.com/realskyrin/padada)。使用
[egui](https://github.com/emilk/egui)、[winit](https://github.com/rust-windowing/winit)、
[image](https://github.com/image-rs/image) 与
[tiny-skia](https://github.com/RazrFalcon/tiny-skia) 构建。
