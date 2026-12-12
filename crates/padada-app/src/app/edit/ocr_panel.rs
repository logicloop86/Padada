//! OCR 结果面板：可编辑文本、复制、钉住；钉住后是一个可拖动的浮动文本块。
//!
//! 面板不抢焦点、不阻塞画布操作；只有点进文本框时才开始编辑。

use crate::app::App;
use egui::RichText;

/// OCR 面板持有的可编辑文本。
pub(crate) struct OcrPanel {
    pub(crate) text: String,
}

impl App {
    pub(crate) fn show_ocr_panel(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;

        let mut open = true;
        let mut close_clicked = false;
        let mut copy = false;
        let mut pin = false;
        if let Some(panel) = self.ocr_panel.as_mut() {
            egui::Window::new(padada_core::i18n::tr(lang, "识别结果", "OCR result"))
                .id(egui::Id::unique("padada-ocr-panel"))
                .default_size([440.0, 300.0])
                .default_pos(ctx.content_rect().center() - egui::vec2(220.0, 150.0))
                .resizable(true)
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut panel.text)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(8)
                                    .hint_text(padada_core::i18n::tr(
                                        lang,
                                        "识别结果可编辑",
                                        "Recognition text is editable",
                                    )),
                            );
                        });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(padada_core::i18n::tr(lang, "复制", "Copy"))
                            .clicked()
                        {
                            copy = true;
                        }
                        if ui
                            .button(padada_core::i18n::tr(lang, "钉住", "Pin"))
                            .clicked()
                        {
                            pin = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(padada_core::i18n::tr(lang, "关闭", "Close"))
                                .clicked()
                            {
                                close_clicked = true;
                            }
                        });
                    });
                });
        }
        if close_clicked {
            open = false;
        }
        if !open {
            self.ocr_panel = None;
        }
        if copy {
            if let Some(panel) = self.ocr_panel.as_ref() {
                match padada_platform::clipboard::copy_text(&panel.text) {
                    Ok(()) => {
                        self.debug_log(&format!(
                            "ocr copy chars={}",
                            panel.text.chars().count()
                        ));
                        self.toast_copied(padada_core::i18n::tr(lang, "已复制识别文字", "OCR text copied"));
                    }
                    Err(e) => self.toast(format!(
                        "{}：{e}",
                        padada_core::i18n::tr(lang, "复制失败", "Copy failed")
                    )),
                }
            }
        }
        if pin {
            if let Some(panel) = self.ocr_panel.take() {
                self.pinned_ocr = Some(panel.text);
                self.debug_log("ocr pinned text");
                self.toast(padada_core::i18n::tr(lang, "已钉住识别文字", "OCR text pinned"));
            }
        }

        // 钉住的文本块：独立的可拖动浮窗，不写入画布，不改变导出图。
        if let Some(text) = self.pinned_ocr.clone() {
            let mut pinned_open = true;
            let mut pinned_close = false;
            let mut pinned_copy = false;
            egui::Window::new(padada_core::i18n::tr(lang, "已钉住的文字", "Pinned OCR text"))
                .id(egui::Id::unique("padada-ocr-pinned"))
                .default_pos(egui::pos2(140.0, 140.0))
                .default_size([360.0, 200.0])
                .resizable(true)
                .collapsible(false)
                .open(&mut pinned_open)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                        ui.label(RichText::new(&text).monospace());
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .button(padada_core::i18n::tr(lang, "复制", "Copy"))
                            .clicked()
                        {
                            pinned_copy = true;
                        }
                        if ui
                            .button(padada_core::i18n::tr(lang, "关闭", "Close"))
                            .clicked()
                        {
                            pinned_close = true;
                        }
                    });
                });
            if pinned_copy {
                match padada_platform::clipboard::copy_text(&text) {
                    Ok(()) => self.toast_copied(padada_core::i18n::tr(
                        lang,
                        "已复制识别文字",
                        "OCR text copied",
                    )),
                    Err(e) => self.toast(format!(
                        "{}：{e}",
                        padada_core::i18n::tr(lang, "复制失败", "Copy failed")
                    )),
                }
            }
            if pinned_close {
                pinned_open = false;
            }
            if !pinned_open {
                self.pinned_ocr = None;
            }
        }
    }
}
