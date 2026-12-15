//! 键盘与工具快捷键：Esc/Enter/Delete、工具栏绑定、复制粘贴、层级与微调。

use padada_core::shortcut::{Action, Trigger};
use padada_core::toolbar::{effective_shortcut, ToolbarItem};
use padada_ui::editor::{self, EditorAction};
use padada_ui::keymap;
use egui::{Context, Key};

use super::ShownEdit;
use crate::app::App;

impl App {
    pub(super) fn view_edit_keys(
        &mut self,
        ctx: &Context,
        shown: &ShownEdit,
    ) -> Option<Vec<EditorAction>> {
        let frame = &shown.frame;
        // 编辑态**不再**从绿框/手柄起拖选区：CapCap 的编辑器没有这个交互，
        // 缩放一介入它就会和画布抢同一根边。要改截图范围按 Esc 回框选态。
        // （capture_resize_input 仍留给框选态使用。）

        // Esc 只在 OCR/翻译/美化面板开着时消费；画布文字编辑器的取消仍要看到 key_pressed。
        let ocr_open = self.ocr_panel.is_some()
            || self.translate_panel.is_some()
            || self.beautify_panel;
        let (esc, enter) = ctx.input_mut(|i| {
            (
                if ocr_open {
                    i.consume_key(egui::Modifiers::NONE, Key::Escape)
                } else {
                    i.key_pressed(Key::Escape)
                },
                i.key_pressed(Key::Enter),
            )
        });

        let mut actions = frame.actions.clone();
        // OCR/翻译等待中按 Esc：设置取消位，不把整个应用藏掉。
        if esc && (self.ocr_rx.is_some() || self.translate_rx.is_some()) {
            self.ocr_cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "正在取消，请稍候…",
                "Cancelling…",
            ));
            return None;
        }
        // OCR/翻译/美化面板优先消费 Esc：先关面板，不要把整个应用藏掉。
        if esc && (self.ocr_panel.is_some() || self.translate_panel.is_some() || self.beautify_panel) {
            if self.ocr_panel.is_some() {
                self.ocr_panel = None;
                self.ocr_panel_rect = None;
            } else if self.translate_panel.is_some() {
                self.translate_panel = None;
                self.translate_panel_rect = None;
            } else {
                self.beautify_panel = false;
                self.beautify_panel_rect = None;
                self.beautify_main_dirty = true;
                self.preview_dirty = true;
                self.flush_beautify_persist();
                ctx.request_repaint();
            }
            return None;
        }
        // 任何 egui 文本输入获得焦点时（OCR 面板、画布文字编辑器），
        // 编辑器快捷键一律让路：输入 R/O/Delete/Enter/Space 不能同时切工具、
        // 删标注、复制退出或触发抓手。
        let text_input = ctx.egui_wants_keyboard_input();
        if self.text_editor.is_none() && !text_input {
            // Space 临时抓手：按住平移，松开恢复当前工具。
            let space = ctx.input(|i| i.key_down(Key::Space));
            if space && !self.hand_tool {
                self.hand_tool = true;
                self.space_hand = true;
            } else if !space && self.space_hand {
                self.hand_tool = false;
                self.space_hand = false;
            }
            if esc {
                self.go_hidden(&ctx);
                return None;
            }
            if enter {
                actions.push(EditorAction::Copy);
            }
            // 选中放大镜后 +/- 调倍率（CapCap 同款：选中即调，步长 0.5，范围 1.5–4.0）。
            // 倍率是标注自己的属性，改完立刻重烘预览，镜片里的大小当场可见。
            if let Some(id) = self.selected {
                let (plus, minus) = ctx.input(|i| {
                    (
                        i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                        i.key_pressed(Key::Minus),
                    )
                });
                let is_magnifier = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.get(id))
                    .map(|a| matches!(a.kind, padada_core::annotation::AnnotationKind::Magnifier))
                    .unwrap_or(false);
                if (plus || minus) && is_magnifier {
                    use padada_core::annotation::{
                        MAGNIFIER_ZOOM_MAX, MAGNIFIER_ZOOM_MIN, MAGNIFIER_ZOOM_STEP,
                    };
                    let step = if plus {
                        MAGNIFIER_ZOOM_STEP
                    } else {
                        -MAGNIFIER_ZOOM_STEP
                    };
                    if let Some(doc) = self.doc.as_mut() {
                        doc.snapshot();
                        if let Some(a) = doc.get_mut(id) {
                            a.zoom = (a.zoom + step).clamp(MAGNIFIER_ZOOM_MIN, MAGNIFIER_ZOOM_MAX);
                        }
                    }
                    self.preview_dirty = true;
                }
            }

            // 工具栏工具快捷键：与设置页「工具栏」格子上的角标是同一份绑定
            // （effective_shortcut：覆盖表优先、缺项回落默认、空串表示显式清除）。
            // 动作快捷键优先：同一组合同时绑到动作和工具时，工具让路。
            let action_keys: std::collections::BTreeSet<String> = Action::ALL
                .iter()
                .filter(|a| !a.is_global())
                .filter_map(|a| self.settings.shortcuts.get(a.id()))
                .filter_map(|s| Trigger::parse(s))
                .map(|t| t.to_id())
                .collect();
            for item in ToolbarItem::ALL {
                let Some(t) = effective_shortcut(item, &self.settings.tool_shortcuts) else {
                    continue;
                };
                if action_keys.contains(&t.to_id()) {
                    continue;
                }
                if keymap::pressed(&ctx, t) {
                    if let Some(a) = editor::toolbar_action(item) {
                        actions.push(a);
                    }
                }
            }

            // 编辑器内动作：这些绑定不注册成系统热键（裸逗号/裸句号会抢输入法），
            // 但编辑窗口有焦点时必须真的生效。
            if self.binding_pressed(&ctx, Action::CopyToClipboard) {
                actions.push(EditorAction::Copy);
            }
            // Save / Pin 既是工具栏工具、又是快捷键页的动作；两处都绑同一组合时
            // 只执行一次，避免弹两个保存对话框。
            if self.binding_pressed(&ctx, Action::SaveToFile) && !actions.contains(&EditorAction::Save) {
                actions.push(EditorAction::Save);
            }
            if self.binding_pressed(&ctx, Action::PinSelectedImage) && !actions.contains(&EditorAction::Pin) {
                actions.push(EditorAction::Pin);
            }
            if self.binding_pressed(&ctx, Action::PrevCapture) {
                self.cycle_history(&ctx, -1);
            }
            if self.binding_pressed(&ctx, Action::NextCapture) {
                self.cycle_history(&ctx, 1);
            }
            if self.binding_pressed(&ctx, Action::Eyedropper) {
                actions.push(EditorAction::ToggleEyedropper);
            }
            if self.binding_pressed(&ctx, Action::Undo) {
                actions.push(EditorAction::Undo);
            }
            if self.binding_pressed(&ctx, Action::Redo) {
                actions.push(EditorAction::Redo);
            }
            if (self.binding_pressed(&ctx, Action::DeleteSelected)
                || ctx.input(|i| i.key_pressed(Key::Backspace)))
                && !actions.contains(&EditorAction::DeleteSelected)
            {
                actions.push(EditorAction::DeleteSelected);
            }

            // 标注复制/粘贴：Ctrl/Cmd+C、Ctrl/Cmd+V。
            // 文本输入框开着时已在上面的分支 return，不会抢输入法的复制粘贴。
            let command = ctx.input(|i| i.modifiers.command);
            if command && ctx.input(|i| i.key_pressed(Key::C)) {
                let ids: Vec<u64> = if self.multi.is_empty() {
                    self.selected.into_iter().collect()
                } else {
                    self.multi.iter().copied().collect()
                };
                let mut group = Vec::new();
                if let Some(doc) = self.doc.as_ref() {
                    for id in ids {
                        if let Some(a) = doc.get(id) {
                            group.push(a.clone());
                        }
                    }
                }
                if !group.is_empty() {
                    let n = group.len();
                    self.annotation_clipboard = Some(group);
                    self.toast(if n == 1 {
                        "已复制标注".to_owned()
                    } else {
                        format!("已复制 {n} 条标注")
                    });
                }
            }
            if command && ctx.input(|i| i.key_pressed(Key::V)) {
                if let Some(group) = self.annotation_clipboard.clone() {
                    let n = group.len();
                    if let Some(doc) = self.doc.as_mut() {
                        doc.snapshot();
                        let mut ids = Vec::with_capacity(n);
                        for mut a in group {
                            a.translate(16.0, 16.0);
                            ids.push(doc.insert_annotation(a));
                        }
                        self.selected = ids.last().copied();
                        self.multi = ids.into_iter().collect();
                        self.preview_dirty = true;
                        self.toast(if n == 1 {
                            "已粘贴标注".to_owned()
                        } else {
                            format!("已粘贴 {n} 条标注")
                        });
                    }
                }
            }

            // 标注层级：Ctrl/Cmd+] 上移一层，Ctrl/Cmd+[ 下移一层。
            if command {
                let (raise, lower) = ctx.input(|i| {
                    (
                        i.key_pressed(Key::CloseBracket),
                        i.key_pressed(Key::OpenBracket),
                    )
                });
                if (raise || lower) && self.selected.is_some() {
                    let mut ids: Vec<u64> = if self.multi.is_empty() {
                        self.selected.into_iter().collect()
                    } else {
                        self.multi.iter().copied().collect()
                    };
                    if let Some(doc) = self.doc.as_mut() {
                        ids.sort_by_key(|id| {
                            doc.annotations
                                .iter()
                                .position(|a| a.id == *id)
                                .unwrap_or(0)
                        });
                        if raise {
                            ids.reverse();
                        }
                        let len = doc.annotations.len();
                        let movable = ids.iter().any(|id| {
                            doc.annotations
                                .iter()
                                .position(|a| a.id == *id)
                                .map(|i| if raise { i + 1 < len } else { i > 0 })
                                .unwrap_or(false)
                        });
                        if movable {
                            doc.snapshot();
                            for id in ids {
                                if raise {
                                    doc.raise_annotation(id);
                                } else {
                                    doc.lower_annotation(id);
                                }
                            }
                            self.preview_dirty = true;
                            ctx.request_repaint();
                        }
                    }
                }
            }

            // 方向键微调：1px；按住 Shift 是 10px。步长按物理像素算，
            // 与标注坐标系一致，不会因为屏幕缩放而"调不动"。
            if self.selected.is_some() {
                let (left, right, up, down, shift) = ctx.input(|i| {
                    (
                        i.key_pressed(Key::ArrowLeft),
                        i.key_pressed(Key::ArrowRight),
                        i.key_pressed(Key::ArrowUp),
                        i.key_pressed(Key::ArrowDown),
                        i.modifiers.shift,
                    )
                });
                if left || right || up || down {
                    let step = if shift { 10.0 } else { 1.0 };
                    let dx = (right as i32 - left as i32) as f32 * step;
                    let dy = (down as i32 - up as i32) as f32 * step;
                    self.nudge_selected(dx, dy);
                }
            }
        }

        Some(actions)
    }
}
