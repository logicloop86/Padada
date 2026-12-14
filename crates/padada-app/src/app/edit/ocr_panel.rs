//! OCR 结果面板与钉住的文字块。
//!
//! 面板是无标题栏的 padada 浮窗（主题色/自绘顶栏）；钉住的文字是独立的置顶子视口，
//! 退出编辑后仍然驻留，可拖动、可单独关闭。两者都不写入画布，也不改变导出图。

use crate::app::App;
use egui::{Color32, RichText};
use padada_ui::{theme, widgets};

/// OCR 面板持有的可编辑文本。
pub(crate) struct OcrPanel {
    pub(crate) text: String,
    /// 命中的 OCR 来源（本机/具体 provider）。
    pub(crate) source: Option<String>,
}

pub(crate) fn popover_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::bg_popover())
        .stroke(egui::Stroke::new(1.0, theme::border_popover()))
        .corner_radius(theme::cr(14))
        .inner_margin(16.0)
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: if theme::is_dark() {
                Color32::from_black_alpha(72)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 26)
            },
        })
}

impl App {
    pub(crate) fn show_ocr_panel(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let mut pos = self.ocr_panel_pos.unwrap_or_else(|| {
            let full = ctx.content_rect();
            egui::pos2(
                (full.right() - 460.0 - 28.0).max(full.left() + 24.0),
                (full.center().y - 160.0).max(full.top() + 24.0),
            )
        });

        let mut open = true;
        let mut close_clicked = false;
        let mut copy = false;
        let mut export = false;
        let mut translate_clicked = false;
        let mut pin = false;
        let mut panel_rect = None;
        if let Some(panel) = self.ocr_panel.as_mut() {
            // 面板内快捷键：Ctrl+Enter 直接钉住（不必精确点按钮）。
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
                pin = true;
            }
            let title = padada_core::i18n::tr(lang, "识别结果", "OCR result");
            let count = format!(
                "{} {}",
                panel.text.chars().count(),
                padada_core::i18n::tr(lang, "字", "chars")
            );
            let shown = egui::Window::new(title)
                .id(egui::Id::unique("padada-ocr-panel"))
                .title_bar(false)
                .resizable(false)
                .movable(false)
                .current_pos(pos)
                .default_size([460.0, 320.0])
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
                        if let Some(source) = panel.source.as_deref() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(source)
                                    .size(12.0)
                                    .color(theme::text_secondary()),
                            );
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(count)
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
                    ui.add_space(8.0);
                    let text_frame = egui::Frame::NONE
                        .fill(theme::bg_input())
                        .corner_radius(theme::cr(6))
                        .inner_margin(8.0);
                    let frame_resp = text_frame.show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(190.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut panel.text)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(8)
                                        .hint_text(padada_core::i18n::tr(
                                            lang,
                                            "识别结果可编辑",
                                            "Recognition text is editable",
                                        )),
                                )
                            })
                            .inner
                    });
                    let text_resp = frame_resp.inner;
                    let outer = frame_resp.response.rect;
                    let (stroke_w, stroke_color) = if text_resp.has_focus() {
                        (1.5, theme::border_focus())
                    } else {
                        (1.0, theme::border_input())
                    };
                    ui.painter().rect_stroke(
                        outer,
                        theme::cr(6),
                        egui::Stroke::new(stroke_w, stroke_color),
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
                            padada_core::i18n::tr(lang, "导出 TXT", "Export TXT"),
                            widgets::ButtonVariant::Secondary,
                            widgets::ButtonSize::Sm,
                            true,
                        )
                        .clicked()
                        {
                            export = true;
                        }
                        if widgets::button_enabled(
                            ui,
                            padada_core::i18n::tr(lang, "翻译", "Translate"),
                            widgets::ButtonVariant::Secondary,
                            widgets::ButtonSize::Sm,
                            true,
                        )
                        .clicked()
                        {
                            translate_clicked = true;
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
                panel_rect = Some(inner.response.rect);
            }
        }
        self.ocr_panel_rect = panel_rect;
        self.ocr_panel_pos = Some(pos);

        if close_clicked {
            open = false;
            ctx.request_repaint();
        }
        if !open {
            self.ocr_panel = None;
            self.ocr_panel_rect = None;
        }
        if copy {
            if let Some(panel) = self.ocr_panel.as_ref() {
                match padada_platform::clipboard::copy_text(&panel.text) {
                    Ok(()) => {
                        self.debug_log(&format!(
                            "ocr copy chars={}",
                            panel.text.chars().count()
                        ));
                        self.toast_copied(padada_core::i18n::tr(
                            lang,
                            "已复制识别文字",
                            "OCR text copied",
                        ));
                    }
                    Err(e) => self.toast(format!(
                        "{}：{e}",
                        padada_core::i18n::tr(lang, "复制失败", "Copy failed")
                    )),
                }
            }
        }
        if export {
            if let Some(panel) = self.ocr_panel.as_ref() {
                let text = panel.text.clone();
                self.export_text_file(ctx, text, "padada-ocr");
            }
        }
        if translate_clicked {
            if let Some(panel) = self.ocr_panel.take() {
                self.ocr_panel_rect = None;
                self.start_translate_text(ctx, &panel.text);
            }
        }
        if pin {
            if let Some(panel) = self.ocr_panel.take() {
                self.ocr_panel_rect = None;
                self.pin_text(ctx, &panel.text);
                self.debug_log("ocr pinned text");
            }
        }
    }
}
