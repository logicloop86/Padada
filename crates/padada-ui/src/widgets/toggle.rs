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
    let track = lerp_color(theme::toggle_off(), theme::switch_on(), t);
    p.rect_filled(rect, cr((rect.height() / 2.0) as u8), track);
    let kn = rect.height() - 4.0;
    let travel = rect.width() - kn - 4.0;
    let cx = rect.min.x + 2.0 + kn / 2.0 + travel * t;
    p.circle_filled(pos2(cx, rect.center().y), kn / 2.0, theme::toggle_knob());
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 开关的动画进度：点击当帧直接画目标状态，其余帧走正常动画。
///
/// 只用 `animate_bool` 时，点击那一帧画的是**旧**状态（动画从旧值起步），
/// 肉眼就是「点了没反应，过一会儿才滑过去」。用户明确抱怨过这个延迟，
/// 所以点击帧把动画时长设成 0，直接落到新状态。
pub fn toggle_progress(ui: &Ui, id: egui::Id, on: bool, clicked: bool) -> f32 {
    if clicked {
        ui.ctx().animate_bool_with_time(id, on, 0.0)
    } else {
        ui.ctx().animate_bool(id, on)
    }
}

/// 独立的胶囊开关（用于没有整行标题的场景）。
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(TOGGLE_W, TOGGLE_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = toggle_progress(ui, resp.id, *on, resp.clicked());
    paint_toggle(ui.painter(), rect, t);
    resp
}

/// 指定矩形位置的开关（页面用绝对坐标摆放时用）。外观与尺寸规则同 `toggle`，
/// 只有"放在哪"由调用方决定。
pub fn toggle_at(ui: &mut Ui, rect: Rect, id: &str, on: &mut bool) -> bool {
    let mut resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = toggle_progress(ui, resp.id, *on, resp.clicked());
    paint_toggle(ui.painter(), rect, t);
    resp.changed()
}
