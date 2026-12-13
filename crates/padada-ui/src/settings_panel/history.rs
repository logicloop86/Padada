//! 历史记录页：缓存开关 + 两个数量滑杆 + 历史面板示意。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Key, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    // 全站卡片统一宽度（grid::card_width，上限 620）。
    let card_w = crate::layout::grid::card_width(ui.available_width());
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
        if widgets::row_toggle_h2(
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
        ) {
            actions.push(SettingsAction::HistorySettingsChanged);
        }
        let row = widgets::SliderRow {
            title: tr(lang, "图片与媒体历史数量", "Image & media history"),
            value: view.settings.history_limit as f32,
            range: (10.0, 200.0),
            filled: false,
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

        // 两大功能块之间的通栏分隔线：滑杆底沿先留 14pt 呼吸位，再画线，
        // 线下再留 14pt 过渡到下一组标题，避免滑杆被误读成属于下方开关。
        ui.add_space(h::BLOCK_BREATH);
        widgets::sep(ui);
        ui.add_space(h::BLOCK_BREATH);

        if widgets::row_toggle_h2(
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
        ) {
            actions.push(SettingsAction::HistorySettingsChanged);
        }

        let row = widgets::SliderRow {
            title: tr(lang, "文本 / 文件历史数量", "Text / file history"),
            value: view.settings.history_text_limit as f32,
            // 真机值 100 时把手正好压在轨道左 +48（第 2 个刻度点），反推上限 ≈800，
            // 不是 500：500 会让把手落在 +73，与真机差 25px。
            range: (10.0, 800.0),
            filled: true,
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
            if view.window_controls_left {
                tr(lang, "刘海", "Notch")
            } else {
                tr(lang, "顶部停靠条", "Top dock")
            },
            theme::text_caption(),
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
        theme::text_body_medium(),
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
            if view.window_controls_left {
                "选择通过弹窗或刘海查看历史记录"
            } else {
                "选择通过弹窗或顶部停靠条查看历史记录"
            },
            "Choose popup or top dock to browse history",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    crate::history_preview::show(p, card2, notch);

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
                    || padada_core::history::format_time_offset(
                        e.created_at,
                        view.local_offset_secs,
                    )
                    .to_lowercase()
                    .contains(&query)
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
    widgets::search_field_at(
        ui,
        "history-search",
        view.history_query,
        search,
        tr(lang, "搜索时间 / 尺寸…", "Search time / size…"),
        0.0,
    );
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
                    theme::text_caption(),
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
    paint_lock_icon(
        p,
        lock,
        if locked { theme::text_on_accent() } else { theme::text_secondary() },
        locked,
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
        theme::text_body_medium(),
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
        theme::text_caption(),
        theme::text_dim(),
        f32::INFINITY,
    );
    if rows > 0 {
        let clear = Rect::from_min_size(
            pos2(card3.right() - h::LIST_PAD - 56.0, card3.top() + 10.0),
            vec2(56.0, 24.0),
        );
        let confirm_id = egui::Id::unique("history-clear-confirm");
        const CONFIRM_WINDOW: std::time::Duration = std::time::Duration::from_secs(4);
        let pending: Option<std::time::Instant> = ui
            .ctx()
            .data(|d| d.get_temp::<Option<std::time::Instant>>(confirm_id))
            .flatten();
        let confirm = pending
            .filter(|t| t.elapsed() < CONFIRM_WINDOW)
            .is_some();
        if let Some(t) = pending {
            let left = CONFIRM_WINDOW.saturating_sub(t.elapsed());
            if left.is_zero() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(confirm_id, None::<std::time::Instant>));
                ui.ctx().request_repaint();
            } else {
                // 到期后主动重绘，让「确认清空」恢复为「清空」。
                ui.ctx().request_repaint_after(left);
            }
        }
        let resp = ui.interact(clear, ui.scope_id().with("history-clear"), Sense::click());
        if confirm {
            p.rect_filled(clear, egui::CornerRadius::from(5), theme::danger_bg());
            widgets::text_ink_centered(
                p,
                clear,
                tr(lang, "确认清空", "Confirm"),
                theme::text_caption(),
                theme::danger_fg(),
                clear.width(),
            );
        } else {
            widgets::paint_chip(p, clear, tr(lang, "清空", "Clear"), resp.hovered());
        }
        if resp.clicked() {
            if confirm {
                actions.push(SettingsAction::ClearHistory);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(confirm_id, None::<std::time::Instant>));
            } else {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(confirm_id, Some(std::time::Instant::now()))
                });
            }
        }

        // 只统计当前筛选结果里选中的项：隐藏项的选中不参与「全选/删除」显示。
        let selected_visible = filtered
            .iter()
            .filter(|e| view.history_selected.contains(&e.id))
            .count();
        let all = rows > 0 && selected_visible == rows;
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

        let n = selected_visible;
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
            theme::text_body(),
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
                pos2(row.right() - 120.0, row.top() + 32.0),
            ),
            &padada_core::history::format_time_offset(
                entry.created_at,
                view.local_offset_secs,
            ),
            theme::text_body(),
            theme::text(),
            f32::INFINITY,
        );
        widgets::text_ink_left(
            p,
            Rect::from_min_max(
                pos2(tx, row.top() + 34.0),
                pos2(row.right() - 120.0, row.top() + 52.0),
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
            theme::text_caption(),
            theme::text_dim(),
            f32::INFINITY,
        );

        let btn = 24.0;
        let gap = 4.0;
        let n_btn = 4.0;
        let right = row.right() - h::LIST_PAD;
        let actions_list = [
            HistAction::Copy,
            HistAction::Edit,
            HistAction::Delete,
            HistAction::Star(entry.starred),
        ];
        for (idx, kind) in actions_list.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(
                    right - n_btn * btn - (n_btn - 1.0) * gap + idx as f32 * (btn + gap),
                    row.center().y - btn / 2.0,
                ),
                vec2(btn, btn),
            );
            let tip = match kind {
                HistAction::Copy => tr(lang, "复制", "Copy"),
                HistAction::Edit => tr(lang, "编辑", "Edit"),
                HistAction::Delete => tr(lang, "删除", "Delete"),
                HistAction::Star(true) => tr(lang, "取消星标", "Unstar"),
                HistAction::Star(false) => tr(lang, "星标", "Star"),
            };
            let resp = ui.interact(
                r,
                ui.scope_id().with(("history-btn", &entry.id, idx)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip);
            if resp.hovered() {
                p.rect_filled(r, egui::CornerRadius::from(5), theme::tile_hover());
            }
            paint_history_icon(p, r, *kind);
            if resp.clicked() {
                match kind {
                    HistAction::Copy => actions.push(SettingsAction::CopyHistory(entry.id.clone())),
                    HistAction::Edit => actions.push(SettingsAction::EditHistory(entry.id.clone())),
                    HistAction::Delete => {
                        actions.push(SettingsAction::DeleteHistory(entry.id.clone()))
                    }
                    HistAction::Star(_) => {
                        actions.push(SettingsAction::ToggleHistoryStar(entry.id.clone()))
                    }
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

    // ================= 卡 4：批量导出 =================
    // 复用上面的多选：导出「当前筛选结果里选中的」条目，另存到自选目录，
    // 支持文件名后缀与 PNG / JPEG 两种格式。
    ui.add_space(12.0);
    let card4 = Rect::from_min_size(ui.cursor().min, vec2(card_w, 104.0));
    ui.allocate_rect(card4, Sense::hover());
    widgets::paint_card(ui.painter(), card4, crate::layout::tool_grid::CARD_RADIUS);
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card4.left() + crate::layout::row::PAD, card4.top() + 10.0),
            pos2(card4.right() - 10.0, card4.top() + 30.0),
        ),
        tr(lang, "批量导出", "Batch export"),
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card4.left() + crate::layout::row::PAD, card4.top() + 30.0),
            pos2(card4.right() - 10.0, card4.top() + 46.0),
        ),
        tr(
            lang,
            "导出选中的历史，支持目录、后缀与格式",
            "Export selected history with folder, suffix and format",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    let selected_n = filtered
        .iter()
        .filter(|e| view.history_selected.contains(&e.id))
        .count();
    let row_y = card4.top() + 54.0;
    let dir_label = view
        .settings
        .history_export_dir
        .as_deref()
        .and_then(|d| std::path::Path::new(d).file_name())
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| tr(lang, "选择目录…", "Choose folder…").to_owned());
    let dir_rect = Rect::from_min_size(
        pos2(card4.left() + crate::layout::row::PAD, row_y),
        vec2(170.0, 24.0),
    );
    let dir_resp = ui.interact(dir_rect, ui.scope_id().with("hist-export-dir"), Sense::click());
    widgets::paint_chip(ui.painter(), dir_rect, &dir_label, dir_resp.hovered());
    if dir_resp.clicked() {
        actions.push(SettingsAction::PickHistoryExportDir);
    }
    let suffix_rect = Rect::from_min_size(pos2(dir_rect.right() + 8.0, row_y), vec2(96.0, 24.0));
    let suffix_resp = ui.put(
        suffix_rect,
        egui::TextEdit::singleline(&mut view.settings.history_export_suffix)
            .font(theme::font(11.0))
            .hint_text(tr(lang, "后缀", "Suffix")),
    );
    if suffix_resp.changed() {
        actions.push(SettingsAction::HistoryExportSettings);
    }
    let fmt_rect = Rect::from_min_size(pos2(suffix_rect.right() + 8.0, row_y), vec2(84.0, 24.0));
    let format = view.settings.history_export_format;
    let mut picked_format = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(fmt_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
        |ui| {
            picked_format = widgets::popup_choice(
                ui,
                "hist-export-format",
                84.0,
                &format,
                &padada_core::history::ExportFormat::ALL,
                |f| f.label().to_owned(),
                None,
            );
        },
    );
    // scope_builder 会把父光标拽到子矩形底边，推回卡片底边。
    ui.advance_cursor_after_rect(card4);
    if let Some(next) = picked_format.and_then(|pick| match pick {
        widgets::Pick::Item(v) => Some(v),
        widgets::Pick::Footer => None,
    }) {
        view.settings.history_export_format = next;
        actions.push(SettingsAction::HistoryExportSettings);
    }
    let export_rect = Rect::from_min_size(
        pos2(card4.right() - crate::layout::row::PAD - 104.0, row_y),
        vec2(104.0, 24.0),
    );
    let export_resp = ui.interact(
        export_rect,
        ui.scope_id().with("hist-export-run"),
        Sense::click(),
    );
    if selected_n > 0 {
        widgets::paint_chip(
            ui.painter(),
            export_rect,
            &format!("{} {selected_n}", tr(lang, "导出所选", "Export")),
            export_resp.hovered(),
        );
    } else {
        widgets::paint_chip(
            ui.painter(),
            export_rect,
            tr(lang, "先选中条目", "Select first"),
            false,
        );
    }
    if selected_n > 0 && export_resp.clicked() {
        actions.push(SettingsAction::ExportSelectedHistory);
    }

    // ================= 卡 5：批量上传 =================
    // 复用历史多选：把「当前筛选结果里选中的」条目交给队列逐项上传。
    // 队列与重试状态由 app 层持有，UI 只画进度并发出动作。
    ui.add_space(12.0);
    let queue = view.upload_queue;
    let qrows = queue.map(|q| q.items().len().min(6)).unwrap_or(0);
    let card5_h = if queue.is_some() {
        92.0 + qrows as f32 * 22.0
    } else {
        84.0
    };
    let card5 = Rect::from_min_size(ui.cursor().min, vec2(card_w, card5_h));
    ui.allocate_rect(card5, Sense::hover());
    widgets::paint_card(ui.painter(), card5, crate::layout::tool_grid::CARD_RADIUS);
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card5.left() + crate::layout::row::PAD, card5.top() + 10.0),
            pos2(card5.right() - 10.0, card5.top() + 30.0),
        ),
        tr(lang, "批量上传", "Batch upload"),
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card5.left() + crate::layout::row::PAD, card5.top() + 30.0),
            pos2(card5.right() - 10.0, card5.top() + 48.0),
        ),
        tr(
            lang,
            "多选历史后一次上传到当前图床；失败可逐项重试，本地历史不受影响",
            "Upload selected history to the active host; retry failures individually, local history is kept",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );

    let upload_btn = Rect::from_min_size(
        pos2(card5.left() + crate::layout::row::PAD, card5.top() + 54.0),
        vec2(112.0, 22.0),
    );
    let upload_label = if selected_n == 0 {
        tr(lang, "先选中条目", "Select first").to_owned()
    } else {
        format!("{} {selected_n}", tr(lang, "上传所选", "Upload"))
    };
    let upload_resp = ui.interact(
        upload_btn,
        ui.scope_id().with("hist-batch-upload"),
        Sense::click(),
    );
    widgets::paint_chip(ui.painter(), upload_btn, &upload_label, upload_resp.hovered());
    if selected_n > 0 && upload_resp.clicked() {
        actions.push(SettingsAction::StartBatchUpload);
    }
    if let Some(q) = queue {
        let (done, failed, _skipped, total) = q.counts();
        let provider = view.upload_provider.unwrap_or("");
        let status = if view.upload_busy {
            tr(lang, "上传中…", "Uploading…")
        } else if q.finished() {
            tr(lang, "已结束", "Finished")
        } else {
            tr(lang, "等待中", "Queued")
        };
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(
                pos2(upload_btn.right() + 10.0, upload_btn.top() - 2.0),
                pos2(card5.right() - 78.0, upload_btn.bottom() + 2.0),
            ),
            &format!(
                "{}: {} · {}/{} · {} {}",
                tr(lang, "图床", "Host"),
                if provider.is_empty() { "—" } else { provider },
                done,
                total,
                tr(lang, "失败", "failed"),
                failed
            ),
            theme::text_caption(),
            theme::text_dim(),
            f32::INFINITY,
        );
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(
                pos2(card5.right() - 70.0, upload_btn.top() - 2.0),
                pos2(card5.right() - 10.0, upload_btn.bottom() + 2.0),
            ),
            status,
            theme::text_caption(),
            if view.upload_busy {
                theme::accent()
            } else {
                theme::text_dim()
            },
            60.0,
        );
        // 结束（或没有后台任务）时允许清空队列；上传中不打断。
        let clear = Rect::from_min_size(
            pos2(card5.right() - crate::layout::row::PAD - 76.0, card5.top() + 10.0),
            vec2(76.0, 22.0),
        );
        let clear_resp = ui.interact(
            clear,
            ui.scope_id().with("hist-batch-clear"),
            Sense::click(),
        );
        widgets::paint_chip(
            ui.painter(),
            clear,
            tr(lang, "清空队列", "Clear queue"),
            clear_resp.hovered() && !view.upload_busy,
        );
        if clear_resp.clicked() && !view.upload_busy {
            actions.push(SettingsAction::ClearUploadQueue);
        }
        for (i, item) in q.items().iter().take(6).enumerate() {
            let row = Rect::from_min_size(
                pos2(
                    card5.left() + crate::layout::row::PAD,
                    card5.top() + 82.0 + i as f32 * 22.0,
                ),
                vec2(card_w - crate::layout::row::PAD * 2.0, 20.0),
            );
            let (dot, state_text) = match &item.state {
                padada_core::upload_queue::ItemState::Queued => {
                    (theme::text_dim(), tr(lang, "等待", "queued").to_owned())
                }
                padada_core::upload_queue::ItemState::Uploading => {
                    (theme::accent(), tr(lang, "上传中", "uploading").to_owned())
                }
                padada_core::upload_queue::ItemState::Done(_) => (
                    theme::badge_ok_fg(),
                    tr(lang, "已上传", "uploaded").to_owned(),
                ),
                padada_core::upload_queue::ItemState::Failed(e) => {
                    (theme::status_warn(), ellipsize(e, 28))
                }
                padada_core::upload_queue::ItemState::Skipped(e) => {
                    (theme::text_dim(), ellipsize(e, 28))
                }
            };
            ui.painter().circle_filled(
                pos2(row.left() + 4.0, row.center().y),
                3.0,
                dot,
            );
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(row.left() + 14.0, row.top()),
                    pos2(row.left() + 120.0, row.bottom()),
                ),
                &ellipsize(&item.label, 14),
                theme::text_caption(),
                theme::text(),
                106.0,
            );
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(row.left() + 126.0, row.top()),
                    pos2(row.right() - 58.0, row.bottom()),
                ),
                &state_text,
                theme::text_caption(),
                theme::text_dim(),
                (row.width() - 190.0).max(40.0),
            );
            if item.state.is_failed() {
                let retry = Rect::from_min_size(
                    pos2(row.right() - 52.0, row.center().y - 9.0),
                    vec2(52.0, 18.0),
                );
                let resp = ui.interact(
                    retry,
                    ui.scope_id().with(("hist-batch-retry", i)),
                    Sense::click(),
                );
                widgets::paint_chip(
                    ui.painter(),
                    retry,
                    tr(lang, "重试", "Retry"),
                    resp.hovered(),
                );
                if resp.clicked() {
                    actions.push(SettingsAction::RetryUploadItem(i));
                }
            }
        }
    }

    // ================= 卡 6：上传链接 =================
    // 只列出带链接的历史条目；「移除」只清 link 字段，图片与历史条目都保留。
    ui.add_space(12.0);
    let links: Vec<&padada_core::HistoryEntry> = view
        .history
        .iter()
        .filter(|e| e.link.is_some())
        .take(6)
        .collect();
    let card6_h = if links.is_empty() {
        72.0
    } else {
        58.0 + links.len() as f32 * 26.0
    };
    let card6 = Rect::from_min_size(ui.cursor().min, vec2(card_w, card6_h));
    ui.allocate_rect(card6, Sense::hover());
    widgets::paint_card(ui.painter(), card6, crate::layout::tool_grid::CARD_RADIUS);
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card6.left() + crate::layout::row::PAD, card6.top() + 10.0),
            pos2(card6.right() - 10.0, card6.top() + 30.0),
        ),
        tr(lang, "上传链接", "Upload links"),
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(card6.left() + crate::layout::row::PAD, card6.top() + 30.0),
            pos2(card6.right() - 10.0, card6.top() + 48.0),
        ),
        tr(
            lang,
            "复制 Markdown / URL、打开或移除记录；移除不会删除本地历史",
            "Copy Markdown/URL, open, or remove the record; removing keeps local history",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    if links.is_empty() {
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(
                pos2(card6.left() + crate::layout::row::PAD, card6.top() + 50.0),
                pos2(card6.right() - 10.0, card6.top() + 68.0),
            ),
            tr(lang, "还没有上传链接", "No upload links yet"),
            theme::text_caption(),
            theme::text_dim(),
            f32::INFINITY,
        );
    } else {
        for (i, entry) in links.iter().enumerate() {
            let row = Rect::from_min_size(
                pos2(
                    card6.left() + crate::layout::row::PAD,
                    card6.top() + 52.0 + i as f32 * 26.0,
                ),
                vec2(card_w - crate::layout::row::PAD * 2.0, 24.0),
            );
            let Some(url) = entry.link.as_deref() else {
                continue;
            };
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(row.left(), row.top()),
                    pos2(row.left() + 104.0, row.bottom()),
                ),
                &padada_core::history::format_time_offset(
                    entry.created_at,
                    view.local_offset_secs,
                ),
                theme::text_caption(),
                theme::text(),
                104.0,
            );
            let btns_w = 34.0 + 4.0 + 34.0 + 4.0 + 44.0 + 4.0 + 48.0;
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(row.left() + 112.0, row.top()),
                    pos2(row.right() - btns_w - 8.0, row.bottom()),
                ),
                &ellipsize(url, 44),
                theme::text_caption(),
                theme::text_dim(),
                (row.width() - 112.0 - btns_w - 8.0).max(60.0),
            );
            let specs = [
                (34.0, tr(lang, "MD", "MD"), SettingsAction::CopyHistoryLink {
                    id: entry.id.clone(),
                    markdown: true,
                }),
                (34.0, tr(lang, "URL", "URL"), SettingsAction::CopyHistoryLink {
                    id: entry.id.clone(),
                    markdown: false,
                }),
                (44.0, tr(lang, "打开", "Open"), SettingsAction::OpenHistoryLink(entry.id.clone())),
                (48.0, tr(lang, "移除", "Remove"), SettingsAction::RemoveHistoryLink(entry.id.clone())),
            ];
            let mut x = row.right() - btns_w;
            for (idx, (w, label, action)) in specs.into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(x, row.center().y - 9.0), vec2(w, 18.0));
                let resp = ui.interact(
                    r,
                    ui.scope_id().with(("hist-link-btn", i, idx)),
                    Sense::click(),
                );
                widgets::paint_chip(ui.painter(), r, label, resp.hovered());
                if resp.clicked() {
                    actions.push(action);
                }
                x += w + 4.0;
            }
        }
    }
}

fn ellipsize(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

#[derive(Clone, Copy)]
enum HistAction {
    Copy,
    Edit,
    Delete,
    Star(bool),
}

/// 历史行尾的矢量图标（复制 / 编辑 / 删除 / 星标），24×24 内居中。
fn paint_history_icon(p: &egui::Painter, rect: Rect, kind: HistAction) {
    let c = rect.center();
    let color = match kind {
        HistAction::Delete => theme::danger_fg(),
        HistAction::Star(true) => theme::warning_fg(),
        HistAction::Star(false) => theme::text_secondary(),
        _ => theme::text_secondary(),
    };
    let s = egui::Stroke::new(1.2, color);
    match kind {
        HistAction::Copy => {
            let a = Rect::from_min_size(pos2(c.x - 5.0, c.y - 4.0), vec2(8.0, 9.0));
            let b = Rect::from_min_size(pos2(c.x - 1.0, c.y - 6.0), vec2(8.0, 9.0));
            p.rect_stroke(a, egui::CornerRadius::from(2), s, egui::StrokeKind::Inside);
            p.rect_stroke(b, egui::CornerRadius::from(2), s, egui::StrokeKind::Inside);
        }
        HistAction::Edit => {
            p.line_segment([pos2(c.x - 5.0, c.y + 5.0), pos2(c.x + 4.0, c.y - 4.0)], s);
            p.line_segment([pos2(c.x + 2.0, c.y - 6.0), pos2(c.x + 6.0, c.y - 2.0)], s);
        }
        HistAction::Delete => {
            p.line_segment([pos2(c.x - 5.0, c.y - 3.0), pos2(c.x + 5.0, c.y - 3.0)], s);
            p.rect_stroke(
                Rect::from_min_size(pos2(c.x - 3.5, c.y - 1.0), vec2(7.0, 8.0)),
                egui::CornerRadius::from(1),
                s,
                egui::StrokeKind::Inside,
            );
        }
        HistAction::Star(_) => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let r = if i % 2 == 0 { 6.0 } else { 2.6 };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            if matches!(kind, HistAction::Star(true)) {
                // 五角星是凹多边形：从中心三角化后逐块填充。
                for i in 0..10 {
                    p.add(egui::Shape::convex_polygon(
                        vec![c, pts[i], pts[(i + 1) % 10]],
                        color,
                        egui::Stroke::NONE,
                    ));
                }
            } else {
                p.add(egui::Shape::closed_line(pts, s));
            }
        }
    }
}

/// 锁 / 解锁图标（矢量，替代中文「锁/开」）。
fn paint_lock_icon(p: &egui::Painter, rect: Rect, color: egui::Color32, locked: bool) {
    let c = rect.center();
    let s = egui::Stroke::new(1.3, color);
    p.rect_stroke(
        Rect::from_min_size(pos2(c.x - 4.5, c.y - 1.0), vec2(9.0, 7.0)),
        egui::CornerRadius::from(2),
        s,
        egui::StrokeKind::Inside,
    );
    let arc_center = pos2(c.x, c.y - 1.0);
    let (a0, a1) = if locked {
        (std::f32::consts::PI, std::f32::consts::TAU)
    } else {
        (std::f32::consts::PI * 0.85, std::f32::consts::PI * 1.55)
    };
    let steps = 10;
    let mut prev = None;
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f32 / steps as f32;
        let pt = pos2(arc_center.x + 3.2 * a.cos(), arc_center.y + 3.2 * a.sin());
        if let Some(q) = prev {
            p.line_segment([q, pt], s);
        }
        prev = Some(pt);
    }
}
