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

## 已完成（第三步）：padada 本体切到 CPU 外壳

`padada-app` 不再依赖 eframe：

- `main` 用 `padada_shell::run_with` 起步，窗口尺寸/位置/装饰/置顶全部走 `WindowOptions`；
- `App` 实现 `padada_shell::App`（`ui(ui)` + `clear_color` + 可选 `setup`）；
- eframe 的 `CreationContext` 换成 `egui::Context`，图片选择器暂时不设父窗口；
- 贴图（deferred viewport）在外壳支持多窗口前先降级为提示，避免点了没反应。

![设置窗](cpu-app-settings.png)

![框选/编辑](cpu-app-capture.png)

实测（release，1520×1120 设置窗）：

| 状态 | 私有内存 | 工作集 | 整帧光栅 |
|---|---|---|---|
| 设置（通用页） | 19 MiB | 35 MB | 17–24 ms |
| 框选/编辑（4K 冻结帧） | 99 MiB | 118 MB | 25–40 ms（估） |

对比 OpenGL 版：设置 65/77、框选 130/233。

### 已知差异（待办）

1. 贴图窗口未接：`pin_image` 暂时提示「暂未接入 CPU 外壳」。
2. 图片选择对话框无父窗口，全屏置顶编辑器下可能被压住。
3. 从后台进程启动时 Windows 不允许抢前台，窗口可能出现在别的窗口后面；
   由用户双击/热键触发时正常。
4. 任务栏隐藏（skip_taskbar）未接，隐藏态可能占一个任务栏位。
5. 多视口（贴图）与脏矩形重绘仍是下一步。

## 已完成（第四步）：脏矩形 + 图片直拷

- `padada-render::Renderer`：跨帧缓存每个图元的签名（顶点/uv/颜色/索引/裁剪）与像素包围盒；
  只重画变化的矩形，并保证「脏矩形结果 == 整帧结果」（单测逐像素比对）。
- 纹理增量按 **纹理 id** 标脏：缩放镜的小图更新只重画它自己，不再整帧重画。
- 1:1 轴对齐图片四边形走**按行直拷**（冻结帧、预览图），不再逐像素双线性采样。
- 全画面没变时直接复用上一帧，raster ≈ 0.2ms。

实测（release，4K）：

| 场景 | 改前 | 改后 |
|---|---|---|
| 框选整帧光栅 | 170–197 ms | **18–42 ms** |
| 设置页点一下开关（脏矩形） | 14 ms（整帧） | **2 ms** |
| 画面无变化的一帧 | — | **0.2 ms** |

### 框选拖动也吃上脏矩形了

遮罩原来把「选区外变暗」画成上下左右四条大矩形，选区一变，四条矩形的包围盒就是整屏。
改成**整屏压暗 + 选区原图提亮**后，变化的图元只剩选区附近：

| 场景 | 改前 | 改后 |
|---|---|---|
| 拖动选区（4K） | 整帧 170–197 ms | **6–8 ms**（脏区 1.5–2.0M px） |
| 新建/变化过大时整帧 | 18–32 ms | 18–32 ms |

并给 1:1 图片加了带裁剪的直拷（选区提亮、预览图都走它），单测逐像素校验裁剪映射。

## 多视口外壳（基础设施完成，贴图入口暂关）

- `padada-shell` 现在支持 egui deferred viewport：按 `ViewportId` 建原生窗口、softbuffer surface、
  egui-winit State；纹理表全进程共享（字体图集只上传一次，子窗口不会再画出黑块）。
- 窗口指令按 viewport 路由：Title / InnerSize / OuterPosition / WindowLevel / Decorations /
  Resizable / ContentProtected / Focus / StartDrag / Close。
- 必须 `ctx.set_embed_viewports(false)`，否则 egui 会把子视口嵌进父窗口。
- 演示：`cargo run -p padada-shell --example window --release` 会弹一个 320×200 的 deferred 子窗，
  文字、按钮、关闭都正常（见 examples/window.rs）。

贴图（padada pin）已经能创建出 `padada-pin-N` 窗口并渲染，但窗口尺寸/DPI 反馈还不对
（实测 513×79，应约 560×400），所以 `multi_viewport_supported()` 暂为 `false`，
钉图仍是“暂未接入”提示。尺寸修好后把该常量改回 true 即可。

## u32 帧缓冲与按行并行（4K）

- 渲染目标从 `Vec<Color32>` 改成 `Vec<u32>`（0x00RRGGBB，窗口不透明）：
  present 不再逐像素转换，直接 `copy_from_slice` 进 softbuffer。
- 光栅按行分带并行（最多 8 带；脏区 ≥40 万 px 也分带），每带按顺序重放图元，
  像素互不重叠，结果与单线程一致（有单测）。
- 4K（3072×1920）实测：

| 场景 | 改前 | 改后 |
|---|---|---|
| 整帧光栅 | 26–33 ms | **5–13 ms** |
| 脏区拖动光栅（150–210 万 px） | 6–8 ms | **2.1–2.7 ms** |
| present（脏帧） | 6–8 ms | **4 ms** |
| present（画面没变） | 7–14 ms | **0** |
| 拖动一帧合计 | 14–16 ms | **约 6–7 ms（~150fps）** |
