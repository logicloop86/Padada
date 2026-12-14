//! 历史弹窗：独立窗口里的最近截图列表。

use std::collections::HashMap;

use egui::{pos2, vec2, Color32, Key, Rect, Sense, Stroke, TextureHandle, Ui};
use padada_core::history::HistoryEntry;
use padada_core::i18n::{tr, Lang};

use crate::layout::history_popup as h;
use crate::{theme, widgets};

pub struct HistoryPanelView<'a> {
    pub lang: Lang,
    pub entries: &'a [HistoryEntry],
    pub thumbs: &'a HashMap<String, TextureHandle>,
    pub cursor: usize,
    pub local_offset_secs: i64,
    pub mac: bool,
}

pub enum HistoryPanelAction {
    Close,
    Copy(String),
    Edit(String),
    OpenSettings,
    Move(i32),
    Select(usize),
    Pin(String),
}

/// 缩略图等比适应槽位（Aspect Fit），不拉伸。
/// 文字历史摘要：首行 + 最多 40 字符。
fn summarize_text(entry: &HistoryEntry) -> String {
    if let Some(text) = &entry.text {
        let first = text.lines().next().unwrap_or("");
        let mut s: String = first.chars().take(40).collect();
        if text.chars().count() > s.chars().count() || text.contains('\n') {
            s.push('…');
        }
        if !s.is_empty() {
            return s;
        }
    }
    format!("{} × {}", entry.width, entry.height)
}

/// 行内矢量图钉（两个矩形钉帽 + 针尖），替代 Unicode 字形。
fn paint_pin_icon(p: &egui::Painter, r: Rect, color: Color32) {
    let c = r.center();
    let w = r.width() * 0.6;
    let h = r.height() * 0.45;
    let head = Rect::from_center_size(pos2(c.x, c.y - r.height() * 0.12), vec2(w, h));
    p.rect_stroke(head, 1.5, Stroke::new(1.3, color), egui::StrokeKind::Inside);
    p.line_segment([pos2(c.x, head.bottom()), pos2(c.x, c.y + r.height() * 0.32)], Stroke::new(1.3, color));
    p.line_segment([pos2(c.x - w * 0.35, c.y + r.height() * 0.32), pos2(c.x + w * 0.35, c.y + r.height() * 0.32)], Stroke::new(1.3, color));
}

fn fit_rect(slot: Rect, w: u32, h: u32) -> Rect {
    if w == 0 || h == 0 {
        return slot;
    }
    let scale = (slot.width() / w as f32).min(slot.height() / h as f32);
    Rect::from_center_size(slot.center(), vec2(w as f32 * scale, h as f32 * scale))
}

fn fit_thumb(slot: Rect, tex: &egui::TextureHandle) -> Rect {
    let [w, h] = tex.size();
    fit_rect(slot, w as u32, h as u32)
}

pub fn show(ui: &mut Ui, view: &HistoryPanelView<'_>) -> Vec<HistoryPanelAction> {
    let mut actions = Vec::new();
    if ui.memory(|m| m.focused().is_none()) {
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown));
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp));
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if down {
            actions.push(HistoryPanelAction::Move(1));
        }
        if up {
            actions.push(HistoryPanelAction::Move(-1));
        }
        if enter {
            if let Some(e) = view.entries.get(view.cursor.min(view.entries.len().saturating_sub(1))) {
                actions.push(HistoryPanelAction::Copy(e.id.clone()));
            }
        }
        if esc {
            actions.push(HistoryPanelAction::Close);
        }
    }
    ui.painter().rect_filled(ui.max_rect(), 0, theme::bg_popover());
    ui.painter().rect_stroke(
        ui.max_rect(),
        egui::CornerRadius::from(12),
        Stroke::new(1.0, theme::border_popover()),
        egui::StrokeKind::Inside,
    );
    let full = ui.max_rect();

    let title = Rect::from_min_max(
        pos2(full.left() + h::PAD, full.top() + 12.0),
        pos2(full.right() - 44.0, full.top() + h::HEADER_H),
    );
    widgets::text_ink_left(
        ui.painter(),
        title,
        tr(view.lang, "历史", "History"),
        theme::title_font(15.0),
        theme::text(),
        f32::INFINITY,
    );

    let header = Rect::from_min_max(
        full.min,
        pos2(full.right() - 40.0, full.top() + h::HEADER_H),
    );
    let hresp = ui.interact(header, ui.scope_id().with("hp-drag"), Sense::click_and_drag());
    if hresp.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    let close = Rect::from_min_size(
        pos2(full.right() - 30.0, full.top() + 10.0),
        vec2(20.0, 20.0),
    );
    let resp = ui.interact(close, ui.scope_id().with("hp-close"), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(close, egui::CornerRadius::from(5), theme::tile_hover());
    }
    widgets::text_ink_centered(
        ui.painter(),
        close,
        "×",
        theme::font(14.0),
        theme::text_dim(),
        18.0,
    );
    if resp.clicked() {
        actions.push(HistoryPanelAction::Close);
    }

    // 搜索 + 分类筛选（状态放 egui 临时数据，跨帧保留）。
    let qid = ui.scope_id().with("hp-query");
    let kid = ui.scope_id().with("hp-kind");
    let mut query = ui.data(|d| d.get_temp::<String>(qid)).unwrap_or_default();
    let mut kind = ui.data(|d| d.get_temp::<u8>(kid)).unwrap_or(0);
    let search = Rect::from_min_size(
        pos2(full.left() + h::PAD, full.top() + h::HEADER_H - 2.0),
        vec2((full.width() - h::PAD * 2.0 - 80.0).max(80.0), 26.0),
    );
    ui.put(
        search,
        egui::TextEdit::singleline(&mut query)
            .hint_text(tr(view.lang, "搜索历史…", "Search history…"))
            .font(theme::font(11.0)),
    );
    let chip = Rect::from_min_size(
        pos2(search.right() + 8.0, search.min.y),
        vec2(72.0, 26.0),
    );
    let kind_label = match kind {
        1 => tr(view.lang, "截图", "Images"),
        2 => tr(view.lang, "文字", "Text"),
        3 => tr(view.lang, "文件", "Files"),
        _ => tr(view.lang, "全部", "All"),
    };
    let kresp = ui.interact(chip, ui.scope_id().with("hp-kind-chip"), Sense::click());
    widgets::paint_chip(ui.painter(), chip, kind_label, kresp.hovered());
    if kresp.clicked() {
        kind = (kind + 1) % 4;
    }
    ui.data_mut(|d| {
        d.insert_temp(qid, query.clone());
        d.insert_temp(kid, kind);
    });

    let list = Rect::from_min_max(
        pos2(full.left() + h::PAD, full.top() + h::HEADER_H + 30.0),
        pos2(full.right() - h::PAD, full.bottom() - h::FOOTER_H),
    );
    let q = query.to_lowercase();
    let filtered: Vec<(usize, &HistoryEntry)> = view
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let kind_ok = match kind {
                1 => e.kind == padada_core::history::HistoryKind::Screenshot,
                2 => e.kind == padada_core::history::HistoryKind::Text,
                3 => e.kind == padada_core::history::HistoryKind::File,
                _ => true,
            };
            let local = padada_core::history::format_time_offset(e.created_at, view.local_offset_secs);
            let text_ok = q.is_empty()
                || local.to_lowercase().contains(&q)
                || e.text.as_deref().is_some_and(|s| s.to_lowercase().contains(&q))
                || e.path.as_deref().is_some_and(|s| s.to_lowercase().contains(&q));
            kind_ok && text_ok
        })
        .collect();
    let cursor_id = ui.scope_id().with("hp-cursor");
    let last_cursor = ui.data_mut(|d| d.get_temp::<usize>(cursor_id)).unwrap_or(view.cursor);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            for (index, entry) in &filtered {
                let index = *index;
                let entry = *entry;
                let (row, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), h::ROW_H), Sense::click());
                if index == view.cursor {
                    ui.painter().rect_filled(
                        row,
                        egui::CornerRadius::from(7),
                        theme::accent_subtle(),
                    );
                    if index != last_cursor {
                        ui.scroll_to_rect(row, Some(egui::Align::Center));
                    }
                }
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(row, egui::CornerRadius::from(7), theme::tile_hover());
                }
                ui.painter().line_segment(
                    [pos2(row.left() + 4.0, row.bottom()), pos2(row.right() - 4.0, row.bottom())],
                    Stroke::new(1.0, theme::border_divider()),
                );
                let thumb = Rect::from_min_size(
                    pos2(row.left() + 4.0, row.center().y - h::THUMB_H / 2.0),
                    vec2(h::THUMB_W, h::THUMB_H),
                );
                ui.painter().rect_filled(thumb, egui::CornerRadius::from(4), theme::bg_input());
                if let Some(tex) = view.thumbs.get(&entry.id) {
                    ui.painter().image(
                        tex.id(),
                        fit_thumb(thumb, tex),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .rect_filled(thumb, egui::CornerRadius::from(4), theme::tile_hover());
                    ui.painter().rect_stroke(
                        thumb,
                        egui::CornerRadius::from(4),
                        Stroke::new(1.0, theme::stroke_subtle()),
                        egui::StrokeKind::Inside,
                    );
                }
                let tx = thumb.right() + 10.0;
                widgets::text_ink_left(
                    ui.painter(),
                    Rect::from_min_max(
                        pos2(tx, row.top() + 10.0),
                        pos2(row.right() - 8.0, row.top() + 30.0),
                    ),
                    &padada_core::history::format_time_offset(entry.created_at, view.local_offset_secs),
                    theme::font(12.0),
                    theme::text(),
                    f32::INFINITY,
                );
                let sub = if entry.kind == padada_core::history::HistoryKind::File {
                    entry
                        .path
                        .as_deref()
                        .and_then(|p| std::path::Path::new(p).file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| tr(view.lang, "文件", "File").to_owned())
                } else if entry.kind == padada_core::history::HistoryKind::Text {
                    summarize_text(entry)
                } else {
                    format!("{} × {}", entry.width, entry.height)
                };
                widgets::text_ink_left(
                    ui.painter(),
                    Rect::from_min_max(
                        pos2(tx, row.top() + 31.0),
                        pos2(row.right() - 8.0, row.top() + 49.0),
                    ),
                    &sub,
                    theme::font(10.0),
                    theme::text_dim(),
                    f32::INFINITY,
                );
                let pin = Rect::from_center_size(
                    pos2(row.right() - 16.0, row.center().y),
                    vec2(24.0, 24.0),
                );
                let pin_resp = ui
                    .interact(pin, ui.scope_id().with(("hp-pin", index)), Sense::click())
                    .on_hover_text(tr(view.lang, "钉图", "Pin"));
                if pin_resp.hovered() {
                    ui.painter().rect_filled(pin, egui::CornerRadius::from(5), theme::tile_hover());
                }
                paint_pin_icon(ui.painter(), pin, theme::text_secondary());
                if pin_resp.clicked() {
                    actions.push(HistoryPanelAction::Pin(entry.id.clone()));
                } else if resp.double_clicked() {
                    actions.push(HistoryPanelAction::Edit(entry.id.clone()));
                } else if resp.clicked() {
                    actions.push(HistoryPanelAction::Copy(entry.id.clone()));
                }
            }
        });
    if view.entries.is_empty() {
        widgets::text_ink_centered(
            ui.painter(),
            list,
            tr(view.lang, "还没有历史", "No history yet"),
            theme::font(12.0),
            theme::text_dim(),
            120.0,
        );
    }
    ui.data_mut(|d| d.insert_temp(cursor_id, view.cursor));

    let button = Rect::from_min_size(
        pos2(full.left() + h::PAD, full.bottom() - h::FOOTER_H + 2.0),
        vec2(120.0, 28.0),
    );
    let resp = ui.interact(button, ui.scope_id().with("hp-settings"), Sense::click());
    widgets::paint_chip(
        ui.painter(),
        button,
        tr(view.lang, "打开完整历史", "Open full history"),
        resp.hovered(),
    );
    if resp.clicked() {
        actions.push(HistoryPanelAction::OpenSettings);
    }
    actions
}

/// 刘海条样式：顶部横向卡片，适合屏幕顶部快速取用。
pub fn show_notch(ui: &mut Ui, view: &HistoryPanelView<'_>) -> Vec<HistoryPanelAction> {
    let mut actions = Vec::new();
    if ui.memory(|m| m.focused().is_none()) {
        let left = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft));
        let right = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowRight));
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if left {
            actions.push(HistoryPanelAction::Move(-1));
        }
        if right {
            actions.push(HistoryPanelAction::Move(1));
        }
        if enter {
            if let Some(e) = view
                .entries
                .get(view.cursor.min(view.entries.len().saturating_sub(1)))
            {
                actions.push(HistoryPanelAction::Copy(e.id.clone()));
            }
        }
        if esc {
            actions.push(HistoryPanelAction::Close);
        }
    }
    ui.painter().rect_filled(ui.max_rect(), 0, theme::bg_popover());
    ui.painter().rect_stroke(
        ui.max_rect(),
        egui::CornerRadius::from(12),
        Stroke::new(1.0, theme::border_popover()),
        egui::StrokeKind::Inside,
    );
    let full = ui.max_rect();
    let all = Rect::from_min_size(
        pos2(full.right() - 112.0, full.top() + 8.0),
        vec2(72.0, 22.0),
    );
    let all_resp = ui.interact(all, ui.scope_id().with("hn-all"), Sense::click());
    widgets::paint_chip(
        ui.painter(),
        all,
        tr(view.lang, "完整历史", "Full history"),
        all_resp.hovered(),
    );
    if all_resp.clicked() {
        actions.push(HistoryPanelAction::OpenSettings);
    }
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(full.left() + h::PAD, full.top() + 8.0),
            pos2(full.left() + h::PAD + 78.0, full.top() + h::NOTCH_HEADER_H),
        ),
        if view.mac {
            tr(view.lang, "顶部条", "Top bar")
        } else {
            tr(view.lang, "顶部停靠条", "Top dock")
        },
        theme::title_font(14.0),
        theme::text(),
        f32::INFINITY,
    );
    let nqid = ui.scope_id().with("hn-query");
    let nkid = ui.scope_id().with("hn-kind");
    let mut nquery = ui.data(|d| d.get_temp::<String>(nqid)).unwrap_or_default();
    let mut nkind = ui.data(|d| d.get_temp::<u8>(nkid)).unwrap_or(0);
    let search = Rect::from_min_size(
        pos2(full.left() + h::PAD + 82.0, full.top() + 9.0),
        vec2(170.0, 22.0),
    );
    ui.put(
        search,
        egui::TextEdit::singleline(&mut nquery)
            .hint_text(tr(view.lang, "搜索…", "Search…"))
            .font(theme::font(10.0)),
    );
    let nfilter = Rect::from_min_size(pos2(search.right() + 4.0, search.min.y), vec2(60.0, 22.0));
    let flabel = match nkind {
        1 => tr(view.lang, "截图", "Images"),
        2 => tr(view.lang, "文字", "Text"),
        3 => tr(view.lang, "文件", "Files"),
        _ => tr(view.lang, "全部", "All"),
    };
    let fresp = ui.interact(nfilter, ui.scope_id().with("hn-kind-chip"), Sense::click());
    widgets::paint_chip(ui.painter(), nfilter, flabel, fresp.hovered());
    if fresp.clicked() { nkind = (nkind + 1) % 4; }
    ui.data_mut(|d| { d.insert_temp(nqid, nquery.clone()); d.insert_temp(nkid, nkind); });
    let nq = nquery.to_lowercase();
    let nfiltered: Vec<(usize, &HistoryEntry)> = view.entries.iter().enumerate().filter(|(_, e)| {
        let kok = match nkind {
            1 => e.kind == padada_core::history::HistoryKind::Screenshot,
            2 => e.kind == padada_core::history::HistoryKind::Text,
            3 => e.kind == padada_core::history::HistoryKind::File,
            _ => true,
        };
        let local = padada_core::history::format_time_offset(e.created_at, view.local_offset_secs);
        let tok = nq.is_empty()
            || local.to_lowercase().contains(&nq)
            || e.text.as_deref().is_some_and(|s| s.to_lowercase().contains(&nq))
            || e.path.as_deref().is_some_and(|s| s.to_lowercase().contains(&nq));
        kok && tok
    }).collect();
    let close = Rect::from_min_size(
        pos2(full.right() - 30.0, full.top() + 8.0),
        vec2(20.0, 20.0),
    );
    let resp = ui.interact(close, ui.scope_id().with("hn-close"), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(close, egui::CornerRadius::from(5), theme::tile_hover());
    }
    widgets::text_ink_centered(
        ui.painter(),
        close,
        "×",
        theme::font(14.0),
        theme::text_dim(),
        18.0,
    );
    if resp.clicked() {
        actions.push(HistoryPanelAction::Close);
    }

    let list = Rect::from_min_max(
        pos2(full.left() + h::PAD, full.top() + h::NOTCH_HEADER_H),
        pos2(full.right() - h::PAD, full.bottom() - 14.0),
    );
    // 裸滚轮在停靠条上横向滚动。
    if ui.rect_contains_pointer(list) {
        ui.input_mut(|i| {
            let dy = i.smooth_scroll_delta.y;
            if dy.abs() > 0.01 && !i.modifiers.shift {
                i.smooth_scroll_delta.x += dy;
                i.smooth_scroll_delta.y = 0.0;
            }
        });
    }
    let cursor_id = ui.scope_id().with("hn-cursor");
    let last_cursor = ui.data_mut(|d| d.get_temp::<usize>(cursor_id)).unwrap_or(view.cursor);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    egui::ScrollArea::horizontal()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = h::NOTCH_GAP;
                for (index, entry) in &nfiltered {
                    let index = *index;
                    let entry = *entry;
                    let (card, resp) = ui.allocate_exact_size(
                        vec2(h::NOTCH_CARD_W, h::NOTCH_CARD_H),
                        Sense::click(),
                    );
                    if index == view.cursor {
                        ui.painter().rect_filled(
                            card,
                            egui::CornerRadius::from(8),
                            theme::accent_subtle(),
                        );
                        if index != last_cursor {
                            ui.scroll_to_rect(card, Some(egui::Align::Center));
                        }
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(card, egui::CornerRadius::from(8), theme::tile_hover());
                    }
                    let thumb = Rect::from_min_size(
                        pos2(card.left() + 6.0, card.top() + 6.0),
                        vec2(h::NOTCH_CARD_W - 12.0, h::NOTCH_THUMB_H),
                    );
                    ui.painter().rect_filled(thumb, egui::CornerRadius::from(4), theme::bg_input());
                    if let Some(tex) = view.thumbs.get(&entry.id) {
                        ui.painter().image(
                            tex.id(),
                            fit_thumb(thumb, tex),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(thumb, egui::CornerRadius::from(4), theme::tile_hover());
                    }
                    widgets::text_ink_left(
                        ui.painter(),
                        Rect::from_min_max(
                            pos2(card.left() + 7.0, thumb.bottom() + 8.0),
                            pos2(card.right() - 5.0, thumb.bottom() + 28.0),
                        ),
                        &padada_core::history::format_time_offset(entry.created_at, view.local_offset_secs),
                        theme::font(10.0),
                        theme::text(),
                        f32::INFINITY,
                    );
                    let sub = if entry.kind == padada_core::history::HistoryKind::File {
                        entry
                            .path
                            .as_deref()
                            .and_then(|p| std::path::Path::new(p).file_name())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| tr(view.lang, "文件", "File").to_owned())
                    } else if entry.kind == padada_core::history::HistoryKind::Text {
                        summarize_text(entry)
                    } else {
                        format!("{} × {}", entry.width, entry.height)
                    };
                    let pin = Rect::from_min_size(
                        pos2(card.right() - 24.0, card.top() + 8.0),
                        vec2(18.0, 18.0),
                    );
                    let presp = ui
                        .interact(pin, ui.scope_id().with(("hn-pin", index)), Sense::click())
                        .on_hover_text(tr(view.lang, "钉图", "Pin"));
                    if presp.hovered() {
                        ui.painter().rect_filled(pin, egui::CornerRadius::from(4), theme::tile_hover());
                    }
                    paint_pin_icon(ui.painter(), pin, theme::accent());
                    if presp.clicked() {
                        actions.push(HistoryPanelAction::Pin(entry.id.clone()));
                    }
                    widgets::text_ink_left(
                        ui.painter(),
                        Rect::from_min_max(
                            pos2(card.left() + 7.0, thumb.bottom() + 29.0),
                            pos2(card.right() - 5.0, thumb.bottom() + 47.0),
                        ),
                        &sub,
                        theme::font(9.0),
                        theme::text_dim(),
                        f32::INFINITY,
                    );
                    if resp.double_clicked() {
                        actions.push(HistoryPanelAction::Select(index));
                        actions.push(HistoryPanelAction::Edit(entry.id.clone()));
                    } else if resp.clicked() {
                        actions.push(HistoryPanelAction::Select(index));
                        actions.push(HistoryPanelAction::Copy(entry.id.clone()));
                    }
                }
                // 最右卡片留一点呼吸空间，时间/悬停高亮不被裁。
                ui.add_space(h::PAD);
            });
        });
    if nfiltered.is_empty() {
        widgets::text_ink_centered(
            ui.painter(),
            list,
            tr(view.lang, "还没有历史", "No history yet"),
            theme::font(12.0),
            theme::text_dim(),
            120.0,
        );
    }
    ui.data_mut(|d| d.insert_temp(cursor_id, view.cursor));
    actions
}

#[cfg(test)]
mod thumb_tests {
    use super::*;

    #[test]
    fn fit_rect_preserves_aspect_within_slot() {
        let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(60.0, 36.0));
        for (w, h) in [(514u32, 511u32), (1200, 300)] {
            let fit = fit_rect(slot, w, h);
            let want = w as f32 / h as f32;
            assert!((fit.width() / fit.height() - want).abs() < 0.001);
            assert!(fit.width() <= slot.width() + 0.01 && fit.height() <= slot.height() + 0.01);
            assert!(slot.contains_rect(fit));
        }
    }
}
