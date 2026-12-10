# NEXT（自动交接队列）

> 新会话读这个文件，按顺序做，不再要求确认。

## 当前状态（2026-12-10 17:05，master @ ee1502a 之后）

- 已修复：抓屏 DXGI（默认关，`PADADA_FAST_CAPTURE=1`）、窗口枚举原生实现、空闲事件化、拖拽局部重画、
  折线 miter limit（拐角不超半宽）、画笔平头与导出一致、**热键 Raw Input 改挂顶层隐藏窗**（`ee1502a`）。
- 本地部署：`dist/padada-0.1.0-win64/padada.exe`（不打 zip）。

## 1. 预览改真 round join + round cap（进行中，下一步）

- 现状：预览是"倒角 + 平头"，导出是 `Round` join（`export/shapes.rs::stroke_of`），两者在拐角/端头仍差一点。
- 做法：`ui/widgets/stroke.rs` 的 ribbon 在每个拐点外侧插半径=半宽的圆弧点、两端各加半圆扇面；
  相邻截面共用顶点，半透明笔刷不会叠深。
- 验收：新增"预览 vs 导出"对比测试（90°/30° 拐角 + 圆头端点），ink 包围盒差 >1.5px 即失败。

## 2. 编辑态内存 170MB → ~120MB

- 非整屏选区时 `frozen`(23.6MB) 与 `frozen_tex`(23.6MB) 都留着，其实文档已持有底图；
  `frozen` 只在取色/放大镜需要。按"文档已持有底图"释放冻结纹理（整屏分支已有先例）。

## 3. 整行 SIMD 打包铺屏（首帧 20–35ms → 5–8ms）

- `padada-render/src/raster.rs:393` 的不透明分支逐像素 `pack`；改 16 字节块字节置换（同 `win/screen.rs::swap_bgra_word`）。
- 先写基准：同一张 4K 纹理，旧循环 vs 新循环各 100 次。

## 4. `debug_log` 门控

- `app/window.rs:54`（fill_screen）、`app/edit/mod.rs:714`（set_tool）仍无条件写盘；
  改成只在 `PADADA_DEBUG_CAPTURE` 下写。

## 5. 吸附改 `WindowFromPoint`

- 抓屏时全量 `EnumWindows`（每窗口 DWM×2 + OpenProcess + z 序）→ 改为按下时查指针下那一个窗口；
  需给 `WindowBackend` 加点查询方法（Windows 原生、macOS 回退列表扫描）。

## 已验证基线

- 空闲隐藏 5.9MB / 0.156% CPU；设置窗 38MB；框选 135MB；编辑 170MB（4K@200%，release）。
- 抓屏 GDI 66.7ms；`PADADA_FAST_CAPTURE=1` 时 DXGI 8.9–11.3ms（+49MB）。
- 窗口枚举、单测（176 条）、`cargo check --workspace` 0 warning。
