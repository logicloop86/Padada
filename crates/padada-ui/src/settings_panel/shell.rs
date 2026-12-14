//! 设置窗口外壳：自绘轻量标题栏、通高侧栏（弱化图标 + 蓝色渐变选中胶囊）、
//! 单层内容表面、滚动条与右键菜单。

use egui::{pos2, vec2, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder};
use padada_core::i18n::tr;
use padada_core::Lang;

use crate::layout::content::{
    PAGE_BOTTOM, PAGE_PAD, PAGE_TOP, SCROLLBAR_BOTTOM, SCROLLBAR_INSET, SCROLLBAR_W, SECTION_GAP,
    SURFACE_LEFT, SURFACE_TOP, TITLE_GAP,
};
use crate::layout::grid;
use crate::layout::side::{
    DOT_D, DOT_LEFT, DOT_STEP, GROUP_GAP_AFTER, GROUP_GAP_BEFORE, GROUP_LABEL_H, ICON_CHIP,
    ICON_GLYPH, ITEM_GAP, ITEM_H, ITEM_INSET, ITEM_INSET_RIGHT, LIST_TOP, QUIT_H,
    SEARCH_GAP, SEARCH_H, TEXT_LEFT, W as SIDE_W,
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

    // 仅调试：组件总览（`--components`）。隐藏侧栏，给控件留出整幅宽度。
    if view.gallery {
        let content = Rect::from_min_max(
            pos2(0.0, SURFACE_TOP),
            pos2(full.max.x, full.max.y),
        );
        ui.painter().rect_filled(content, cr(0), theme::bg_content());
        let inner = content.shrink2(vec2(24.0, 16.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::LEFT)),
        );
        child.spacing_mut().item_spacing = vec2(0.0, 18.0);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("padada-gallery")
            .auto_shrink([false, false]);
        if let Some(offset) = view.scroll_init.take() {
            if std::env::var_os("PADADA_DEBUG_GALLERY").is_some() {
                eprintln!("[gallery] init offset {offset}");
            }
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let out = scroll.show(&mut child, |ui| {
            crate::gallery::show(ui, lang, view.gallery_page);
            ui.add_space(24.0);
        });
        if std::env::var_os("PADADA_DEBUG_GALLERY").is_some() {
            eprintln!(
                "[gallery] content={} view={}",
                out.content_size.y,
                out.inner_rect.height()
            );
        }
        return actions;
    }

    // Windows 下隐藏「权限」页（Q3，由平台能力位注入）。
    let permissions_visible = view.window_controls_left;
    if !permissions_visible && *view.tab == SettingsTab::Permission {
        *view.tab = SettingsTab::General;
    }

    // ---- 通高侧栏（贴窗口左边，顶栏之下）----
    let sidebar = Rect::from_min_max(
        pos2(0.0, SURFACE_TOP),
        pos2(SIDE_W, full.max.y),
    );
    ui.painter().rect_filled(sidebar, cr(0), theme::bg_sidebar());
    ui.painter().line_segment(
        [pos2(sidebar.max.x, sidebar.min.y), pos2(sidebar.max.x, sidebar.max.y)],
        Stroke::new(1.0, theme::border_panel()),
    );

    let search_rect = Rect::from_min_size(
        pos2(sidebar.min.x + ITEM_INSET, sidebar.min.y + LIST_TOP),
        vec2(SIDE_W - ITEM_INSET - ITEM_INSET_RIGHT, SEARCH_H),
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
        0.0,
    );
    ui.ctx().data_mut(|d| d.insert_temp(query_id, query.clone()));

    let exit_rect = Rect::from_min_size(
        pos2(sidebar.min.x + ITEM_INSET, full.max.y - 12.0 - QUIT_H),
        vec2(SIDE_W - ITEM_INSET - ITEM_INSET_RIGHT, QUIT_H),
    );
    let list_rect = Rect::from_min_max(
        pos2(sidebar.min.x + ITEM_INSET, search_rect.max.y + SEARCH_GAP),
        pos2(sidebar.max.x - ITEM_INSET_RIGHT, exit_rect.min.y - SEARCH_GAP),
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
            ui.spacing_mut().scroll.bar_outer_margin = 1.0;
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                // 侧栏不做系统灰条：留白与分组已经足够，滚轮照常可用。
                .scroll_bar_visibility(
                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                )
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let mut last_group = None;
                    for tab in &tabs {
                        let group = tab.group();
                        if last_group != Some(group) {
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

    // ---- 内容区：一整块单层表面 ----
    let content = Rect::from_min_max(
        pos2(SURFACE_LEFT, SURFACE_TOP),
        pos2(full.max.x, full.max.y),
    );
    ui.painter().rect_filled(content, cr(0), theme::bg_content());

    let inner = Rect::from_min_max(
        pos2(content.min.x + PAGE_PAD, content.min.y + PAGE_TOP),
        pos2(content.max.x - PAGE_PAD, content.max.y - PAGE_BOTTOM),
    );
    // 流式单列：宽度取 min(可用宽, 620)，超出部分左右均分。
    let card_w = grid::card_width(inner.width());
    let page_x = inner.center().x - card_w / 2.0;
    let page = Rect::from_min_max(
        pos2(page_x, inner.min.y),
        pos2(page_x + card_w, inner.max.y),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(page)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);

    widgets::page_title(&mut child, view.tab.title(lang));
    child.add_space(TITLE_GAP);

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
        ui.spacing_mut().item_spacing = vec2(0.0, SECTION_GAP);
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

    // 滚动条：贴内容表面右侧，与真实视口同高。
    let track = Rect::from_min_max(
        pos2(
            content.max.x - SCROLLBAR_INSET - SCROLLBAR_W,
            sc.inner_rect.min.y,
        ),
        pos2(
            content.max.x - SCROLLBAR_INSET,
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
    let bar = Rect::from_min_size(full.min, vec2(full.width(), SURFACE_TOP));
    ui.painter().rect_filled(bar, cr(0), theme::bg_titlebar());
    ui.painter().line_segment(
        [pos2(bar.min.x, bar.max.y - 0.5), pos2(bar.max.x, bar.max.y - 0.5)],
        Stroke::new(1.0, theme::border_divider()),
    );

    if view.window_controls_left {
        mac_traffic_lights(ui, bar, actions);
    }

    // 品牌图标 + 产品名（macOS 时让开左侧红绿灯）
    let brand_x = if view.window_controls_left {
        DOT_LEFT + DOT_D + DOT_STEP * 2.0 + 14.0
    } else {
        16.0
    };
    let icon = Rect::from_min_size(pos2(bar.min.x + brand_x, bar.center().y - 9.0), vec2(18.0, 18.0));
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

    if !view.window_controls_left {
        windows_controls(ui, bar, actions);
    }

    // 空白顶栏区域可拖动窗口；控件矩形已经先注册，指针命中不会落到这里。
    let drag_rect = if view.window_controls_left {
        Rect::from_min_max(pos2(bar.min.x + brand_x + 100.0, bar.min.y), bar.max)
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

/// Windows：右上角轻量线性最小化 + 关闭（36×26），关闭悬停变危险红。
fn windows_controls(ui: &mut Ui, bar: Rect, actions: &mut Vec<SettingsAction>) {
    use crate::layout::side::{
        TITLE_CLOSE_H, TITLE_CLOSE_INSET_R, TITLE_CLOSE_RADIUS, TITLE_CLOSE_W,
    };
    let close = Rect::from_min_size(
        pos2(
            bar.max.x - TITLE_CLOSE_INSET_R - TITLE_CLOSE_W,
            bar.center().y - TITLE_CLOSE_H / 2.0,
        ),
        vec2(TITLE_CLOSE_W, TITLE_CLOSE_H),
    );
    let min = Rect::from_min_size(
        pos2(close.min.x - 4.0 - TITLE_CLOSE_W, close.min.y),
        vec2(TITLE_CLOSE_W, TITLE_CLOSE_H),
    );
    let p = ui.painter();

    let min_resp = ui
        .interact(min, ui.scope_id().with("settings-min"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if min_resp.hovered() {
        p.rect_filled(min, cr(TITLE_CLOSE_RADIUS), theme::tile_hover());
    }
    p.line_segment(
        [
            pos2(min.center().x - 6.0, min.center().y),
            pos2(min.center().x + 6.0, min.center().y),
        ],
        Stroke::new(1.2, theme::text_secondary()),
    );
    if min_resp.clicked() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    let close_resp = ui
        .interact(close, ui.scope_id().with("settings-close"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if close_resp.hovered() {
        p.rect_filled(close, cr(TITLE_CLOSE_RADIUS), theme::danger_solid());
    }
    let ink = if close_resp.hovered() {
        theme::text_on_accent()
    } else {
        theme::text_secondary()
    };
    let c = close.center();
    let a = 5.0;
    p.line_segment(
        [pos2(c.x - a, c.y - a), pos2(c.x + a, c.y + a)],
        Stroke::new(1.4, ink),
    );
    p.line_segment(
        [pos2(c.x - a, c.y + a), pos2(c.x + a, c.y - a)],
        Stroke::new(1.4, ink),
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
        Rect::from_min_max(pos2(rect.min.x + ITEM_INSET, rect.min.y), rect.max),
        title,
        theme::text_sub(),
        theme::text_muted(),
        f32::INFINITY,
    );
}

/// 弱化图标 + 蓝色渐变选中胶囊。
///
/// 选中态是整行渐变胶囊（#4B8CF5 → #3172E8）+ 白色图标/文字 + 半透明白底衬；
/// 未选中态只有 22×22 的极淡底衬，图标保留各页柔和彩色（CapCap 基因）。
fn paint_nav_item(
    ui: &Ui,
    rect: Rect,
    tab: SettingsTab,
    lang: Lang,
    selected: bool,
    hovered: bool,
) {
    let p = ui.painter();
    let radius = grid::RADIUS_NAV;
    if selected {
        widgets::paint_vertical_gradient(
            p,
            rect,
            theme::nav_active_top(),
            theme::nav_active_bottom(),
        );
        widgets::paint_corner_arcs(p, rect, radius as f32, theme::bg_sidebar());
    } else if hovered {
        p.rect_filled(rect, cr(radius), theme::tile_hover());
    }

    let icon_rect = Rect::from_center_size(
        pos2(rect.min.x + ITEM_INSET + ICON_CHIP / 2.0, rect.center().y),
        vec2(ICON_GLYPH, ICON_GLYPH),
    );
    // 22×22 底衬只作为"弱化"的一层极淡方框。
    let chip = Rect::from_center_size(icon_rect.center(), vec2(ICON_CHIP, ICON_CHIP));
    if selected {
        p.rect_filled(chip, cr(crate::layout::side::ICON_CHIP_RADIUS), theme::nav_icon_chip_active());
    } else {
        p.rect_filled(chip, cr(crate::layout::side::ICON_CHIP_RADIUS), theme::nav_icon_chip());
    }
    let fg = if selected {
        theme::text_on_accent()
    } else {
        tab.icon().tint()
    };
    nav_icons::paint(p, tab.icon(), icon_rect, fg);
    let text_fg = if selected {
        theme::text_on_accent()
    } else {
        theme::text_primary()
    };
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT, rect.min.y),
            pos2(rect.max.x - 6.0, rect.max.y),
        ),
        tab.title(lang),
        theme::text_body_medium(),
        text_fg,
        f32::INFINITY,
    );
}

fn paint_quit_item(ui: &Ui, rect: Rect, lang: Lang, hovered: bool) {
    let p = ui.painter();
    if hovered {
        p.rect_filled(rect, cr(grid::RADIUS_NAV), theme::tile_hover());
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.min.x + ITEM_INSET + ICON_CHIP / 2.0, rect.center().y),
        vec2(ICON_GLYPH, ICON_GLYPH),
    );
    let chip = Rect::from_center_size(icon_rect.center(), vec2(ICON_CHIP, ICON_CHIP));
    p.rect_filled(chip, cr(crate::layout::side::ICON_CHIP_RADIUS), theme::nav_icon_chip());
    nav_icons::paint(p, NavIcon::Quit, icon_rect, theme::danger_fg());
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT, rect.min.y),
            pos2(rect.max.x - 6.0, rect.max.y),
        ),
        tr(lang, "退出应用", "Quit"),
        theme::text_body_medium(),
        theme::danger_fg(),
        f32::INFINITY,
    );
}
