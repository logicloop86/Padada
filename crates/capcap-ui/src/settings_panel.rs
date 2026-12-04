//! 设置窗口：外壳（侧栏 + 内容区）+ 各页内容。
//!
//! 只做呈现与意图映射：状态在 app 层，这里只读 view、写 action。
//! 所有行/卡片/开关都取自 `widgets`，本文件不允许出现自绘开关或自绘卡片，
//! 否则 12 个页面迟早会出现 12 套高度和圆角。

use std::collections::HashMap;

use capcap_core::i18n::tr;
use capcap_core::shortcut::{Action, Trigger};
use capcap_core::{Lang, Settings};
use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    UiBuilder,
};

use crate::nav_icons::{self, NavIcon};
use crate::theme::{self, cr};
use crate::widgets;

// 几何不在本文件定义：全部来自 `layout`（唯一真源）。
use crate::layout::content::{
    BOTTOM as CONTENT_BOTTOM, PANEL_BOTTOM, PANEL_PAD, PANEL_RADIUS, PANEL_RIGHT, PANEL_TOP,
    PANEL_X, SCROLLBAR_INSET, SCROLLBAR_W,
};
use crate::layout::side::{
    BOTTOM as SIDE_BOTTOM, GROUP_GAP, ICON_LEFT, ITEM_GAP, ITEM_H, ITEM_INSET, ITEM_INSET_RIGHT,
    PAD as SIDE_PAD, QUIT_CENTER_Y, TEXT_LEFT, TOP as SIDE_TOP, W as SIDE_W,
};
use crate::layout::WINDOW_RADIUS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    General,
    Shortcuts,
    Toolbar,
    Capture,
    Recording,
    History,
    Files,
    ImageHost,
    Ocr,
    Translate,
    Permission,
    About,
}

impl SettingsTab {
    /// 侧栏顺序，与 capcap 一致（分三组）。
    pub const ALL: [SettingsTab; 12] = [
        SettingsTab::General,
        SettingsTab::Shortcuts,
        SettingsTab::Toolbar,
        SettingsTab::Capture,
        SettingsTab::Recording,
        SettingsTab::History,
        SettingsTab::Files,
        SettingsTab::ImageHost,
        SettingsTab::Ocr,
        SettingsTab::Translate,
        SettingsTab::Permission,
        SettingsTab::About,
    ];

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            SettingsTab::General => tr(lang, "通用", "General"),
            SettingsTab::Shortcuts => tr(lang, "快捷键", "Shortcuts"),
            SettingsTab::Toolbar => tr(lang, "工具栏", "Toolbar"),
            SettingsTab::Capture => tr(lang, "截图与贴图", "Capture & Pin"),
            SettingsTab::Recording => tr(lang, "录制", "Recording"),
            SettingsTab::History => tr(lang, "历史记录", "History"),
            SettingsTab::Files => tr(lang, "文件与输出", "Files & Output"),
            SettingsTab::ImageHost => tr(lang, "图床", "Image Host"),
            SettingsTab::Ocr => tr(lang, "文字识别", "OCR"),
            SettingsTab::Translate => tr(lang, "翻译", "Translate"),
            SettingsTab::Permission => tr(lang, "权限", "Permissions"),
            SettingsTab::About => tr(lang, "关于", "About"),
        }
    }

    pub fn icon(self) -> NavIcon {
        match self {
            SettingsTab::General => NavIcon::General,
            SettingsTab::Shortcuts => NavIcon::Keyboard,
            SettingsTab::Toolbar => NavIcon::Sliders,
            SettingsTab::Capture => NavIcon::Capture,
            SettingsTab::Recording => NavIcon::Record,
            SettingsTab::History => NavIcon::History,
            SettingsTab::Files => NavIcon::Output,
            SettingsTab::ImageHost => NavIcon::ImageHost,
            SettingsTab::Ocr => NavIcon::Ocr,
            SettingsTab::Translate => NavIcon::Translate,
            SettingsTab::Permission => NavIcon::Shield,
            SettingsTab::About => NavIcon::Info,
        }
    }

    /// 稳定标识，用于调试入口 `--tab=<id>` 与将来的深链接。
    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Shortcuts => "shortcuts",
            SettingsTab::Toolbar => "toolbar",
            SettingsTab::Capture => "capture",
            SettingsTab::Recording => "recording",
            SettingsTab::History => "history",
            SettingsTab::Files => "files",
            SettingsTab::ImageHost => "imagehost",
            SettingsTab::Ocr => "ocr",
            SettingsTab::Translate => "translate",
            SettingsTab::Permission => "permission",
            SettingsTab::About => "about",
        }
    }

    pub fn from_id(id: &str) -> Option<SettingsTab> {
        SettingsTab::ALL.into_iter().find(|t| t.id() == id)
    }

    /// 是否为新一组的首项（组前多留 GROUP_GAP）。
    fn starts_group(self) -> bool {
        matches!(self, SettingsTab::Capture | SettingsTab::ImageHost)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    Close,
    ClearHistory,
    CopyHistory(String),
    EditHistory(String),
    ChooseSaveDir,
    ResetSaveDir,
    OpenSaveDir,
    Lang(Lang),
    AutoStart(bool),
    ShowMenuBarIcon(bool),
    /// 开始录制某个动作的快捷键
    ShortcutRecord(Action),
    /// 清空某个动作的快捷键
    ShortcutClear(Action),
    /// 全部恢复默认绑定
    ShortcutsReset,
}

pub struct SettingsView<'a> {
    pub settings: &'a mut Settings,
    pub history: &'a [capcap_core::HistoryEntry],
    pub thumbs: &'a HashMap<String, egui::TextureHandle>,
    pub tab: &'a mut SettingsTab,
    pub version: &'a str,
    pub data_dir: &'a str,
    /// 正在录制的动作（由 app 层持有）
    pub recording: Option<Action>,
}

pub fn show(ui: &mut Ui, view: &mut SettingsView) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    let lang = view.settings.lang;

    // 窗口自绘圆角 + 1px 描边：去掉系统标题栏后仍要有 macOS 的圆角轮廓，
    // 圆角外的像素是透明的（窗口开启了 with_transparent）。
    let win = full.shrink(0.5);
    ui.painter().rect_filled(win, cr(WINDOW_RADIUS), theme::window_bg());
    ui.painter()
        .rect_stroke(win, cr(WINDOW_RADIUS), Stroke::new(1.0, theme::stroke_subtle()), StrokeKind::Inside);

    // capcap 没有系统标题栏：自己提供 38pt 的可拖拽顶栏，
    // 左上角保留它那个小型显示器控件（当前仅作装饰与拖拽把手）。
    let bar = Rect::from_min_size(full.min, vec2(full.width(), SIDE_TOP));
    let drag = ui.interact(bar, ui.scope_id().with("settings-drag"), Sense::drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    paint_title_pill(ui, full);

    // ---- 侧栏面板 ----
    let panel = Rect::from_min_size(
        full.min + vec2(SIDE_PAD, SIDE_TOP),
        vec2(SIDE_W, (full.height() - SIDE_TOP - SIDE_BOTTOM).max(240.0)),
    );
    ui.painter().rect_filled(panel, cr(14), theme::panel_side());

    // 列表可滚动：12 项放不下一屏，与 capcap 行为一致。
    // 列表底边必须停在「退出应用」上沿：否则后面几项会滚到退出按钮底下，
    // 文字互相压住（这是上次改坏的地方——看着像"文字只显示半截"）。
    let list_rect = Rect::from_min_max(
        panel.min + vec2(ITEM_INSET, crate::layout::side::LIST_TOP),
        pos2(
            panel.max.x - ITEM_INSET_RIGHT,
            crate::layout::nav_list_bottom(),
        ),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(list_rect)
            .layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                // 侧栏 12 项永远放得下，原版没有滚动条；不显式隐藏会跟着全局
                // "常显滚动条"露出一条竖条，看起来像贴错位置。
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, tab) in SettingsTab::ALL.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(if tab.starts_group() { GROUP_GAP } else { ITEM_GAP });
                        }
                        // 原版每组之间有一条 1px 淡线：缺了它，三组会连成一片。
                        if i > 0 && tab.starts_group() {
                            let y = ui.cursor().top() - GROUP_GAP / 2.0;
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
                    }
                });
        },
    );

    // 底部固定的「退出应用」：钉在窗口底部（实测文字中线 y=512），
    // 而不是钉在侧栏面板内——原版这一行压在面板圆角下沿上。
    let exit_rect = Rect::from_min_size(
        pos2(panel.min.x + ITEM_INSET, QUIT_CENTER_Y - ITEM_H / 2.0),
        vec2(panel.width() - ITEM_INSET - ITEM_INSET_RIGHT, ITEM_H),
    );
    let exit_resp = ui.interact(exit_rect, ui.scope_id().with("settings-exit"), Sense::click());
    paint_quit_item(ui, exit_rect, lang, exit_resp.hovered());
    if exit_resp.clicked() {
        actions.push(SettingsAction::Close);
    }

    // ---- 内容区大面板 ----
    // 原版右侧是**一整块圆角面板**（x 265→746，y 57→545），页面标题和所有卡片
    // 都画在它里面；只画标题+卡片、不给这块底，右侧会显得"散在窗口上"。
    let content_panel = Rect::from_min_max(
        pos2(panel.max.x + PANEL_X, full.min.y + PANEL_TOP),
        pos2(full.max.x - PANEL_RIGHT, full.max.y - PANEL_BOTTOM),
    );
    ui.painter().rect_filled(content_panel, cr(PANEL_RADIUS), theme::content_panel());
    ui.painter().rect_stroke(
        content_panel,
        cr(PANEL_RADIUS),
        Stroke::new(1.0, theme::stroke_subtle()),
        StrokeKind::Inside,
    );

    // 标题与卡片贴在面板内边距里（原版标题 x=272，面板左 265）。
    let content = Rect::from_min_max(
        pos2(content_panel.min.x + PANEL_PAD, full.min.y + 59.0),
        pos2(content_panel.max.x - PANEL_PAD, full.max.y - CONTENT_BOTTOM),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);

    widgets::page_title(&mut child, view.tab.title(lang));
    child.add_space(crate::layout::content::TITLE_GAP);

    let sc = egui::ScrollArea::vertical()
        .id_salt("settings-content")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
            match *view.tab {
                SettingsTab::General => general(ui, view, &mut actions),
                SettingsTab::Shortcuts => shortcuts(ui, view, &mut actions),
                SettingsTab::History => history_tab(ui, view, &mut actions),
                SettingsTab::About => about(ui, view),
                _ => widgets::pending_hint(
                    ui,
                    tr(
                        lang,
                        "本页内容尚未实现，按《capcap 设置界面规格》第 5 节顺序推进。",
                        "Not implemented yet; will follow the spec document order.",
                    ),
                ),
            }
        });

    // 滚动条：纵向与**滚动视口**完全重合（原版 track 顶 94、底 537 就是视口上下边），
    // 横向贴面板右描边内 2px、宽 12；绘制一律走 widgets::paint_scrollbar。
    let track = Rect::from_min_max(
        pos2(
            content_panel.max.x - SCROLLBAR_INSET - SCROLLBAR_W,
            sc.inner_rect.min.y,
        ),
        pos2(
            content_panel.max.x - SCROLLBAR_INSET,
            sc.inner_rect.max.y,
        ),
    );
    widgets::paint_scrollbar(
        ui.painter(),
        track,
        sc.state.clamped_offset().y,
        sc.content_size.y,
        sc.inner_rect.height(),
    );

    actions
}

/// 顶栏左上角的小控件：圆角底 + 显示器图形，同时充当拖拽区域的视觉锚点。
fn paint_title_pill(ui: &Ui, full: Rect) {
    let p = ui.painter();
    let pill = Rect::from_min_size(full.min + vec2(12.0, 8.0), vec2(46.0, 24.0));
    p.rect_filled(pill, cr(7), theme::title_pill_bg());
    let screen = Rect::from_center_size(pill.center() + vec2(0.0, -1.0), vec2(16.0, 10.0));
    p.rect_stroke(
        screen,
        cr(2),
        egui::Stroke::new(1.3, theme::text_dim()),
        egui::StrokeKind::Middle,
    );
    p.line_segment(
        [
            pos2(screen.center().x, screen.max.y),
            pos2(screen.center().x, screen.max.y + 3.5),
        ],
        egui::Stroke::new(1.3, theme::text_dim()),
    );
}

/// 侧栏条目：选中为蓝色胶囊，图标 + 文字。
///
/// 图标颜色来自 `NavIcon::tint()`，底衬由 `widgets::paint_icon_chip` 统一绘制，
/// 本函数只管"这颗图标放在哪、什么状态"，不再关心色值与圆角。
fn paint_nav_item(ui: &Ui, rect: Rect, tab: SettingsTab, lang: Lang, selected: bool, hovered: bool) {
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, cr(10), theme::nav_selected());
    } else if hovered {
        p.rect_filled(rect, cr(10), theme::tile_hover());
    }
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y);
    let glyph = widgets::paint_icon_chip(p, icon_center, selected, hovered);
    // 选中项底衬是白，图标必须反色成深色，否则白图标压白底等于消失。
    let fg = if selected {
        Color32::from_rgb(0x1B, 0x1D, 0x22)
    } else {
        tab.icon().tint()
    };
    nav_icons::paint(p, tab.icon(), glyph, fg);
    p.text(
        pos2(rect.min.x + TEXT_LEFT, rect.center().y),
        Align2::LEFT_CENTER,
        tab.title(lang),
        theme::text_body_medium(),
        if selected { Color32::WHITE } else { theme::text() },
    );
}

/// 底部「退出应用」：图标与文字都是危险色。
fn paint_quit_item(ui: &Ui, rect: Rect, lang: Lang, hovered: bool) {
    let p = ui.painter();
    // 图标下面那个 26×20 的浅色小方块是原版常驻的（不是 hover 才出现），
    // 少了它这一行会显得"飘在面板外"，配色也和上下不一致。
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y);
    let glyph = widgets::paint_icon_chip(p, icon_center, false, hovered);
    nav_icons::paint(p, NavIcon::Quit, glyph, NavIcon::Quit.tint());
    // egui 的 LEFT_CENTER 按行盒居中，中文字形视觉重心比行盒高约 3.5px；
    // 按参考图要把文字压回到视觉中线（实测文字块 506..518）。
    p.text(
        pos2(rect.min.x + TEXT_LEFT, rect.center().y + 3.5),
        Align2::LEFT_CENTER,
        tr(lang, "退出应用", "Quit"),
        theme::text_body_medium(),
        theme::danger(),
    );
}

// ---------------------------------------------------------------------------
// 通用
// ---------------------------------------------------------------------------

fn general(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;

    widgets::card(ui, |ui| {
        // 语言
        let picked = view.settings.lang;
        if let Some(next) = widgets::row_widget(ui, tr(lang, "语言", "Language"), 98.0, |ui| {
            widgets::popup_choice(ui, "settings-lang", 98.0, &picked, &Lang::all(), |l| {
                l.label().to_owned()
            })
        }) {
            view.settings.lang = next;
            actions.push(SettingsAction::Lang(next));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "显示菜单栏图标", "Show menu bar icon"),
            None,
            &mut view.settings.show_menu_bar_icon,
        ) {
            actions.push(SettingsAction::ShowMenuBarIcon(
                view.settings.show_menu_bar_icon,
            ));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "开机自动启动", "Launch at login"),
            None,
            &mut view.settings.auto_start,
        ) {
            actions.push(SettingsAction::AutoStart(view.settings.auto_start));
        }

        widgets::sep(ui);
        widgets::row_toggle(
            ui,
            tr(lang, "复制成功后显示提示", "Show toast after copying"),
            Some(tr(
                lang,
                "关闭后不再弹出已添加到剪贴板的提示，错误提示不受影响",
                "When off, the \"copied to clipboard\" toast is hidden; error toasts still show",
            )),
            &mut view.settings.copy_toast,
        );
    });
}

// ---------------------------------------------------------------------------
// 快捷键
// ---------------------------------------------------------------------------

/// 右侧「录制」按钮宽、快捷键胶囊宽、两者之间的间隙，与 capcap 实测一致。
/// 快捷键页的行更高：capcap 实测行节奏 59px（58 + 1px 分隔线）。
const SC_BLOCK_H: f32 = crate::layout::shortcuts::BLOCK_H;
const SC_BLOCK_GAP: f32 = crate::layout::shortcuts::BLOCK_GAP;
const SC_BTN_W: f32 = 60.0;
const SC_CAP_W: f32 = 108.0;
const SC_GAP: f32 = 6.0;

fn shortcuts(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    // 本页节奏由 row_block 自带（块高 + 间隙），外层 item_spacing 必须清零，
    // 否则 47+12+8 = 67 会把每行往下推，基线全部错位。
    ui.spacing_mut().item_spacing.y = 0.0;

    // 原版快捷键页是**每行一个独立圆角块**（块高 47、间隙 12），
    // 不是"一张大卡 + 分隔线"——那是通用页的形态。容器原语共用 widgets::row_block。
    for action in Action::ALL.iter() {
        widgets::row_block(ui, SC_BLOCK_H, SC_BLOCK_GAP, |ui, rect| {
            // 行块内文字垂直居中（实测块 94..141、字形 111..124，中心 117.5）。
            // 字体 tweak 全局上移 3px（TEXT_INK_DY），这里补回几何中心。
            let cy = rect.center().y + theme::TEXT_OPTICAL_DY;
            ui.painter().text(
                pos2(rect.min.x + widgets::ROW_PAD, cy),
                Align2::LEFT_CENTER,
                action.name(lang),
                theme::text_body(),
                theme::text(),
            );

            let btn = Rect::from_center_size(
                pos2(rect.max.x - 12.0 - SC_BTN_W / 2.0, cy),
                vec2(SC_BTN_W, 26.0),
            );
            let cap = Rect::from_center_size(
                pos2(btn.min.x - SC_GAP - SC_CAP_W / 2.0, cy),
                vec2(SC_CAP_W, 26.0),
            );

            let recording = view.recording == Some(*action);
            let bound = view
                .settings
                .shortcuts
                .get(action.id())
                .and_then(|s| Trigger::parse(s));
            let text = if recording {
                tr(lang, "按下快捷键…", "Press keys…").to_string()
            } else {
                bound
                    .map(|t| t.label(lang))
                    .unwrap_or_else(|| tr(lang, "未设置", "Not set").to_string())
            };

            widgets::paint_key_capsule(ui.painter(), cap, &text, bound.is_none() && !recording);
            let cap_resp = ui.interact(
                cap,
                ui.scope_id().with(("sc-cap", action.id())),
                Sense::click(),
            );
            if cap_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }
            if cap_resp.secondary_clicked() {
                actions.push(SettingsAction::ShortcutClear(*action));
            }

            let btn_resp = ui.interact(
                btn,
                ui.scope_id().with(("sc-btn", action.id())),
                Sense::click(),
            );
            widgets::paint_chip(
                ui.painter(),
                btn,
                tr(lang, "录制", "Record"),
                btn_resp.hovered(),
            );
            if btn_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }

            // 录制中需要持续重绘，否则按键来了界面不刷新
            if recording {
                ui.ctx().request_repaint();
            }
        });
    }

    ui.add_space(12.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::chip_button(
            ui,
            tr(lang, "重置为默认", "Reset to defaults"),
            106.0,
        ) {
            actions.push(SettingsAction::ShortcutsReset);
        }
    });
}

// ---------------------------------------------------------------------------
// 历史记录
// ---------------------------------------------------------------------------

fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;

    widgets::card(ui, |ui| {
        widgets::row_toggle(
            ui,
            tr(lang, "缓存截图", "Cache captures"),
            None,
            &mut view.settings.history_enabled,
        );
        widgets::sep(ui);
        widgets::row_widget(ui, tr(lang, "历史数量", "History limit"), 160.0, |ui| {
            let resp = ui.add(egui::Slider::new(&mut view.settings.history_limit, 5..=100));
            resp.changed()
        });
        widgets::sep(ui);
        widgets::row_widget(ui, tr(lang, "清空历史", "Clear history"), 80.0, |ui| {
            if ui.button(tr(lang, "清空", "Clear")).clicked() {
                actions.push(SettingsAction::ClearHistory);
            }
        });
    });

    ui.add_space(12.0);

    if view.history.is_empty() {
        ui.label(
            RichText::new(tr(lang, "还没有截图记录", "No captures yet"))
                .color(theme::text_dim())
                .size(theme::size::SMALL),
        );
        return;
    }

    let card_w = 172.0;
    let card_h = 132.0;
    let avail_w = ui.available_width().max(card_w);
    let per_row = ((avail_w + 8.0) / (card_w + 8.0)).floor().max(1.0) as usize;

    for chunk in view.history.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for entry in chunk {
                let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                let painter = ui.painter();
                painter.rect_filled(rect, cr(8), theme::card_bg());
                painter.rect_stroke(
                    rect,
                    cr(8),
                    egui::Stroke::new(1.0, theme::row_sep()),
                    egui::StrokeKind::Inside,
                );
                let thumb_rect = Rect::from_min_max(
                    rect.min + vec2(6.0, 6.0),
                    pos2(rect.max.x - 6.0, rect.min.y + 96.0),
                );
                if let Some(tex) = view.thumbs.get(&entry.id) {
                    let ratio = thumb_rect.width() / thumb_rect.height();
                    let src_ratio = entry.width as f32 / entry.height.max(1) as f32;
                    let (w, h) = if src_ratio > ratio {
                        (thumb_rect.width(), thumb_rect.width() / src_ratio)
                    } else {
                        (thumb_rect.height() * src_ratio, thumb_rect.height())
                    };
                    painter.image(
                        tex.id(),
                        Rect::from_center_size(thumb_rect.center(), vec2(w, h)),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                painter.text(
                    rect.min + vec2(8.0, 104.0),
                    Align2::LEFT_TOP,
                    entry.time_label(),
                    theme::font(10.5),
                    theme::text_dim(),
                );
                painter.text(
                    rect.min + vec2(8.0, 116.0),
                    Align2::LEFT_TOP,
                    format!("{}×{}", entry.width, entry.height),
                    theme::font(10.5),
                    theme::text_dim(),
                );
                if resp.clicked() {
                    actions.push(SettingsAction::EditHistory(entry.id.clone()));
                }
                resp.context_menu(|ui| {
                    if ui.button(tr(lang, "复制", "Copy")).clicked() {
                        actions.push(SettingsAction::CopyHistory(entry.id.clone()));
                        ui.close();
                    }
                    if ui.button(tr(lang, "在编辑器中打开", "Open in editor")).clicked() {
                        actions.push(SettingsAction::EditHistory(entry.id.clone()));
                        ui.close();
                    }
                });
            }
        });
    }
}

// ---------------------------------------------------------------------------
// 关于
// ---------------------------------------------------------------------------

fn about(ui: &mut Ui, view: &SettingsView) {
    let lang = view.settings.lang;
    widgets::card(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        ui.painter().text(
            pos2(rect.min.x + widgets::ROW_PAD, rect.center().y),
            Align2::LEFT_CENTER,
            "ccWin",
            theme::text_section(),
            theme::text(),
        );
        widgets::sep(ui);
        let (r2, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        ui.painter().text(
            pos2(r2.min.x + widgets::ROW_PAD, r2.center().y),
            Align2::LEFT_CENTER,
            format!("{} {}", tr(lang, "版本", "Version"), view.version),
            theme::text_label(),
            theme::text(),
        );
        widgets::sep(ui);
        let (r3, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        ui.painter().text(
            pos2(r3.min.x + widgets::ROW_PAD, r3.center().y),
            Align2::LEFT_CENTER,
            format!("{} {}", tr(lang, "数据目录", "Data dir"), view.data_dir),
            theme::text_small(),
            theme::text_dim(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::SettingsTab;

    #[test]
    fn 侧栏条目与_capcap_一致() {
        assert_eq!(SettingsTab::ALL.len(), 12);
        // 分组首项：截图与贴图、图床，侧栏靠这两项额外留白
        assert!(SettingsTab::Capture.starts_group());
        assert!(SettingsTab::ImageHost.starts_group());
        assert_eq!(SettingsTab::ALL[0], SettingsTab::General);
        assert_eq!(SettingsTab::ALL[11], SettingsTab::About);
    }

    #[test]
    fn 每个页面的_id_都能反查() {
        for t in SettingsTab::ALL {
            assert_eq!(SettingsTab::from_id(t.id()), Some(t));
        }
        assert_eq!(SettingsTab::from_id("nope"), None);
    }
}
