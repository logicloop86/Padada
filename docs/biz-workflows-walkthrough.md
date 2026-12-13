# 业务工作流 P0/P1 + 阶段 A/B 验收记录

分支：`feat/biz-workflows`（基于 `master` 6c1d48c）
日期：2026-12-14

## 截图

| 图 | 说明 |
|---|---|
| `biz-workflows-shots/02-editor-before.png` | 普通截图进入编辑器：样式条只有工具自身参数，无水印、无凭证胶囊 |
| `biz-workflows-shots/03-editor-credential-after.png` | 凭证模式：右下角时间戳水印 + 马赛克样式条「小/中/大」预设 + 32pt「✦ 自动打码敏感项」「✓ 凭证水印」胶囊 + 底部一次性提示 |
| `biz-workflows-shots/01-settings-watermark-dark.png` | 文件与输出页底部「店铺水印」卡：开关 / 文字 / 图片 / 位置 / 不透明度 / 边距 |

## 端到端 walkthrough（≤3 步）

### 工作流 A · 跨境运营

1. 托盘右键 →「跨境运营 ▸」→「截图即译」（或 `Ctrl+Shift+2`）→ 拖拽框选。
2. **松手即自动 OCR + 翻译**，双语浮窗贴在选区右侧 `8pt`。
3. `Enter` 复制译文 / `P` 钉图对照；浮窗内可切「对照」看原文全文。

竞品并排：先截 A（自动进历史），再截 B，按 `Ctrl+Shift+8`（或托盘「竞品并排对比」）→ 与上一张历史截图等高横排、16px 间距、左上角 A/B 角标，进入编辑器后可继续标注，`Ctrl+Z` 撤回。

### 工作流 B · 电商客服

1. 托盘右键 →「电商客服 ▸」→「凭证截图（隐私打码）」（或双击 Ctrl 后按 `M`）→ 框选订单/聊天区域。
2. 松手直接进入马赛克工具（块 12px）且凭证水印默认开启；点样式条「✦ 自动打码敏感项」。
3. 本机 OCR 识别手机号/长订单号/身份证/邮箱/地址行，一次生成可单步撤销的马赛克块；`Enter` 复制发客服，`Ctrl+Shift+7` 直传图床。

步骤图：托盘「步骤图说明（①②③）」，松手默认序号工具。
竖拼：托盘「聊天 / 订单竖拼」→ 抽屉默认勾选最近两张，回车竖拼 / 点「横向并排」拼 A|B。
直传失败：Toast 明确提示「截图仍在，按 Enter 复制原图兜底」。

## 验证

- `cargo check --workspace --locked`：0 error / 0 warning。
- `cargo test --workspace --locked`：全部通过（新增 merge 横排/网格/A|B 角标、watermark 位置/透明度/图片、sensitive 手机号/身份证/订单/邮箱/地址、settings 缺省兼容、mosaic 预设范围）。
- `python tools/ui_check.py`（dark）：全部通过。
- `python tools/ui_check.py --skin light`：全部通过。
- `cargo build -p padada-app` 后真机截图见上。

## 已知缺口

- 翻译失败的内嵌三按钮恢复条（重试 / 仅本机 OCR / 去设置）目前只做到「保留截图 + 分类 Toast」，未做浮窗内嵌。
- 自动打码按钮暂不显示实时命中数（结果以 Toast 显示「已自动遮盖 N 处」）。
- 首次提示使用底部 36pt 胶囊文本，不是选区正上方独立胶囊。
- A/B 角标为 5×7 点阵（不依赖字体），样式与预览图的圆角标签略有差异。
- macOS 托盘子菜单代码已实现，但本机无 macOS 环境，未做真机菜单展开验收。

---

# 业务工作流 P2 验收记录

分支：`feat/biz-workflows-p2`（基于 `master` 29358a4）
日期：2026-12-14

## 截图

| 图 | 说明 |
|---|---|
| `biz-workflows-shots/04-history-batch-upload.png` | 历史页底部：批量上传卡（成功 / 失败重试 / 跳过三态注入样例）+ 上传链接管理卡（MD / URL / 打开 / 移除） |
| `biz-workflows-shots/05-scroll-wizard.png` | 滚动截图状态窗：① 选区域 → ② 滚动 → ③ 完成三步提示 + 已拼接帧数/高度 |
| `biz-workflows-shots/06-history-upload-progress.png` | 端到端批量上传进行中：2/4 已上传、当前项「上传中」、剩余「等待」；链接卡已出现 2 条 mock 链接 |
| `biz-workflows-shots/07-history-upload-done.png` | 端到端批量上传完成：4/4、失败 0；链接管理卡 4 条链接（MD / URL / 打开 / 移除） |

## 1. 长截图：分步提示 + 固定页头/页脚去重

- 状态窗增加三步提示条（`padada-ui/src/scroll.rs::paint_steps`）：
  `① 选区域（完成）› ② 滚动（进行中）› ③ 完成（按钮）`。
  只有文字状态，不弹模态框、不拦截滚动/按键；原有 Esc / Enter / P / 自动-手动切换全部保留。
- `padada-core::stitch` 新增：
  - `detect_fixed_bands(prev, next) -> FixedBands`：逐行比较两帧的顶部条带与底部条带，
    相同行视为固定页头/页脚；单条上限 30% 画面高，整段相同则放弃（无法判断边界）。
  - `find_overlap_with_bands(...)`：只在去掉固定条带后的内容区里找重叠。
  - `Stitcher`：第一帧页脚先裁掉 → 后续帧只追加内容区新增行 → 结束时把页脚接回底部一次。
    检测不到条带时走原来的整帧重叠匹配；重叠不足仍 `NoOverlap` 由 app 整帧兜底。
- 单测（`padada-core/src/stitch.rs`）：
  `detects_fixed_header_and_footer_bands`、`overlap_is_measured_inside_content_only`、
  `fixed_bands_are_stitched_once`、`fixed_footer_only_is_deduped_once`、
  `without_fixed_bands_behavior_matches_plain_step`、`identical_framed_frames_are_unchanged`。

## 2. 图床批量上传 + 链接管理

- 历史页复用既有多选：新增「批量上传」卡。
  - `core::upload_queue::UploadQueue` 纯状态机：`Queued / Uploading / Done / Failed / Skipped`，
    `next_queued / mark_uploading / succeed / fail / retry / counts / finished / urls`；
    失败项可逐项重试，跳过项（文字/文件历史）不冒充失败。
  - `app::global::upload`：每条消息只推进一项，后台线程编码并上传，主线程非阻塞收结果；
    复用 `active_upload_provider()` 与现有图床日志 `log_upload()`。
  - 成功即把链接写回 `HistoryEntry.link` 与 `index.json`；失败只改队列状态，
    不删除任何历史/图片（`storage::set_history_link` 只改 link 字段）。
- 新增「上传链接」卡：列出带链接的历史，提供 `MD`（Markdown）、`URL`（纯链接）、
  `打开`（系统默认浏览器，新增平台能力 `ShellBackend::open_url`）、`移除`（只清链接记录）。
- 单测：
  - `upload_queue` 4 条（顺序推进/结束判定、失败单项重试、拒绝非失败项、计数与 URL 顺序）。
  - `imagehost::link` 3 条（Markdown 包装、纯 URL 不变、开关同源）。

## 端到端 walkthrough（≤3 步）

### A · 历史批量上传

1. 设置 → 历史记录，多选若干截图条目。
2. 点「批量上传」卡的「上传所选 N」；卡内显示 `图床 / 完成数 / 失败数` 与逐项状态。
3. 失败项点「重试」；完成后到「上传链接」卡复制 MD/URL、打开或移除记录。

本机端到端实跑（2026-12-14）：隔离 `LOCALAPPDATA` + 本地 mock 图床
（`POST http://127.0.0.1:8799/upload`，返回 `{"url": ...}`），全选 4 条历史 →
点「上传所选 4」→ mock 收到 4 次 POST（每次 2055 字节）→ 进度截图 2/4、
完成截图 4/4，链接管理卡出现 4 条 `http://127.0.0.1:8799/files/{n}.png`。

### B · 长截图

1. 框选区域后从动作栏进入长截图（或托盘/工作流入口）。
2. 状态窗显示三步提示；自动或手动滚动页面，拼接帧数与高度实时更新。
3. 点「完成」/Enter 进入编辑器；固定页头/页脚只保留一次，Toast 报告去除高度。

## 验证

- `cargo check --workspace --locked`：0 error / 0 warning。
- `cargo test --workspace --locked`：全部通过（core 195 + app 47 + platform 69 + ui 118 + render 11 + shell 4）。
- `python tools/ui_check_static.py`：3 项全过。
- `python tools/ui_check.py`（dark）：全部通过。
- `python tools/ui_check.py --skin light`：全部通过。

## 已知缺口

- 固定页头/页脚检测按「整行相似度」判断，纯色大块背景可能被判成固定条带；
  已用 30% 上限 + 整段相同即放弃来兜底，检测失败回退原拼接。
- 批量上传同一时刻只使用「当前默认/第一家可用图床」，不支持每条记录选不同图床。
- 「移除」只删除链接记录（`HistoryEntry.link`），本地历史与图片保留；没有独立的链接回收站。
- 队列截图使用 `PADADA_DEBUG_UPLOAD_QUEUE=1` 注入三态样例；真实网络上传仍用现有
  custom-http mock/真机图床验证，未在本轮用真实云账号回归六家签名。
