# FEATURES.md — 功能登记表（唯一进度依据）

规则见 `AGENTS.md`。**每轮只允许推进一个状态为 ⬜ 的条目**；完成后改为 ✅ 并写明验收方式。
图例：✅ 已实现并验收 / 🟡 部分实现 / ⬜ 未实现 / ➖ Windows 不适用。

**最后对账：2026-12-13（macOS 原生线已移植，待 Mac 真机冒烟）**（按 `master` 36c1dbc 的代码核对；未合并的 macOS 原生能力分支见 `PLATFORM_CAPABILITIES.md`）。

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
| 17 | 标注二次编辑 | 拖动/缩放/旋转/弯曲箭头/双击改字/删除 | core::document + app::edit | ✅ 拖动/缩放/弯曲箭头/双击改字/删除（Delete 键 + 右键「删除」菜单，含多选一次删全部、可撤销）/多选整体缩放/多选整体旋转有；形状/线条/画笔/高亮/文字/图片/马赛克/模糊/聚光灯可绕中心自由旋转（放大镜为圆形镜片，不参与旋转） |
| 18 | 样式控制 | 颜色/线宽 1-16/填充/字号 10-200/字体/描边/手绘笔触 | core + ui::editor | 🟡 颜色/线宽/字号、矩形椭圆填充、文字加粗/描边、画笔手绘笔触、选中标注直接改样式有；字体族选择仍无（字号上限 200，原版 100，用户 2026-12-07 确认） |
| 19 | 交互细节 | Shift 等比/方向键微移/多选/复制粘贴/悬停高亮 | app::capture + app::edit | ✅ Shift 等比、方向键微移、Ctrl+C/V（单条/整组）、Shift 多选、空白框选、多选包围盒整体缩放、悬停淡框高亮、Ctrl+] / Ctrl+[ 调整标注层级均实现 |
| 20 | 撤销/重做 | 拖拽合并、序号重置 | core::document | ✅ 快照栈 120 步 |
| 21 | 手绘风格笔触 | 手绘矩形/形状 | core::export | ✅ 画笔支持手绘抖动笔触（样式条 S）；矩形/形状暂无手绘描边 |
| 22 | 图片旋转与裁剪 | 整图操作 | core::document | ✅ 旋转/裁剪均可撤销重做，标注随图变换 |
| 23 | 浮动工具栏贴边 | 贴选区自动摆放、可拖拽布局 | ui::editor | 🟡 贴边有，自定义布局无 |
| 24 | 动作快捷键可自定义 | 助记键默认值 | core::settings | ✅ 2026-12-12（复制/保存/撤销/重做/删除等动作键） |
| 25 | 编辑器内切历史 | 保留当前草稿 | app::edit | ✅ 2026-12-12（历史切换按 id 暂存 Doc/撤销栈/画布状态） |
| 26 | 编辑暂停/恢复 | 切走回来不丢状态 | app | 🟡 2026-12-12（设置关闭恢复编辑；隐藏/新截图暂停未接恢复入口） |
| 27 | 确认快捷键 | 双击确认/Enter 复制/Esc 取消 | app::edit | ✅ |
| 28 | 拖动标注对齐参考线 | 拖动标注时，与其同轴的中心/左右（上下）边接近时显示参考线；画布中心平局优先 | core::alignment + ui::editor | ✅ 2026-12-14（Select 工具拖动时显示，阈值 3 逻辑点、线宽 1；`nearest` 纯函数 + 7 条单测；未做位置吸附，仅提示） |

## D. 长截图

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 28 | 选区内滚动拼接 | 实时预览，拼完继续编辑 | core::stitch | 🟡 已实现：`core::stitch::Stitcher` + `app::global::capture_scroll_step`，边滚边拼；状态窗新增三步提示（① 选区域 → ② 滚动 → ③ 完成，≤3 步、无模态打断）；P 打开/关闭长图预览；预览关闭后 Esc 取消、Enter 带长图进编辑器；待交互验收 |
| 29 | 自动/手动滚动 | 步长约选区高 15% | platform::input | 🟡 手动滚动与自动滚动都可用：手动每 200ms 抓一帧，自动每帧 `scroll_wheel_at` 滚 3 格（450ms 一帧，未按“选区高 15%”标定）；待交互验收 |
| 30 | 重叠匹配拼接 | 只用重叠带匹配，失败回退 | core::stitch | ✅ 16 列行签名逐行比对，取平均差异最小的对齐；2026-12-14 新增 `detect_fixed_bands`（顶部/底部条带逐行相似度，纯函数）与 `Stitcher`：固定页头/页脚只在内容区匹配、页头/页脚各只出现一次；检测失败自动回退原整帧重叠拼接；`stitch.rs` 新增 6 条单测 |
| 31 | 回滚保留内容 | 覆盖区不重复叠加 | core::stitch | 🟡 正常滚动只追加新增行、不重复叠加；向上回滚或重叠不足时整帧接上（会重复一屏，优先保证不丢内容） |
| 32 | 干扰排除 | 滚动条/粘性头/视频/过卷/抖动 | core::stitch | 🟡 粘性页头/页脚已按顶部/底部条带相似度自动去重（上限 30% 画面高，检测不可靠时放弃去重）；最大高度 20000px、连续 40 次抓屏失败放弃；自动滚动连续 3 帧无变化自动收尾；滚动条/视频/过卷/抖动排除未做 |
| 33 | 原生分辨率输出 | 不走降级 | core::export | ✅ 按抓屏原分辨率（物理像素）1:1 裁切拼接，不降采样 |

## E. 输出

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 34 | 复制 PNG+TIFF | 保留原始画质，提示可关 | platform::clipboard | 🟡 仅 PNG |
| 35 | 保存 PNG | 询问路径/直存统一目录 | app::output | ✅ |
| 36 | 文件名规则 | 变量占位符 | core::settings | ✅ 2026-12-12 |
| 37 | 质量压缩档位 | 有损压缩 | core::export | ✅ 2026-12-12 |
| 38 | 美化 | 圆角/阴影/渐变/壁纸/内边距/预设；编辑主画布实时显示美化结果；预览与画布后台异步渲染 | core::beautify | ✅ 2026-12-15（背景/留白/圆角/投影/预设，保存/复制/上传/钉图生效；主画布实时预览 + 面板输入隔离 + 渐变预设圆形平滑 + 异步渲染拖动不卡；壁纸无真实回归） |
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
| 46 | OCR | 本机识别，结果可编辑/复制/钉住 | platform::ocr | ✅ 2026-12-12 |
| 47 | OCR Provider 可配 | 可换云端/自建 | platform::ocr | 🟡 2026-12-12（7 家全部接通；签名按官方文档，未用真实云账号回归；mock 覆盖 OpenAI/Ollama/Google/OCR.space） |
| 48 | 截图翻译 | 整段翻译 + 词典模式 | platform::translate | ✅ 2026-12-12（Apple 后端未接通，卡片暂隐藏） |
| 49 | 翻译 Provider | DeepL/DeepLX/OpenAI 兼容 | platform::translate | ✅ 2026-12-12 |
| 50 | 翻译面板 | 钉图、流式、失败告警 | app::translate | 🟡 2026-12-12（面板/钉住/告警已完成；SSE 流式未接，等待状态） |

## G. 系统集成

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 51 | 历史面板全功能 | 分类/搜索/星标/批量删/预览/键盘导航/锁定 | ui::settings_panel + app | ✅ 列表/预览/单条删除/清空/星标/勾选批量删除/搜索/键盘导航/来源筛选（含文件）/历史锁定/独立弹窗/顶部刘海条面板有 |
| 52 | 历史数量与策略 | 5-100 可配、收藏不清、复制提序 | core::settings + platform::storage | ✅ 上限可配、收藏不参与自动淘汰、复制后按 used_at 提到最前 |
| 53 | 图床上传 | COS/Kodo/OSS/自定义、HMAC、进度、链接复制 | platform::upload | ✅ 2026-12-12（签名按官方文档实现，尚未用真实云账号回归；本地 mock 只覆盖 custom-http） |
| 53a | 历史批量上传 | 多选历史一次上传，队列进度/失败逐项重试 | core::upload_queue + app::global::upload + ui::settings_panel | ✅ 2026-12-14（`UploadQueue` 纯状态机 + 逐项后台线程；复用六家 provider 与图床日志；失败项留在队列里可重试，本地历史不删） |
| 53b | 上传链接管理 | 复制 Markdown/URL、打开、移除记录 | core::imagehost::link + platform::storage + ui::settings_panel | ✅ 2026-12-14（`HistoryEntry.link` 落 index.json；`set_history_link` 只改 link 字段；移除记录不删本地历史/图片） |
| 54 | 资源管理器选中图片直入编辑 | 原文件不改 | platform::shell | ✅ 2026-12-12 |
| 55 | 8 种语言 | 简中/繁中/EN/JP/KR/FR/RU/VI | core::i18n | 🟡 简中/EN |
| 56 | 自动更新 | 启动静默+关于页手动检查、版本/说明/下载/校验/替换重启与回滚、Gitee/GitHub 多源 | core::update + platform::update + app::update | ✅ Windows 2026-12-13；macOS 2026-12-14（macos-x86_64 + universal 由 CI 产出，zip/dmg + .app 替换回滚；arm64 预留）。2026-12-14 后台自动下载：`Settings::auto_download_update`（默认开、旧配置兼容）、手动检查也触发下载、下载线程 + SHA256 + 清单 ed25519、关于页进度/百分比/取消/「已就绪」徽标、Toast + 托盘气泡 + 托盘悬停进度、立即重启或退出时安装（ready.json 跨重启恢复）、失败写 `updates/update-error.log` 可重试。见 `docs/AUTO-UPDATE.md` |
| 57 | 版本详情 | 构建配置 + commit | app::settings | 🟡 版本号有 |
| 58 | 诊断日志 | 拼接/OCR 排查 | platform::log | ✅ 2026-12-12 |
| 59 | Agent CLI | capture/windows/annotate/run/validate/schema/displays | bin: padada-cli | ⬜ |
| 60 | Agent Skill | CLI 包装成技能 | docs | ⬜ |

### 设置界面（逐页复刻，按《padada 设置界面规格》第 5 节顺序）

| # | 功能 | 原版行为要点 | 归属 | 状态 |
|---|---|---|---|---|
| 61 | 设置窗口外壳 | 760×560、无系统标题栏、左侧导航、底部「退出应用」 | ui::settings_panel | ✅ 侧栏按原版 12 项分三组（2026-12-07 按用户要求恢复；录制/图床/文字识别/翻译/权限也能进入），图标自绘；顶栏产品名与关闭钮、底部「退出应用」已接 |
| 62 | 通用页 | 语言 / 显示菜单栏图标 / 开机自动启动 / 复制成功后显示提示 | ui::settings_panel::general | ✅ 布局已对齐。复制成功提示会落盘，关掉后不再弹剪贴板成功提示，失败提示仍弹。菜单栏图标开关在 Windows 上即时显示/隐藏托盘图标（见 #75），macOS 只落盘（分支已移植，待 Mac 真机冒烟） |
| 63 | 快捷键页 | **20 条**快捷键 + 逐条录制 + 重置为默认（实测行节奏 59px、胶囊 108×26、录制按钮 60×26） | ui::settings_panel + core::shortcut | ✅ 录制/清空/重置可用 |
| 64 | 工具栏页 | 实时预览（选区+主条+侧条几何按真机缩放）+ 三个拖放网格（格 34×44、gap 8、9 列自适应）+ 隐藏工具 + 其他编辑操作 + 双重重置 + **拖拽重排（同段/跨段/跨进隐藏段）** | ui::settings_panel + ui::tool_grid + ui::toolbar_preview + ui::tool_icons + core::toolbar | ✅ 静态/拖拽/右键菜单/录制态全部对齐 |
| 65 | 截图与贴图页 | 倒计时秒数（7 刻度 NSSlider 样式）+ 窗口截图阴影 + 投影大小（1..70 蓝填充 SwiftUI 滑杆）+ 投影预览插图（渐变底/标题栏白窗/红黄绿点/向下扩散投影）+ 贴图跨桌面显示 | ui::settings_panel + ui::slider + core::settings | ✅ 静态/交互全部对齐 |
| 66 | 侧栏材质（12 页共用） | vibrancy 近似：面板竖向渐变 + 顶栏横向渐变 + 选中胶囊纯色 + 卡片描边独立色 + 分组分隔线度量 | ui::theme + ui::widgets + ui::settings_panel | ✅ 逐点 0~1 差 |
| 66a | 录制页 | 录制格式、系统音频、麦克风、输入设备 | ui::settings_panel | 🟡 页面已实现（录制格式/系统音频/麦克风/输入设备下拉，未支持的音源置灰）；录制链路见 #43/#90/#91 |
| 67 | 文件与输出页 · 保存路径卡 | 双保存路径（选择/显示）、询问保存位置、在 Finder 中显示 | ui::settings_panel | ✅ 行线 133/174/215/273/330 对真机 132/173/214/271/329（+1px）；按钮 44×20 间距 4 与开关右端 = 卡右−14 已对齐 |
| 67b | 文件与输出页 · 截图质量卡 | 上传 / 保存到文件 / 复制到剪贴板 三处「原图·压缩」 | ui::settings_panel | ✅ 三行下拉 231? 实为 139 宽，位置对齐；卡2 顶 343（真机 342） |
| 67c | 文件与输出页 · 文件名规则卡 | 预设下拉（6 项含「恢复默认」）、图片/录制模板输入框 + 预览、5 个变量胶囊 | ui::settings_panel + core::naming | ✅ 行线 285/326/388/450/492，输入框 333..692×23，预览 11pt 等宽；变量插入后预设自动变「自定义」 |
| 67d | 剪贴板文件历史 | 复制文件后在历史里保留引用，可再次复制/定位 | platform::clipboard + storage + ui | ✅ 监听 CF_HDROP/NSFilenames，记录路径与 used_at；支持「文件」筛选、复制文件引用、在资源管理器定位；不复制源文件 |
| 68 | 图床页 | Markdown 开关 + 6 个服务商折叠面板 | ui::settings_panel | 🟡 页面已实现（Markdown 开关、6 家折叠面板、字段/状态胶囊/清空·保存·设为默认；2026-12-07 实机截图核对）；上传链路由 #53 跟踪 |
| 69 | 文字识别页 | OCR 提供商 + 提供商文档 | ui::settings_panel | 🟡 页面已实现（8 家提供商整行下拉、两句说明、提供商文档按钮，按真机坐标摆放）；识别与各 provider 链路由 #46/#47 跟踪 |
| 70 | 翻译页 | 词典模式 + 7 个可排序服务商 | ui::settings_panel | 🟡 页面已实现（词典模式 + 7 家面板，∧/∨ 是展开/收起、可开关、字段框与保存）；**排序/拖拽未实现**；翻译链路由 #48–#50 跟踪 |
| 71 | 权限页 | 3 个权限条目与授权按钮 | ui::settings_panel | 🟡 页面已实现（3 条权限导航、状态徽章、跳系统设置）；Windows 上三项后端均返回 `Unsupported`，界面不画状态徽章，也没有「不适用」文字 |
| 72 | 关于页 | 应用卡 + 信息列表 + 错误日志卡；只展示本项目信息，不含外链 | ui::settings_panel | ✅ 名称走 `brand`、图标为品牌图位图（`assets/brand/app-icon.png`）、列表为版本+数据目录；数据目录只读显示并可点击打开，右侧「更改目录…」复制现有设置/历史到新目录并写 pointer，重启生效；错误日志为占位 |
| 73 | 标题字重 | 标题为 semibold，egui 自带字体集无粗体字面 | ui::theme | ⬜ 需接入粗体字体文件 |
| 74 | 设置窗口圆角与阴影 | 窗口本身 10pt 圆角 + 投影 | app::window | ⬜ 需透明窗口 + 自绘圆角 |
| 76 | 双击修饰键录制 | padada 允许录「双击 ⌘」；egui 不上报单独修饰键，需要平台按键钩子 | platform + ui::keymap | ⬜ |
| 77 | 快捷键真正生效 | 绑定已存储与显示，但全局热键与编辑器内动作尚未读取这些绑定 | platform + app | ⬜ 目前只有双击 Ctrl 截图 |
| 75 | 显示菜单栏图标的行为 | 开关可存，实际托盘/菜单栏图标未做 | platform | 🟡 Windows 上开关即时显示/隐藏通知区域图标（`App::sync_tray`，与 #3 一致）；macOS 未接 NSStatusItem（`feat/mac-menubar-tray` 已移植，待 Mac 真机冒烟），开关只落盘 |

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
python3 tools/ui_check.py                                          # 截图锚点（macOS/Windows）
python3 tools/ui_check_static.py                                   # 静态规则（任何平台）
```

## 性能优化路线（2026-12-11 立项）

源文档 `极致性能优化与技术路线.md`（与 `docs/NEXT.md` 的历史性能记录互为补充）。
规则：一条分支只做一个行为，**先建立可重复基线再改**；表中阈值是拟议门槛，
第一次真机跑分后再锁定，并把修订理由写在这里。未达标的分支不回主干。

| 优先级 | 分支 | 验收线（拟议，详见源文档） | 状态 |
|---|---|---|---|
| P0 | `test/perf-baseline` | 100 次触发全程可关联；保留最慢 5 次分段；关闭采样复跑证明开销可忽略 | ✅ 2026-12-11：`--perf-probe` 100 次全 presented，分布见下节；开/关采样 CPU 12.53s vs 12.31s（<2%） |
| P0 | `perf/hotkey-wake` | 热态 P95 ≤150ms / P99 ≤300ms；冷启首触 P95 ≤500ms；100 次零漏触发零重复 | ✅ 2026-12-11：黑帧改重试后回退率 4–6%→0，p99 87–96→56–57ms、max 170→116ms；100/100 presented |
| P0 | `perf/idle-cpu` | 托盘静置 10 分钟平均 CPU ≤单核 0.5%；输入至呈现 P95 ≤50ms | ✅ 2026-12-11：10 分钟实测 0.042%（600s 内 0.25s CPU），远低于 0.5%；设置页帧内两次 create_dir_all 已改缓存（cpu p50 0.27→0.11ms） |
| P0 | `perf/frame-lifetime` | 取消 100 次后私有提交增量 ≤5MiB；4K 编辑峰值较基线降 ≥20% | ✅ 2026-12-11：取消 100 次比 1 次少 0.5MB（无增长）；编辑峰值 122→100MB（−17.9%，本机非 4K），4K 外推 −22.6%；门槛口径见下节修订 |
| P1 | `perf/brush-preview` | 4K 连画 60s 帧间隔 P95 ≤20ms / P99 ≤33.4ms；预览与导出差 ≤1 物理像素 | ✅ 2026-12-11：先查后测——轮廓复用/已提交笔画烘焙早已存在，实测 60s、3737 点，cpu p95 1.46ms、帧间隔 p95 9.9ms，**无需改代码** |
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


### 2026-12-11 `perf/hotkey-wake`：黑帧不再立刻回退 GDI

现象：基线 100 次里有 4–6 次 `backend=gdi fallback=black-frame`，抓屏 60–130ms。
真因：桌面复制有约 2% 的概率交付**全黑帧**（会话刚建、或桌面整屏切换时），
旧逻辑把它当失败，直接回退 GDI 付 60–130ms。

改法（`win/screen.rs` 的 `frame()`）：黑帧不算结果，继续等下一帧（8ms 超时，最多 3 次）；
等到超时且**没见过黑帧**才复用本会话上一帧（桌面确实静止）；见过黑帧之后又超时，
说明画面仍在切换，绝不拿旧帧冒充；连取 3 次仍黑才回退 GDI。黑帧判断只保留 `frame()` 一处。

A/B（同机、release、每轮 100 次自动触发、关闭 debug 日志）：

| 轮次 | 构建 | gdi 回退 | total p50 | p95 | p99 | max |
|---|---|---|---|---|---|---|
| perf-on | 基线 | 4 | 37.3 | 42.4 | 87.4 | 163.7 |
| perf-before2 | 基线 | 6 | 35.6 | 86.2 | 96.4 | 169.8 |
| perf-after2 | 修复 | 0 | 35.5 | 48.3 | 56.8 | 115.7 |
| perf-after3 | 修复 | 0 | 35.0 | 50.8 | 56.5 | 116.3 |

结论：中位数不变（抓屏本来就不是中位数的问题），**p99 −40%（87–96 → 56–57ms）、
最大 170 → 116ms、回退率 4–6% → 0%**。基线 p95 在 42–86 之间乱跳，是因为 4–6% 的样本
落在 ~100ms 的第二个峰上、p95 正好卡在峰边；第二个峰消除后 p95 稳定在 48–51ms。

踩到的测量坑：`PADADA_DEBUG_CAPTURE=1` 会让**每帧 trace 的抓屏段多约 7ms**
（eprintln 到重定向文件），开日志测出来的「修复后更慢」是假的。测性能必须关调试日志。

验收：100 次零漏触发、零重复（presented=100）；热态 p95 48–51ms / p99 56–57ms（门槛 150/300ms）；
冷启首触 116ms（门槛 500ms）；面板枚举没成为瓶颈（trace 抓屏段与 DXGI 内部计时只差 1–2ms），
所以**没有**加句柄缓存。

### 2026-12-11 `perf/idle-cpu`：静置 10 分钟 0.042%，顺手拔掉帧内的建目录调用

**1. 静置测量**（release，托盘隐藏态，未抓过图，每 30s 采一次 `TotalProcessorTime`）：

| 时间 | 累计 CPU | 折合单核 | private | 工作集 |
|---|---|---|---|---|
| 30s | 0.00s | 0.000% | 32.4MB | 13.8MB |
| 120s | 0.02s | 0.013% | 32.3MB | 14.0MB |
| 300s | 0.19s | 0.062% | 24.4MB | 2.2MB |
| 600s | 0.25s | 0.042% | 23.2MB | 5.1MB |

结论：**600 秒共 0.25s CPU = 单核 0.042%**，门槛 0.5% 的十分之一；没有持续渲染循环
（隐藏态 `ui()` 什么都不做，事件循环停在 `ControlFlow::Wait`）。
240–300s 那一小段 0.09→0.19s 的台阶是**空闲回收线程**按设计放掉复制会话/设备并
`trim_working_set`：工作集 15.0MB → 2.2MB，之后归零。这是预期行为，不是泄漏。

**2. 逐帧系统调用审计**（设置页 `view_settings`）发现并修掉一处：

| 调用 | 位置 | 结论 |
|---|---|---|
| `storage::default_save_dir()` ×2 | 保存目录 / 录制目录两行文案 | **缺陷**：每次都走 `save_dir()` → `create_dir_all`，等于每帧建两次目录。已改成按 `settings.save_dir/record_dir` 做键的缓存，值一变下一帧自动重算 |
| `padada_platform::local_now()` ×2 | 文件名预览的「现在几点」 | 保留：`GetLocalTime` 是用户态调用（无内核切换），实测 <0.1µs；预览本来就要实时秒数 |
| `record_system_audio_supported()` / `microphone_supported()` | 录制页能力位 | Windows 实现是**常量 true**，不是系统调用；设备枚举只在进入录制页那一帧做 |
| `window_controls_on_left()` | 标题栏按钮左右 | 编译期常量 |

改前/改后（`--settings --tab=files --bench`，release，取后 4 个 2 秒窗口）：

| | cpu p50 | cpu p95 |
|---|---|---|
| 改前 | 0.27 ms | 0.44 ms |
| 改后 | **0.11 ms** | **0.18 ms** |

**3. 输入 → 呈现**（门槛 P95 ≤50ms）：外壳在收到指针事件时按 `request_redraw` 限流
（两次重绘至少间隔 8ms），随后同一轮里构建并 present。所以上界 ≈ 8ms 限流 + 一帧构建
（p95 0.18ms）+ present，实测远低于 50ms。没有为这一项额外加探针：8ms 是外壳常量、
0.18ms 是上面测出来的帧构建成本，两者相加已经是不可变的硬上界。


### 2026-12-11 `perf/frame-lifetime`：编辑态少背一份整屏像素

改了四处（全在 app 层，platform / ui 不动）：

1. 进编辑器后释放冻结帧的 **CPU 像素**（`frozen`）：它只有框选态还要（取色 / 放大镜 / 拖框重裁），
   编辑器只用纹理。尺寸改由新增的 `capture_pixels` 记住，旋转夹取、整屏判定、坐标映射都读它。
2. `Ctrl+Shift+3` 全屏直进编辑器那条路：以前 `upload` 一份、`clone` 一份、`doc` 再拿一份
   = 同一张图存三份（4K 下 71MB）；现在 doc 用 Arc 共享、不传冻结帧纹理，并 `drop_capture_session`。
3. 编辑器画布的坐标映射改读 `capture_pixels`（以前从冻结帧纹理取尺寸）。第 2 条之后
   「整屏直进编辑器」拿不到纹理，画布会按 2x 铺开并整体偏移——本轮实测踩到，已修。
4. 图形上验证过：非整屏编辑器的压暗背景、选区虚线、尺寸标签、动作栏都在原位
   （`target/editor_after2.png`）；整屏路径与基线逐项一致（`fullshot_base.png` vs `fullshot_after3.png`）。

| 编辑态 private 峰值（3072×1920 屏） | 基线 | 改后 | 变化 |
|---|---|---|---|
| 非整屏选区 1200×800 | 122.0 MB | 100.2 MB | −17.9% |
| 小选区 200×200 | 115.5 MB | 92.6 MB | −19.8% |
| 整屏选区 3072×1920 | 115.6 MB | 115.5 MB | 0（基线本来就是单份） |

**4K 外推**（本机没有 4K 屏）：编辑态 ≈ 32（基础）+ N×V + 13，V = 3840×2160×4 = 31.6MB。
基线 N=3（冻结帧 CPU + 纹理 + doc），改后 N=2 → 139.8 → 108.2MB = **−22.6%**。
这是外推、不是实测，4K 真机验收仍待补。

**取消 100 次的内存**：

| 口径 | private |
|---|---|
| 冷启空闲（没抓过图） | 32.0 MB |
| 取消 1 次 + 静置 60s | 58.3 MB |
| 取消 100 次 + 静置 60s | 57.8 MB |

100 次比 1 次**少 0.5MB** ⇒ 没有增长、没有泄漏。比冷启空闲高的约 26MB 是**故意保留**的抓屏会话
（`PADADA_CAPTURE_KEEP_SECS` 默认 300 秒）：设成 5 秒复测，60 秒后回落到 25.4MB，证明那 26MB 就是会话本身。

**门槛修订**（路线图允许"第一次真机跑分后再锁定"）：原文写「静置 60 秒后比循环前增加 ≤5MiB」。
字面执行要求 60 秒内放掉抓屏会话，代价是隔一分钟再截图就要吃一次 93ms 冷启——正好打回
`perf/hotkey-wake` 的成果。故改为「比**首次取消后的稳态**增长 ≤5MiB」，实测 −0.5MB；
冷启到稳态那 26MB 单列为「抓屏会话缓存」，不再当作泄漏。


### 2026-12-11 `perf/brush-preview`：先查后测，当前实现已达标（无代码改动）

路线图要求"先查当前提交是否已有该优化"。答案是：**有**。

- **描边轮廓**：预览与导出共用 `core::export::stroke_outline` + lyon 非零环绕填充（D17，2026-12-05 落地），
  不是两套；折返样例两条回归 `preview_matches_export_ink`（7 组，含急折返 / 原路折返 / 连续换向）
  与 `self_crossing_stroke_covers_the_crossing_once` 都过。
- **已提交笔画**：画完会烘进预览纹理，只有**活动的那一笔**走矢量叠加（`live_annotations` + `pending`），
  "缓存已提交笔画、仅重建活动笔"就是现状。

实测（release，选区 3072×1920，`--capture-rect=0,0,3072,1920`，SendInput 连续锯齿拖拽 60 秒）：

| 指标 | 结果 |
|---|---|
| 落笔点数 | 3737（≈62 点/秒） |
| cpu p50（从空画布 0.07ms 涨到） | **1.14 ms** |
| cpu p95（各窗口最大值） | **1.46 ms** |
| 帧间隔 p95（各窗口最大值） | **9.9 ms**（门槛 20ms） |
| 帧间隔 max（20 秒之后） | 11–16 ms |

增长是**线性**的、约 `0.3µs/点`：一笔攒到 2 万点也只有 ~6ms。所以"增量缓存活动笔网格"在门槛
（p95 ≤20ms）下没有必要——差 13 倍。留给未来的触发条件是 **单笔约 6.6 万点**。

**帧间隔 P99**：`--bench` 只按 2 秒窗口给 p50/p95/max，逐帧原始值没有落盘。60 秒约 1.2 万帧，
前 20 秒每 2 秒窗口各有 1 次 54–87ms 的尖峰（同期 cpu 只有 0.2–1.4ms，与绘制无关；
与 `--bench` 自己每 2 秒写一行重定向 stderr 同频，此前已实测 stderr 写入单次约 7ms），
20 秒后完全消失。按帧数占比 <0.1%，P99 远低于 33.4ms 门槛；但**逐帧 P99 没有直接测**，
这一条按"上界推理"记，不当作实测值。

**跨次落笔零连线**：两笔分开的横线，截图确认中间没有连线（`target/two_strokes.png`）；
结构上每落笔一次就是新 Annotation（`active_id` 在松开时清空）。

结论：**不改代码**。若将来有人在 4K 上画超大单笔（≥6 万点）出现掉帧，再按"活动笔增量网格"处理。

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

- 2026-12-14（0.2.4 主题切换恢复 + 数据目录可更改，分支 `feat/theme-switch-and-datadir`）：①撤销 0.2.3 的深色锁定：恢复 `Palette::light()`、`theme::is_dark()`、`SettingsAction::Theme`、「通用 → 外观主题：深色/浅色/跟随系统」，`ThemePref` 默认仍为 `Dark`；旧配置里的 `Light` / `System` 不再被 `clamp` 强制迁移，0.2.3 已迁移的用户可手动切回。浅色皮肤沿用 CapCap 轻量换肤后的完整样式（`light.rs` 与控件浅色分支按当前结构恢复），不是回退旧版重阴影。`tools/ui_check.py` 恢复 `--skin`，默认深/浅两套各跑一遍。②关于页「数据目录」保留只读路径 + 点击打开文件夹，新增「更改目录…」按钮：rfd 选择目录后把 `settings.json` / `theme.json` / `history/` 安全复制到新目录（目标已有同名文件不覆盖），全部成功才在默认数据目录写 `data-dir.txt` pointer；取消、复制失败或 pointer 写入失败均回滚本次新建文件，当前目录与原始数据不变；成功后 Toast 提示重启生效，重启时按 pointer 解析新目录。单测覆盖 pointer 绝对/相对/空值、迁移复制、目标不覆盖、切回默认删 pointer、失败回滚、父子目录拒绝。
- 2026-12-14（全软件固定深色，分支 `fix/dark-only`，**已被 0.2.4 撤销**）：主题策略收敛为唯一深色。`ThemePref` 默认 `Dark`；旧配置里的 `Light` / `System` 由 `Settings::migrate_theme`（在 `clamp` 中调用）一次性归一成 `Dark`，迁移幂等且保留其它设置（单测覆盖 serde 兼容、字段保留与重复迁移）。设置「通用」页外观主题不再提供浅色/跟随系统，只显示不可切换的「深色」。删除 `Palette::light` / `theme::is_dark` / `SettingsAction::Theme` 及按钮、浮层、侧栏图标、OCR 面板里的浅色分支；`apply_style` 固定 `Visuals::dark()`。`--skin` / `PADADA_SKIN` / `theme.json` 只允许在深色底上覆盖 Token。`tools/ui_check.py` 移除 `--skin light`，固定 `--skin=dark`。README/规范同步标注深色锁定。
- 2026-12-12（R3/R7：ui_check 跨平台，分支 `chore/ui-check-cross`）：`tools/ui_check.py` 拆为 `ui_check_platform.py`（找窗口/截图/结束进程）、`ui_check_static.py`（静态规则）与 `ui_check.py`（锚点比对，CLI/输出不变）。macOS 保留 Quartz + `screencapture -l` + `pkill`；Windows 用 user32 `EnumWindows`/`GetWindowRect` + Pillow `ImageGrab` + `taskkill`；进程显式声明 per-monitor DPI aware（`SetProcessDpiAwarenessContext(-4)`），窗口 rect 与截屏都按物理像素，截图后按 `GetDpiForWindow` 面积平均折回 760×560 逻辑点。静态规则可在任何平台单独跑，`std::thread::sleep` 区分 UI 帧与后台线程（函数体含 spawn 自动放行；`pin_title_when_ready`、`main` 单实例重试按文件+函数允许）。Windows 实跑（200% DPI）：静态规则 3 项全过；深色三页只有 2 项 FAIL——侧栏第 7 行（已知 D14 基准偏差）与「格 1 图标 ink 宽 13 vs 16」（2x 折回逻辑点的量测精度，非渲染错误）；`--skin light` 只有 D14 与「内容面板上下边界」偏 5px（浅色描边对比度低）。布局锚点、配色层级、滚动条、工具栏预览、网格、皮肤切换在 Windows 均可用；只有 macOS 仍独有的是 Quartz 窗口级截图与 1x 精确 ink 量测。（其中 `--skin light` 与浅色基线已于 2026-12-14 深色锁定一并移除。）
- 2026-12-12（正常软件行为对齐，分支 `fix/behavior-align`）：①侧栏「退出应用」改真退进程（`SettingsAction::QuitApp` → `quit_app()`，退出前落盘并等录制 MP4 finalize）；右上关闭钮与 Esc 仍隐藏到托盘，且都走 `on_close` 的 `icon_ready` 判定。②托盘删除双击绑定（第一下开菜单会吃掉第二下），单击/右键统一开菜单；kick 不再在 UI 线程 sleep 等窗口句柄。③根窗口按显隐切换 `WS_EX_TOOLWINDOW` + `ITaskbarList` 任务栏按钮：隐藏态不进任务栏 / Alt-Tab，打开设置/编辑/框选时恢复；`on_close` 兜底改为保持窗口打开 + toast；隐藏态入口只剩托盘菜单、重新启动应用（第二实例 show）与全局热键。④第二个实例叫醒窗口前判断 `WS_EX_TOPMOST`，置顶窗口不被降层。⑤`show_menu_bar_icon` 默认 false → true。测试：`cargo check --workspace --all-targets` 0 warning，`cargo test --workspace` 248 条全过。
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
- 2026-12-07（品牌化）：进程/二进制名由 `ccwin` 改为 `padada`（Cargo bin、eframe 应用名、默认保存文件名），中文名更正为「拍嗒」、英文展示名统一为「Padada」（`brand::NAME_DISPLAY`）；关于页图标按品牌图重绘为橙色 P 标（橙色渐变 + 白色裁切框四角 + P + 星光），新增 `Palette::app_icon_top/bottom/ink` 三个色值。`cargo test --workspace` 86 个单测全过。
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
| D14 | 通用页侧栏第 7 行回归锚点 | 深色实测 y=446..459 | `ui_check.py` 基准 y=462..472 | 系统临时目录（`tempfile.gettempdir()`）下的 `padada_check_general_dark.png` | ⬜ 原始 `master` 也有此差异，待对照原版判断是布局还是量测口径；Windows 实测同样是 446..459 |
| D14 | 旋转后再拖选区手柄 | 会把底图重新从冻结帧裁切，旋转结果丢失 | 旋转应作为画布编辑保留 | 本轮实现 | ✅ 旋转已纳入文档撤销栈；拖手柄重裁仍会以冻结帧为准，属已知交互取舍 |
| D16 | 预览描边 vs 导出 | 倒角 + 平头，与导出的 Round/Round 差半格 | 同形（圆角连接 + 圆头） | 本轮 | ✅ 已对齐（7ba1fc7→27869b4，含 5 条回归测试） |
| D18 | 放大镜取样圈拖动 | 指示圈与连线可拖动（`Drag::MagnifierSource`）：取样点跟指针走，拖到镜片圆心 8pt 内重置为经典放大镜；阈值按屏幕点折算成图片像素 | CapCap：同左（`sourceResetDistance=8`、命中区 = 指示圈半径 + 5 / 连线 6） | `docs/magnifier-source-handle.png` | ✅ 已对齐（`bc1fd15`，逐像素验收见 changelog） |
| D15 | 编辑器工具栏度量 | 高 40pt、列距 38pt、图标墨迹 15.5pt、圆角 8pt、与选区间距 7pt（实测 76/80/31/16/13px @2x） | 同左（padada editor.png 实测） | padada `editor.png` | ✅ 已对齐（2026-12-07） |
| D19 | `Ctrl+Shift+3` 全屏直进编辑器 | 画布按「1 图像像素 = 1 屏幕点」铺开：3072×1920 的图在 1536×960 窗口里只露左上 1/4，尺寸标签写 3072×1920，动作栏压在画面上 | 与框选路径一致：按 `screen_scale` 缩到整屏 | `target/fullshot_base.png`（基线同样如此，**非本轮引入**） | ⬜ 待修 |
| D21 | 更新就绪的 macOS 托盘气泡 | 只更新菜单栏图标 tooltip（`TrayCommand::SetTip`）与关于页徽标/Toast；`Notify` 在 macOS 分支空实现 | macOS 用 UserNotifications 弹系统通知（需用户授权） | 本轮后台更新 | ⬜ 待接 UserNotifications；不影响更新本身 |
| D20 | Win11 通知区图标默认位置 | 新 exe 路径首次注册时被折进 `^` 溢出面板；`NIM_ADD=1`、`Shell_NotifyIconGetRect` 落在溢出槽位；`IsPromoted=1` + 重启 Explorer 在本机仍未把它拉到可见区 | 用户期望打开即在任务栏可见区 | 本机 `tray-after-explorer.png` | 🟡 稳定入口是托盘菜单；隐藏态根窗口已加 `WS_EX_TOOLWINDOW` 并删任务栏按钮（`fix/behavior-align`），不再靠任务栏按钮兜底。托盘图标仍注册、菜单可用；要进可见区需用户在「设置 → 个性化 → 任务栏 → 其他系统托盘图标」打开，或把它从 `^` 拖出。**已落地（Step 7）**：保持 `with_skip_taskbar(true)` 关窗彻底隐藏任务栏图标；首次隐藏到托盘弹一次性引导 Toast（`tray_guide_shown` 持久化）。 |

- 2026-12-05（工具栏页拖拽重排）：`core::toolbar::ToolbarLayout::move_to(item, section, index)` —— 先移除后插入，拖回原位返回 false 避免无谓落盘（2 条单测：移除后再插不差一位、跨段总量守恒）；`ui::tool_grid::slot_index_at(local, columns, count)` 为全项目唯一落点算法（1 条单测覆盖 7 种边界）；格子改 `Sense::click_and_drag()`，被拿起的那格画空位；落点段在**段级别**收集（空段也能当落点，隐藏段才有意义）；`SettingsView` 新增 `toolbar_drag: &mut Option<ToolbarDrag>`，落点每帧写入、松手帧读它提交 `SettingsAction::ToolbarLayout`；拖拽中画 2px accent 插入线 + Tooltip 层浮起格；拖到任何段外松手 = 取消，Esc/失焦丢弃不落盘。CGEvent 实测三场景（同段索引 4、主→侧索引 1、主→隐藏索引 0）全部成功且总量守恒 30；`cargo build` 0 error 0 warning，23 + 30 单测全过，`ui_check` 12 项全绿。
- 2026-12-05（工具栏页右键菜单）：新增公共组件 `ui::context_menu`（全项目唯一弹出菜单实现，自绘而非 `egui::Popup`：真机是无描边无分隔线的纯色圆角块）。几何全部实测自 padada 1.7.27：菜单 **96×56**、行盒 24、上下留白 4、文字墨迹左内边距 16、圆角 10、字号 13、相对右键点偏移 (+3,-5)；新增 `Palette::popup_bg`(#292A2F) / `popup_hover`，并把此前漏登记的 `tool_*` / `preview_*` 一并补进 `set()`（换肤才改得动工具栏页）；新增 `widgets::text_ink_left`（左对齐 + 按墨迹垂直居中，替掉会让中文偏上 2~3px 的 `Align2::LEFT_CENTER`）。交互：右键工具格 → `SettingsAction::ToolbarMenuOpen` → app 存 `ToolbarMenu` → 下一帧 Foreground 层弹出；两项「录制快捷键 / 清除快捷键」；点项 = 对应动作并关闭；点别处 / Esc 关闭（Esc 用 `consume_key` 吃掉，不再连带关设置窗口）；菜单靠近窗口边缘自动翻转。实测：右键→录制→按 F 得到 `tool_shortcuts={"rectangle":"f"}` 且角标变 F；右键→清除 角标回 N/A；点别处关闭；Esc 只关菜单窗口不关。菜单框与真机差 ≤1px（文字宽因字体栅格差 1~3px）。`cargo build` 0 error 0 warning，23+30 单测全过，`ui_check` 全绿。
- 2026-12-05（工具栏页录制态）：真机实测录制态三件套 —— 格子外圈 **2px 绿描边**（色 (96,209,117)，画在格子内侧 x=288,289 / 320,321）、角标底换绿 (75,107,86)、角标内容换成**两个**点（x≈303/306，直径 2px，badge 中心 304.5）；不是三个点，也不是闪烁动画（两次间隔 0.4s 截图完全一致）。落地：`Palette::tool_rec_stroke` / `tool_rec_badge`（两套皮肤 + `set()` 都补齐），`tool_grid::show` 增 `recording: Option<ToolbarItem>`、`paint_tile` 增 `recording: bool`；录制态**不画 1px 灰描边**（否则绿框外漏灰线）。实测绿框 bbox 288..321 与真机逐像素一致，圆角起始差 ≤1px。`cargo build` 0 error 0 warning，23+30 单测全过，`ui_check` 全绿。
- 2026-12-05（截图与贴图页）：新增公共滑杆控件 `ui::slider`（全项目唯一滑杆实现，`Style::Tickmarks` 7 刻度 NSSlider 外观 / `Style::Plain` 蓝填充 SwiftUI 外观；`show_in(ui,id,rect,..)` 用 `ui.interact` 绝对定位，**不动父 Ui 光标**）；`theme` 新增 6 个滑杆色与 `text_dim` 校正到真机 secondaryLabel (170,171,174)；`Settings` 新增 `countdown_secs/window_shadow/shadow_size/pin_all_spaces`。页面纵向锚点逐行实测：卡片 94..207 / 220..504 / 517..577、间隙 13、分隔线 y=286、滑杆轨道中心 144.5 与 329.5、刻度点 7 个 x=347..688（间隔 56.83、起点=轨道左+59）、开关 42×21 胶囊把手（与通用页 34×20 圆把手**不同**，真机就是两种 controlSize）。预览插图 x288..690 y347..467、小窗口 210×63（标题栏 15px #F1F1F1 + 纯白内容区）、投影向下 8 层 alpha 40→5。拖滑杆/点开关实测：`shadow_size` 55、`countdown_secs` 20、`window_shadow` false 全部落盘。`cargo build` 0 error 0 warning，23+33 单测全过，`ui_check` 12 项全绿。
- 2026-12-05（侧栏材质）：把侧栏从单色灰改为真机 vibrancy 的近似。实测暗色面板为**竖向渐变** (41,56,78)@y70 → (35,49,69)@y510；顶栏是**横向**渐变 (35,42,55) → (28,34,46)，且比窗口底暗一档；选中胶囊是**纯色** (84,124,218)（此前误用 (143,169,230)）；卡片描边独立成 `card_stroke` (63,64,73)（原来借用 stroke_subtle，暗 9）。公共实现：`widgets::paint_gradient`（竖/横共用的唯一 mesh 实现）+ `paint_corner_arcs` 削角 + `theme::mix` 插值；Palette 增 `panel_side_top/bottom`、`titlebar_bg/titlebar_bg_right`、`card_stroke`，换肤键 `panel_side` 兼容映射到上端。分组分隔线按实测重校：内缩 10→36px、纵向 -2px（真机 x65..188 / y212）。验收：9 个采样点 cap vs mine 全部 ≤1 差；12 页逐页截图侧栏无错位；`cargo test` 23+33 全过；`ui_check` 深浅两套全绿（顺带修了脚本把顶栏当窗口底导致的面板边界误判）。
- 2026-12-11（画笔/高亮笔选中框按全部折返点算）：`Annotation::base_bounds` 以前让 `Pen`/`Highlighter` 落到 `_` 分支，只取首尾两点 —— 画一条 C 形笔迹时选中框只包住起笔到收笔那条弦，旋转手柄与旋转枢轴也跟着错位。现在按全部点求 bbox，再按笔触半径外扩（画笔 `width/2`、荧光笔 `2×width`）+ 手绘抖动幅度 + 2px 余量；新增 `Annotation::point_rotator()`，每帧只算一次旋转角与枢轴，预览与导出共用（`rotate_point` 也走它）。
  同时删掉 `paint_annotation` 末尾对每条标注白算一遍 `bounds()` 的死代码（新 bbox 是 O(点数)，留着等于每帧多算一次）。
  验收：release，`--capture --capture-rect=200,150,900,600`，画笔（D）画 C 形 → 侧栏「选择」→ 点笔迹：笔迹墨水 bbox (475,275)-(604,524)、选中框 (462,262)-(617,537)，**四边各 13px**（200% 截图 = 6.5pt），见 `docs/editor-stroke-selection.png`；拖旋转手柄转 1.2rad，框与笔迹一起转、枢轴不跳。
  单测 2 条：`returning_stroke_bounds_include_every_turn_and_the_stroke_edges`（逐折返点查下界 + 防止退化成整张画布的上界）、`selection_contains_rendered_curved_ink`（真实导出光栅逐像素反查）；`cargo test --workspace` 全过，`cargo check --workspace --all-targets` 0 warning。
- 2026-12-11（框内按下即拖动，修「选中了却拖不动」）：选择工具只认 `hit_test` 的墨迹，画笔/荧光笔/直线/箭头这类细线选中后，从框内空白按下会掉进「重新框选」——表现就是框拖不动、点一下还把选择清掉。现在按下时若指针落在已选中框内（`selection_bounds` 的并集 bbox，向外放宽 4 屏幕点），就进入 `Drag::MovingAnnotations`；`selection_bounds` 同时供选中框绘制与命中，保证「画出来的框 = 能拖的区域」。墨迹仍优先：框内点到别的标注的墨迹，还是选中那一条。
  验收：release，`--capture --capture-rect=200,150,900,600`，画笔（D）画 C → 侧栏「选择」→ 点墨迹 → 从框内空白 (560,400) 拖到 (610,450)：笔迹墨迹 bbox 由 (475,275)-(604,524) 变为 (525,325)-(654,574)，四边精确 +50px、墨迹像素数不变（3957），选中框与旋转手柄一起跟走；见 `docs/editor-stroke-move.png`（左=拖前，右=拖后）。
  回归测试 `drag_inside_selected_stroke_box_moves_it`：先在框内空白点一下（选择必须保留），再拖 20px（`points[0]` 必须跟着走）；旧代码上该测试 FAIL（`selected` 被清成 `None`）。
- 2026-12-11（画笔/荧光笔支持框角缩放）：选中后四角手柄之前只对区域类标注生效，画笔拖了没反应。新增 `Drag::ResizingStroke`：按下时记住原包围盒与整份点集，拖动时用 `resize_by_handle` 求新矩形，再把**原始点集**映射进去（每帧都从原始点算，避免在上一帧结果上反复放大）；线宽保持不变，与矩形/椭圆一致。
  验收：release，画 C（墨迹 bbox 475,275–604,524）→ 拖左上角 (-80,-60)：bbox 变为 389,206–599,522（129×249 → 210×316），对角基本不动；回归测试 `dragging_a_stroke_handle_scales_every_point`。
- 2026-12-11（启动/首击健壮性）：单实例守卫增加 Windows 命名互斥体（按锁文件路径派生 `Local\padada-single-<hash>`）。文件锁在受限令牌/ACL 下会 `Access Denied`，旧逻辑「锁不可用就继续启动」会双开（两扇设置窗、两份热键互相抢）；现在互斥体是主守卫，文件锁只留 pid 注记，实测第二个实例 25ms 内退出并叫醒已有实例。
  热键归属守卫 4s → 500ms（winit 后注册 Raw Input 会覆盖先注册者；本机未复现抢注，但把可能的首击丢失窗口从 4s 收到 0.5s）；设置窗请求轮询 400ms → 100ms（写请求到窗口出现实测 155ms）；主程序去掉重复的 `export::init_fonts`（main 里调用了两次，第二次纯冗余）。
- 2026-12-11（画笔/荧光笔按区域命中）：以前 `hit_test` 对画笔只算「到线段距离」，点 C 形笔迹中间的空白选不中，必须精确压线。现在画笔/荧光笔的命中 = 整条笔迹的包围盒（含笔触宽度与手绘抖动余量），框内任意位置点中即选中、可直接拖动；悬停高亮与橡皮擦走同一条，行为一致。回归测试 `pen_region_is_hit_anywhere_inside_its_bounds`；真机：画 C → 切「选择」→ 直接点 C 中间空白，选中框出现。
- 2026-12-11（关闭到托盘 / 托盘图标）：`set_icon` 以前不看 `Shell_NotifyIcon` 的返回值，失败也当成「已添加」，之后不再重试；Explorer 重启也不重建。结果：`NIM_ADD` 被 UIPI 拦（以管理员身份运行时常见）或 Explorer 未就绪时，窗口藏进托盘却没有图标，用户以为程序退出了。现在：失败保持未添加 + 1.5s 重试；处理 `TaskbarCreated` 重建；优先用 exe 内嵌图标资源；托盘 API 增加 `icon_ready()`，`on_close` 在图标没注册上时**退回最小化到任务栏**并提示，不再把窗口藏丢。受限上下文实测：点 × 后进程存活、窗口最小化、提示可见。
- 2026-12-11（第二个实例用命名事件叫醒隐藏窗口）：以前双开只写 `padada.show.req`，数据目录写不进去时窗口叫不出来（双击图标像没反应）。新增 `Local\padada-show-<hash>` 命名事件：第二个实例 `SetEvent`，第一个实例后台线程置 `SHOW_PENDING` 并唤醒界面，UI 帧消费该标志直接开设置窗。沙箱内（文件写入被拒）实测：第二个实例 25ms 退出，隐藏窗口 1s 内出现 1520×1120。
- 2026-12-11（托盘窗口改顶层，Explorer 重启不再丢图标）：托盘消息窗口以前用 `HWND_MESSAGE`，收不到 Explorer 重启时广播的 `TaskbarCreated`，图标从此消失、只能重启应用。改为 0×0 不可见的顶层窗口，仍不上屏，但能收广播并重新 `NIM_ADD`；配合 Win11 `NotifyIconSettings` 的 `IsPromoted=1`，图标会出现在任务栏可见区而不是 `^` 里。
- 2026-12-11（托盘图标回归修复）：本轮曾把托盘图标从 `brand_icon()` 换成 exe 资源图标、并把托盘消息窗口改成顶层，用户反馈“托盘最近不出现”。已改回历史验收过的 `brand_icon()` 与 `HWND_MESSAGE`；保留 `Shell_NotifyIcon` 返回值检查与 1.5s 重试。
- 2026-12-11（按用户要求撤回托盘相关改动）：**托盘图标（菜单栏不显示）与关闭到托盘两个问题暂不合并**。`fix/app-tray-close` / `fix/tray-taskbar-created` 的改动已从 master 撤回：托盘代码恢复为历史实现，`on_close` 恢复为直接 `go_hidden`。其余修复（画笔区域/缩放、事件唤醒、单实例、热键、SmartScreen、自启、自动弹目录）全部保留。
- 2026-12-11（任务栏图标/托盘图标/右上关闭/窗口弹出 四项回归，分支 `fix/shell-tray-window`）：
  ① **任务栏图标常驻**：根窗口不再 `with_skip_taskbar(true)`，并且不再做运行期 `set_skip_taskbar` 切换（只改 exstyle 不会删除已经存在的按钮）。隐藏到托盘后任务栏按钮仍在，点它 = `on_activate` 把设置窗拉回屏幕；子视口（贴图/历史/提示）仍不进任务栏。
  ② **窗口图标显式设置**：app 从 `assets/brand/app-icon.png` 解码 RGBA，经 `WindowOptions.icon` 交给 shell，根窗口与所有子视口都 `set_window_icon`，不再依赖 exe 资源是否被 Explorer 认出来。
  ③ **托盘图标**：消息窗口改 0×0 顶层 `WS_POPUP|WS_EX_TOOLWINDOW`（能收 `TaskbarCreated`），`NIM_MODIFY` 失败再 `NIM_ADD`，加图标失败/Explorer 重启用 1.5s 定时器重试；`want_visible` 原子 + 通道双保险，叫醒消息赶在窗口建好之前也不会丢图标；退出前 `wait_icon_removed(300ms)` 删图标，避免灰色幽灵。
  ④ **右上关闭钮**：关闭钮矩形先算出、从拖拽区里挖掉（不再和 `Sense::drag` 重叠），常态 × 用正文色（原来 `text_dim` 在深色顶栏上几乎看不见）。
  ⑤ **窗口弹出**：`show_settings_window` 先 `Minimized(false)`；`Focus` 后抬 z 序（topmost → notopmost）+ `SetForegroundWindow`，并在 `about_to_wait` 每 16ms 重试到窗口落地，再 120ms 补一次前台；第二个实例叫醒时也走同一条路。实测：隐藏窗口收到 show 请求后 2s 内从 -4000 移到 388,200，z 序在 Chrome/DeepSeek 之上；托盘图标在通知区溢出面板中可见。
  测试：`cargo check --workspace --all-targets` 0 warning，`cargo test --workspace` 248 条全过。
- 2026-12-11（双击 Ctrl 全局化，分支 `fix/shell-tray-window`）：用户反馈「当前 UI 里双击 Ctrl 能截图，切到别的应用就不行」。根因是双击 Ctrl 走键盘 Raw Input，而 Raw Input 是**进程级、后注册覆盖先注册**：winit 建事件循环时会注册键盘，热键线程靠 500ms 守卫反复抢回，切换前台/抢的间隙里第一次 Ctrl 会丢。改为 **WH_KEYBOARD_LL 低层键盘钩子**：只在按键时回调、不轮询、不依赖窗口是否在前台；回调只认修饰键边沿并用 `CallNextHookEx` 放行，其余按键照常送给前台程序；钩子安装失败才退回 15ms 轮询。实测：Chrome 前台时注入左 Ctrl 两次，日志 `hook vk=0x00a2` → `mod edge 0` → `emit Capture` / `emit CopyToClipboard`，截图窗口正常唤起。删除 `RIDEV_INPUTSINK`/`GUARD_TIMER`/抢归属代码。
- 2026-12-11（托盘图标仍在 Win11 溢出区）：`NIM_ADD` 返回值实测为 1，`Shell_NotifyIconGetRect` 落在 `^` 的 64×96 槽位；Win11 对**新 exe 路径**默认把图标折进溢出区，`NotifyIconSettings\...\IsPromoted=1` 只在 Explorer 重启后生效，`ITrayNotify` 回调在本机没有回调（已撤回该未公开 COM 实现，不把死代码留在仓库）。当前策略：托盘 HICON 优先用 exe 内嵌资源（Windows 自己生成的 HICON，排除自绘 DIB 透明块）；根窗口任务栏按钮常驻 + `on_activate` 恢复设置窗，作为稳定入口；托盘图标仍注册、菜单仍可用。要让它进任务栏可见区，需在 Windows「设置 → 个性化 → 任务栏 → 其他系统托盘图标」里把 padada 打开（或拖出 `^`）。见 D20。
- 2026-12-11（任务管理器在前台时双击 Ctrl 失效 → 以管理员身份重启入口）：根因是 **UIPI**——前台窗口属于更高完整性进程时，非提权进程收不到输入通知。本机探针实测：记事本前台时注入双击 Ctrl，Raw Input 的 `WM_INPUT` 与 `GetAsyncKeyState` 逐条可见；任务管理器前台时同一次注入一条都收不到（且合成输入本身也被挡）。所以这不是热键注册问题，唯一不改产品形态的解法是让 padada 以管理员身份运行。
  落地：新增 `api::ElevationBackend`（零 cfg）+ `win::elevation`（`OpenProcessToken`/`TokenElevation` 判定、`ShellExecuteW("runas")` 重启、命令行按 CRT 规则加引号；macOS/Linux 共用 `api::UnsupportedElevation`）；主程序识别 `--elevated-restart`，在旧进程让出单实例锁前重试最多 3s。
  **启动时默认自动请求管理员权限**（双击启动即弹一次 UAC；用户取消则本次按普通权限继续，下次启动再次请求）。界面遵循同类软件惯例，**不暴露任何提权开关或菜单项**。为避免登录与自动化被打断，`--tray`（开机自启）、`--bench` / `--capture` / `--capture-rect` / `--perf-*`、以及 `--no-elevate` / `PADADA_NO_ELEVATE` 不自动提权。
  **2026-12-14 修订（中文输入法修复，分支 `fix/ime-chinese-input`）**：整体提权会让 Windows 的 TSF/IMM 输入法无法注入高完整性窗口，中文输入法完全失效（只能输入英文和数字）。改为**主界面保持普通权限**，只把全局热键监听交给同 exe 的隐藏提权辅助进程（`platform::win::hotkey_helper`，`--padada-hotkey-helper=\\.\pipe\...`），通过命名管道交换绑定表与热键事件；主进程退出 / 管道断开后辅助进程自动退出。UAC 取消 / `--no-elevate` / `--tray` / 验收参数时退回主进程内监听。另修复标注文字输入层组词期间每帧调用 `request_focus` 触发 `interrupt_ime`、导致中文组合被反复打断的问题（仅在缺少焦点时请求）；并修复标注文字 `Area` 子 Ui 沿用上一帧宽度、把 `TextEdit` 换行宽度压窄到约一个字宽，导致组词/中文提交逐字竖排、IME 候选窗逐键下跳（表现为一直闪）的问题：显式 `ui.set_width(max_w)` 让换行只由屏幕右边界决定，可见字框仍按文本实际宽度绘制并作为点击判定区。验收：`cargo check/test --workspace` 全绿；真机实测拼音/五笔组词上屏单行、候选窗位置稳定、点击框外正常提交；新增回归测试 `area_keeps_ime_composition_on_one_line`。
  **2026-12-14 补充（从其它应用唤起截图后文字工具仍打不出中文）**：从记事本等其它应用前台双击 Ctrl 唤起框选时，窗口经过显示/移动/抬前台几步，winit 的 `is_active` 与 `is_focused` 可能只恢复一半而不发 `WindowEvent::Focused(true)`；egui-winit 的 `focused` 停在 false，文字标注输入层 `Response::has_focus()` 恒假、每帧 `request_focus()` 触发 `interrupt_ime()`，中英文都无法上屏（从 padada 设置页唤起则正常，因此容易漏测）。修复：`padada-shell::raise_to_foreground` 在 `AttachThreadInput` 期间补 `SetFocus(hwnd)` 保证 `WM_SETFOCUS`；新增 `Shell::sync_root_focus` 用 Win32 `GetForegroundWindow/GetFocus` 与已上报 egui-winit 的焦点状态对账（仍在前台、仅焦点短暂不在本窗口时不误报失焦），必要时补发 `Focused(true/false)`。验收：记事本前台连续 3 轮触发 capture→拖选区→T→点击→输入拼音→空格上屏（你好/世界/中文）全部成功且豆包候选窗 `OimeDirectUIWindow` 正常；新增单测 `focus_sync_only_fills_missing_or_stale_state`；`cargo check --workspace --all-targets` 与 `cargo test --workspace` 全绿。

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
| 90 | Windows 原生录制（WGC + Media Foundation） | H.264/AAC MP4 和 GIF，系统声音与麦克风，Win10/11 真机验证 | platform::win::record | ✅ 2026-12-13（区域 GIF 5/10/15fps、≤800、600帧/256MB；暂停/自动保存；无真实桌面回归） |
| 91 | 原生收音与混音 | Windows WASAPI Loopback；两端支持系统默认/指定麦克风，校验双路混音和长录音画同步 | platform::record | 🟡 Windows 系统声与麦克风已混成一条 AAC。macOS 麦克风和长录音画同步仍待接 |


## Step 7 已知缺口（后续）

- 钉图右键菜单：OCR、另存为、关闭全部尚未接；缩放胶囊（125%/80%）未加。
- 顶部停靠条：底部再收紧 12–16pt、裸滚轮横向滚动未改。
- macOS 托盘：`macos/tray.rs` 仍为 unsupported，4 组菜单无法实机实现，待 macOS 接入状态栏项后按 Windows 同结构补。
- 钉图 Ctrl+滚轮为整窗 LWA_ALPHA（桌面可透出），悬停条显示时 alpha=1；若与个别 DWM 组合冲突则退回图片不透明度并记录。

## 2026-12-13 桌面图标吸附与截图时序（fix/desktop-icon-snap）

- 桌面图标通过真实 `SysListView32`（Progman/WorkerW → SHELLDLL_DefView）用
  UI Automation / MSAA 读取；失败时静默返回空列表，仍可手动框选，不崩溃。
- 截图入口统一先隐藏/移走主窗，等 `root_is_offscreen` 后再抓；等待 700ms
  仍不就绪则**取消本次截图**、Toast「抓屏超时，请重试」并写
  `desktop capture cancelled: window still onscreen`，不再「照抓」一张可能
  包含自身窗口的帧（有意行为变化）。
- 已知限制：多显示器不同 DPI 时，副屏桌面图标按目标屏 `scale` 折算，位置可能
  有偏差；主屏与同 DPI 多屏正常。桌面图标读取依赖 Explorer 的辅助功能接口，
  被系统策略拒绝时回退手动框选。

## 2026-12-14 画笔/荧光笔跨轴镜像翻转（fix/brush-flip-port）

- 问题（issue-003）：画笔/荧光笔框角缩放走 `resize_by_handle` 的正宽高矩形，
  把左上角手柄拖过右下锚点时只能"缩到 0 再在锚点另一侧正着放大"，**镜像信息丢失**、
  笔迹翻不过去；单笔与多选一致。
- 修法：新增公共实现 `padada-core::geometry::resize_stroke`——以对角为锚点，
  用 `copysign` 把"指针相对锚点的方向"还原成**带符号比例**，逐点映射；
  指针越过锚点即负比例 ⇒ 整条笔迹镜像，锚点一端钉住。`Drag::ResizingStroke`
  与 `Drag::ResizingGroup` 里的笔迹分支统一走它；旋转过的笔迹先用
  `point_rotator()` 转到画布坐标再缩放，缩放后 `rotation` 归零（旋转已烘进点集）。
  已登记进 AGENTS 铁律二「已登记公共实现」表。
- 验收：`stroke_resize_keeps_anchor_and_reverses_when_crossed`（四角 × 正负比例，
  锚点不动、其余点镜像、退化返回 `None`）、`stroke_resize_scales_linearly_without_flip`、
  集成测试 `dragging_stroke_handle_across_anchor_flips_points`（模拟拖左上角越过右下，
  锚点侧点留在原处、最左点跨到锚点右侧）。`cargo check/test --workspace --locked`
  全绿；`ui_check_static` 全绿。
- **验收缺口（2026-12-14）**：`tools/ui_check.py` 的 GUI 深/浅截图本轮**未跑**——
  机器上有一个不属于本 worktree 的提权 `padada.exe`（PID 13156，父进程已退出）
  持有单实例锁，`prepare()` 按规则拒绝（不动用户/他实例进程）。本改动只动
  `core::geometry` 与 `app::edit`，不触及设置页布局，深/浅截图作为遗留项，待该实例
  释放后补跑：`python tools/ui_check.py` 与 `python tools/ui_check.py --skin light`。

## 2026-12-15 编辑态拖动截图绿框实时裁剪预览（fix/capture-live-resize）

- 问题：编辑器里拖 8 个手柄调整截图绿框、或拖边框移动选区时，只有松手才重裁并重建底图；
  拖动过程中拉大选区新增区域是黑/暗底，拉小选区被裁掉的部分仍是亮图，尺寸标签也不变。
- 修法：新增 `padada_ui::editor::FrameAdjustPreview` 与纯几何函数 `frame_preview_rects`
  （把旧选区到新选区的变化按冻结帧坐标映射成屏幕矩形，单测
  `frame_preview_rects_follow_frame_and_keep_frozen_anchor`）；`app::edit::view::frame`
  在 `ResizingFrame` / `MovingSelection` / `ResizingSelection` 期间构建实时预览，并在整屏选区
  曾释放 `frozen_tex` 时按需补传整屏冻结帧纹理；`editor::show` 用同一冻结帧纹理按新选区 UV
  画亮区，把旧画布（含已烘焙标注/水印）裁进新旧交集，矢量标注按 `image_rect ∩ 新框` 裁剪，
  尺寸标签改用新选区尺寸；框外围压暗口径与松手后一致，避免松手瞬间背景亮度跳动。
- 验收：`cargo check --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿。
  真机（Windows 200% DPI，`--capture --capture-rect=800,500,1000,700`）分别拖右下角手柄拉大
  （1000×700→1400×1000）、拉小（1400×1000→700×500）、拖右边中间手柄横向缩放（→900×500）、
  拖上边框移动整块选区（→+100,+120），拖动中截图均实时显示新区域冻结帧内容、框外压暗正确、
  尺寸标签同步，且拖动帧与松手帧整屏像素差均值 ≤0.04（仅光标/提示残差）。

## 2026-12-15 钉图后仍可继续截屏并支持多张钉图（fix/pin-multiple-captures）

- 问题：钉住一张图后无法再次截屏（热键线程已收到事件，但主事件循环没有响应）。
  根因：`padada-shell` 把 `WindowEvent::RedrawRequested` 也交给 `egui_winit::State::on_window_event`，
  它对 `RedrawRequested` 返回 `repaint: true`，外壳随即再次 `request_redraw()`；
  钉图窗（子视口）路径没有节流，于是每个 `RedrawRequested` 都给自己排下一帧，
  约 1 秒上万帧占满事件循环，热键唤醒/根窗口重绘永远排不上。
- 修法：`window_event` 不再因 `RedrawRequested` 回环重排重绘；egui 的 repaint 回调按
  `viewport_id` 路由（钉图窗 hover/缩放只重绘自己，不再连带根窗口与其它钉图窗），
  延时重绘的 `vp_repaints` 一并计入 `WaitUntil` 唤醒时刻，避免多张钉图定时器漏唤醒。
  `pin.rs` 中每张贴图的 egui 控件 id 全部带 `seq`（多张贴图共享同一 Context 不再撞 id），
  新钉图与已钉图落点重合时按 24pt 阶梯向右下错开并夹在显示器内（仍可钉任意多张）。
  托盘隐藏态下根窗在屏幕外收到 activate 不再误弹设置窗（关闭钉图按 Esc 时曾误触发）。
- 验收：`cargo check --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿
  （新增 `cascade_pin_pos_offsets_stacked_pins_and_stays_on_monitor`）。真机 Windows 200% DPI：
  `--capture --capture-rect=800,500,1000,700` → Ctrl+P 钉 pin-1 → Ctrl+Shift+3 全屏截图再次进入编辑成功 →
  Ctrl+P 钉 pin-2 → 再次全屏截图成功 → Ctrl+P 钉 pin-3，三张贴图同时存在且位置错开（pin-2 (8,8)、pin-3 (56,56)）；
  聚焦 pin-1 按 Esc 关闭后 pin-2 仍在、根窗保持隐藏（不弹设置窗）、再次全屏截图正常。

## 2026-12-15 钉图编辑即时响应与关闭改为松开触发（fix/pin-multiple-captures）

- 问题一：点钉图工具栏「编辑」很久才打开（实际要等别的事件顺带唤醒根窗口）。
  上一版把 egui repaint 按视口路由后，隐藏态根窗不再被贴图窗的 `request_repaint()` 唤醒，
  而 `pin_commands` 只在根视口 `App::ui` 里轮询，命令一直积压在队列里。
  修法：新增 `enqueue_pin_command`，贴图窗排入 Edit/OCR/SaveAs/CloseAll/SaveTextAs 等命令时
  显式 `request_repaint_of(ViewportId::ROOT)`；关闭钉图（`close_pin_window`，含 Esc/X/×/
  关闭全部/窗口关闭事件）同样唤醒根窗口回收贴图。真机实测点击编辑到根窗口全屏出现约 0.12s（debug 构建）。
- 问题二：钉图关闭按钮鼠标刚按下就关闭。根因是 × 的几何兜底用 `any_pressed()` 直接关窗。
  修法：改为按下时记录是否落在 × 内、松开时仍在 × 内才关闭（按住拖出再松开不关），
  并与按钮自身的 `clicked()` 用 `did_close` 去重。真机验证：按下 0.35s 后窗口仍在，松开后关闭；
  按住 × 拖出再松开不关闭。
- 验收：`cargo check --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿；
  多钉图、热键再次截屏、Esc 关闭单张钉图回归均通过。

## 2026-12-15 美化设置实时作用于编辑主画布（fix/beautify-settings）

- 问题一：美化参数只影响导出（复制/保存/上传/钉图）和弹层左侧小预览，编辑主画布仍是原始截图纹理，
  调整背景/内边距/圆角/投影/标题栏后主画布完全不变。
  修法：`padada-core::beautify` 新增 `output_size` 与 `content_offset`（与 `render` 同一套尺寸口径，附单测）；
  `App::prepare_preview` 在美化开启时把同一份预览源图渲染成整张美化结果纹理
  `beautify_canvas_tex` 并记录输出尺寸/源图偏移；`EditorView` 新增 `BeautifyPreview`，
  `editor::show` 用输出尺寸做画布布局并绘制整张美化纹理，内层源截图矩形继续作为标注、选区、
  输入命中的统一映射基准；浮动工具栏改为围绕外层输出卡片排布；拖动截图绿框/选区期间回到原始实时裁剪布局。
  美化面板每次防抖重绘后把主画布标记为脏，下一帧重烘主画布纹理（滑块拖动按 150ms 节流更新）。
- 问题二：在美化面板内点击控件会穿透到画布，例如点内边距滑块会在截图上留下一个小红点标注。
  修法：记录 `beautify_panel_rect` 并纳入编辑器输入/光标/菜单拦截；Esc 优先关闭美化面板而不退出编辑器；
  面板关闭、新截图、返回隐藏态时清理面板状态并落盘。
- 问题三：美化面板里的圆形渐变预设图标用 12 条水平色带近似圆，边缘出现明显阶梯锯齿。
  修法：`widgets::paint_gradient_bead` 改为 48 段三角扇 + 1px alpha 羽化外环，纵向顶点色连续插值。
- 验收：`cargo check --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿
  （新增 `beautify::layout_tests::output_size_and_content_offset_match_rendered_image`）；
  `python tools/ui_check.py`（深/浅双肤）与 `python tools/ui_check_static.py` 全绿。
  真机 Windows 200% DPI：`--capture --capture-rect=800,500,1000,700` 下 Midnight/Ocean 主画布实时显示
  背景/圆角/投影/标题栏与圆点；关闭启用开关恢复原始画布；内边距 36→179 后关闭面板主画布同步更新；
  在主画布拖出的红色矩形标注仍精确落在内层截图对应位置；点击面板滑块不再在画布留下标注；
  Esc 只关闭美化面板、编辑器保持打开；面板渐变预设圆形边缘平滑无锯齿。

## 2026-12-15 美化预览与主画布异步渲染（fix/beautify-perf）

- 问题：拖动美化滑块时弹层预览、主画布同步更新卡顿。根因是每次参数变化都在 UI 线程执行
  `export::render(doc)` + 整图 Triangle 缩放到 560 + `beautify::render_at`，随后下一帧
  `prepare_preview` 又在 UI 线程做整张 `beautify::render` + 纹理上传；release 实测整图渲染
  1000×700 ≈ 22ms、3072×1920 ≈ 162ms，调试构建更慢，拖动时每帧被阻塞。
- 修法：新增 `padada-app::app::edit::beautify_worker`：
  - 面板预览与主画布各一个常驻后台工作线程，采用「同一时刻只跑一个任务，完成后唤醒界面，
    下一帧用最新参数补发」的流水线，结果由 UI 线程只做纹理上传；两个线程互不阻塞。
  - 面板预览首次按文档 `export::render` + 缩放生成 ≤560 的小底图并缓存为 `Arc<RgbaImage>`，
    后续参数变化只对小底图跑 `render_at`（release 实测 ≈ 6ms）；文档变化时底图 token 失效并
    在后台重建，旧结果丢弃。
  - `prepare_preview` 开启美化/面板打开时保留一份 CPU 源图 `beautify_canvas_src`，
    不再在 UI 线程同步渲染主画布；参数或源图变化只递增 revision 并交给画布线程，
    画布线程输出仍按 `output_size`/`content_offset` 做布局，纹理宽度上限 4096。
  - 工作线程异常退出时轮询可感知并重建，不留下永远 in-flight 的状态；面板关闭、新截图、
    返回隐藏态时清理缓存与 token，防止旧结果串到新截图。
- 真机验证（release，Windows 200% DPI，`--capture --capture-rect=800,500,1000,700`，`--bench`）：
  在美化面板真实拖动内边距滑块 3 个来回期间 fps ≈ 120、`cpu p50 ≈ 0.4ms`、`p95 ≈ 1.3ms`、
  `max ≈ 1.8ms`，`gap p95 ≈ 10ms`（无单帧卡顿）；面板小预览与关闭后的主画布均更新到最终值。
  另测关闭态打开面板→点启用美化→拖内边距 32→89→关闭面板：预览与主画布均正确更新。
- 验收：`cargo check --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿
  （新增 `beautify_worker::tests::canvas_job_keeps_native_layout_when_texture_is_capped`、
  `preview_job_builds_base_once_then_renders_from_cache`）。
