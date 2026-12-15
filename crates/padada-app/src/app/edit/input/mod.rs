//! 编辑器输入：指针作图、按下/拖动分发与松手收尾。
//!
//! 这一层只做「读指针/修饰键 → 改 App 状态」；按下分支与拖动分支分别在
//! `press` / `drag` 子模块里。

mod drag;
mod press;

use padada_core::{crop_to_doc, geometry, AnnotationKind, Pt, Rect, Tool};
use padada_platform::clipboard;
use padada_ui::editor::EditorFrame;
use padada_ui::map::ImageMap;
use padada_ui::theme;
use egui::Context;

use super::TextEditor;
use crate::app::{App, Drag};

/// 编辑态手柄把「相对当前文档」的裁剪矩形换算回冻结帧绝对坐标。
/// 向外可扩到整屏，向内只缩；超出冻结帧的部分钳掉。
pub(super) fn frame_crop_abs(old_sel: Rect, crop: Rect, frozen: (u32, u32)) -> Rect {
    let x = (old_sel.x + crop.x).max(0.0);
    let y = (old_sel.y + crop.y).max(0.0);
    let right = (old_sel.x + crop.x + crop.w).min(frozen.0 as f32);
    let bottom = (old_sel.y + crop.y + crop.h).min(frozen.1 as f32);
    Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
}

impl App {
    /// 编辑态选区微调：返回 true 表示本帧输入已被手柄消费。
    fn editor_frame_input(
        &mut self,
        ctx: &Context,
        map: &ImageMap,
        pressed: bool,
        released: bool,
        pointer: Option<egui::Pos2>,
        over_action_controls: bool,
    ) -> bool {
        let active = matches!(self.drag, Drag::ResizingFrame { .. });
        if !active {
            if !(pressed
                && !over_action_controls
                && self.selected.is_none()
                && self.multi.is_empty()
                && self.text_editor.is_none()
                && !self.hand_tool)
            {
                return false;
            }
            let (Some(doc), Some(p)) = (self.doc.as_ref(), pointer) else {
                return false;
            };
            let (dw, dh) = doc.size();
            let full = Rect::new(0.0, 0.0, dw as f32, dh as f32);
            for (i, h) in full.handles().iter().enumerate() {
                if (map.to_screen(*h) - p).length() <= 8.0 {
                    self.drag = Drag::ResizingFrame {
                        handle: i,
                        original: full,
                    };
                    self.frame_crop = Some(full);
                    ctx.request_repaint();
                    return true;
                }
            }
            return false;
        }

        let Drag::ResizingFrame { handle, original } = self.drag else {
            return false;
        };
        let Some(doc) = self.doc.as_ref() else {
            self.drag = Drag::None;
            self.frame_crop = None;
            return true;
        };
        let (dw, dh) = doc.size();
        let sel_origin = self.selection.map(|s| Pt::new(s.x, s.y)).unwrap_or(Pt::new(0.0, 0.0));
        let bounds = if self.frozen.is_some() {
            Rect::new(-sel_origin.x, -sel_origin.y, self.frozen_w(), self.frozen_h())
        } else {
            Rect::new(0.0, 0.0, dw as f32, dh as f32)
        };
        if let Some(p) = pointer {
            let ip = map.to_image(p);
            if let Some(next) = geometry::resize_by_handle(original, handle, ip, bounds, None) {
                self.frame_crop = Some(next);
            }
        }
        if released {
            self.drag = Drag::None;
            if let Some(crop) = self.frame_crop.take() {
                if crop.w >= 2.0 && crop.h >= 2.0 {
                    let old_sel = self
                        .selection
                        .unwrap_or(Rect::new(0.0, 0.0, dw as f32, dh as f32));
                    if let Some(frozen) = self.frozen.clone() {
                        // 手柄坐标是相对当前文档的；换回整屏绝对坐标后从冻结帧
                        // 重新裁剪，向外扩才有像素可拿，向内缩也不会把旧图放大。
                        let abs = frame_crop_abs(
                            old_sel,
                            crop,
                            (frozen.width(), frozen.height()),
                        );
                        if abs.w >= 2.0 && abs.h >= 2.0 {
                            if let Some(new_doc) = crop_to_doc(&frozen, Pt::new(0.0, 0.0), abs) {
                                if let Some(doc) = self.doc.as_mut() {
                                    doc.resize_image(
                                        (*new_doc.image).clone(),
                                        old_sel.x - abs.x,
                                        old_sel.y - abs.y,
                                    );
                                }
                                self.selection = Some(abs);
                            }
                        }
                    } else if let Some(doc) = self.doc.as_mut() {
                        doc.crop(crop);
                        self.selection = Some(Rect::new(
                            0.0,
                            0.0,
                            doc.image.width() as f32,
                            doc.image.height() as f32,
                        ));
                    }
                    if let (Some(sel), Some(doc)) = (self.selection, self.doc.as_ref()) {
                        self.debug_log(&format!(
                            "frame crop sel={:?} doc={}x{}",
                            sel,
                            doc.image.width(),
                            doc.image.height()
                        ));
                    }
                    self.selected = None;
                    self.active_id = None;
                    self.preview_dirty = true;
                    self.rebuild_preview(ctx);
                }
            }
        }
        true
    }

    pub(crate) fn editor_input(&mut self, ctx: &Context, frame: &EditorFrame) {
        // 正在拖动选区手柄/移动选区时不画标注（两种拖拽互斥）。
        // 手形工具不在这里直接返回：还要允许双击重新编辑文字（下方 `hand_tool` 分支）。
        if self.drag.is_capture_adjustment() {
            return;
        }
        let moving = matches!(self.drag, Drag::MovingAnnotations { .. });
        if !moving {
            self.sync_multi();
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
        let over_action_controls = pointer.is_some_and(|p| {
            frame.over_action_controls(p)
                || self.ocr_panel_rect.is_some_and(|r| r.contains(p))
                || self.translate_panel_rect.is_some_and(|r| r.contains(p))
                || self.beautify_panel_rect.is_some_and(|r| r.contains(p))
        });

        // 未选中标注时，选区 8 手柄优先：拖它微调范围，松手裁进文档（可撤销）。
        if self.editor_frame_input(ctx, &map, pressed, released, pointer, over_action_controls) {
            return;
        }

        let additive = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
        if pressed && additive && !over_action_controls && self.text_editor.is_none()
            && pointer.filter(|p| image_rect.contains(*p)).is_some_and(|p| {
                self.doc.as_ref().is_some_and(|d| d.hit_test(map.to_image(p), 4.0 / map.scale).is_some())
            })
        {
            self.tool = Tool::Select;
        }
        // A selection can survive paste or text editing while a drawing tool is active.
        // Resolve ownership before the tool can start its own single-object gesture.
        let group_interior = pressed && !additive && self.multi.len() > 1
            && !over_action_controls && self.text_editor.is_none()
            && self.doc.as_ref().and_then(|d| self.multi_bounds(d))
                .zip(pointer).is_some_and(|(b, p)| image_rect.contains(p) && b.contains(map.to_image(p)));
        if group_interior {
            self.tool = Tool::Select;
        }
        let tool = self.tool;
        let color = theme::to_rgba(self.color);
        let width = self.width;
        let font_size = self.font_size;
        let hover = if !moving && matches!(tool, Tool::Select) && self.text_editor.is_none() {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| {
                    let doc = self.doc.as_ref()?;
                    let ip = map.to_image(p);
                    doc.hit_test_text(ip, 4.0 / map.scale)
                        .or_else(|| doc.hit_test(ip, 4.0 / map.scale))
                })
        } else {
            None
        };
        self.hover = hover;
        // 双击已有文字：重新打开输入框编辑（padada 的「双击改字」）。
        // 必须在按下分支之前处理，并清掉拖拽状态，避免双击同时把标注拖走。
        let double = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if double
            && self.text_editor.is_none()
            && !additive
            && !over_action_controls
            && (self.hand_tool || matches!(tool, Tool::Select | Tool::Text))
        {
            let reopen = pointer.filter(|p| image_rect.contains(*p)).and_then(|p| {
                let ip = map.to_image(p);
                let doc = self.doc.as_ref()?;
                let id = doc.hit_test_text(ip, 4.0 / map.scale)?;
                let ann = doc.get(id)?;
                if let AnnotationKind::Text(t) = &ann.kind {
                    Some((id, t.clone()))
                } else {
                    None
                }
            });
            if let Some((id, buffer)) = reopen {
                // 就地编辑：先清空画布上的旧文字，避免预览与输入层重复绘制；
                // 原文留在 `original` 里，Esc 取消时恢复。
                if let Some(a) = self.doc.as_mut().and_then(|d| d.get_mut(id)) {
                    if let AnnotationKind::Text(t) = &mut a.kind {
                        *t = String::new();
                    }
                }
                self.preview_dirty = true;
                self.text_editor = Some(TextEditor {
                    id,
                    original: buffer.clone(),
                    buffer,
                    got_focus: false,
                    composing: false,
                    rect: None,
                    is_new: false,
                });
                // 手形工具下也能双击改字：退出平移、选中该文字。
                self.hand_tool = false;
                self.multi.clear();
                self.multi.insert(id);
                self.selected = Some(id);
                self.drag = Drag::None;
                self.active_id = None;
                return;
            }
        }

        // 手形工具只做平移，不进入任何标注手势（双击改字已在上面处理）。
        if self.hand_tool {
            return;
        }

        // 输入框开着时，画布输入全部让位给浮层：
        // 点框内交给 TextEdit 定位光标；点框外 = 提交，并且这一次点击**不再落到画布**，
        // 否则「点空白提交」会顺手又新建一条空文字。
        if self.text_editor.is_some() {
            if pressed {
                let in_box = pointer.is_some_and(|p| {
                    self.text_editor
                        .as_ref()
                        .and_then(|e| e.rect)
                        .is_some_and(|r| r.contains(p))
                });
                if !in_box {
                    self.commit_text_buffer();
                }
            }
            return;
        }
        if over_action_controls && pressed {
            return;
        }

        // 裁剪工具：拖一个矩形，松手把底图裁到该区域。
        // 它不产生标注，也不走下面的绘图分支，先单独处理并返回。
        if tool == Tool::Crop {
            if pressed {
                if let Some(p) = pointer.filter(|p| image_rect.contains(*p)) {
                    let ip = map.to_image(p);
                    self.crop_anchor = Some(ip);
                    self.crop_draft = Some(Rect::new(ip.x, ip.y, 0.0, 0.0));
                }
            }
            if down {
                if let (Some(anchor), Some(p)) = (self.crop_anchor, pointer) {
                    let ip = map.to_image(p);
                    self.crop_draft = Some(Rect::from_points(anchor, ip));
                }
            }
            if released {
                let draft = self.crop_draft.take();
                self.crop_anchor = None;
                if let Some(r) = draft {
                    if r.w >= 2.0 && r.h >= 2.0 {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.crop(r);
                        }
                        self.preview_dirty = true;
                        self.selected = None;
                        self.active_id = None;
                        self.tool = Tool::Select;
                    }
                }
            }
            return;
        }

        let mut dirty = false;
        self.editor_press(
            ctx,
            &PressInput {
                map,
                image_rect,
                pointer,
                pressed,
                tool,
                color,
                width,
                font_size,
                additive,
                group_interior,
            },
            &mut dirty,
        );
        let out = self.editor_drag(ctx, map, image_rect, pointer, pressed, down, released);
        if let Some(ids) = out.live_begin {
            self.begin_live(ids);
        }
        if dirty || out.dirty {
            self.preview_dirty = true;
        }
        if let Some(px) = out.sample {
            let hex = format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]);
            match clipboard::copy_text(&hex) {
                Ok(()) => self.toast_copied(format!("已复制颜色 {hex}")),
                Err(e) => self.toast(format!("复制失败：{e}")),
            }
            self.eyedropper = false;
        }
    }

    fn begin_live(&mut self, ids: Vec<u64>) {
        if self.live_annotations != ids {
            self.live_annotations = ids;
            self.live_bake_pending = true;
        }
    }

    /// 手势结束后收尾：把拖动的标注重新烘回纹理。
    ///
    /// 用"当前拖拽还持不持有这一组"来判定，而不是在每个退出点手写清理：
    /// 松手、Esc、撤销、切窗口都会让 drag 变掉，一处兜住全部路径。
    pub(super) fn sync_live_annotations(&mut self) {
        if self.live_annotations.is_empty() {
            return;
        }
        if self.drag.holds_live(&self.live_annotations) {
            return;
        }
        self.live_annotations.clear();
        self.live_bake_pending = true;
        self.preview_dirty = true;
    }
}

/// 按下分支要读的输入快照（全部 Copy，避免和 `self` 的可变借用打架）。
#[derive(Clone, Copy)]
pub(super) struct PressInput {
    map: ImageMap,
    image_rect: egui::Rect,
    pointer: Option<egui::Pos2>,
    pressed: bool,
    tool: Tool,
    color: [u8; 4],
    width: f32,
    font_size: f32,
    additive: bool,
    group_interior: bool,
}

/// 拖动一帧的产出：叠加层需要哪些 id、是否脏、取色结果。
#[derive(Default)]
pub(super) struct DragOutcome {
    live_begin: Option<Vec<u64>>,
    dirty: bool,
    sample: Option<[u8; 3]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_crop_expands_and_shrinks_in_absolute_coords() {
        let old = Rect::new(100.0, 120.0, 200.0, 160.0);
        // 相对文档往外扩 50：绝对选区一起扩，不缩画面。
        let grow = frame_crop_abs(old, Rect::new(-50.0, -20.0, 300.0, 200.0), (1536, 960));
        assert_eq!(grow, Rect::new(50.0, 100.0, 300.0, 200.0));
        // 往内缩 30：只改选区尺寸，原点跟着走。
        let shrink = frame_crop_abs(old, Rect::new(30.0, 20.0, 140.0, 100.0), (1536, 960));
        assert_eq!(shrink, Rect::new(130.0, 140.0, 140.0, 100.0));
        // 超出冻结帧被钳制。
        let clamp = frame_crop_abs(old, Rect::new(150.0, 100.0, 300.0, 300.0), (400, 400));
        assert_eq!(clamp, Rect::new(250.0, 220.0, 150.0, 180.0));
    }
}
