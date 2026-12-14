//! 折叠卡头：全项目唯一实现（规范 3.5）。
//!
//! 图床页与翻译页共用：标题 +（可选）说明 + 单一旋转箭头 + 右侧开关。
//! 页面只负责给出几何（各页行高不同），视觉与命中规则都在这里。

use egui::{pos2, vec2, Painter, Pos2, Rect, Sense, Stroke, Ui};

use crate::theme;

use super::{text_ink_left, toggle_at, TOGGLE_H, TOGGLE_W};

/// 折叠卡头的内容。
pub struct FoldHeader<'a> {
    pub title: &'a str,
    pub desc: Option<&'a str>,
    pub hint: &'a str,
    pub expanded: bool,
    /// 状态徽标：`(文字, 是否成功)`。
    pub status: Option<(&'a str, bool)>,
}

/// 折叠卡头的几何（页面按自己的行高/内距给出，不搞统一魔数）。
pub struct FoldGeometry {
    /// 整个可点击/悬停的头部矩形（含开关区）。
    pub header: Rect,
    pub title: Rect,
    pub desc: Option<Rect>,
    /// 箭头中心（16×16 命中框）。
    pub chevron: Pos2,
    pub toggle: Rect,
    /// 点击展开/收起的头部热区（一般从卡片左边到箭头左边）。
    pub head: Rect,
}

/// 折叠卡头的一次交互结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FoldResponse {
    /// 点了标题/箭头（展开态反转）。
    pub toggled: bool,
    /// 开关被拨动（值已写回传入的 `on`）。
    pub toggle_changed: bool,
}

/// 画折叠卡头并处理交互。`on` 是卡片开关的当前值，被点击时原地翻转。
pub fn fold_header(
    ui: &mut Ui,
    g: &FoldGeometry,
    head: &FoldHeader<'_>,
    id: &str,
    on: &mut bool,
) -> FoldResponse {
    let p = ui.painter();
    let hot = ui.rect_contains_pointer(g.header);
    if hot {
        p.rect_filled(
            g.header,
            egui::CornerRadius {
                nw: crate::layout::grid::RADIUS_LG,
                ne: crate::layout::grid::RADIUS_LG,
                sw: 0,
                se: 0,
            },
            theme::bg_card_hover(),
        );
    }
    if head.expanded {
        p.line_segment(
            [
                egui::pos2(g.header.min.x + 12.0, g.header.max.y),
                egui::pos2(g.header.max.x - 12.0, g.header.max.y),
            ],
            Stroke::new(1.0, theme::border_divider()),
        );
    }
    paint_title_desc(p, g, head);
    if let Some((text, ok)) = head.status {
        paint_status_badge(p, g, text, ok);
    }

    // 头部热区：整行标题可点；箭头单独命中，两者效果一致。
    let head_resp = ui
        .interact(
            g.head,
            ui.scope_id().with(("fold-head", id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(head.hint);
    let chev_resp = ui
        .interact(
            Rect::from_center_size(g.chevron, vec2(16.0, 16.0)),
            ui.scope_id().with(("fold-chev", id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(head.hint);
    paint_chevron(p, g.chevron, head.expanded, chev_resp.hovered());
    let toggle_changed = toggle_at(ui, g.toggle, id, on);
    FoldResponse {
        toggled: head_resp.clicked() || chev_resp.clicked(),
        toggle_changed,
    }
}

/// 状态徽标：放在箭头左侧，success/warning 语义色（规范 3.5）。
fn paint_status_badge(p: &Painter, g: &FoldGeometry, text: &str, ok: bool) {
    let galley = p.layout_no_wrap(
        text.to_owned(),
        theme::text_caption(),
        if ok {
            theme::success_fg()
        } else {
            theme::warning_fg()
        },
    );
    let w = galley.size().x + 16.0;
    let rect = Rect::from_min_size(
        pos2(g.chevron.x - 16.0 - w, g.chevron.y - 11.0),
        vec2(w, 22.0),
    );
    p.rect_filled(
        rect,
        egui::CornerRadius::same(crate::layout::grid::RADIUS_XS),
        if ok {
            theme::success_bg()
        } else {
            theme::warning_bg()
        },
    );
    p.galley(rect.min + vec2(6.0, 2.0), galley, if ok {
        theme::success_fg()
    } else {
        theme::warning_fg()
    });
}

/// 只画标题/说明（供不便接交互的页面复用同一排版）。
pub fn paint_title_desc(p: &Painter, g: &FoldGeometry, head: &FoldHeader<'_>) {
    text_ink_left(
        p,
        g.title,
        head.title,
        theme::text_body_medium(),
        theme::text_primary(),
        f32::INFINITY,
    );
    if let (Some(rect), Some(desc)) = (g.desc, head.desc) {
        text_ink_left(
            p,
            rect,
            desc,
            theme::text_caption(),
            theme::text_secondary(),
            f32::INFINITY,
        );
    }
}

/// 单一旋转箭头：展开朝上、收起朝下（沿用旧的 chevron 笔形）。
pub fn paint_chevron(p: &Painter, center: Pos2, expanded: bool, hovered: bool) {
    let color = if hovered {
        theme::text_primary()
    } else {
        theme::text_muted()
    };
    let dx = 2.3;
    let dy = 3.5;
    let arm = 1.0;
    let dir = if expanded { -1.0_f32 } else { 1.0 };
    let tip = pos2(center.x, center.y + dir * dy);
    let stroke = Stroke::new(1.2, color);
    p.line_segment([pos2(center.x - dx, center.y + dir * arm), tip], stroke);
    p.line_segment([tip, pos2(center.x + dx, center.y + dir * arm)], stroke);
}

/// 右侧折叠箭头中心：开关左沿向左留 8pt 间隙。
pub fn chevron_center(toggle: Rect) -> Pos2 {
    pos2(toggle.min.x - 8.0 - 8.0, toggle.center().y)
}

/// 折叠卡右侧开关的占位矩形（页面算几何时统一用它）。
pub fn toggle_rect(right: f32, center_y: f32) -> Rect {
    Rect::from_center_size(
        pos2(right - TOGGLE_W / 2.0, center_y),
        vec2(TOGGLE_W, TOGGLE_H),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_chevron_toggle_regions_do_not_overlap() {
        let toggle = toggle_rect(700.0, 100.0);
        let chev = Rect::from_center_size(chevron_center(toggle), vec2(16.0, 16.0));
        let head = Rect::from_min_max(pos2(20.0, 70.0), pos2(chev.min.x - 8.0, 130.0));
        assert!(!head.intersects(chev));
        assert!(!chev.intersects(toggle));
        assert!(head.right() < chev.left());
    }

    #[test]
    fn toggle_rect_is_right_aligned() {
        let r = toggle_rect(700.0, 100.0);
        assert_eq!(r.max.x, 700.0);
        assert_eq!(r.center().y, 100.0);
        assert_eq!(r.size(), vec2(TOGGLE_W, TOGGLE_H));
    }
}
