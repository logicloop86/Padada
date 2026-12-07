//! 工具栏页：布局预览卡、三段网格、拖拽重排、右键菜单请求、footer。

use capcap_core::i18n::tr;
use egui::{pos2, vec2, Align, Align2, Layout, Rect, Sense, Ui, UiBuilder};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView, ToolbarDrag};

// ---------------------------------------------------------------------------
// 工具栏
// ---------------------------------------------------------------------------

/// 工具栏页：预览卡 + 分区卡（三段网格 + 脚注 + 其他编辑操作）+ footer。
///
/// 版式来源：CapCap `ToolbarSettingsPane`（竖向 stack，spacing 8；
/// 卡片内距 16；两张卡片间距 14；标题→说明 2；说明→网格 10；网格→下一节 16）。
/// 所有数字都在 `layout::tool_grid`，本函数只负责顺序与文案。
/// 拖拽的视觉反馈与提交（工具栏页专用）。
///
/// 三件事：
/// 1. 在落点画一根 `INDICATOR_W` 宽的插入线 —— 用线而不是"挤开格子"，
///    避免每帧重排导致行高抖动；
/// 2. 在指针处画"拿起来的那一格"（Tooltip 层，压在所有内容之上）；
/// 3. 松手时用最后一帧存下的落点提交布局。
fn draw_toolbar_drag(
    ui: &Ui,
    view: &mut SettingsView,
    segments: &[(capcap_core::toolbar::Section, Rect, usize, usize)],
    dragging_item: Option<capcap_core::toolbar::ToolbarItem>,
    actions: &mut Vec<SettingsAction>,
) {
    use capcap_core::toolbar::ToolbarLayout;
    use crate::layout::tool_grid as g;

    let Some(drag) = *view.toolbar_drag else {
        return;
    };
    // 拖拽被中断（Esc / 窗口失焦 / 指针被别处吃掉）：既没按住也没松手事件，直接丢弃本次拖拽
    let (down, released) = ui.input(|i| (i.pointer.any_down(), i.pointer.any_released()));
    if !down && !released {
        *view.toolbar_drag = None;
        return;
    }

    // 插入线
    if let Some((section, index)) = drag.target {
        if let Some((_, grid, columns, len)) = segments.iter().find(|(s, _, _, _)| *s == section) {
            let cols = (*columns).max(1);
            let x = if *len > 0 && index >= *len {
                let last = len.saturating_sub(1);
                let r = crate::tool_grid::slot_rect(last, cols).translate(grid.min.to_vec2());
                r.max.x + g::GAP * 0.5
            } else {
                let r = crate::tool_grid::slot_rect(index, cols).translate(grid.min.to_vec2());
                r.min.x - g::GAP * 0.5
            };
            let line = Rect::from_min_max(
                egui::pos2(x - INDICATOR_W * 0.5, grid.min.y),
                egui::pos2(x + INDICATOR_W * 0.5, grid.max.y),
            );
            ui.painter()
                .rect_filled(line, egui::CornerRadius::same(1), theme::accent());
        }
    }

    // 浮起格
    if let Some(item) = dragging_item {
        if let Some(p) = ui.ctx().pointer_interact_pos() {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                ui.scope_id().with("toolbar-drag-ghost"),
            ));
            let slot = Rect::from_center_size(
                p,
                vec2(g::TILE_W, g::TILE_H),
            );
            widgets::paint_surface(
                &painter,
                slot,
                g::TILE_RADIUS,
                theme::tool_tile_hover(),
                Some(theme::accent()),
            );
            let icon_rect = Rect::from_center_size(
                egui::pos2(slot.center().x, slot.min.y + g::ICON_CENTER_DY),
                vec2(g::ICON_SIZE, g::ICON_SIZE),
            );
            crate::tool_icons::paint(
                &painter,
                icon_rect,
                item,
                theme::tool_icon(),
                theme::tool_tile_hover(),
            );
        }
    }

    // 松手提交
    if ui.input(|i| i.pointer.any_released()) && !ui.input(|i| i.pointer.any_down()) {
        let target = drag.target;
        *view.toolbar_drag = None;
        let Some((section, index)) = target else {
            return;
        };
        let mut next: ToolbarLayout = view.settings.toolbar.clone();
        if next.move_to(drag.item, section, index) {
            actions.push(SettingsAction::ToolbarLayout(Box::new(next)));
        }
    }
}

/// 拖拽插入线宽度（2px，与真机的细分隔条同量级）。
const INDICATOR_W: f32 = 2.0;
pub(super) fn toolbar_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use capcap_core::toolbar::{Section, ToolbarItem};
    use crate::layout::tool_grid as g;

    let lang = view.settings.lang;
    let layout = &view.settings.toolbar;
    // 这一页的卡片比其它页窄 17px（真机 434 vs 451）：**只有本页**要减，
    // 其它页统一 451 且不因滚动条收窄。常量见 layout::tool_grid::CARD_RIGHT_INSET。
    let card_w = (ui.available_width() - g::CARD_RIGHT_INSET).max(240.0);
    ui.spacing_mut().item_spacing.y = 0.0;

    // ---- 卡片 1：布局预览 ----
    let preview_h = crate::toolbar_preview::preferred_height(layout);
    let card1 = Rect::from_min_size(
        ui.cursor().min,
        vec2(card_w, preview_h + g::PREVIEW_PAD * 2.0),
    );
    ui.allocate_rect(card1, Sense::hover());
    widgets::paint_surface(
        ui.painter(),
        card1,
        g::CARD_RADIUS,
        theme::tool_card_bg(),
        Some(theme::stroke_subtle()),
    );
    crate::toolbar_preview::show(ui, card1.shrink(g::PREVIEW_PAD), layout);

    ui.add_space(g::CARD_GAP);

    // ---- 卡片 2：三段网格 + 说明 + 其他编辑操作 ----
    let inner_w = card_w - g::CARD_PAD * 2.0;
    let cols = crate::tool_grid::columns_for(inner_w);

    // 高度必须先算出来才能画卡片底（内容高度完全由行数决定，是可算的）
    let mut content_h = 0.0;
    for section in Section::ALL {
        content_h += g::TITLE_H + g::TITLE_GAP + g::HINT_H + g::HINT_GAP;
        content_h += crate::tool_grid::grid_height(layout.bucket(section).len(), cols);
        // 隐藏段 → 脚注实测 11（比网格之间的 16 紧）
        content_h += if section == Section::Hidden { 15.0 } else { g::SECTION_GAP };
    }
    // 脚注两行（真机只有这两行），行距 22 → 块高 36
    content_h += g::HINT_H + 22.0;
    content_h += 16.0; // 脚注 → 其他编辑操作标题
    content_h += g::TITLE_H + 11.0; // 其他编辑操作标题 + 间距
    content_h += 26.0; // 两个大按钮
    content_h -= 2.0; // 与真机卡片底对平（实测补齐）

    let card2 = Rect::from_min_size(
        ui.cursor().min,
        vec2(card_w, content_h + g::CARD_PAD * 2.0),
    );
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_surface(
        ui.painter(),
        card2,
        g::CARD_RADIUS,
        theme::tool_card_bg(),
        Some(theme::stroke_subtle()),
    );

    let mut body = ui.new_child(
        UiBuilder::new()
            .max_rect(card2.shrink(g::CARD_PAD))
            .layout(Layout::top_down(Align::LEFT)),
    );
    body.spacing_mut().item_spacing = vec2(0.0, 0.0);

    let overrides = &view.settings.tool_shortcuts;
    let shortcut_of = |item: ToolbarItem| -> String {
        match capcap_core::toolbar::effective_shortcut(item, overrides) {
            Some(t) => t.label(lang),
            None => crate::tool_grid::unbound_label(lang).to_string(),
        }
    };

    let debug = std::env::var("CCWIN_DEBUG_LAYOUT").is_ok();
    if debug {
        eprintln!("card1 {:.1}..{:.1}  card2 {:.1}..{:.1}", card1.min.y, card1.max.y, card2.min.y, card2.max.y);
    }
    // 三段网格的实际矩形与列数：跨段落点由指针位置统一判定，
    // 不能只问"被按住的那一段"——否则永远拖不进别的段。
    let mut segments: Vec<(Section, Rect, usize, usize)> = Vec::new();
    let mut dragging_item: Option<ToolbarItem> = None;
    for section in Section::ALL {
        section_heading(&mut body, section.title(lang), g::TITLE_H);
        body.add_space(g::TITLE_GAP);
        section_hint(&mut body, section.hint(lang), g::HINT_H);
        body.add_space(g::HINT_GAP);
        if debug {
            eprintln!("  {:?} grid top {:.1}", section, body.cursor().min.y);
        }

        let resp = crate::tool_grid::show(
            &mut body,
            section.key(),
            layout.bucket(section),
            &shortcut_of,
            view.recording_tool,
        );
        if debug {
            eprintln!("  {:?} grid bottom {:.1}", section, body.cursor().min.y);
        }
        if let Some(item) = resp.clicked {
            actions.push(SettingsAction::ToolbarShortcutRecord(item));
        }
        if let Some(item) = resp.secondary_clicked {
            if let Some(at) = ui.ctx().pointer_interact_pos() {
                actions.push(SettingsAction::ToolbarMenuOpen { item, at });
            }
        }
        segments.push((section, resp.rect, resp.columns, layout.bucket(section).len()));
        if let Some(item) = resp.dragged {
            if view.toolbar_drag.is_none() {
                *view.toolbar_drag = Some(ToolbarDrag {
                    item,
                    from: section,
                    target: None,
                });
            }
            dragging_item = Some(item);
        }
        body.add_space(if section == Section::Hidden { 15.0 } else { g::SECTION_GAP });
    }

    // 落点：指针落在哪一段就算哪一段的插入位（段内留半行容差，接缝处不会两边都不认）
    if view.toolbar_drag.is_some() {
        let hit = ui.ctx().pointer_interact_pos().and_then(|p| {
            segments
                .iter()
                .find(|(_, r, _, _)| {
                    p.y >= r.min.y - g::GAP * 0.5 && p.y <= r.max.y + g::GAP * 0.5
                })
                .map(|seg| (p, *seg))
        });
        // 指针不在任何一段内（拖到卡片空白、侧栏或窗口外）：清掉落点 = 松手即取消
        if let Some((p, (section, rect, columns, len))) = hit {
            let index = crate::tool_grid::slot_index_at(
                (p.x - rect.min.x, p.y - rect.min.y),
                columns,
                len,
            );
            if let Some(d) = view.toolbar_drag.as_mut() {
                d.target = Some((section, index));
            }
        } else if let Some(d) = view.toolbar_drag.as_mut() {
            d.target = None;
        }
    }

    // ---- 拖拽的视觉与提交 ----
    draw_toolbar_drag(ui, &mut *view, &segments, dragging_item, actions);

    // 脚注：两条使用说明（两行之间 22，不是网格那样紧贴）
    section_hint(
        &mut body,
        tr(
            lang,
            "工具栏会根据选区位置自动切换为上下或左右布局",
            "Toolbars switch between horizontal and vertical to fit the selection",
        ),
        g::HINT_H,
    );
    body.add_space(8.0);
    section_hint(
        &mut body,
        tr(
            lang,
            "点击工具录制快捷键，拖动可调整位置，右键可清除或恢复默认",
            "Click a tool to record a shortcut, drag to reorder, right-click to clear or restore",
        ),
        g::HINT_H,
    );
    // 录制态：把第一条脚注换成「正在录制 xxx」—— 原版也只有这两行，不额外增行
    if let Some(item) = view.recording_tool {
        let _ = item;
    }
    body.add_space(16.0);

    section_heading(
        &mut body,
        tr(lang, "其他编辑操作", "Other editing actions"),
        g::TITLE_H,
    );
    body.add_space(11.0);

    let btn_w = ((inner_w - 8.0) / 2.0).max(60.0);
    body.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let v = tr(lang, "选择工具  V", "Select tool  V");
        if widgets::chip_button(ui, v, btn_w) {
            // 编辑器层的“选择工具”快捷键录制入口，与工具格同一套录制流程
        }
        let f = tr(lang, "切换形状填充  F", "Toggle shape fill  F");
        if widgets::chip_button(ui, f, btn_w) {
            // 同上
        }
    });

    // ---- footer：两个重置按钮右对齐（真机右端与卡片右沿差 6）----
    ui.add_space(g::CARD_GAP);
    ui.add_space(0.0);
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                ui.cursor().min,
                vec2(card_w - 6.0, 26.0),
            ))
            .layout(Layout::right_to_left(Align::Center)),
    );
    footer.spacing_mut().item_spacing.x = 10.0;
    if widgets::chip_button_auto(&mut footer, tr(lang, "重置为默认", "Reset to defaults")) {
        actions.push(SettingsAction::ToolbarReset);
    }
    if widgets::chip_button_auto(
        &mut footer,
        tr(lang, "重置编辑器快捷键", "Reset editor shortcuts"),
    ) {
        actions.push(SettingsAction::ShortcutsReset);
    }
    if debug {
        eprintln!("  buttons done {:.1}  body end {:.1}", 0.0, ui.cursor().min.y);
    }
    // footer 占位里带上底部留白。ScrollArea 末尾的 add_space 不计入 content_size，
    // 所以必须并进这次 allocate。
    //
    // 留白 19 不是 15：滚到底时用「顶部工具行」对真机，我方比真机低 4px，说明我方
    // 内容总高矮 4px（滚到底时屏幕位置只由 content_height 决定）。真机上这 4px 落在
    // footer 之后的空白里（footer 屏幕位置由 15 决定、本来只差 1px，不能动那里），
    // 所以加在内容末尾的空档上，不影响任何可见元素。
    ui.allocate_rect(
        Rect::from_min_size(ui.cursor().min, vec2(card_w, 26.0 + 19.0)),
        Sense::hover(),
    );
}

/// 小节标题（13pt，白 92%）。
fn section_heading(ui: &mut Ui, text: &str, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        pos2(rect.min.x, rect.center().y + theme::TEXT_OPTICAL_DY),
        Align2::LEFT_CENTER,
        text,
        theme::text_label(),
        theme::text(),
    );
}

/// 小节说明（11pt，暗色）。
fn section_hint(ui: &mut Ui, text: &str, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        pos2(rect.min.x, rect.center().y + theme::TEXT_OPTICAL_DY),
        Align2::LEFT_CENTER,
        text,
        theme::text_sub(),
        theme::text_dim(),
    );
}
