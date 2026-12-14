# 拍嗒 padada 0.2.2（Windows x64 / macOS Universal）

0.2.2 是一次轻量化 UI 与后台更新体验升级：CapCap 风格全套换肤、15 类组件重绘、
开关锯齿修复，以及后台自动下载/就绪安装。

## 下载

- Windows 10/11 x64：`padada-0.2.2-win64.zip`，解压后运行 `padada.exe`。
- macOS 13+：`padada-0.2.2-macos-universal.dmg` / `.zip`，Intel 与 Apple Silicon 原生运行。

## 本版新增

- **CapCap 轻量换肤**：浅色主线 `#F7F8FA/#FFFFFF` + 深色备用 `#181B20/#1D2026`；
  单层表面、32/24px 留白、极淡 1px 分隔线、渐变蓝色导航胶囊；默认仍是深色。
- **15 类组件重绘**：下拉框/展开菜单、输入/搜索/密码、主次/图标/危险按钮、开关、
  复选/单选、滑杆、5–7px 滚动条、分段/标签页、tooltip、右键菜单、Toast、对话框、
  单层列表行、徽章/键帽；所有 normal/hover/active/focus/disabled/error 状态。
- **开关锯齿修复**：44×24 胶囊、22×18 滑块、设备像素对齐、160ms 动画。
- **编辑器轻雾 HUD**：浅色纯白轻雾工具栏/样式条/动作竖栏，深色轻石墨 HUD；
  翻译/OCR 单层浮窗、美化渐变色珠弹层。
- **后台更新**：启动静默检查 + 后台自动下载（设置默认开）、关于页进度/取消/
  就绪徽标、Toast/托盘提示；下载+SHA256+ed25519 验签后下次退出自动安装，
  也可立即重启更新；失败静默记录、可重试。
- 保留 0.2.1 的 cross-border/电商工作流、长截图去重、批量上传、macOS Universal、
  自动更新替换/回滚。

## 系统要求

- Windows 10/11 x64；无需 VC++ 运行库，数据目录 `%LOCALAPPDATA%\padada`。
- macOS 13+ Intel 或 Apple Silicon（Universal）。

## 已知限制

- Windows 包未签名，首次运行可能出现 SmartScreen 提示。
- macOS 包当前为 ad-hoc 签名；公开分发仍需 Apple Developer ID + `notarytool`
  （见 `docs/MACOS-SIGNING.md`）。
- 自动更新替换期间断电/强杀不会自动回滚；需从临时备份手动恢复。
- 后台更新首次线上 feed 端到端仍待发布后验证。

## 校验

- Windows `padada-0.2.2-win64.zip`：`F35639BEEDE40214C0F4FE8E9922A04D3A6CC07A022E8E23034D5FB18EA7C35B`（7,251,048 bytes）
- macOS `padada-0.2.2-macos-universal.dmg`：`3D5A8F6FBC5861506182DDDD4ACD16E8AC20A6BFE387AA373CBBB7052D0A8718`（12,178,317 bytes）
- macOS `padada-0.2.2-macos-universal.zip`：`61E35DAD5D0A1795B747982D6BF2BD25A9C1913A14826BF10B400B58D5824C77`（11,265,048 bytes）
- `updates/latest.json` 已 ed25519 签名，`verify_update` 通过。
