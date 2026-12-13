# 拍嗒 padada 0.2.1（Windows x64 / macOS Universal）

0.2.1 在 0.2.0 的跨境/电商工作流和 UI 人体工学基础上，补齐 macOS Universal 包与
长截图/批量上传体验。

## 下载

- Windows 10/11 x64：`padada-0.2.1-win64.zip`，解压后运行 `padada.exe`。
- macOS 13+：`padada-0.2.1-macos-universal.dmg` / `.zip`，同一包原生支持 Intel 与
  Apple Silicon（Universal，无需 Rosetta）。

## 本版新增

- macOS Universal：x86_64 + arm64 双架构合并，CI 用 lipo 验证；Intel 与 Apple Silicon
  原生运行。
- 长截图：三步向导（选区域→自动滚动→完成）；固定页头/页脚自动检测去重，失败回退
  原有拼接。
- 图床：历史批量上传队列（逐项状态/失败重试）、链接管理（复制 Markdown/URL、打开、
  删除记录）；批量失败不丢本地历史。
- 保留 0.2.0 的跨境/电商入口、一键敏感打码、店铺水印、A|B 对比、翻译贴回、
  历史批量导出与 UI 人体工学修复。

## 系统要求

- Windows 10/11 x64；无需 VC++ 运行库，数据目录 `%LOCALAPPDATA%\padada`。
- macOS 13+ Intel 或 Apple Silicon；Universal 包原生运行。

## 已知限制

- Windows 包未签名，首次运行可能出现 SmartScreen 提示。
- macOS 包当前为 ad-hoc 签名；公开分发仍需 Apple Developer ID + `notarytool` 公证
  （方案见 `docs/MACOS-SIGNING.md`，需 Apple 账号）。
- 自动更新替换期间若断电/被强杀，不会自动回滚；需从临时备份手动恢复旧 `.app`。
- 固定页头去重为启发式（相似度/30% 上限），特殊页面可能回退普通拼接。
- 托盘图标可能被 Windows 收进「^」溢出区，可拖出固定。

## 校验

- Windows `padada-0.2.1-win64.zip`：
  `6531794BADE461B44154172D9F345001B421E4188550BCA1F6818671BFE792FC`
  （7,200,310 bytes）
- macOS `padada-0.2.1-macos-universal.dmg`：
  `59DF7AEA8FBA716F36FC4BD3531720651754A52A54C7E011181044D6048CF6B7`
  （12,100,237 bytes）
- macOS `padada-0.2.1-macos-universal.zip`：
  `05CE0B1E2DE35DB1F5D676EB9E5BA026E2050D44549CBCAD59E9A43EEA9766CE`
  （11,198,196 bytes）
- `updates/latest.json` 为 ed25519 签名，双 asset 按 key 排序，`verify_update` 通过。
