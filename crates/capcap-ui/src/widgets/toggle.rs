//! 胶囊开关：全应用唯一的外观实现（纯绘制 + 交互两版）。

use egui::{pos2, vec2, Color32, Painter, Rect, Response, Sense, Ui};

use crate::theme::{self, cr};

use super::{TOGGLE_H, TOGGLE_W};

/// 只画开关本体，不处理交互（供行容器复用，保证全应用只有一份开关外观）。
fn paint_toggle(p: &Painter, rect: Rect, on: bool, t: f32) {
    paint_toggle_shaped(p, rect, on, t, ToggleShape::Circle)
}

/// 开关把手的两种形状（对应真机两种 controlSize）：
/// - `Circle`：常规尺寸（34×20），把手是正圆 ⌀16；
/// - `Pill`：large 尺寸（42×21），把手是 26×18 的圆角条，**不是圆**。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToggleShape {
    Circle,
    Pill,
}

pub fn paint_toggle_shaped(p: &Painter, rect: Rect, on: bool, t: f32, shape: ToggleShape) {
    let track = lerp_color(theme::toggle_off(), theme::switch_on(), t);
    p.rect_filled(rect, cr((rect.height() / 2.0) as u8), track);
    let kn_h = rect.height() - 4.0;
    let kn_w = match shape {
        ToggleShape::Circle => kn_h,
        // 真机大号开关：轨道 44×20、滑块 26×16，左右各留 2（实测 666..709 / 668..693）
        ToggleShape::Pill => 26.0,
    };
    let r = kn_w / 2.0;
    let travel = rect.width() - kn_w - 4.0;
    let cx = rect.min.x + 2.0 + r + travel * t;
    match shape {
        ToggleShape::Circle => {
            p.circle_filled(pos2(cx, rect.center().y), kn_h / 2.0, theme::toggle_knob());
        }
        ToggleShape::Pill => {
            let kr = Rect::from_center_size(pos2(cx, rect.center().y), vec2(kn_w, kn_h));
            p.rect_filled(kr, cr((kn_h / 2.0) as u8), theme::toggle_knob());
        }
    }
    let _ = on;
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 独立的胶囊开关（用于没有整行标题的场景）。
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(TOGGLE_W, TOGGLE_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    paint_toggle(ui.painter(), rect, *on, t);
    resp
}

/// 指定尺寸的开关（本页 large 尺寸 42×21 用）。外观仍走 `paint_toggle`，不另写一份。
pub fn toggle_at(ui: &mut Ui, rect: Rect, id: &str, on: &mut bool) -> bool {
    toggle_at_shaped(ui, rect, id, on, ToggleShape::Pill)
}

/// 指定把手形状的开关（large 尺寸用 `Pill`）。
pub fn toggle_at_shaped(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    on: &mut bool,
    shape: ToggleShape,
) -> bool {
    let mut resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    paint_toggle_shaped(ui.painter(), rect, *on, t, shape);
    resp.changed()
}

