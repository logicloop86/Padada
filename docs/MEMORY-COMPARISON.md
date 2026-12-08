# Flameshot 技术栈与内存对比

> 测量环境：Windows 11 · Intel Arc 核显 · 3072×1920 @200% · 均为 release 构建。
> padada = 本仓库 master；Flameshot = 官方 v15.0.0 win64 便携包。

![内存对比](memory-comparison.png)

## 1. 结论先说

| 状态 | padada（Rust + egui） | Flameshot 15（C++ + Qt6） |
|---|---|---|
| 待机（冷启动） | 65 MiB 私有 / 77 MB 工作集 | **16 MiB / 61 MB**（托盘进程） |
| 待机（截过一张后） | 140 MiB / 177 MB | 16 MiB / 61 MB（截图进程已退出） |
| 截图界面（框选/编辑） | 146 MiB / 250 MB | 56 MiB / 89 MB（另起的进程） |

- **Flameshot 也不是 10~15MB**：托盘进程私有内存 16MiB，但工作集有 61MB；截图界面另起进程 56/89，关掉就释放。
- Flameshot 的优势来自**架构**：常驻的只是 Qt 托盘壳，截图 UI 是按需进程；不是“Qt 比 egui 省”。
- padada 单进程把所有东西都留着：egui/OpenGL 上下文（空窗口就要 61MiB 私有）、4K 冻结帧、预览纹理、驱动缓存。
- padada 截过一张后从 65 涨到 140：我们自己持有的冻结帧/预览已释放，剩下是 GL 驱动与分配器不归还的部分（多轮循环会缓慢上涨，实测 141→152→155）。

## 2. Flameshot 用的是什么

| 项 | 内容 |
|---|---|
| 语言 | C++17 |
| GUI 框架 | Qt 6（>= 6.2.4），Widgets / Gui / Svg |
| 构建 | CMake >= 3.22，MSVC / GCC |
| 截图与绘制 | Qt 的屏幕抓取 + QPainter 自绘（选区、标注、工具栏） |
| 全局热键 | 内置 QHotkey（Qt 6 兼容分支） |
| 颜色选择器 | Qt-Color-Widgets（FetchContent 引入） |
| 托盘 | QSystemTrayIcon |
| Linux 集成 | DBus、KDE Frameworks（kguiaddons）可选 |
| 可选依赖 | OpenSSL / CA 证书（上传）、Qt Image Formats（webp/tiff 等） |
| Windows 打包 | MSI 安装包 + 55MB 便携 zip（内含 Qt 运行库） |

进程结构（本机实测）：

```
flameshot.exe            pid 3280   16 MiB / 61 MB   托盘常驻
  └─ flameshot.exe gui   pid 29816  56 MiB / 89 MB   截图界面，退出即释放
```

## 3. 测量方法

- 用 `Start-Process` 启动，静置 2 s 后读 `PrivateMemorySize64` / `WorkingSet64`（对应任务管理器的“提交大小”和“内存”）。
- Flameshot 托盘：等首次启动提示消失后取稳定值（首启瞬间会到 57/119，属初始化）。
- Flameshot 截图界面：托盘常驻的前提下执行 `flameshot.exe gui`，读新进程。
- padada：`--capture` 进框选态，再拖一个 1200×800 的选区进编辑器；“截过一张后”是 Esc 回隐藏态、再触发若干次重绘后的稳定值。
- 同一台机器、同一时段、同一显示缩放；两边都是各自官方 release 构建。

## 4. 差距从哪来

1. **框架地板不同**：空白 egui 窗口 = 61 MiB 私有 / 88 MB 工作集（本机实测）；Qt 托盘壳 = 16/61。OpenGL 上下文 + 显卡驱动是 padada 待机的大头。
2. **进程模型不同**：Flameshot 的截图界面是独立进程，关掉即归还；padada 把 4K 冻结帧、纹理、驱动缓存都留在常驻进程里。
3. **截图界面同框对比**：padada 146/250 vs Flameshot 56/89。padada 多出来的是：3072×1920 冻结帧的 CPU 副本 + 同尺寸 GPU 纹理 + 预览纹理（每份约 24MB），以及 egui 的纹理/绘制开销。
4. **回收差异**：padada 释放纹理后，Intel GL 驱动不会立刻把显存/提交归还；反复截图会看到缓慢上涨。Flameshot 用 Qt 的光栅绘制，进程退出时整块归还。

## 5. padada 还能怎么降

| 方案 | 预期 | 工作量 | 说明 |
|---|---|---|---|
| **拆进程**：轻量 agent（托盘+热键+剪贴板）+ 按需 egui UI | 待机 **5–10MB**，UI 期间 65–146MB | 3–5 天 | 与 Flameshot 同构，最接近“10~15MB 常驻”的目标 |
| 截图缓冲减半（冻结帧只留一份，或压缩存放） | 截图态 -24~48MB | 2–3 天 | 松手重裁要解码，有几十 ms 延迟 |
| 换 wgpu/DX12 后端 | 待机 40–50MB（需实测） | 1–2 天验证 | 驱动占用未必更低 |
| 原生 GDI 重写 UI | 20–30MB | 4–8 周 | 两套平台 UI，放弃 egui 体系 |
| 原生 Direct2D 重写 | 45–60MB | 4–8 周 | 实测没有内存优势 |

## 6. 一句话

Flameshot 的 16MiB 不是“Qt 天生省内存”，而是“常驻的东西少”；它的截图界面同样是 56MiB 量级。
padada 想接近这个数，改架构（拆进程）比换 UI 框架划算得多。

## 7. 拆分方案落地后的内存（预估）

![拆分后对比](memory-after-split.png)

常驻 agent 用真实代码量过：只跑「托盘 + 热键轮询 + 单实例」，不创建 eframe/GL 窗口，
**实测 3 MiB 私有 / 15 MB 工作集**（release；含托盘线程，控制台宿主另算）。

| 状态（进程树合计） | Flameshot 15 | padada 现状 | padada 拆分后 |
|---|---|---|---|
| 待机（冷启动） | 16 / 61 | 65 / 77 | **3 / 15** |
| 待机（截过一张后） | 16 / 61 | 140 / 177 | **3 / 15** |
| 截图界面 | 72 / 150 | 146 / 250 | 149 / 265（估） |

说明：
- 拆分只改「待机」：截图时仍然是那个 egui 进程，UI 开销不变；合计比现状多一个 agent（3/15）。
- 截图界面一栏里 padada 拆分后是「agent + 现有 egui 进程」的相加，UI 部分沿用 146/250 的实测值，标 * 的是估算。
- 好处是**用完即退**：UI 进程退出后，GL 驱动与 4K 缓冲整块归还，常驻回到 3/15；现状是截过一张后停在 140/177。
- 与 Flameshot 的 16/61 相比，Rust agent 的常驻更小（3/15）。

代价：每次唤起多一次进程创建（本机冷启动 UI 约 0.4–0.8s，热启动更快），需要把托盘、热键、剪贴板监听、单实例都挪进 agent，UI 改成「带参数启动 + 退出即结束」。
