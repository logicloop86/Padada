//! 滚动截图状态窗：一个很小的浮窗，只显示进度和「完成/取消」。
//!
//! 真正的截图/拼接在 app 层；这里只画。

use padada_core::i18n::tr;
use padada_core::Lang;
use egui::{pos2, vec2, Color32, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};
use crate::widgets;

pub struct ScrollView<'a> {
    pub frames: usize,
    pub height: u32,
    pub lang: Lang,
    pub hint: Option<&'a str>,
    /// 是否正在自动滚动（按钮显示“暂停/继续”）。
    pub auto: bool,
}

pub enum ScrollAction {
    Done,
    Cancel,
    ToggleAuto,
}

pub fn show(ui: &mut Ui, view: &ScrollView<'_>) -> Option<ScrollAction> {
    let full = ui.max_rect();
    let p = ui.painter();
    p.rect_filled(full, cr(0), theme::toolbar_bg());
    p.rect_stroke(
        full,
        cr(0),
        Stroke::new(1.0, theme::toolbar_border()),
        egui::StrokeKind::Inside,
    );

    widgets::text_ink_left(
        p,
        Rect::from_min_max(full.min + vec2(14.0, 8.0), full.max - vec2(14.0, 50.0)),
        tr(view.lang, "滚动截图", "Scrolling capture"),
        theme::text_label_medium(),
        theme::text(),
        full.width() - 28.0,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(full.min + vec2(14.0, 32.0), full.max - vec2(14.0, 30.0)),
        &format!(
            "{} {} · {} {} px",
            tr(view.lang, "已拼接", "Stitched"),
            view.frames,
            tr(view.lang, "高度", "Height"),
            view.height
        ),
        theme::text_note(),
        theme::text_dim(),
        full.width() - 28.0,
    );
    let hint = view.hint.unwrap_or(if view.auto {
        tr(view.lang, "自动滚动中…", "Auto scrolling…")
    } else {
        tr(view.lang, "手动滚动页面，自动拼接", "Scroll manually, auto stitching")
    });
    widgets::text_ink_left(
        p,
        Rect::from_min_max(full.min + vec2(14.0, 47.0), full.max - vec2(14.0, 42.0)),
        hint,
        theme::text_note(),
        theme::text_dim(),
        full.width() - 28.0,
    );

    let auto_btn = Rect::from_min_size(pos2(full.max.x - 218.0, full.max.y - 34.0), vec2(64.0, 24.0));
    let done = Rect::from_min_size(pos2(full.max.x - 148.0, full.max.y - 34.0), vec2(64.0, 24.0));
    let cancel = Rect::from_min_size(pos2(full.max.x - 78.0, full.max.y - 34.0), vec2(64.0, 24.0));
    let auto_resp = ui.interact(auto_btn, ui.scope_id().with("scroll-auto"), Sense::click());
    let done_resp = ui.interact(done, ui.scope_id().with("scroll-done"), Sense::click());
    let cancel_resp = ui.interact(cancel, ui.scope_id().with("scroll-cancel"), Sense::click());
    paint_button(
        p,
        auto_btn,
        if view.auto {
            tr(view.lang, "暂停", "Pause")
        } else {
            tr(view.lang, "继续", "Resume")
        },
        theme::text_dim(),
        auto_resp.hovered(),
    );
    paint_button(p, done, tr(view.lang, "完成", "Done"), theme::accent(), done_resp.hovered());
    paint_button(
        p,
        cancel,
        tr(view.lang, "取消", "Cancel"),
        theme::danger(),
        cancel_resp.hovered(),
    );
    if auto_resp.clicked() {
        return Some(ScrollAction::ToggleAuto);
    }
    if done_resp.clicked() {
        return Some(ScrollAction::Done);
    }
    if cancel_resp.clicked() {
        return Some(ScrollAction::Cancel);
    }
    None
}

fn paint_button(p: &egui::Painter, rect: Rect, text: &str, bg: Color32, hovered: bool) {
    p.rect_filled(rect, cr(6), if hovered { bg.gamma_multiply(1.15) } else { bg });
    widgets::text_ink_centered(p, rect, text, theme::text_label(), Color32::WHITE, rect.width());
}
