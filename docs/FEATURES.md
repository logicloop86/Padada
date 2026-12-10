# FEATURES.md — 功能登记表（唯一进度依据）

规则见 `AGENTS.md`。**每轮只允许推进一个状态为 ⬜ 的条目**；完成后改为 ✅ 并写明验收方式。
图例：✅ 已实现并验收 / 🟡 部分实现 / ⬜ 未实现 / ➖ Windows 不适用。

## A. 触发与启动

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 1 | 双击修饰键触发 | 双击 Command 触发；切走取消判定 | platform::hotkey | ✅ 双击 Ctrl（420ms 窗口） |
| 2 | 自定义全局快捷键 | 可录制任意组合键 | platform::hotkey | ⬜ |
| 3 | 托盘/菜单栏图标 | 点击弹出菜单：截图、设置、退出；开关可隐藏 | app + platform::tray | 🟡 Windows 通知区域已接，菜单含截图/截全屏/合并图片/文本二维码/上传当前截图/开始停止录制/编辑剪贴板图片/历史面板/设置/退出。macOS 状态栏未接，开关只落盘；检查更新未做 |
| 4 | 开机自启 | 静默，不弹窗 | platform::hotkey | ✅ Windows 写 HKCU Run；macOS 已接 LaunchAgent plist + launchctl（未在 Mac 真机验收） |
| 5 | 全屏截图快捷键 | 独立快捷键取全屏 | app::capture | ⬜ |
| 6 | 权限引导 | 辅助功能/录屏授权门禁 | ➖ | ➖ Windows 无需授权，改为失败提示 |

## B. 捕捉

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 7 | 区域拖拽 + 移动 + 8 向手柄 | 像素级精准 | app::capture + ui::overlay | ✅ |
| 8 | 窗口悬停识别 + 单击贴合 | 含菜单/弹窗层 | platform::window | ✅ Windows 走原生 `EnumWindows`：DWM 未裁剪边界、Cloaked/最小化/本进程/桌面外壳过滤、按窗口 DPI 折逻辑点、按真实 z 序优先；macOS 继续 xcap（面积优先） |
| 9 | 多显示器全覆盖 | 按物理分辨率输出 | platform::screen | ✅ 虚拟桌面拼接 |
| 10 | 窗口真实圆角/投影 | DWM 圆角与阴影 | platform::screen | ⬜ |
| 11 | 锁定宽高比 | 固定比例选区 | core::aspect + app::capture | ✅ 预设 自由/1:1/4:3/16:9，R 键循环，写进设置 |
| 12 | 冻结帧背景 | 截图瞬间静止 | app::capture | ✅ |
| 13 | 放大镜 | 倍率/坐标/准星可配 | ui::overlay | 🟡 倍率可配，准星固定 |
| 14 | 第三方录屏可捕获 | 遮罩不防抓取 | — | ⬜ 需实测 |
| 15 | 剪贴板取图作编辑源 | 无触发时取剪贴板图片 | app | ✅ 托盘「编辑剪贴板图片」读取剪贴板图片直接进编辑器；空剪贴板提示不报错 |

## C. 编辑与标注

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 16 | 工具集（15 项） | 矩形/椭圆/圆角矩形/直线/箭头/画笔/高亮/马赛克/模糊/聚光灯/序号/文字/放大镜贴片/橡皮/Emoji 图片 | core::annotation | ✅ 矩形/椭圆/线/箭头/画笔/高亮/马赛克/模糊/聚光/序号/文字/Emoji/插入图片/放大镜（实时镜片 + 取样点可脱离镜片）/橡皮；圆角矩形用矩形+样式条圆角开关实现 |
| 17 | 标注二次编辑 | 拖动/缩放/旋转/弯曲箭头/双击改字/删除 | core::document + app::edit | ✅ 拖动/缩放/弯曲箭头/双击改字/删除/多选整体缩放/多选整体旋转有；形状/线条/画笔/高亮/文字/图片/马赛克/模糊/聚光灯可绕中心自由旋转（放大镜为圆形镜片，不参与旋转） |
| 18 | 样式控制 | 颜色/线宽 1-16/填充/字号 10-200/字体/描边/手绘笔触 | core + ui::editor | 🟡 颜色/线宽/字号、矩形椭圆填充、文字加粗/描边、画笔手绘笔触、选中标注直接改样式有；字体族选择仍无（字号上限 200，原版 100，用户 2026-12-07 确认） |
| 19 | 交互细节 | Shift 等比/方向键微移/多选/复制粘贴/悬停高亮 | app::capture + app::edit | ✅ Shift 等比、方向键微移、Ctrl+C/V（单条/整组）、Shift 多选、空白框选、多选包围盒整体缩放、悬停淡框高亮、Ctrl+] / Ctrl+[ 调整标注层级均实现 |
| 20 | 撤销/重做 | 拖拽合并、序号重置 | core::document | ✅ 快照栈 120 步 |
| 21 | 手绘风格笔触 | 手绘矩形/形状 | core::export | ✅ 画笔支持手绘抖动笔触（样式条 S）；矩形/形状暂无手绘描边 |
| 22 | 图片旋转与裁剪 | 整图操作 | core::document | ✅ 旋转/裁剪均可撤销重做，标注随图变换 |
| 23 | 浮动工具栏贴边 | 贴选区自动摆放、可拖拽布局 | ui::editor | 🟡 贴边有，自定义布局无 |
| 24 | 动作快捷键可自定义 | 助记键默认值 | core::settings | ⬜ |
| 25 | 编辑器内切历史 | 保留当前草稿 | app::edit | ⬜ |
| 26 | 编辑暂停/恢复 | 切走回来不丢状态 | app | ⬜ |
| 27 | 确认快捷键 | 双击确认/Enter 复制/Esc 取消 | app::edit | ✅ |

## D. 长截图

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 28 | 选区内滚动拼接 | 实时预览，拼完继续编辑 | core::stitch | ⬜ |
| 29 | 自动/手动滚动 | 步长约选区高 15% | platform::input | ⬜ |
| 30 | 重叠匹配拼接 | 只用重叠带匹配，失败回退 | core::stitch | ⬜ |
| 31 | 回滚保留内容 | 覆盖区不重复叠加 | core::stitch | ⬜ |
| 32 | 干扰排除 | 滚动条/粘性头/视频/过卷/抖动 | core::stitch | ⬜ |
| 33 | 原生分辨率输出 | 不走降级 | core::export | ⬜ |

## E. 输出

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 34 | 复制 PNG+TIFF | 保留原始画质，提示可关 | platform::clipboard | 🟡 仅 PNG |
| 35 | 保存 PNG | 询问路径/直存统一目录 | app::output | ✅ |
| 36 | 文件名规则 | 变量占位符 | core::settings | ⬜ |
| 37 | 质量压缩档位 | 有损压缩 | core::export | ⬜ |
| 38 | 美化 | 圆角/阴影/渐变/壁纸/内边距/预设 | core::beautify | ⬜ |
| 39 | 钉图 | 置顶/等比缩放/图内工具栏/跨应用拖出/多图/双击关闭 | app::pin | ✅ 置顶/多图/双击关闭/等比缩放手柄/CapCap 同款左上角图内工具栏（编辑/OCR/复制/拖出/保存/关闭，窄窗从左隐藏）/X·Esc 关闭/钉图后收起编辑器/Ctrl+拖动拖出 PNG；macOS 跨桌面仍未接 |
| 40 | 快速钉图快捷键 | 独立快捷键 | platform::hotkey | ⬜ |
| 41 | 取色器 | 全屏取色/复制 HEX/进历史/色板持久化 | app::edit | 🟡 取色+复制 HEX 有 |
| 42 | 图片合并 | 多图拼接、拖拽排序、设置持久化 | core::merge | ✅ 多选竖排合并（白底/居中/12px 间隔），core 单测覆盖 |
| 43 | 区域录屏 | 系统声+麦克风、GIF、真实时长 | platform::record | 🟡 macOS 15+ 原生 MP4（含可选系统声）；Windows 原生 MP4，系统声与麦克风可分别打开并混成一条 AAC。GIF 和 macOS 麦克风仍待接（见 #90/#91） |
| 44 | 文本二维码 | 文本/剪贴板生成、编辑器内识别 | core::qrcode | ✅ 托盘「文本二维码」读取剪贴板，生成二维码进编辑器；编辑器内识别未做 |
| 45 | 历史再进编辑器 | 复用不重截 | app | ✅ |

## F. 文本能力

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 46 | OCR | 本机识别，结果可编辑/复制/钉住 | platform::ocr | ⬜ |
| 47 | OCR Provider 可配 | 可换云端/自建 | platform::ocr | ⬜ |
| 48 | 截图翻译 | 整段翻译 + 词典模式 | platform::translate | ⬜ |
| 49 | 翻译 Provider | DeepL/DeepLX/OpenAI 兼容 | platform::translate | ⬜ |
| 50 | 翻译面板 | 钉图、流式、失败告警 | app::translate | ⬜ |

## G. 系统集成

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 51 | 历史面板全功能 | 分类/搜索/星标/批量删/预览/键盘导航/锁定 | ui::settings_panel + app | ✅ 列表/预览/单条删除/清空/星标/勾选批量删除/搜索/键盘导航/来源筛选（含文件）/历史锁定/独立弹窗/顶部刘海条面板有 |
| 52 | 历史数量与策略 | 5-100 可配、收藏不清、复制提序 | core::settings + platform::storage | ✅ 上限可配、收藏不参与自动淘汰、复制后按 used_at 提到最前 |
| 53 | 图床上传 | COS/Kodo/OSS/自定义、HMAC、进度、链接复制 | platform::upload | ⬜ |
| 54 | 资源管理器选中图片直入编辑 | 原文件不改 | platform::shell | ⬜ |
| 55 | 8 种语言 | 简中/繁中/EN/JP/KR/FR/RU/VI | core::i18n | 🟡 简中/EN |
| 56 | 自动更新 | 静默+手动检查、提示 | app::update | ⬜ |
| 57 | 版本详情 | 构建配置 + commit | app::settings | 🟡 版本号有 |
| 58 | 诊断日志 | 拼接/OCR 排查 | platform::log | ⬜ |
| 59 | Agent CLI | capture/windows/annotate/run/validate/schema/displays | bin: padada-cli | ⬜ |
| 60 | Agent Skill | CLI 包装成技能 | docs | ⬜ |

### 设置界面（逐页复刻，按《padada 设置界面规格》第 5 节顺序）

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 61 | 设置窗口外壳 | 760×560、无系统标题栏、左侧导航、底部「退出应用」 | ui::settings_panel | ✅ 2026-12-07 起侧栏是拍嗒自己的 7 项菜单（通用/快捷键/工具栏/截图与贴图/历史/文件/关于），图标自绘；录制、图床、文字识别、翻译、权限不进菜单 |
| 62 | 通用页 | 语言 / 显示菜单栏图标 / 开机自动启动 / 复制成功后显示提示 | ui::settings_panel::general | ✅ 布局已对齐。复制成功提示会落盘，关掉后不再弹剪贴板成功提示，失败提示仍弹。菜单栏图标开关目前只落盘 |
| 63 | 快捷键页 | **20 条**快捷键 + 逐条录制 + 重置为默认（实测行节奏 59px、胶囊 108×26、录制按钮 60×26） | ui::settings_panel + core::shortcut | ✅ 录制/清空/重置可用 |
| 64 | 工具栏页 | 实时预览（选区+主条+侧条几何按真机缩放）+ 三个拖放网格（格 34×44、gap 8、9 列自适应）+ 隐藏工具 + 其他编辑操作 + 双重重置 + **拖拽重排（同段/跨段/跨进隐藏段）** | ui::settings_panel + ui::tool_grid + ui::toolbar_preview + ui::tool_icons + core::toolbar | ✅ 静态/拖拽/右键菜单/录制态全部对齐 |
| 65 | 截图与贴图页 | 倒计时秒数（7 刻度 NSSlider 样式）+ 窗口截图阴影 + 投影大小（1..70 蓝填充 SwiftUI 滑杆）+ 投影预览插图（渐变底/标题栏白窗/红黄绿点/向下扩散投影）+ 贴图跨桌面显示 | ui::settings_panel + ui::slider + core::settings | ✅ 静态/交互全部对齐 |
| 66 | 侧栏材质（12 页共用） | vibrancy 近似：面板竖向渐变 + 顶栏横向渐变 + 选中胶囊纯色 + 卡片描边独立色 + 分组分隔线度量 | ui::theme + ui::widgets + ui::settings_panel | ✅ 逐点 0~1 差 |
| 65 | 截图与贴图页 | 倒计时、窗口阴影、投影大小滑块、贴图跨桌面 | ui::settings_panel | ⬜ 页面占位 |
| 66 | 录制页 | 录制格式、系统音频、麦克风、输入设备 | ui::settings_panel | 🟡 可选手动保存或直接保存 MP4；未支持的音源置灰 |
| 67 | 文件与输出页 · 保存路径卡 | 双保存路径（选择/显示）、询问保存位置、在 Finder 中显示 | ui::settings_panel | ✅ 行线 133/174/215/273/330 对真机 132/173/214/271/329（+1px）；按钮 44×20 间距 4 与开关右端 = 卡右−14 已对齐 |
| 67b | 文件与输出页 · 截图质量卡 | 上传 / 保存到文件 / 复制到剪贴板 三处「原图·压缩」 | ui::settings_panel | ✅ 三行下拉 231? 实为 139 宽，位置对齐；卡2 顶 343（真机 342） |
| 67c | 文件与输出页 · 文件名规则卡 | 预设下拉（6 项含「恢复默认」）、图片/录制模板输入框 + 预览、5 个变量胶囊 | ui::settings_panel + core::naming | ✅ 行线 285/326/388/450/492，输入框 333..692×23，预览 11pt 等宽；变量插入后预设自动变「自定义」 |
| 67d | 剪贴板文件历史 | 复制文件后在历史里保留引用，可再次复制/定位 | platform::clipboard + storage + ui | ✅ 监听 CF_HDROP/NSFilenames，记录路径与 used_at；支持「文件」筛选、复制文件引用、在资源管理器定位；不复制源文件 |
| 68 | 图床页 | Markdown 开关 + 6 个服务商折叠面板 | ui::settings_panel | ⬜ 页面占位 |
| 69 | 文字识别页 | OCR 提供商 + 提供商文档 | ui::settings_panel | ⬜ 页面占位 |
| 70 | 翻译页 | 词典模式 + 7 个可排序服务商 | ui::settings_panel | ⬜ 页面占位 |
| 71 | 权限页 | 3 个权限条目与授权按钮 | ui::settings_panel | ⬜ 页面占位 |
| 72 | 关于页 | 应用卡 + 信息列表 + 错误日志卡；只展示本项目信息，不含外链 | ui::settings_panel | ✅ 名称走 `brand`、图标为品牌图位图（`assets/brand/app-icon.png`）、列表为版本+数据目录；错误日志为占位 |
| 73 | 标题字重 | 标题为 semibold，egui 自带字体集无粗体字面 | ui::theme | ⬜ 需接入粗体字体文件 |
| 74 | 设置窗口圆角与阴影 | 窗口本身 10pt 圆角 + 投影 | app::window | ⬜ 需透明窗口 + 自绘圆角 |
| 76 | 双击修饰键录制 | padada 允许录「双击 ⌘」；egui 不上报单独修饰键，需要平台按键钩子 | platform + ui::keymap | ⬜ |
| 77 | 快捷键真正生效 | 绑定已存储与显示，但全局热键与编辑器内动作尚未读取这些绑定 | platform + app | ⬜ 目前只有双击 Ctrl 截图 |
| 75 | 显示菜单栏图标的行为 | 开关可存，实际托盘/菜单栏图标未做 | platform | ⬜ 仅持久化，功能待接 |

---

## 性能基线（2026-12-05 实测，`--bench`）

设置窗口的帧耗时（debug 构建，1920×1080@1x）：

| 页面 | 修复前 cpu p50 | 修复后 cpu p50 | 修复后 fps |
|---|---|---|---|
| 通用 | 21.2 ms | — | — |
| 关于（内容最少） | 21.6 ms | 0.10 ms | 84 |
| 工具栏（30 图标+预览） | 20.2 ms | 0.24 ms | 86 |
| 文件与输出 | 20.6 ms | 0.15 ms | 82 |
| 权限 | 21.5 ms | 0.11 ms | 82 |

结论：**绘制代码本身只要 0.1~0.25ms**，21ms 全部来自 `view_settings` 每帧同步查询
三项系统授权（三次 XPC 到 tccd）。已改为 `PermissionWatch` 后台线程 + 缓存 + 800ms 节流。

复测命令：

```bash
./target/debug/padada --settings --tab=toolbar --scroll=0 --bench   # 每 2 秒打一行
python3 tools/ui_check.py                                          # 含静态规则扫描
```

## 性能优化路线（2026-12-11 立项）

源文档 `极致性能优化与技术路线.md`（与 `docs/NEXT.md` 的历史性能记录互为补充）。
规则：一条分支只做一个行为，**先建立可重复基线再改**；表中阈值是拟议门槛，
第一次真机跑分后再锁定，并把修订理由写在这里。未达标的分支不回主干。

| 优先级 | 分支 | 验收线（拟议，详见源文档） | 状态 |
|---|---|---|---|
| P0 | `test/perf-baseline` | 100 次触发全程可关联；保留最慢 5 次分段；关闭采样复跑证明开销可忽略 | ✅ 2026-12-11：`--perf-probe` 100 次全 presented，分布见下节；开/关采样 CPU 12.53s vs 12.31s（<2%） |
| P0 | `perf/hotkey-wake` | 热态 P95 ≤150ms / P99 ≤300ms；冷启首触 P95 ≤500ms；100 次零漏触发零重复 | ⬜ |
| P0 | `perf/idle-cpu` | 托盘静置 10 分钟平均 CPU ≤单核 0.5%；输入至呈现 P95 ≤50ms | ⬜ |
| P0 | `perf/frame-lifetime` | 取消 100 次后私有提交增量 ≤5MiB；4K 编辑峰值较基线降 ≥20% | ⬜ |
| P1 | `perf/brush-preview` | 4K 连画 60s 帧间隔 P95 ≤20ms / P99 ≤33.4ms；预览与导出差 ≤1 物理像素 | ⬜ |
| P1 | `fix/drag-follow` | 混合 DPI 跨屏 20 次工具栏偏差 ≤2 物理像素；拖动中底图重建 0 次 | ⬜ |
| P1 | `perf/scroll-stitch` | 20 屏长文零漏行零重行；静止 3 次无进展即停；取消反馈 ≤100ms | ⬜ |
| P2 | `perf/lossless-history` | 候选相对 PNG 节省 ≥20%；历史打开 P95 ≤100ms | ⬜ |
| P2 | `perf/native-record` | 1080p30 十分钟缺帧率 <1%；停止到可回放 P95 ≤2s | ⬜ |
| P2 | `test/record-av-sync` | 10 分钟音画偏差 ≤80ms；连续启停 20 次均可解码 | ⬜ |

### 唤起延迟基线（2026-12-11，100 次，release，`--perf-probe=100`）

测量口径：一条轨迹 = 一次「触发 → 冻结画面交给合成器」，9 段全部取自同一个单调时钟；
每段显示的是**距上一段**的耗时（不是距触发点）。原始数据 `target/perf-on.jsonl`，
汇总命令 `padada --perf-report=<file>`（同时写一份 `.report.txt`，带 BOM）。

| 段 | p50 | p95 | p99 | max |
|---|---|---|---|---|
| → 事件入队 | 0.00 | 0.00 | 0.00 | 0.00 |
| → 开始跑帧 | 2.38 | 3.53 | 4.50 | 23.38 |
| → 抓屏开始 | 0.24 | 0.49 | 0.77 | 1.06 |
| → 抓屏返回 | 25.64 | 31.06 | 77.11 | 129.23 |
| → 纹理就绪 | 7.81 | 9.52 | 10.71 | 10.83 |
| → 请求铺屏 | 0.03 | 0.05 | 0.06 | 0.08 |
| → 首帧构建完 | 0.35 | 0.52 | 0.75 | 1.57 |
| → 交给合成器 | 0.11 | 0.53 | 2.32 | 2.48 |
| **合计（各段 p 值相加）** | **36.6** | **45.7** | **96.2** | **163.7**（最慢一次实测） |

结论与待办：

1. **绘制不是瓶颈**：铺屏 + 首帧构建 + present 合计 p50 只有 0.5ms；抓屏 + 纹理上传占 33.5ms（91%）。
2. **最慢 5 次里有 4 次是 `backend=gdi fallback=black-frame`**（74–129ms 全花在抓屏）：
   桌面静止时 DXGI 的 `AcquireNextFrame` 拿不到新帧 → 本次回退 GDI。真实使用里用户刚动过鼠标
   多半有新鲜帧，但**连按时第二次就会撞上**，这正是「偶尔半天才出来」的候选根因之一，
   交给 `perf/hotkey-wake` 定位（例如复用最后一帧 + 只补偿尾部变化）。
3. 冷启首触 #1 = 163.7ms（开始跑帧 23.4 + 抓屏 129.2），在 P0 拟议门槛（冷启 P95 ≤500ms）之内。
4. **采样开销**：同样 100 次循环，开采样 12.53s CPU / 关采样（`PADADA_PERF=0`）12.31s，
   差 0.22s（1.8%），单条轨迹约 0.4KB；不影响基线可比性。
5. **限制（必须写清楚）**：双击 Ctrl 走 Raw Input，而 `SendInput` / `keybd_event` 注入的按键
   不产生 HID 报文，Raw Input 收不到（本机实测：新注册 `RIDEV_INPUTSINK` 的探针窗口对注入
   Ctrl 收到 0 条 WM_INPUT）。所以 `--perf-probe` 跳过的是「Raw Input 边沿 → 热键线程叫醒
   界面」这一段线程跳转，其余（抓屏/上传/铺屏/首帧/present）全部走正式路径。
   **双击 Ctrl 本身仍需人工按几次核对**。

复测：

```powershell
# 100 次自动触发（探针按时序自己触发，不需要注入按键）
target\release\padada.exe --tray --perf-probe=100
# 读分布 + 最慢 5 次
target\release\padada.exe --perf-report=%TEMP%\padada-perf.jsonl
# 关闭采样做开销对照
$env:PADADA_PERF='0'; target\release\padada.exe --tray --perf-probe=100
```


## 推进记录

- 2026-12-10（拖动已画好的图形/线段卡顿）：根因是「移动既有标注」每帧都整图重烘。`Drag::MovingAnnotations` 每帧置 `preview_dirty`，而移动不会新增标注（`n == baked`、没有 pending 后缀），烘焙判定直接落到「现在重烘」：整图 tiny-skia 光栅 6.4ms（3072×1920）+ 8px 量化目标触发的整图 Triangle 重采样 134ms（2937×1652→2944×1656 实测；上采样到 3840×2400 实测 1041ms）+ 24MB 纹理上传，鼠标一动就是每帧百毫秒。新画标注不卡，是因为它走「空闲 150ms 再烘」。修法：拖动/旋转/缩放中的标注改由 UI 矢量叠加实时绘制，并从烘焙纹理里排除（`core::export::render_excluding`），只在手势开始/结束各烘一次；另把「8px 量化的目标与原生尺寸差 ≤8px」视为同一尺寸，不再为这几像素白卡一百多毫秒。回归断言：`render_excluding` 3 条 + 烘焙判定 5 条 + 拖拽 id 2 条 + 叠加层顺序 3 条。`cargo test --workspace` 全过、`cargo check --workspace` 0 warning。
- 2026-12-07：设置侧栏改为拍嗒自己的菜单（7 项、自绘线标、顶栏产品名 + 关闭）。未实现的录制/图床/文字识别/翻译/权限不再出现在菜单里，页面代码仍可用 `--tab=` 打开。设置窗改为不透明，框选与编辑去掉空转 60fps 重绘。
- 2026-12-07（侧栏恢复 12 项）：按用户要求把设置侧栏恢复成 原版 同一张菜单——`SettingsTab::ALL` 12 项全部列出（未实现的录制/图床/文字识别/翻译/权限点开为占位页），删除只给侧栏用的 7 项 `MENU` 常量，列表恢复滚动 + 选中项自动露出。实测：默认打开显示前 8 项可滚到底，`--settings --tab=permission` 自动滚到「权限」并高亮，权限页内容（辅助功能/屏幕录制/麦克风）正常渲染；`cargo test --workspace` 95 个单测全过。
- 2026-12-04：建立登记表；基线为 #1/#4/#7/#8/#9/#12/#20/#27/#35/#45 已验收，其余待逐个推进。
- 2026-12-04：依赖锁死 egui/eframe 0.37；`app.rs` 单体拆为 8 个单职责模块；纹理转换与坐标映射收敛为唯一实现（删除 4 处重复）；`cargo check` 0 error 0 warning；6 个单测通过；exe 启动冒烟通过。本轮为结构整治，未新增功能。
- 2026-12-05：完成 #11 锁定宽高比（core::aspect 唯一实现 + 预设循环 + 持久化）、#19 的 Shift 临时等比（复用同一约束函数）。`cargo check --workspace` 0 error 0 warning；`cargo test --workspace` 15 个单测全过；exe 启动 5 秒未崩溃。
- 2026-12-05（色调与布局校正）：修正设置窗口内部「同一页里各区块灰度接近、与 padada 观感不一致」的问题。把配色从「取参考图绝对值」改为「复刻色系与亮度层级」——padada 窗口是 vibrancy 材质，桌面壁纸会透上来（侧栏实测偏蓝 rgb(32,45,64)），直接抄它只会既不像参考也不像纯色。新层级：窗口底 `#20232A` < 侧栏 `#282C34` < 卡片 `#2E323B` < 控件 `#3C414B`，行分隔线 `#252830` **比卡片更暗**（原来写成比卡片更亮，方向就是错的）。结构上同时修掉四处硬伤：①窗口四角是方角（改为透明窗口 + 自绘 10pt 圆角 + 1px 描边，`clear_color` 返回全透明）；②标题没有粗体字面（平台层新增 `cjk_bold_face()`，macOS 取冬青黑体 W6，Windows 取 msyhbd.ttc，装不上就降级为常规字重）；③语言下拉用 egui 原生 ComboBox，高度/箭头/右边界全不对（改为公共控件 `widgets::popup_choice`，98×26、圆角 6、右侧 ⇕）；④侧栏组间距 14→21、面板底 530→519、卡片 268..718→272..724、行内距 16→14、「退出应用」钉在窗口底部而非面板内、列表延伸到面板底部让最后几项被浮层压住。逐行复测：侧栏 8 行文字块与参考图**行行相差 ≤1px**，卡片左右边界 272/724 完全一致，快捷键页行基线 111/170/229/288 仍逐行一致。
- 2026-12-05（设置界面第四步）：落地公共控件 `ui::widgets`（开关/行/卡片/分隔线，全项目唯一一份）与 `ui::nav_icons`（12 个侧栏矢量图标）；设置窗口改为 760×560 固定、无系统标题栏、自绘 38pt 拖拽顶栏与左上角显示器小控件；侧栏 12 项三组、蓝色胶囊选中、底部固定红色退出；通用页 4 行按参考图逐像素对齐。修掉两个 ScrollArea 同 ID 报错。`cargo check` 0 error 0 warning；17 个单测通过（core 10 + ui 7）。
- 2026-12-05（工具栏页静态版）：新增 `core::toolbar`（30 个工具 + 三分段布局模型 + 手写 serde 落盘 + `effective_shortcut` 覆盖回落）、`ui::tool_grid`（格子/角标/空槽的统一绘制）、`ui::toolbar_preview`（按真机比例缩出的选区+主条+侧条预览；渐变频偏铺满 + 四角弓形补圆角）、`ui::tool_icons`（30 个 16px 设计网格图标）。页面纵向锚点与真机**逐行 ±1px**：卡片1 0..228、卡片2 242..888、主网格 299、侧网格 505、隐藏 659、脚注 766/780、其他编辑 834、双按钮 861..887、footer 912、内容底 943；滚动到底的六行文字基线 212/230/364/386/416/446 与真机完全一致。`cargo test --workspace` 50 个单测通过；`tools/ui_check.py` 新增工具栏页 7 项断言（深浅两套皮肤均通过）。
- 2026-12-05（墨迹居中）：新增公共函数 `widgets::text_ink_centered`，按 `galley.mesh_bounds` 把文字在容器内居中；`paint_chip`/`wide_button`/`key_capsule`/工具格角标全部改走它，全项目不再出现自绘文字的 `Align2::CENTER_CENTER`（编辑器 3 处待验收时一并改，见 D9）。修 `Rectangle` 图标 ink 14×10 → 16×15、`ICON_CENTER_DY` 13.5 → 14.0。复测：角标文字 ink 425..430（真机 426..430）、格 1 图标 16×16、格 2 椭圆 16×16，卡片四边 272/706/94 与真机逐点一致。`ui_check.py` 新增「角标文字 ink 居中」「格 1 图标 ink 尺寸」两项断言。
- 2026-12-05（快捷键页）：新增 `core::shortcut`（20 个动作、平台无关 Key/Mods、文本序列化与默认绑定）与 `ui::keymap`（egui 事件 → Trigger 的唯一翻译层）；快捷键页支持逐条录制（录制中显示「按下快捷键…」、Esc 放弃、退格清空）、右键清空、重置为默认；平台层补符号字体后端（⌘⇧⌥⌃ 不再显示为方块）。像素校验：行文字基线 111/170/229/288/347 与 padada 完全一致。`cargo test --workspace` 26 个单测通过（core 14 + ui 12）。
- 2026-12-07（关于页改用本项目信息）：关于页不再照搬 padada 的品牌与链接 —— 应用名改走 `padada_core::brand::display`，图标字标取产品名首字符（拍 / P），副标题改为「截图与标注工具」，移除「源代码 / Star / 提需求 / 提 Bug / 检查更新」五个外链行，列表改为「版本 + 数据目录」并随行数收缩卡片高度；删除不再使用的 `widgets::paint_star`，`paint_app_icon` 不再内置 `⌘` 字面。`cargo check --workspace` 0 warning，86 个单测全过。
- 2026-12-07（设置窗首次出现）：`--settings` 启动时视口在创建那一刻就按 760×560 逻辑点居中（不再先以 220×120 藏在屏幕外、首帧再挪过去），消除 Windows 把屏外窗口夹回默认位置造成的跳动；设置窗尺寸常量统一引用 `layout::WINDOW_W/H`，不再在窗口层重复写 760/560。
- 2026-12-07（品牌化）：进程/二进制名由 `ccwin` 改为 `padada`（Cargo bin、eframe 应用名、默认保存文件名），中文名更正为「啪嗒」、英文展示名统一为「Padada」（`brand::NAME_DISPLAY`）；关于页图标按品牌图重绘为橙色 P 标（橙色渐变 + 白色裁切框四角 + P + 星光），新增 `Palette::app_icon_top/bottom/ink` 三个色值。`cargo test --workspace` 86 个单测全过。
- 2026-12-07（品牌图位图 / 开关与滑杆配色 / 标题栏平台差异）：
  ① 关于页图标不再矢量近似，改用品牌图位图：`tools/gen_app_icon.py` 以泛洪填充取图标轮廓、按 alpha 预乘缩放生成 `crates/padada-ui/assets/brand/app-icon.png`（256×256，四角透明），`paint_app_icon` 首帧解码上传纹理并缓存；`Palette::app_icon_*` 随之删除。
  ② 开关「开」态恢复强调蓝 `#397BF5`（真机实测 57,123,245）：原 dark `switch_on` 误写成石墨灰 `#4C4E53`，参考图里的灰色是 AppKit 窗口失焦压低饱和度的样子，导致开关开着也像没开；小号圆把手/大号胶囊把手统一走这个颜色，滑块统一 `#E3E3E4`。
  ③ SwiftUI 滑杆（截图页「投影大小」）填充由灰 `#616367` 改回强调蓝 `#397BF5`（与模块注释/FEATURES 里「蓝填充」一致）。
  ④ 标题栏窗口控制按平台摆放：`platform::window_controls_on_left()`（assembly 声明 macOS=true）由 app 注入 `SettingsView`，macOS 左上三个红绿灯、Windows 右上角自绘关闭钮（悬停红底白 ×，点击关闭设置窗口）；UI 层不写平台判断。
  实测：通用页开关开启后为 (57,123,245)、2 秒后不变灰；截图页两枚开关与投影滑杆均为蓝色；关于页品牌图图标显示正常；Windows 关闭钮点击后设置窗口隐藏、进程常驻。`cargo check --workspace` 0 warning，86 个单测全过。

- 2026-12-07（设置控件统一 + 品牌图标 + 平台标题栏）：①开关全站只保留一种外观（44×20 轨道 + ⌀16 圆把手，开态 #397BF5、关态 #414449、滑块 #E3E3E4），删除 `ToggleShape` 与 `SUB_TOGGLE_*`，截图页不再单独用 42×21；②SwiftUI 滑杆填充改强调蓝 #397BF5；③关于页图标改为品牌图位图 `assets/brand/app-icon.png`（`tools/gen_app_icon.py` 生成，透明圆角），删除 `app_icon_*` 调色字段；④标题栏按平台摆放：macOS 左侧红绿灯、Windows 右侧关闭钮（`platform::window_controls_on_left`）。`cargo check --workspace` 0 warning，86 个单测全过；实机截图核对通用/截图/文件/图床/关于五页。

- 2026-12-07（框选→浮动编辑，padada 流程对齐）：框选松手即进入浮动编辑（不再需要双击/回车确认），画布就地贴在选区上（不再跳到屏幕中央放大），选区改为 padada 的绿色虚线 + 绿色圆手柄，尺寸标签与工具栏位置（默认贴选区下方，放不下才翻上方）；编辑态**不再**拖框重裁（2026-12-10 对齐 CapCap：编辑器只标注，绿框只作指示；改范围按 Esc 回框选态），框选态拖手柄仍走 `padada_core::geometry::resize_by_handle`（唯一实现，3 条单测）。修掉编辑器背景纯黑：egui 纹理 tint 传黑色会把整图乘成黑，改为原色画图 + 叠半透明黑。实测：1000×600 框选与拖拽坐标逐像素吻合（边框 299..1301 / 299..901）；拖右下角到 1200×700 后尺寸标签与重裁图同步；就地画矩形后 Enter 复制得到 1200×700 成品且红框已烘焙；复制后自动回 Hidden。`cargo check --workspace` 0 warning，`cargo test --workspace` 全过。

- 2026-12-07（编辑器右侧动作栏，padada 布局）：底部工具条只保留「工具组 + 撤销/重做」，保存/钉图/取消/确认移到选区右侧竖栏（40pt 宽、286pt 高、7 个 38pt 槽位、上内边距 10pt；栏底锚在选区底上方 4pt、与选区留 8.5pt 间隙）。竖栏 7 项与 padada 一致：长截图 / 上传 / 保存 / 钉图 / 录屏 / 取消（红）/ 确认（绿）；未实现的三项置灰不报错。新增 `Icon::Scroll/Upload/Record` 与 `layout::editor` 常量。样式条（颜色/线宽）改到工具栏对侧（工具栏在下方时放选区上方），不再压住动作竖栏与选区底边。实测：点 × 关闭、点 ✓ 复制（剪贴板 1200×700）、点 Pin 生成 1000×600 贴图窗且截图态不退出、点保存弹出系统保存对话框；`cargo check --workspace` 0 warning，单测全过。

- 2026-12-07（编辑工具栏改为配置驱动，padada 同款 23 项）：底部工具栏不再写死 10 个工具，改为渲染 `settings.toolbar.primary`（设置页「工具栏」页同一份模型，默认 23 项、顺序与 padada 完全一致），图标复用 `tool_icons` 的 30 个工具图形；右侧竖栏同样改为渲染 `side`（默认 7 项）。已接行为：10 个标注工具 + 取色 + 撤销/重做 + 保存/钉图/取消/确认 + 移动选区（按住拖动手柄移动整个选区，底图重裁、标注钉在原屏幕位置）；聚光灯/表情/插入图片/放大镜/旋转/美化/裁剪/OCR/翻译 9 项置灰不报错。左侧竖栏随之精简为「选择 / 设置」两项（橡皮、取色已进主工具栏）。实测：工具条 y 1024..1115 与配置顺序一致；拖移动手柄 +100px → 选区 (400,300)..(1400,900)→(500,400)..(1500,1000) 逐像素吻合；点文字工具出现输入浮层；Esc 正常退出。`cargo check --workspace` 0 warning，单测全过。

- 2026-12-07（聚光灯工具）：`Tool::Spotlight` / `AnnotationKind::Spotlight` 进标注模型（两点拖拽定区域、命中按矩形）；导出用 tiny-skia `FillRule::EvenOdd` 在整图压暗层上挖出圆角矩形亮区（`SPOTLIGHT_DIM_ALPHA = 150`、半径 `spotlight_radius = min(w,h)×0.12 ∈ [6,36]`，导出与预览共用 core 唯一算式）；编辑器草稿预览用「四条外环色带 + 四角圆角补丁」拼出同样的洞（egui 没有带洞矩形），实测草稿与成品逐像素差 ≤1。真机验收：1000×600 框选内拖 400×300 聚光区，亮区内 (720,710) 保持 (25,25,25)、亮区外 (680,710) 由 25 压到 10~11、圆角处 (704,454) 压暗而 (720,470) 保持；`cargo test --workspace` 90 个单测全过（新增导出断言：亮区内不变、亮区外 128→约 53）。

- 2026-12-07（编辑器工具可用性修复）：① **画笔自由绘制**：`editor_input` 对 Pen/Highlighter 每帧既覆盖 `points[1]` 又追加轨迹点，线条来回折 —— 改为自由绘制只追加、拖拽形状才拉第 2 点；真机 V 形轨迹渲染干净。② **文字工具无法输入**：输入框只在首帧请求一次焦点，而放置文字的点击在释放帧会清掉焦点，之后再不请求；改为「指针抬起后请求焦点、拿到过焦点后丢失即提交」，并加「完成」按钮（Windows 输入法会把回车标成 VK_PROCESSKEY 过滤掉）；点框内不新建标注、点框外先提交。实测输入 Hello/World、按钮提交、Esc 取消、点击别处提交均正常。③ **旋转工具**：`Doc::rotate_cw()`（底图 rotate90 + 标注坐标 `(x,y)→(H−y,x)`），浮动画布宽高互换、中心不动；实机 1000×600 旋转后尺寸标签 600×1000、标注位置吻合，Enter 复制得到 600×1000。④ **工具栏度量对齐 padada**：tile 34→32、间隙 4→6、内边距 6→4、图标 18→16、圆角 12→8、与选区间距 12→7，并按屏幕左右夹取；实测高 80px(40pt)、列距 76px(38pt)、图标墨迹 31px(15.5pt)，与 padada 逐项一致。`cargo test --workspace` 91 个单测全过。

- 2026-12-07（工具栏两行换行 + 文字双击重编辑）：① 工具栏单行放不下时按屏幕宽度换行（`toolbar_rows` 纯函数 + 2 条单测：1900/900/300/10pt 四档），保持工具顺序、行内居中、第一行始终贴选区；不滚动、不缩小图标。正常 1536pt 桌面 23 项仍是一行；临时把可用宽度压到 700pt 真机验证两行（18+5），第二行居中对齐正确。② 已有文字可以双击重新编辑：Select 工具下双击文字标注重新打开输入框（带原文字、Esc 只放弃修改不删标注、重编辑提交进撤销栈）。实测拖动已有矩形标注 +200,+120 位置准确、双击文字改字即时生效。`cargo test --workspace` 93 个单测全过。

- 2026-12-07（编辑器悬停提示）：① 工具栏每个格子、左侧「选择/设置」、右侧动作竖栏悬停都给名称提示；置灰项同样有提示，名字后追加「（暂未支持）」，用户至少知道它是什么、为什么点不动。② 根因两处：egui 默认要求指针「完全静止 0.5s」才弹提示，真实鼠标/触控板持续 1px 抖动时 `is_still()` 永远为 false，一条提示都不会出现（用 `SetCursorPos` 合成无抖动指针却能弹出，极易误判为"功能正常"）；`theme::apply_style` 关掉 `show_tooltips_only_when_still`、`tooltip_delay` 0.5→0.35s。③ `on_disabled_hover_text` 对手绘格子无效——`ui.interact` 的 response 永远 enabled，不满足"禁用态"条件，置灰格必须用普通 `on_hover_text`。实测：首格「矩形」、置灰「表情（暂未支持）」、动作竖栏、点击后再悬停均正常弹出。`cargo test --workspace` 93 个单测全过。

- 2026-12-07（文字输入浮层重做）：① 视觉与工具栏统一：外框底 `toolbar_bg`、1pt `toolbar_border`、圆角 8；聚焦时描边换 `accent`，删掉硬编码色 `#1C1C1E`；输入框去掉 egui 自带边框（外层统一底色），文字 14pt。② 输入框宽度随输入内容增长（150..340pt，常量进 `layout::editor::TEXT_FIELD_*`），「完成」改成强调色按钮（白字），浮层整体夹进屏幕四边，靠边放置不再被推出窗口。③ 修复系统剪贴板粘贴：workspace 的 eframe 只开了 `glow/default_fonts`，`clipboard` feature 关闭时 egui-winit 用的是进程内剪贴板，Ctrl+V 永远粘不出系统内容；补开该 feature。实测：粘贴「Paste Test 42」入框、框随文字变宽、Enter/完成提交、Esc 取消、双击重编辑均正常；`cargo test --workspace` 93 个单测全过。

- 2026-12-07（文字交互改为就地编辑）：① **不再有第二个框**：输入层是透明 Area 里的无边框 TextEdit，字号/颜色/基准位置与标注本体一致，新建与双击重编辑都在原位置直接输入；没有「完成」按钮，点画布空白即提交（这次点击被吞掉，不会顺手新建标注），Esc 取消（新建丢弃、重编辑恢复原文）。② **单点选中 + 拖动**：文字工具点在已有文字上只选中并可拖动，不再叠加新标注；`doc.hit_test_text` 保证只命中文字。③ **四角手柄缩放字号**：`Drag::ResizingText` 按「当前距离/起始距离」比例缩放 10..200，对角固定，拖动期间逐帧重烘焙预览。④ **绿框与编辑底色**：编辑态绿框+四角手柄改在 `text_editor_ui` 的同一 Area 内、TextEdit 之前绘制（此前用上一帧浮层矩形，打字时框慢一个字、光标露在框外），框按 `field_w = text_w + 2×caret` 包住光标；框内叠一层 `theme::tile_hover()` 淡底以区分编辑区域。实测：输入 Hello 框随字增长、点空白提交、双击就地重编辑、输入 ! 后 Esc 恢复 Hello、全程文字不跳动；`cargo test --workspace` 94 个单测全过。


- 2026-12-10（Windows 原生窗口枚举）：Windows 端不再用 xcap 枚举窗口（Chrome / 资源管理器 / 系统设置都拿不到），新增 `crates/padada-platform/src/win/window.rs`。① 过滤：`IsWindowVisible` + `IsIconic` + `DWMWA_CLOAKED`（UWP 挂起 / 别的虚拟桌面）+ 本进程 PID（贴图窗必须滤掉，否则吸附到自己）+ 桌面外壳类名（Progman / WorkerW / Shell_TrayWnd / Shell_SecondaryTrayWnd / MultitaskingViewFrame / ForegroundStaging）。② 几何：矩形取 `DWMWA_EXTENDED_FRAME_BOUNDS`（裸 `GetWindowRect` 每边多约 7px 不可见缩放边框，吸附框会比肉眼所见大一圈），失败回退 `GetWindowRect`；按 `GetDpiForWindow / 96` 折成逻辑点，与 `portable/screen.rs` 对显示器的折算同构，所以窗口矩形与该屏 `MonitorInfo::bounds` 可直接相减。③ 顺序：改用 `GetTopWindow` + `GW_HWNDNEXT` 的**真实 z 序**（最前优先）。两种直觉都实测不成立——按面积排会把被大窗盖住的资源管理器选成结果（系统设置压在 dist 资源管理器上，指针在重叠区，面积法选背后那个，`WindowFromPoint` 给的是设置窗）；`EnumWindows` 的枚举顺序也没有"按 z 序"的承诺（这台机器上第一个返回的窗口其实被 Chrome 压在下面）。`api::WindowBackend` 的契约随之写清"Windows 给 z 序、macOS 给面积升序"。④ 装配：`assembly::window_backend()` 按平台选实现，macOS / Linux 继续 `portable::window`（xcap），`portable/window.rs` 在 Windows 上不再编译。
  真机验收（3072×1920 @200%，用独立 ctypes 枚举逐条对账）：Chrome `110.5,53.5 1281×820.5` / 资源管理器 `5.5,0 925.5×545.5` / 系统设置（UWP，ApplicationFrameWindow）`164,105 1026×801.5` 三个窗口的矩形与独立枚举**逐条一致**；重叠区悬停高亮框与三者期望矩形**逐边差 ≤2px**（2px 外描边 + 抗锯齿），Chrome→设置窗切换正确（改 z 序前同一坐标会选中背后的资源管理器）。新增 1 条窗口枚举冒烟单测；`cargo check --workspace` 0 warning，`cargo test --workspace` 全过，`cargo clippy` 对新文件 0 告警。

- 2026-12-10（旋转后的虚线）：预览侧 `paint_annotation` 的旋转分支（矩形 / 椭圆）过去只画 `closed_line`，勾了虚线再旋转就退回实线；导出侧 `core::export::shapes` 早就是"先按旋转后的点切段"，于是预览与成品不一致（铁律："预览 = 导出"）。现在旋转分支也走 `paint_dashed`，椭圆虚线采样 48→64 与不旋转的虚线分支对齐。验收改成**可量化的断言**而不是看图：`editor/annotation.rs` 新增 2 条测试，用 `Context::run_pass` 取回这一帧的 `Shape` —— 实线必须是 1 个闭合路径、虚线必须 >30 个 `LineSegment`，且每个虚线端点都落在**旋转后**的四条边上（容差 1.5px；旋转 0.3 弧度时四角离轴对齐包围盒约 15px，画成未旋转的框会被抓住）。反向验证：把虚线分支临时改回实线，测试立刻以「虚线矩形应当切成很多段，实际 1」失败，恢复后通过。`cargo test --workspace` 全过（ui 40→42），`cargo check --workspace` 0 warning。

- 2026-12-10（Windows 抓屏换 DXGI 桌面复制）：`portable/screen.rs` 的 xcap/GDI 路径在 3072×1920 上实测**中位数 66.7ms**（min 65.4 / max 69.0，release，5 次），换成本机 `win/screen.rs` 的 DXGI Desktop Duplication 后**热路径 8.9ms**（同一台机器、同一块屏、release）。落地要点：
  ① 复用而不是重写：显示器枚举、快照组装、GDI 回退全部走 `PortableScreen::capture_monitor_grab` / `grab_monitor`（新增在 portable 层，Windows 与 macOS 共用同一份 Snapshot 组装）；D3D11 设备创建抽到 `win/d3d.rs`，录屏（WGC）与抓屏共用，不再各建一次设备。
  ② **黑帧**：新建的复制对象在桌面被合成进来之前会交付一张**全黑帧**（实测：`--capture` 冷启动抓到纯黑，框选背景整片黑）。处理 = 采样 32×32 判黑（<2% 亮点）→ 这次回退 GDI、**对象留着**；`prewarm` 在后台循环取帧直到拿到非黑帧，把这张黑帧消化在用户按快捷键之前。
  ③ **预热**：第一次建设备实测 66–94ms、首帧另算，所以启动时后台跑 `prewarm_capture()`（**不持锁**建设备/复制对象，最后只做一次赋值 —— 第一版把整个 grab 放进预热线程，用户抓屏时主线程在锁上等了 199ms，比不预热还慢）。
  ④ 降级：换屏、安全桌面、HDR/10bit、ACCESS_LOST、连续失败 3 次 → 一律静默回退 GDI，不弹错、不中断截图；`PADADA_DEBUG_CAPTURE=1` 打印走了哪条路与耗时。
  ⑤ 内存：staging 纹理（24MB）与复制会话按会话缓存，回到隐藏态时 `go_hidden → trim_working_set → flush_cache` 一起放掉。实测 RSS：设置窗 87.8MB → 单屏 4K 框选态 166.4MB → 按 Esc 回隐藏 **28.5MB**。
  验收：release 包常驻启动 → 移动鼠标 → 双击 Ctrl，日志 `DXGI 抓屏 8.91ms`，框选背景是真实桌面（截图确认）；`--capture` 冷启动走"黑帧→GDI 回退"，背景同样正确（截图确认）；新增 5 条单测（双候选矩形/分数缩放/坏 scale/黑帧判定/BGRA→RGBA 字节序）。`cargo test --workspace` 全过，`cargo check --workspace` 0 warning，`cargo clippy` 对新文件 0 告警。
  未做：macOS 端仍走 xcap，ScreenCaptureKit 抓屏未接（本机无法验收），已在 `docs/NEXT.md` 单列一条。

- 2026-12-10（抓屏默认改回省内存）：DXGI 桌面复制虽然把热路径压到 8.9ms，但它要常驻一个 D3D11 设备 + 一份复制会话：同一台机器实测框选态 **113.5MB → 162.4MB（+49MB）**，而且这份内存在设备存活期间 `drop` 也退不掉（实测：丢掉复制对象 162.4 不变、连设备一起丢仍是 162.4，只有 `SetProcessWorkingSetSize` 能刷走）。所以：
  ① **默认走 GDI**（113.7MB / 66.7ms），桌面复制改为 `PADADA_FAST_CAPTURE=1` **显式开**（162.0MB / 8.9–11.3ms，staging 改成用完即弃后每次多花 ~4ms）；
  ② 省内存模式下 `prewarm` 直接返回，不会在启动时偷偷把设备建出来；复制对象/设备只在开了开关时才存在，回隐藏态照样 `flush_cache`；
  ③ 没做成设置页开关：原版 padada 的界面里没有这一项，加一行会破坏「设置页与原版逐像素一致」（铁律六），所以走环境变量。
  验收：同一份 release 包，不设变量 `capture` 工作集 113.7MB（与改 DXGI 前的 113.5MB 一致）、设 `PADADA_FAST_CAPTURE=1` 为 162.0MB 且日志 `DXGI 抓屏 11.25ms`；两种模式框选背景都是真实桌面（截图确认）。`cargo check --workspace` 0 warning，`cargo test --workspace` 全过。

- 2026-12-10（双击 Ctrl 真修好）：用户三次反馈"快捷键没用"。定位到两个叠加的真因，都不是"热键没注册"：
  ① **左侧修饰键在 Raw Input 里报通用码**（左 Ctrl=0x11、左 Shift=0x10、左 Alt=0x12），具体码 0xA2/0xA0/0xA4 只有右侧带 E0 前缀才出现；`mod_bit` 只认具体码，所以默认的「双击左 Ctrl」一个边沿都收不到。现在通用码映射到左位（右位仍用具体码的另一个 bit），左右共用"是否按下"。
  ② **键盘 Raw Input 是进程级注册、后注册覆盖先注册**：热键线程原先在 `App::new` 起，与 winit 的 `EventLoop::build()` 抢时序，winit 会把键盘注册到自己那个隐藏窗口（它只用鼠标/设备事件）。现在热键线程改到**首帧**启动（一定在 `run_app` 之后），并用 `GetRegisteredRawInputDevices` 做归属守卫：每 4s 确认一次，被抢走立刻再抢回来。
  验收：`SendInput` 注入双击左 Ctrl → 日志 `hotkey Capture mode=Settings/Hidden` + 抓屏窗口出现（截图确认）；`Ctrl+Shift+4`（走 RegisterHotKey）本来正常，用它排除"热键线程挂了"。新增 5 条单测（通用码/右码/左右共用一位/注册表只认键盘项/无项）。排障开关 `PADADA_DEBUG_HOTKEY=1` 把每个原始按键写进 `%TEMP%\padada-hotkey.log`。`cargo test --workspace` 全过，`cargo check --workspace` 0 warning。
- 2026-12-10（预览描边与导出同形）：预览原来是"倒角 + 平头"（miter 上限砍到 1.0、不画线头），导出是 Round join / Round cap，画完一提交线头与拐角就变样。`ui::widgets::stroke` 现在按 tiny-skia 的几何拼：拐点内侧取两偏移线交点（前后段共用）、外侧补半径=半宽的圆弧扇面、开放路径两端加半圆；闭合轮廓另留 `paint_outline`（Miter，旋转矩形四角仍是尖角）。导出侧同步：实线一律圆头圆角，虚线仍平头（预览虚线是 `line_segment`）。
  验收（`crates/padada-ui/src/widgets/stroke/tests.rs`，5 条）：圆头两端各多出半宽；90° 拐角的圆弧被填满（倒角会在距角点 4.5px 处漏墨）；任意顶点不超出半宽；尖角轮廓仍是尖角；**预览 vs 导出**（90°/30° 折线 + 圆头）包围盒每边差 ≤1.5px、双向墨迹都在对方 1px 内、重心差 ≤0.5px。`cargo test --workspace` 186 条全过，`cargo check --workspace` 0 warning。

- 2026-12-10（放大镜实时镜片）：编辑器里的放大镜过去只是一个半透明圆 + 描边，拖动过程中看不见任何内容；导出侧却早就是"以圆心为轴放大"（`core::export::shapes::draw_magnifier`）。现在预览与导出同一条算式：
  ① `paint_annotation` 增加画布纹理参数 `Option<CanvasTexture>`（纹理 id + UV 矩形），`EditorView` 由 app 注入当前预览纹理；拖动选区（画布换成冻结帧）时为 None，镜片退回原半透明底，**不采样错的内容**。
  ② 镜片用 48 段圆 mesh 采样：`源点 = 圆心 + (屏幕点 − 圆心) / zoom`（zoom 下限 1.2，与导出一致），UV 由源点映射到 `image_rect`；贴边时 UV 夹在画布内，不串纹理。
  ③ 环宽规则收口到 core：新增 `core::annotation::magnifier_ring_width_px`（线宽 ≥2 图片像素），导出与预览共用；预览再按 `[1, radius/4]` 夹一次，避免小镜片被环盖死。
  ④ 环贴**圆内沿**、外圈反色 hairline：egui 的 `circle_stroke` 画在圆外（`PathStroke::outside`），圆心半径必须传 `radius-ring`、hairline 从 `radius` 起画。第一版按"居中描边"写成 `radius-ring/2`，实测环一半长在镜片外、白 hairline 夹在红环中间（截图可见），已修并加断言 `ring_sits_inside_lens_and_hairline_outside` 钉死。
  ⑤ 反色 hairline：环色亮 → 深线（黑 α150），环色暗 → 亮线（白 α200）。
  验收（release，3072×1920@200%，`--capture --capture-rect=553,346,1966,1075` 直接进编辑器，SendInput 合成拖拽）：**按住不放**截图为 `docs/magnifier-live-lens.png`（镜片内已是放大的画布内容，不再是空圈）；物理像素量测：镜片中心 (1100,800)、半径 200px、环带 x=900..915（= `[radius-ring, radius]`，16px = 8pt）、外圈 hairline 在 x=898..899；镜片内 115,781 个像素与"下方原图按 2 倍缩放"逐点比较平均差 29.8（三通道和，主要来自整数采样在字形边缘的 1px 位移），与**烘焙后的成品**逐点比较平均差 7.0 —— 拖动中的实时镜片与提交后的烘焙结果基本一致。新增 6 条单测（圆心采样 / 2 倍放大 / UV 夹取 / 无纹理回退 / 环宽夹取 / 环与 hairline 内外位置）+ core 的环宽函数。`cargo test --workspace` 全过（ui 53→59），`cargo check --workspace` 0 warning。

- 2026-12-10（放大镜取样点脱离镜片）：对齐 CapCap 的 `MagnifierAnnotation.sourceCenter`：
  ① `Annotation` 新增 `source: Option<Pt>`（图片像素，serde default）：放大镜取样的画布点；None = 经典放大镜（取镜片圆心）。
  ② 拖动镜片本体走新方法 `move_by`（鼠标拖拽 / 方向键微调）：第一次拖动把取样点钉在当时的镜片圆心
     （CapCap 的 `translatedPreservingSourceFocus`），之后镜片移走、取样点留在原处；裁剪 / 画布原点变化仍走 `translate`
     （取样点跟着坐标一起走），两条语义分开、不合并。
  ③ 导出 `draw_magnifier` 改成按取样点开「取样窗口」（边长 2·radius/zoom，取样点夹在画布内）再以取样点为轴放大；
     取样点脱离镜片（距离 > 半径 + 指示圈半径 + 2）时画连线 + 指示圈。几何只在
     `core::annotation::magnifier_source_geometry` 一份，指示圈半径 `(半径×0.28).clamp(24,48)` 图片像素
     （= CapCap 的 12–24pt 在 2x 屏上的像素值）。
  ④ 预览用同一份几何画连线 + 指示圈；镜片 mesh 的采样中心改成 `to_screen(source)`。
  ⑤ 命中测试把指示圈算进这条标注（点它 = 选中镜片，不会被当成空白去画新标注）。
  验收：release、3072×1920@200%，`--capture --capture-rect=553,346,1966,1075`，先造一颗 400×400 镜片（中心 1100,800），
  再切「选择」把它拖到 (1550,1150)：成品截图 `docs/magnifier-source-focus.png`——镜片里仍是原处的内容，
  取样点处出现小圆圈 + 连线。逐像素：镜片移动后 = 移动前同位置内容（平均差 2.56，三通道和，111,009 px），
  而新位置**下方**的原始画面与镜片内容平均差 29.29（10,687 个像素差 >60）→ 证明保留的是取样点内容，不是"跟着镜片走"。
  新增 8 条单测（钉取样点 / 近心不画指示器 / 坐标平移跟随 / 指示圈命中 / 指示圈半径 / 导出按 source 采样+连线+指示圈 /
  预览 mesh 跟 source / 旋转随画布转）。`cargo test --workspace` 全过（core 100、ui 60），`cargo check --workspace` 0 warning。
  未做（下一步）：**拖动取样圈本身**（CapCap 的 source handle；拖到镜片中心 8px 内重置为 None），已列进 `docs/NEXT.md`。

- 2026-12-10（放大镜取样圈可拖动）：CapCap 的 source handle 落地：
  ① core 新增 `Annotation::drag_source(p, reset_distance)`（取样点移到指针处；离镜片圆心不足阈值时重置为 None，返回是否变化）
     与 `magnifier_source_hit`（指示圈半径 + 容差，或距连线 ≤ max(容差, 6)），`hit_test` 复用后者。
  ② 手势阈值按**屏幕点**给（8pt，CapCap 的 `sourceResetDistance`），app 用 `8.0 / map.scale` 折成图片像素再交给 core；
     指针同时夹在文档范围内。
  ③ app 新增 `Drag::MagnifierSource { id }`：Select 工具按下时，若命中这颗放大镜的取样圈/连线就进入它，否则才走「移动标注」。
  ④ 预览与导出**不用改**：两者早就用 `magnifier_source_geometry` 画连线 + 指示圈、采样中心读 `source`。
  验收：release、3072×1920@200%，造镜片（中心 1100,800）→ 拖到 (1550,1150)（取样点钉在原处）→ 再把指示圈从 (1100,800)
  拖到 (1980,640)：镜片里显示 (1980,640) 处 "the toolbar outside still…" 的放大片段（`docs/magnifier-source-handle.png`）；
  逐像素与「按 2 倍采样 (1980,640)」平均差 5.55，与「镜片正下方内容」平均差 20.45。
  再把它拖回镜片中心释放 → 指示圈与连线消失、取样回到镜片下方。
  新增 2 条单测（drag 移动 / 重置 / 无变化返回 false；取样圈命中含连线）。`cargo test --workspace` 全过（core 102、ui 60），
  `cargo check --workspace` 0 warning。

- 2026-12-10（横竖屏切换后浮动条互不遮挡）：用户报「旋转画布（横屏↔竖屏）后外面的工具栏互相遮挡」。根因不是某一处偏移，而是**四条浮动条各算各的**：右侧动作栏底沿贴选区底、主工具栏在选区下方放不下时贴屏幕底，竖屏窄高选区（转 90° 后 582×960）两者必然重叠（实测动作栏深色带 1342..1909px 压在工具栏 1794..1901px 上，重叠 107px）；选区很矮时动作栏比选区还高，还会压到对侧的样式条；展开的调色盘只看屏幕上下有没有空间，不看工具栏。
  ① 新增 `padada-ui::editor::bars`（纯几何、不碰 Ui）：`layout_bars(full, anchor, sizes)` **一次算完**五块（工具栏 / 动作栏 / 竖栏 / 样式条 / 调色盘）的位置，按重要性依次落位，后落位的对已落位的做竖向避让。
  ② 避让不是「撞一个挪一个」——两条相邻条之间可能只剩十几点缝，逐次挪会把矩形推进缝里、同时压住两边（实测样式条会在两行工具栏与动作栏之间来回弹）。做法是**先列候选再挑**：原位 + 每个遮挡物的上/下沿 + 屏幕上下边，取「不碰任何一条且离原位最近」的那个。
  ③ 动作栏被让开时整条上移（底沿停在工具栏上方 6pt），不横移：横移会破坏「贴住选区右边」的语义。
  ④ 调色盘收进同一次布局，样式条 + 调色盘 + 动作栏同时展开也不会互相盖住。
  ⑤ 底部快捷键提示的避让对象改为「工具栏 + 所有已落位的条」（动作栏现在可能被挪到上方）。
  ⑥ 常量进 `layout::editor::SCREEN_MARGIN`(8) / `BAR_GAP`(6)；`paint_action_bar` 改为接收算好的矩形，尺寸由 `action_bar_size` 单独负责（槽高压缩逻辑不变）。
  验收：release、3072×1920@200%，`--capture --capture-rect=0,0,3072,1862` 进编辑器 → 按 R 选矩形（让样式条出现）→ 点旋转。改前动作栏 1342..1909px、工具栏 1794..1901px（重叠 107px）；改后动作栏 1210..1777px、工具栏 1794..1901px（净空 17px）。展开调色盘再旋转同样不相交。对照图 `docs/editor-bars-portrait.png`。
  新增 5 条单测（横屏/竖屏/矮宽/高窄/极小选区 × 单行/两行工具栏、960×1500 竖屏窗口、调色盘、动作栏必须让到工具栏上方、工具栏仍按「下方→上方→贴底」落位），断言任意两条不相交且不出屏。`cargo test --workspace` 全过（ui 60→65），`cargo check --workspace` 0 warning，改动文件 clippy 0 告警。

## 已知差异待修（铁律六·12）

| # | 位置 | 实测（我方） | 期望（原版） | 来源 | 状态 |
|---|---|---|---|---|---|
| D1 | 侧栏面板底色 | 纯灰，无壁纸透色 | 深蓝渐变（vibrancy + 壁纸） | ref 04/07 | ⬜ 只能近似，待定取舍 |
| D2 | 滚动条 handle 长度 | 94..254（161） | 93..258（166） | ref 07 | ⬜ 差 3%，取决于内容总高，可接受 |
| D3 | 通用页卡片底色 | (42,46,55) | (42,44,53) | ref 04 | ⬜ 差 2，待校 |
| D4 | 下拉框宽度 | 98 | 98 | ref 04 | ✅ 已对齐 |
| D17 | 编辑器画笔预览 | 旧预览的短折返比导出向左多 31px，活动笔迹会重复绘制 | 短折返和交替转向的预览与导出边缘在 1px 邻域内吻合，活动笔迹绘制一次 | `preview_matches_export_ink`（7 组，含急折返/原路折返/连续换向）、`self_crossing_stroke_covers_the_crossing_once` | ✅ 已对齐（预览改用 `core::export::stroke_outline` + lyon 非零环绕填充；500 点重建 mesh 实测 0.72ms） |
| D5 | 顶栏显示器 pill 位置 | x 14..60 | x 14..60 | ref 04 | ✅ 已对齐 |
| D6 | 侧栏 12 个导航图标形状/线宽 | 按真机 8 倍放大逐项改：细线描边 1.4–1.6、键盘=扁框+4 横点+空格条、截图=方框+右下 L、录制=环+实心圆点、历史=时钟、文件=描边文档+折角、图床=实心云+挖空上箭头、退出=电源环；tint 全部改为真机取色 | 选中胶囊 #8FA9E6、选中 chip 上 124,155,226 → 下 84,124,218 | `/tmp/cmp_nav_final2.png` | ✅ 已对齐（可见 8 项） |
| D7 | 工具栏 30 个图标 | 画布 `ICON_SIZE = 18`（由真机墨迹最宽 18px 反推，不是 16 网格），统一笔画 W=1.0，圆角多边形走公共 `round_path/round_poly`。第 1 行：矩形/椭圆/斜线/箭头/A 字/马克笔/聚光(填充块+外描边夹暗缝)/马赛克 4×4 圆环/橡皮(旋转 45° 圆角矩形+分割线)；第 2 行：序号圈/大号 Aa/实心笑脸/描边图片框+实心山/长滴管/放大镜/方框+绕右上弧箭头/大星左下+小星右上/括号+淡棋盘；第 3 行：描边气泡+三横一竖/双实心气泡(左 A 右星)/圆弧撤销/圆弧重做/四向箭头；侧栏：滚动括号/描边云+实心箭头/托盘/图钉/录制/关闭/确认 | 逐格 ink bbox 实测：宽高与真机差 ≤2px | `/tmp/D7_ALL2.png`（3 行 23 格 · 3x，上=Padada 下=ccwin） | 🟡 主工具栏 23 格已逐格精修到 ±2px；残余：撤销/重做弧的曲率偏扁、双气泡内 A/星在 18px 下仍略糊、旋转方框+弧比真机小半格。侧栏 7 个悬浮条图标未做本轮复核 |
| D8 | 工具栏页「其他编辑操作」按钮底色 | (60,65,75) | (64,67,74) | /tmp/tb2.png | ⬜ 差 4，待校 |
| D9 | 编辑器/遮罩里 3 处自绘文字仍用 `Align2::CENTER_CENTER` | 行盒居中（8pt/12pt 会偏 1–4px） | 墨迹居中 | 代码扫描 | ⬜ 待编辑页验收时统一改 `widgets::text_ink_centered` |
| D10 | 预览缩略图里的迷你图标细节 | 预览条用独立的 `MINI_BTN−4` 尺寸（**不复用**主网格 `ICON_SIZE`），但仍与主网格共用同一套 18px 网格坐标，10px 下笔画偏碎、点阵类图标会粘 | 真机是矢量等比缩放，轮廓更整 | `/tmp/PREVIEW_CMP.png` | ⬜ 待做：为 10px 档出一套笔画/间距覆盖表 |
| D11 | 开关形状 | 全站统一 44×20 轨道 + ⌀16 圆把手 | 真机按 controlSize 分 34×20 圆把手 / 42×21 胶囊把手 | 用户反馈 2026-12-07 | ✅ 有意统一（产品决定：同页开关形状必须一致） |
| D12 | 编辑器右侧竖排动作栏 | 保存/钉图/取消/确认在右侧竖栏（长截图/上传/录屏置灰） | padada 是选区右侧竖排（保存/钉图/×/✓ 等 7 项） | padada `images/editor.png` | ✅ 已对齐（2026-12-07） |
| D13 | 编辑工具栏工具集 | 底部工具栏改为渲染 `settings.toolbar.primary`（默认 23 项，顺序与 padada 一致）；已接行为：矩形/椭圆/直线/箭头/画笔/荧光笔/聚光灯/马赛克/橡皮/序号/文字/取色/撤销/重做/旋转/保存/钉图/取消/确认/移动选区；置灰：表情/插入图片/放大镜/美化/裁剪/文字识别/翻译；侧栏渲染 `side`（默认滚动截图/上传/保存/钉图/录制/取消/确认） | padada 同一份布局 | padada `images/editor.png` + 设置页工具栏模型 | 🟡 布局已对齐；7 个工具行为待实现 |
| D14 | 通用页侧栏第 7 行回归锚点 | 深浅两套实测 y=446..459 | `ui_check.py` 基准 y=462..472 | `/tmp/padada_check_general_dark.png`、`/tmp/padada_check_general_light.png` | ⬜ 原始 `master` 也有此差异，待对照原版判断是布局还是量测口径 |
| D14 | 旋转后再拖选区手柄 | 会把底图重新从冻结帧裁切，旋转结果丢失 | 旋转应作为画布编辑保留 | 本轮实现 | ✅ 旋转已纳入文档撤销栈；拖手柄重裁仍会以冻结帧为准，属已知交互取舍 |
| D16 | 预览描边 vs 导出 | 倒角 + 平头，与导出的 Round/Round 差半格 | 同形（圆角连接 + 圆头） | 本轮 | ✅ 已对齐（7ba1fc7→27869b4，含 5 条回归测试） |
| D18 | 放大镜取样圈拖动 | 指示圈与连线可拖动（`Drag::MagnifierSource`）：取样点跟指针走，拖到镜片圆心 8pt 内重置为经典放大镜；阈值按屏幕点折算成图片像素 | CapCap：同左（`sourceResetDistance=8`、命中区 = 指示圈半径 + 5 / 连线 6） | `docs/magnifier-source-handle.png` | ✅ 已对齐（`bc1fd15`，逐像素验收见 changelog） |
| D15 | 编辑器工具栏度量 | 高 40pt、列距 38pt、图标墨迹 15.5pt、圆角 8pt、与选区间距 7pt（实测 76/80/31/16/13px @2x） | 同左（padada editor.png 实测） | padada `editor.png` | ✅ 已对齐（2026-12-07） |

- 2026-12-05（工具栏页拖拽重排）：`core::toolbar::ToolbarLayout::move_to(item, section, index)` —— 先移除后插入，拖回原位返回 false 避免无谓落盘（2 条单测：移除后再插不差一位、跨段总量守恒）；`ui::tool_grid::slot_index_at(local, columns, count)` 为全项目唯一落点算法（1 条单测覆盖 7 种边界）；格子改 `Sense::click_and_drag()`，被拿起的那格画空位；落点段在**段级别**收集（空段也能当落点，隐藏段才有意义）；`SettingsView` 新增 `toolbar_drag: &mut Option<ToolbarDrag>`，落点每帧写入、松手帧读它提交 `SettingsAction::ToolbarLayout`；拖拽中画 2px accent 插入线 + Tooltip 层浮起格；拖到任何段外松手 = 取消，Esc/失焦丢弃不落盘。CGEvent 实测三场景（同段索引 4、主→侧索引 1、主→隐藏索引 0）全部成功且总量守恒 30；`cargo build` 0 error 0 warning，23 + 30 单测全过，`ui_check` 12 项全绿。
- 2026-12-05（工具栏页右键菜单）：新增公共组件 `ui::context_menu`（全项目唯一弹出菜单实现，自绘而非 `egui::Popup`：真机是无描边无分隔线的纯色圆角块）。几何全部实测自 padada 1.7.27：菜单 **96×56**、行盒 24、上下留白 4、文字墨迹左内边距 16、圆角 10、字号 13、相对右键点偏移 (+3,-5)；新增 `Palette::popup_bg`(#292A2F) / `popup_hover`，并把此前漏登记的 `tool_*` / `preview_*` 一并补进 `set()`（换肤才改得动工具栏页）；新增 `widgets::text_ink_left`（左对齐 + 按墨迹垂直居中，替掉会让中文偏上 2~3px 的 `Align2::LEFT_CENTER`）。交互：右键工具格 → `SettingsAction::ToolbarMenuOpen` → app 存 `ToolbarMenu` → 下一帧 Foreground 层弹出；两项「录制快捷键 / 清除快捷键」；点项 = 对应动作并关闭；点别处 / Esc 关闭（Esc 用 `consume_key` 吃掉，不再连带关设置窗口）；菜单靠近窗口边缘自动翻转。实测：右键→录制→按 F 得到 `tool_shortcuts={"rectangle":"f"}` 且角标变 F；右键→清除 角标回 N/A；点别处关闭；Esc 只关菜单窗口不关。菜单框与真机差 ≤1px（文字宽因字体栅格差 1~3px）。`cargo build` 0 error 0 warning，23+30 单测全过，`ui_check` 全绿。
- 2026-12-05（工具栏页录制态）：真机实测录制态三件套 —— 格子外圈 **2px 绿描边**（色 (96,209,117)，画在格子内侧 x=288,289 / 320,321）、角标底换绿 (75,107,86)、角标内容换成**两个**点（x≈303/306，直径 2px，badge 中心 304.5）；不是三个点，也不是闪烁动画（两次间隔 0.4s 截图完全一致）。落地：`Palette::tool_rec_stroke` / `tool_rec_badge`（两套皮肤 + `set()` 都补齐），`tool_grid::show` 增 `recording: Option<ToolbarItem>`、`paint_tile` 增 `recording: bool`；录制态**不画 1px 灰描边**（否则绿框外漏灰线）。实测绿框 bbox 288..321 与真机逐像素一致，圆角起始差 ≤1px。`cargo build` 0 error 0 warning，23+30 单测全过，`ui_check` 全绿。
- 2026-12-05（截图与贴图页）：新增公共滑杆控件 `ui::slider`（全项目唯一滑杆实现，`Style::Tickmarks` 7 刻度 NSSlider 外观 / `Style::Plain` 蓝填充 SwiftUI 外观；`show_in(ui,id,rect,..)` 用 `ui.interact` 绝对定位，**不动父 Ui 光标**）；`theme` 新增 6 个滑杆色与 `text_dim` 校正到真机 secondaryLabel (170,171,174)；`Settings` 新增 `countdown_secs/window_shadow/shadow_size/pin_all_spaces`。页面纵向锚点逐行实测：卡片 94..207 / 220..504 / 517..577、间隙 13、分隔线 y=286、滑杆轨道中心 144.5 与 329.5、刻度点 7 个 x=347..688（间隔 56.83、起点=轨道左+59）、开关 42×21 胶囊把手（与通用页 34×20 圆把手**不同**，真机就是两种 controlSize）。预览插图 x288..690 y347..467、小窗口 210×63（标题栏 15px #F1F1F1 + 纯白内容区）、投影向下 8 层 alpha 40→5。拖滑杆/点开关实测：`shadow_size` 55、`countdown_secs` 20、`window_shadow` false 全部落盘。`cargo build` 0 error 0 warning，23+33 单测全过，`ui_check` 12 项全绿。
- 2026-12-05（侧栏材质）：把侧栏从单色灰改为真机 vibrancy 的近似。实测暗色面板为**竖向渐变** (41,56,78)@y70 → (35,49,69)@y510；顶栏是**横向**渐变 (35,42,55) → (28,34,46)，且比窗口底暗一档；选中胶囊是**纯色** (84,124,218)（此前误用 (143,169,230)）；卡片描边独立成 `card_stroke` (63,64,73)（原来借用 stroke_subtle，暗 9）。公共实现：`widgets::paint_gradient`（竖/横共用的唯一 mesh 实现）+ `paint_corner_arcs` 削角 + `theme::mix` 插值；Palette 增 `panel_side_top/bottom`、`titlebar_bg/titlebar_bg_right`、`card_stroke`，换肤键 `panel_side` 兼容映射到上端。分组分隔线按实测重校：内缩 10→36px、纵向 -2px（真机 x65..188 / y212）。验收：9 个采样点 cap vs mine 全部 ≤1 差；12 页逐页截图侧栏无错位；`cargo test` 23+33 全过；`ui_check` 深浅两套全绿（顺带修了脚本把顶栏当窗口底导致的面板边界误判）。

## 侧栏导航图标（✅ 已完成 2026-12-05）

原版是 AppKit 应用，12 个导航图标全部为 SF Symbols。我方第一版按截图手绘近似，
逐项 8~10 倍放大比对后有 3 个明显错形（齿轮、图床云、截图与贴图），且整体笔画偏粗一档。

改法：`tools/gen_symbols.py` 在 macOS 上把符号预渲染成白色 alpha 蒙版 PNG
（`crates/padada-ui/assets/symbols/`，15pt / regular / 30px=2x），运行时上传纹理 + tint 着色。
位图与平台无关，Windows/Linux 共用。

验收：
- 齿轮 ink bbox 与真机完全重合（x47..59 vs 47..60，y67..80 一致）；
- 9 个可见图标的形状逐项与真机一致（crop 交叉方向、云的箭头、键盘/时钟/文档/power）；
- `cargo test --workspace` 23+33 全过；`tools/ui_check.py` 深/浅均 ✅；
- 12 页侧栏无错位。
## Z. 原生录制与声音

| # | 功能 | 原版/目标行为 | 归属 | 状态 |
|---|---|---|---|---|
| 90a | Windows 原生无声区域录制 | 在 Windows 交互桌面用 `padada.exe --capture` 框选单屏区域，录制 3–5 秒，点击停止并回放 MP4，核对 H.264、尺寸及实际时长 | platform::win::record + app::recording | 🟡 当前工作树通过 Windows x64 MSVC 全目标交叉检查，成功链接 `padada.exe`。历史 Windows 会话的测试画面 H.264/MP4 封装通过，显示器采集曾返回 `0x80070005`，真实显示器采集待验收 |
| 90b | macOS 原生区域录制（ScreenCaptureKit） | 框选单屏区域，停止并保存 H.264 MP4。分别开关系统声音，播放测试音并检查 AAC 轨 | platform::macos::record + app::recording | 🟡 macOS 26.3 已分别跑通无声和有声的框选、停止、手动保存。有声样片为 380×284、约 3.96 秒，AAC 音轨中检出 440 Hz 测试音。macOS 15 起可用，画面包含鼠标光标 |
| 90 | Windows 原生录制（WGC + Media Foundation） | H.264/AAC MP4 和 GIF，系统声音与麦克风，Win10/11 真机验证 | platform::win::record | 🟡 无声、系统声、麦克风和双路混音的 H.264/AAC MP4 已接，画面包含鼠标光标。GIF 未接。框选回放仍待验收（历史采集曾返回 `0x80070005`） |
| 91 | 原生收音与混音 | Windows WASAPI Loopback；两端支持系统默认/指定麦克风，校验双路混音和长录音画同步 | platform::record | 🟡 Windows 系统声与麦克风已混成一条 AAC。macOS 麦克风和长录音画同步仍待接 |
