//! 标签页（多内容分区）：底部 1px 通栏线 + 2px 亮蓝指示条。
//!
//! 与分段控件区分：分段是"互斥选项"（槽底 + 蓝滑块），标签页是"切换内容分区"
//! （无槽底、底部指示条）。全项目只此一份，禁止页面自己画下划线。

use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};

use super::text_ink_centered;

/// 画一行标签页，返回被点击的索引。
pub fn tabs(ui: &mut Ui, id: &str, labels: &[&str], selected: usize) -> Option<usize> {
    let font = theme::text_body();
    let gap = crate::layout::control::TAB_GAP;
    let h = crate::layout::control::TAB_H;
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap((*l).to_owned(), font.clone(), theme::text_primary())
                    .size()
                    .x
            }) + 20.0
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * labels.len().saturating_sub(1) as f32;
    let (row, _) = ui.allocate_exact_size(vec2(total.max(1.0), h), Sense::hover());
    let p = ui.painter();
    p.line_segment(
        [pos2(row.min.x, row.max.y - 0.5), pos2(row.max.x, row.max.y - 0.5)],
        Stroke::new(1.0, theme::border_divider()),
    );
    let mut x = row.min.x;
    let mut clicked = None;
    for (i, (label, w)) in labels.iter().zip(widths.iter()).enumerate() {
        let r = Rect::from_min_size(pos2(x, row.min.y), vec2(*w, h));
        let resp = ui
            .interact(r, ui.scope_id().with((id, i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let active = i == selected;
        let color = if active {
            theme::text_primary()
        } else if resp.hovered() {
            theme::text_primary()
        } else {
            theme::text_secondary()
        };
        text_ink_centered(
            p,
            Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - 2.0)),
            label,
            if active {
                theme::text_body_medium()
            } else {
                font.clone()
            },
            color,
            r.width(),
        );
        if active {
            p.rect_filled(
                Rect::from_min_size(
                    pos2(r.min.x + 4.0, row.max.y - crate::layout::control::TAB_INDICATOR_H),
                    vec2(r.width() - 8.0, crate::layout::control::TAB_INDICATOR_H),
                ),
                cr(1),
                theme::accent(),
            );
        }
        if resp.clicked() {
            clicked = Some(i);
        }
        x += *w + gap;
    }
    clicked
}
