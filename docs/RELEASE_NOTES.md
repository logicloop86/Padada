# 拍嗒 padada 0.2.3（Windows x64 / macOS Universal）

0.2.3 固定全软件深色外观，并补上三个编辑器交互：边缘/拖拽光标、画笔镜像翻转、
拖动对齐参考线。

## 下载

- Windows 10/11 x64：`padada-0.2.3-win64.zip`，解压后运行 `padada.exe`。
- macOS 13+：`padada-0.2.3-macos-universal.dmg` / `.zip`，Intel 与 Apple Silicon 原生运行。

## 本版新增

- **固定深色**：默认与唯一主题为深色；设置中移除「浅色/跟随系统」，旧配置 Light/System
  一次性、幂等迁移到 Dark，其它设置保留。所有页面、编辑器、Toast、弹窗、菜单只使用深色 token。
- **边缘/拖拽光标**：框选与标注边缘、手柄、拖拽移动显示对应光标；命中与绘制共用同一份几何。
- **画笔镜像翻转**：画笔/荧光笔缩放到越过对边时按锚点镜像，支持跨轴翻转。
- **对齐参考线**：Select 工具拖动标注时显示与其它标注/画布中线的对齐提示（只提示不吸附）。
- 保留 0.2.2 的 CapCap 轻量换肤、15 类组件、后台更新与 Universal 自动更新。

## 系统要求

- Windows 10/11 x64；无需 VC++ 运行库，数据目录 `%LOCALAPPDATA%\padada`。
- macOS 13+ Intel 或 Apple Silicon（Universal）。

## 已知限制

- Windows 包未签名，首次运行可能出现 SmartScreen 提示。
- macOS 包为 ad-hoc 签名；公开分发仍需 Developer ID + `notarytool`（见 `docs/MACOS-SIGNING.md`）。
- 自动更新替换期间断电/强杀不会自动回滚；需从临时备份手动恢复。
- 边缘光标/笔刷翻转/对齐参考线的 GUI 深浅截图因提权实例占用单实例锁未补，代码/单测/静态检查已覆盖；不阻塞发布。

## 校验

- Windows `padada-0.2.3-win64.zip`：`1AF08C28A687F574FF986C46F6EBEBA4A43554485A72EB7098A4A8C20C3B1C4E`（7,258,669 bytes）
- macOS `padada-0.2.3-macos-universal.dmg`：`0760588D09EEECB70E12722A9998559E7FF22BDA387AD0AA3E6A6979B54DBD5B`（12,173,415 bytes）
- macOS `padada-0.2.3-macos-universal.zip`：`4DA968F424AB01E16E99960CEC49618C525201AC75D637F25D7229808A791573`（11,262,178 bytes）
- `updates/latest.json` 已 ed25519 签名，`verify_update` 通过。
