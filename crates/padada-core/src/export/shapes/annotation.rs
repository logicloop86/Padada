//! 标注分发：按 AnnotationKind 调各形状；椭圆/箭头/包围盒。

use tiny_skia::{FillRule, PathBuilder, Pixmap, Transform};

use crate::annotation::{Annotation, AnnotationKind};
use crate::export::text::{draw_badge, draw_text};

use super::image::{draw_image_rotated, draw_magnifier, rotated_copy, rotation_transform};
use super::pixel_effects::{
    blur_rotated, draw_spotlight, draw_spotlight_rotated, pixelate_rotated, rect_path,
};
use super::stroke::{polyline_path, stroke_dashes};
use super::{paint_of, stroke_for, stroke_of};

pub(in crate::export) fn draw_annotation(pixmap: &mut Pixmap, a: &Annotation) {
    match &a.kind {
        AnnotationKind::Rect => {
            if a.dash && !a.filled && a.points.len() >= 2 {
                let r = crate::geometry::Rect::from_points(a.points[0], a.points[1]);
                let pts: Vec<crate::geometry::Pt> = [
                    crate::geometry::Pt::new(r.x, r.y),
                    crate::geometry::Pt::new(r.right(), r.y),
                    crate::geometry::Pt::new(r.right(), r.bottom()),
                    crate::geometry::Pt::new(r.x, r.bottom()),
                ]
                .iter()
                .map(|p| a.rotate_point(*p))
                .collect();
                stroke_dashes(pixmap, &pts, true, a);
            } else if let Some(r) = rect_path(a) {
                let paint = paint_of(a.color);
                let t = rotation_transform(a);
                if a.filled {
                    pixmap.fill_path(&r, &paint, FillRule::Winding, t, None);
                } else {
                    pixmap.stroke_path(&r, &paint, &stroke_for(&a.kind, a.width), t, None);
                }
            }
        }
        AnnotationKind::Ellipse => {
            if a.dash && !a.filled {
                if let Some((rx, ry, cx, cy)) = ellipse_geom(a) {
                    let pts: Vec<crate::geometry::Pt> = (0..64)
                        .map(|i| {
                            let t = i as f32 / 64.0 * std::f32::consts::TAU;
                            a.rotate_point(crate::geometry::Pt::new(
                                cx + rx * t.cos(),
                                cy + ry * t.sin(),
                            ))
                        })
                        .collect();
                    stroke_dashes(pixmap, &pts, true, a);
                }
            } else if let Some((rx, ry, cx, cy)) = ellipse_geom(a) {
                if let Some(path) = ellipse_path(cx, cy, rx, ry) {
                    let paint = paint_of(a.color);
                    let t = rotation_transform(a);
                    if a.filled {
                        pixmap.fill_path(&path, &paint, FillRule::Winding, t, None);
                    } else {
                        pixmap.stroke_path(&path, &paint, &stroke_for(&a.kind, a.width), t, None);
                    }
                }
            }
        }
        AnnotationKind::Line => {
            if (a.dash) && a.points.len() >= 2 {
                let pts: Vec<crate::geometry::Pt> = if a.bend.abs() > 0.5 {
                    (0..=24)
                        .filter_map(|i| a.curve_point(i as f32 / 24.0))
                        .map(|p| a.rotate_point(p))
                        .collect()
                } else {
                    vec![
                        a.rotate_point(a.points[0]),
                        a.rotate_point(*a.points.last().unwrap_or(&a.points[0])),
                    ]
                };
                stroke_dashes(pixmap, &pts, false, a);
            } else if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                let from = a.rotate_point(*from);
                let to = a.rotate_point(*to);
                let angled = rotated_copy(a);
                let path = if angled.bend.abs() > 0.5 {
                    angled.curve_control().and_then(|c| {
                        let mut pb = PathBuilder::new();
                        pb.move_to(from.x, from.y);
                        pb.quad_to(c.x, c.y, to.x, to.y);
                        pb.finish()
                    })
                } else {
                    polyline_path(&[from, to], false)
                };
                if let Some(path) = path {
                    pixmap.stroke_path(
                        &path,
                        &paint_of(a.color),
                        &stroke_for(&a.kind, a.width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Arrow => {
            if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                let angled = rotated_copy(a);
                draw_arrow(
                    pixmap,
                    a.rotate_point(*from),
                    a.rotate_point(*to),
                    &angled,
                );
            }
        }
        AnnotationKind::Pen | AnnotationKind::Highlighter => {
            let color = if matches!(a.kind, AnnotationKind::Highlighter) {
                [a.color[0], a.color[1], a.color[2], 96]
            } else {
                a.color
            };
            if a.points.len() >= 2 {
                let mut pts = if a.sketch && matches!(a.kind, AnnotationKind::Pen) {
                    a.sketch_points(0.0)
                } else {
                    a.points.clone()
                };
                let rotate = a.point_rotator();
                for p in &mut pts {
                    *p = rotate(*p);
                }
                if let Some(path) = polyline_path(&pts, false) {
                    let width = if matches!(a.kind, AnnotationKind::Highlighter) {
                        a.width * 4.0
                    } else {
                        a.width
                    };
                    let stroke = stroke_of(width);
                    pixmap.stroke_path(
                        &path,
                        &paint_of(color),
                        &stroke,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Mosaic => {
            if let Some(r) = a.bounds_rect() {
                pixelate_rotated(pixmap, r, a.block.max(3.0), a.rotation_center(), a.rotation);
            }
        }
        AnnotationKind::Blur => {
            if let Some(r) = a.bounds_rect() {
                blur_rotated(
                    pixmap,
                    r,
                    (a.block * 0.6).max(2.0),
                    a.rotation_center(),
                    a.rotation,
                );
            }
        }
        AnnotationKind::Magnifier => {
            if let Some(r) = a.bounds_rect() {
                draw_magnifier(pixmap, a, r);
            }
        }
        AnnotationKind::Image => {
            if let (Some(img), Some(r)) = (a.image.as_ref(), a.bounds_rect()) {
                draw_image_rotated(pixmap, img, r, a.rotation_center(), a.rotation);
            }
        }
        AnnotationKind::Spotlight => {
            if let Some(r) = a.bounds_rect() {
                if a.rotation.abs() > 0.001 {
                    draw_spotlight_rotated(pixmap, r, a.rotation_center(), a.rotation);
                } else {
                    draw_spotlight(pixmap, r);
                }
            }
        }
        AnnotationKind::Text(text) => {
            if let Some(anchor) = a.points.first() {
                draw_text(
                    pixmap,
                    text,
                    *anchor,
                    a.font_size,
                    a.color,
                    a.bold,
                    a.outline,
                    a.rotation,
                    a.rotation_center(),
                );
            }
        }
        AnnotationKind::Number(n) => {
            if let Some(anchor) = a.points.first() {
                draw_badge(pixmap, *anchor, *n, a);
            }
        }
    }
}

impl Annotation {
    /// 面积型标注的矩形区域。
    pub fn bounds_rect(&self) -> Option<crate::geometry::Rect> {
        if self.points.len() < 2 {
            return None;
        }
        let r = crate::geometry::Rect::from_points(self.points[0], self.points[1]);
        if r.is_empty() {
            None
        } else {
            Some(r)
        }
    }
}

fn ellipse_geom(a: &Annotation) -> Option<(f32, f32, f32, f32)> {
    let r = a.bounds_rect()?;
    Some((r.w / 2.0, r.h / 2.0, r.center().x, r.center().y))
}

/// 用四段三次贝塞尔逼近椭圆。
pub(in crate::export) fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<tiny_skia::Path> {
    const K: f32 = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy);
    pb.close();
    pb.finish()
}

fn draw_arrow(pixmap: &mut Pixmap, from: crate::geometry::Pt, to: crate::geometry::Pt, a: &Annotation) {
    let len = from.distance(to);
    if len < 1.0 {
        return;
    }
    let head_len = (a.width * 3.6).max(12.0).min(len * 0.55);
    let head_w = head_len * 0.72;
    let curved = a.bend.abs() > 0.5;
    let dir = if curved {
        let c = a.curve_control().unwrap_or(from);
        let dx = to.x - c.x;
        let dy = to.y - c.y;
        let l = (dx * dx + dy * dy).sqrt().max(0.001);
        (dx / l, dy / l)
    } else {
        ((to.x - from.x) / len, (to.y - from.y) / len)
    };
    let base = (to.x - dir.0 * head_len, to.y - dir.1 * head_len);
    let normal = (-dir.1, dir.0);

    let paint = paint_of(a.color);
    // 杆：曲线时整段描边；直线止于箭头根部，避免钝头。
    if a.dash && !curved {
        stroke_dashes(
            pixmap,
            &[from, crate::geometry::Pt::new(base.0, base.1)],
            false,
            a,
        );
    } else if curved {
        if let Some(c) = a.curve_control() {
            let mut pb = PathBuilder::new();
            pb.move_to(from.x, from.y);
            pb.quad_to(c.x, c.y, to.x, to.y);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_for(&a.kind, a.width), Transform::identity(), None);
            }
        }
    } else if let Some(path) = polyline_path(&[from, crate::geometry::Pt::new(base.0, base.1)], false) {
        pixmap.stroke_path(&path, &paint, &stroke_for(&a.kind, a.width), Transform::identity(), None);
    }
    // 头：实心三角
    let mut pb = PathBuilder::new();
    pb.move_to(to.x, to.y);
    pb.line_to(base.0 + normal.0 * head_w / 2.0, base.1 + normal.1 * head_w / 2.0);
    pb.line_to(base.0 - normal.0 * head_w / 2.0, base.1 - normal.1 * head_w / 2.0);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

