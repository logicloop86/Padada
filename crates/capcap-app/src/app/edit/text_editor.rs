//! 文字输入浮层：贴近标注锚点的单行输入框。

use capcap_core::i18n::tr;
use capcap_core::AnnotationKind;
use capcap_ui::editor::EditorFrame;
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{Color32, Context, Id, Key, Order};

use crate::app::App;

impl App {
    pub(crate) fn text_editor_ui(&mut self, ctx: &Context, frame: &EditorFrame) {
        let lang = self.settings.lang;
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
        let mut cancel = false;

        let area = egui::Area::new(Id::unique(("text-editor", id)))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(0x1C, 0x1C, 0x1E))
                    .corner_radius(egui::CornerRadius::same(6))
                    .stroke(egui::Stroke::new(1.0_f32, theme::toolbar_border()))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        let pointer_down = ui.input(|i| i.pointer.any_down());
                        let esc = ui.input(|i| i.key_pressed(Key::Escape));
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        let resp = ui
                            .horizontal(|ui| {
                                let resp = ui.add_sized(
                                    [150.0, 24.0],
                                    egui::TextEdit::singleline(&mut editor.buffer)
                                        .hint_text(tr(lang, "输入文字", "Text"))
                                        .font(egui::FontId::proportional(14.0)),
                                );
                                // Windows 的输入法会把回车标成 VK_PROCESSKEY 过滤掉
                                // （egui-winit 的既有行为），回车不一定能到达 UI，
                                // 所以给一个「完成」按钮兜底。
                                if ui
                                    .add_sized(
                                        [44.0, 24.0],
                                        egui::Button::new(tr(lang, "完成", "Done")),
                                    )
                                    .clicked()
                                {
                                    commit = true;
                                }
                                resp
                            })
                            .inner;

                        if esc {
                            cancel = true;
                        } else if enter {
                            commit = true;
                        } else if resp.has_focus() {
                            editor.got_focus = true;
                        } else if editor.got_focus {
                            // 拿到过焦点后又丢失（点画布别处 / 窗口失焦）→ 提交。
                            commit = true;
                        } else if !pointer_down {
                            // 放置文字的那次点击在按下帧创建输入框；如果同帧就请求焦点，
                            // 这次点击的「点空白处」会在释放帧把焦点清掉（实测输入框
                            // 永远收不到按键）。所以等指针抬起后再请求焦点。
                            resp.request_focus();
                        }
                    });
            });
        editor.rect = Some(area.response.rect);

        if commit {
            // 重编辑已有文字：先把旧内容记进撤销栈（新建时创建那一步已经快照过）。
            if !editor.is_new {
                doc.snapshot();
            }
            if editor.buffer.trim().is_empty() {
                // 空文字不留空标注。
                doc.remove(id);
            } else if let Some(a) = doc.get_mut(id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = editor.buffer.clone();
                }
            }
            self.preview_dirty = true;
            self.text_editor = None;
        } else if cancel {
            // Esc 取消输入：新建的文字标注直接丢弃；重编辑只放弃修改。
            if editor.is_new {
                doc.remove(id);
            }
            self.preview_dirty = true;
            self.text_editor = None;
        }
    }
}
