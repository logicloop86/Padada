//! 胶囊开关：全应用唯一的外观实现（纯绘制 + 交互两版）。
//!
//! 全项目只有**一种**开关外观：44×20 圆角轨道 + ⌀16 圆形把手。
//! 早先按真机两种 controlSize 做过"圆把手 / 胶囊把手"两版，结果同一页里
//! 行高不同就换一种形状，看起来像控件没统一，现已合并为这一份。

use egui::{pos2, vec2, Color32, Painter, Rect, Response, Sense, Ui};

use crate::theme::{self, cr};

use super::{TOGGLE_H, TOGGLE_W};

/// 只画开关本体，不处理交互（供行容器复用，保证全应用只有一份开关外观）。
/// `t` 是 0..1 的动画进度（`animate_bool` 的输出）。
pub fn paint_toggle(p: &Painter, rect: Rect, t: f32) {
    paint_toggle_state(p, rect, t, true);
}

/// 带禁用态的开关绘制：整体 opacity 0.45（规范 3.5）。
pub fn paint_toggle_state(p: &Painter, rect: Rect, t: f32, enabled: bool) {
    let track = lerp_color(theme::toggle_off(), theme::switch_on(), t);
    let knob = theme::toggle_knob();
    let (track, knob) = if enabled {
        (track, knob)
    } else {
        (track.gamma_multiply(0.45), knob.gamma_multiply(0.45))
    };
    p.rect_filled(rect, cr((rect.height() / 2.0) as u8), track);
    let kn = rect.height() - 4.0;
    let travel = rect.width() - kn - 4.0;
    let cx = rect.min.x + 2.0 + kn / 2.0 + travel * t;
    p.circle_filled(pos2(cx, rect.center().y), kn / 2.0, knob);
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    theme::mix(a, b, t.clamp(0.0, 1.0))
}

/// 开关动画进度：统一 120ms ease-out（规范 3.7）。
///
/// 旧实现点击当帧把时长设成 0，视觉上"瞬移"，看不出开关在动；现在点击帧也
/// 走同一段动画，且 `animate_bool_with_time` 会从当前进度续播，不会闪回。
pub fn toggle_progress(ui: &Ui, id: egui::Id, on: bool, _clicked: bool) -> f32 {
    ui.ctx().animate_bool_with_time(id, on, 0.12)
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
    paint_toggle_state(ui.painter(), rect, t, enabled);
    resp
}

/// 指定矩形位置的开关（页面用绝对坐标摆放时用）。外观与尺寸规则同 `toggle`，
/// 只有"放在哪"由调用方决定。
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
    paint_toggle_state(ui.painter(), rect, t, enabled);
    resp.changed()
}
