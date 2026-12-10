# NEXT（自动交接队列）

> 新会话读这个文件，按顺序做，不再要求确认。

## 1. ✅ Windows 原生窗口枚举（2026-12-10 完成）

- `crates/padada-platform/src/win/window.rs`：`EnumWindows` + 可见/未最小化/未 Cloaked/非本进程/非桌面外壳过滤；
  矩形取 `DWMWA_EXTENDED_FRAME_BOUNDS`；按 `GetDpiForWindow/96` 折逻辑点；排序用 `GetTopWindow` + `GW_HWNDNEXT` 的真 z 序。
- 真机验收：Chrome / 资源管理器 / 系统设置三窗口矩形与独立 ctypes 枚举逐条一致，悬停高亮逐边差 ≤2px。

## 2. ✅ 旋转后的矩形/椭圆虚线（2026-12-10 完成）

- 预览旋转分支补 `paint_dashed`，与导出对齐；`editor/annotation.rs` 2 条测试用 `Context::run_pass` 取回 `Shape` 断言。

## 3. ✅ Windows 抓屏换 DXGI 桌面复制（2026-12-10 完成）

- `crates/padada-platform/src/win/screen.rs`：桌面复制实现，GDI 回退；单屏 4K 热路径 **66.7ms → 8.9ms**（release 实测）。
- **默认关**：桌面复制常驻 D3D11 设备，实测 +49MB（113.5 → 162.4），drop 退不掉。默认 GDI，`PADADA_FAST_CAPTURE=1` 显式启用。
- 关键坑都已写进代码注释：黑帧（新建复制对象交付纯黑 → 判黑回退 + 预热时消化）、设备/复制对象缓存、
  预热不持锁（第一版持锁导致用户抓屏等 199ms）、失败 3 次后静默回退。
- 内存：staging + 复制会话按会话缓存，`go_hidden → trim_working_set → flush_cache` 释放；
  实测 RSS 设置窗 87.8MB / 单屏框选 166.4MB / 回隐藏 28.5MB。
- 详见 `docs/FEATURES.md` 2026-12-10 的记录。

## 4. macOS 抓屏走 ScreenCaptureKit（未开始）

- 目标：与 Windows 侧同构 —— `macos/screen.rs` 实现 `ScreenBackend`，复用 `portable::screen::capture_monitor_grab`
  做快照组装，`assembly::screen_backend()` 加一个分支。
- 前提：本机无 macOS 环境，需要一台能跑 ScreenCaptureKit 的机器做验收（4K、单屏、Retina 1x/2x 各一次）。
- 注意：macOS 抓屏需要屏幕录制授权，首次会返回 PermissionDenied，UI 已有引导路径。

## 已验证基线

- 4K 编辑 122MB、隐藏 27MB、待机 CPU 0.4%、绘制单帧 4–6ms；
- 直线平头、矩形尖角、椭圆预览/快速画、延迟烘焙、撤销 Arc 化、冻结帧共享；
- Windows 窗口枚举（3072×1920 @200%）：Chrome `110.5,53.5 1281×820.5`、资源管理器 `5.5,0 925.5×545.5`、
  系统设置 `164,105 1026×801.5`，与独立枚举逐条一致，悬停高亮差 ≤2px；
- Windows 抓屏（3072×1920 @200%，release）：GDI 66.7ms → DXGI **8.9ms**（热路径，预热后按快捷键）；
  `--capture` 冷启动走"黑帧 → GDI 回退"仍正确；RSS 设置窗 87.8MB、框选态 166.4MB、回隐藏 28.5MB。
