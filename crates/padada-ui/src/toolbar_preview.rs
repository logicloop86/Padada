//! 工具栏页顶部的**布局预览图**：一张“假截图”，把当前主/侧工具栏画在选区周围。
//!
//! 几何全部来自 `layout::tool_grid`，值取原版实测 / 源码常量：
//! 选区左边 44、右边留 70、上 22、下 43；迷你按钮 15、间距 3、内距 6；
//! 主条在选区下方 10、侧条在选区右侧 10。
//!
//! 预览图里画的是**同一套图标**（`tool_icons`），所以调图标只改一处，
//! 工具格和预览条同时生效。

use padada_core::toolbar::{IconRole, ToolbarItem, ToolbarLayout};
use egui::{pos2, vec2, Color32, Painter, Rect, Shape, Stroke, Ui};

use crate::layout::tool_grid::{
    HANDLE, MINI_BTN, MINI_GAP, MINI_OFFSET, MINI_PAD, MOCK_BLOCK_X1, MOCK_H, MOCK_PILL_DY,
    MOCK_PILL_H, MOCK_PILL_X0, MOCK_PILL_X1, PREVIEW_MARGIN, PREVIEW_RADIUS, SEL_BOTTOM, SEL_LEFT,
    SEL_RIGHT, SEL_TOP, SIDE_MIN_H,
};
use crate::theme::{self, cr};
use crate::tool_icons;

/// 迷你工具条的厚度：按钮 + 上下内距。
pub fn bar_thickness() -> f32 {
    MINI_BTN + MINI_PAD * 2.0
}

/// 一条工具条排开 `count` 个按钮需要的长度。
fn capsule_run(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    count as f32 * MINI_BTN + (count - 1) as f32 * MINI_GAP + MINI_PAD * 2.0
}

/// 画整块预览图（调用方先按 `PREVIEW_H` 占好位）。
pub fn show(ui: &mut Ui, rect: Rect, layout: &ToolbarLayout) {
    let p = ui.painter().with_clip_rect(rect);

    paint_backdrop(&p, rect);

    let sel = selection_rect(rect);
    // 选区太小说明预览区被压扁了，画出来只会是一团噪点
    if sel.width() > 20.0 && sel.height() > 20.0 {
        paint_selection(&p, sel);
    }

    // 工具条只画在"截图区"里：真机的截图区在 `MOCK_H` 处截断，主条因此只露 9px。
    let mock = mock_rect(rect);
    let mp = p.with_clip_rect(mock.intersect(p.clip_rect()));
    paint_primary(&mp, rect, sel, &layout.primary);
    paint_side(&mp, rect, sel, &layout.side);
}

/// 背景：湖蓝竖向渐变 + 圆角。
///
/// 渐变必须铺满整块（顶部就是渐变顶色、底部就是渐变底色），
/// 圆角靠 `paint_corner_arcs` 用卡片底色削出来 —— 不能像早期实现那样
/// 只用渐变铺中间那段，否则上下各 12px 是纯顶色，与真机不一致。
fn paint_backdrop(p: &Painter, rect: Rect) {
    crate::widgets::paint_vertical_gradient(p, rect, theme::preview_top(), theme::preview_bottom());
    crate::widgets::paint_corner_arcs(p, rect, PREVIEW_RADIUS as f32, theme::tool_card_bg());

    // 示例图底部的两块浅色：真机预览图里就有，缺了它们下半部会显得空荡，
    // 而且用户圈出来的那一条正好压在它们上面（实测位置见 `layout::tool_grid::MOCK_PILL_*`）。
    let pill = Rect::from_min_size(
        pos2(rect.min.x + MOCK_PILL_X0, rect.min.y + MOCK_PILL_DY),
        vec2(MOCK_PILL_X1 - MOCK_PILL_X0, MOCK_PILL_H),
    );
    p.rect_filled(pill, cr(5), theme::preview_mock_pill());
    let block = Rect::from_min_max(
        pos2(pill.max.x, pill.min.y),
        pos2(rect.min.x + MOCK_BLOCK_X1, pill.max.y + 1.0),
    );
    p.rect_filled(block, cr(3), theme::preview_mock_block());
}

/// 「截图区」：预览图里真正画截图内容的那块。真机在这里把工具条裁掉，
/// 所以主工具条只露出 9px（条本身 27 高）。见 `layout::tool_grid::MOCK_H` 的注释。
fn mock_rect(preview: Rect) -> Rect {
    // +1：真机主条实测占 275..283、图标残影落在 284 那一行（抗锯齿行），
    // 裁到 284 会少一行，条底和残影整体上移 1px。
    Rect::from_min_max(
        preview.min,
        pos2(preview.max.x, (preview.min.y + MOCK_H + 1.0).min(preview.max.y)),
    )
}

/// 选区：绿色虚线框 + 8 个手柄圆点。
fn selection_rect(preview: Rect) -> Rect {
    Rect::from_min_max(
        pos2(preview.min.x + SEL_LEFT, preview.min.y + SEL_TOP),
        pos2(
            preview.max.x - SEL_RIGHT,
            preview.max.y - SEL_BOTTOM,
        ),
    )
}

fn paint_selection(p: &Painter, sel: Rect) {
    let color = theme::capture_accent();
    let stroke = Stroke::new(1.5, color);

    // 四条边按 [5, 3] 的节奏虚线（egui 只支持直段虚线，四角本来就是手柄）
    let edges = [
        [sel.left_top(), sel.right_top()],
        [sel.right_top(), sel.right_bottom()],
        [sel.right_bottom(), sel.left_bottom()],
        [sel.left_bottom(), sel.left_top()],
    ];
    for e in edges {
        p.extend(Shape::dashed_line(&e, stroke, 5.0, 3.0));
    }

    // 8 个手柄：四角 + 四边中点
    let r = HANDLE / 2.0;
    let points = [
        sel.left_top(),
        pos2(sel.center().x, sel.min.y),
        sel.right_top(),
        pos2(sel.max.x, sel.center().y),
        sel.right_bottom(),
        pos2(sel.center().x, sel.max.y),
        sel.left_bottom(),
        pos2(sel.min.x, sel.center().y),
    ];
    for pt in points {
        p.circle_filled(pt, r, color);
    }
}

/// 主工具栏：贴在选区下方，右对齐（越界向左夹），过宽就裁在可见区域内。
fn paint_primary(p: &Painter, preview: Rect, sel: Rect, items: &[ToolbarItem]) {
    if items.is_empty() {
        return;
    }
    let run = capsule_run(items.len());
    let max_width = (preview.width() - PREVIEW_MARGIN * 2.0).max(bar_thickness());
    let width = run.min(max_width);
    // 真机主条在预览区里**水平居中**（实测 302..674，预览 286..692）
    let x = preview.center().x - width / 2.0;
    let bar = Rect::from_min_size(
        pos2(x, sel.max.y + MINI_OFFSET),
        vec2(width, bar_thickness()),
    );
    paint_strip(p, bar, items, false, run);
}

/// 侧工具栏：贴着选区右侧，从选区底边往上排；太高就按选区高度截断。
fn paint_side(p: &Painter, preview: Rect, sel: Rect, items: &[ToolbarItem]) {
    if items.is_empty() {
        return;
    }
    let run = capsule_run(items.len());
    // 真机侧条：**顶对齐选区顶边**、高度有最小值 154（7 个按钮只占 135，
    // 底下留 19px 空），不是早先实现的"贴着选区底边往上排"。
    // 实测 130..283，正好是 选区顶 129.5 + 154。
    let height = run.max(SIDE_MIN_H).min(preview.height());
    let bar = Rect::from_min_size(
        pos2(sel.max.x + MINI_OFFSET, sel.min.y),
        vec2(bar_thickness(), height),
    );
    let _ = preview;
    paint_strip(p, bar, items, true, run);
}

/// 一条迷你工具条：圆角暗底 + 一排 15×15 的图标格。
///
/// `run` 是**内容长度**（可能大于可见长度）：超出部分被 `bar` 裁掉，
/// 与原版「可横向/纵向滚动、默认停在起点」的表现一致。
fn paint_strip(p: &Painter, bar: Rect, items: &[ToolbarItem], vertical: bool, run: f32) {
    let clip = p.with_clip_rect(bar.intersect(p.clip_rect()));
    clip.rect_filled(bar, cr(5), theme::preview_bar());
    // **不画按钮分隔线**：真机预览里这个尺寸下看不到竖线（实测条内是纯色 + 图标残影），
    // 我方早先每格画一条 1px 竖线，进到 9px 高的可见区后变成一排亮 tick，比真机脏。

    // 相邻按钮之间的 1px 分隔（原版条上每个按钮之间有暗缝）
    for (index, item) in items.iter().enumerate() {
        let slot = if vertical {
            Rect::from_min_size(
                pos2(bar.min.x + MINI_PAD, bar.min.y + MINI_PAD + index as f32 * (MINI_BTN + MINI_GAP)),
                vec2(MINI_BTN, MINI_BTN),
            )
        } else {
            Rect::from_min_size(
                pos2(bar.min.x + MINI_PAD + index as f32 * (MINI_BTN + MINI_GAP), bar.min.y + MINI_PAD),
                vec2(MINI_BTN, MINI_BTN),
            )
        };
        // 只画落在可见范围内的按钮
        if !slot.intersects(bar) {
            continue;
        }
        let color: Color32 = match item.tint_role() {
            IconRole::Danger => theme::danger(),
            IconRole::Accent => theme::capture_accent(),
            IconRole::Normal => Color32::WHITE,
        };
        let icon_rect = Rect::from_center_size(slot.center(), vec2(MINI_BTN - 4.0, MINI_BTN - 4.0));
        tool_icons::paint(&clip, icon_rect, *item, color, theme::preview_bar());

    }
    let _ = run;
}

/// 预览图推荐高度（当前侧工具栏条数决定；原版 range 188..）。
pub fn preferred_height(layout: &ToolbarLayout) -> f32 {
    let side_run = capsule_run(layout.side.len());
    let content = side_run.clamp(116.0, capsule_run(7));
    (bar_thickness() + 16.0 + crate::layout::tool_grid::SEL_TOP + content).max(188.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use padada_core::toolbar::ToolbarLayout;

    #[test]
    fn 迷你条厚度与实测一致() {
        // 实测主条 y 275..302、侧条宽 27
        assert_eq!(bar_thickness(), 27.0);
    }

    #[test]
    fn 出厂布局的预览高度与实测一致() {
        // 实测预览区 199px
        assert!((preferred_height(&ToolbarLayout::default_layout()) - 200.0).abs() <= 1.5);
    }

    #[test]
    fn 主条起点与实测一致() {
        // 预览区 x 286..692 → 内宽 406；主条 23 个工具超宽 → 从 14 起、宽 378
        let preview = Rect::from_min_size(pos2(286.0, 108.0), vec2(406.0, 199.0));
        let sel = selection_rect(preview);
        assert_eq!(sel.min.x, 330.0, "选区左边 = 预览左 + 44");
        assert_eq!(sel.max.x, 622.0, "选区右边 = 预览右 - 70");
        assert_eq!(sel.max.y, 264.0, "选区底 = 预览底 - 43");
        let run = capsule_run(23);
        let width = run.min(406.0 - 28.0);
        assert_eq!(width, 378.0);
    }
}
