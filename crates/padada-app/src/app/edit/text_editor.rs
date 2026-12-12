//! 就地文字编辑：输入层与文字本体同字号、同颜色、无外框。
//!
//! 这里**不是**一个"输入框"：Area 透明、无描边、无内边距，TextEdit 的字体与
//! 基准位置和画布上的文字一致，所以双击/新建时看起来就是"光标直接落在那行字里"，
//! 不会再冒出第二个框。编辑期间先把标注自身文字清空（预览不再重复绘制），
//! 提交时再把缓冲区写回。

use padada_core::{AnnotationKind, Rect};
use padada_ui::editor::{self, EditorFrame};
use padada_ui::map::ImageMap;
use padada_ui::theme;
use egui::{Context, Id, Key, Order};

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
        let field_id = Id::unique(("text-editor-field", id));
        let font_px = ann.font_size;
        let color = ann.color;

        // 屏幕字号 = 标注字号（图片像素）× 显示倍率；颜色同标注。
        let font = (font_px * frame.spx).max(6.0);
        let text_color = theme::to_color(color);

        // 宽度贴着文字长（多留一个光标位），换行的横向滚动交给 TextEdit。
        let text_w = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                editor.buffer.clone(),
                egui::FontId::proportional(font),
                text_color,
            )
            .size()
            .x
        });
        // 光标另算一格宽度；再多留半格，否则末尾字形会被 TextEdit 的裁剪
        // 矩形切掉半边（实测苹方 "o" 的右半被切）。
        let caret_w = (font * 0.7).max(6.0);
        let max_w = (ctx.content_rect().max.x - pos.x - 8.0).max(caret_w * 2.0);
        let field_w = (text_w + caret_w * 2.0).clamp(caret_w * 2.0, max_w);

        let mut commit = false;
        let mut cancel = false;

        let area = egui::Area::new(Id::unique(("text-editor", id)))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let pointer_down = ui.input(|i| i.pointer.any_down());
                let esc = ui.input(|i| i.key_pressed(Key::Escape));
                // 纯 Enter 留给多行换行 / 输入法选词；Ctrl/Cmd+Enter 才提交。
                let enter = ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.command);
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut editor.buffer)
                        .id(field_id)
                        .desired_width(field_w)
                        .desired_rows(1)
                        .font(egui::FontId::proportional(font))
                        .text_color(text_color)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO),
                );
                let field_h = resp.rect.height();

                // 本帧按键是在上面这个 TextEdit 里才写进 buffer 的，所以绿框必须
                // 在**输入处理之后**按新文本重算：否则框永远慢一个字，光标露在框外
                // （用户实测）。框画在更低的 Middle 层，文字（Foreground）压在上面。
                let text_w_now = ui.ctx().fonts_mut(|f| {
                    f.layout_no_wrap(
                        editor.buffer.clone(),
                        egui::FontId::proportional(font),
                        text_color,
                    )
                    .size()
                    .x
                });
                let box_rect = egui::Rect::from_min_size(
                    pos,
                    egui::vec2((text_w_now + caret_w * 2.0).min(max_w), field_h),
                )
                // egui 画光标时会把矩形向四边各扩 1.5px（cursor_rect 里的 expand(1.5)），
                // 框再让 2px 才能把光标整个罩住。
                .expand(2.0);
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    Order::Middle,
                    Id::unique(("text-editor-box", id)),
                ));
                painter.rect_filled(box_rect.expand(3.0), 4.0, theme::tile_hover());
                let min = map.to_image(box_rect.min);
                editor::paint_selection_box(
                    &painter,
                    Rect::new(
                        min.x,
                        min.y,
                        box_rect.width() / map.scale,
                        box_rect.height() / map.scale,
                    ),
                    &|p| map.to_screen(p),
                );
                if resp.changed() {
                    // 本帧 TextEdit 的外壳还是旧宽度，补一帧让它按新文本重新布局，
                    // 免得最后一个字被自己的裁剪矩形切掉。
                    ui.ctx().request_repaint();
                }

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
                    // 放置文字的那次点击在按下帧创建浮层；同帧请求焦点会被
                    // 这次点击的释放帧清掉（实测输入层永远收不到按键），
                    // 所以等指针抬起后再请求焦点。
                    resp.request_focus();
                }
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
            // Esc 取消：新建的文字标注直接丢弃；重编辑恢复原文（编辑期间画布上
            // 已临时清空，不能只"放弃修改"）。
            if editor.is_new {
                doc.remove(id);
            } else if let Some(a) = doc.get_mut(id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = editor.original.clone();
                }
            }
            self.preview_dirty = true;
            self.text_editor = None;
        }
    }
}
