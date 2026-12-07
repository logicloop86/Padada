//! 历史记录页：缓存开关 + 两个数量滑杆 + 历史面板示意。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    // 真机这一页的卡右沿 706（与文件与输出页一致），所以同样减 CARD_INSET。
    let card_w = (ui.available_width() - crate::layout::files::CARD_INSET).max(1.0);
    let lang = view.settings.lang;
    use crate::layout::history as h;
    ui.spacing_mut().item_spacing.y = 0.0;

    widgets::card_w(ui, card_w, |ui| {
        widgets::row_toggle_h2(
            ui,
            tr(lang, "缓存截图", "Cache captures"),
            Some(tr(
                lang,
                "保存最近截图、取色和上传结果，便于从历史面板快速再次复制",
                "Keep recent captures, picks and uploads for quick re-copy from the history panel",
            )),
            h::ROW_A_H,
            h::TITLE_CY,
            h::SUB_CY,
            &mut view.settings.history_enabled,
        );
        let row = widgets::SliderRow {
            title: tr(lang, "图片与媒体历史数量", "Image & media history"),
            value: view.settings.history_limit as f32,
            range: (10.0, 200.0),
            style: crate::slider::Style::Tickmarks,
            ticks: crate::slider::Ticks::new(h::TICK_INSET, h::TICK_SPAN, h::TICK_COUNT),
            h: h::ROW_B_H,
            title_dy: h::TITLE_DY,
            slider_dy: h::SLIDER_DY,
            id: "history-image-count",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.history_limit = v as usize;
            actions.push(SettingsAction::HistoryLimit);
        }

        widgets::row_toggle_h2(
            ui,
            tr(lang, "记录剪贴板文本与文件", "Record clipboard text & files"),
            Some(tr(
                lang,
                "保存文本和源文件引用，不复制文件副本",
                "Keep text and file references without copying the files",
            )),
            h::ROW_C_H,
            h::TITLE_CY,
            h::SUB_CY,
            &mut view.settings.history_clipboard,
        );

        let row = widgets::SliderRow {
            title: tr(lang, "文本 / 文件历史数量", "Text / file history"),
            value: view.settings.history_text_limit as f32,
            // 真机值 100 时把手正好压在轨道左 +48（第 2 个刻度点），反推上限 ≈800，
            // 不是 500：500 会让把手落在 +73，与真机差 25px。
            range: (10.0, 800.0),
            style: crate::slider::Style::TickmarksFilled,
            ticks: crate::slider::Ticks::new(h::TICK_INSET, h::TICK_SPAN, h::TICK_COUNT2),
            h: h::ROW_D_H,
            title_dy: h::TITLE_DY,
            slider_dy: h::SLIDER_DY,
            id: "history-text-count",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.history_text_limit = v as usize;
            actions.push(SettingsAction::HistoryLimit);
        }
    });

    ui.add_space(12.0);

    let card2 = Rect::from_min_size(ui.cursor().min, vec2(card_w, h::CARD2_H));
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_card(ui.painter(), card2, crate::layout::tool_grid::CARD_RADIUS);
    let p = ui.painter();
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card2.left() + crate::layout::row::PAD, card2.top() + h::CARD2_TITLE_DY),
            pos2(card2.right(), card2.top() + h::CARD2_TITLE_DY + 18.0),
        ),
        tr(lang, "历史面板显示方式", "History panel style"),
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card2.left() + crate::layout::row::PAD, card2.top() + h::CARD2_HINT_DY),
            pos2(card2.right(), card2.top() + h::CARD2_HINT_DY + 16.0),
        ),
        tr(
            lang,
            "选择通过弹窗或刘海查看历史记录",
            "Choose popup or notch to browse history",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    crate::history_preview::show(p, card2);
}
