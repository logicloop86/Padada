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
