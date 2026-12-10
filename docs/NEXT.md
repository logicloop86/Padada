# NEXT（自动交接队列）

> 新会话读这个文件，按顺序做，不再要求确认。

## 1. ✅ Windows 原生窗口枚举（2026-12-10 完成）

- 落地 `crates/padada-platform/src/win/window.rs`：`EnumWindows` + `IsWindowVisible` / `IsIconic` /
  `DWMWA_CLOAKED` / 本进程 PID / 桌面外壳类名过滤；矩形取 `DWMWA_EXTENDED_FRAME_BOUNDS`；
  按 `GetDpiForWindow / 96` 折逻辑点；排序用 `GetTopWindow` + `GW_HWNDNEXT` 的**真实 z 序**。
- `assembly::window_backend()` 选实现，macOS / Linux 继续 `portable::window`（xcap）。
- 真机验收：Chrome / 资源管理器 / 系统设置三个窗口的矩形与独立 ctypes 枚举逐条一致，
  悬停高亮框逐边差 ≤2px；单击选窗口选中 z 序最前那个。详见 `docs/FEATURES.md` #8 与推进记录。
- 未做：应用名对 UWP 显示的是宿主进程 `ApplicationFrameHost`（界面只显示标题，暂不影响观感）。

## 2. ✅ 旋转后的矩形/椭圆虚线（2026-12-10 完成）

- 预览旋转分支（Rect / Ellipse）补上 `paint_dashed`，与导出对齐；椭圆虚线采样 48→64。
- 验收：`editor/annotation.rs` 2 条测试用 `Context::run_pass` 取回 `Shape` 断言
  「实线 1 个闭合路径 / 虚线 >30 段 / 端点落在旋转后的边上（≤1.5px）」；
  反向改回实线时测试会红（已验证）。

## 3. 抓屏/预览零拷贝（低配重点）

- Windows：DXGI Desktop Duplication；macOS：ScreenCaptureKit；
- 按铁律五：`api` trait → `portable`/`win`/`macos` → `assembly` 选实现；
- 目标：4K 抓屏 30–60ms → 几毫秒；编辑态 122MB → 60–80MB。

## 已验证基线

- 4K 编辑 122MB、隐藏 27MB、待机 CPU 0.4%、绘制单帧 4–6ms；
- 直线平头、矩形尖角、椭圆预览/快速画、延迟烘焙、撤销 Arc 化、冻结帧共享；
- Windows 窗口枚举（3072×1920 @200%）：Chrome `110.5,53.5 1281×820.5`、资源管理器
  `5.5,0 925.5×545.5`、系统设置 `164,105 1026×801.5`，与独立枚举逐条一致，悬停高亮差 ≤2px。
