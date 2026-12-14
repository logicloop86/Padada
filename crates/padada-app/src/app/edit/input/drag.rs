//! 拖动/松手分支：移动、缩放、旋转、框选、橡皮与取色。

use padada_core::settings::{FONT_SIZE_MAX, FONT_SIZE_MIN};
use padada_core::{AnnotationKind, Pt, Rect};
use padada_ui::map::ImageMap;
use egui::Context;

use super::super::selection::{is_stroke, select_for_drag};
use super::DragOutcome;
use crate::app::{App, Drag};

impl App {
    pub(super) fn editor_drag(
        &mut self,
        ctx: &Context,
        map: ImageMap,
        image_rect: egui::Rect,
        pointer: Option<egui::Pos2>,
        pressed: bool,
        down: bool,
        released: bool,
    ) -> DragOutcome {
        let Some(doc) = self.doc.as_mut() else {
            return DragOutcome::default();
        };
        let mut dirty = false;
        let mut sample: Option<[u8; 3]> = None;
        let mut live_begin: Option<Vec<u64>> = None;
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
                        Drag::ResizingLineEndpoint { id, endpoint } => {
                            let bounds = doc.bounds();
                            if let Some(a) = doc.get_mut(id) {
                                if let Some(pt) = a.points.get_mut(endpoint) {
                                    *pt = Pt::new(
                                        ip.x.clamp(0.0, bounds.w),
                                        ip.y.clamp(0.0, bounds.h),
                                    );
                                }
                                dirty = true;
                            }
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
                                        // 笔迹按点集缩放：矩形算式 `new.x + (p - original.x) * sx`
                                        // 用的是正宽高，跨轴会丢镜像。走 resize_stroke 保留翻转。
                                        if is_stroke(a) {
                                            if let Some(next) = padada_core::geometry::resize_stroke(
                                                original, handle, ip, bounds, pts,
                                            ) {
                                                a.points = next;
                                                a.rotation = 0.0;
                                            }
                                            continue;
                                        }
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
                            // 线宽不跟着缩放：与矩形/椭圆的手柄行为一致，只改点集几何。
                            // 用 resize_stroke 而不是 resize_by_handle：拖过对角后点集要镜像。
                            if let Some(next) = padada_core::geometry::resize_stroke(
                                original, handle, ip, bounds, &points,
                            ) {
                                if let Some(a) = doc.get_mut(id) {
                                    a.points = next;
                                    a.rotation = 0.0;
                                }
                                dirty = true;
                            }
                        }
                        Drag::ResizingText {
                            handle: _,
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
                            if is_stroke(a) {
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

        DragOutcome { live_begin, dirty, sample }
    }
}
