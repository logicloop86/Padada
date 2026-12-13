//! 关于页：应用卡 / 信息列表 / 错误日志卡。

use padada_core::brand;
use padada_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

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
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 380.0), Sense::hover());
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
    let update_value = if let Some((got, total)) = view.update_progress {
        if total > 0 { format!("下载中 {:.0}%", got as f32 * 100.0 / total as f32) } else { "下载中…".into() }
    } else if view.update_status.is_empty() {
        tr(lang, "检查更新", "Check for updates").to_owned()
    } else {
        view.update_status.to_owned()
    };
    let rows: [(&str, String); 3] = [
        (tr(lang, "版本", "Version"), format!("v{}", view.version)),
        (tr(lang, "数据目录", "Data folder"), view.data_dir.to_owned()),
        (tr(lang, "检查更新", "Check for updates"), update_value),
    ];
    let rows_h = 49.0 + ROW_H * (rows.len() as f32 - 1.0);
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
        widgets::text_ink_right(
            &p,
            Rect::from_min_max(pos2(x0 + 130.0, cy - 6.0), pos2(x0 + w - 15.0, cy + 10.0)),
            value,
            theme::text_body(),
            theme::text_dim(),
            w - 130.0 - 15.0,
        );
        // 版本 / 数据目录整行可点：复制版本信息 / 打开数据目录。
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
            widgets::text_ink_right(
                &p,
                Rect::from_min_max(pos2(x0 + 130.0, cy - 6.0), pos2(x0 + w - 15.0, cy + 10.0)),
                value,
                theme::text_body(),
                theme::text_secondary(),
                w - 130.0 - 15.0,
            );
        }
        if resp.clicked() {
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
                actions.push(SettingsAction::CheckUpdate);
            }
        }
    }

    // ---- 错误日志卡
    let c3 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP + rows_h + 2.0 + 15.0), vec2(w, 47.0));
    widgets::paint_card(&p, c3, crate::layout::grid::RADIUS_LG);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 180.0, c3.center().y + 12.0)),
        tr(lang, "错误日志", "Error log"),
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_right(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 24.0, c3.center().y + 10.0)),
        tr(lang, "暂无错误日志", "No errors yet"),
        theme::text_body(),
        theme::text_dim(),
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

    if let Some(info) = view.update_info {
        // 遮罩必须是**独立 Area**（Order::Middle），且在本帧的 Window 之前创建：
        // - 用 `layer_painter(Foreground)` 会盖住 Window（旧 bug）；
        // - 用 `layer_painter(Middle)` 又不在 `areas.order()` 里，会被排到 Window 之后；
        // 只有 Area 才能稳定地排在同为 Middle 的 Window 之下。
        // 覆盖 `ctx.content_rect()` 而不是 `ui.max_rect()`：后者只是滚动内容列，
        // 底部「关于」卡片会从遮罩边缘直穿出来。
        egui::Area::new(egui::Id::unique("update-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                let screen = ui.ctx().content_rect();
                // 先占据整屏，保证 Area 的裁剪矩形是整屏（否则只画不占地时
                // Area 的 min_rect 仍是 0×0，遮罩会被裁掉）。
                ui.allocate_rect(screen, Sense::hover());
                ui.painter().rect_filled(screen, 0, crate::theme::bg_scrim());
            });
        let frame = egui::Frame::new()
            .fill(crate::theme::bg_popover())
            .stroke(egui::Stroke::new(1.0, crate::theme::border_popover()))
            .corner_radius(crate::theme::cr(12))
            .inner_margin(24);
        egui::Window::new(tr(lang, "发现新版本", "Update available"))
            .fixed_size([400.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .frame(frame)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                let title = format!("v{}", info.version);
                widgets::text_ink_left(ui.painter(), egui::Rect::from_min_size(ui.cursor().min, egui::vec2(400.0, 20.0)), &title, theme::text_section(), theme::text(), f32::INFINITY);
                ui.add_space(24.0);
                if !info.notes.is_empty() {
                    let job = update_notes_job(&info.notes, ui.available_width());
                    ui.add(egui::Label::new(job).wrap());
                    ui.add_space(20.0);
                }
                if let Some((got, total)) = view.update_progress {
                    let pct = if total > 0 { (got as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                    // 状态文案左、百分比右；下面是 8pt 圆角轨道 + 主色填充，
                    // 不在细条里塞文字（审计 P0-4）。
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "正在下载更新…", "Downloading update…"))
                                .font(theme::text_sub())
                                .color(theme::text_secondary()),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}%", (pct * 100.0).round() as i32))
                                        .font(theme::text_sub())
                                        .color(theme::text_secondary()),
                                );
                            },
                        );
                    });
                    ui.add_space(8.0);
                    paint_update_progress(ui, pct);
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::button(ui, tr(lang, "取消", "Cancel"), widgets::ButtonVariant::Secondary, widgets::ButtonSize::Md).clicked() {
                            actions.push(SettingsAction::CancelUpdate);
                        }
                    });
                } else {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::button(ui, tr(lang, "立即更新", "Update now"), widgets::ButtonVariant::Primary, widgets::ButtonSize::Md).clicked() {
                            actions.push(SettingsAction::InstallUpdate);
                        }
                        ui.add_space(8.0);
                        if widgets::button(ui, tr(lang, "稍后", "Later"), widgets::ButtonVariant::Secondary, widgets::ButtonSize::Md).clicked() {
                            actions.push(SettingsAction::LaterUpdate);
                        }
                    });
                }
            });
    }
}

/// 更新下载进度条：8pt 高圆角轨道 + 主色填充（全宽，不塞文字）。
fn paint_update_progress(ui: &mut Ui, pct: f32) {
    const H: f32 = 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::hover());
    let p = ui.painter();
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

/// 更新日志正文的排版：正文 13pt（`text_body`）+ 行高 20px（约 1.54x）。
///
/// 用裸 `ui.label` 时 egui 走西文紧凑行距（~1.2x），中文多行会贴在一起；
/// 统一在这里给 `TextFormat::line_height`，避免调用处各写一份。
fn update_notes_job(text: &str, max_width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width;
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: theme::text_body(),
            color: theme::text_secondary(),
            line_height: Some(20.0),
            ..Default::default()
        },
    );
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_notes_use_body_13_and_20px_leading() {
        let job = update_notes_job("修复若干问题", 300.0);
        assert_eq!(job.wrap.max_width, 300.0);
        assert_eq!(job.sections.len(), 1);
        let f = &job.sections[0].format;
        assert_eq!(f.font_id.size, theme::size::BODY);
        assert_eq!(f.line_height, Some(20.0));
        assert_eq!(f.color, theme::text_secondary());
    }
}
