//! 关于页：应用卡 / 信息列表 / 更新进度卡 / 错误日志卡。
//!
//! 更新流程不弹模态：检查、下载、就绪、失败都在本页以状态行 + 进度条呈现，
//! 就绪时值列变成「已就绪」徽标，并提供「立即重启更新」。

use padada_core::brand;
use padada_core::i18n::tr;
use padada_core::update::AutoUpdateState;
use padada_core::Lang;
use egui::{pos2, vec2, Color32, Painter, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};
use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn about(
    ui: &mut Ui,
    view: &SettingsView,
    actions: &mut Vec<SettingsAction>,
) {
    let lang = view.settings.lang;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 整页绝对定位：真机三张卡片 95..181 / 195..481 / 496..539，
    // 行高 47（分隔线 244/291/338/385/432），内容原点 (272,95) 与本页 min 重合。
    const ROW_H: f32 = 47.0;
    const APP_H: f32 = 88.0;
    const LIST_TOP: f32 = 100.0;
    // Step 1 起全站卡片统一 grid::card_width（上限 620）；旧真机本页 706/434 已废止。
    let w = crate::layout::grid::card_width(ui.available_width());

    // 更新进度卡高度由状态决定；它只在本页出现，不参与全局布局锚点。
    let update_card_h = match view.update_state {
        AutoUpdateState::Downloading { .. } => 92.0,
        AutoUpdateState::Ready | AutoUpdateState::Failed(_) => 68.0,
        AutoUpdateState::Checking | AutoUpdateState::Installing => 44.0,
        AutoUpdateState::Disabled | AutoUpdateState::Idle => 0.0,
    };
    let update_card_gap = if update_card_h > 0.0 { 12.0 } else { 0.0 };

    let rows: [(&str, String); 3] = [
        (tr(lang, "版本", "Version"), format!("v{}", view.version)),
        (tr(lang, "数据目录", "Data folder"), view.data_dir.to_owned()),
        (tr(lang, "检查更新", "Check for updates"), String::new()),
    ];
    let rows_h = 49.0 + ROW_H * (rows.len() as f32 - 1.0);
    let update_card_top = LIST_TOP + rows_h + 2.0 + 15.0;
    let error_top = update_card_top + update_card_h + update_card_gap;
    let total_h = error_top + 47.0 + 12.0;

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), total_h), Sense::hover());
    let p = ui.painter().clone();
    let (x0, y0) = (rect.min.x, rect.min.y);

    // ---- 应用卡
    let c1 = Rect::from_min_size(rect.min, vec2(w, APP_H));
    widgets::paint_card(&p, c1, crate::layout::grid::RADIUS_LG);
    let icon = Rect::from_min_size(pos2(x0 + 21.0, y0 + 20.0), vec2(46.0, 46.0));
    widgets::paint_app_icon(&p, icon);

    let tx = x0 + 86.0;
    // 名称：ink 358..420 × 117..129（13 高 → 15pt 粗）
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 21.0), pos2(x0 + w, y0 + 35.0)),
        brand::display(lang),
        theme::text_section(),
        theme::text(),
        f32::INFINITY,
    );
    // 版本 + RELEASE 徽标（同一基线，ink 137..145）
    let v_rect = Rect::from_min_max(pos2(tx, y0 + 39.0), pos2(tx + 80.0, y0 + 53.0));
    widgets::text_ink_left(
        &p,
        v_rect,
        &format!("v{}", view.version),
        theme::text_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );
    // MICRO 字阶（10pt）下 "RELEASE" 约 46px 宽，胶囊必须容得下，否则折行。
    let chip = Rect::from_min_size(pos2(tx + 62.0, y0 + 36.0), vec2(52.0, 15.0));
    p.rect_filled(chip, cr(4), theme::success_bg());
    widgets::text_ink_centered(
        &p,
        chip,
        "RELEASE",
        theme::text_micro(),
        theme::success_fg(),
        chip.width(),
    );
    // 副标题 ink 153..163
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 56.0), pos2(x0 + w, y0 + 70.0)),
        tr(lang, "截图与标注工具", "Screenshot & annotation tool"),
        theme::text_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );

    // ---- 信息列表卡：只列本项目自己的信息，不指向外部仓库
    let c2 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP), vec2(w, rows_h + 2.0));
    widgets::paint_card(&p, c2, crate::layout::grid::RADIUS_LG);

    for (i, (label, value)) in rows.iter().enumerate() {
        // 首行比其余行高 2px：卡顶 195、首线 244（49），之后每行 47。
        let top = y0 + LIST_TOP + if i == 0 { 0.0 } else { 49.0 + ROW_H * (i as f32 - 1.0) };
        let h = if i == 0 { 49.0 } else { ROW_H };
        let cy = top + h / 2.0;
        // 行底分隔线（最后一行不画）
        if i + 1 < rows.len() {
            // 行分隔线是**比卡底亮**的通栏细线（实测 (62,64,72) vs 卡底 (50,53,60)），
            // 用 row_sep(#252830) 会暗到看不见；颜色与其它页 `widgets::sep_at` 同源。
            p.line_segment(
                [pos2(x0, top + h + 1.5), pos2(x0 + w, top + h + 1.5)],
                Stroke::new(1.0, theme::card_stroke()),
            );
        }
        widgets::text_ink_left(
            &p,
            // 粗体（苹方 Medium→egui 粗体字面）ink 比 rect 中心高 3px，实测补回。
            Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(x0 + 120.0, cy + 12.0)),
            label,
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        // 数据目录行右侧放「更改目录…」：路径本身仍只显示 + 点击打开文件夹，
        // 不允许直接编辑；真正换目录走这个按钮（复制/写 pointer 在 app 层）。
        let change_label = tr(lang, "更改目录…", "Change…");
        let change_font = theme::text_sub();
        let change_text_w = p
            .layout_no_wrap(change_label.to_owned(), change_font.clone(), theme::text_primary())
            .size()
            .x;
        let change_rect = Rect::from_min_size(
            pos2(
                x0 + w - 15.0 - (change_text_w + 20.0).max(64.0),
                cy - 11.0,
            ),
            vec2((change_text_w + 20.0).max(64.0), 22.0),
        );
        let value_right = if i == 1 {
            change_rect.left() - 10.0
        } else {
            x0 + w - 15.0
        };
        let value_rect = Rect::from_min_max(
            pos2(x0 + 130.0, cy - 6.0),
            pos2(value_right, cy + 10.0),
        );
        if i == 2 {
            paint_update_value(&p, value_rect, view, lang);
        } else {
            let shown = ellipsize_value(&p, value, value_rect.width(), theme::text_body(), theme::text_dim());
            widgets::text_ink_right(
                &p,
                value_rect,
                &shown,
                theme::text_body(),
                theme::text_dim(),
                f32::INFINITY,
            );
        }
        // 版本 / 数据目录 / 更新整行可点。
        let row_rect = Rect::from_min_size(pos2(x0, top), vec2(w, h));
        let resp = ui
            .interact(row_rect, ui.scope_id().with(("about-row", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            p.rect_filled(
                row_rect.shrink2(vec2(1.0, 1.0)),
                egui::CornerRadius::from(6),
                theme::tile_hover(),
            );
            // 悬停底压在文字下会盖住它，重画一次文字。
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(x0 + 120.0, cy + 12.0)),
                label,
                theme::text_body_medium(),
                theme::text_primary(),
                f32::INFINITY,
            );
            if i == 2 {
                paint_update_value(&p, value_rect, view, lang);
            } else {
                let shown = ellipsize_value(
                    &p,
                    value,
                    value_rect.width(),
                    theme::text_body(),
                    theme::text_secondary(),
                );
                widgets::text_ink_right(
                    &p,
                    value_rect,
                    &shown,
                    theme::text_body(),
                    theme::text_secondary(),
                    f32::INFINITY,
                );
            }
        }
        // 「更改目录…」按钮压在行上：先处理按钮，按钮点中时不再触发整行「打开文件夹」。
        let mut change_clicked = false;
        if i == 1 {
            let change_resp = ui
                .interact(
                    change_rect,
                    ui.scope_id().with("about-change-dir"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let state = widgets::resolve_state(
                true,
                change_resp.is_pointer_button_down_on(),
                change_resp.hovered(),
            );
            widgets::paint_button(
                &p,
                change_rect,
                change_label,
                widgets::ButtonVariant::Secondary,
                widgets::ButtonSize::Sm,
                state,
                change_resp.has_focus(),
            );
            if change_resp.clicked() {
                change_clicked = true;
                actions.push(SettingsAction::ChangeDataDir);
            }
        }
        if resp.clicked() && !change_clicked {
            if i == 0 {
                actions.push(SettingsAction::CopyText(format!(
                    "{}
v{}",
                    brand::display(lang),
                    view.version
                )));
            } else if i == 1 {
                actions.push(SettingsAction::OpenDataDir);
            } else {
                match view.update_state {
                    // 已就绪：点这一行等价于「立即重启更新」。
                    AutoUpdateState::Ready => actions.push(SettingsAction::InstallUpdate),
                    // 下载/安装中：这一行不做事，取消/安装按钮在进度卡里。
                    AutoUpdateState::Downloading { .. } | AutoUpdateState::Installing => {}
                    _ => actions.push(SettingsAction::CheckUpdate),
                }
            }
        }
    }

    // ---- 更新进度卡（只在检查/下载/就绪/失败/安装时出现）
    if update_card_h > 0.0 {
        let card = Rect::from_min_size(
            pos2(x0, y0 + update_card_top),
            vec2(w, update_card_h),
        );
        widgets::paint_card(&p, card, crate::layout::grid::RADIUS_LG);
        paint_update_card(ui, &p, card, view, lang, actions);
    }

    // ---- 错误日志卡
    let c3 = Rect::from_min_size(pos2(x0, y0 + error_top), vec2(w, 47.0));
    widgets::paint_card(&p, c3, crate::layout::grid::RADIUS_LG);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 180.0, c3.center().y + 12.0)),
        tr(lang, "错误日志", "Error log"),
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    let log_text = view
        .update_error
        .unwrap_or_else(|| tr(lang, "暂无错误日志", "No errors yet"));
    let log_color = if view.update_error.is_some() {
        theme::danger_fg()
    } else {
        theme::text_dim()
    };
    let log_rect = Rect::from_min_max(
        pos2(x0 + 130.0, c3.center().y - 6.0),
        pos2(x0 + w - 24.0, c3.center().y + 10.0),
    );
    let log_shown = ellipsize_value(&p, log_text, log_rect.width(), theme::text_body(), log_color);
    widgets::text_ink_right(
        &p,
        log_rect,
        &log_shown,
        theme::text_body(),
        log_color,
        f32::INFINITY,
    );
    widgets::paint_link_chevron(&p, x0 + w - 16.0, c3.center().y, theme::text_secondary());
    let log_resp = ui
        .interact(c3, ui.scope_id().with("about-log"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if log_resp.hovered() {
        widgets::paint_card(&p, c3, crate::layout::grid::RADIUS_LG);
        p.rect_filled(
            c3.shrink2(vec2(1.0, 1.0)),
            egui::CornerRadius::from(10),
            theme::tile_hover(),
        );
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(x0 + 14.0, c3.center().y - 6.0),
                pos2(x0 + w - 180.0, c3.center().y + 12.0),
            ),
            tr(lang, "错误日志", "Error log"),
            theme::text_body_medium(),
            theme::text_primary(),
            f32::INFINITY,
        );
        widgets::text_ink_right(
            &p,
            Rect::from_min_max(
                pos2(x0 + 14.0, c3.center().y - 6.0),
                pos2(x0 + w - 28.0, c3.center().y + 10.0),
            ),
            tr(lang, "打开日志目录", "Open log folder"),
            theme::text_body(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        widgets::paint_link_chevron(&p, x0 + w - 16.0, c3.center().y, theme::text_primary());
    }
    if log_resp.clicked() {
        actions.push(SettingsAction::OpenLogDir);
    }
}

/// 信息列表第 3 行的值：普通状态右对齐文字；就绪时画「已就绪」徽标。
fn paint_update_value(p: &Painter, rect: Rect, view: &SettingsView, lang: Lang) {
    if view.update_state.is_ready() {
        let w = 54.0;
        let h = 16.0;
        let chip = Rect::from_min_size(
            pos2(rect.right() - w, rect.center().y - h / 2.0),
            vec2(w, h),
        );
        p.rect_filled(chip, cr(4), theme::success_bg());
        widgets::text_ink_centered(
            p,
            chip,
            tr(lang, "已就绪", "Ready"),
            theme::text_micro(),
            theme::success_fg(),
            chip.width(),
        );
        return;
    }
    let (text, color) = update_row_text(view, lang);
    let shown = ellipsize_value(p, &text, rect.width(), theme::text_body(), color);
    widgets::text_ink_right(
        p,
        rect,
        &shown,
        theme::text_body(),
        color,
        f32::INFINITY,
    );
}

/// 更新行文案与颜色（纯展示，状态机是唯一来源）。
fn update_row_text(view: &SettingsView, lang: Lang) -> (String, Color32) {
    match view.update_state {
        AutoUpdateState::Checking => (
            tr(lang, "正在检查更新…", "Checking for updates…").to_owned(),
            theme::text_dim(),
        ),
        AutoUpdateState::Downloading { .. } => (
            view.update_state
                .percent()
                .map(|pct| format!("{} {pct}%", tr(lang, "下载中", "Downloading")))
                .unwrap_or_else(|| tr(lang, "下载中…", "Downloading…").to_owned()),
            theme::accent(),
        ),
        AutoUpdateState::Ready => (String::new(), theme::success_fg()),
        AutoUpdateState::Failed(_) => (
            tr(lang, "更新失败", "Update failed").to_owned(),
            theme::danger_fg(),
        ),
        AutoUpdateState::Installing => (
            tr(lang, "正在安装…", "Installing…").to_owned(),
            theme::text_dim(),
        ),
        AutoUpdateState::Disabled => {
            if view.update_status.is_empty() {
                (
                    tr(lang, "自动下载已关闭", "Auto-download off").to_owned(),
                    theme::text_dim(),
                )
            } else {
                (view.update_status.to_owned(), theme::text_dim())
            }
        }
        AutoUpdateState::Idle => {
            if view.update_status.is_empty() {
                (
                    tr(lang, "检查更新", "Check for updates").to_owned(),
                    theme::text_dim(),
                )
            } else {
                (view.update_status.to_owned(), theme::text_dim())
            }
        }
    }
}

/// 更新进度卡：下载中显示百分比/进度条/取消；就绪显示「立即重启更新」；
/// 失败显示「重试」；检查/安装中只显示状态。
fn paint_update_card(
    ui: &mut Ui,
    p: &Painter,
    card: Rect,
    view: &SettingsView,
    lang: Lang,
    actions: &mut Vec<SettingsAction>,
) {
    let left = card.min.x + 14.0;
    let right = card.max.x - 14.0;
    let version = view.update_version.unwrap_or("");
    match view.update_state {
        AutoUpdateState::Downloading { .. } => {
            let pct = view.update_state.percent().unwrap_or(0);
            let title = if version.is_empty() {
                tr(lang, "正在下载更新…", "Downloading update…").to_owned()
            } else {
                format!(
                    "{} v{version}…",
                    tr(lang, "正在下载", "Downloading")
                )
            };
            widgets::text_ink_left(
                p,
                Rect::from_min_max(
                    pos2(left, card.min.y + 8.0),
                    pos2(right - 60.0, card.min.y + 30.0),
                ),
                &title,
                theme::text_body_medium(),
                theme::text(),
                f32::INFINITY,
            );
            widgets::text_ink_right(
                p,
                Rect::from_min_max(
                    pos2(right - 60.0, card.min.y + 8.0),
                    pos2(right, card.min.y + 30.0),
                ),
                &format!("{pct}%"),
                theme::text_body(),
                theme::text_dim(),
                f32::INFINITY,
            );
            // 8pt 圆角轨道 + 主色填充
            let bar = Rect::from_min_max(
                pos2(left, card.min.y + 36.0),
                pos2(right, card.min.y + 44.0),
            );
            paint_progress_bar(p, bar, pct as f32 / 100.0);
            let btn = Rect::from_min_size(
                pos2(right - 64.0, card.min.y + 52.0),
                vec2(64.0, 32.0),
            );
            about_button(
                ui,
                btn,
                "update-cancel",
                tr(lang, "取消", "Cancel"),
                widgets::ButtonVariant::Secondary,
                actions,
                SettingsAction::CancelUpdate,
            );
        }
        AutoUpdateState::Ready => {
            let title = if version.is_empty() {
                tr(lang, "更新已就绪", "Update ready").to_owned()
            } else {
                format!(
                    "{} v{version}",
                    tr(lang, "更新已就绪", "Update ready")
                )
            };
            widgets::text_ink_left(
                p,
                Rect::from_min_max(pos2(left, card.min.y + 8.0), pos2(right - 130.0, card.min.y + 30.0)),
                &title,
                theme::text_body_medium(),
                theme::text(),
                f32::INFINITY,
            );
            widgets::text_ink_left(
                p,
                Rect::from_min_max(pos2(left, card.min.y + 32.0), pos2(right - 130.0, card.min.y + 54.0)),
                tr(
                    lang,
                    "下次退出应用时自动安装",
                    "Installs automatically when you quit",
                ),
                theme::text_sub(),
                theme::text_dim(),
                f32::INFINITY,
            );
            let btn = Rect::from_min_size(
                pos2(right - 116.0, card.min.y + 18.0),
                vec2(116.0, 32.0),
            );
            about_button(
                ui,
                btn,
                "update-install",
                tr(lang, "立即重启更新", "Restart now"),
                widgets::ButtonVariant::Primary,
                actions,
                SettingsAction::InstallUpdate,
            );
        }
        AutoUpdateState::Failed(_) => {
            widgets::text_ink_left(
                p,
                Rect::from_min_max(pos2(left, card.min.y + 8.0), pos2(right - 80.0, card.min.y + 30.0)),
                tr(lang, "更新失败", "Update failed"),
                theme::text_body_medium(),
                theme::danger_fg(),
                f32::INFINITY,
            );
            widgets::text_ink_left(
                p,
                Rect::from_min_max(pos2(left, card.min.y + 32.0), pos2(right - 80.0, card.min.y + 54.0)),
                tr(
                    lang,
                    "已记录到下方错误日志，可重试或稍后自动重试",
                    "Logged below; retry now or it will retry later",
                ),
                theme::text_sub(),
                theme::text_dim(),
                f32::INFINITY,
            );
            let btn = Rect::from_min_size(
                pos2(right - 68.0, card.min.y + 18.0),
                vec2(68.0, 32.0),
            );
            about_button(
                ui,
                btn,
                "update-retry",
                tr(lang, "重试", "Retry"),
                widgets::ButtonVariant::Secondary,
                actions,
                SettingsAction::CheckUpdate,
            );
        }
        AutoUpdateState::Checking | AutoUpdateState::Installing => {
            let text = if matches!(view.update_state, AutoUpdateState::Checking) {
                tr(lang, "正在检查更新…", "Checking for updates…")
            } else {
                tr(lang, "正在安装更新…", "Installing update…")
            };
            widgets::text_ink_left(
                p,
                Rect::from_min_max(
                    pos2(left, card.min.y),
                    pos2(right, card.max.y),
                ),
                text,
                theme::text_body_medium(),
                theme::text_dim(),
                f32::INFINITY,
            );
        }
        AutoUpdateState::Disabled | AutoUpdateState::Idle => {}
    }
}

/// 固定矩形按钮：绘制与命中用同一份 `rect`（页面是绝对布局，不能走 `ui.add`）。
fn about_button(
    ui: &mut Ui,
    rect: Rect,
    id: &'static str,
    text: &str,
    variant: widgets::ButtonVariant,
    actions: &mut Vec<SettingsAction>,
    action: SettingsAction,
) {
    let resp = ui
        .interact(rect, ui.scope_id().with(("about-btn", id)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let state = widgets::resolve_state(
        true,
        resp.is_pointer_button_down_on(),
        resp.hovered(),
    );
    widgets::paint_button(
        ui.painter(),
        rect,
        text,
        variant,
        widgets::ButtonSize::Sm,
        state,
        resp.has_focus(),
    );
    if resp.clicked() {
        actions.push(action);
    }
}

/// 8pt 高圆角进度条。
fn paint_progress_bar(p: &Painter, rect: Rect, pct: f32) {
    p.rect_filled(rect, cr(4), theme::slider_track());
    let w = rect.width() * pct.clamp(0.0, 1.0);
    if w > 0.5 {
        p.rect_filled(
            Rect::from_min_size(rect.min, vec2(w, rect.height())),
            cr(4),
            theme::accent(),
        );
    }
}

/// 单行右对齐文字的超长省略（用真实排版宽度判断，避免折行压到下一行）。
fn ellipsize_value(
    p: &Painter,
    text: &str,
    max_w: f32,
    font: egui::FontId,
    color: Color32,
) -> String {
    widgets::ellipsize(text, max_w, |s| {
        p.layout_no_wrap(s.to_owned(), font.clone(), color).size().x
    })
}
