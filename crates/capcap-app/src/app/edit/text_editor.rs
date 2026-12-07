//! 文字输入浮层：贴近标注锚点的单行输入框。

use capcap_core::i18n::tr;
use capcap_core::AnnotationKind;
use capcap_ui::editor::EditorFrame;
use capcap_ui::layout::editor as EL;
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{pos2, Color32, Context, Id, Key, Order};

use crate::app::App;

const FIELD_FONT: f32 = 14.0;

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
        let anchor = map.to_screen(anchor);
        let id = editor.id;
        let field_id = Id::unique(("text-editor-field", id));
        let focused = ctx.memory(|m| m.has_focus(field_id));

        // 宽度随内容增长（贴着正在输入的文字走），空框按占位提示的宽度起步。
        let measure = if editor.buffer.is_empty() {
            tr(lang, "输入文字", "Text").to_string()
        } else {
            editor.buffer.clone()
        };
        let text_w = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                measure,
                egui::FontId::proportional(FIELD_FONT),
                theme::text(),
            )
            .size()
            .x
        });
        let field_w = (text_w + 24.0).clamp(EL::TEXT_FIELD_MIN_W, EL::TEXT_FIELD_MAX_W);

        // 浮层整体宽度已知，先夹进屏幕，别让靠边的文字把输入框推出窗口。
        let total_w = EL::TEXT_PAD as f32 * 2.0 + field_w + EL::TEXT_GAP + EL::TEXT_BTN_W;
        let screen = ctx.content_rect();
        let pos = pos2(
            anchor
                .x
                .clamp(screen.min.x + 8.0, (screen.max.x - total_w - 8.0).max(screen.min.x + 8.0)),
            anchor
                .y
                .clamp(screen.min.y + 8.0, (screen.max.y - 40.0).max(screen.min.y + 8.0)),
        );

        let mut commit = false;
        let mut cancel = false;

        let area = egui::Area::new(Id::unique(("text-editor", id)))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme::toolbar_bg())
                    .corner_radius(theme::cr(EL::TEXT_RADIUS))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if focused { theme::accent() } else { theme::toolbar_border() },
                    ))
                    .inner_margin(egui::Margin::symmetric(EL::TEXT_PAD, EL::TEXT_PAD_Y))
                    .show(ui, |ui| {
                        let pointer_down = ui.input(|i| i.pointer.any_down());
                        let esc = ui.input(|i| i.key_pressed(Key::Escape));
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        let resp = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = EL::TEXT_GAP;
                                // 去掉 egui 自带的输入框边框，整块底由外层 Frame 提供，
                                // 焦点态换成强调色描边，和工具栏同一套视觉。
                                let resp = ui.add_sized(
                                    [field_w, EL::TEXT_FIELD_H],
                                    egui::TextEdit::singleline(&mut editor.buffer)
                                        .id(field_id)
                                        .hint_text(tr(lang, "输入文字", "Text"))
                                        .font(egui::FontId::proportional(FIELD_FONT))
                                        .text_color(theme::text())
                                        .frame(egui::Frame::NONE)
                                        .margin(egui::Margin::symmetric(2, 3)),
                                );
                                // Windows 的输入法会把回车标成 VK_PROCESSKEY 过滤掉
                                // （egui-winit 的既有行为），回车不一定能到达 UI，
                                // 所以给一个「完成」按钮兜底。
                                let btn = egui::Button::new(
                                    egui::RichText::new(tr(lang, "完成", "Done"))
                                        .size(13.0)
                                        .color(Color32::WHITE),
                                )
                                .fill(theme::accent())
                                .corner_radius(theme::cr(6))
                                .min_size(egui::vec2(EL::TEXT_BTN_W, EL::TEXT_FIELD_H));
                                if ui.add(btn).clicked() {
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
