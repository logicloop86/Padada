# 拍嗒 padada 0.2.4（Windows x64 / macOS Universal）

0.2.4 恢复外观主题切换（默认深色），并让关于页的数据目录可以安全迁移。

## 下载

- Windows 10/11 x64：`padada-0.2.4-win64.zip`，解压后运行 `padada.exe`。
- macOS 13+：`padada-0.2.4-macos-universal.dmg` / `.zip`，Intel 与 Apple Silicon 原生运行。

## 本版新增

- **外观主题切换**：恢复「深色 / 浅色 / 跟随系统」，默认深色；浅色皮肤沿用 CapCap
  轻量化换肤后的雾白单层表面，不是旧版重阴影样式。实时切换并持久化；0.2.3 已被迁移为
  深色的用户不会被再次改写，可手动切回。
- **数据目录可更改**：关于页「数据目录」右侧新增「更改目录…」。选择新目录后，现有
  `settings.json`、`theme.json` 与 `history/` 会安全复制过去（目标已有同名文件不覆盖），
  全部成功才写入 `data-dir.txt`，重启后生效。取消、复制失败或配置写入失败都会回滚，
  当前目录和原始数据保持不变。路径行仍然只读显示 + 点击打开文件夹。
- 保留 0.2.3 的边缘/拖拽光标、画笔镜像翻转、拖动对齐参考线，以及 0.2.2 的 CapCap
  轻量换肤、后台更新与 Universal 自动更新。

## 系统要求

- Windows 10/11 x64；无需 VC++ 运行库，默认数据目录 `%LOCALAPPDATA%\padada`。
- macOS 13+ Intel 或 Apple Silicon（Universal）。

## 已知限制

- Windows 包未签名，首次运行可能出现 SmartScreen 提示。
- macOS 包为 ad-hoc 签名；公开分发仍需 Developer ID + `notarytool`（见 `docs/MACOS-SIGNING.md`）。
- 自动更新替换期间断电/强杀不会自动回滚；需从临时备份手动恢复。
- 数据目录迁移当前同步执行：历史记录很大时，设置窗口会短暂停止响应（尚未做进度条）。

## 校验

- Windows `padada-0.2.4-win64.zip`：`453DB1B6242D42F27244A1453BB1DCFA7C37A119CB1B03DC8B67532E57737FC0`（7,279,888 bytes）
- macOS `padada-0.2.4-macos-universal.dmg`：`AC0B2E207517C2F4B7EBAB00F5C25EE3DB0B360EBA69D0311EA6EE109506844A`（12,208,965 bytes）
- macOS `padada-0.2.4-macos-universal.zip`：`F9DC324D6F29BCF7A5359DA43B60D5AAED4FE5E37380EB4E38BF46E686DF0CD5`（11,297,755 bytes）
- `updates/latest.json` 已 ed25519 签名，`verify_update` 通过。
