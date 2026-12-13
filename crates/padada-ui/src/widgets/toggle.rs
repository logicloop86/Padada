//! 胶囊开关：全应用唯一的外观实现（规范 3.5：40×22 轨道 + ⌀16 圆钮 + 距边 3）。

use egui::{pos2, vec2, Painter, Rect, Response, Sense, Stroke, Ui};

use crate::theme::{self, cr};

use super::{TOGGLE_H, TOGGLE_W};

/// 开关动画时长（规范 3.7：120ms）。
pub const TOGGLE_ANIM_SECS: f32 = 0.12;
/// CapCap 宽胶囊滑块：22×18 圆角胶囊（不是圆点）。
pub const KNOB_W: f32 = 22.0;
pub const KNOB_H: f32 = 18.0;
/// 滑块距轨道边距（竖直居中：(26−18)/2 = 4）。
pub const KNOB_INSET: f32 = 4.0;

/// 滑块矩形（0..1 进度）。绘制与测试共用同一份几何。
pub fn knob_geometry(rect: Rect, t: f32) -> (Rect, f32, f32) {
    let travel = (rect.width() - KNOB_W - KNOB_INSET * 2.0).max(0.0);
    let x = rect.min.x + KNOB_INSET + travel * t.clamp(0.0, 1.0);
    let r = Rect::from_min_size(
        pos2(x, rect.center().y - KNOB_H / 2.0),
        egui::vec2(KNOB_W, KNOB_H),
    );
    (r, KNOB_W, KNOB_H)
}

/// 只画开关本体，不处理交互（供行容器复用）。
pub fn paint_toggle(p: &Painter, rect: Rect, t: f32) {
    paint_toggle_ex(p, rect, t, true, false, false);
}

/// 带禁用态的开关绘制（行容器用）。
pub fn paint_toggle_state(p: &Painter, rect: Rect, t: f32, enabled: bool) {
    paint_toggle_ex(p, rect, t, enabled, false, false);
}

/// 完整 5 态开关绘制：禁用 45%、悬停轨道提亮 6%、Focus 外扩 2pt 环。
pub fn paint_toggle_ex(
    p: &Painter,
    rect: Rect,
    t: f32,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    let mut track = theme::mix(theme::toggle_off(), theme::accent(), t.clamp(0.0, 1.0));
    if hovered && enabled {
        track = theme::mix(track, theme::text_on_accent(), 0.06);
    }
    let mut knob = theme::toggle_knob();
    if !enabled {
        track = track.gamma_multiply(0.45);
        knob = knob.gamma_multiply(0.45);
    }
    p.rect_filled(rect, cr((rect.height() / 2.0) as u8), track);
    let (knob_rect, _, _) = knob_geometry(rect, t);
    p.rect_filled(knob_rect, cr((KNOB_H / 2.0) as u8), knob);
    if focused && enabled {
        p.rect_stroke(
            rect.expand(2.0),
            cr(((rect.height() + 4.0) / 2.0) as u8),
            Stroke::new(1.5, theme::border_focus()),
            egui::StrokeKind::Inside,
        );
    }
}

/// 开关动画进度：统一 120ms ease-out（规范 3.7）。
pub fn toggle_progress(ui: &Ui, id: egui::Id, on: bool, _clicked: bool) -> f32 {
    ui.ctx().animate_bool_with_time(id, on, TOGGLE_ANIM_SECS)
}

/// 独立的胶囊开关（用于没有整行标题的场景）。
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(TOGGLE_W, TOGGLE_H), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
    }
    let t = toggle_progress(ui, resp.id, *on, resp.clicked());
    paint_toggle_ex(ui.painter(), rect, t, enabled, resp.hovered(), resp.has_focus());
    resp
}

/// 指定矩形位置的开关（页面用绝对坐标摆放时用）。
pub fn toggle_at(ui: &mut Ui, rect: Rect, id: &str, on: &mut bool) -> bool {
    let enabled = ui.is_enabled();
    let mut resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
    }
    let t = toggle_progress(ui, resp.id, *on, resp.clicked());
    paint_toggle_ex(ui.painter(), rect, t, enabled, resp.hovered(), resp.has_focus());
    resp.changed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_matches_spec_and_stays_inside_track() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(TOGGLE_W, TOGGLE_H));
        assert_eq!(TOGGLE_W, 44.0);
        assert_eq!(TOGGLE_H, 26.0);
        for (t, check_left) in [(0.0, true), (1.0, false)] {
            let (k, w, h) = knob_geometry(rect, t);
            assert_eq!(w, 22.0);
            assert_eq!(h, 18.0);
            if check_left {
                assert!((k.min.x - (rect.min.x + 4.0)).abs() < 0.01);
            } else {
                assert!((k.max.x - (rect.max.x - 4.0)).abs() < 0.01);
            }
            assert!(k.min.x >= rect.min.x + 3.99);
            assert!(k.max.x <= rect.max.x - 3.99);
            assert_eq!(k.center().y, rect.center().y);
        }
    }

    #[test]
    fn animation_is_120ms() {
        assert_eq!(TOGGLE_ANIM_SECS, 0.12);
        assert!(TOGGLE_ANIM_SECS > 0.0);
    }

    #[test]
    fn hover_tint_is_not_the_plain_track() {
        let off = theme::toggle_off();
        let hovered = theme::mix(off, theme::text_on_accent(), 0.06);
        assert_ne!(off, hovered);
    }
}
