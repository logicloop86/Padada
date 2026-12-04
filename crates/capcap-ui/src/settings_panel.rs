//! 设置窗口。
//!
//! 结构与 capcap 一致：左侧分组导航（通用 / 快捷键 / 历史 / 关于），右侧内容卡片。
//! 这里用标准控件而不是自绘，是因为设置页信息密度高，标准控件更稳、更可访问。

use std::collections::HashMap;

use capcap_core::i18n::tr;
use capcap_core::{Lang, Settings};
use egui::{Color32, RichText, Ui};

use crate::theme::{self, cr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    History,
    About,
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
}

pub struct SettingsView<'a> {
    pub settings: &'a mut Settings,
    pub history: &'a [capcap_core::HistoryEntry],
    pub thumbs: &'a HashMap<String, egui::TextureHandle>,
    pub tab: &'a mut SettingsTab,
    pub version: &'a str,
    pub data_dir: &'a str,
}

pub fn show(ui: &mut Ui, view: &mut SettingsView) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    let lang = view.settings.lang;

    let side_w = 186.0;
    let side_rect = egui::Rect::from_min_size(full.min, egui::vec2(side_w, full.height()));
    let painter = ui.painter_at(full);
    painter.rect_filled(side_rect, cr(0), Color32::from_rgb(0x18, 0x18, 0x1A));
    painter.line_segment(
        [
            egui::pos2(side_rect.max.x, side_rect.min.y),
            egui::pos2(side_rect.max.x, side_rect.max.y),
        ],
        egui::Stroke::new(1.0, theme::STROKE_SUBTLE),
    );

    // 侧栏：应用名 + 分组
    painter.text(
        egui::pos2(side_rect.min.x + 18.0, side_rect.min.y + 20.0),
        egui::Align2::LEFT_TOP,
        "ccWin",
        theme::font(17.0),
        theme::TEXT,
    );
    painter.text(
        egui::pos2(side_rect.min.x + 18.0, side_rect.min.y + 42.0),
        egui::Align2::LEFT_TOP,
        tr(lang, "截图 · 标注 · 贴图", "Capture · Annotate · Pin"),
        theme::font(11.0),
        theme::TEXT_DIM,
    );

    let tabs = [
        (SettingsTab::General, tr(lang, "通用", "General")),
        (SettingsTab::History, tr(lang, "历史记录", "History")),
        (SettingsTab::About, tr(lang, "关于", "About")),
    ];
    let mut ty = side_rect.min.y + 78.0;
    for (tab, label) in tabs {
        let rect = egui::Rect::from_min_size(
            egui::pos2(side_rect.min.x + 10.0, ty),
            egui::vec2(side_w - 20.0, 32.0),
        );
        let selected = *view.tab == tab;
        let resp = ui.interact(rect, ui.scope_id().with(("tab", label)), egui::Sense::click());
        if selected {
            painter.rect_filled(rect, cr(8), theme::TILE_ACTIVE);
        } else if resp.hovered() {
            painter.rect_filled(rect, cr(8), theme::TILE_HOVER);
        }
        painter.text(
            egui::pos2(rect.min.x + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            theme::font(13.0),
            if selected { theme::TEXT } else { theme::TEXT_DIM },
        );
        if resp.clicked() {
            *view.tab = tab;
        }
        ty += 36.0;
    }

    painter.text(
        egui::pos2(side_rect.min.x + 18.0, side_rect.max.y - 34.0),
        egui::Align2::LEFT_CENTER,
        format!("v{} · MIT", view.version),
        theme::font(11.0),
        theme::TEXT_DIM,
    );

    // 内容区
    let content = egui::Rect::from_min_max(
        egui::pos2(side_rect.max.x + 24.0, full.min.y + 20.0),
        egui::pos2(full.max.x - 24.0, full.max.y - 20.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content)
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    child.spacing_mut().item_spacing.y = 10.0;

    match view.tab {
        SettingsTab::General => general(&mut child, view, &mut actions),
        SettingsTab::History => history_tab(&mut child, view, &mut actions),
        SettingsTab::About => about(&mut child, view),
    }

    actions
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(11.0).color(theme::TEXT_DIM));
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let bg = Color32::from_rgb(0x24, 0x24, 0x27);
    egui::Frame::new()
        .fill(bg)
        .corner_radius(cr(10))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn general(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    ui.label(RichText::new(tr(lang, "通用", "General")).size(18.0).strong());

    section(ui, tr(lang, "外观", "Appearance"));
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr(lang, "语言", "Language"));
            ui.add_space(12.0);
            let mut selected = view.settings.lang;
            egui::ComboBox::from_id_salt("lang")
                .selected_text(selected.label())
                .show_ui(ui, |ui| {
                    for l in Lang::all() {
                        if ui.selectable_value(&mut selected, l, l.label()).clicked() {
                            // 立即生效
                        }
                    }
                });
            if selected != view.settings.lang {
                view.settings.lang = selected;
                actions.push(SettingsAction::Lang(selected));
            }
        });
        ui.add_space(4.0);
        ui.checkbox(
            &mut view.settings.show_size_label,
            tr(lang, "选区显示尺寸标签", "Show size label"),
        );
        ui.checkbox(
            &mut view.settings.copy_toast,
            tr(lang, "复制成功提示", "Copy confirmation toast"),
        );
    });

    section(ui, tr(lang, "捕捉", "Capture"));
    card(ui, |ui| {
        ui.checkbox(
            &mut view.settings.magnifier,
            tr(lang, "显示放大镜镜片", "Show magnifier lens"),
        );
        ui.horizontal(|ui| {
            ui.label(tr(lang, "放大倍率", "Magnification"));
            ui.add(egui::Slider::new(&mut view.settings.magnifier_zoom, 2.0..=16.0).fixed_decimals(0));
        });
        ui.checkbox(
            &mut view.settings.auto_start,
            tr(lang, "开机自动启动", "Launch at login"),
        );
    });

    section(ui, tr(lang, "保存", "Saving"));
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr(lang, "保存目录", "Save directory"));
            ui.add_space(8.0);
            let dir = view
                .settings
                .save_dir
                .clone()
                .unwrap_or_else(|| tr(lang, "图片\\ccWin（默认）", "Pictures\\ccWin (default)").to_string());
            ui.label(RichText::new(dir).color(theme::TEXT_DIM).size(12.0));
            if ui.button(tr(lang, "选择…", "Choose…")).clicked() {
                actions.push(SettingsAction::ChooseSaveDir);
            }
            if view.settings.save_dir.is_some() && ui.button(tr(lang, "恢复默认", "Reset")).clicked() {
                actions.push(SettingsAction::ResetSaveDir);
            }
        });
        ui.checkbox(
            &mut view.settings.ask_save_path,
            tr(lang, "每次保存前询问路径", "Ask for path before saving"),
        );
    });

    section(ui, tr(lang, "默认样式", "Defaults"));
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr(lang, "线宽", "Line width"));
            ui.add(egui::Slider::new(&mut view.settings.default_width, 1.0..=16.0).fixed_decimals(0));
        });
        ui.horizontal(|ui| {
            ui.label(tr(lang, "字号", "Font size"));
            ui.add(egui::Slider::new(&mut view.settings.default_font_size, 10.0..=100.0).fixed_decimals(0));
        });
    });
}

fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(lang, "历史记录", "History")).size(18.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr(lang, "清空", "Clear")).clicked() {
                actions.push(SettingsAction::ClearHistory);
            }
        });
    });

    ui.horizontal(|ui| {
        ui.checkbox(
            &mut view.settings.history_enabled,
            tr(lang, "保存历史", "Keep history"),
        );
        ui.add_space(12.0);
        ui.label(tr(lang, "保留条数", "Limit"));
        ui.add(egui::Slider::new(&mut view.settings.history_limit, 5..=100));
    });

    ui.add_space(4.0);

    if view.history.is_empty() {
        ui.label(RichText::new(tr(lang, "还没有截图记录", "No captures yet")).color(theme::TEXT_DIM));
        return;
    }

    let card_w = 172.0;
    let card_h = 132.0;
    let avail_w = ui.available_width().max(card_w);
    let per_row = ((avail_w + 12.0) / (card_w + 12.0)).floor().max(1.0) as usize;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for chunk in view.history.chunks(per_row) {
            ui.horizontal(|ui| {
                for entry in chunk {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(card_w, card_h),
                        egui::Sense::click(),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(rect, cr(8), Color32::from_rgb(0x24, 0x24, 0x27));
                    painter.rect_stroke(
                        rect,
                        cr(8),
                        egui::Stroke::new(1.0, theme::STROKE_SUBTLE),
                        egui::StrokeKind::Inside,
                    );
                    let thumb_rect = egui::Rect::from_min_max(
                        rect.min + egui::vec2(6.0, 6.0),
                        egui::pos2(rect.max.x - 6.0, rect.min.y + 96.0),
                    );
                    if let Some(tex) = view.thumbs.get(&entry.id) {
                        let ratio = thumb_rect.width() / thumb_rect.height();
                        let src_ratio = entry.width as f32 / entry.height.max(1) as f32;
                        let (w, h) = if src_ratio > ratio {
                            (thumb_rect.width(), thumb_rect.width() / src_ratio)
                        } else {
                            (thumb_rect.height() * src_ratio, thumb_rect.height())
                        };
                        let dst = egui::Rect::from_center_size(
                            thumb_rect.center(),
                            egui::vec2(w, h),
                        );
                        painter.image(
                            tex.id(),
                            dst,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    painter.text(
                        rect.min + egui::vec2(8.0, 104.0),
                        egui::Align2::LEFT_TOP,
                        entry.time_label(),
                        theme::font(10.5),
                        theme::TEXT_DIM,
                    );
                    painter.text(
                        rect.min + egui::vec2(8.0, 116.0),
                        egui::Align2::LEFT_TOP,
                        format!("{}×{}", entry.width, entry.height),
                        theme::font(10.5),
                        theme::TEXT_DIM,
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
            ui.add_space(4.0);
        }
    });
}

fn about(ui: &mut Ui, view: &SettingsView) {
    let lang = view.settings.lang;
    ui.label(RichText::new(tr(lang, "关于", "About")).size(18.0).strong());
    card(ui, |ui| {
        ui.label(RichText::new("ccWin").size(20.0).strong());
        ui.label(
            RichText::new(tr(
                lang,
                "Windows 上的双击 Ctrl 截图工具：截图、标注、贴图、历史，一条流水线。",
                "A Windows screenshot tool: double-tap Ctrl, capture, annotate, pin.",
            ))
            .color(theme::TEXT_DIM),
        );
        ui.add_space(6.0);
        ui.label(format!("{} {}", tr(lang, "版本", "Version"), view.version));
        ui.label(
            RichText::new(format!("{} {}", tr(lang, "数据目录", "Data dir"), view.data_dir))
                .color(theme::TEXT_DIM)
                .size(11.0),
        );
        ui.label(
            RichText::new(tr(lang, "MIT License · 无遥测 · 无订阅", "MIT License · No telemetry · No subscription"))
                .color(theme::TEXT_DIM)
                .size(11.0),
        );
    });
}