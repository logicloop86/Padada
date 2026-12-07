//! 标注编辑用例：指针作图、动作分发、文字输入浮层、编辑器视图。

use std::time::Duration;

use capcap_core::{AnnotationKind, Tool};
use capcap_platform::clipboard;
use capcap_ui::editor::{self, EditorAction, EditorFrame, EditorView};
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{pos2, Color32, Context, Id, Key, Order, Ui};

use super::{App, Drag};

/// 正在输入的文字标注。
pub(crate) struct TextEditor {
    pub(crate) id: u64,
    pub(crate) buffer: String,
    pub(crate) focus: bool,
}

impl App {
    // ------------------------------------------------------------------
    // 编辑输入
    // ------------------------------------------------------------------

    pub(crate) fn editor_input(&mut self, ctx: &Context, frame: &EditorFrame) {
        let map = ImageMap::new(frame.image_rect.min, frame.spx);
        let image_rect = frame.image_rect;
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let (pressed, down, released) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
            )
        });

        let tool = self.tool;
        let color = theme::to_rgba(self.color);
        let width = self.width;
        let font_size = self.font_size;
        let mut dirty = false;
        let mut sample: Option<[u8; 3]> = None;

        {
            let Some(doc) = self.doc.as_mut() else { return };

            if pressed {
                if let Some(p) = pointer {
                    if image_rect.contains(p) {
                        let ip = map.to_image(p);
                        match tool {
                            Tool::Select => {
                                let hit = doc.hit_test(ip, 4.0 / map.scale);
                                self.selected = hit;
                                if let Some(id) = hit {
                                    doc.snapshot();
                                    self.drag = Drag::MovingAnnotation { id, last: ip };
                                }
                            }
                            Tool::Eraser => {
                                doc.snapshot();
                                self.drag = Drag::Erasing;
                                if let Some(id) = doc.hit_test(ip, 4.0 / map.scale) {
                                    doc.remove(id);
                                    dirty = true;
                                }
                            }
                            Tool::Text => {
                                doc.snapshot();
                                if let Some(id) =
                                    doc.create(Tool::Text, vec![ip], color, width, font_size)
                                {
                                    self.text_editor = Some(TextEditor {
                                        id,
                                        buffer: String::new(),
                                        focus: false,
                                    });
                                    self.selected = Some(id);
                                }
                            }
                            Tool::Number => {
                                doc.snapshot();
                                doc.create(Tool::Number, vec![ip], color, width, font_size);
                                dirty = true;
                            }
                            Tool::Pen | Tool::Highlighter => {
                                doc.snapshot();
                                self.active_id = doc.create(tool, vec![ip], color, width, font_size);
                            }
                            _ => {
                                doc.snapshot();
                                let id = doc.create(tool, vec![ip, ip], color, width, font_size);
                                self.active_id = id;
                            }
                        }
                    }
                }
            }

            if down {
                if let Some(p) = pointer {
                    let ip = map.to_image(p);
                    match self.drag.clone() {
                        Drag::MovingAnnotation { id, last } => {
                            if let Some(a) = doc.get_mut(id) {
                                a.translate(ip.x - last.x, ip.y - last.y);
                            }
                            self.drag = Drag::MovingAnnotation { id, last: ip };
                        }
                        Drag::Erasing => {
                            if image_rect.contains(p) {
                                if let Some(id) = doc.hit_test(ip, 4.0 / map.scale) {
                                    doc.remove(id);
                                    dirty = true;
                                }
                            }
                        }
                        _ => {}
                    }

                    if let Some(id) = self.active_id {
                        if let Some(a) = doc.get_mut(id) {
                            if a.points.len() >= 2 {
                                a.points[1] = ip;
                            }
                            if matches!(a.kind, AnnotationKind::Pen | AnnotationKind::Highlighter) {
                                a.points.push(ip);
                            }
                        }
                    }
                }
            }

            if self.eyedropper && pressed {
                if let Some(p) = pointer {
                    if image_rect.contains(p) {
                        let ip = map.to_image(p);
                        sample = doc
                            .image
                            .get_pixel_checked(ip.x.max(0.0) as u32, ip.y.max(0.0) as u32)
                            .map(|px| [px[0], px[1], px[2]]);
                    }
                }
            }

            if released {
                if self.active_id.is_some() || matches!(self.drag, Drag::MovingAnnotation { .. }) {
                    dirty = true;
                }
                self.active_id = None;
                self.drag = Drag::None;
            }
        }

        if dirty {
            self.preview_dirty = true;
        }
        if let Some(px) = sample {
            let hex = format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]);
            let _ = clipboard::copy_text(&hex);
            self.toast(format!("已复制颜色 {hex}"));
            self.eyedropper = false;
        }
    }

    /// 统一处理界面回传的动作。所有「选中标注就跟着改样式」的规则只写在这里。
    pub(crate) fn apply_editor_actions(&mut self, ctx: &Context, actions: Vec<EditorAction>) {
        for action in actions {
            match action {
                EditorAction::SetTool(t) => {
                    self.tool = t;
                    self.selected = None;
                    self.eyedropper = false;
                }
                EditorAction::Undo => {
                    if let Some(doc) = self.doc.as_mut() {
                        doc.undo();
                    }
                    self.preview_dirty = true;
                }
                EditorAction::Redo => {
                    if let Some(doc) = self.doc.as_mut() {
                        doc.redo();
                    }
                    self.preview_dirty = true;
                }
                EditorAction::Copy => self.copy_current(ctx),
                EditorAction::Save => self.save_current(ctx),
                EditorAction::Pin => self.pin_current(ctx),
                EditorAction::Cancel => self.go_hidden(ctx),
                EditorAction::Color(c) => {
                    self.color = c;
                    self.restyle_selected(|a| a.color = theme::to_rgba(c));
                }
                EditorAction::Width(w) => {
                    self.width = w;
                    self.restyle_selected(|a| a.width = w);
                }
                EditorAction::FontSize(f) => {
                    self.font_size = f;
                    self.restyle_selected(|a| a.font_size = f);
                }
                EditorAction::DeleteSelected => {
                    if let Some(id) = self.selected {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.snapshot();
                            doc.remove(id);
                        }
                        self.selected = None;
                        self.preview_dirty = true;
                    }
                }
                EditorAction::ToggleEyedropper => {
                    self.eyedropper = !self.eyedropper;
                    self.tool = Tool::Select;
                }
                EditorAction::OpenSettings => {
                    self.persist_settings();
                    self.show_settings_window(ctx);
                }
            }
        }
    }

    /// 有选中标注时应用一次样式修改（唯一的样式回写入口）。
    fn restyle_selected(&mut self, f: impl FnOnce(&mut capcap_core::Annotation)) {
        let (Some(id), Some(doc)) = (self.selected, self.doc.as_mut()) else {
            return;
        };
        if let Some(a) = doc.get_mut(id) {
            f(a);
            self.preview_dirty = true;
        }
    }

    // ------------------------------------------------------------------
    // 文字输入浮层
    // ------------------------------------------------------------------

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

    // ------------------------------------------------------------------
    // 视图
    // ------------------------------------------------------------------

    pub(crate) fn view_edit(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (Some(tex_handle), Some((w, h))) = (
            self.preview_tex.clone(),
            self.doc.as_ref().map(|d| d.size()),
        ) else {
            self.go_hidden(&ctx);
            return;
        };

        let drafting = self
            .active_id
            .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)))
            .cloned();
        let selected_bounds = self
            .selected
            .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)))
            .map(|a| a.bounds());
        let can_undo = self.doc.as_ref().map(|d| d.can_undo()).unwrap_or(false);
        let can_redo = self.doc.as_ref().map(|d| d.can_redo()).unwrap_or(false);

        let full = ui.max_rect();
        let painter = ui.painter_at(full);

        // 背景：冻结帧压暗（无冻结帧时纯黑）
        if let Some(bg) = &self.frozen_tex {
            painter.image(
                bg.id(),
                full,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::from_black_alpha(175),
            );
        } else {
            painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_rgb(0x0B, 0x0B, 0x0C));
        }

        let view = EditorView {
            texture: &tex_handle,
            image_size: (w, h),
            tool: self.tool,
            color: self.color,
            width: self.width,
            font_size: self.font_size,
            can_undo,
            can_redo,
            drafting: drafting.as_ref(),
            selected: self.selected,
            lang: self.settings.lang,
            eyedropper: self.eyedropper,
            toast: self.toast_text(),
            scale_hint: None,
        };
        let frame = editor::show(ui, &view);

        if let Some(b) = selected_bounds {
            let map = ImageMap::new(frame.image_rect.min, frame.spx);
            editor::paint_selection_box(ui.painter(), b, &|p| map.to_screen(p));
        }

        let (esc, enter, undo, redo, save, pin, del) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Enter),
                i.modifiers.command && i.key_pressed(Key::Z),
                i.modifiers.command
                    && (i.key_pressed(Key::Y) || (i.modifiers.shift && i.key_pressed(Key::Z))),
                i.modifiers.command && i.key_pressed(Key::S),
                i.modifiers.command && i.key_pressed(Key::P),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
            )
        });

        let mut actions = frame.actions.clone();
        if self.text_editor.is_none() {
            if esc {
                self.go_hidden(&ctx);
                return;
            }
            if enter {
                actions.push(EditorAction::Copy);
            }
            if del {
                actions.push(EditorAction::DeleteSelected);
            }
        }
        if undo {
            actions.push(EditorAction::Undo);
        }
        if redo {
            actions.push(EditorAction::Redo);
        }
        if save {
            actions.push(EditorAction::Save);
        }
        if pin {
            actions.push(EditorAction::Pin);
        }

        self.apply_editor_actions(&ctx, actions);
        self.editor_input(&ctx, &frame);
        self.text_editor_ui(&ctx, &frame);

        if self.preview_dirty {
            self.rebuild_preview(&ctx);
        }

        if self.close_due() {
            self.go_hidden(&ctx);
            return;
        }
        // 只有「即将自动收起」需要定时再画。其余输入（拖拽、按键、文字光标）
        // 由 egui 在事件到达时重绘。无条件 16ms 会让全屏编辑窗空转到 60fps。
        if self.hide_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }
}
