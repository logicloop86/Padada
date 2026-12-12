//! 设置窗口外壳：自绘窗口、侧栏、内容面板、滚动条与右键菜单。

use egui::{
    pos2, vec2, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder,
};
use padada_core::i18n::tr;
use padada_core::Lang;

use crate::layout::content::{
    BOTTOM as CONTENT_BOTTOM, PANEL_BOTTOM, PANEL_PAD, PANEL_RADIUS, PANEL_RIGHT, PANEL_TOP,
    PANEL_X, SCROLLBAR_BOTTOM, SCROLLBAR_INSET, SCROLLBAR_W,
};
use crate::layout::side::{
    BOTTOM as SIDE_BOTTOM, GROUP_GAP, ICON_DY, ICON_LEFT, ITEM_GAP, ITEM_H, ITEM_INSET,
    ITEM_INSET_RIGHT, PAD as SIDE_PAD, QUIT_CENTER_Y, TEXT_LEFT, TOP as SIDE_TOP, W as SIDE_W,
};
use crate::layout::WINDOW_RADIUS;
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

    // 整窗不透明、四角不挖空。以前靠透明窗口做圆角，在 Windows 上
    // 分层合成会让拖动和点击发黏，所以外壳改成铺满矩形。
    ui.painter().rect_filled(full, cr(0), theme::window_bg());
    ui.painter().rect_stroke(
        full,
        cr(0),
        Stroke::new(1.0, theme::stroke_subtle()),
        StrokeKind::Inside,
    );

    // 无系统标题栏：38pt 可拖拽顶栏，左边是产品名，右边是关闭。
    let bar = Rect::from_min_size(full.min, vec2(full.width(), SIDE_TOP));
    // 顶栏底色比窗口底暗一档（真机 (31,38,51) vs (35,43,56)）：没有这层，
    // 侧栏和顶栏会糊成一整块，看着"没有标题栏"。
    let bar_in = bar.shrink(1.0);
    widgets::paint_horizontal_gradient(
        ui.painter(),
        bar_in,
        theme::titlebar_bg(),
        theme::titlebar_bg_right(),
    );
    widgets::paint_corner_arcs(
        ui.painter(),
        bar_in,
        WINDOW_RADIUS as f32,
        theme::window_bg(),
    );
    // 关闭钮的矩形先算出来，拖拽区把它挖掉。
    // 否则两个 Sense 区域重叠，按下时谁先拿到指针取决于 egui 的注册顺序，
    // 表现为「偶尔点关闭变成了拖窗口」。
    let close_rect = (!view.window_controls_left).then(|| close_button_rect(full));
    let drag_rect = match close_rect {
        Some(r) => Rect::from_min_max(bar.min, pos2(r.left(), bar.max.y)),
        None => bar,
    };
    let drag = ui.interact(
        drag_rect,
        ui.scope_id().with("settings-drag"),
        Sense::drag(),
    );
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    // 窗口控制按钮按平台摆放：macOS 左上角三个圆点（关闭为红），
    // Windows 右上角一枚关闭钮（悬停变红）。见 `platform::window_controls_on_left`。
    // 产品名画在控件让出来的那一侧。
    if view.window_controls_left {
        paint_title_pill(ui, full);
    } else if let Some(rect) = close_rect {
        if paint_close_button(ui, rect) {
            actions.push(SettingsAction::Close);
        }
    }
    paint_title_name(ui, full, lang, view.window_controls_left);

    // ---- 侧栏面板 ----
    let panel = Rect::from_min_size(
        full.min + vec2(SIDE_PAD, SIDE_TOP),
        vec2(SIDE_W, (full.height() - SIDE_TOP - SIDE_BOTTOM).max(240.0)),
    );
    // 侧栏底是真机 vibrancy 材质的近似：**纵向渐变**（上 (41,56,78) → 下 (35,49,69)）。
    // egui 没有"圆角渐变矩形"，所以先铺直角渐变，再用窗口底色把四个角削圆
    // —— 与侧栏图标底衬用的是同一套办法（`paint_vertical_gradient` + `paint_corner_arcs`）。
    widgets::paint_vertical_gradient(
        ui.painter(),
        panel,
        theme::panel_side_top(),
        theme::panel_side_bottom(),
    );
    widgets::paint_corner_arcs(ui.painter(), panel, 14.0, theme::window_bg());

    // 侧栏与 原版 一致列 12 项，一屏放不下：能滚，选中项会自动露出来。
    // 列表底边必须停在「退出应用」上沿：否则后面几项会滚到退出按钮底下，
    // 文字互相压住（这是上次改坏的地方——看着像"文字只显示半截"）。
    let list_rect = Rect::from_min_max(
        panel.min + vec2(ITEM_INSET, crate::layout::side::LIST_TOP),
        pos2(
            panel.max.x - ITEM_INSET_RIGHT,
            crate::layout::nav_list_bottom(),
        ),
    );
    // 选中的 tab 若不在可见区，列表要滚过去——否则 `--tab=permission` 打开时
    // 高亮的「权限」压根看不见，只有标题变了（真机是滑过去露出来的）。
    // 只在 tab 变化的那一帧滚，用户手动滚列表不会被拽回去。
    // 用**全局固定 id**，不要从 `ui.scope_id()` 派生：侧栏一旦被包进别的 scope，
    // 派生 id 就会跟着变，`last_tab` 读到 None，同样退化成"每帧 reveal"。
    let nav_scan_key = egui::Id::unique("padada-settings-nav-last-tab");
    // **类型必须对齐**：下面 `insert_temp` 存的是 `Option<usize>`，这里读也必须是
    // `Option<usize>`。之前写成 `let last: Option<usize> = get_temp(..)`，等于向
    // 类型表要 `usize`，而存进去的是 `Option<usize>`，取不到就永远返回 None ——
    // 于是每一帧都判定成"换了 tab"，每帧都 `scroll_to_me`。
    // 表现：左侧菜单鼠标滚轮一滚，下一帧立刻被拽回选中项，一直在跳。
    let last_tab: Option<Option<usize>> = ui.ctx().data(|d| d.get_temp(nav_scan_key));
    let cur_tab = SettingsTab::ALL.iter().position(|t| *t == *view.tab);
    let need_reveal = last_tab.flatten() != cur_tab;

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(list_rect)
            .layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                // 原版 的菜单本身没有可见滚动条（12 项靠滚轮/自动露出）；
                // 不显式隐藏会跟着全局"常显滚动条"露出一条竖条。
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, tab) in SettingsTab::ALL.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(if tab.starts_group() {
                                GROUP_GAP
                            } else {
                                ITEM_GAP
                            });
                        }
                        // 原版每组之间有一条 1px 淡线：缺了它，三组会连成一片。
                        if i > 0 && tab.starts_group() {
                            let y = ui.cursor().top() - GROUP_GAP / 2.0
                                + crate::layout::side::NAV_SEP_DY;
                            widgets::paint_nav_sep(
                                ui.painter(),
                                ui.max_rect().min.x,
                                ui.max_rect().max.x,
                                y,
                            );
                        }
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), ITEM_H),
                            Sense::click(),
                        );
                        let selected = *view.tab == *tab;
                        paint_nav_item(ui, rect, *tab, lang, selected, resp.hovered());
                        if resp.clicked() {
                            *view.tab = *tab;
                        }
                        if selected && need_reveal {
                            // 只有**首屏装不下**的项才滚（纯算术，别用 clip_rect 判断：
                            // ScrollArea 内的 clip 在 allocate 那一帧还没更新，会误判成
                            // "看不见"，于是打开「录制」这种第 5 项时列表也被拽走，
                            // 侧栏首项从「通用」变成「录制」——整窗对比一眼就不一样。
                            let visible =
                                (list_rect.height() / (ITEM_H + ITEM_GAP)).floor() as usize;
                            if i + 1 > visible {
                                // **最小位移**：只把项送到列表**底边**就停，不顶到列表最上面。
                                // 真机点第 11 项「权限」时，权限落在 y≈380、贴着列表底沿
                                // （最后一项「关于」甚至被底边裁掉半截）。顶到最上面会让整列
                                // 一次跳 8 个项高——这就是"左边菜单一直在跳"的观感来源。
                                resp.scroll_to_me(Some(egui::Align::Max));
                            }
                        }
                    }
                });
        },
    );

    ui.ctx().data_mut(|d| d.insert_temp(nav_scan_key, cur_tab));

    // 底部固定的「退出应用」：钉在窗口底部（实测文字中线 y=512），
    // 而不是钉在侧栏面板内——原版这一行压在面板圆角下沿上。
    let exit_rect = Rect::from_min_size(
        pos2(panel.min.x + ITEM_INSET, QUIT_CENTER_Y - ITEM_H / 2.0),
        vec2(panel.width() - ITEM_INSET - ITEM_INSET_RIGHT, ITEM_H),
    );
    let exit_resp = ui.interact(
        exit_rect,
        ui.scope_id().with("settings-exit"),
        Sense::click(),
    );
    paint_quit_item(ui, exit_rect, lang, exit_resp.hovered());
    if exit_resp.clicked() {
        // 正常软件语义：侧栏「退出应用」= 结束进程；右上关闭钮才是隐藏到托盘。
        actions.push(SettingsAction::QuitApp);
    }

    // ---- 内容区大面板 ----
    // 原版右侧是**一整块圆角面板**（x 265→746，y 57→545），页面标题和所有卡片
    // 都画在它里面；只画标题+卡片、不给这块底，右侧会显得"散在窗口上"。
    let content_panel = Rect::from_min_max(
        pos2(panel.max.x + PANEL_X, full.min.y + PANEL_TOP),
        pos2(full.max.x - PANEL_RIGHT, full.max.y - PANEL_BOTTOM),
    );
    ui.painter()
        .rect_filled(content_panel, cr(PANEL_RADIUS), theme::content_panel());
    ui.painter().rect_stroke(
        content_panel,
        cr(PANEL_RADIUS),
        Stroke::new(1.0, theme::stroke_subtle()),
        StrokeKind::Inside,
    );

    // 真机滚动条是 AppKit 的 **overlay scroller**：浮在内容上、**不占位**。
    // 实测八页（通用/快捷键/工具栏/截图与贴图/录制/历史记录/文件与输出/图床）
    // 卡片外沿由 grid::card_width 统一（Step 1 后实测右沿 724），滚动页也不单独收窄。
    // 早先用"上一帧是否出现滚动条"去收窄内容区 17px，结果所有长页面的卡片
    // 都比真机窄 —— 这就是"右边大方框尺寸对不上"的根因，已彻底删除。
    let reserved = 0.0_f32;

    // 标题与卡片贴在面板内边距里（原版标题 x=272，面板左 265）。
    let content = Rect::from_min_max(
        pos2(content_panel.min.x + PANEL_PAD, full.min.y + 59.0),
        pos2(
            content_panel.max.x - PANEL_PAD - reserved,
            full.max.y - CONTENT_BOTTOM,
        ),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);

    widgets::page_title(&mut child, view.tab.title(lang));
    child.add_space(crate::layout::content::TITLE_GAP);

    // 滚动条拖拽产生的目标偏移（上一帧按下时算出，下一帧生效）。
    // ScrollArea 的 `State.offset` 在 egui 0.37 里是私有字段，不能直接改，
    // 只能用构建器每帧喂一个值，所以必须先把目标存在 ctx 里。
    let sb_drag_id = egui::Id::unique("padada-scrollbar-drag");
    let sb_target: Option<f32> = ui.ctx().data(|d| d.get_temp(sb_drag_id));

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("settings-content")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false]);
    // `--scroll=9999` 的含义是「滚到底」。首帧内容高度还没算出来，直接给 offset
    // 会被夹到 0；而且 `scroll_init` 只用一次，所以要把"贴底"记在 ctx 里逐帧生效。
    let stick_id = egui::Id::unique("settings-stick-bottom");
    // 只 take 一次：早先这里 take 过一次、下面又 take，第二次永远是 None，
    // 结果 `--scroll=<px>` 完全不生效（只有贴底那条分支还能跑）。
    let init_offset = view.scroll_init.take();
    if let Some(offset) = init_offset {
        ui.ctx()
            .data_mut(|d| d.insert_temp(stick_id, offset > 9000.0));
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
        // 拖拽期间的偏移由指针位置决定，直接接管；松手后由 `scrollbar_interact`
        // 返回 None，这里就不再喂值，滚动区回归自己的滚轮/惯性逻辑。
        scroll = scroll.vertical_scroll_offset(target);
    }
    let sc = scroll.show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 12.0);
        match *view.tab {
            SettingsTab::General => general(ui, view, &mut actions),
            SettingsTab::Shortcuts => shortcuts(ui, view, &mut actions),
            SettingsTab::Toolbar => toolbar_tab(ui, view, &mut actions),
            SettingsTab::Capture => capture_tab(ui, view, &mut actions),
            SettingsTab::Recording => recording_tab(ui, view, &mut actions),
            SettingsTab::History => history_tab(ui, view, &mut actions),
            SettingsTab::Files => files_tab(ui, view, &mut actions),
            SettingsTab::ImageHost => imagehost_tab(ui, view, &mut actions),
            SettingsTab::About => about(ui, view),
            SettingsTab::Permission => permission_tab(ui, view, &mut actions),
            SettingsTab::Ocr => ocr_tab(ui, view, &mut actions),
            SettingsTab::Translate => translate_tab(ui, view, &mut actions),
        }
        // 滚动内容底部内边距：真机滚到底时最后一张卡底距视口底 14px
        // （卡3 底 523、视口底 537）。不写死在各页，统一放这里。
        ui.add_space(crate::layout::content::SCROLL_PAD_BOTTOM);
    });

    // 滚动条：纵向与**滚动视口**完全重合（track 顶 93、底 536），
    // 横向贴面板右描边内 3px（条 x 732..742）；需要滚动时**常显**（真机就是常显），
    // 但**不占位**。绘制一律走 widgets::paint_scrollbar。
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
    // 滑块高度按**真实视口高**算；track 底边还收了 SCROLLBAR_BOTTOM，不能拿它当 view_h。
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
    // 命中区与绘制共用 `scrollbar_thumb` 的几何：画在哪就能在哪按下去。
    if let Some(target) = widgets::scrollbar_interact(ui, track, cur_off, sc.content_size.y, view_h)
    {
        ui.ctx().data_mut(|d| d.insert_temp(sb_drag_id, target));
        ui.ctx().request_repaint();
    } else {
        ui.ctx().data_mut(|d| d.remove_temp::<f32>(sb_drag_id));
    }

    // 右键菜单必须画在最后（Foreground 层），否则会被滚动区与卡片压住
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

/// 顶栏产品名。macOS 圆点在左侧，名字从圆点右侧起；Windows 名字贴左。
fn paint_title_name(ui: &Ui, full: Rect, lang: Lang, controls_left: bool) {
    use crate::layout::side as sl;
    let left = if controls_left {
        full.min.x + sl::DOT_LEFT + sl::DOT_D + 2.0 * sl::DOT_STEP + sl::TITLE_TEXT_GAP
    } else {
        full.min.x + sl::TITLE_TEXT_X
    };
    let right = full.max.x - sl::TITLE_CLOSE_INSET_R - sl::TITLE_CLOSE_W - sl::TITLE_TEXT_GAP;
    let name_rect = Rect::from_min_max(pos2(left, full.min.y), pos2(right, full.min.y + sl::TOP));
    widgets::text_ink_left(
        ui.painter(),
        name_rect,
        padada_core::brand::display(lang),
        theme::title_font(theme::size::BODY),
        theme::text(),
        name_rect.width(),
    );
}

/// 顶栏左上角的小控件：macOS 三个窗口圆点。设置窗不能最小化、不能缩放，
/// 后两点是禁用灰，只有关闭是红的。
fn paint_title_pill(ui: &Ui, full: Rect) {
    use crate::layout::side as sl;
    let p = ui.painter();
    let r = sl::DOT_D / 2.0;
    let cy = full.top() + sl::DOT_TOP + r;
    let colors = [
        theme::traffic_close(),
        theme::traffic_idle(),
        theme::traffic_idle(),
    ];
    for (i, col) in colors.into_iter().enumerate() {
        let cx = full.left() + sl::DOT_LEFT + r + i as f32 * sl::DOT_STEP;
        p.circle_filled(pos2(cx, cy), r, col);
    }
}

/// Windows 关闭钮的矩形。拖拽区与绘制共用这一份几何，避免重复算式。
fn close_button_rect(full: Rect) -> Rect {
    use crate::layout::side as sl;
    Rect::from_min_size(
        pos2(
            full.right() - sl::TITLE_CLOSE_INSET_R - sl::TITLE_CLOSE_W,
            full.top() + (sl::TOP - sl::TITLE_CLOSE_H) / 2.0,
        ),
        vec2(sl::TITLE_CLOSE_W, sl::TITLE_CLOSE_H),
    )
}

/// Windows 习惯：标题栏右上角的关闭钮，悬停变红底白 ×；点击 = 关闭设置窗口。
fn paint_close_button(ui: &Ui, rect: Rect) -> bool {
    use crate::layout::side as sl;
    let resp = ui.interact(rect, ui.scope_id().with("settings-close"), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, cr(sl::TITLE_CLOSE_RADIUS), theme::traffic_close());
    }
    // 常态用正文色而不是次级灰：深色顶栏上灰 × 几乎看不见，
    // 用户会以为「右上角没有关闭按钮」。
    let ink = if resp.hovered() {
        theme::text_on_accent()
    } else {
        theme::text_primary()
    };
    let c = rect.center();
    let a = sl::TITLE_CLOSE_ARM;
    let stroke = Stroke::new(1.5, ink);
    p.line_segment([pos2(c.x - a, c.y - a), pos2(c.x + a, c.y + a)], stroke);
    p.line_segment([pos2(c.x - a, c.y + a), pos2(c.x + a, c.y - a)], stroke);
    resp.clicked()
}

/// 侧栏条目：选中为蓝色胶囊，图标 + 文字。
///
/// 图标颜色来自 `NavIcon::tint()`，底衬由 `widgets::paint_icon_chip` 统一绘制，
/// 本函数只管"这颗图标放在哪、什么状态"，不再关心色值与圆角。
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
        p.rect_filled(rect, cr(10), theme::nav_selected());
    } else if hovered {
        p.rect_filled(rect, cr(10), theme::tile_hover());
    }
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y + ICON_DY);
    let glyph = widgets::paint_icon_chip(p, icon_center, selected, hovered);
    // 选中项：底衬是「胶囊底 + 22% 白」，图标仍是白色（不是反色）；
    // 未选中才用各页自己的色调。
    let fg = if selected {
        theme::text_on_accent()
    } else {
        tab.icon().tint()
    };
    nav_icons::paint(p, tab.icon(), glyph, fg);
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT, rect.min.y),
            pos2(rect.max.x, rect.max.y),
        ),
        tab.title(lang),
        theme::text_body_medium(),
        if selected {
            theme::text_on_accent()
        } else {
            theme::text_primary()
        },
        f32::INFINITY,
    );
}

/// 底部「退出应用」：图标与文字都是危险色。
fn paint_quit_item(ui: &Ui, rect: Rect, lang: Lang, hovered: bool) {
    let p = ui.painter();
    // 图标下面那个 26×20 的浅色小方块是原版常驻的（不是 hover 才出现），
    // 少了它这一行会显得"飘在面板外"，配色也和上下不一致。
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y + ICON_DY);
    let glyph = widgets::paint_icon_chip(p, icon_center, false, hovered);
    nav_icons::paint(p, NavIcon::Quit, glyph, NavIcon::Quit.tint());
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + TEXT_LEFT, rect.min.y),
            pos2(rect.max.x, rect.max.y),
        ),
        tr(lang, "退出应用", "Quit"),
        theme::text_body_medium(),
        theme::danger_fg(),
        f32::INFINITY,
    );
}
