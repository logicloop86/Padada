//! 倒计时视图：紧凑圆环胶囊（窗口本身是 240×120 的小置顶层）。
//!
//! 只画不判断：剩余秒数、目标屏、何时结束都由 app 层决定。
//! 倒计时期间屏幕保持实时可见，用户可以展开右键菜单/Tooltip，归零后 app 再抓屏。

use padada_core::i18n::tr;
use padada_core::Lang;
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

use crate::theme;
use crate::widgets;

pub struct CountdownView {
    pub remaining: u32,
    pub total: u32,
    pub lang: Lang,
}

/// 圆环进度：剩余/总数，0..1。
pub(crate) fn ring_progress(remaining: u32, total: u32) -> f32 {
    if total == 0 {
        0.0
    } else {
        (remaining as f32 / total as f32).clamp(0.0, 1.0)
    }
}

pub fn show(ui: &mut Ui, view: &CountdownView) {
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    painter.rect_filled(full, egui::CornerRadius::ZERO, theme::bg_window());

    let panel = Rect::from_center_size(full.center(), vec2(212.0, 92.0));
    painter.rect_filled(panel, crate::theme::cr(14), theme::bg_overlay_bar());
    painter.rect_stroke(
        panel,
        crate::theme::cr(14),
        Stroke::new(1.0, theme::border_popover()),
        egui::StrokeKind::Inside,
    );

    // 圆环：全圆轨道 + 按剩余秒数收缩的强调色弧。
    let ring_c = pos2(panel.min.x + 40.0, panel.center().y);
    let radius = 28.0;
    painter.circle_stroke(ring_c, radius, Stroke::new(4.0, theme::slider_track()));
    let progress = ring_progress(view.remaining, view.total);
    if progress > 0.0 {
        let steps = 64;
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let a = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * progress * i as f32 / steps as f32;
            pts.push(pos2(
                ring_c.x + radius * a.cos(),
                ring_c.y + radius * a.sin(),
            ));
        }
        painter.add(egui::Shape::line(
            pts,
            Stroke::new(4.0, theme::accent()),
        ));
    }
    widgets::text_ink_centered(
        &painter,
        Rect::from_center_size(ring_c, vec2(58.0, 58.0)),
        &view.remaining.to_string(),
        theme::text_countdown(),
        theme::text_primary(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        &painter,
        Rect::from_min_max(
            pos2(panel.min.x + 76.0, panel.min.y + 18.0),
            pos2(panel.max.x - 12.0, panel.min.y + 44.0),
        ),
        tr(view.lang, "准备截图", "Get ready"),
        theme::text_body_medium(),
        theme::text_primary(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        &painter,
        Rect::from_min_max(
            pos2(panel.min.x + 76.0, panel.min.y + 46.0),
            pos2(panel.max.x - 12.0, panel.min.y + 72.0),
        ),
        tr(view.lang, "按 Esc 取消", "Press Esc to cancel"),
        theme::text_sub(),
        theme::text_secondary(),
        f32::INFINITY,
    );

    let _ = ui.interact(full, ui.scope_id().with("countdown"), Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_progress_tracks_remaining() {
        assert_eq!(ring_progress(3, 3), 1.0);
        assert_eq!(ring_progress(0, 3), 0.0);
        assert!((ring_progress(2, 3) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(ring_progress(1, 0), 0.0);
    }
}
