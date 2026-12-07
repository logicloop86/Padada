//! 基础图元的路径与绘制：矩形/椭圆/折线/箭头。

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::annotation::{Annotation, AnnotationKind};

use super::effects::{blur_region, pixelate};
use super::text::{draw_badge, draw_text};

pub(super) fn paint_of(color: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = tiny_skia::Shader::SolidColor(Color::from_rgba8(
        color[0], color[1], color[2], color[3],
    ));
    paint
}

pub(super) fn stroke_of(width: f32) -> Stroke {
    Stroke {
        width: width.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

pub(super) fn draw_annotation(pixmap: &mut Pixmap, a: &Annotation) {
    match &a.kind {
        AnnotationKind::Rect => {
            if let Some(r) = rect_path(a) {
                let paint = paint_of(a.color);
                if a.filled {
                    pixmap.fill_path(&r, &paint, FillRule::Winding, Transform::identity(), None);
                } else {
                    pixmap.stroke_path(
                        &r,
                        &paint,
                        &stroke_of(a.width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Ellipse => {
            if let Some((rx, ry, cx, cy)) = ellipse_geom(a) {
                if let Some(path) = ellipse_path(cx, cy, rx, ry) {
                    let paint = paint_of(a.color);
                    if a.filled {
                        pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    } else {
                        pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke_of(a.width),
                            Transform::identity(),
                            None,
                        );
                    }
                }
            }
        }
        AnnotationKind::Line => {
            if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                if let Some(path) = polyline_path(&[*from, *to], false) {
                    pixmap.stroke_path(
                        &path,
                        &paint_of(a.color),
                        &stroke_of(a.width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Arrow => {
            if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                draw_arrow(pixmap, *from, *to, a);
            }
        }
        AnnotationKind::Pen | AnnotationKind::Highlighter => {
            let color = if matches!(a.kind, AnnotationKind::Highlighter) {
                [a.color[0], a.color[1], a.color[2], 96]
            } else {
                a.color
            };
            if a.points.len() >= 2 {
                if let Some(path) = polyline_path(&a.points, false) {
                    let width = if matches!(a.kind, AnnotationKind::Highlighter) {
                        a.width * 4.0
                    } else {
                        a.width
                    };
                    pixmap.stroke_path(
                        &path,
                        &paint_of(color),
                        &stroke_of(width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Mosaic => {
            if let Some(r) = a.bounds_rect() {
                pixelate(pixmap, r, a.block.max(3.0));
            }
        }
        AnnotationKind::Blur => {
            if let Some(r) = a.bounds_rect() {
                blur_region(pixmap, r, (a.block * 0.6).max(2.0));
            }
        }
        AnnotationKind::Text(text) => {
            if let Some(anchor) = a.points.first() {
                draw_text(pixmap, text, *anchor, a.font_size, a.color);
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

fn rect_path(a: &Annotation) -> Option<tiny_skia::Path> {
    let r = a.bounds_rect()?;
    let mut pb = PathBuilder::new();
    pb.push_rect(tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h)?);
    pb.finish()
}

fn ellipse_geom(a: &Annotation) -> Option<(f32, f32, f32, f32)> {
    let r = a.bounds_rect()?;
    Some((r.w / 2.0, r.h / 2.0, r.center().x, r.center().y))
}

/// 用四段三次贝塞尔逼近椭圆。
pub(super) fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<tiny_skia::Path> {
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

fn polyline_path(points: &[crate::geometry::Pt], close: bool) -> Option<tiny_skia::Path> {
    if points.is_empty() {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].x, points[0].y);
    for p in &points[1..] {
        pb.line_to(p.x, p.y);
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn draw_arrow(pixmap: &mut Pixmap, from: crate::geometry::Pt, to: crate::geometry::Pt, a: &Annotation) {
    let len = from.distance(to);
    if len < 1.0 {
        return;
    }
    let head_len = (a.width * 3.6).max(12.0).min(len * 0.55);
    let head_w = head_len * 0.72;
    let dir = ((to.x - from.x) / len, (to.y - from.y) / len);
    let base = (to.x - dir.0 * head_len, to.y - dir.1 * head_len);
    let normal = (-dir.1, dir.0);

    let paint = paint_of(a.color);
    // 杆：止于箭头根部，避免钝头
    if let Some(path) = polyline_path(&[from, crate::geometry::Pt::new(base.0, base.1)], false) {
        pixmap.stroke_path(&path, &paint, &stroke_of(a.width), Transform::identity(), None);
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

pub(super) fn clamp_rect(r: crate::geometry::Rect, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = r.x.floor().max(0.0) as u32;
    let y0 = r.y.floor().max(0.0) as u32;
    let x1 = (r.right().ceil().max(0.0) as u32).min(w);
    let y1 = (r.bottom().ceil().max(0.0) as u32).min(h);
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}
