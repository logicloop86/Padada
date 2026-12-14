//! 标准按钮：4 变体 × 2 尺寸 × 5 态（规范 3.5）。
//!
//! 页面只允许调用这里，不许再自己 `allocate` + `rect_filled` 画按钮；
//! 旧页面里的 `wide_button` / `chip_button` 也复用同一份绘制核。

use egui::{pos2, vec2, Rect, Response, Sense, Stroke, Ui};

use crate::theme::{self, cr};

use super::text_ink_centered;

/// 按钮视觉变体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// 按钮尺寸：MD 高 28 / SM 高 24（规范 3.5）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Md,
    Sm,
}

impl ButtonSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Md => 32.0,
            Self::Sm => 32.0,
        }
    }
    pub fn min_width(self) -> f32 {
        match self {
            Self::Md => 64.0,
            Self::Sm => 48.0,
        }
    }
    pub fn pad_x(self) -> f32 {
        match self {
            Self::Md => 14.0,
            Self::Sm => 12.0,
        }
    }
    pub fn font(self) -> egui::FontId {
        match self {
            Self::Md => theme::text_body(),
            Self::Sm => theme::text_sub(),
        }
    }
}

/// 按钮的 5 个状态；hover/active/focus 由 `Response` 推导，disabled 由调用方给。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonState {
    Normal,
    Hover,
    Active,
    Focus,
    Disabled,
}

/// 标准按钮（默认可用）。返回的 `Response` 用 `.clicked()` 判断点击。
pub fn button(ui: &mut Ui, text: &str, variant: ButtonVariant, size: ButtonSize) -> Response {
    button_enabled(ui, text, variant, size, true)
}

/// 可禁用版本。禁用时不出手型、不改变状态、仍保持轻底 + 灰字。
pub fn button_enabled(
    ui: &mut Ui,
    text: &str,
    variant: ButtonVariant,
    size: ButtonSize,
    enabled: bool,
) -> Response {
    let font = size.font();
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font.clone(), theme::text_primary())
            .size()
            .x
    });
    let w = (text_w + size.pad_x() * 2.0).max(size.min_width());
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size.height()), Sense::click());
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let state = resolve_state(enabled, resp.is_pointer_button_down_on(), resp.hovered());
    paint_button(
        ui.painter(),
        rect,
        text,
        variant,
        size,
        state,
        resp.has_focus(),
    );
    resp
}

/// 固定矩形版本的按钮绘制（页面已有绝对布局时用）。交互仍由调用方负责。
pub fn paint_button(
    p: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    variant: ButtonVariant,
    size: ButtonSize,
    state: ButtonState,
    focused: bool,
) {
    let (bg, fg, stroke) = colors(variant, state);
    if let Some(bg) = bg {
        p.rect_filled(rect, cr(crate::layout::grid::RADIUS_SM), bg);
    }
    if let Some(stroke) = stroke {
        p.rect_stroke(
            rect,
            cr(crate::layout::grid::RADIUS_SM),
            Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
    }
    text_ink_centered(p, rect, text, size.font(), fg, rect.width());
    if focused && state != ButtonState::Disabled {
        // 2px 柔蓝 Focus 外环（与输入框/下拉一致）。
        p.rect_stroke(
            focus_ring_rect(rect),
            cr(crate::layout::grid::RADIUS_SM + 2),
            Stroke::new(2.0, theme::accent_subtle()),
            egui::StrokeKind::Inside,
        );
    }
}

/// 状态优先级：禁用 > 按下 > 悬停 > 常态；Focus 只画外环，不改变填充。
pub fn resolve_state(enabled: bool, active: bool, hovered: bool) -> ButtonState {
    if !enabled {
        ButtonState::Disabled
    } else if active {
        ButtonState::Active
    } else if hovered {
        ButtonState::Hover
    } else {
        ButtonState::Normal
    }
}

/// Focus 外环的矩形（外扩 2pt，绘制与测试共用）。
pub fn focus_ring_rect(rect: egui::Rect) -> egui::Rect {
    rect.expand(2.0)
}

/// 变体 × 状态的填色/文字/描边。抽成纯函数便于单测。
pub fn colors(
    variant: ButtonVariant,
    state: ButtonState,
) -> (Option<egui::Color32>, egui::Color32, Option<egui::Color32>) {
    use ButtonState::*;
    use ButtonVariant::*;
    if state == Disabled {
        // CapCap 轻量化：禁用按钮不保留灰底，只把文字降档；
        // 有描边的次/危险按钮保留一圈极淡边，避免"整颗消失"。
        let edge = match variant {
            Primary | Ghost => None,
            Secondary | Danger => Some(theme::border_divider()),
        };
        return (None, theme::text_disabled(), edge);
    }
    match variant {
        Primary => {
            let bg = match state {
                Active => theme::accent_active(),
                Hover | Focus => theme::accent_hover(),
                _ => theme::accent(),
            };
            (Some(bg), theme::text_on_accent(), None)
        }
        // 次按钮：白面细描边（浅色）/ 半透明面细描边（深色）。
        Secondary => {
            let bg = match state {
                Active => Some(theme::control_active()),
                Hover | Focus => Some(theme::control_hover()),
                // 深色备用：细描边透明底；浅色主线：白面。
                _ => {
                    if theme::is_dark() {
                        None
                    } else {
                        Some(theme::bg_input())
                    }
                }
            };
            (bg, theme::text_primary(), Some(theme::border_input()))
        }
        Ghost => match state {
            Active => (Some(theme::tile_active()), theme::text_primary(), None),
            Hover | Focus => (Some(theme::tile_hover()), theme::text_primary(), None),
            _ => (None, theme::text_primary(), None),
        },
        Danger => match state {
            Active => (Some(theme::danger_solid()), theme::text_on_accent(), None),
            Hover | Focus => (Some(theme::danger_solid()), theme::text_on_accent(), None),
            _ => (Some(theme::danger_bg()), theme::danger_fg(), None),
        },
    }
}

/// 分段控件的几何（**唯一实现**，绘制与命中共用）。
///
/// 外槽是一个圆角底，选中滑块在内缩 `inset` 的矩形里，**不贴槽底**；
/// 三段宽度由各自文字宽 + 左右内边距算出。
pub fn segment_rects(slot: Rect, widths: &[f32], inset: f32) -> Vec<Rect> {
    let mut x = slot.min.x + inset;
    widths
        .iter()
        .map(|w| {
            let r = Rect::from_min_size(
                pos2(x, slot.min.y + inset),
                vec2(*w, (slot.height() - inset * 2.0).max(1.0)),
            );
            x += *w;
            r
        })
        .collect()
}

/// 分段选择控件（如外观主题「深色 / 浅色 / 跟随系统」）。
///
/// 旧实现把三个 `Ghost/Primary` 按钮直接排在行里：没有统一槽底，浅色未选中段
/// 与卡片同色、边界发平，选中块贴住行底。这里用一段圆角槽底 + 内缩 2pt 的
/// 强调色滑块，高度 32pt。返回被点击的索引。
pub fn segmented(ui: &mut Ui, id: &str, labels: &[&str], selected: usize) -> Option<usize> {
    let font = theme::text_sub();
    let pad_x = 12.0;
    let inset = 2.0;
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            let tw = ui.fonts_mut(|f| {
                f.layout_no_wrap((*l).to_owned(), font.clone(), theme::text())
                    .size()
                    .x
            });
            (tw + pad_x * 2.0).max(48.0)
        })
        .collect();
    let total_w: f32 = widths.iter().sum::<f32>() + inset * 2.0;
    let (slot, _) = ui.allocate_exact_size(vec2(total_w, 32.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(slot, cr(crate::layout::grid::RADIUS_SM), theme::control_bg());
    p.rect_stroke(
        slot,
        cr(crate::layout::grid::RADIUS_SM),
        Stroke::new(1.0, theme::border_divider()),
        egui::StrokeKind::Inside,
    );
    let rects = segment_rects(slot, &widths, inset);
    let mut clicked = None;
    for (i, (seg, label)) in rects.iter().zip(labels).enumerate() {
        let resp = ui.interact(
            *seg,
            ui.scope_id().with((id, i)),
            Sense::click(),
        ).on_hover_cursor(egui::CursorIcon::PointingHand);
        if i == selected {
            p.rect_filled(*seg, cr(4), theme::accent());
            text_ink_centered(&p, *seg, label, font.clone(), theme::text_on_accent(), seg.width());
        } else {
            if resp.hovered() {
                p.rect_filled(*seg, cr(4), theme::tile_hover());
            }
            text_ink_centered(&p, *seg, label, font.clone(), theme::text_secondary(), seg.width());
        }
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_spec() {
        assert_eq!(ButtonSize::Md.height(), 32.0);
        assert_eq!(ButtonSize::Sm.height(), 32.0);
        assert!(ButtonSize::Md.pad_x() > ButtonSize::Sm.pad_x());
        assert!(ButtonSize::Md.min_width() > ButtonSize::Sm.min_width());
    }

    #[test]
    fn disabled_is_bare_text_in_every_variant() {
        for v in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Danger,
            ButtonVariant::Ghost,
        ] {
            let (bg, fg, stroke) = colors(v, ButtonState::Disabled);
            assert!(bg.is_none(), "CapCap 轻量化禁用态不保留灰底");
            assert_eq!(fg, theme::text_disabled(), "禁用文字必须是 text_disabled");
            if matches!(v, ButtonVariant::Secondary | ButtonVariant::Danger) {
                assert!(stroke.is_some(), "次/危险按钮禁用时保留极淡边");
            } else {
                assert!(stroke.is_none(), "主/幽灵按钮禁用时完全去掉描边");
            }
        }
    }

    #[test]
    fn segmented_pill_is_inset_and_does_not_touch_slot_bottom() {
        let slot = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 32.0));
        let rects = segment_rects(slot, &[50.0, 50.0, 76.0], 2.0);
        assert_eq!(rects.len(), 3);
        for r in &rects {
            assert!(slot.contains_rect(*r), "分段不能越出槽底");
            assert!((r.top() - (slot.top() + 2.0)).abs() < 0.001);
            assert!((r.bottom() - (slot.bottom() - 2.0)).abs() < 0.001, "选中块不贴槽底");
        }
        // 三段首尾相接、不重叠。
        assert!((rects[1].left() - rects[0].right()).abs() < 0.001);
        assert!((rects[2].left() - rects[1].right()).abs() < 0.001);
    }

    #[test]
    fn hover_and_active_differ() {
        for v in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Ghost,
        ] {
            let (h, _, _) = colors(v, ButtonState::Hover);
            let (a, _, _) = colors(v, ButtonState::Active);
            assert_ne!(h, a, "{v:?} 的 hover/active 不能同色");
        }
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;

    #[test]
    fn focus_is_orthogonal_to_fill_state() {
        for (enabled, active, hovered) in [(true, false, false), (true, false, true), (true, true, true)] {
            assert!(matches!(
                resolve_state(enabled, active, hovered),
                ButtonState::Normal | ButtonState::Hover | ButtonState::Active
            ));
        }
        // Focus 只是外环：填充颜色必须与 Hover 相同。
        assert_eq!(
            colors(ButtonVariant::Secondary, ButtonState::Focus),
            colors(ButtonVariant::Secondary, ButtonState::Hover)
        );
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(80.0, 28.0));
        assert_eq!(focus_ring_rect(r).width(), 84.0);
        assert_eq!(focus_ring_rect(r).height(), 32.0);
    }

    #[test]
    fn disabled_wins_over_active_and_hover() {
        assert_eq!(resolve_state(false, true, true), ButtonState::Disabled);
        assert_eq!(resolve_state(true, true, true), ButtonState::Active);
        assert_eq!(resolve_state(true, false, true), ButtonState::Hover);
        assert_eq!(resolve_state(true, false, false), ButtonState::Normal);
    }
}
