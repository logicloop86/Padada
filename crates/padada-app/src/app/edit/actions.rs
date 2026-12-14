//! 编辑器动作分发、文字提交与快捷键判定。

use padada_core::shortcut::{Action, Trigger};
use padada_core::{AnnotationKind, Rect, Tool};
use padada_ui::editor::EditorAction;
use padada_ui::keymap;
use padada_ui::theme;
use egui::Context;

use crate::app::{image_picker::ImagePick, App};

impl App {
    /// 统一处理界面回传的动作。所有「选中标注就跟着改样式」的规则只写在这里。
    pub(crate) fn apply_editor_actions(&mut self, ctx: &Context, actions: Vec<EditorAction>) {
        for action in actions {
            match action {
                EditorAction::SetTool(t) => {
                    if t == Tool::Select && self.multi.len() > 1 {
                        self.tool = t;
                        self.hand_tool = false;
                        continue;
                    }
                    self.debug_log(&format!("set_tool {:?}", t));
                    // 切工具 = 先记住离开的工具的样式（颜色 + 线宽 + 填充 + 字号），再取新工具自己的。
                    // 只在离开一个真正在用的绘制工具时记：选择工具里 `self.color`
                    // 可能只是选中标注的旧颜色，写回去会改掉该工具的默认色。
                    // 选择状态必须一起清掉：只清 `selected` 而留着 `multi`，
                    // 下一帧 sync_multi 会把旧标注又选回来，调色时就会连它一起染。
                    if !self.hand_tool && self.tool != Tool::Select {
                        let leaving = self.tool;
                        self.remember_tool_style(leaving);
                    }
                    self.tool = t;
                    self.hand_tool = false;
                    self.selected = None;
                    self.multi.clear();
                    self.active_id = None;
                    self.hover = None;
                    self.eyedropper = false;
                    if t != Tool::Select {
                        let style = self.tool_style(t);
                        self.color = theme::to_color(style.color);
                        self.width = style.width;
                        self.font_size = style.font_size;
                        self.filled = style.filled;
                        self.dash = style.dash;
                        self.bold = style.bold;
                        self.rounded = style.rounded;
                        self.outline = style.outline;
                        self.sketch = style.sketch;
                        self.block = style.block;
                        self.magnifier_zoom = style.zoom;
                    }
                }
                EditorAction::ToggleHandTool => {
                    self.commit_text_buffer();
                    self.hand_tool = !self.hand_tool;
                    self.eyedropper = false;
                    self.hover = None;
                    ctx.request_repaint();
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
                    // 样式按工具分别记：矩形选红、椭圆选绿互不覆盖。
                    // 调色盘保持展开，方便连续试色；颜色立即落盘，下次启动沿用。
                    let tool = self.style_tool();
                    self.remember_tool_style(tool);
                    self.persist_settings();
                    self.restyle_selected(|a| a.color = theme::to_rgba(c));
                }
                EditorAction::ToggleColorPanel => {
                    self.color_panel = !self.color_panel;
                    ctx.request_repaint();
                }
                EditorAction::Width(w) => {
                    self.width = w;
                    // 线宽同样按工具分别记：切到箭头仍是箭头自己的粗线，
                    // 不会把矩形的细线顶掉；值真的变了才落盘（滑块每帧都会回调）。
                    let tool = self.style_tool();
                    if (self.tool_style(tool).width - w).abs() > 0.01 {
                        self.remember_tool_style(tool);
                        self.persist_settings();
                    }
                    self.restyle_selected(|a| a.width = w);
                }
                EditorAction::Block(b) => {
                    self.block = b;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.block = b);
                    self.restyle_selected(|a| a.block = b);
                    self.preview_dirty = true;
                }
                EditorAction::MagnifierZoom(z) => {
                    self.magnifier_zoom = z;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.zoom = z);
                    self.restyle_selected(|a| a.zoom = z);
                    self.preview_dirty = true;
                }
                EditorAction::FontSize(f) => {
                    self.font_size = f;
                    // 字号也按工具记：文字/序号各用各的字号。
                    let tool = self.style_tool();
                    if (self.tool_style(tool).font_size - f).abs() > 0.01 {
                        self.remember_tool_style(tool);
                        self.persist_settings();
                    }
                    self.restyle_selected(|a| a.font_size = f);
                }
                EditorAction::Filled(f) => {
                    self.filled = f;
                    // 填充同理：矩形填充不影响椭圆。
                    let tool = self.style_tool();
                    if self.tool_style(tool).filled != f {
                        self.remember_tool_style(tool);
                        self.persist_settings();
                    }
                    self.restyle_selected(|a| a.filled = f);
                }
                EditorAction::Dash(d) => {
                    self.dash = d;
                    // 虚线也按工具记：矩形画虚线、椭圆要实线，互不干扰。
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.dash = d);
                    self.restyle_selected(|a| a.dash = d);
                }
                EditorAction::Bold(b) => {
                    self.bold = b;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.bold = b);
                    self.restyle_selected(|a| a.bold = b);
                }
                EditorAction::Rounded(r) => {
                    self.rounded = r;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.rounded = r);
                    let corner = if r { 12.0 } else { 0.0 };
                    self.restyle_selected(|a| {
                        if matches!(a.kind, AnnotationKind::Rect) {
                            a.corner = corner;
                        }
                    });
                }
                EditorAction::Outline(o) => {
                    self.outline = o;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |s| s.outline = o);
                    self.restyle_selected(|a| a.outline = o);
                }
                EditorAction::Sketch(s) => {
                    self.sketch = s;
                    let tool = self.style_tool();
                    self.remember_style_toggle(tool, |st| st.sketch = s);
                    self.restyle_selected(|a| a.sketch = s);
                }
                EditorAction::AutoMask => self.start_auto_mask(ctx),
                EditorAction::ToggleCredentialWatermark => {
                    self.credential_watermark = !self.credential_watermark;
                    ctx.request_repaint();
                }
                EditorAction::Ocr => self.start_ocr(ctx),
                EditorAction::ScreenshotTranslate => self.start_screenshot_translate(ctx),
                EditorAction::Upload => self.start_upload(ctx),
                EditorAction::Record => self.toggle_recording(ctx),
                EditorAction::ScrollCapture => self.begin_scroll_capture(ctx),
                EditorAction::Emoji(e) => {
                    self.emoji = e;
                }
                EditorAction::InsertImage => self.start_image_pick(ctx, ImagePick::Insert),
                EditorAction::Beautify => {
                    self.beautify_panel = true;
                    self.beautify_dirty = true;
                    self.beautify_dirty_at = None;
                }
                EditorAction::Rotate => {
                    // 底图与标注一起顺时针转 90°；浮动画布的屏幕矩形随之宽高互换，
                    // 保持选区中心不动并夹进冻结帧范围。
                    if let Some(doc) = self.doc.as_mut() {
                        let old = doc.size();
                        doc.rotate_cw();
                        let new = doc.size();
                        if let (Some(sel), Some((pw, ph))) =
                            (self.selection, self.capture_pixels)
                        {
                            let spx = if old.0 > 0 {
                                sel.w / old.0 as f32
                            } else {
                                1.0
                            };
                            let cx = sel.x + sel.w / 2.0;
                            let cy = sel.y + sel.h / 2.0;
                            // 夹取范围是**冻结帧**（整屏），不是文档：编辑器里
                            // 整屏那份 CPU 像素已经放掉，只剩记下来的尺寸可用。
                            let bw = pw as f32;
                            let bh = ph as f32;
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
                    let ids: Vec<u64> = if self.multi.is_empty() {
                        self.selected.into_iter().collect()
                    } else {
                        self.multi.iter().copied().collect()
                    };
                    if !ids.is_empty() {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.snapshot();
                            for id in ids {
                                doc.remove(id);
                            }
                        }
                        self.selected = None;
                        self.multi.clear();
                        self.preview_dirty = true;
                    }
                }
                EditorAction::ToggleEyedropper => {
                    self.hand_tool = false;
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
            // 重编辑已有文字：先把旧内容记进撤销栈（新建那一步已经快照过）。
            // 打开编辑时画布上的文字被临时清空，若直接快照会记成空串；
            // 先把原文放回标注，撤销才能恢复到重编辑之前的内容。
            if !ed.is_new {
                if let Some(a) = doc.get_mut(ed.id) {
                    a.kind = AnnotationKind::Text(ed.original);
                }
                doc.snapshot();
            }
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

    /// 本帧是否按下了某个「编辑器内动作」的绑定。
    ///
    /// 只在编辑窗口有焦点时调用：这些绑定不注册成系统热键，
    /// 所以也不会抢别的程序的裸键（逗号/句号）。
    pub(super) fn binding_pressed(&self, ctx: &Context, action: Action) -> bool {
        let Some(text) = self.settings.shortcuts.get(action.id()) else {
            return false;
        };
        let Some(t) = Trigger::parse(text) else {
            return false;
        };
        keymap::pressed(ctx, t)
    }
}
