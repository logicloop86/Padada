//! 复选框与单选框：CapCap 轻量化语义色 + 完整五态。
//!
//! 这两个控件在旧页面里没有出现，但组件总览与后续表单都会用到；
//! 这里给出**全项目唯一实现**，禁止再用 egui 自带 `Checkbox` / `RadioButton`
//! （它们的方角、灰底与 6pt 圆角和本皮肤不一致）。

use egui::emath::GuiRounding;
use egui::{pos2, vec2, Color32, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use crate::theme::{self, cr};

use super::{text_ink_left, CHECK};

/// 复选框外观：方角 4、18×18；选中 = 钴蓝底 + 白勾，未选 = 白面细描边。
pub fn paint_checkbox(
    p: &Painter,
    rect: Rect,
    checked: bool,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    let ppp = p.pixels_per_point();
    let rect = rect.round_to_pixels(ppp);
    let radius = cr(crate::layout::control::CHECK_RADIUS);
    let (bg, border) = if !enabled {
        (
            theme::control_disabled(),
            theme::border_divider(),
        )
    } else if checked {
        (theme::accent(), theme::accent())
    } else if hovered {
        (
            theme::mix(theme::bg_input(), theme::accent(), 0.06),
            theme::accent(),
        )
    } else {
        (theme::bg_input(), theme::border_input())
    };
    p.rect_filled(rect, radius, bg);
    p.rect_stroke(rect, radius, Stroke::new(1.2, border), StrokeKind::Inside);
    if checked {
        let c = rect.center();
        let ink = if enabled {
            theme::text_on_accent()
        } else {
            theme::text_disabled()
        };
        let st = Stroke::new(1.7, ink);
        p.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 3.2)], st);
        p.line_segment([pos2(c.x - 1.0, c.y + 3.2), pos2(c.x + 4.2, c.y - 3.3)], st);
    }
    if focused && enabled {
        p.rect_stroke(
            rect.expand(2.0),
            cr(6),
            Stroke::new(1.5, theme::border_focus()),
            StrokeKind::Inside,
        );
    }
}

/// 单选框外观：18 圆；选中 = 钴蓝圆环 + 内圆点。
pub fn paint_radio(
    p: &Painter,
    center: egui::Pos2,
    radius: f32,
    selected: bool,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    let (ring, fill) = if !enabled {
        (theme::border_divider(), theme::control_disabled())
    } else if selected {
        (theme::accent(), theme::accent())
    } else if hovered {
        (
            theme::accent(),
            theme::mix(theme::bg_input(), theme::accent(), 0.06),
        )
    } else {
        (theme::border_input(), theme::bg_input())
    };
    p.circle_filled(center, radius, fill);
    p.circle_stroke(center, radius, Stroke::new(1.2, ring));
    if selected {
        p.circle_filled(
            center,
            4.0,
            if enabled {
                theme::text_on_accent()
            } else {
                theme::text_disabled()
            },
        );
    }
    if focused && enabled {
        p.circle_stroke(center, radius + 2.0, Stroke::new(1.5, theme::border_focus()));
    }
}

/// 可交互复选框（无文字）。返回 `Response`。
pub fn checkbox(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(CHECK, CHECK), Sense::click());
    if ui.is_enabled() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
    }
    paint_checkbox(
        ui.painter(),
        rect,
        *on,
        ui.is_enabled(),
        resp.hovered(),
        resp.has_focus(),
    );
    resp
}

/// 可交互复选框 + 右侧标签。
pub fn checkbox_labeled(ui: &mut Ui, text: &str, on: &mut bool) -> Response {
    let (row, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), CHECK + 8.0),
        Sense::click(),
    );
    let box_rect = Rect::from_center_size(
        pos2(row.min.x + CHECK / 2.0, row.center().y),
        vec2(CHECK, CHECK),
    );
    let mut changed = false;
    if ui.is_enabled() && resp.clicked() {
        *on = !*on;
        changed = true;
    }
    if changed {
        ui.ctx().request_repaint();
    }
    paint_checkbox(
        ui.painter(),
        box_rect,
        *on,
        ui.is_enabled(),
        resp.hovered(),
        resp.has_focus(),
    );
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(box_rect.max.x + 8.0, row.min.y),
            row.max,
        ),
        text,
        theme::text_body(),
        if ui.is_enabled() {
            theme::text_primary()
        } else {
            theme::text_disabled()
        },
        f32::INFINITY,
    );
    let mut r = resp;
    if changed {
        r.mark_changed();
    }
    r
}

/// 可交互单选框。
pub fn radio(ui: &mut Ui, selected: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(CHECK, CHECK), Sense::click());
    if ui.is_enabled() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() && !*selected {
            *selected = true;
            resp.mark_changed();
        }
    }
    paint_radio(
        ui.painter(),
        rect.center(),
        CHECK / 2.0,
        *selected,
        ui.is_enabled(),
        resp.hovered(),
        resp.has_focus(),
    );
    resp
}

/// 复选框示例用的颜色占位（避免 gallery 写色值）。
pub fn check_bg(checked: bool) -> Color32 {
    if checked {
        theme::accent()
    } else {
        theme::bg_input()
    }
}
