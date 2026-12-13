//! 翻译结果面板：源文摘要 + 可编辑译文、复制、钉住、关闭。
//!
//! 视觉复用 OCR 结果面板的 padada popover 皮肤；不写入画布。

use crate::app::App;
use crate::app::edit::ocr_panel::popover_frame;
use egui::RichText;
use padada_ui::{theme, widgets};

pub(crate) struct TranslatePanel {
    pub(crate) source: String,
    pub(crate) result: String,
    pub(crate) dictionary: bool,
}

impl App {
    pub(crate) fn show_translate_panel(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        // 翻译面板有自己的位置；只在它存在时读写，绝不碰 OCR 面板的 pos。
        let default_pos = || {
            let full = ctx.content_rect();
            egui::pos2(
                (full.right() - 460.0 - 28.0).max(full.left() + 24.0),
                (full.center().y - 160.0).max(full.top() + 24.0),
            )
        };
        let mut pos = self.translate_panel_pos.unwrap_or_else(|| {
            if self.ocr_panel.is_some() {
                self.ocr_panel_pos
                    .map(|p| egui::pos2(p.x, p.y + 336.0))
                    .unwrap_or_else(default_pos)
            } else {
                default_pos()
            }
        });
        let mut open = true;
        let mut close_clicked = false;
        let mut copy = false;
        let mut pin = false;
        let mut rect = None;
        if let Some(panel) = self.translate_panel.as_mut() {
            let title = if panel.dictionary {
                padada_core::i18n::tr(lang, "词典", "Dictionary")
            } else {
                padada_core::i18n::tr(lang, "翻译结果", "Translation")
            };
            let shown = egui::Window::new(title)
                .id(egui::Id::unique("padada-translate-panel"))
                .title_bar(false)
                .resizable(false)
                .movable(false)
                .current_pos(pos)
                .default_size([460.0, 360.0])
                .frame(popover_frame())
                .show(ctx, |ui| {
                    let header = ui.horizontal(|ui| {
                        let title_resp = ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .size(15.0)
                                    .strong()
                                    .color(theme::text_primary()),
                            )
                            .sense(egui::Sense::drag())
                            .selectable(false),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                panel.result.chars().count(),
                                padada_core::i18n::tr(lang, "字", "chars")
                            ))
                            .size(12.0)
                            .color(theme::text_secondary()),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×")
                                                .size(16.0)
                                                .color(theme::text_secondary()),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    close_clicked = true;
                                }
                            },
                        );
                        title_resp
                    });
                    if header.inner.dragged() {
                        pos += header.inner.drag_delta();
                    }
                    ui.add_space(6.0);
                    // 源文只读摘要，避免长选区把面板撑爆。
                    let mut lines: Vec<String> = panel
                        .source
                        .lines()
                        .take(2)
                        .map(str::to_owned)
                        .collect();
                    if panel.source.lines().count() > 2 {
                        if let Some(last) = lines.last_mut() {
                            last.push('…');
                        }
                    }
                    let src: String = lines.join("\n").chars().take(160).collect();
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}：{}",
                                padada_core::i18n::tr(lang, "原文", "Source"),
                                src
                            ))
                            .size(12.0)
                            .color(theme::text_secondary()),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    let text_frame = egui::Frame::NONE
                        .fill(theme::bg_input())
                        .corner_radius(theme::cr(6))
                        .inner_margin(8.0);
                    let frame_resp = text_frame.show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut panel.result)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(9),
                                )
                            })
                            .inner
                    });
                    let text_resp = frame_resp.inner;
                    let outer = frame_resp.response.rect;
                    let (w, c) = if text_resp.has_focus() {
                        (1.5, theme::border_focus())
                    } else {
                        (1.0, theme::border_input())
                    };
                    ui.painter().rect_stroke(
                        outer,
                        theme::cr(6),
                        egui::Stroke::new(w, c),
                        egui::StrokeKind::Inside,
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if widgets::button_enabled(
                            ui,
                            padada_core::i18n::tr(lang, "复制", "Copy"),
                            widgets::ButtonVariant::Primary,
                            widgets::ButtonSize::Sm,
                            true,
                        )
                        .clicked()
                        {
                            copy = true;
                        }
                        if widgets::button_enabled(
                            ui,
                            padada_core::i18n::tr(lang, "钉住", "Pin"),
                            widgets::ButtonVariant::Secondary,
                            widgets::ButtonSize::Sm,
                            true,
                        )
                        .clicked()
                        {
                            pin = true;
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if widgets::button_enabled(
                                    ui,
                                    padada_core::i18n::tr(lang, "关闭", "Close"),
                                    widgets::ButtonVariant::Ghost,
                                    widgets::ButtonSize::Sm,
                                    true,
                                )
                                .clicked()
                                {
                                    close_clicked = true;
                                }
                            },
                        );
                    });
                });
            if let Some(inner) = shown {
                rect = Some(inner.response.rect);
            }
        }
        self.translate_panel_rect = rect;
        if self.translate_panel.is_some() {
            self.translate_panel_pos = Some(pos);
        }
        if close_clicked {
            open = false;
            ctx.request_repaint();
        }
        if !open {
            self.translate_panel = None;
            self.translate_panel_rect = None;
            self.translate_panel_pos = None;
        }
        if copy {
            if let Some(panel) = self.translate_panel.as_ref() {
                match padada_platform::clipboard::copy_text(&panel.result) {
                    Ok(()) => self.toast_copied(padada_core::i18n::tr(
                        lang,
                        "已复制译文",
                        "Translation copied",
                    )),
                    Err(e) => self.toast(format!(
                        "{}：{e}",
                        padada_core::i18n::tr(lang, "复制失败", "Copy failed")
                    )),
                }
            }
        }
        if pin {
            if let Some(panel) = self.translate_panel.take() {
                self.translate_panel_rect = None;
                self.pin_text(ctx, &panel.result);
            }
        }
    }
}
