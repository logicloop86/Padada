//! 描边：虚线切段、轮廓生成、折线路径。

use tiny_skia::{LineCap, LineJoin, PathBuilder, Pixmap, Stroke, Transform};

use crate::annotation::Annotation;

use super::{paint_of, stroke_of};

/// 虚线：把折线切成小段后一次性描边。
pub(super) fn stroke_dashes(pixmap: &mut Pixmap, pts: &[crate::geometry::Pt], closed: bool, a: &Annotation) {
    let segs = crate::annotation::dashed_segments(
        pts,
        closed,
        (a.width * 3.0).max(2.0),
        (a.width * 2.0).max(1.5),
    );
    if segs.is_empty() {
        return;
    }
    let mut pb = PathBuilder::new();
    for (p0, p1) in segs {
        pb.move_to(p0.x, p0.y);
        pb.line_to(p1.x, p1.y);
    }
    if let Some(path) = pb.finish() {
        pixmap.stroke_path(
            &path,
            &paint_of(a.color),
            &stroke_dashed(a.width),
            Transform::identity(),
            None,
        );
    }
}

/// 虚线专用：预览侧用 line_segment 画每一段（平头），这里必须一样，
/// 否则每一小段的端头会各圆出半个线宽，虚线看起来变"胖"。
fn stroke_dashed(width: f32) -> Stroke {
    let mut s = stroke_of(width);
    s.line_cap = LineCap::Butt;
    s
}

/// 生成可按非零环绕规则填充的描边轮廓，与导出共用圆头与连接规则。
pub fn stroke_outline(
    points: &[crate::geometry::Pt],
    closed: bool,
    width: f32,
    join: LineJoin,
) -> Option<tiny_skia::Path> {
    let mut stroke = stroke_of(width);
    // 预览坐标已经随画布缩放，保留缩放后不足一屏幕点的描边。
    stroke.width = width;
    stroke.line_join = join;
    polyline_path(points, closed)?.stroke(&stroke, 1.0)
}

pub(super) fn polyline_path(points: &[crate::geometry::Pt], close: bool) -> Option<tiny_skia::Path> {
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

