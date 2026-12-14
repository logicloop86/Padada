//! 标注编辑用例：指针作图、动作分发、文字输入浮层、编辑器视图。

use std::time::Duration;

use padada_core::settings::{FONT_SIZE_MAX, FONT_SIZE_MIN};
use padada_core::shortcut::{Action, Trigger};
use padada_core::toolbar::{effective_shortcut, ToolbarItem};
use padada_core::{Annotation, AnnotationKind, Pt, Rect, Tool};
use padada_platform::clipboard;
use padada_ui::editor::{self, EditorAction, EditorFrame, EditorView};
use padada_ui::keymap;
use padada_ui::map::ImageMap;
use padada_ui::theme;
use egui::{pos2, Color32, Context, Key, Ui};

use super::{image_picker::ImagePick, App, Drag};

/// 正在输入的文字标注。
pub(crate) struct TextEditor {
    pub(crate) id: u64,
    pub(crate) buffer: String,
    /// 重编辑前的原文：编辑期间画布上的文字被临时清空，Esc 取消要能恢复。
    pub(crate) original: String,
    /// 输入框是否已经拿到过焦点（拿到后丢失 = 提交）。
    pub(crate) got_focus: bool,
    composing: bool,
    /// 输入层上一帧的屏幕矩形：判断「点在框内」时不能新建标注。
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
        let over_action_controls = pointer.is_some_and(|p| frame.over_action_controls(p));

        let additive = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
        // 双击已有文字：重新打开输入框编辑（padada 的「双击改字」）。
        // 必须在按下分支之前处理，并清掉拖拽状态，避免双击同时把标注拖走。
        let double = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        if double && !additive && !over_action_controls && self.text_editor.is_none()
            && (self.hand_tool || matches!(self.tool, Tool::Select | Tool::Text))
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
                self.hand_tool = false;
                self.multi.clear();
                self.multi.insert(id);
                self.selected = Some(id);
                self.drag = Drag::None;
                self.active_id = None;
                return;
            }
        }

        if self.hand_tool { return; }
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
        let mut dirty = false;
        let mut sample: Option<[u8; 3]> = None;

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

        // 选中文字时，按在四角手柄上 = 缩放（不是移动）。
        // 文字工具刚提交完仍保持选中框可见，所以不限定工具：
        // 只要按中的是当前选中文字的手柄，就优先进入缩放。
        let handle_press = pressed && !(tool == Tool::Select && additive);
        let single_handle = handle_press && self.multi.len() <= 1;
        let text_resize = if single_handle {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.text_resize_start(&map, p))
        } else {
            None
        };

        let group_rotation = if handle_press && self.multi.len() > 1 {
            pointer.and_then(|p| self.group_rotation_start(&map, p))
        } else {
            None
        };

        // 多选包围盒四角缩放（优先于单标注手柄）。
        let group_resize = if handle_press && self.multi.len() > 1 && group_rotation.is_none() {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.group_resize_start(&map, p))
        } else {
            None
        };

        let rotation_start = if single_handle && group_resize.is_none() && self.multi.len() <= 1 {
            pointer.and_then(|p| self.rotation_start(&map, p))
        } else {
            None
        };

        let rotating_handle = !additive && (rotation_start.is_some() || group_rotation.is_some());
        let bend_start = if single_handle && group_resize.is_none() && rotation_start.is_none() {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.bend_start(&map, p))
        } else {
            None
        };

        // 区域类标注（矩形/椭圆/马赛克/模糊/聚光/图片/放大镜）的角手柄缩放。
        let shape_resize = if single_handle && text_resize.is_none() && group_resize.is_none() && bend_start.is_none() {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.shape_resize_start(&map, p))
        } else {
            None
        };

        // 画笔/荧光笔的角手柄缩放：和区域类一样抓四个角，但按原始点集映射。
        let stroke_resize = if single_handle && text_resize.is_none() && group_resize.is_none() && bend_start.is_none() {
            pointer
                .filter(|p| image_rect.contains(*p))
                .and_then(|p| self.stroke_resize_start(&map, p))
        } else {
            None
        };

        let mut live_begin: Option<Vec<u64>> = None;
        {
            let Some(doc) = self.doc.as_mut() else { return };

            if pressed {
                if let Some(p) = pointer {
                    if rotating_handle || image_rect.contains(p) {
                        let ip = map.to_image(p);
                        match if rotating_handle { Tool::Select } else { tool } {
                            Tool::Select => {
                                if let Some((center, handle, start_angle, originals)) = group_rotation {
                                    doc.snapshot();
                                    self.drag = Drag::RotatingGroup {
                                        center,
                                        handle,
                                        start_angle,
                                        originals,
                                    };
                                } else if let Some((handle, original, originals)) = group_resize {
                                    doc.snapshot();
                                    self.drag = Drag::ResizingGroup {
                                        handle,
                                        original,
                                        originals,
                                    };
                                } else if let Some((id, center, start_angle, start_rotation)) = rotation_start {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::Rotating {
                                        id,
                                        center,
                                        start_angle,
                                        start_rotation,
                                    };
                                } else if let Some(id) = bend_start {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::BendingArrow { id };
                                } else if let Some((id, handle, original, points)) = stroke_resize {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingStroke {
                                        id,
                                        handle,
                                        original,
                                        points,
                                    };
                                } else if let Some((id, handle, original)) = shape_resize {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingShape {
                                        id,
                                        handle,
                                        original,
                                    };
                                } else if let Some((id, font0, fixed, start_dist)) = text_resize {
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
                                    let hit = if group_interior {
                                        hit.filter(|id| self.multi.contains(id)).or(self.selected)
                                    } else { hit };
                                    // 已选中的框内按下 = 拖动这条/这组标注。
                                    // 画笔、荧光笔、直线、箭头只认墨迹：框里的空白按下会掉进
                                    // 「重新框选」，表现就是选中了却拖不动、点一下还取消选择。
                                    // 与绘制共用 selection_bounds，保证「画出来的框」=「能拖的区域」。
                                    let in_selection = !additive
                                        && selection_bounds(doc, &self.multi).is_some_and(|b| {
                                            b.expand(4.0 / map.scale.max(0.001)).contains(ip)
                                        });
                                    if let Some(id) = hit {
                                        let remove_on_click = additive && self.multi.contains(&id);
                                        if !remove_on_click {
                                            select_for_drag(&mut self.multi, &mut self.selected, id, additive);
                                        }
                                        if let Some(a) = doc.get(id) {
                                            self.color = padada_ui::theme::to_color(a.color);
                                            self.width = a.width;
                                            self.font_size = a.font_size;
                                            if a.kind.is_area() {
                                                self.filled = a.filled;
                                            }
                                            self.dash = a.dash;
                                            if matches!(a.kind, AnnotationKind::Text(_)) {
                                                self.bold = a.bold;
                                                self.outline = a.outline;
                                            }
                                            if matches!(a.kind, AnnotationKind::Rect) {
                                                self.rounded = a.corner > 0.5;
                                            }
                                            if matches!(a.kind, AnnotationKind::Pen) {
                                                self.sketch = a.sketch;
                                            }
                                        }
                                        if additive {
                                            self.drag = Drag::PendingSelectionDrag {
                                                origin: ip,
                                                remove_on_click: remove_on_click.then_some(id),
                                            };
                                        } else {
                                            doc.snapshot();
                                            // 放大镜取样圈优先：点它 = 拖取样点，不移动镜片。
                                            let on_source = self.multi.len() == 1 && doc.get(id).is_some_and(|a| {
                                                a.magnifier_source_hit(ip, 4.0 / map.scale)
                                            });
                                            if on_source {
                                                self.drag = Drag::MagnifierSource { id };
                                            } else {
                                                let ids: Vec<u64> =
                                                    self.multi.iter().copied().collect();
                                                self.drag =
                                                    Drag::MovingAnnotations { ids, last: ip };
                                            }
                                        }
                                    } else if in_selection {
                                        doc.snapshot();
                                        self.drag = Drag::MovingAnnotations {
                                            ids: self.multi.iter().copied().collect(),
                                            last: ip,
                                        };
                                    } else {
                                        self.drag = Drag::Marquee {
                                            start: ip,
                                            current: ip,
                                            additive,
                                        };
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
                            Tool::Emoji => {
                                doc.snapshot();
                                if let Some(id) = doc.create(
                                    Tool::Text,
                                    vec![ip],
                                    color,
                                    width,
                                    self.font_size.max(40.0),
                                ) {
                                    if let Some(a) = doc.get_mut(id) {
                                        a.kind = AnnotationKind::Text(self.emoji.clone());
                                        a.font_size = self.font_size.max(40.0);
                                    }
                                    self.selected = Some(id);
                                }
                                dirty = true;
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
                                    // 点在已有文字上：选中并可拖动；双击（松开帧）进编辑。
                                    if additive {
                                        if self.multi.remove(&id) {
                                            if self.selected == Some(id) {
                                                self.selected = self.multi.iter().next().copied();
                                            }
                                        } else {
                                            self.multi.insert(id);
                                            self.selected = Some(id);
                                        }
                                    } else {
                                        self.selected = Some(id);
                                        self.multi.clear();
                                        self.multi.insert(id);
                                        self.drag = Drag::MovingAnnotations { ids: vec![id], last: ip };
                                    }
                                } else if let Some(id) =
                                    doc.create(Tool::Text, vec![ip], color, width, font_size)
                                {
                                    if let Some(a) = doc.get_mut(id) {
                                        a.bold = self.bold;
                                        a.outline = self.outline;
                                    }
                                    self.text_editor = Some(TextEditor {
                                        id,
                                        buffer: String::new(),
                                        original: String::new(),
                                        got_focus: false,
                                        composing: false,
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
                                let press_ip = ctx
                                    .input(|i| i.pointer.press_origin())
                                    .map(|p| map.to_image(p))
                                    .unwrap_or(ip);
                                self.active_id = doc.create(tool, vec![press_ip], color, width, font_size);
                                if matches!(tool, Tool::Pen) {
                                    if let Some(a) = self.active_id.and_then(|id| doc.get_mut(id)) {
                                        a.sketch = self.sketch;
                                    }
                                }
                            }
                            _ => {
                                doc.snapshot();
                                let press_ip = ctx
                                    .input(|i| i.pointer.press_origin())
                                    .map(|p| map.to_image(p))
                                    .unwrap_or(ip);
                                let id = doc.create(tool, vec![press_ip, ip], color, width, font_size);
                                if matches!(
                                    tool,
                                    Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Arrow
                                ) {
                                    if let Some(a) = id.and_then(|id| doc.get_mut(id)) {
                                        if matches!(tool, Tool::Rect | Tool::Ellipse) {
                                            a.filled = self.filled;
                                        }
                                        a.dash = self.dash;
                                        if matches!(tool, Tool::Rect) && self.rounded {
                                            a.corner = 12.0;
                                        }
                                    }
                                }
                                self.active_id = id;
                            }
                        }
                    }
                }
            }

            if down || (released && matches!(self.drag, Drag::PendingSelectionDrag { .. } | Drag::MovingAnnotations { .. })) {
                if let Some(p) = pointer {
                    let ip = map.to_image(p);
                    if let Drag::PendingSelectionDrag { origin, .. } = self.drag {
                        if map.to_screen(origin).distance(p) >= ctx.options(|o| o.input_options.max_click_dist) {
                            doc.snapshot();
                            self.drag = Drag::MovingAnnotations {
                                ids: self.multi.iter().copied().collect(),
                                last: origin,
                            };
                        }
                    }
                    // 只是按住、还没动：先不要进入"拖动中"，
                    // 否则一次普通点选也要白烘一次整图。
                    let moved = match &self.drag {
                        Drag::MovingAnnotations { last, .. } => *last != ip,
                        _ => true,
                    };
                    // 本帧正在被改写的既有标注。先取出来：begin_live 要 &mut self，
                    // 和这里 doc 的 &mut 借用会打架。
                    let live_ids = self.drag.live_annotation_ids();
                    match self.drag.clone() {
                        Drag::MagnifierSource { id } => {
                            // 8pt 是屏幕上的手势阈值（CapCap 的 sourceResetDistance），
                            // 折成图片像素再交给 core。
                            let reset = 8.0 / map.scale.max(0.001);
                            let bounds = doc.bounds();
                            let p = Pt::new(
                                ip.x.clamp(bounds.x, bounds.right()),
                                ip.y.clamp(bounds.y, bounds.bottom()),
                            );
                            if let Some(a) = doc.get_mut(id) {
                                if a.drag_source(p, reset) {
                                    dirty = true;
                                }
                            }
                        }
                        Drag::MovingAnnotations { ids, last } if moved => {
                            for id in &ids {
                                if let Some(a) = doc.get_mut(*id) {
                                    // move_by 而不是 translate：放大镜要钉住旧取样点
                                    // （CapCap 的 translatedPreservingSourceFocus），
                                    // 用 translate 会把取样点一起搬走，连线永远不出现。
                                    a.move_by(ip.x - last.x, ip.y - last.y);
                                }
                            }
                            self.drag = Drag::MovingAnnotations { ids, last: ip };
                            // 拖动期间**不**逐帧重烘焙（见 view_edit 的 live 分支）：
                            // 标注改由矢量叠加跟着指针走，纹理只在手势开始/结束各烘一次。
                            dirty = true;
                        }
                        Drag::RotatingGroup {
                            center,
                            start_angle,
                            originals,
                            ..
                        } => {
                            let angle = (ip.y - center.y).atan2(ip.x - center.x);
                            let delta = angle - start_angle;
                            for (id, pts, rot, old_center) in &originals {
                                if let Some(a) = doc.get_mut(*id) {
                                    let new_center = padada_core::annotation::rotate_around(
                                        *old_center,
                                        center,
                                        delta,
                                    );
                                    let dx = new_center.x - old_center.x;
                                    let dy = new_center.y - old_center.y;
                                    a.points = pts
                                        .iter()
                                        .map(|p| Pt::new(p.x + dx, p.y + dy))
                                        .collect();
                                    a.rotation = rot + delta;
                                }
                            }
                            dirty = true;
                        }
                        Drag::Rotating {
                            id,
                            center,
                            start_angle,
                            start_rotation,
                        } => {
                            if let Some(a) = doc.get_mut(id) {
                                let angle = (ip.y - center.y).atan2(ip.x - center.x);
                                a.rotation = start_rotation + (angle - start_angle);
                            }
                            dirty = true;
                        }
                        Drag::BendingArrow { id } => {
                            if let Some(a) = doc.get_mut(id) {
                                a.set_bend_from_point(ip);
                            }
                            dirty = true;
                        }
                        Drag::ResizingGroup {
                            handle,
                            original,
                            originals,
                        } => {
                            let bounds = doc.bounds();
                            if let Some(new) =
                                padada_core::geometry::resize_by_handle(original, handle, ip, bounds, None)
                            {
                                let sx = new.w / original.w.max(0.001);
                                let sy = new.h / original.h.max(0.001);
                                for (id, pts, font) in &originals {
                                    if let Some(a) = doc.get_mut(*id) {
                                        a.points = pts
                                            .iter()
                                            .map(|p| {
                                                padada_core::Pt::new(
                                                    new.x + (p.x - original.x) * sx,
                                                    new.y + (p.y - original.y) * sy,
                                                )
                                            })
                                            .collect();
                                        if matches!(
                                            a.kind,
                                            AnnotationKind::Text(_) | AnnotationKind::Number(_)
                                        ) {
                                            a.font_size =
                                                (font * ((sx + sy) / 2.0)).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
                                        }
                                        if matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
                                            a.bend *= (sx + sy) / 2.0;
                                        }
                                        if matches!(a.kind, AnnotationKind::Rect) && a.corner > 0.0 {
                                            let avg = (sx + sy) / 2.0;
                                            let max_r = a
                                                .bounds_rect()
                                                .map(|r| r.w.min(r.h) * 0.5)
                                                .unwrap_or(a.corner);
                                            a.corner = (a.corner * avg).min(max_r);
                                        }
                                    }
                                }
                                dirty = true;
                            }
                        }
                        Drag::ResizingShape {
                            id,
                            handle,
                            original,
                        } => {
                            let bounds = doc.bounds();
                            if let Some(new) =
                                padada_core::geometry::resize_by_handle(original, handle, ip, bounds, None)
                            {
                                if let Some(a) = doc.get_mut(id) {
                                    a.set_bounds(new);
                                }
                                dirty = true;
                            }
                        }
                        Drag::ResizingStroke {
                            id,
                            handle,
                            original,
                            points,
                        } => {
                            let bounds = doc.bounds();
                            if let Some(new) =
                                padada_core::geometry::resize_by_handle(original, handle, ip, bounds, None)
                            {
                                if let Some(a) = doc.get_mut(id) {
                                    // 线宽不跟着缩放：与矩形/椭圆的手柄行为一致，只改几何。
                                    let sx = new.w / original.w.max(0.001);
                                    let sy = new.h / original.h.max(0.001);
                                    a.points = points
                                        .iter()
                                        .map(|p| {
                                            Pt::new(
                                                new.x + (p.x - original.x) * sx,
                                                new.y + (p.y - original.y) * sy,
                                            )
                                        })
                                        .collect();
                                }
                                dirty = true;
                            }
                        }
                        Drag::ResizingText {
                            id,
                            font0,
                            fixed,
                            start_dist,
                        } => {
                            let d = ip.distance(fixed).max(1.0);
                            let font = (font0 * d / start_dist).clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
                            if let Some(a) = doc.get_mut(id) {
                                a.font_size = font;
                            }
                            self.font_size = font;
                            dirty = true;
                        }
                        Drag::Marquee {
                            start, additive, ..
                        } => {
                            self.drag = Drag::Marquee {
                                start,
                                current: ip,
                                additive,
                            };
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

                    if dirty && moved && !live_ids.is_empty() {
                        live_begin = Some(live_ids);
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
                if let Drag::PendingSelectionDrag { remove_on_click: Some(id), .. } = self.drag {
                    select_for_drag(&mut self.multi, &mut self.selected, id, true);
                }
                if let Drag::Marquee {
                    start,
                    current,
                    additive,
                } = self.drag.clone()
                {
                    let rect = Rect::from_points(start, current);
                    if rect.w >= 4.0 || rect.h >= 4.0 {
                        let hits: Vec<u64> = doc
                            .annotations
                            .iter()
                            .filter(|a| {
                                let i = a.bounds().intersect(rect);
                                i.w > 0.0 && i.h > 0.0
                            })
                            .map(|a| a.id)
                            .collect();
                        if !additive {
                            self.multi.clear();
                        }
                        self.multi.extend(hits.iter().copied());
                        self.selected = if additive {
                            hits.last().copied().or(self.selected)
                        } else {
                            hits.last().copied()
                        };
                        if let Some(id) = self.selected {
                            if let Some(a) = doc.get(id) {
                                self.color = padada_ui::theme::to_color(a.color);
                                self.width = a.width;
                                self.font_size = a.font_size;
                                if a.kind.is_area() {
                                    self.filled = a.filled;
                                }
                                self.dash = a.dash;
                                if matches!(a.kind, AnnotationKind::Text(_)) {
                                    self.bold = a.bold;
                                    self.outline = a.outline;
                                }
                                if matches!(a.kind, AnnotationKind::Rect) {
                                    self.rounded = a.corner > 0.5;
                                }
                                if matches!(a.kind, AnnotationKind::Pen) {
                                    self.sketch = a.sketch;
                                }
                            }
                        }
                    } else if !additive {
                        self.selected = None;
                        self.multi.clear();
                    }
                }
                if self.active_id.is_some()
                    || matches!(
                        self.drag,
                        Drag::MovingAnnotations { .. }
                            | Drag::ResizingText { .. }
                            | Drag::ResizingShape { .. }
                            | Drag::ResizingGroup { .. }
                            | Drag::BendingArrow { .. }
                            | Drag::Rotating { .. }
                            | Drag::RotatingGroup { .. }
                    )
                {
                    dirty = true;
                }
                self.active_id = None;
                self.drag = Drag::None;
            }
        }

        // 拖动中的标注：从这一帧起由矢量叠加绘制、并从烘焙纹理里排除。
        if let Some(ids) = live_begin {
            self.begin_live(ids);
        }
        if dirty {
            self.preview_dirty = true;
        }
        if let Some(px) = sample {
            let hex = format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]);
            match clipboard::copy_text(&hex) {
                Ok(()) => self.toast_copied(format!("已复制颜色 {hex}")),
                Err(e) => self.toast(format!("复制失败：{e}")),
            }
            self.eyedropper = false;
        }
    }

    /// 进入「拖动中」：这一组标注改由矢量叠加绘制，并从烘焙纹理里排除。
    ///
    /// 只在**真的开始变化**时调用（比如按下后第一次移动），
    /// 避免"点一下就白白重烘一次"。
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
    fn sync_live_annotations(&mut self) {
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
                    if let Some(doc) = self.doc.as_mut() {
                        doc.beautify();
                    }
                    self.preview_dirty = true;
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
    fn binding_pressed(&self, ctx: &Context, action: Action) -> bool {
        let Some(text) = self.settings.shortcuts.get(action.id()) else {
            return false;
        };
        let Some(t) = Trigger::parse(text) else {
            return false;
        };
        keymap::pressed(ctx, t)
    }

    /// 微调选中的标注。每次按键记一步撤销，长按连发也能逐步回退。
    fn nudge_selected(&mut self, dx: f32, dy: f32) {
        let ids: Vec<u64> = if self.multi.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.multi.iter().copied().collect()
        };
        if ids.is_empty() {
            return;
        }
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.snapshot();
        let mut changed = false;
        for id in ids {
            if let Some(a) = doc.get_mut(id) {
                // 方向键微移与鼠标拖动同语义（放大镜钉住取样点）。
                a.move_by(dx, dy);
                changed = true;
            }
        }
        if changed {
            self.preview_dirty = true;
        }
    }

    /// 把一张图片按等比缩进文档中心，作为可编辑的图片标注插入。
    pub(super) fn insert_image_annotation(&mut self, img: image::RgbaImage) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let (dw, dh) = doc.size();
        let (iw, ih) = (img.width().max(1) as f32, img.height().max(1) as f32);
        // 最多占画布一半，避免一插入就把整张截图盖住。
        let scale = ((dw as f32 * 0.5) / iw)
            .min((dh as f32 * 0.5) / ih)
            .min(1.0);
        let w = (iw * scale).max(1.0);
        let h = (ih * scale).max(1.0);
        let rect = Rect::new((dw as f32 - w) / 2.0, (dh as f32 - h) / 2.0, w, h);
        doc.snapshot();
        let id = doc.add_image(std::sync::Arc::new(img), rect);
        self.selected = Some(id);
        self.multi.clear();
        self.multi.insert(id);
        self.drag = Drag::None;
        self.active_id = None;
        self.tool = Tool::Select;
        self.hand_tool = false;
        self.preview_dirty = true;
    }

    /// 让多选集合与文档/primary 保持一致。
    ///
    /// 直接改 selected 的旧代码不需要逐个维护 multi：下一帧这里会自动
    /// 把 multi 收敛成 primary 单值，只有 Shift 点击明确加进来的 id 会保留。
    fn sync_multi(&mut self) {
        {
            let Some(doc) = self.doc.as_ref() else {
                self.selected = None;
                self.multi.clear();
                return;
            };
            self.multi.retain(|id| doc.get(*id).is_some());
            if let Some(id) = self.selected {
                if doc.get(id).is_none() {
                    self.selected = None;
                }
            }
        }
        match self.selected {
            Some(id) => {
                if !self.multi.contains(&id) {
                    self.multi.clear();
                    self.multi.insert(id);
                }
            }
            None => {
                self.selected = self.multi.iter().next().copied();
                if self.selected.is_none() {
                    self.multi.clear();
                }
            }
        }
    }

    /// 样式条当前对应的工具：选择工具时跟随选中标注，否则就是正在使用的工具。
    fn style_tool(&self) -> Tool {
        if self.hand_tool {
            return Tool::Select;
        }
        if self.tool != Tool::Select {
            return self.tool;
        }
        self.selected
            .and_then(|id| self.doc.as_ref().and_then(|doc| doc.get(id)))
            .and_then(|a| a.kind.tool())
            .unwrap_or(Tool::Select)
    }

    /// 取某工具记住的样式（颜色 + 线宽 + 填充 + 字号）；从未单独调过就回落到默认样式。
    pub(crate) fn tool_style(&self, tool: Tool) -> padada_core::settings::ToolStyle {
        self.tool_styles
            .get(&tool)
            .copied()
            .unwrap_or_else(|| padada_core::settings::ToolStyle::fallback(&self.settings))
    }

    /// 把当前样式记到某工具名下。选择工具本身没有样式，跳过。
    fn remember_tool_style(&mut self, tool: Tool) {
        if tool != Tool::Select {
            self.tool_styles.insert(
                tool,
                padada_core::settings::ToolStyle {
                    color: theme::to_rgba(self.color),
                    width: self.width,
                    filled: self.filled,
                    font_size: self.font_size,
                    dash: self.dash,
                    bold: self.bold,
                    rounded: self.rounded,
                    outline: self.outline,
                    sketch: self.sketch,
                },
            );
        }
    }

    /// 记住某个开关的新值：只改这一项，不覆盖同工具的颜色/线宽/字号。
    /// 值没变就不落盘（开关每帧都可能被回调）。
    fn remember_style_toggle(
        &mut self,
        tool: Tool,
        set: impl FnOnce(&mut padada_core::settings::ToolStyle),
    ) {
        if tool == Tool::Select {
            return;
        }
        let before = self.tool_style(tool);
        let mut after = before;
        set(&mut after);
        if after != before {
            self.tool_styles.insert(tool, after);
            self.persist_settings();
        }
    }

    /// 对当前所有选中标注应用一次样式修改（唯一的样式回写入口）。
    fn restyle_selected(&mut self, f: impl Fn(&mut padada_core::Annotation)) {
        let ids: Vec<u64> = if self.multi.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.multi.iter().copied().collect()
        };
        if ids.is_empty() {
            return;
        }
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.snapshot();
        let mut changed = false;
        for id in ids {
            if let Some(a) = doc.get_mut(id) {
                f(a);
                changed = true;
            }
        }
        if changed {
            self.preview_dirty = true;
        }
    }

    /// 选中的文字标注：指针落在选中框四角手柄上（7 屏幕点内）时，
    /// 返回 (id, 当前字号, 对角定点, 按下时两角距离)，用于开始缩放拖拽。
    fn multi_bounds(&self, doc: &padada_core::Doc) -> Option<Rect> {
        selection_bounds(doc, &self.multi)
    }

    fn group_rotation_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(Pt, Pt, f32, Vec<(u64, Vec<Pt>, f32, Pt)>)> {
        let doc = self.doc.as_ref()?;
        let b = self.multi_bounds(doc)?;
        let center = b.center();
        let handle = Pt::new(center.x, b.y - 28.0 / map.scale);
        if map.to_screen(handle).distance(screen) > 9.0 {
            return None;
        }
        let c = map.to_screen(center);
        let start_angle = (screen.y - c.y).atan2(screen.x - c.x);
        let originals = self
            .multi
            .iter()
            .filter_map(|id| {
                doc.get(*id).map(|a| {
                    (
                        *id,
                        a.points.clone(),
                        a.rotation,
                        a.base_bounds().center(),
                    )
                })
            })
            .collect();
        Some((center, handle, start_angle, originals))
    }

    fn rotation_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(u64, Pt, f32, f32)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        let handle = a.rotation_handle(28.0 / map.scale)?;
        if map.to_screen(handle).distance(screen) > 9.0 {
            return None;
        }
        let center = a.rotation_center();
        let c = map.to_screen(center);
        let start_angle = (screen.y - c.y).atan2(screen.x - c.x);
        Some((id, center, start_angle, a.rotation))
    }

    fn bend_start(&self, map: &ImageMap, screen: egui::Pos2) -> Option<u64> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
            return None;
        }
        let h = a.curve_handle()?;
        if h.distance(map.to_image(screen)) <= 8.0 {
            Some(id)
        } else {
            None
        }
    }

    fn group_resize_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(usize, Rect, Vec<(u64, Vec<Pt>, f32)>)> {
        let doc = self.doc.as_ref()?;
        let bounds = self.multi_bounds(doc)?;
        if bounds.w < 2.0 || bounds.h < 2.0 {
            return None;
        }
        let handles = editor::selection_handles(bounds, &|p| map.to_screen(p));
        let idx = handles.iter().position(|h| h.distance(screen) <= 7.0)?;
        let originals = self
            .multi
            .iter()
            .filter_map(|id| {
                doc.get(*id)
                    .map(|a| (*id, a.points.clone(), a.font_size))
            })
            .collect();
        Some(([0, 2, 4, 6][idx], bounds, originals))
    }

    fn shape_resize_start(&self, map: &ImageMap, screen: egui::Pos2) -> Option<(u64, usize, Rect)> {
        let id = self.selected?;
        let doc = self.doc.as_ref()?;
        let a = doc.get(id)?;
        if !a.kind.is_area() {
            return None;
        }
        let bounds = a.bounds();
        let handles = editor::selection_handles(bounds, &|p| map.to_screen(p));
        let idx = handles
            .iter()
            .position(|h| h.distance(screen) <= 7.0)?;
        // 4 个角对应 resize_by_handle 的 0/2/4/6。
        Some((id, [0, 2, 4, 6][idx], bounds))
    }

    /// 画笔/荧光笔的角手柄：返回 (id, 手柄号, 按下时包围盒, 按下时点集)。
    ///
    /// 点集必须在按下时拷贝一份：缩放公式以它为基准，若每帧拿“上一帧结果”再缩放，
    /// 会指数级放大（手指还没动完，笔迹已经飞出画布）。
    fn stroke_resize_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(u64, usize, Rect, Vec<Pt>)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !matches!(a.kind, AnnotationKind::Pen | AnnotationKind::Highlighter) {
            return None;
        }
        let bounds = a.bounds();
        let handles = editor::selection_handles(bounds, &|p| map.to_screen(p));
        let idx = handles.iter().position(|h| h.distance(screen) <= 7.0)?;
        Some((id, [0, 2, 4, 6][idx], bounds, a.points.clone()))
    }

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

/// 一组标注的并集包围盒。
///
/// 选中框的绘制与「按住框内任意一点 = 拖动」必须共用同一份几何，
/// 否则画出来的框和能拖动的区域又会各算一遍（画笔这类细线尤其明显）。
pub(crate) fn selection_bounds(
    doc: &padada_core::Doc,
    ids: &std::collections::BTreeSet<u64>,
) -> Option<Rect> {
    let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
    let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut any = false;
    for id in ids {
        if let Some(a) = doc.get(*id) {
            let b = a.bounds();
            min.x = min.x.min(b.x);
            min.y = min.y.min(b.y);
            max.x = max.x.max(b.right());
            max.y = max.y.max(b.bottom());
            any = true;
        }
    }
    any.then(|| Rect::from_points(min, max))
}

fn select_for_drag(
    members: &mut std::collections::BTreeSet<u64>,
    selected: &mut Option<u64>,
    hit: u64,
    additive: bool,
) {
    if members.is_empty() {
        members.extend(*selected);
    }
    if additive && members.remove(&hit) {
        if *selected == Some(hit) {
            *selected = members.first().copied();
        }
        return;
    }
    if !additive && !members.contains(&hit) {
        members.clear();
    }
    members.insert(hit);
    *selected = Some(hit);
}

mod text_editor;

impl App {
    // ------------------------------------------------------------------
    // 视图
    // ------------------------------------------------------------------

    pub(crate) fn view_edit(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // 拖动结束（松手 / Esc / 切窗口）后，下一帧第一件事就是把标注烘回纹理。
        self.sync_live_annotations();
        // 撤销/重做改了标注数量时，叠加层记录的那组 id 已不可信：先收尾重烘。
        if !self.live_annotations.is_empty() {
            let n_now = self.doc.as_ref().map(|d| d.annotations.len()).unwrap_or(0);
            if n_now != self.baked {
                self.live_annotations.clear();
                self.live_bake_pending = true;
                self.preview_dirty = true;
            }
        }
        // 必须先重建预览纹理再绘制：放在帧尾会让本帧画到已释放的旧纹理，
        // CPU 光栅找不到纹理会把整块选区画成白色（用户看到的“全屏一闪”）。
        // 兜底：指针已经抬起但 active_id 还挂着，说明松开帧的收尾被跳过
        // （快速连画时偶发），下一笔会被当成"还在拖拽"吞掉。这里强制清掉。
        if self.active_id.is_some()
            && !ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released())
        {
            self.active_id = None;
            self.preview_dirty = true;
        }
        // 本帧要不要重烘预览。判定集中在 plan_preview_bake，便于回归测试。
        //
        // 拖动中的标注由矢量叠加实时绘制，这时**绝不按 preview_dirty 逐帧重烘**：
        // 一次烘焙 = 整图光栅（3072×1920 实测 6.4ms）+ 整图 Triangle 重采样
        // （1201×801→1208×808 实测 130ms+）+ 24MB 纹理上传，鼠标一动就是
        // 每帧上百毫秒，手感就是"拖不动"。只在进入/退出拖动时各烘一次：
        // 进入时把它们从纹理里拿掉（否则旧位置留残影），退出时烘回去。
        let n = self.doc.as_ref().map(|d| d.annotations.len()).unwrap_or(0);
        let has_pending = n > self.baked;
        let pending_effect = has_pending
            && self.doc.as_ref().is_some_and(|d| {
                d.annotations[self.baked.min(n)..].iter().any(|a| {
                    matches!(
                        a.kind,
                        AnnotationKind::Mosaic
                            | AnnotationKind::Blur
                            | AnnotationKind::Spotlight
                            | AnnotationKind::Image
                            | AnnotationKind::Magnifier
                    )
                })
            });
        let live = !self.live_annotations.is_empty();
        let plan = plan_preview_bake(
            self.preview_dirty,
            live,
            self.live_bake_pending,
            has_pending,
            pending_effect,
            self.active_id.is_some(),
            self.preview_last.elapsed() < Duration::from_millis(150),
        );
        // A clean screenshot texture can stay on the GPU throughout a shape-only edit.
        // Image identity matters: crop and undo may replace the base without changing the count.
        let vector_only = (self.preview_dirty || self.live_bake_pending)
            && self.preview_base.upgrade().is_some_and(|base| {
                self.doc.as_ref().is_some_and(|doc| {
                    std::sync::Arc::ptr_eq(&base, &doc.image)
                        && super::output::vector_shape_preview(doc)
                })
            });
        let plan = if vector_only {
            self.preview_dirty = false;
            self.live_bake_pending = false;
            PreviewBake::Skip
        } else {
            plan
        };
        match plan {
            PreviewBake::Skip => {}
            PreviewBake::Defer => ctx.request_repaint_after(Duration::from_millis(16)),
            PreviewBake::Now => {
                self.rebuild_preview(&ctx);
                self.preview_last = std::time::Instant::now();
            }
        }
        if live {
            // 拖动中的像素变化由叠加层负责；纹理保持拖动开始时的内容。
            self.preview_dirty = false;
        }
        // 预览图缩放：Ctrl+滚轮、Ctrl+= / Ctrl+-、Ctrl+0 复位。
        let (zoom_in, zoom_out, zoom_reset, wheel) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                cmd && i.key_pressed(Key::Minus),
                cmd && i.key_pressed(Key::Num0),
                // 只有 Ctrl+滚轮才缩放：裸滚轮留给「滚动画布」，
                // 两件事抢同一个手势就会互相打架（对齐 CapCap 的滚动视图语义）。
                if cmd { i.smooth_scroll_delta.y } else { 0.0 },
            )
        });
        if zoom_reset {
            self.canvas_zoom = 1.0;
        }
        if zoom_in {
            self.canvas_zoom =
                (self.canvas_zoom * 1.2).min(padada_ui::editor::ZOOM_MAX);
        }
        if zoom_out {
            self.canvas_zoom =
                (self.canvas_zoom / 1.2).max(padada_ui::editor::ZOOM_MIN);
        }
        if wheel != 0.0 {
            self.canvas_zoom = (self.canvas_zoom * (1.0 + wheel * 0.0015))
                .clamp(padada_ui::editor::ZOOM_MIN, padada_ui::editor::ZOOM_MAX);
        }
        let handling_capture_drag = self.drag.is_capture_adjustment();
        if matches!(self.drag, Drag::ResizingSelection { .. } | Drag::MovingSelection { .. })
            && self.text_editor.is_none()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.go_hidden(&ctx);
            return;
        }
        let full = ui.max_rect();
        self.update_canvas_pan(&ctx, full);
        // 注意：窗口点选（带投影）时 self.frozen 可能是裁剪后的文档图，
        // 用它当“冻结帧尺寸”会把窗口画布映射到整屏，比例尺错掉。
        // 冻结帧纹理始终是整屏，尺寸只认它。
        // 冻结帧像素尺寸以 app 记下来的为准：进编辑器后 CPU 像素与纹理都会释放，
        // 从这里读纹理尺寸会在"整屏直进编辑器"那条路上拿到 None，整张画布的
        // 坐标映射随之退化（表现为画面按 2x 铺出来、位置也偏）。
        let capture_pixels = self.capture_pixels.or_else(|| {
            self.frozen_tex
                .as_ref()
                .map(|t| (t.size()[0] as u32, t.size()[1] as u32))
        });
        let capture_map = capture_pixels.map(|pixels| ImageMap::from_rect(full, pixels));
        // 画布实际画在哪：与 UI 用同一个 canvas_layout 算式（缩放、平移都在里面）。
        // 指针 → 冻结帧像素必须走这张图，否则缩放之后画面缩了、虚线框的命中区
        // 还停在原处，表现就是「缩小后鼠标定位不到边框、也拖不大」。
        // 拖动/缩放选区时，画面必须钉在**按下那一刻**的选区上：
        // 否则选区每帧变大→画布按 canvas_layout 重新居中/缩放→边框被画面越推越远，
        // 手感就是「缩小之后拖不动」。
        let drag_anchor = match self.drag {
            Drag::ResizingSelection { original, .. } | Drag::MovingSelection { original, .. } => {
                Some(original)
            }
            _ => None,
        };
        let canvas_sel = drag_anchor.or(self.selection);
        let canvas_map = match (capture_pixels, canvas_sel, self.doc.as_ref()) {
            (Some(pixels), Some(sel), Some(doc)) => {
                let (dw, dh) = doc.size();
                let preferred = ImageMap::from_rect(full, pixels).rect_to_screen(sel);
                let (frozen_rect, _, _) = padada_ui::editor::frozen_rect_on_screen(
                    Some(preferred),
                    (dw, dh),
                    pixels,
                    sel,
                    self.canvas_zoom,
                    full,
                    self.canvas_offset,
                );
                Some(ImageMap::from_rect(frozen_rect, pixels))
            }
            _ => None,
        };
        let shifted_capture_map = canvas_map.or_else(|| {
            capture_pixels.map(|pixels| ImageMap::from_rect(full.translate(self.canvas_offset), pixels))
        });
        let drag_original = shifted_capture_map.and_then(|map| self.update_capture_drag(&ctx, map));
        let (Some(tex_handle), Some((w, h))) = (
            self.preview_tex.clone(),
            self.doc.as_ref().map(|d| d.size()),
        ) else {
            self.go_hidden(&ctx);
            return;
        };

        let drafting = self
            .active_id
            .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)));
        // 文字就地编辑时框不画在标注上：编辑期间标注文字被临时清空，
        // `bounds()` 会塌成 0。改由输入层的屏幕矩形反算图像坐标（见下），
        // 绿框因此会跟着输入内容变宽，而不是消失。
        let selected_frames: Vec<(u64, Rect)> = if self.text_editor.is_some() {
            Vec::new()
        } else {
            let ids: Vec<u64> = if self.multi.is_empty() {
                self.selected.into_iter().collect()
            } else {
                self.multi.iter().copied().collect()
            };
            ids.iter()
                .filter_map(|id| {
                    self.doc
                        .as_ref()
                        .and_then(|d| d.get(*id))
                        .map(|a| (*id, a.bounds()))
                })
                .collect()
        };
        let hover_bounds = if self.hover != self.selected {
            self.hover
                .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)))
                .map(|a| a.bounds())
        } else {
            None
        };
        
        let can_undo = self.doc.as_ref().map(|d| d.can_undo()).unwrap_or(false);
        let can_redo = self.doc.as_ref().map(|d| d.can_redo()).unwrap_or(false);

        let painter = ui.painter_at(full);

        // 浮动编辑（padada 流程）：画布就地贴在选区上；历史图再编辑没有冻结帧，
        // 走原来的居中自适应布局。
        // 拖动虚线框时，截图停在按下时的位置；只有绿框跟指针走。
        let dragging_frame = matches!(
            self.drag,
            Drag::MovingSelection { .. } | Drag::ResizingSelection { .. }
        );
        let content_sel = if dragging_frame {
            drag_original.or(self.selection)
        } else {
            self.selection
        };
        let capture_rect = capture_map
            .zip(content_sel)
            .map(|(map, sel)| map.rect_to_screen(sel));
        // 虚线框必须和画布同一坐标空间（含缩放/平移），否则缩小后一拖，
        // 框会跳到未缩放时的位置上，看起来就是「边框飞走、拖不动」。
        let frame_rect = if dragging_frame {
            canvas_map
                .zip(self.selection)
                .map(|(map, sel)| map.rect_to_screen(sel))
        } else {
            None
        };
        let drag_preview = if dragging_frame {
            None
        } else {
            (|| {
            let (pixel_w, pixel_h) = capture_pixels?;
            let selection = self.selection?;
            let original = drag_original?;
            let frozen = self.frozen_tex.as_ref()?;
            let uv = egui::Rect::from_min_max(
                pos2(selection.x / pixel_w as f32, selection.y / pixel_h as f32),
                pos2(selection.right() / pixel_w as f32, selection.bottom() / pixel_h as f32),
            );
            let original_preview_rect = self.doc.as_ref()
                .filter(|doc| !doc.annotations.is_empty())
                .and(shifted_capture_map)
                .map(|map| map.rect_to_screen(original));
            Some(editor::CaptureDragPreview { frozen, uv, original_preview_rect })
        })()
        };
        let image_size = if dragging_frame {
            (w, h)
        } else if let (Some(_), Some(sel)) = (&drag_preview, self.selection) {
            (sel.w.round() as u32, sel.h.round() as u32)
        } else {
            (w, h)
        };

        // 背景：冻结帧压暗（无冻结帧时纯黑）。
        // 注意：**不能**给纹理 tint 传黑色——egui 的纹理会乘以 tint 的 rgb，
        // 黑色 tint 会把整张冻结帧乘成纯黑（旧实现就是黑屏）。
        // 正确做法：原色画图，再叠一层半透明黑。
        // 选区贴满整屏时，底图会完全盖住冻结帧和压暗层：这两层每帧要各画
        // 一次 5.9M 像素（4K 下 10–20ms），纯属白费。整屏时直接跳过。
        let covers_full = capture_rect
            .map(|r| {
                r.min.x <= full.min.x + 1.0
                    && r.min.y <= full.min.y + 1.0
                    && r.max.x >= full.max.x - 1.0
                    && r.max.y >= full.max.y - 1.0
            })
            .unwrap_or(false);
        if covers_full {
            // 底图完全盖住整屏，什么背景都不用画。
        } else if let Some(bg) = &self.frozen_tex {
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

        // 非 100% 时底部提示换成倍率，并说明怎么复位（Ctrl+0）。
        // i18n::tr 只接受 'static 文案，倍率是动态数字，所以这里按语言分支。
        let zoom_hint: Option<String> = if (self.canvas_zoom - 1.0).abs() > 0.001 {
            let pct = self.canvas_zoom * 100.0;
            Some(match self.settings.lang {
                padada_core::i18n::Lang::Zh => {
                    format!("缩放 {pct:.0}% · Ctrl+0 复位 · Esc 取消")
                }
                padada_core::i18n::Lang::En => {
                    format!("Zoom {pct:.0}% · Ctrl+0 to reset · Esc to cancel")
                }
            })
        } else {
            None
        };
        // 叠加层 = 尚未烘进纹理的后缀标注 + 正在拖动、被烘焙排除的标注。
        let mut pending: Vec<&Annotation> = self
            .doc
            .as_ref()
            .map(|d| overlay_annotations(d, self.baked, &self.live_annotations))
            .unwrap_or_default();
        if let Some(field) = &self.text_editor {
            pending.retain(|a| a.id != field.id);
        }
        let view = EditorView {
            texture: &tex_handle,
            // 实时镜片采样预览纹理。拖动选区时画布换成冻结帧（capture_drag），
            // 两者不是同一张图，此时宁可让镜片退回半透明底，也不采样错的内容。
            canvas_texture: if drag_preview.is_some() {
                None
            } else {
                Some(editor::CanvasTexture {
                    id: tex_handle.id(),
                    uv: egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                })
            },
            // 编辑态不提供「拖框重裁」：对齐 CapCap，编辑器只标注；改范围按 Esc 回框选态。
            frame_editable: false,
            image_size,
            capture_drag: drag_preview,
            canvas_offset: self.canvas_offset,
            zoom: self.canvas_zoom,
            hand_tool: self.hand_tool,
            preferred_rect: capture_rect,
            frame_rect,
            toolbar: &self.settings.toolbar,
            tool: self.tool,
            color: self.color,
            width: self.width,
            font_size: self.font_size,
            filled: self.filled,
            dash: self.dash,
            bold: self.bold,
            rounded: self.rounded,
            outline: self.outline,
            sketch: self.sketch,
            can_undo,
            can_redo,
            drafting,
            pending: &pending,
            selected: self.selected,
            selected_tool: self
                .doc
                .as_ref()
                .and_then(|d| self.selected.and_then(|id| d.get(id)))
                .and_then(|a| a.kind.tool()),
            hover_bounds,
            crop_draft: self.crop_draft,
            emoji: &self.emoji,
            recording: self.recorder.is_some(),
            lang: self.settings.lang,
            eyedropper: self.eyedropper,
            color_panel: self.color_panel,
            toast: self.toast_text(),
            scale_hint: zoom_hint,
        };
        let frame = editor::show(ui, &view);
        {
            // 8px 量化：同一档尺寸不重烘，避免每帧抖动把输入挤掉。
            let ppp = ctx.pixels_per_point();
            // 向上取整：纹理永不小于显示尺寸，避免整图（含椭圆）被缩小几像素。
            let q = |v: f32| (((v / 8.0).ceil().max(1.0)) * 8.0) as u32;
            let target = (q(frame.image_rect.width() * ppp), q(frame.image_rect.height() * ppp));
            if self.last_image_px != Some(target) {
                self.last_image_px = Some(target);
                // 缩放时不重烘：沿用现有纹理缩放显示，完全不卡；
                // 下一次标注变更会按新尺寸自动重烘，画面自然变清晰。
            }
        }

        if matches!(self.drag, Drag::PanningCanvas { .. }) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if matches!(self.drag, Drag::MovingSelection { .. }) {
            ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if handling_capture_drag || self.image_picker.is_pending() {
            return;
        }
        if frame.pan_started {
            self.commit_text_buffer();
            self.start_canvas_pan(&ctx, frame.image_rect);
            return;
        }

        if let Drag::Marquee {
            start, current, ..
        } = self.drag
        {
            let map = ImageMap::new(frame.image_rect.min, frame.spx);
            let r = egui::Rect::from_two_pos(map.to_screen(start), map.to_screen(current));
            ui.painter().rect_filled(r, 2, theme::accent().gamma_multiply(0.18));
            ui.painter().rect_stroke(
                r,
                2,
                egui::Stroke::new(1.0, theme::accent()),
                egui::StrokeKind::Inside,
            );
        }

        // 文字就地编辑的绿框由 `text_editor_ui` 在同一帧内自己画（框要包住光标），
        // 这里只画「没有在输入时」的选中框。
        if !selected_frames.is_empty() {
            let map = ImageMap::new(frame.image_rect.min, frame.spx);
            let group = if selected_frames.len() > 1 {
                let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
                let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
                for (_, b) in &selected_frames {
                    min.x = min.x.min(b.x);
                    min.y = min.y.min(b.y);
                    max.x = max.x.max(b.right());
                    max.y = max.y.max(b.bottom());
                }
                Some(Rect::from_points(min, max))
            } else {
                None
            };
            if let Some(g) = group {
                for (_, b) in &selected_frames {
                    editor::paint_selection_frame(ui.painter(), *b, &|p| map.to_screen(p));
                }
                editor::paint_selection_box(ui.painter(), g, &|p| map.to_screen(p));
            } else {
                for (id, b) in &selected_frames {
                    if Some(*id) == self.selected {
                        editor::paint_selection_box(ui.painter(), *b, &|p| map.to_screen(p));
                    } else {
                        editor::paint_selection_frame(ui.painter(), *b, &|p| map.to_screen(p));
                    }
                }
            }
        }

        let mut rotation_dot = None;
        if self.text_editor.is_none() && self.multi.len() <= 1 {
            if let Some(id) = self.selected {
                if let Some(a) = self.doc.as_ref().and_then(|d| d.get(id)) {
                    let map = ImageMap::new(frame.image_rect.min, frame.spx);
                    if let Some((top, handle)) =
                        editor::rotation_handle_geometry(a, &|p| map.to_screen(p), frame.spx)
                    {
                        ui.painter().line_segment(
                            [top, handle],
                            egui::Stroke::new(1.0, theme::accent().gamma_multiply(0.6)),
                        );
                        rotation_dot = Some(handle);
                        ui.painter().circle_filled(handle, 5.0, theme::accent());
                        ui.painter().circle_stroke(
                            handle,
                            6.0,
                            egui::Stroke::new(1.0, egui::Color32::WHITE),
                        );
                    }
                }
            }
        }

        if selected_frames.len() > 1 {
            let map = ImageMap::new(frame.image_rect.min, frame.spx);
            let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
            let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
            for (_, b) in &selected_frames {
                min.x = min.x.min(b.x);
                min.y = min.y.min(b.y);
                max.x = max.x.max(b.right());
                max.y = max.y.max(b.bottom());
            }
            let center = Pt::new((min.x + max.x) / 2.0, (min.y + max.y) / 2.0);
            let top = map.to_screen(Pt::new(center.x, min.y - 28.0 / frame.spx));
            let (c, top) = if let Drag::RotatingGroup { center, handle, start_angle, .. } = &self.drag {
                let c = map.to_screen(*center);
                let delta = ctx.pointer_hover_pos().map_or(0.0, |p|
                    (p.y - c.y).atan2(p.x - c.x) - start_angle);
                (c, map.to_screen(padada_core::annotation::rotate_around(*handle, *center, delta)))
            } else {
                (map.to_screen(center), top)
            };
            ui.painter().line_segment(
                [top, c],
                egui::Stroke::new(1.0, theme::accent().gamma_multiply(0.6)),
            );
            rotation_dot = Some(top);
            ui.painter().circle_filled(top, 5.0, theme::accent());
            ui.painter().circle_stroke(
                top,
                6.0,
                egui::Stroke::new(1.0, egui::Color32::WHITE),
            );
        }

        if let Some(p) = ctx.pointer_hover_pos() {
            let rotating = matches!(self.drag, Drag::Rotating { .. } | Drag::RotatingGroup { .. });
            let over_dot = rotation_dot.is_some_and(|h| h.distance(p) <= 9.0)
                && !frame.over_action_controls(p) && !self.hand_tool;
            if rotating || over_dot {
                ctx.set_cursor_icon(egui::CursorIcon::None);
                let painter = ctx.debug_painter();
                let arc: Vec<_> = (0..=20).map(|i| {
                    let a = 0.85 + i as f32 * 0.24;
                    p + egui::vec2(a.cos(), a.sin()) * 8.0
                }).collect();
                let tip = arc[20];
                for (width, color) in [(3.5, Color32::BLACK), (1.7, Color32::WHITE)] {
                    let stroke = egui::Stroke::new(width, color);
                    painter.add(egui::Shape::line(arc.clone(), stroke));
                    painter.add(egui::Shape::line(vec![
                        tip + egui::vec2(-5.0, 0.0), tip, tip + egui::vec2(0.0, -5.0)
                    ], stroke));
                }
            }
        }

        if let Some(b) = hover_bounds {
            let map = ImageMap::new(frame.image_rect.min, frame.spx);
            editor::paint_hover_frame(ui.painter(), b, &|p| map.to_screen(p));
        }
        if self.text_editor.is_none() {
            if let Some(id) = self.selected {
                if let Some(a) = self.doc.as_ref().and_then(|d| d.get(id)) {
                    if matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
                        if let Some(h) = a.curve_handle() {
                            let map = ImageMap::new(frame.image_rect.min, frame.spx);
                            let p = map.to_screen(h);
                            ui.painter().circle_filled(p, 4.0, theme::accent());
                            ui.painter().circle_stroke(
                                p,
                                5.0,
                                egui::Stroke::new(1.0, Color32::WHITE),
                            );
                        }
                    }
                }
            }
        }

        // 编辑态**不再**从绿框/手柄起拖选区：CapCap 的编辑器没有这个交互，
        // 缩放一介入它就会和画布抢同一根边。要改截图范围按 Esc 回框选态。
        // （capture_resize_input 仍留给框选态使用。）

        let (esc, enter, del) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Enter),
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
            for item in ToolbarItem::ALL {
                let Some(t) = effective_shortcut(item, &self.settings.tool_shortcuts) else {
                    continue;
                };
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

        self.apply_editor_actions(&ctx, actions);
        self.editor_input(&ctx, &frame);
        self.text_editor_ui(&ctx, &frame);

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

/// 矢量叠加层要画哪些标注。
///
/// 两类：一是还没烘进纹理的**后缀**（新画的标注），二是正在拖动、
/// 被烘焙纹理**排除**的那一组（它们不在后缀里，必须按 id 并入）。
/// 顺序保持文档顺序 —— 叠加层的层叠关系不能和成品不一致。
fn overlay_annotations<'a>(doc: &'a padada_core::Doc, baked: usize, live: &[u64]) -> Vec<&'a Annotation> {
    let start = baked.min(doc.annotations.len());
    doc.annotations
        .iter()
        .enumerate()
        .filter(|(i, a)| *i >= start || live.contains(&a.id))
        .map(|(_, a)| a)
        .collect()
}

/// 预览纹理这一帧该怎么处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewBake {
    /// 什么都不做（拖动中，或本来就不脏）。
    Skip,
    /// 现在整图重烘。
    Now,
    /// 有未烘焙的标注：先由矢量叠加显示，等手势结束/空闲再烘。
    Defer,
}

/// 预览烘焙的唯一判定。
///
/// 参数里的 idle = 「距上次烘焙不足 150ms」。拖动中的标注已经由矢量叠加
/// 实时绘制，这时 preview_dirty 每帧都为真，但**一次都不能烘** ——
/// 一帧整图光栅 + 重采样 + 上传就是百毫秒级，拖动必然卡死。
fn plan_preview_bake(
    preview_dirty: bool,
    live: bool,
    live_bake_pending: bool,
    has_pending: bool,
    pending_effect: bool,
    busy: bool,
    idle: bool,
) -> PreviewBake {
    if live {
        // 拖动中只在这一组「从纹理里进出」时烘一次。
        return if live_bake_pending {
            PreviewBake::Now
        } else {
            PreviewBake::Skip
        };
    }
    if live_bake_pending {
        // 手势刚结束：必须立刻烘回纹理，不能让标注停在旧位置。
        return PreviewBake::Now;
    }
    if !preview_dirty {
        return PreviewBake::Skip;
    }
    if has_pending && !pending_effect && (busy || idle) {
        PreviewBake::Defer
    } else {
        PreviewBake::Now
    }
}

#[cfg(test)]
mod tests {
    use super::{overlay_annotations, plan_preview_bake, PreviewBake};

    fn plan(
        dirty: bool,
        live: bool,
        live_pending: bool,
        has_pending: bool,
        effect: bool,
        busy: bool,
        idle: bool,
    ) -> PreviewBake {
        plan_preview_bake(dirty, live, live_pending, has_pending, effect, busy, idle)
    }

    #[test]
    fn dragging_a_baked_annotation_does_not_rebake() {
        // 核心回归：移动已画好的标注时 n == baked、preview_dirty 每帧为真，
        // 但纹理一帧都不许再烘（否则就是"移动特别卡"）。
        assert_eq!(plan(true, true, false, false, false, false, false), PreviewBake::Skip);
        assert_eq!(plan(true, true, false, false, false, true, false), PreviewBake::Skip);
    }

    #[test]
    fn entering_and_leaving_the_drag_bakes_exactly_once() {
        // 进入拖动：把标注从纹理里拿掉；退出：烘回去。
        assert_eq!(plan(false, true, true, false, false, false, false), PreviewBake::Now);
        assert_eq!(plan(false, false, true, false, false, false, false), PreviewBake::Now);
    }

    #[test]
    fn drawing_a_new_annotation_still_defers_until_idle() {
        assert_eq!(plan(true, false, false, true, false, true, false), PreviewBake::Defer);
        assert_eq!(plan(true, false, false, true, false, false, true), PreviewBake::Defer);
        assert_eq!(plan(true, false, false, true, false, false, false), PreviewBake::Now);
    }

    #[test]
    fn effects_bake_immediately() {
        assert_eq!(plan(true, false, false, true, true, true, true), PreviewBake::Now);
    }

    #[test]
    fn clean_texture_is_a_noop() {
        assert_eq!(plan(false, false, false, false, false, false, false), PreviewBake::Skip);
    }

    #[test]
    fn additive_selection_survives_a_drag_on_any_member() {
        let mut members = std::collections::BTreeSet::new();
        let mut selected = Some(1);
        super::select_for_drag(&mut members, &mut selected, 2, true);
        super::select_for_drag(&mut members, &mut selected, 3, true);
        super::select_for_drag(&mut members, &mut selected, 1, false);
        assert_eq!(members, [1, 2, 3].into());
        super::select_for_drag(&mut members, &mut selected, 1, true);
        assert_eq!(members, [2, 3].into());
        assert_eq!(selected, Some(2));
        super::select_for_drag(&mut members, &mut selected, 4, false);
        assert_eq!(members, [4].into());
    }

    fn doc_with_three_rects() -> (padada_core::Doc, Vec<u64>) {
        use padada_core::{Pt, Tool};
        let base = image::RgbaImage::from_pixel(32, 32, image::Rgba([0, 0, 0, 0]));
        let mut doc = padada_core::Doc::new(base);
        let mut ids = Vec::new();
        for i in 0..3u32 {
            let x = i as f32 * 8.0;
            ids.push(
                doc.create(
                    Tool::Rect,
                    vec![Pt::new(x, 0.0), Pt::new(x + 4.0, 4.0)],
                    [255, 0, 0, 255],
                    1.0,
                    10.0,
                )
                .expect("rect"),
            );
        }
        (doc, ids)
    }

    #[test]
    fn moved_shapes_can_reuse_background_until_a_pixel_effect_is_added() {
        use crate::app::output::vector_shape_preview;
        let (mut doc, ids) = doc_with_three_rects();
        doc.get_mut(ids[0]).unwrap().move_by(8.0, 4.0);
        assert!(vector_shape_preview(&doc));
        assert_eq!(overlay_annotations(&doc, 0, &[ids[0]]).len(), ids.len());
        doc.get_mut(ids[1]).unwrap().kind = padada_core::AnnotationKind::Blur;
        assert!(!vector_shape_preview(&doc));
    }

    #[test]
    fn live_annotations_are_drawn_as_overlay_even_when_baked() {
        let (doc, ids) = doc_with_three_rects();
        // 三条都已烘进纹理，但第二条正在拖动 → 叠加层只画它（否则旧位置有残影）。
        let got: Vec<u64> = overlay_annotations(&doc, 3, &[ids[1]])
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(got, vec![ids[1]]);
    }

    #[test]
    fn overlay_keeps_document_order_and_never_duplicates() {
        let (doc, ids) = doc_with_three_rects();
        // 后缀从第 1 条开始 + 第 0 条正在拖动：三条都要画，且按文档顺序。
        let got: Vec<u64> = overlay_annotations(&doc, 1, &[ids[0]])
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(got, vec![ids[0], ids[1], ids[2]]);
    }

    #[test]
    fn baked_texture_without_live_has_nothing_to_overlay() {
        let (doc, _) = doc_with_three_rects();
        assert!(overlay_annotations(&doc, 3, &[]).is_empty());
        // baked 大于标注数也不能越界。
        assert!(overlay_annotations(&doc, 99, &[]).is_empty());
    }
}

#[cfg(test)]
mod group_drag_tests;
