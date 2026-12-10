# NEXT（自动交接队列）

> 新会话读这个文件，按顺序做，不再要求确认。

## 1. Windows 原生窗口枚举（Chrome/Explorer/设置识别不到）
- 新增 `crates/padada-platform/src/win/window.rs`：
  - `EnumWindows` 遍历；`IsWindowVisible` + `DWMWA_CLOAKED==0` + `!IsIconic` 过滤；
  - `GetWindowThreadProcessId != 当前进程`；
  - `GetWindowRect`（物理像素）÷ `GetDpiForWindow/96` → 逻辑点；
  - 标题 `GetWindowTextW`，app 名取进程 exe；
- `win/mod.rs` 导出；`assembly::list_top_windows` 在 Windows 用原生实现，macOS 保持 `portable`；
- 验证：`cargo check --workspace`；真机悬停 Chrome/Explorer/设置窗口吸附准确；回归“单击选窗口 → 画 30 个形状”。

## 2. 旋转后的矩形/椭圆虚线
- 旋转分支目前按实线画；`dashed_segments` 与旋转后的点结合即可。

## 3. 抓屏/预览零拷贝（低配重点）
- Windows：DXGI Desktop Duplication；macOS：ScreenCaptureKit；
- 按铁律五：`api` trait → `portable`/`win`/`macos` → `assembly` 选实现；
- 目标：4K 抓屏 30–60ms → 几毫秒；编辑态 122MB → 60–80MB。

## 已验证基线
- 4K 编辑 122MB、隐藏 27MB、待机 CPU 0.4%、绘制单帧 4–6ms；
- 直线平头、矩形尖角、椭圆预览/快速画、延迟烘焙、撤销 Arc 化、冻结帧共享。
