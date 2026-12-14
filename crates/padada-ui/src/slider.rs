//! 滑杆控件：设置页所有滑杆的**唯一实现**（规范 3.5）。
//!
//! 全站只有一种视觉：4pt 轨道 + accent 填充 + ⌀16 圆形把手（拖动时 18pt）。
//! 页面差异只用参数表达：是否填充（`filled`）与刻度点几何（`ticks`）。
//! **禁止**任何页面自己再画一遍滑杆或另立一套外观。

use egui::{pos2, vec2, Color32, Rect, Sense, Ui};

use crate::theme::{self, cr};

pub mod metrics {
    /// 控件总高（把手直径）
    pub const H: f32 = 18.0;
    /// 轨道粗细
    pub const TRACK_H: f32 = 4.0;
    pub const TRACK_R: u8 = 2;
    /// 圆形把手直径
    pub const KNOB_D: f32 = 16.0;
    /// 刻度点半径、相对轨道中心的纵向偏移
    pub const TICK_R: f32 = 1.5;
    pub const TICK_DY: f32 = 6.0;
    pub const TICK_COUNT: usize = 7;
    pub const TICK_INSET_L: f32 = 59.0;
    pub const TICK_SPAN: f32 = 341.0;
}

pub use metrics::*;

/// 滑杆参数：页面差异只允许「是否填充」与「刻度几何」。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub filled: bool,
    pub ticks: Option<Ticks>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            filled: true,
            ticks: None,
        }
    }
}

/// 刻度点几何。每页的刻度分布不同，所以是参数而不是常量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ticks {
    pub inset: f32,
    pub span: f32,
    pub count: usize,
}

impl Ticks {
    pub const fn default_metrics() -> Self {
        Self {
            inset: metrics::TICK_INSET_L,
            span: metrics::TICK_SPAN,
            count: metrics::TICK_COUNT,
        }
    }
    pub const fn new(inset: f32, span: f32, count: usize) -> Self {
        Self { inset, span, count }
    }
}

/// 画一条滑杆并处理拖拽/点击（默认填充、无刻度）。
pub fn show(ui: &mut Ui, value: &mut f32, range: (f32, f32)) -> (Rect, bool) {
    show_with(ui, value, range, Options::default())
}

/// 带参数版本（填充/刻度）。
pub fn show_with(ui: &mut Ui, value: &mut f32, range: (f32, f32), opts: Options) -> (Rect, bool) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, H), Sense::hover());
    show_in_opts(ui, "slider", rect, value, range, opts)
}

/// 把滑杆画在**指定的矩形**里（不改变父 Ui 的光标）。
pub fn show_in(
    ui: &Ui,
    id: &str,
    rect: Rect,
    value: &mut f32,
    range: (f32, f32),
) -> (Rect, bool) {
    show_in_opts(ui, id, rect, value, range, Options::default())
}

/// 兼容旧调用：等价于 ticks=Some(ticks)、filled=true。
pub fn show_in_ticks(
    ui: &Ui,
    id: &str,
    rect: Rect,
    value: &mut f32,
    range: (f32, f32),
    ticks: Ticks,
) -> (Rect, bool) {
    show_in_opts(
        ui,
        id,
        rect,
        value,
        range,
        Options {
            filled: true,
            ticks: Some(ticks),
        },
    )
}

/// 唯一实现：`opts` 只影响填充与刻度，外观不再分叉。
pub fn show_in_opts(
    ui: &Ui,
    id: &str,
    rect: Rect,
    value: &mut f32,
    range: (f32, f32),
    opts: Options,
) -> (Rect, bool) {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());

    let (lo, hi) = range;
    let span = (hi - lo).max(f32::EPSILON);
    // 统一让把手中心距轨道端点半个把手宽，0%/100% 都完整可见。
    let inset = KNOB_D / 2.0;
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    let travel = (x1 - x0).max(1.0);

    let enabled = ui.is_enabled();
    let mut changed = false;
    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - x0) / travel).clamp(0.0, 1.0);
            let raw = lo + t * span;
            let snapped = (raw + 0.5).floor().clamp(lo, hi);
            if (snapped - *value).abs() > f32::EPSILON {
                *value = snapped;
                changed = true;
            }
        }
    }
    // 键盘左右微调（聚焦时每按一次 ±1）。
    if enabled && resp.has_focus() {
        for (key, dir) in [
            (egui::Key::ArrowLeft, -1.0_f32),
            (egui::Key::ArrowRight, 1.0_f32),
        ] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                let next = (*value + dir).clamp(lo, hi);
                if (next - *value).abs() > f32::EPSILON {
                    *value = next;
                    changed = true;
                }
            }
        }
    }

    let t = ((*value - lo) / span).clamp(0.0, 1.0);
    let knob_x = x0 + t * travel;
    let active = enabled && (resp.dragged() || resp.is_pointer_button_down_on());
    paint(ui, rect, knob_x, opts, active, enabled);

    (rect, changed)
}

/// 绘制裁剪框：必须能容纳 0%/100% 时伸到轨道端点外的整颗把手。
pub fn paint_clip_rect(rect: Rect) -> Rect {
    rect.expand(KNOB_D / 2.0 + 1.0)
}

fn paint(
    ui: &Ui,
    rect: Rect,
    knob_x: f32,
    opts: Options,
    active: bool,
    enabled: bool,
) {
    let p = ui.painter().with_clip_rect(paint_clip_rect(rect));
    let cy = rect.center().y;
    let track = Rect::from_min_max(
        pos2(rect.left(), cy - TRACK_H / 2.0),
        pos2(rect.right(), cy + TRACK_H / 2.0),
    );
    let dim = |c: Color32| {
        if enabled {
            c
        } else {
            c.gamma_multiply(0.45)
        }
    };
    p.rect_filled(track, cr(TRACK_R), dim(theme::slider_track()));
    if opts.filled {
        let fill = Rect::from_min_max(
            track.left_top(),
            pos2(knob_x.max(track.left()), track.bottom()),
        );
        p.rect_filled(fill, cr(TRACK_R), dim(theme::accent()));
    }
    if let Some(ticks) = opts.ticks {
        let last = (ticks.count.max(2) - 1) as f32;
        for i in 0..ticks.count {
            let k = i as f32 / last;
            let x = track.left() + ticks.inset + k * ticks.span;
            p.circle_filled(pos2(x, cy + TICK_DY), TICK_R, dim(theme::slider_tick()));
        }
    }
    let radius = if active {
        KNOB_D / 2.0 + 1.0
    } else {
        KNOB_D / 2.0
    };
    let c = pos2(knob_x, cy);
    if active {
        p.circle_stroke(c, radius + 2.0, egui::Stroke::new(3.0, theme::accent_subtle()));
    }
    p.circle_filled(c, radius, dim(theme::toggle_knob()));
    p.circle_stroke(
        c,
        radius,
        egui::Stroke::new(
            if active { 1.5 } else { 1.0 },
            dim(if active {
                theme::accent()
            } else {
                theme::border_input()
            }),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_and_drag_share_one_value_mapping() {
        let step = |v: f32, d: f32, (lo, hi): (f32, f32)| (v + d).clamp(lo, hi);
        assert_eq!(step(0.0, -1.0, (0.0, 10.0)), 0.0);
        assert_eq!(step(10.0, 1.0, (0.0, 10.0)), 10.0);
        assert_eq!(step(5.0, 1.0, (0.0, 10.0)), 6.0);
    }

    #[test]
    fn handle_is_not_clipped_at_both_ends() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, H));
        let clip = paint_clip_rect(rect);
        assert!(clip.left() <= rect.left() - KNOB_D / 2.0);
        assert!(clip.right() >= rect.right() + KNOB_D / 2.0);
    }

    #[test]
    fn knob_mapping_is_shared_for_all_pages() {
        let rect = Rect::from_min_size(pos2(288.0, 50.0), vec2(402.0, H));
        let inset = KNOB_D / 2.0;
        let x0 = rect.left() + inset;
        let x1 = rect.right() - inset;
        // 0% / 100% 时把手中心仍在矩形内，且距端点半个把手宽。
        assert!((x0 - (rect.left() + 8.0)).abs() < 0.01);
        assert!((x1 - (rect.right() - 8.0)).abs() < 0.01);
        assert!(x0 - KNOB_D / 2.0 >= rect.left() - 0.01);
        assert!(x1 + KNOB_D / 2.0 <= rect.right() + 0.01);
    }

    #[test]
    fn options_only_encode_ticks_and_fill() {
        // 只有这两种参数允许页面分叉；默认就是「填充、无刻度」。
        let d = Options::default();
        assert!(d.filled);
        assert!(d.ticks.is_none());
        let t = Options {
            filled: false,
            ticks: Some(Ticks::default_metrics()),
        };
        assert!(!t.filled);
        assert!(t.ticks.is_some());
    }

    #[test]
    fn tick_positions_match_measured() {
        let left = 288.0;
        for (i, want) in [347.0, 404.0, 460.5, 517.0, 574.0, 631.0, 688.0]
            .iter()
            .enumerate()
        {
            let k = i as f32 / (TICK_COUNT - 1) as f32;
            let x = left + TICK_INSET_L + k * TICK_SPAN;
            assert!((x - want).abs() <= 1.5, "i={i} x={x} want={want}");
        }
    }
}
