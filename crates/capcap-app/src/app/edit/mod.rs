//! 标注编辑用例：指针作图、动作分发、文字输入浮层、编辑器视图。

use std::time::Duration;

use capcap_core::{AnnotationKind, Pt, Tool};
use capcap_platform::clipboard;
use capcap_ui::editor::{self, EditorAction, EditorFrame, EditorView};
use capcap_ui::map::ImageMap;
use capcap_ui::theme;
use egui::{pos2, Color32, Context, Key, Ui};

use super::{App, Drag};

/// 正在输入的文字标注。
pub(crate) struct TextEditor {
    pub(crate) id: u64,
    pub(crate) buffer: String,
    /// 输入浮层的矩形（屏幕坐标，上一帧测得的），用于"点框外即提交"。
    pub(crate) rect: Option<egui::Rect>,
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
        // egui 在**松开**那一帧报双击；文字工具据此进入编辑。
        let double_click = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));

        let tool = self.tool;
        let color = theme::to_rgba(self.color);
        let width = self.width;
        let font_size = self.font_size;
        let mut dirty = false;
        let mut sample: Option<[u8; 3]> = None;

        // 文字输入期间，画布输入一律让位给浮层：
        // 点输入框外 = 提交（这一次点击不再落到画布上，避免"提交完顺手又新建一条"），
        // 点框内交给 TextEdit 自己定位光标。
        if self.text_editor.is_some() {
            if pressed {
                let outside = match (pointer, self.text_editor.as_ref().and_then(|e| e.rect)) {
                    (Some(p), Some(r)) => !r.contains(p),
                    // 浮层刚创建的那一帧还没有矩形记录，等下一帧再判断。
                    _ => false,
                };
                if outside {
                    self.commit_text_edit();
                }
            }
            return;
        }

        // 选中文字时，按在四角手柄上 = 缩放（不是移动）。
        // 文字工具刚提交完仍保持选中框可见，所以这里不限定工具：
        // 只要按中的是当前选中文字的手柄，就优先进入缩放，避免又新建一条文字。
        let text_resize = if pressed {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.text_resize_start(&map, p))
        } else {
            None
        };

        {
            let Some(doc) = self.doc.as_mut() else { return };

            if pressed {
                if let Some(p) = pointer {
                    if image_rect.contains(p) {
                        let ip = map.to_image(p);
                        match tool {
                            Tool::Select => {
                                if let Some((id, font0, fixed, start_dist)) = text_resize {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingText {
                                        id,
                                        font0,
                                        fixed,
                                        start_dist,
                                    };
                                } else {
                                    let hit = doc.hit_test(ip, 4.0 / map.scale);
                                    self.selected = hit;
                                    if let Some(id) = hit {
                                        doc.snapshot();
                                        self.drag = Drag::MovingAnnotation { id, last: ip };
                                    }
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
                                if let Some((id, font0, fixed, start_dist)) = text_resize {
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingText {
                                        id,
                                        font0,
                                        fixed,
                                        start_dist,
                                    };
                                } else if let Some(id) = doc.hit_test_text(ip, 4.0 / map.scale) {
                                    // 点在已有文字上：选中并允许拖动；双击（松开帧）再进编辑，
                                    // 不再叠一条新的空文字。
                                    self.selected = Some(id);
                                    self.drag = Drag::MovingAnnotation { id, last: ip };
                                } else if let Some(id) =
                                    doc.create(Tool::Text, vec![ip], color, width, font_size)
                                {
                                    self.text_editor = Some(TextEditor {
                                        id,
                                        buffer: String::new(),
                                        rect: None,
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
                            // 拖动期间逐帧重烘焙：否则预览里的字形停在原地，
                            // 只有选中框跟着指针跑（"拖边框文字不跟着跑"）。
                            dirty = true;
                        }
                        Drag::ResizingText {
                            id,
                            font0,
                            fixed,
                            start_dist,
                        } => {
                            let d = ip.distance(fixed).max(1.0);
                            let font = (font0 * d / start_dist).clamp(10.0, 100.0);
                            if let Some(a) = doc.get_mut(id) {
                                a.font_size = font;
                            }
                            self.font_size = font;
                            dirty = true;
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
                // 双击文字 = 进入编辑（带上原内容）。选一次只出边框、可拖动。
                if double_click {
                    if let Some(p) = pointer {
                        if image_rect.contains(p) {
                            let ip = map.to_image(p);
                            if let Some(id) = doc.hit_test_text(ip, 6.0 / map.scale) {
                                let text = doc.get(id).and_then(|a| match &a.kind {
                                    AnnotationKind::Text(t) => Some(t.clone()),
                                    _ => None,
                                });
                                if let Some(text) = text {
                                    self.text_editor = Some(TextEditor {
                                        id,
                                        buffer: text,
                                        rect: None,
                                    });
                                    self.selected = Some(id);
                                }
                            }
                        }
                    }
                }
                if self.active_id.is_some()
                    || matches!(
                        self.drag,
                        Drag::MovingAnnotation { .. } | Drag::ResizingText { .. }
                    )
                {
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

    /// 选中的文字标注：指针落在选中框四角手柄上（7 屏幕点内）时，
    /// 返回 (id, 当前字号, 对角定点, 按下时两角距离)，用于开始缩放拖拽。
    fn text_resize_start(&self, map: &ImageMap, screen: egui::Pos2) -> Option<(u64, f32, Pt, f32)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !matches!(a.kind, AnnotationKind::Text(_)) {
            return None;
        }
        let b = a.bounds();
        if b.w < 1.0 || b.h < 1.0 {
            return None;
        }
        // 手柄几何与 `paint_selection_box` 共用同一实现，画在哪就能按在哪。
        let handles = editor::selection_handles(b, &|p| map.to_screen(p));
        let idx = handles.iter().position(|h| h.distance(screen) <= 7.0)?;
        let corners = [
            Pt::new(b.x, b.y),
            Pt::new(b.right(), b.y),
            Pt::new(b.right(), b.bottom()),
            Pt::new(b.x, b.bottom()),
        ];
        let fixed = corners[(idx + 2) % 4];
        let start_dist = corners[idx].distance(fixed).max(1.0);
        Some((id, a.font_size, fixed, start_dist))
    }
}

mod text_editor;

impl App {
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
        if self.hide_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}
