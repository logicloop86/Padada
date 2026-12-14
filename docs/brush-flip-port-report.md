# issue-003 笔刷翻转移植报告（fix/brush-flip-port）

日期：2026-12-14
目标：把 `D:\AiProjects\padada\.tmp-issue-003`（分支 `fix/brush-flip`，base `c46992b`，
仅有未提交改动）的「画笔/荧光笔跨轴缩放镜像翻转」移植到最新 master `b6a6dea`。

> 源副本只读，未改动/删除。其未提交 diff 覆盖 `AGENTS.md`、`crates/padada-app/src/app/edit/mod.rs`、
> `crates/padada-core/src/geometry.rs` 三处。

## 1. 结构适配（未整文件覆盖）

源副本的 `edit/mod.rs` 仍是单体文件；最新 master 已拆成
`edit/selection.rs`（拖拽起点）、`edit/input/drag.rs`（拖动分支）、`edit/input/press.rs`。
移植按「意图」落到新位置：

| 源副本改动 | 落点（master 结构） |
|---|---|
| `core/geometry.rs` 新增 `resize_stroke` + 测试 | 同名文件，函数放在 `resize_by_handle` 之后，测试并入 `mod tests` |
| `is_stroke` / `resize_points` 自由函数（edit/mod.rs 顶部） | `app/edit/selection.rs`（`pub(super)`） |
| `group_resize_start` 的 originals 用 `resize_points` | `app/edit/selection.rs::group_resize_start` |
| `stroke_resize_start` 用 `is_stroke` + `resize_points` | `app/edit/selection.rs::stroke_resize_start` |
| `Drag::ResizingGroup` 笔迹分支走 `resize_stroke` | `app/edit/input/drag.rs` 的 `ResizingGroup` 处理 |
| `Drag::ResizingStroke` 改用 `resize_stroke`、`rotation=0` | `app/edit/input/drag.rs` 的 `ResizingStroke` 处理 |
| `AGENTS.md` 公共实现表新增一行 | 已加入「已登记公共实现」表 |

**与源副本有意的差异（适配 master 既有修复）**：
- master 的 `group_resize_start` 已改用「原始点集包围盒」（避免 `bounds()` 描边 padding 导致多选漂移）。
  移植保留该修复，并按同源原则让包围盒也走 `resize_points`，保证「包围盒坐标系 == 映射点集坐标系」；
  非笔迹标注 `resize_points` 等于 `points.clone()`，行为不变。
- `drag.rs` 里判断笔迹的旧 `matches!(Pen|Highlighter)` 复用同一个 `is_stroke`，避免第二份判定。

## 2. 行为

`resize_stroke(original, handle, pointer, bounds, points)`：
- 锚点 = 被拖手柄的对角 `handles[(handle+4)%8]`；
- 比例用 `target.w.copysign(pointer - anchor) / (start - anchor)` 还原**带符号**比例；
- 指针越过锚点即负比例 ⇒ 整条点集相对锚点镜像，锚点一端钉住；
- 指针落回锚点（矩形退化）返回 `None`，与 `resize_by_handle` 一致；
- 旋转过的笔迹先 `point_rotator()` 转到画布坐标再缩放，之后 `rotation` 归零（旋转已烘进点集）。

## 3. 提交

- `7404af7` `fix(edit): 画笔/荧光笔跨轴缩放支持镜像翻转`（代码 + 测试 + AGENTS + FEATURES）
- `f129a06` `docs(features): 记录画笔翻转的 ui_check GUI 验收缺口`
- 本报告随其后提交。

分支：`fix/brush-flip-port`（基于 `b6a6dea`），**未合并、未推送**。

## 4. 测试

- `cargo check --workspace --locked`：exit 0，0 error / 0 warning。
- `cargo test --workspace --locked`：exit 0，**462 passed / 0 failed / 7 ignored**。
  - padada-app 51、padada-core 208、export_golden 1、padada-platform 70(+7 ignored)、
    padada-render 11、padada-shell 4、padada-ui 117、doc-tests 0。
- 新增测试（全部通过）：
  - `geometry::tests::stroke_resize_keeps_anchor_and_reverses_when_crossed`
    （四角 × 正/负比例：锚点不动、其余点镜像、退化 None）
  - `geometry::tests::stroke_resize_scales_linearly_without_flip`
  - `app::edit::group_drag_tests::dragging_stroke_handle_across_anchor_flips_points`
    （真实按下/拖动/松手：锚点侧点留在原处、最左点跨到锚点右侧）
- `python tools/ui_check_static.py`：✅ 全部通过（帧内零系统调用）。

## 5. 截图 / ui_check GUI

**缺口**：`python tools/ui_check.py` 深/浅两套本轮未跑。机器上有一个不属于本 worktree 的
提权 `padada.exe`（PID 13156，父进程已退出，CPU 空闲）持有单实例锁，
`ui_check_platform.prepare()` 按设计拒绝并提示「检测到另一个 padada 实例」。
按协调者指示不终止该进程，深/浅 GUI 截图列为遗留项。

解除后复跑：
```
python tools/ui_check.py
python tools/ui_check.py --skin light
```
本改动只触及 `core::geometry` 与 `app::edit`，不涉及设置页布局，故 ui_check 预期不受影响。

## 6. 改动文件

```
AGENTS.md
crates/padada-core/src/geometry.rs
crates/padada-app/src/app/edit/selection.rs
crates/padada-app/src/app/edit/input/drag.rs
crates/padada-app/src/app/edit/group_drag_tests.rs
docs/FEATURES.md
docs/brush-flip-port-report.md
```
