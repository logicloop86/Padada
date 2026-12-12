//! 文字识别页：提供商下拉 + 两句说明 + 提供商文档。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};

use crate::theme::{self, cr};
use crate::widgets;

use super::{SettingsAction, SettingsView};

/// 文字识别页（真机 760×560 实测，内容区左 272 / 宽 451，无卡片容器）：
///
/// | 元素 | y | 说明 |
/// |---|---|---|
/// | 「OCR 提供商」 | ink 106..117 | 组标题，13pt |
/// | 下拉 | 125..148 | **整行宽 451、高 24**（不是录制页那种 20 高的行内下拉） |
/// | 说明 ① | ink 168..178 | 「在这台 Mac 上识别文字，无需上传图片」10.8pt / (163,165,168) |
/// | 说明 ② | ink 198..209 | 「设置自动保存 · 下次识别时生效」 |
/// | 「提供商文档」 | 227..250 | 宽 89、高 24 |
///
/// 全部按**绝对坐标**摆放：这一页没有卡片、元素间距不是统一节奏（19 / 30 / 18），
/// 用 `add_space` 一层层叠容易累积误差。
pub(super) fn ocr_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let top = ui.cursor().min;
    let w = ui.available_width();
    let (page, _) = ui.allocate_exact_size(vec2(w, 160.0), Sense::hover());
    let p = ui.painter();
    let x0 = top.x;

    widgets::text_ink_left(
        p,
        Rect::from_min_max(pos2(x0, top.y + 9.0), pos2(x0 + w, page.min.y + 26.5)),
        tr(lang, "OCR 提供商", "OCR provider"),
        // 真机标题是小一号的中黑：墨迹 106..116、宽 55；12.5 常规会宽出 4px 且偏细
        theme::title_font(theme::size::BODY),
        theme::text(),
        f32::INFINITY,
    );

    // 下拉：整行宽、高 24、菜单宽 200（真机菜单比按钮窄，不是 ×1.5）。
    let dd = Rect::from_min_max(pos2(x0, top.y + 31.0), pos2(x0 + w, top.y + 55.0));
    let cur = view.settings.ocr_provider;
    let items = padada_core::ocr::OcrProvider::all();
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(dd)
            .layout(Layout::top_down(Align::LEFT)),
    );
    if let Some(widgets::Pick::Item(picked)) = widgets::popup_choice_sized_bg(
        &mut child,
        "ocr-provider",
        w,
        24.0,
        200.0,
        &cur,
        &items,
        |it| it.label(lang),
        None,
        Some(theme::ocr_field_bg()),
    ) {
        view.settings.ocr_provider = picked;
        actions.push(SettingsAction::OcrProvider(picked));
    }

    // 两句说明：本地识别不上传图片；改动自动保存。
    let note1 = if cur.on_device() {
        tr(lang, "在这台 Mac 上识别文字，无需上传图片", "Recognized on this Mac; nothing is uploaded")
    } else {
        tr(lang, "识别时会把这页图片上传给该提供商", "The image is uploaded to this provider")
    };
    // 真机两句说明是 12pt（墨迹宽 199 / 158）；用 NOTE(10.8) 会窄 19px
    for (dy, text) in [(67.5, note1), (97.5, tr(lang, "设置自动保存 · 下次识别时生效", "Saved automatically · applies on next OCR"))]
    {
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(pos2(x0, top.y + dy), pos2(x0 + w, top.y + dy + 22.0)),
            text,
            theme::text_sub(),
            theme::text_desc(),
            f32::INFINITY,
        );
    }

    // 「提供商文档」：宽 89、高 24，字体 13pt（真机 ink 高 13）。
    let btn = Rect::from_min_max(pos2(x0, top.y + 133.0), pos2(x0 + 89.0, top.y + 156.0));
    let resp = ui.interact(btn, ui.scope_id().with("ocr-docs"), Sense::click());
    let bg = if resp.hovered() {
        theme::control_disabled()
    } else {
        theme::control_bg()
    };
    ui.painter().rect_filled(btn, cr(6), bg);
    widgets::text_ink_centered(
        ui.painter(),
        btn,
        tr(lang, "提供商文档", "Provider docs"),
        theme::text_body(),
        theme::text(),
        240.0,
    );
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://support.apple.com/guide/mac-help/welcome/mac",
        ));
    }
}
