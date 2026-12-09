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
    /// 是否正在自动滚动（按钮显示“转手动/转自动”）。
    pub auto: bool,
    /// false = 还没开始，先让用户选自动还是手动。
    pub started: bool,
}

pub enum ScrollAction {
    StartAuto,
    StartManual,
    ToggleAuto,
    Done,
    Cancel,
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

    let auto_btn = Rect::from_min_size(pos2(full.max.x - 218.0, full.max.y - 34.0), vec2(64.0, 24.0));
    let manual_btn = Rect::from_min_size(pos2(full.max.x - 148.0, full.max.y - 34.0), vec2(64.0, 24.0));
    let cancel = Rect::from_min_size(pos2(full.max.x - 78.0, full.max.y - 34.0), vec2(64.0, 24.0));

    if !view.started {
        widgets::text_ink_left(
            p,
            Rect::from_min_max(full.min + vec2(14.0, 34.0), full.max - vec2(14.0, 42.0)),
            tr(
                view.lang,
                "自动会自己往下滚；手动由你滚动页面",
                "Auto scrolls for you; manual lets you scroll",
            ),
            theme::text_note(),
            theme::text_dim(),
            full.width() - 28.0,
        );
        let auto_resp = ui.interact(auto_btn, ui.scope_id().with("scroll-start-auto"), Sense::click());
        let manual_resp =
            ui.interact(manual_btn, ui.scope_id().with("scroll-start-manual"), Sense::click());
        let cancel_resp = ui.interact(cancel, ui.scope_id().with("scroll-cancel"), Sense::click());
        paint_button(p, auto_btn, tr(view.lang, "自动", "Auto"), theme::accent(), auto_resp.hovered());
        paint_button(
            p,
            manual_btn,
            tr(view.lang, "手动", "Manual"),
            theme::text_dim(),
            manual_resp.hovered(),
        );
        paint_button(p, cancel, tr(view.lang, "取消", "Cancel"), theme::danger(), cancel_resp.hovered());
        let pressed = ui.input(|i| i.pointer.any_pressed());
        if auto_resp.clicked() || (pressed && auto_resp.hovered()) {
            return Some(ScrollAction::StartAuto);
        }
        if manual_resp.clicked() || (pressed && manual_resp.hovered()) {
            return Some(ScrollAction::StartManual);
        }
        if cancel_resp.clicked() || (pressed && cancel_resp.hovered()) {
            return Some(ScrollAction::Cancel);
        }
        return None;
    }

    widgets::text_ink_left(
        p,
        Rect::from_min_max(full.min + vec2(14.0, 30.0), full.max - vec2(14.0, 52.0)),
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
        tr(view.lang, "请手动滚动页面，自动拼接中…", "Scroll manually, auto stitching…")
    });
    widgets::text_ink_left(
        p,
        Rect::from_min_max(full.min + vec2(14.0, 60.0), full.max - vec2(14.0, 36.0)),
        hint,
        theme::text_note(),
        theme::text_dim(),
        full.width() - 28.0,
    );

    let toggle = ui.interact(auto_btn, ui.scope_id().with("scroll-toggle"), Sense::click());
    let done_resp = ui.interact(manual_btn, ui.scope_id().with("scroll-done"), Sense::click());
    let cancel_resp = ui.interact(cancel, ui.scope_id().with("scroll-cancel"), Sense::click());
    paint_button(
        p,
        auto_btn,
        if view.auto {
            tr(view.lang, "转手动", "Manual")
        } else {
            tr(view.lang, "转自动", "Auto")
        },
        theme::text_dim(),
        toggle.hovered(),
    );
    paint_button(p, manual_btn, tr(view.lang, "完成", "Done"), theme::accent(), done_resp.hovered());
    paint_button(p, cancel, tr(view.lang, "取消", "Cancel"), theme::danger(), cancel_resp.hovered());
    let pressed = ui.input(|i| i.pointer.any_pressed());
    if toggle.clicked() || (pressed && toggle.hovered()) {
        return Some(ScrollAction::ToggleAuto);
    }
    if done_resp.clicked() || (pressed && done_resp.hovered()) {
        return Some(ScrollAction::Done);
    }
    if cancel_resp.clicked() || (pressed && cancel_resp.hovered()) {
        return Some(ScrollAction::Cancel);
    }
    None
}

fn paint_button(p: &egui::Painter, rect: Rect, text: &str, bg: Color32, hovered: bool) {
    p.rect_filled(rect, cr(6), if hovered { bg.gamma_multiply(1.15) } else { bg });
    widgets::text_ink_centered(p, rect, text, theme::text_label(), Color32::WHITE, rect.width());
}
