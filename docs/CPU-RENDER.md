# CPU 光栅后端（egui + softbuffer 路线）

> 目标：保留现有 egui UI（一份跨平台代码），把绘制从 OpenGL 换成 CPU 光栅，
> 内存压到 GDI 量级，同时不引入两套 UI。

## 已完成（本分支）

- 新 crate `padada-render`：
  - `texture.rs`：egui 纹理的 CPU 副本（整图/局部更新/释放）；
  - `raster.rs`：`ClippedPrimitive` → RGBA 缓冲。重心坐标插值 + 双线性采样 +
    premultiplied alpha 混合；纯色三角形走扫描线整段填充（背景/卡片占大多数像素）。
  - 2 个单测：纯色填充、裁剪矩形。
- `examples/page.rs`：用 egui 画一页「12 项侧栏 + 3 张卡 + 中文标签 + 开关」，
  交给 CPU 光栅器输出 3072×1920 位图。

![CPU 光栅示例页](cpu-render-page.png)

## 实测（Windows 11 / Intel Arc / 3072×1920 @200% / release）

| 指标 | CPU 光栅（本分支） | egui + OpenGL（padada 现状） |
|---|---|---|
| UI + tessellate | 0.1–0.3 ms | 同量级 |
| 4K 整帧光栅 | **13–15 ms**（≈70 fps） | 由 GPU 完成 |
| 私有内存 | **66 MiB** | 130 MiB |
| 工作集 | **71 MB** | 233 MB |

同一页、同一字体、同一分辨率；CPU 版没有 OpenGL 上下文，工作集少 160MB。

## 还没做（按顺序）

1. **替换 eframe**：用 `winit` + `egui-winit` + `softbuffer` 写一个 shell：
   - 窗口创建/尺寸/位置/置顶/无边框（现在是 `ViewportCommand`）；
   - 每帧：`ctx.run_ui` → 应用 `textures_delta` → tessellate → `padada-render` → softbuffer present；
   - 输入/DPI/IME/剪贴板交给 egui-winit。
2. **多视口**：贴图窗口用的是 `show_viewport_deferred`，自定义 shell 要为每个
   `ViewportId` 建 winit 窗口 + softbuffer surface + 输入路由；这是最大的一块隐藏工作。
3. **纹理回收**：历史缩略图、冻结帧、预览图要在不再显示时释放（CPU 副本也占内存）。
4. **脏矩形/局部重绘**：整帧 13–15ms 对静态界面够用；拖框/输入法连续重绘要 30fps 以上，
   需要按 `clip_rect` 或变化区域只重画一部分。
5. **像素级回归**：与 OpenGL 截图逐像素比对，确认 gamma/AA 差异在容差内；
   现有 `ui_check.py` 的锚点全部复跑。

## 风险

- 多视口（贴图）是 eframe 已经做好的部分，自研 shell 要补；
- CPU 光栅在 4K 全屏拖拽时是 13–15ms/帧，低于 60fps，需脏矩形优化；
- IME/输入法在 egui-winit 里与 eframe 行为可能有差异，需要真机验收。

![CPU 外壳窗口](cpu-shell-window.png)

## 已完成（第二步）：winit + softbuffer 外壳

`crates/padada-shell`：

- `run(app)`：winit 0.30 事件循环 + `egui-winit` 输入/DPI/剪贴板/IME + `softbuffer` 呈现；
- 每帧：`take_egui_input` → `ctx.run_ui` → 应用 `textures_delta` → tessellate → `padada-render` → 写 softbuffer；
- 已接的窗口指令：标题、InnerSize、OuterPosition、WindowLevel（置顶/普通）、Decorations、
  Resizable、ContentProtected、Focus、Close；
- 重绘调度：用 root viewport 的 `repaint_delay` 排 `ControlFlow::WaitUntil`，零延迟则立即 request_redraw。

演示 `examples/window.rs`：1180×680 窗口，侧栏 + 3 张卡 + 中文 + 一个可点击按钮
（悬停变亮、点击变绿并换字），验证输入闭环。

实测（release，2360×1360 物理像素）：

| 指标 | 数值 |
|---|---|
| 私有内存 | 48 MiB |
| 工作集 | 60 MB |
| 整帧光栅 | 10–17 ms（约 60–100 fps） |

仍待完成：

1. 把 `padada-app` 从 eframe 切到 `padada-shell`（main + App trait + 启动参数）；
2. 多视口：贴图窗口 `show_viewport_deferred` 需要为每个 ViewportId 建窗口/surface；
3. 纹理回收、脏矩形、与 GL 版逐像素回归。