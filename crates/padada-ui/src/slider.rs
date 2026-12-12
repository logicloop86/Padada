//! 滑杆控件：设置页所有滑杆的**唯一实现**。
//!
//! 真机这里其实是两种原生控件，外观不同，不能混为一谈（实测值见注释）：
//!
//! | | `Style::Tickmarks`（NSSlider） | `Style::Plain`（SwiftUI Slider） |
//! |---|---|---|
//! | 轨道 | 浅灰 `#505157`，**无填充** | 深灰 `#44464C` + **强调蓝**填充 `#397BF5` |
//! | 把手 | 竖胶囊 10×18，偏灰 `#D3D3D2` | 圆 ⌀18，近白 `#E0E1E2` |
//! | 刻度 | 轨道下方 7 个点 `#64656C` | 无 |
//!
//! 两者共用同一套几何与拖拽逻辑，只由 `Style` 切换外观。
//! **禁止**任何页面自己再画一遍滑杆或自己算一次「指针 → 数值」。

use egui::{pos2, vec2, Color32, Rect, Sense, Ui};

use crate::theme::{self, cr};

pub mod metrics {
    /// 控件总高（把手直径）
    pub const H: f32 = 18.0;
    /// 轨道粗细
    pub const TRACK_H: f32 = 4.0;
    pub const TRACK_R: u8 = 2;
    /// 圆形把手直径
    pub const KNOB_D: f32 = 18.0;
    /// 竖胶囊把手宽（高与 `H` 相同）
    pub const KNOB_W: f32 = 10.0;
    pub const KNOB_R: u8 = 5;
    /// 刻度点半径、相对轨道中心的纵向偏移
    pub const TICK_R: f32 = 1.5;
    pub const TICK_DY: f32 = 8.5;
    /// 刻度点数量与横向分布（实测：第一个在轨道起点 +61、跨度 341，非等分轨道）
    pub const TICK_COUNT: usize = 7;
    pub const TICK_INSET_L: f32 = 59.0;
    pub const TICK_SPAN: f32 = 341.0;
}

pub use metrics::*;

/// 外观样式（对应真机两种原生控件，见模块注释）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// NSSlider：浅轨 + 竖胶囊把手 + 刻度点 + 无填充
    Tickmarks,
    /// NSSlider（历史记录页那条）：浅轨 + 竖胶囊把手 + 刻度点 + **淡蓝填充**
    /// 真机填充色是蓝 36% 压在轨道上 (62,92,132)，与 `Plain` 的浅灰填充不是一回事。
    TickmarksFilled,
    /// SwiftUI Slider：深轨 + 蓝色填充 + 圆形把手
    Plain,
}

impl Style {
    fn knob_color(self) -> Color32 {
        match self {
            Style::Tickmarks => theme::slider_knob_dim(),
            Style::TickmarksFilled => theme::slider_knob_dim2(),
            Style::Plain => theme::slider_knob(),
        }
    }
    fn track_color(self) -> Color32 {
        match self {
            Style::Tickmarks => theme::slider_track_tick(),
            Style::TickmarksFilled => theme::slider_track_dim(),
            Style::Plain => theme::slider_track(),
        }
    }
    fn has_ticks(self) -> bool {
        matches!(self, Style::Tickmarks | Style::TickmarksFilled)
    }
}

/// 画一条滑杆并处理拖拽/点击。
///
/// - `value` 是当前值，被拖动时**直接在原地修改**
/// - `range` 是闭区间 `(min, max)`，值取整
/// - 返回 `(分配到的矩形, 是否改变)`
pub fn show(ui: &mut Ui, value: &mut f32, range: (f32, f32), style: Style) -> (Rect, bool) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, H), Sense::hover());
    show_in(ui, "slider", rect, value, range, style)
}

/// 把滑杆画在**指定的矩形**里（不改变父 Ui 的光标）。
///
/// 设置页的滑杆都放在算好的绝对位置上，用 `scope_builder` 挪光标会把后续卡片的
/// 起点一起带偏（上一版三张卡片全部叠在一起就是这么来的）。`id` 必须在同一 Ui 内唯一。
pub fn show_in(
    ui: &Ui,
    id: &str,
    rect: Rect,
    value: &mut f32,
    range: (f32, f32),
    style: Style,
) -> (Rect, bool) {
    show_in_ticks(ui, id, rect, value, range, style, Ticks::default_metrics())
}

/// 刻度点几何。真机**每页的刻度分布不一样**（截图页首个点在轨道左 +59、跨度 341；
/// 历史记录页首点 +61、跨度 279），所以是参数而不是常量。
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

/// 带自定义刻度几何的版本（唯一实现，`show_in` 就是拿默认刻度调它）。
pub fn show_in_ticks(
    ui: &Ui,
    id: &str,
    rect: Rect,
    value: &mut f32,
    range: (f32, f32),
    style: Style,
    ticks: Ticks,
) -> (Rect, bool) {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());

    let (lo, hi) = range;
    let span = (hi - lo).max(f32::EPSILON);
    // 把手中心可移动的范围。两种样式不同（实测）：
    // - NSSlider 的轨道两端各留半个把手宽：轨道 286..692、值在最小时把手中心 290；
    // - SwiftUI 的把手可以走到轨道端点：值 22/1..70 时中心 410 = 286 + 406*0.304。
    let inset = match style {
        Style::Tickmarks | Style::TickmarksFilled => KNOB_W / 2.0,
        Style::Plain => 0.0,
    };
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    let travel = (x1 - x0).max(1.0);

    let mut changed = false;
    if resp.clicked() || resp.dragged() {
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

    let t = ((*value - lo) / span).clamp(0.0, 1.0);
    let knob_x = x0 + t * travel;
    paint(ui, rect, knob_x, style, ticks);

    (rect, changed)
}

/// 唯一的绘制实现：轨道 → 填充（仅 `Plain`）→ 刻度（仅 `Tickmarks`）→ 把手。
/// 绘制裁剪框：必须能容纳 0%/100% 时伸到轨道端点外的整颗把手。
pub fn paint_clip_rect(rect: Rect) -> Rect {
    rect.expand(KNOB_D / 2.0 + 1.0)
}

fn paint(ui: &Ui, rect: Rect, knob_x: f32, style: Style, ticks: Ticks) {
    let p = ui.painter().with_clip_rect(paint_clip_rect(rect));
    let cy = rect.center().y;
    let track = Rect::from_min_max(
        pos2(rect.left(), cy - TRACK_H / 2.0),
        pos2(rect.right(), cy + TRACK_H / 2.0),
    );

    p.rect_filled(track, cr(TRACK_R), style.track_color());

    if style == Style::Plain {
        let fill = Rect::from_min_max(
            track.left_top(),
            pos2(knob_x.max(track.left()), track.bottom()),
        );
        p.rect_filled(fill, cr(TRACK_R), theme::slider_fill());
    }
    if style == Style::TickmarksFilled {
        let fill = Rect::from_min_max(
            track.left_top(),
            pos2(knob_x.max(track.left()), track.bottom()),
        );
        p.rect_filled(fill, cr(TRACK_R), theme::slider_fill_soft());
    }

    if style.has_ticks() {
        let last = (ticks.count.max(2) - 1) as f32;
        for i in 0..ticks.count {
            let k = i as f32 / last;
            let x = track.left() + ticks.inset + k * ticks.span;
            p.circle_filled(pos2(x, cy + TICK_DY), TICK_R, theme::slider_tick());
        }
    }

    match style {
        Style::Tickmarks | Style::TickmarksFilled => {
            let r = Rect::from_center_size(pos2(knob_x, cy), vec2(KNOB_W, H));
            p.rect_filled(r, cr(KNOB_R), style.knob_color());
            // 浅色皮肤的白把手会融进白卡片，补 1px 输入框描边。
            p.rect_stroke(
                r,
                cr(KNOB_R),
                egui::Stroke::new(1.0, theme::border_input()),
                egui::StrokeKind::Inside,
            );
        }
        Style::Plain => {
            let c = pos2(knob_x, cy);
            p.circle_filled(c, KNOB_D / 2.0, style.knob_color());
            p.circle_stroke(
                c,
                KNOB_D / 2.0,
                egui::Stroke::new(1.0, theme::border_input()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_is_not_clipped_at_both_ends() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, H));
        let clip = paint_clip_rect(rect);
        // Plain 样式把手中心可落在 rect.left/right，半径 KNOB_D/2 必须完整可见。
        assert!(clip.left() <= rect.left() - KNOB_D / 2.0);
        assert!(clip.right() >= rect.right() + KNOB_D / 2.0);
        assert!(clip.top() <= rect.top() - KNOB_D / 2.0);
        assert!(clip.bottom() >= rect.bottom() + KNOB_D / 2.0);
    }

    #[test]
    fn knob_positions_match_measured() {
        // 真机：轨道 x=288..690（卡片 272 + 内边距 16）、把手 ⌀18、
        // 值 22（范围 1..70）→ 把手中心 410
        let left = 288.0;
        let right = 690.0;
        let x0 = left;      // Plain：不内缩
        let x1 = right;
        let t: f32 = (22.0 - 1.0) / (70.0 - 1.0);
        let cx: f32 = x0 + t * (x1 - x0);
        assert!((cx - 410.0).abs() <= 1.5, "cx={cx}");
    }

    #[test]
    fn tick_knob_at_min_matches_measured() {
        // 真机 NSSlider：值在最小时把手中心 293（轨道左端 288 + 5）
        let left = 288.0;
        assert!((left + KNOB_W / 2.0 - 293.0).abs() <= 1.5);
    }

    #[test]
    fn tick_positions_match_measured() {
        // 真机 7 个刻度点：347 / 404 / 460.5 / 517 / 574 / 631 / 688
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
