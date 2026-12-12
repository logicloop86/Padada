//! 标准按钮：4 变体 × 2 尺寸 × 5 态（规范 3.5）。
//!
//! 页面只允许调用这里，不许再自己 `allocate` + `rect_filled` 画按钮；
//! 旧页面里的 `wide_button` / `chip_button` 也复用同一份绘制核。

use egui::{vec2, Response, Sense, Stroke, Ui};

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
            Self::Md => 28.0,
            Self::Sm => 24.0,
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
            Self::Md => 12.0,
            Self::Sm => 10.0,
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
    let state = if !enabled {
        ButtonState::Disabled
    } else if resp.is_pointer_button_down_on() {
        ButtonState::Active
    } else if resp.hovered() {
        ButtonState::Hover
    } else if resp.has_focus() {
        ButtonState::Focus
    } else {
        ButtonState::Normal
    };
    paint_button(ui.painter(), rect, text, variant, size, state);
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
    if state == ButtonState::Focus {
        p.rect_stroke(
            rect.expand(2.0),
            cr(crate::layout::grid::RADIUS_SM),
            Stroke::new(1.5, theme::border_focus()),
            egui::StrokeKind::Inside,
        );
    }
}

/// 变体 × 状态的填色/文字/描边。抽成纯函数便于单测。
pub fn colors(
    variant: ButtonVariant,
    state: ButtonState,
) -> (Option<egui::Color32>, egui::Color32, Option<egui::Color32>) {
    use ButtonState::*;
    use ButtonVariant::*;
    if state == Disabled {
        let bg = match variant {
            Ghost => None,
            _ => Some(theme::control_disabled()),
        };
        return (bg, theme::text_disabled(), Some(theme::border_card()));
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
        Secondary => {
            let bg = match state {
                Active => theme::control_active(),
                Hover | Focus => theme::control_hover(),
                _ => theme::control_bg(),
            };
            (Some(bg), theme::text_primary(), Some(theme::border_card()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_spec() {
        assert_eq!(ButtonSize::Md.height(), 28.0);
        assert_eq!(ButtonSize::Sm.height(), 24.0);
        assert!(ButtonSize::Md.pad_x() > ButtonSize::Sm.pad_x());
        assert!(ButtonSize::Md.min_width() > ButtonSize::Sm.min_width());
    }

    #[test]
    fn disabled_is_never_transparent_for_filled_variants() {
        for v in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Danger,
        ] {
            let (bg, fg, _) = colors(v, ButtonState::Disabled);
            assert!(bg.is_some(), "禁用态必须保留轻底，否则按钮会消失");
            assert_eq!(fg, theme::text_disabled(), "禁用文字必须是 text_disabled");
        }
        let (bg, _, _) = colors(ButtonVariant::Ghost, ButtonState::Disabled);
        assert!(bg.is_none(), "Ghost 禁用态保持透明");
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
