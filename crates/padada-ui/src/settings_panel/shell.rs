//! 设置窗口外壳：自绘顶栏、侧栏（搜索 + 分组）、内容面板、滚动条与右键菜单。

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder};
use padada_core::i18n::tr;
use padada_core::Lang;

use crate::layout::content::{
    PANEL_BOTTOM, PANEL_PAD, PANEL_RADIUS, PANEL_RIGHT, PANEL_TOP, PANEL_X, SCROLLBAR_BOTTOM,
    SCROLLBAR_INSET, SCROLLBAR_W,
};
use crate::layout::grid;
use crate::layout::side::{
    BOTTOM as SIDE_BOTTOM, DOT_D, DOT_LEFT, DOT_STEP, GROUP_GAP_AFTER, GROUP_GAP_BEFORE,
    GROUP_LABEL_H, ICON_GLYPH, ITEM_GAP, ITEM_H, ITEM_INSET, ITEM_INSET_RIGHT, PAD as SIDE_PAD,
    QUIT_H, SEARCH_GAP, SEARCH_H, TEXT_LEFT, TOP as SIDE_TOP, W as SIDE_W,
};
use crate::nav_icons::{self, NavIcon};
use crate::theme::{self, cr};
use crate::widgets;

use super::about::about;
use super::capture::capture_tab;
use super::files::files_tab;
use super::general::general;
use super::history::history_tab;
use super::imagehost::imagehost_tab;
use super::ocr::ocr_tab;
use super::permission::permission_tab;
use super::recording::recording_tab;
use super::shortcuts::shortcuts;
use super::toolbar::toolbar_tab;
use super::translate::translate_tab;
use super::types::{SettingsAction, SettingsTab, SettingsView};

pub fn show(ui: &mut Ui, view: &mut SettingsView) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    let lang = view.settings.lang;

    ui.painter().rect_filled(full, cr(0), theme::bg_window());
    ui.painter().rect_stroke(
        full,
        cr(0),
        Stroke::new(1.0, theme::border_window()),
        StrokeKind::Inside,
    );

    titlebar(ui, full, lang, view, &mut actions);

    // Windows 下隐藏「权限」页（Q3，由平台能力位注入）。
    let permissions_visible = view.window_controls_left;
    if !permissions_visible && *view.tab == SettingsTab::Permission {
        *view.tab = SettingsTab::General;
    }

    // ---- 侧栏面板 ----
    let panel = Rect::from_min_size(
        full.min + vec2(SIDE_PAD, SIDE_TOP),
        vec2(SIDE_W, (full.height() - SIDE_TOP - SIDE_BOTTOM).max(240.0)),
    );
    ui.painter().rect_filled(panel, cr(grid::RADIUS_LG), theme::bg_sidebar());
    ui.painter().rect_stroke(
        panel,
        cr(grid::RADIUS_LG),
        Stroke::new(1.0, theme::border_panel()),
        StrokeKind::Inside,
    );

    let search_rect = Rect::from_min_size(
        panel.min + vec2(ITEM_INSET, SEARCH_GAP),
        vec2(panel.width() - ITEM_INSET - ITEM_INSET_RIGHT, SEARCH_H),
    );
    let query_id = egui::Id::unique("padada-nav-search");
    let mut query = ui
        .ctx()
        .data(|d| d.get_temp::<String>(query_id))
        .unwrap_or_default();
    widgets::search_field_at(
        ui,
        "nav-search",
        &mut query,
        search_rect,
        tr(lang, "搜索设置…", "Search settings…"),
        3.0,
    );
    ui.ctx().data_mut(|d| d.insert_temp(query_id, query.clone()));

    let exit_rect = Rect::from_min_size(
        pos2(
            panel.min.x + ITEM_INSET,
            panel.max.y - 8.0 - QUIT_H,
        ),
        vec2(panel.width() - ITEM_INSET - ITEM_INSET_RIGHT, QUIT_H),
    );
    let list_rect = Rect::from_min_max(
        pos2(panel.min.x + ITEM_INSET, search_rect.max.y + SEARCH_GAP),
        pos2(
            panel.max.x - ITEM_INSET_RIGHT,
            exit_rect.min.y - SEARCH_GAP,
        ),
    );

    let q = query.trim().to_lowercase();
    let tabs: Vec<SettingsTab> = SettingsTab::ALL
        .iter()
        .copied()
        .filter(|t| permissions_visible || *t != SettingsTab::Permission)
        .filter(|t| {
            if q.is_empty() {
                return true;
            }
            let title = t.title(lang).to_lowercase();
            title.contains(&q) || t.keywords().to_lowercase().contains(&q)
        })
        .collect();

    let nav_key = egui::Id::unique("padada-settings-nav-last-tab");
    let last_tab: Option<SettingsTab> = ui.ctx().data(|d| d.get_temp(nav_key));
    let need_reveal = last_tab != Some(*view.tab);

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(list_rect)
            .layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.spacing_mut().scroll.floating = false;
            ui.spacing_mut().scroll.bar_width = 4.0;
            ui.spacing_mut().scroll.bar_inner_margin = 0.0;
            ui.spacing_mut().scroll.bar_outer_margin = 2.0;
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                // 默认 640 高装得下；窗口缩到 560 时出现极细滚动条。
                .scroll_bar_visibility(
                    egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                )
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let mut last_group = None;
                    for tab in &tabs {
                        let group = tab.group();
                        if last_group != Some(group) {
                            // 组与组之间留 12pt（组前）+ 组标题下 4pt（组后），
                            // 比组内 2pt 的条目间隙大得多，四组一眼分明。
                            if last_group.is_some() {
                                ui.add_space(GROUP_GAP_BEFORE);
                            }
                            group_label(ui, SettingsTab::group_title(group, lang));
                            ui.add_space(GROUP_GAP_AFTER);
                            last_group = Some(group);
                        } else {
                            ui.add_space(ITEM_GAP);
                        }
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), ITEM_H),
                            Sense::click(),
                        );
                        let selected = *view.tab == *tab;
                        paint_nav_item(ui, rect, *tab, lang, selected, resp.hovered());
                        if resp.clicked() && *view.tab != *tab {
                            *view.tab = *tab;
                            // 公共 ScrollArea id 固定，egui 会沿用上一页滚动偏移；
                            // 切页回到顶部，避免新页面从半截开始、内容与标题错位。
                            *view.scroll_init = Some(0.0);
                        }
                        if selected && need_reveal {
                            resp.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                    if tabs.is_empty() {
                        ui.add_space(8.0);
                        widgets::text_ink_left(
                            ui.painter(),
                            Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 24.0)),
                            tr(lang, "没有匹配的设置", "No matching settings"),
                            theme::text_sub(),
                            theme::text_muted(),
                            f32::INFINITY,
                        );
                        ui.add_space(24.0);
                    }
                });
        },
    );
    ui.ctx().data_mut(|d| d.insert_temp(nav_key, *view.tab));

    let exit_resp = ui.interact(
        exit_rect,
        ui.scope_id().with("settings-exit"),
        Sense::click(),
    );
    paint_quit_item(ui, exit_rect, lang, exit_resp.hovered());
    if exit_resp.clicked() {
        actions.push(SettingsAction::QuitApp);
    }

    // ---- 内容区大面板 ----
    let content_panel = Rect::from_min_max(
        pos2(panel.max.x + PANEL_X, full.min.y + PANEL_TOP),
        pos2(full.max.x - PANEL_RIGHT, full.max.y - PANEL_BOTTOM),
    );
    ui.painter()
        .rect_filled(content_panel, cr(PANEL_RADIUS), theme::bg_content());
    ui.painter().rect_stroke(
        content_panel,
        cr(PANEL_RADIUS),
        Stroke::new(1.0, theme::border_panel()),
        StrokeKind::Inside,
    );

    let inner = Rect::from_min_max(
        pos2(content_panel.min.x + PANEL_PAD, content_panel.min.y + PANEL_PAD),
        pos2(content_panel.max.x - PANEL_PAD, content_panel.max.y - PANEL_PAD),
    );
    // 流式单列居中：卡片宽取 min(可用宽, 620)，超出部分左右均分。
    let card_w = grid::card_width(inner.width());
    let content = Rect::from_min_max(
        pos2(inner.center().x - card_w / 2.0, inner.min.y),
        pos2(inner.center().x + card_w / 2.0, inner.max.y),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);

    widgets::page_title(&mut child, view.tab.title(lang));
    child.add_space(crate::layout::content::TITLE_GAP);

    let sb_drag_id = egui::Id::unique("padada-scrollbar-drag");
    let sb_target: Option<f32> = ui.ctx().data(|d| d.get_temp(sb_drag_id));

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("settings-content")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false]);
    let stick_id = egui::Id::unique("settings-stick-bottom");
    let init_offset = view.scroll_init.take();
    if let Some(offset) = init_offset {
        ui.ctx().data_mut(|d| d.insert_temp(stick_id, offset > 9000.0));
    }
    let stick = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(stick_id))
        .unwrap_or(false);
    if stick {
        scroll = scroll.stick_to_bottom(true);
    } else if let Some(offset) = init_offset {
        scroll = scroll.vertical_scroll_offset(offset);
    }
    if let Some(target) = sb_target {
        scroll = scroll.vertical_scroll_offset(target);
    }
    let sc = scroll.show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 16.0);
        match *view.tab {
            SettingsTab::General => general(ui, view, &mut actions),
            SettingsTab::Shortcuts => shortcuts(ui, view, &mut actions),
            SettingsTab::Toolbar => toolbar_tab(ui, view, &mut actions),
            SettingsTab::Capture => capture_tab(ui, view, &mut actions),
            SettingsTab::Recording => recording_tab(ui, view, &mut actions),
            SettingsTab::History => history_tab(ui, view, &mut actions),
            SettingsTab::Files => files_tab(ui, view, &mut actions),
            SettingsTab::ImageHost => imagehost_tab(ui, view, &mut actions),
            SettingsTab::About => about(ui, view, &mut actions),
            SettingsTab::Permission => permission_tab(ui, view, &mut actions),
            SettingsTab::Ocr => ocr_tab(ui, view, &mut actions),
            SettingsTab::Translate => translate_tab(ui, view, &mut actions),
        }
        ui.add_space(8.0);
    });

    // 滚动条：轨道贴内容面板右侧 8pt 通道，与真实视口同高。
    let track = Rect::from_min_max(
        pos2(
            content_panel.max.x - SCROLLBAR_INSET - SCROLLBAR_W,
            sc.inner_rect.min.y,
        ),
        pos2(
            content_panel.max.x - SCROLLBAR_INSET,
            sc.inner_rect.max.y - SCROLLBAR_BOTTOM,
        ),
    );
    let cur_off = sc.state.clamped_offset().y;
    let view_h = sc.inner_rect.height();
    let sb_hot = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|p| track.contains(p));
    widgets::paint_scrollbar_state(
        ui.painter(),
        track,
        cur_off,
        sc.content_size.y,
        view_h,
        sb_hot,
    );
    if let Some(target) = widgets::scrollbar_interact(ui, track, cur_off, sc.content_size.y, view_h)
    {
        ui.ctx().data_mut(|d| d.insert_temp(sb_drag_id, target));
        ui.ctx().request_repaint();
    } else {
        ui.ctx().data_mut(|d| d.remove_temp::<f32>(sb_drag_id));
    }

    if let Some(menu) = view.toolbar_menu {
        let labels = [
            tr(lang, "录制快捷键", "Record Shortcut"),
            tr(lang, "清除快捷键", "Clear Shortcut"),
        ];
        match crate::context_menu::show(
            ui.ctx(),
            ui.scope_id().with("toolbar-context-menu"),
            menu.at,
            &labels,
            full,
        ) {
            crate::context_menu::Outcome::Chosen(0) => {
                actions.push(SettingsAction::ToolbarShortcutRecord(menu.item));
            }
            crate::context_menu::Outcome::Chosen(1) => {
                actions.push(SettingsAction::ToolbarShortcutClear(menu.item));
            }
            crate::context_menu::Outcome::Dismissed => {
                actions.push(SettingsAction::ToolbarMenuClose);
            }
            crate::context_menu::Outcome::Open | crate::context_menu::Outcome::Chosen(_) => {}
        }
    }

    actions
}

// ---------------------------------------------------------------------------
// 顶栏
// ---------------------------------------------------------------------------

fn titlebar(
    ui: &mut Ui,
    full: Rect,
    lang: Lang,
    view: &SettingsView<'_>,
    actions: &mut Vec<SettingsAction>,
) {
    let bar = Rect::from_min_size(full.min, vec2(full.width(), SIDE_TOP));
    ui.painter().rect_filled(bar, cr(0), theme::bg_titlebar());
    ui.painter().line_segment(
        [pos2(bar.min.x, bar.max.y), pos2(bar.max.x, bar.max.y)],
        Stroke::new(1.0, theme::border_divider()),
    );

    // 品牌图标 + 产品名
    let icon = Rect::from_min_size(pos2(bar.min.x + 16.0, bar.center().y - 9.0), vec2(18.0, 18.0));
    widgets::paint_app_icon(ui.painter(), icon);
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(icon.max.x + 8.0, bar.min.y),
            pos2(bar.max.x - 120.0, bar.max.y),
        ),
        padada_core::brand::display(lang),
        theme::text_body_medium(),
        theme::text_primary(),
        f32::INFINITY,
    );

    if view.window_controls_left {
        mac_traffic_lights(ui, bar, actions);
    } else {
        windows_controls(ui, bar, actions);
    }

    // 空白顶栏区域可拖动窗口；控件矩形已经先注册，指针命中不会落到这里。
    let drag_rect = if view.window_controls_left {
        Rect::from_min_max(pos2(bar.min.x + 90.0, bar.min.y), bar.max)
    } else {
        Rect::from_min_max(bar.min, pos2(bar.max.x - 96.0, bar.max.y))
    };
    let drag = ui.interact(
        drag_rect,
        ui.scope_id().with("settings-drag"),
        Sense::drag(),
    );
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Windows：右上角最小化 + 关闭（40×28），关闭悬停变危险红。
fn windows_controls(ui: &mut Ui, bar: Rect, actions: &mut Vec<SettingsAction>) {
    let close = Rect::from_min_size(
        pos2(bar.max.x - 12.0 - 40.0, bar.center().y - 14.0),
        vec2(40.0, 28.0),
    );
    let min = Rect::from_min_size(pos2(close.min.x - 4.0 - 40.0, close.min.y), vec2(40.0, 28.0));
    let p = ui.painter();

    let min_resp = ui
        .interact(min, ui.scope_id().with("settings-min"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if min_resp.hovered() {
        p.rect_filled(min, cr(6), theme::control_hover());
    }
    p.line_segment(
        [
            pos2(min.center().x - 6.0, min.center().y),
            pos2(min.center().x + 6.0, min.center().y),
        ],
        Stroke::new(1.4, theme::text_primary()),
    );
    if min_resp.clicked() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    let close_resp = ui
        .interact(close, ui.scope_id().with("settings-close"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if close_resp.hovered() {
        p.rect_filled(close, cr(6), theme::danger_solid());
    }
    let ink = if close_resp.hovered() {
        theme::text_on_accent()
    } else {
        theme::text_primary()
    };
    let c = close.center();
    let a = 5.0;
    p.line_segment(
        [pos2(c.x - a, c.y - a), pos2(c.x + a, c.y + a)],
        Stroke::new(1.5, ink),
    );
    p.line_segment(
        [pos2(c.x - a, c.y + a), pos2(c.x + a, c.y - a)],
        Stroke::new(1.5, ink),
    );
    if close_resp.clicked() {
        actions.push(SettingsAction::Close);
    }
}

/// macOS：左上角红/黄/绿三圆点，全部可点击（关闭 / 最小化 / 缩放）。
fn mac_traffic_lights(ui: &mut Ui, bar: Rect, actions: &mut Vec<SettingsAction>) {
    let r = DOT_D / 2.0;
    let cy = bar.center().y;
    let colors = [
        theme::traffic_close(),
        theme::warning_fg(),
        theme::success_fg(),
    ];
    for (i, color) in colors.into_iter().enumerate() {
        let cx = bar.min.x + DOT_LEFT + r + i as f32 * DOT_STEP;
        let hit = Rect::from_center_size(pos2(cx, cy), vec2(20.0, 20.0));
        let resp = ui
            .interact(hit, ui.scope_id().with(("traffic", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().circle_filled(pos2(cx, cy), r, color);
        if resp.clicked() {
            match i {
                0 => actions.push(SettingsAction::Close),
                1 => ui
                    .ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                _ => {
                    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 侧栏
// ---------------------------------------------------------------------------

fn group_label(ui: &mut Ui, title: &str) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), GROUP_LABEL_H), Sense::hover());
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + 10.0, rect.min.y), rect.max),
        title,
        theme::text_caption(),
        theme::text_muted(),
        f32::INFINITY,
    );
}

fn paint_nav_item(
    ui: &Ui,
    rect: Rect,
    tab: SettingsTab,
    lang: Lang,
    selected: bool,
    hovered: bool,
) {
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, cr(grid::RADIUS_SM), theme::accent_subtle());
    } else if hovered {
        p.rect_filled(rect, cr(grid::RADIUS_SM), theme::tile_hover());
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.min.x + 10.0 + ICON_GLYPH / 2.0, rect.center().y),
        vec2(ICON_GLYPH, ICON_GLYPH),
    );
    let fg = if selected {
        theme::accent()
    } else {
        theme::text_secondary()
    };
    nav_icons::paint(p, tab.icon(), icon_rect, fg);
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT - 10.0, rect.min.y),
            pos2(rect.max.x, rect.max.y),
        ),
        tab.title(lang),
        theme::text_body_medium(),
        fg,
        f32::INFINITY,
    );
}

fn paint_quit_item(ui: &Ui, rect: Rect, lang: Lang, hovered: bool) {
    let p = ui.painter();
    if hovered {
        p.rect_filled(rect, cr(grid::RADIUS_SM), theme::tile_hover());
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.min.x + 10.0 + ICON_GLYPH / 2.0, rect.center().y),
        vec2(ICON_GLYPH, ICON_GLYPH),
    );
    nav_icons::paint(p, NavIcon::Quit, icon_rect, theme::danger_fg());
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT - 10.0, rect.min.y),
            pos2(rect.max.x, rect.max.y),
        ),
        tr(lang, "退出应用", "Quit"),
        theme::text_body_medium(),
        theme::danger_fg(),
        f32::INFINITY,
    );
}
