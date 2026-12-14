//! 叠加层与指针光标：选框、旋转手柄、悬停框、曲线手柄。

use padada_core::{AnnotationKind, Pt, Rect};
use padada_ui::editor;
use padada_ui::map::ImageMap;
use padada_ui::theme;
use egui::{Color32, Context, Ui};

use super::super::cursor;
use super::ShownEdit;
use crate::app::{App, Drag};

impl App {
    pub(super) fn view_edit_overlays(&mut self, ctx: &Context, ui: &mut Ui, shown: &ShownEdit) -> bool {
        let frame = &shown.frame;
        let selected_frames = &shown.selected_frames;
        let hover_bounds = shown.hover_bounds;
        let handling_capture_drag = shown.handling_capture_drag;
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
            // 目标是对**当前底图**算的；换图后即使显示尺寸碰巧相同，身份也要更新。
            self.preview_target_src = match self.doc.as_ref() {
                Some(doc) => std::sync::Arc::downgrade(&doc.image),
                None => std::sync::Weak::new(),
            };
        }

        if matches!(self.drag, Drag::PanningCanvas { .. }) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if handling_capture_drag || matches!(self.drag, Drag::ResizingFrame { .. }) {
            if let Some(icon) = cursor::active(&self.drag) {
                ctx.set_cursor_icon(icon);
            }
        }
        if handling_capture_drag || self.image_picker.is_pending() {
            return false;
        }
        if frame.pan_started {
            self.commit_text_buffer();
            self.start_canvas_pan(&ctx, frame.image_rect);
            return false;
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
                for (_, b) in selected_frames {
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
                for (_, b) in selected_frames {
                    editor::paint_selection_frame(ui.painter(), *b, &|p| map.to_screen(p));
                }
                editor::paint_selection_box(ui.painter(), g, &|p| map.to_screen(p));
            } else {
                for (id, b) in selected_frames {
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
            for (_, b) in selected_frames {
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
            let over_dot = matches!(self.drag, Drag::None) && rotation_dot.is_some_and(|h| h.distance(p) <= 9.0)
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
                        let map = ImageMap::new(frame.image_rect.min, frame.spx);
                        for pt in a.points.iter().take(2) {
                            let p = map.to_screen(*pt);
                            ui.painter().circle_filled(p, 4.0, theme::text_on_accent());
                            ui.painter().circle_stroke(
                                p,
                                5.0,
                                egui::Stroke::new(1.5, theme::capture_accent()),
                            );
                        }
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

        // 边缘光标：悬停标注手柄/本体、截图绿框边沿时给出方向光标；
        // 在绿框边沿按下则起一次「拖边沿移动选区」的拖拽，本帧输入到此为止。
        if self.edge_cursor(ctx, frame, shown.shifted_capture_map, rotation_dot) {
            return false;
        }

        true
    }
}
