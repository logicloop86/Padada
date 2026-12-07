# padada（macOS）复刻为 Windows 产品的完整方案

> 分析对象：https://github.com/realskyrin/padada
> 版本基线：v1.7.27（2026-11-24），781 commits，1.1k stars，MIT License，Universal DMG 约 8.6 MB
> 本文档目标：给出「功能全景 → 架构 → 技术选型 → 平台映射 → 难点对策 → 里程碑」的可执行复刻方案

---

## 一、项目事实

| 项目 | 事实 |
|---|---|
| 形态 | 常驻菜单栏的 agent app，不占 Dock，纯 AppKit 原生，零第三方依赖、零遥测、零订阅 |
| 系统要求 | macOS 14+，Universal（Apple Silicon + Intel） |
| 技术栈 | Swift + AppKit + ScreenCaptureKit + Apple Vision + Carbon 热键 |
| 许可 | MIT（可参考实现思路、可直接移植算法与数据结构） |
| 源码分层 | `App/`、`Capture/`、`Editor/`、`Trigger/`、`UI/`、`Settings/`、`Upload/`、`ImageMerge/`、`Translation/`、`Agent/`、`Utilities/` |
| 附带产物 | `padada-share-extension`（系统分享扩展）、`padada-agent-tools`（给 AI 编码代理用的 Skill + 无界面 CLI） |

核心交互只有一条主线：**双击触发键 → 选区域/点窗口 → 浮动工具栏标注 → 回车复制或直接上传**，其余能力都是挂在这条主线上的旁支。

---

## 二、功能全景清单

### A. 触发与启动

1. 双击 `⌘ Command` 触发截图（默认）；切换 app 后取消本次双击判定
2. 自定义全局快捷键录制（Carbon RegisterEventHotKey 体系）
3. 菜单栏图标点击进入截图，图标可隐藏
4. 开机自动启动（静默启动，不弹窗）
5. 全屏截图独立快捷键与菜单项
6. 权限引导流程（辅助功能、屏幕录制、Finder 自动化），启动前做权限门禁

### B. 捕捉

7. 拖拽任意区域截图，选区像素级精准，支持移动整个选区、8 向手柄调整
8. 窗口悬停识别 + 单击贴合窗口边界（含自动识别窗口层级、菜单/弹窗可作为捕捉目标）
9. 多显示器全覆盖，每块屏一套遮罩，按 Retina 物理分辨率输出
10. 窗口截图保留真实圆角与 DWM 投影，透明窗口取真实 alpha
11. 锁定固定宽高比选区
12. 冻结帧背景（截图瞬间画面静止，便于精确框选）
13. 放大镜：空闲态实时预览 + 选区内跟随镜头，可配倍率、坐标模式、准星样式
14. 外部录屏兼容（遮罩与编辑器默认可被第三方录屏软件捕获）
15. 从剪贴板取图作为编辑源

### C. 编辑与标注

16. 工具集：矩形、椭圆、圆角矩形、直线、箭头、画笔、高亮笔、马赛克、高斯模糊、聚光灯、序号圆点、文字、放大镜贴片、橡皮擦、Emoji/图片插入
17. 标注可二次编辑：拖动、缩放、旋转、弯曲箭头与序号引线、双击改文字、删除
18. 样式控制：颜色、线宽（1-16）、填充开关、字号 10-100pt、字体选择、文字描边
19. 交互细节：Shift 等比/端点吸附、方向键微移、标注多选与框选、标注复制粘贴、悬停高亮、绘制光标常驻
20. 撤销/重做（含拖拽合并、序号计数器重置）
21. 手绘风格笔触渲染（手绘矩形/形状）
22. 图片级旋转与裁剪
23. 浮动工具栏贴合选区边缘自动摆放，可拖拽自定义布局（ToolbarLayout + 拖拽网格）
24. 编辑器动作快捷键可自定义（保留助记键默认值）
25. 编辑器内切换历史截图，保留当前编辑草稿
26. 编辑暂停/恢复流程（切走再回来不丢状态）
27. 双击确认、Enter 复制、Esc 取消、Cmd+W 关闭设置

### D. 长截图

28. 选区内滚动、实时预览拼接结果，拼完继续在同一个编辑器里改
29. 自动滚动（步长约选区高度的 15%）与手动滚动两种模式
30. 基于重叠匹配的拼接（ScrollSnap 改编）：只用重叠带做匹配，失败可回退到可靠帧
31. 回滚时保留已捕获内容，被回滚覆盖的区域不重复叠加
32. 排除滚动条、粘性头部、视频区域干扰；处理页面底部过卷、滚动抖动与提前停止
33. 按区域采集分辨率输出（不走降级分辨率）

### E. 输出、整合与悬浮

34. 复制到剪贴板：PNG + TIFF，保留原始画质；可关闭「复制成功」提示
35. 保存为 PNG，可选「每次询问路径」或「直接存到统一目录」并在 Finder 中显示
36. 文件名规则可配置（变量占位符插入）
37. 截图质量压缩设置（有损压缩档位）
38. 美化：圆角、柔和阴影、渐变背景、桌面壁纸背景（亮度可调）、透明背景、可调内边距、阴影与窗口截图对齐、渐变预设与最近使用提升
39. 钉图：把结果置顶悬浮，等比缩放、图内悬停工具栏、复制、跨应用拖出图片、跨桌面显示、多图同时钉、双击关闭
40. 快速钉图独立快捷键与捕捉动作
41. 取色器：全屏取色、复制 `#RRGGBB`、写入历史、色板持久化
42. 图片合并（多图拼接为一张，缩略图拖拽排序、自动滚动、设置持久化）
43. 截屏录制：区域录屏、系统声音 + 麦克风混录、GIF 编码与真实时长处理、统一保存流程
44. 文本二维码：把文本/剪贴板内容生成二维码浮窗；编辑器内二维码识别
45. 历史截图可再次进入编辑器（复用而非重截）

### F. 文本能力

46. OCR 文字识别（Apple Vision 本机），OCR 结果可编辑、可复制、悬浮钉住
47. OCR Provider 可配置（可换云端/自建）
48. 截图翻译：识别后整段翻译，词典模式，译文方向与目标语言本地化
49. 翻译 Provider：Apple Translation（macOS 15+ 端上）、DeepL、DeepLX（自建免 key）、OpenAI 兼容 API（含 DeepSeek）
50. 翻译面板钉图、流式输出、失败告警

### G. 分发、历史与系统集成

51. 历史面板：截图/录屏/取色/文本/剪贴板文件统一收录，分类筛选、搜索、星标收藏（收藏不被清理）、多选批量删除、预览、文本条目可编辑、键盘导航、快捷键指南、锁定
52. 历史缓存数量可配（5-100），保留策略与「复制后提升排序」
53. 图床上传：腾讯云 COS、七牛云 Kodo、阿里云 OSS、自定义 HTTP 图床；HMAC 签名、上传进度浮窗、公网链接与 Markdown 一键复制、密钥仅存本机
54. Finder 选中图片后按同一快捷键直接进编辑器（原文件不改）；无选中时可上传剪贴板文件
55. 8 种界面语言（简中/繁中/EN/JP/KR/FR/RU/VI）
56. 自动更新检查（静默检查 + 手动检查 + 更新提示）
57. 版本详情展示构建配置与 commit 元数据
58. 诊断日志（滚动拼接、OCR 问题排查）
59. Agent CLI（`padada agent capture/windows/annotate/run/validate/schema/displays`）：无界面截图、枚举窗口、按 JSON 规格渲染标注、输出 PNG + JSON 元数据，默认关闭需在设置里授权
60. Agent Skill：把上述 CLI 包装成给 AI 编码代理用的技能（视觉证据工作流）

---

## 三、架构总览

```
                    ┌──────────────────────────────────────────┐
   全局热键/双击 ──► │ Trigger 层：Raw Input 监听 + 热键注册     │
                    └───────────────┬──────────────────────────┘
                                    ▼
   ┌────────────────────────────────────────────────────────────────┐
   │ Capture 层                                                     │
   │  ScreenSource(冻结帧/实时)  WindowDetector  OverlayHost(每屏1个) │
   │  ScrollCapturer(AutoScroller + FrameMatcher + Stitcher)        │
   └───────────────┬────────────────────────────────────────────────┘
                   ▼
   ┌────────────────────────────────────────────────────────────────┐
   │ Document 层：ImageDocument + AnnotationModel + UndoStack       │
   └───────────────┬────────────────────────────────────────────────┘
                   ▼
   ┌────────────────────────────────────────────────────────────────┐
   │ Editor 层：Canvas 渲染 / 命中测试 / 手柄 / 工具栏 / 美化渲染     │
   └───────────────┬────────────────────────────────────────────────┘
                   ▼
   ┌────────────────────────────────────────────────────────────────┐
   │ Output 层：Encoder(PNG/JPEG) → Clipboard / File / PinWindow /   │
   │            History / Uploader(COS·KODO·OSS·Custom) / OCR / 翻译 │
   └────────────────────────────────────────────────────────────────┘

   横切：Settings(配置+密钥) · i18n · Diagnostics · Tray · Updater · Agent CLI
```

关键设计约束（照搬原著的原则，也是它「不臃肿」的原因）：

- **一层只管一件事**：Capture 只负责「拿到像素 + 拿到选区」，Editor 只负责「像素 + 标注 → 像素」，Output 只负责「像素 → 去向」。
- **标注是独立数据模型，不是画上去的位图**。所有工具都写 `Annotation` 对象，渲染是模型的投影，因此才能「放下之后还能拖、能转、能撤销」。
- **冻结帧优先**：进入编辑器永远是静止图，不是活的桌面，性能与可预测性都靠这一条。

---

## 四、技术选型

### 候选对比

| 维度 | A. C# / .NET 8 + WPF（推荐） | B. Rust + Tauri 2 | C. C++ / Win32 + Direct2D | D. C# + Avalonia |
|---|---|---|---|---|
| 全局钩子 / 多屏遮罩 / DWM 互操作 | 好（P/Invoke 成熟，社区样例多） | 中（需手写 win32 crate 绑定） | 最好 | 好（同样走 P/Invoke） |
| 矢量画布与命中测试 | 好（WPF 保留模式 + 几何命中） | 中（自研或 Skia） | 好但工作量大 | 好（Skia） |
| UI 精细度（工具栏/滑块/设置页） | 高，XAML 模板化快 | 低（Web 前端做浮动 HUD 不自然） | 高但慢 | 中高 |
| 打包体积 | 自包含约 60-90 MB，裁剪后 40 MB 级 | 10-20 MB | 5-15 MB | 50-70 MB |
| 开发效率 | 高 | 中 | 低 | 中高 |
| 后续跨平台 | 差 | 好 | 差 | 好 |
| 结论 | **主线选择** | 只在确定要 Mac/Linux 同源时选 | 追求极致体积/延迟时选 | 需要跨平台又要 C# 时选 |

### 推荐组合

- **运行时**：.NET 8/9（`net8.0-windows10.0.19041.0`，为了直接吃 WinRT 的 `Windows.Graphics.Capture`、`Windows.Media.Ocr`、`Windows.Media.Transcoding`）
- **UI 外壳**：WPF（无边框窗口 + 自绘标题栏 + 自定义控件库），`PerMonitorV2` DPI 感知
- **画布/像素重活**：SkiaSharp（`SKCanvasView` 或自绘 `D3DImage`）——马赛克、模糊、拼接、美化合成、GIF/视频帧处理都走它；文本用 DirectWrite（Skia 自带）或 WPF FormattedText
- **采集**：Windows.Graphics.Capture（Win10 1803+，窗口采集 `CreateForWindow`，屏幕采集 `CreateForMonitor` 需 1903+），旧系统回退 DXGI Desktop Duplication；单窗口兜底 `PrintWindow(PW_RENDERFULLCONTENT)`
- **图像编解码**：WIC（内置）/ SkiaSharp 编码；GIF 自研编码器（照原著的 GIFEncoder 思路上移植）
- **视频**：Media Foundation `SinkWriter` 出 MP4（H.264），WASAPI loopback 收系统声、WASAPI capture 收麦克风
- **OCR**：`Windows.Media.Ocr`（离线、随语言包，中英可用）；精度不够时挂 PaddleOCR/Tesseract 作为可切换 Provider（对齐原著的可配置 OCR Provider）
- **存储**：SQLite（`Microsoft.Data.Sqlite`）+ FTS5 做历史检索；缩略图独立目录；配置用 JSON + `%LocalAppData%`
- **密钥**：Windows Credential Manager（`CredWrite`）或 DPAPI `ProtectedData`，绝不明文落盘
- **托盘**：`Shell_NotifyIcon`（原生，无第三方库），支持「隐藏图标」模式
- **自启**：`HKCU\...\Run`（或计划任务，若需高权限）
- **打包/更新**：Velopack（或自研 appcast + 差量下载）；安装器 Inno Setup；**必须做代码签名**（见风险章）
- **测试**：xUnit 覆盖拼接/标注几何/文件名规则；UI 层用「截图回归」（固定素材 + 像素 diff）

明确不做：Electron（体积大、钩子与全屏遮罩延迟不可控）、WPF 默认的软件渲染路径做全屏遮罩（4K 多屏会掉帧，必须走冻结帧 + 位图直出）。

---

## 五、平台能力映射表

| 原著（macOS） | Windows 对应实现 | 注意点 |
|---|---|---|
| `CGEventTap` 双击 `⌘` | `WM_INPUT`（`RIDEV_INPUTSINK`）低层监听 + 双击时间窗判定；或 `WH_KEYBOARD_LL` | 优先 Raw Input：不进内核钩子链，杀软误报少；钩子需独立消息循环线程，回调里禁止耗时操作 |
| Carbon `RegisterEventHotKey` | `RegisterHotKey` + `WM_HOTKEY` | 部分组合被系统占用要降级提示；裸修饰键不支持，需自建组合判定 |
| `NSPanel` 全屏遮罩（每屏一个） | 每显示器一个 `WS_EX_TOPMOST \| WS_EX_TOOLWINDOW \| WS_EX_NOACTIVATE` 无边框窗口 | 冻结帧模式下窗口不透明、画位图；需要看实时内容（长截图）时用 `SetWindowRgn` 在窗口上「挖洞」放行下层应用 |
| ScreenCaptureKit | `Windows.Graphics.Capture` + `Direct3D11CaptureFramePool` | 帧是 FP16/广色域时要 tone-map 到 sRGB；DRM 内容与独占全屏游戏拿不到帧 |
| 窗口识别 / 层级 | `EnumWindows` + `GetWindowRect` + `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` 修正真实边界，`DWMWA_CLOAKED` 过滤幽灵窗口 | Win11 圆角/阴影只能靠 DWM 合成结果截屏，`PrintWindow` 拿不到投影 |
| 窗口真实 alpha / 圆角阴影 | 屏幕区域截屏（DWM 已合成），或 `DwmGetWindowAttribute` + 圆角掩膜 | 半透明窗口两种路径结果不同，需要按窗口属性选路 |
| 遮罩排除自身（toast/HUD） | `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`（Win10 2004+） | 老系统降级为「截图前 hide 一秒」或把 HUD 移出选区 |
| 放大镜镜片 | 手动区域放大（推荐）/ Magnification API `MagSetWindowSource` | 手动实现可控性高、能自绘准星与坐标 |
| 取色器 | 冻结帧像素取值（首选）/ `GetDC(0)` + `BitBlt` | 冻结帧取色天然与「所见即所得」一致 |
| 长截图自动滚动 | `SendInput` 滚轮 或 `PostMessage(WM_MOUSEWHEEL)` 到目标 hwnd，步长约选区高 15%，逐帧等「画面稳定」再采 | 需要帧稳定判定（像素差阈值 + 超时兜底），并识别到底部（连续 N 帧不变） |
| Apple Vision 重叠匹配 | OpenCvSharp（NCC/相位相关）或自研灰度 SAD + 积分图加速；可下采样到 1/4 做粗匹配再精修 | 排除滚动条列、粘性头部行；匹配失败回退上一可靠帧 |
| Finder 选中图片 | `Shell.Application` 取当前 Explorer 选中项 / 剪贴板 `CF_HDROP` | 支持「选中恰好一张图片」才走编辑流 |
| Apple Vision OCR | `Windows.Media.Ocr`（`OcrEngine.TryCreateFromLanguage("zh-Hans")`） | 需系统已装该语言 OCR 包，缺失时提示或回退 PaddleOCR |
| Apple Translation / DeepL / DeepLX | Windows AI 本地翻译（Win11 Copilot+ 机型）或本地 LLM（llama.cpp 服务）/ DeepL / DeepLX / OpenAI 兼容 | Provider 抽象成接口，配置结构照抄原著即可 |
| 剪贴板 PNG/TIFF | `CF_DIBV5` + 注册自定义 `PNG` 格式（保无损）；拖出用 `CF_HDROP` + PNG | 复制后立即释放 `IDataObject`，避免粘贴端读到空 |
| 菜单栏常驻 | 系统托盘 `Shell_NotifyIcon` + 隐藏模式 | 隐藏图标时保留热键与托盘外呼（二次启动 exe 唤出设置） |
| `SMAppService` 开机启动 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | 需处理「用户把 exe 挪走」的失效项 |
| Keychain/UserDefaults 存密钥 | Credential Manager / DPAPI | 图床密钥单独存，不进配置文件 |
| Share Extension | 「发送到」菜单 + 资源管理器右键菜单（可选） | 非核心，二期做 |
| Sparkle 自动更新 | Velopack / 自研 appcast | 差量更新 + 签名的更新包 |

---

## 六、关键难点与对策

**1. 多屏 + 混合 DPI 的坐标地狱**
统一内部坐标 = 物理像素。入口处 `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`；遮罩窗口按显示器物理矩形摆放；所有选区/标注坐标只存物理像素，只在渲染到某块屏时做一次换算。验收标准：125% + 150% + 100% 三屏混插，选区边界与鼠标像素完全对齐。

**2. 全屏遮罩的性能**
不要用逐像素 alpha 的分层窗口铺 4K。冻结帧方案：一次性把每块屏的截图作为背景位图，暗化用一层半透明色矩形画在位图上（不是窗口透明），选区内部再画原亮度位图。这样窗口是不透明的，D3D 直接合成，稳定 60fps。

**3. 长截图为什么最容易翻车**
三个坑：① 目标应用是平滑滚动/虚拟列表，帧与帧之间还在动 → 必须「等稳定帧」；② 页面有粘性头部/固定侧栏 → 匹配区域要剔除；③ 用户往回滚 → 要有「已覆盖区间」的记录，不能简单往下叠。实现上把 `ScrollCapturer`（采集）、`FrameMatcher`（求纵向偏移）、`Stitcher`（按偏移裁贴）三段彻底解耦，每段都能单独用录好的帧序列做离线回归测试。

**4. 窗口截图的边界与投影**
`GetWindowRect` 在 Win10/11 会包含不可见的阴影边框。必须用 `DWMWA_EXTENDED_FRAME_BOUNDS` 校正，同时过滤 `DWMWA_CLOAKED=1` 的窗口。若要求「保留投影和圆角」，只能截屏幕合成区域，因此窗口被遮挡时要先 `SetWindowPos` 置顶再截（并有还原逻辑，对应原著的 `SourceAppFocusRestorer`）。

**5. 全局监听与杀软**
低层键盘钩子会被部分安全软件告警。对策顺序：Raw Input 优先 → 失败再降级钩子 → **代码签名（EV 证书）+ 明确权限说明**。这是 Windows 上绕不过的信任成本。

**6. HDR / 广色域**
`Windows.Graphics.Capture` 可能给 `R16G16B16A16_FLOAT`；直接存 PNG 会过曝或发灰。需要按 `DXGI_COLOR_SPACE` 做 tone-mapping 到 sRGB，且「屏幕上看到的」与「存下来的」要一致。

**7. 标注模型的正确性**
命中测试、手柄、旋转、弯曲引线是最花时间的部分，也是最容易「看起来能用其实一堆 bug」的部分。做法：几何全部用不可变值类型 + 变换矩阵求逆做命中，先写纯逻辑单测（旋转后的矩形命中、箭头头部扇形命中、文字包围盒），再接 UI。

**8. 撤销栈**
按操作记录（`AddAnnotation` / `ModifyAnnotation` / `DeleteAnnotations` / `MoveSelection`），拖拽过程只合并成一条，序号工具删除后要重算序号——原著专门修过「删除后重置计数器」，说明这是真坑。

**9. 美化渲染必须「像素不进不出」**
美化后的图不能改变原像素尺寸（原著修过「保留源像素」）。渲染顺序：画布 → 背景（渐变/壁纸/透明）→ 内边距 → 投影 → 圆角裁切（含抗锯齿掩膜）。壁纸要缓存并降采样，否则会卡（原著也踩过）。

**10. 录屏的音频与合规**
WASAPI loopback 不需要驱动但要求 Windows 10 2004+，且必须在有音频播放时才有流；GIF 的帧延迟要按「整数分之一的真实时长」处理，否则时长会漂。

---

## 七、标注数据模型（与原著 agent 规格兼容）

直接沿用原著 `marks.json` 的字段语义，好处是：Windows 版的 Agent CLI 能被同一套 Skill/提示词驱动，也和上游生态对得上。

```json
{
  "version": 1,
  "coordinateSpace": "pixels",
  "origin": "top-left",
  "annotations": [
    { "type": "rect",     "rect": [80,80,280,120], "color": "#FF3B30", "lineWidth": 5 },
    { "type": "arrow",    "from": [520,240], "to": [350,140], "color": "#FF3B30", "lineWidth": 6 },
    { "type": "text",     "at": [92,52], "text": "Agent note", "fontSize": 28, "color": "#FF3B30", "stroke": true }
  ]
}
```

支持类型：`rect` `ellipse` `arrow` `line` `text` `number` `mosaic` `blur` `magnifier` `pen` `marker`（内部再扩展 `spotlight` `image` `emoji` `crop` `rotate`）。
内部模型额外字段：`id`、`rotation`、`style`、`zIndex`、`meta`（用于手柄与 undo 关联）。

---

## 八、工程结构

```
padada/
├─ src/
│  ├─ Padada.App/            # WPF 壳：托盘、遮罩宿主、编辑器窗口、钉图窗口、设置
│  ├─ Padada.Core/           # 纯逻辑：文档模型、标注几何、命令/撤销、文件名规则、i18n
│  ├─ Padada.Capture/        # DXGI/WGC 采集、窗口枚举、DPI、滚动采集与拼接
│  ├─ Padada.Render/         # Skia 渲染：画布、标注、美化、马赛克、导出编码
│  ├─ Padada.Services/       # 剪贴板、历史(SQLite)、上传、OCR、翻译、更新
│  ├─ Padada.Agent/          # 无界面 CLI（capture/windows/annotate/run/validate/schema）
│  └─ Padada.Tests/          # 单测 + 帧序列回归素材
├─ assets/                   # 图标、语言包、预设渐变、壁纸样张
├─ docs/                     # 本方案、快捷键表、验收清单
└─ build/                    # 打包脚本、安装器、签名
```

---

## 九、里程碑（单人全职估算）

| 阶段 | 内容 | 人日 | 出口标准 |
|---|---|---|---|
| M0 | 骨架 / 托盘 / 设置壳 / Raw Input 双击 Ctrl 触发 / 权限自检 | 8 | 双击能起遮罩，托盘点得到设置 |
| M1 | 多屏遮罩 + 冻结帧 + 选区/窗口捕捉 + 放大镜 + 取色 | 18 | 三屏混合 DPI 下选区像素对齐；窗口贴合误差 ≤1px |
| M2 | 编辑器：画布 / 标注模型 / 全部工具 / 手柄 / 旋转 / 撤销 | 35 | 每个工具「放下→拖动→旋转→删除→撤销」可用 |
| M3 | 输出链路：剪贴板 / 保存 / 文件名规则 / 历史面板 | 12 | 复制贴到 Word/微信/Figma 均无损 |
| M4 | 长截图（含自动滚动、稳定帧、回滚、失败恢复） | 20 | 对 10 个真实站点/应用连拼成功 |
| M5 | 美化 / 钉图 / 图片合并 / 二维码 | 14 | 美化尺寸与像素不变；钉图缩放不糊 |
| M6 | OCR / 翻译 / Provider 配置 | 12 | 中英截图识别可用，翻译可切换 provider |
| M7 | 图床上传（COS/Kodo/OSS/自定义） | 8 | 上传出链，密钥不落明文 |
| M8 | 录屏（MP4 + GIF + 系统声/麦克风） | 15 | 5 分钟录制音画同步 |
| M9 | Agent CLI + Skill + 自更新 + 签名 + 性能调优 | 15 | 代理能一条命令出「带标注的截图证据」 |
| 合计 | 功能对齐 | **≈157 人日（约 7-8 个月单人，MVP 到 M3 约 10 周）** | |

建议节奏：M0-M3 先出「能天天用的版本」自己用两周，边用边改；M4 长截图单独拉分支做，失败了不影响主线。

---

## 十、验收清单（行为级，照原著逐条对）

- [ ] 双击 Ctrl 起遮罩，`Esc` 取消，`Enter` 复制，不产生任何窗口残留
- [ ] 混合 DPI 多屏下，选区四角与鼠标位置误差 ≤1px
- [ ] 窗口悬停高亮边框与真实窗口边界（含 Win11 圆角）一致
- [ ] 标注放下后可选中、可拖动、可旋转、可改样式、可删除、可撤销重做
- [ ] 序号工具连续放置递增，删除中间一个后重排
- [ ] 马赛克移动位置后重新按新位置像素化（不是拉伸旧块）
- [ ] 长截图：正常页、虚拟列表、含视频页、回滚场景均正确
- [ ] 美化后图片尺寸与原图一致，圆角无明显锯齿
- [ ] 钉图置顶、等比缩放、拖到微信可发图
- [ ] 历史面板搜索、收藏、批量删除、重进编辑器
- [ ] 上传后剪贴板是公网链接；密钥不出现在任何配置文件
- [ ] 8 语言切换无截断/错位
- [ ] 空闲内存 < 120 MB，遮罩唤起 < 120 ms

---

## 十一、合规与风险

1. **MIT 允许改写与商用**，可以移植算法、数据结构、交互流程；但 **不能** 直接使用其名称 `padada`、图标、截图素材做自己的品牌（商标与形象不随 MIT 授权）。字号/图标请自行设计。
2. **代码签名是硬成本**：无签名的 exe 会被 SmartScreen 拦、被部分杀软当外挂，做全局热键的工具尤其明显。
3. **采集能力受系统限制**：DRM 视频、独占全屏、UAC 安全桌面、部分银行客户端截出来是黑屏或监听不到键——这是平台限制而非实现问题，需在 UI 上给明确提示而不是静默失败。
4. **隐私**：这是截图工具，历史缓存里会有别人的密码、聊天记录。默认「关掉历史」或明确保留上限 + 一键清空，是产品底线。

---

## 十二、与原著的有意差异（Windows 该改的地方）

| 原著 | Windows 版建议 |
|---|---|
| 双击 `⌘` | 双击 **左 Ctrl**（对齐你现有习惯），同时保留录制任意全局热键 |
| 菜单栏图标 | 托盘图标，可隐藏；隐藏时靠热键 + 二次启动唤出 |
| Finder 选中图片 | 资源管理器选中图片 / 剪贴板文件 |
| Apple Translation 端上翻译 | 本地 LLM 或 DeepL/DeepLX；Copilot+ 机型可试 Windows AI 翻译 |
| 分享扩展 | 「发送到」+ 右键菜单（二期） |
| Dock 不显示 | 无任务栏按钮（`WS_EX_TOOLWINDOW`），只留托盘 |
| Homebrew 分发 | MSI/EXE 安装包 + 自更新；可选 winget 清单 |