//! 标注编辑用例：指针作图、动作分发、文字输入浮层、编辑器视图。

use std::time::Duration;

use capcap_core::{AnnotationKind, Rect, Tool};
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
    /// 输入框是否已经拿到过焦点（拿到后丢失 = 提交）。
    pub(crate) got_focus: bool,
    /// 输入框上一帧的屏幕矩形：判断「点在框内」时不能新建标注。
    pub(crate) rect: Option<egui::Rect>,
    /// 是不是这次新建的文字（新建时 Esc 取消要删除标注；重编辑时只放弃修改）。
    pub(crate) is_new: bool,
}

impl App {
    // ------------------------------------------------------------------
    // 编辑输入
    // ------------------------------------------------------------------

    pub(crate) fn editor_input(&mut self, ctx: &Context, frame: &EditorFrame) {
        // 正在拖动选区手柄/移动选区时不画标注（两种拖拽互斥）。
        if matches!(
            self.drag,
            Drag::ResizingSelection { .. } | Drag::MovingCapture { .. }
        ) {
            return;
        }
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

        // 输入框开着时：点框内这一帧交给输入框处理（放光标），不许在框下新建标注；
        // 点框外先提交当前文字，再继续处理这次点击。
        if pressed {
            if let Some(p) = pointer {
                let in_box = self
                    .text_editor
                    .as_ref()
                    .and_then(|e| e.rect)
                    .is_some_and(|r| r.contains(p));
                if in_box {
                    return;
                }
                if self.text_editor.is_some() {
                    self.commit_text_buffer();
                }
            }
        }

        // 双击已有文字：重新打开输入框编辑（capcap 的「双击改字」）。
        // 必须在按下分支之前处理，并清掉拖拽状态，避免双击同时把标注拖走。
        let double = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if double && tool == Tool::Select {
            let reopen = pointer.and_then(|p| {
                let ip = map.to_image(p);
                let doc = self.doc.as_ref()?;
                let id = doc.hit_test(ip, 4.0 / map.scale)?;
                let ann = doc.get(id)?;
                if let AnnotationKind::Text(t) = &ann.kind {
                    Some((id, t.clone()))
                } else {
                    None
                }
            });
            if let Some((id, buffer)) = reopen {
                self.text_editor = Some(TextEditor {
                    id,
                    buffer,
                    got_focus: false,
                    rect: None,
                    is_new: false,
                });
                self.selected = Some(id);
                self.drag = Drag::None;
                self.active_id = None;
                return;
            }
        }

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
                                        got_focus: false,
                                        rect: None,
                                        is_new: true,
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
                            // 自由绘制只追加轨迹点；拖拽形状才把第 2 点拉到当前指针。
                            // （两者都做会让画笔轨迹每帧覆盖 points[1]，画出来来回折。）
                            if matches!(a.kind, AnnotationKind::Pen | AnnotationKind::Highlighter) {
                                a.points.push(ip);
                            } else if a.points.len() >= 2 {
                                a.points[1] = ip;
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
                EditorAction::Rotate => {
                    // 底图与标注一起顺时针转 90°；浮动画布的屏幕矩形随之宽高互换，
                    // 保持选区中心不动并夹进冻结帧范围。
                    if let Some(doc) = self.doc.as_mut() {
                        let old = doc.size();
                        doc.rotate_cw();
                        let new = doc.size();
                        if let (Some(sel), Some(frozen)) =
                            (self.selection, self.frozen.as_ref())
                        {
                            let spx = if old.0 > 0 {
                                sel.w / old.0 as f32
                            } else {
                                1.0
                            };
                            let cx = sel.x + sel.w / 2.0;
                            let cy = sel.y + sel.h / 2.0;
                            let bw = frozen.width() as f32;
                            let bh = frozen.height() as f32;
                            let w = (new.0 as f32 * spx).min(bw);
                            let h = (new.1 as f32 * spx).min(bh);
                            let x = (cx - w / 2.0).clamp(0.0, (bw - w).max(0.0));
                            let y = (cy - h / 2.0).clamp(0.0, (bh - h).max(0.0));
                            self.selection = Some(Rect::new(x, y, w, h));
                        }
                    }
                    self.selected = None;
                    self.active_id = None;
                    self.text_editor = None;
                    self.preview_dirty = true;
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

    /// 把输入框里的文字写回标注并关闭输入框（点框外 / 换工具时用）。
    /// 空文字不留空标注。
    pub(crate) fn commit_text_buffer(&mut self) {
        let Some(ed) = self.text_editor.take() else {
            return;
        };
        if let Some(doc) = self.doc.as_mut() {
            if ed.buffer.trim().is_empty() {
                doc.remove(ed.id);
            } else if let Some(a) = doc.get_mut(ed.id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = ed.buffer;
                }
            }
        }
        self.preview_dirty = true;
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

        // 浮动编辑（capcap 流程）：画布就地贴在选区上；历史图再编辑没有冻结帧，
        // 走原来的居中自适应布局。
        let capture_rect = match (self.frozen_tex.as_ref(), self.frozen.as_ref(), self.selection) {
            (Some(_), Some(frozen), Some(sel)) => {
                let map = ImageMap::from_rect(full, (frozen.width(), frozen.height()));
                Some(map.rect_to_screen(sel))
            }
            _ => None,
        };

        // 背景：冻结帧压暗（无冻结帧时纯黑）。
        // 注意：**不能**给纹理 tint 传黑色——egui 的纹理会乘以 tint 的 rgb，
        // 黑色 tint 会把整张冻结帧乘成纯黑（旧实现就是黑屏）。
        // 正确做法：原色画图，再叠一层半透明黑。
        if let Some(bg) = &self.frozen_tex {
            painter.image(
                bg.id(),
                full,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(140));
        } else {
            painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_rgb(0x0B, 0x0B, 0x0C));
        }

        let view = EditorView {
            texture: &tex_handle,
            image_size: (w, h),
            preferred_rect: capture_rect,
            toolbar: &self.settings.toolbar,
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

        // 浮动编辑时允许拖 8 个手柄调整选区（与画标注互斥，见 editor_input 开头）。
        self.capture_resize_input(&ctx, &frame);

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
