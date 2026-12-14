# 开发进度与平台状态

[English](ROADMAP.md) · 返回 [README](../README.chinese.md)

**当前版本：0.2.2。** 已发布安装包：Windows x64 绿色 ZIP，以及 macOS Universal（`.dmg` / `.zip`，Intel 与 Apple Silicon 原生运行）。macOS 包目前为 ad-hoc 签名、尚未公证（见 [MACOS-SIGNING.md](MACOS-SIGNING.md)）。平台能力细节见 [PLATFORM_CAPABILITIES.md](PLATFORM_CAPABILITIES.md)。

图例：✅ 已完成 · 🟡 进行中/部分完成 · ⬜ 未开始

| 模块 | Windows | macOS |
|---|---|---|
| 捕捉 / 窗口 / 多屏 | ✅ | ✅ |
| 标注 / 撤销 / 旋转 / 裁剪 | ✅ | ✅ 共用核心 |
| 美化 / 预设 | ✅ | ✅ 共用核心 |
| 钉图 / 历史 | ✅ | ✅ 已合入，跨桌面/拖出冒烟通过 |
| MP4 录屏 | ✅ | ✅ ScreenCaptureKit（macOS 15+），冒烟通过 |
| GIF 录屏 | ✅ | ⬜ |
| 本机 OCR | ✅ WinRT | ✅ Vision 已合入，Mac 冒烟通过 |
| 云端 OCR / 翻译 / 图床 | ✅ | ✅ 共用 |
| 全局快捷键 | ✅ | ✅ CGEventTap 已合入，Mac 冒烟通过 |
| 托盘 / 菜单栏 | ✅ | ✅ NSStatusItem 已合入，Mac 冒烟通过 |
| 自动更新 | ✅ 签名清单、启动 + 手动检查 | ✅ 签名清单、zip/dmg 替换 + 回滚 |
| 主窗口真圆角 / 阴影 | ⬜ | ⬜ |
| 设置窗圆角与阴影 | ⬜ | ⬜ |
| 半粗标题字体 | ⬜ | ⬜ |
| 代码签名（SmartScreen / 公证） | ⬜ | ⬜ |
| 性能 P1/P2 验收 | 🟡 | 🟡 |
| 第三方录屏可捕获实测 | ⬜ | ⬜ |
| 遥测 | ⬜ | ⬜ |
