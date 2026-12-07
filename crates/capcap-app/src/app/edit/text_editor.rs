//! 文字输入浮层：贴近标注锚点的单行输入框。
//!
//! 提交规则（与真机一致）：回车提交；**点输入框以外的任何地方也提交**。
//! 提交后的那次点击不再落到画布上，否则"点空白提交"会顺手又新建一个空文字。

use capcap_core::AnnotationKind;
use capcap_ui::editor::EditorFrame;
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{Color32, Context, Id, Key, Order};

use crate::app::App;

impl App {
    /// 把输入框内容写回标注并关闭浮层。空内容视为取消，直接删掉这条标注。
    pub(crate) fn commit_text_edit(&mut self) {
        let Some(editor) = self.text_editor.take() else { return };
        let text = editor.buffer;
        if let Some(doc) = self.doc.as_mut() {
            if text.trim().is_empty() {
                doc.remove(editor.id);
                if self.selected == Some(editor.id) {
                    self.selected = None;
                }
            } else if let Some(a) = doc.get_mut(editor.id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = text;
                }
            }
        }
        self.preview_dirty = true;
    }

    pub(crate) fn text_editor_ui(&mut self, ctx: &Context, frame: &EditorFrame) {
        let Some(id) = self.text_editor.as_ref().map(|e| e.id) else { return };
        let Some(anchor) = self
            .doc
            .as_ref()
            .and_then(|d| d.get(id))
            .and_then(|a| a.points.first().copied())
        else {
            self.text_editor = None;
            return;
        };

        let map = ImageMap::new(frame.image_rect.min, frame.spx);
        let pos = map.to_screen(anchor);
        let mut commit = false;
        let mut area_rect = None;

        // 借用只覆盖绘制这一段：下面提交要拿 `self` 的可变借用。
        {
            let Some(editor) = self.text_editor.as_mut() else { return };
            egui::Area::new(Id::unique(("text-editor", id)))
                .order(Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    let inner = egui::Frame::NONE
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
                            // 每帧确认一次真正的焦点：首帧 `request_focus` 可能还没生效，
                            // 只看自己的布尔标记会永久错过焦点，表现为"打字没反应"。
                            if !resp.has_focus() {
                                resp.request_focus();
                            }
                            if ui.input(|i| i.key_pressed(Key::Enter)) {
                                commit = true;
                            }
                        });
                    area_rect = Some(inner.response.rect);
                });
        }

        // 记住浮层矩形：下一帧 `editor_input` 用它判断"这一下点在框外"。
        if let Some(r) = area_rect {
            if let Some(editor) = self.text_editor.as_mut() {
                editor.rect = Some(r);
            }
        }
        if commit {
            self.commit_text_edit();
        }
    }
}
