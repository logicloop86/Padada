//! 历史记录页：缓存开关 + 两个数量滑杆 + 历史面板示意。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Key, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    // 真机这一页的卡右沿 706（与文件与输出页一致），所以同样减 CARD_INSET。
    let card_w = (ui.available_width() - crate::layout::files::CARD_INSET).max(1.0);
    let lang = view.settings.lang;
    use crate::layout::history as h;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 历史键盘导航：搜索框/输入框有焦点时不抢方向键。
    if ui.memory(|m| m.focused().is_none()) {
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown));
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp));
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        if down {
            actions.push(SettingsAction::HistoryMove(1));
        }
        if up {
            actions.push(SettingsAction::HistoryMove(-1));
        }
        if enter {
            actions.push(SettingsAction::HistoryActivate);
        }
    }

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
    let notch_chip = Rect::from_min_size(
        pos2(card2.right() - crate::layout::row::PAD - 64.0, card2.top() + 10.0),
        vec2(64.0, 24.0),
    );
    let notch_resp = ui.interact(
        notch_chip,
        ui.scope_id().with("history-notch"),
        Sense::click(),
    );
    let notch = view.settings.history_notch;
    if notch {
        ui.painter()
            .rect_filled(notch_chip, egui::CornerRadius::from(5), theme::select_blue());
        widgets::text_ink_centered(
            ui.painter(),
            notch_chip,
            tr(lang, "刘海", "Notch"),
            theme::text_note(),
            egui::Color32::WHITE,
            60.0,
        );
    } else {
        widgets::paint_chip(
            ui.painter(),
            notch_chip,
            tr(lang, "弹窗", "Popup"),
            notch_resp.hovered(),
        );
    }
    if notch_resp.clicked() {
        actions.push(SettingsAction::ToggleHistoryNotch);
    }

    let p = ui.painter();
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card2.left() + crate::layout::row::PAD, card2.top() + h::CARD2_TITLE_DY),
            pos2(notch_chip.left() - 6.0, card2.top() + h::CARD2_TITLE_DY + 18.0),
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

    // ================= 卡 3：最近截图列表 =================
    ui.add_space(12.0);
    let total = view.history.len();
    let query = view.history_query.trim().to_lowercase();
    let filtered: Vec<&padada_core::HistoryEntry> = view
        .history
        .iter()
        .filter(|e| {
            view.history_kind.map_or(true, |k| e.kind == k)
                && (query.is_empty()
                    || e.time_label().to_lowercase().contains(&query)
                    || format!("{}x{}", e.width, e.height).contains(&query)
                    || format!("{} × {}", e.width, e.height).contains(&query)
                    || e.path
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query))
        })
        .collect();
    let rows = filtered.len();
    let list_h = h::LIST_HEADER_H
        + h::LIST_SEARCH_OFFSET
        + if rows == 0 {
            h::LIST_EMPTY_H
        } else {
            rows as f32 * h::LIST_ROW_H
        }
        + 8.0;
    let card3 = Rect::from_min_size(ui.cursor().min, vec2(card_w, list_h));
    ui.allocate_rect(card3, Sense::hover());
    widgets::paint_card(ui.painter(), card3, crate::layout::tool_grid::CARD_RADIUS);
    let search = Rect::from_min_size(
        pos2(card3.left() + h::LIST_PAD, card3.top() + h::LIST_SEARCH_DY),
        vec2(
            (card3.width() - h::LIST_PAD * 2.0 - 222.0).max(120.0),
            h::LIST_SEARCH_H,
        ),
    );
    ui.painter().rect_filled(
        search,
        egui::CornerRadius::from(6),
        theme::control_bg(),
    );
    ui.painter().rect_stroke(
        search,
        egui::CornerRadius::from(6),
        egui::Stroke::new(1.0, theme::row_sep()),
        egui::StrokeKind::Inside,
    );
    {
        let mut child = ui.new_child(
            egui::UiBuilder::new().max_rect(search.shrink2(vec2(8.0, 3.0))),
        );
        child.add(
            egui::TextEdit::singleline(view.history_query)
                .frame(egui::Frame::NONE)
                .hint_text(tr(lang, "搜索时间 / 尺寸…", "Search time / size…"))
                .text_color(theme::text())
                .font(egui::FontId::proportional(11.5))
                .desired_width(f32::INFINITY),
        );
    }
    {
        let filters: [(Option<padada_core::history::HistoryKind>, &str, &str); 4] = [
            (None, "全部", "All"),
            (
                Some(padada_core::history::HistoryKind::Screenshot),
                "截图",
                "Shots",
            ),
            (Some(padada_core::history::HistoryKind::Text), "文本", "Text"),
            (Some(padada_core::history::HistoryKind::File), "文件", "Files"),
        ];
        let mut x = search.right() + 6.0;
        for (i, (kind, zh, en)) in filters.iter().enumerate() {
            let chip = Rect::from_min_size(
                pos2(x, search.top()),
                vec2(50.0, h::LIST_SEARCH_H),
            );
            let resp = ui.interact(
                chip,
                ui.scope_id().with(("history-kind", i)),
                Sense::click(),
            );
            let active = view.history_kind == *kind;
            if active {
                ui.painter().rect_filled(
                    chip,
                    egui::CornerRadius::from(5),
                    theme::select_blue(),
                );
                widgets::text_ink_centered(
                    ui.painter(),
                    chip,
                    tr(lang, zh, en),
                    theme::text_note(),
                    egui::Color32::WHITE,
                    46.0,
                );
            } else {
                widgets::paint_chip(ui.painter(), chip, tr(lang, zh, en), resp.hovered());
            }
            if resp.clicked() {
                actions.push(SettingsAction::SetHistoryKind(*kind));
            }
            x += 54.0;
        }
    }
    let p = ui.painter();

    let lock = Rect::from_min_size(
        pos2(card3.left() + h::LIST_PAD, card3.top() + 10.0),
        vec2(24.0, 24.0),
    );
    let locked = view.settings.history_locked;
    let resp = ui.interact(lock, ui.scope_id().with("history-lock"), Sense::click());
    if locked {
        ui.painter()
            .rect_filled(lock, egui::CornerRadius::from(5), theme::select_blue());
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(lock, egui::CornerRadius::from(5), theme::tile_hover());
    }
    widgets::text_ink_centered(
        p,
        lock,
        if locked { "锁" } else { "开" },
        theme::text_note(),
        if locked { egui::Color32::WHITE } else { theme::text_dim() },
        22.0,
    );
    if resp
        .on_hover_text(tr(lang, "锁定历史：暂停新增", "Lock history: pause new entries"))
        .clicked()
    {
        actions.push(SettingsAction::ToggleHistoryLock);
    }

    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card3.left() + h::LIST_PAD + 30.0, card3.top() + 10.0),
            pos2(card3.right() - 236.0, card3.top() + 34.0),
        ),
        tr(lang, "最近截图", "Recent captures"),
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card3.left() + h::LIST_PAD + 30.0, card3.top() + 30.0),
            pos2(card3.right() - 236.0, card3.top() + 46.0),
        ),
        &format!(
            "{} / {} {}",
            rows,
            total,
            tr(lang, "条", "items")
        ),
        theme::text_note(),
        theme::text_dim(),
        f32::INFINITY,
    );
    if rows > 0 {
        let clear = Rect::from_min_size(
            pos2(card3.right() - h::LIST_PAD - 56.0, card3.top() + 10.0),
            vec2(56.0, 24.0),
        );
        let resp = ui.interact(clear, ui.scope_id().with("history-clear"), Sense::click());
        widgets::paint_chip(p, clear, tr(lang, "清空", "Clear"), resp.hovered());
        if resp.clicked() {
            actions.push(SettingsAction::ClearHistory);
        }

        let all = view.history_selected.len() >= rows;
        let select = Rect::from_min_size(
            pos2(clear.left() - 6.0 - 56.0, card3.top() + 10.0),
            vec2(56.0, 24.0),
        );
        let resp = ui.interact(select, ui.scope_id().with("history-select-all"), Sense::click());
        widgets::paint_chip(
            p,
            select,
            if all {
                tr(lang, "取消", "None")
            } else {
                tr(lang, "全选", "All")
            },
            resp.hovered(),
        );
        if resp.clicked() {
            actions.push(if all {
                SettingsAction::ClearHistorySelection
            } else {
                SettingsAction::SelectAllHistory
            });
        }

        let n = view.history_selected.len();
        if n > 0 {
            let del = Rect::from_min_size(
                pos2(select.left() - 6.0 - 76.0, card3.top() + 10.0),
                vec2(76.0, 24.0),
            );
            let resp = ui.interact(del, ui.scope_id().with("history-delete-selected"), Sense::click());
            widgets::paint_chip(
                p,
                del,
                &format!("{} {n}", tr(lang, "删除", "Delete")),
                resp.hovered(),
            );
            if resp.clicked() {
                actions.push(SettingsAction::DeleteSelectedHistory);
            }
        }
    }

    if rows == 0 {
        widgets::text_ink_left(
            p,
            Rect::from_min_max(
                pos2(card3.left() + h::LIST_PAD, card3.top() + h::LIST_HEADER_H + h::LIST_SEARCH_OFFSET),
                pos2(card3.right() - h::LIST_PAD, card3.top() + h::LIST_HEADER_H + h::LIST_SEARCH_OFFSET + h::LIST_EMPTY_H),
            ),
            if query.is_empty() {
                tr(lang, "还没有截图历史", "No captures yet")
            } else {
                tr(lang, "没有匹配的历史", "No matching captures")
            },
            theme::text_label(),
            theme::text_dim(),
            f32::INFINITY,
        );
    }

    for (i, entry) in filtered.iter().enumerate() {
        let row = Rect::from_min_size(
            pos2(
                card3.left() + h::LIST_PAD,
                card3.top() + h::LIST_HEADER_H + h::LIST_SEARCH_OFFSET + i as f32 * h::LIST_ROW_H,
            ),
            vec2(card3.width() - h::LIST_PAD * 2.0, h::LIST_ROW_H),
        );
        if view.history_cursor == Some(entry.id.as_str()) {
            p.rect_filled(row, egui::CornerRadius::from(6), theme::tile_hover());
        }
        let check = Rect::from_min_size(
            pos2(row.left(), row.center().y - 8.0),
            vec2(16.0, 16.0),
        );
        let checked = view.history_selected.contains(&entry.id);
        let resp = ui.interact(
            check,
            ui.scope_id().with(("history-check", &entry.id)),
            Sense::click(),
        );
        p.rect_filled(
            check,
            egui::CornerRadius::from(4),
            if checked {
                theme::select_blue()
            } else {
                theme::control_bg()
            },
        );
        p.rect_stroke(
            check,
            egui::CornerRadius::from(4),
            egui::Stroke::new(1.0, if checked { theme::select_blue() } else { theme::row_sep() }),
            egui::StrokeKind::Inside,
        );
        if checked {
            let c = check.center();
            p.line_segment(
                [pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 4.0)],
                egui::Stroke::new(1.5, egui::Color32::WHITE),
            );
            p.line_segment(
                [pos2(c.x - 1.0, c.y + 4.0), pos2(c.x + 5.0, c.y - 4.0)],
                egui::Stroke::new(1.5, egui::Color32::WHITE),
            );
        }
        if resp.clicked() {
            actions.push(SettingsAction::ToggleHistorySelected(entry.id.clone()));
        }

        let file_row = entry.kind == padada_core::history::HistoryKind::File;
        let thumb = Rect::from_min_size(
            pos2(row.left() + 24.0, row.center().y - h::LIST_THUMB_H / 2.0),
            vec2(h::LIST_THUMB_W, h::LIST_THUMB_H),
        );
        if file_row {
            let page = thumb.shrink(12.0);
            p.rect_filled(page, egui::CornerRadius::from(4), theme::tile_hover());
            p.rect_stroke(
                page,
                egui::CornerRadius::from(4),
                egui::Stroke::new(1.2, theme::text_dim()),
                egui::StrokeKind::Inside,
            );
            p.line_segment(
                [
                    pos2(page.min.x + 7.0, page.min.y + 12.0),
                    pos2(page.max.x - 7.0, page.min.y + 12.0),
                ],
                egui::Stroke::new(1.2, theme::text_dim()),
            );
            p.line_segment(
                [
                    pos2(page.min.x + 7.0, page.min.y + 18.0),
                    pos2(page.max.x - 12.0, page.min.y + 18.0),
                ],
                egui::Stroke::new(1.2, theme::text_dim()),
            );
        } else if let Some(tex) = view.thumbs.get(&entry.id) {
            let size = tex.size_vec2();
            let scale = (thumb.width() / size.x.max(1.0))
                .min(thumb.height() / size.y.max(1.0));
            let dest = Rect::from_center_size(thumb.center(), size * scale);
            p.image(
                tex.id(),
                dest,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            p.rect_filled(thumb, egui::CornerRadius::from(6), theme::control_bg());
        }
        p.rect_stroke(
            thumb,
            egui::CornerRadius::from(6),
            egui::Stroke::new(1.0, theme::row_sep()),
            egui::StrokeKind::Inside,
        );

        let tx = thumb.right() + 12.0;
        widgets::text_ink_left(
            p,
            Rect::from_min_max(
                pos2(tx, row.top() + 14.0),
                pos2(row.right() - 248.0, row.top() + 32.0),
            ),
            &entry.time_label(),
            theme::text_label(),
            theme::text(),
            f32::INFINITY,
        );
        widgets::text_ink_left(
            p,
            Rect::from_min_max(
                pos2(tx, row.top() + 34.0),
                pos2(row.right() - 248.0, row.top() + 52.0),
            ),
            &if file_row {
                entry
                    .path
                    .as_deref()
                    .and_then(|p| std::path::Path::new(p).file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| tr(lang, "文件", "File").to_owned())
            } else {
                format!("{} × {}", entry.width, entry.height)
            },
            theme::text_note(),
            theme::text_dim(),
            f32::INFINITY,
        );

        let star = if entry.starred { "★" } else { "☆" };
        let labels = [
            (tr(lang, "复制", "Copy"), 0u8),
            (tr(lang, "编辑", "Edit"), 1),
            (tr(lang, "删除", "Delete"), 2),
            (star, 3u8),
        ];
        for (j, (label, kind)) in labels.iter().enumerate() {
            let btn = Rect::from_min_size(
                pos2(
                    row.right() - h::LIST_PAD - (3 - j) as f32 * (h::LIST_BTN_W + 6.0),
                    row.center().y - h::LIST_BTN_H / 2.0,
                ),
                vec2(h::LIST_BTN_W, h::LIST_BTN_H),
            );
            let resp = ui.interact(
                btn,
                ui.scope_id().with(("history-btn", &entry.id, *kind)),
                Sense::click(),
            );
            widgets::paint_chip(p, btn, label, resp.hovered());
            if resp.clicked() {
                match kind {
                    0 => actions.push(SettingsAction::CopyHistory(entry.id.clone())),
                    1 => actions.push(SettingsAction::EditHistory(entry.id.clone())),
                    2 => actions.push(SettingsAction::DeleteHistory(entry.id.clone())),
                    _ => actions.push(SettingsAction::ToggleHistoryStar(entry.id.clone())),
                }
            }
        }
        if i + 1 < rows {
            p.line_segment(
                [
                    pos2(row.left(), row.bottom() + 1.0),
                    pos2(row.right(), row.bottom() + 1.0),
                ],
                egui::Stroke::new(1.0, theme::row_sep()),
            );
        }
    }
}