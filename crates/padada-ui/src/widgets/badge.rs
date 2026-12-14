//! 语义徽章：高 22、胶囊圆角、11px/500，五套弱底/前景色。
//!
//! 页面里的"有效的配置 / 已启用 / 当前默认"等小标签统一用它，
//! 禁止再写"圆角块 + 手调内边距"的第二套。

use egui::{vec2, Color32, Painter, Rect, Sense, Ui};

use crate::theme::{self, cr};

use super::text_ink_centered;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Success,
    Warning,
    Danger,
    Info,
}

impl BadgeTone {
    pub fn colors(self) -> (Color32, Color32) {
        match self {
            BadgeTone::Neutral => (theme::control_bg(), theme::text_secondary()),
            BadgeTone::Success => (theme::success_bg(), theme::success_fg()),
            BadgeTone::Warning => (theme::warning_bg(), theme::warning_fg()),
            BadgeTone::Danger => (theme::danger_bg(), theme::danger_fg()),
            BadgeTone::Info => (theme::accent_subtle(), theme::accent()),
        }
    }
}

/// 只画徽章（给定矩形），返回矩形。
pub fn paint_badge(p: &Painter, at: egui::Pos2, text: &str, tone: BadgeTone) -> Rect {
    let g = p.layout_no_wrap(text.to_owned(), theme::text_caption(), tone.colors().1);
    let rect = Rect::from_min_size(at, vec2(g.size().x + 16.0, 22.0));
    p.rect_filled(rect, cr(255), tone.colors().0);
    text_ink_centered(p, rect, text, theme::text_caption(), tone.colors().1, rect.width());
    rect
}

/// 自适应宽度的徽章（占一行里的位置）。
pub fn badge(ui: &mut Ui, text: &str, tone: BadgeTone) -> Rect {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::text_caption(), tone.colors().1);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 22.0), Sense::hover());
    paint_badge(ui.painter(), rect.min, text, tone);
    rect
}
