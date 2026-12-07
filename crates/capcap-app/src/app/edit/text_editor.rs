//! 文字输入浮层：贴近标注锚点的单行输入框。

use capcap_core::AnnotationKind;
use capcap_ui::editor::EditorFrame;
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{Color32, Context, Id, Key, Order};

use crate::app::App;

impl App {
    pub(crate) fn text_editor_ui(&mut self, ctx: &Context, frame: &EditorFrame) {
        let Some(editor) = &mut self.text_editor else { return };
        let Some(doc) = &mut self.doc else { return };
        let Some(ann) = doc.get(editor.id) else {
            self.text_editor = None;
            return;
        };
        let Some(anchor) = ann.points.first().copied() else { return };

        let map = ImageMap::new(frame.image_rect.min, frame.spx);
        let pos = map.to_screen(anchor);
        let id = editor.id;
        let mut commit = false;

        egui::Area::new(Id::unique(("text-editor", id)))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(0x1C, 0x1C, 0x1E))
                    .corner_radius(egui::CornerRadius::same(6))
                    .stroke(egui::Stroke::new(1.0_f32, theme::toolbar_border()))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        let resp = ui.add_sized(
                            [200.0, 24.0],
                            egui::TextEdit::singleline(&mut editor.buffer)
                                .hint_text("输入文字")
                                .font(egui::FontId::proportional(14.0)),
                        );
                        if !editor.focus {
                            resp.request_focus();
                            editor.focus = true;
                        }
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            commit = true;
                        }
                    });
            });

        if commit {
            if let Some(a) = doc.get_mut(id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = editor.buffer.clone();
                }
            }
            self.preview_dirty = true;
            self.text_editor = None;
        }
    }
}
