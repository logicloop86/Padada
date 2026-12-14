//! 按下分支：命中手势 / 工具落笔 / 删除 / 新建标注。

use padada_core::{AnnotationKind, Tool};
use egui::Context;

use super::super::selection::{select_for_drag, selection_bounds};

use super::super::TextEditor;
use super::PressInput;
use crate::app::{App, Drag};

impl App {
    pub(super) fn editor_press(&mut self, ctx: &Context, input: &PressInput, dirty: &mut bool) {
        let PressInput { map, image_rect, pointer, pressed, tool, color, width, font_size, additive, group_interior } = *input;
        // 选中文字时，按在四角手柄上 = 缩放（不是移动）。
        // 文字工具刚提交完仍保持选中框可见，所以不限定工具：
        // 只要按中的是当前选中文字的手柄，就优先进入缩放。
        // 选中直线/箭头时，端点手柄优先于包围盒缩放。
        if pressed && !additive && self.multi.len() <= 1 {
            if let (Some(id), Some(p)) = (self.selected, pointer) {
                if let Some(a) = self.doc.as_ref().and_then(|d| d.get(id)) {
                    if matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
                        for endpoint in 0..2 {
                            if let Some(pt) = a.points.get(endpoint) {
                                if (map.to_screen(*pt) - p).length() <= 8.0 {
                                    if let Some(doc) = self.doc.as_mut() {
                                        doc.snapshot();
                                    }
                                    self.drag = Drag::ResizingLineEndpoint { id, endpoint };
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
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

        if !pressed {
            return;
        }
        let Some(p) = pointer else {
            return;
        };
        if !(rotating_handle || image_rect.contains(p)) {
            return;
        }
        let ip = map.to_image(p);
        let Some(doc) = self.doc.as_mut() else {
            return;
        };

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
                                } else if let Some((id, font0, fixed, start_dist, handle)) = text_resize {
                                    doc.snapshot();
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingText {
                                        handle,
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
                                            if matches!(a.kind, AnnotationKind::Mosaic | AnnotationKind::Blur) {
                                                self.block = a.block;
                                            }
                                            if matches!(a.kind, AnnotationKind::Magnifier) {
                                                self.magnifier_zoom = a.zoom;
                                            }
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
                                    *dirty = true;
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
                                *dirty = true;
                            }
                            Tool::Text => {
                                doc.snapshot();
                                if let Some((id, font0, fixed, start_dist, handle)) = text_resize {
                                    self.selected = Some(id);
                                    self.drag = Drag::ResizingText {
                                        handle,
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
                                *dirty = true;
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
                                if let Some(a) = id.and_then(|id| doc.get_mut(id)) {
                                    if tool.is_mosaic_family() {
                                        a.block = self.block;
                                    }
                                    if tool == Tool::Magnifier {
                                        a.zoom = self.magnifier_zoom;
                                    }
                                }
                                if tool == Tool::Spotlight && id.is_some() && self.baked > 0 {
                                    // Remove any previously baked mask before drawing the new hole.
                                    *dirty = true;
                                }
                                self.active_id = id;
                            }
                        }
    }
}
