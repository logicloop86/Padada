//! 基础图元的路径与绘制：矩形/椭圆/折线/箭头。

mod annotation;
mod image;
mod pixel_effects;
mod stroke;

pub use stroke::stroke_outline;
pub(super) use annotation::{draw_annotation, ellipse_path};
pub(super) use pixel_effects::draw_spotlights;

use tiny_skia::{Color, LineCap, LineJoin, Paint, Stroke};

use crate::annotation::AnnotationKind;

pub(super) fn paint_of(color: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = tiny_skia::Shader::SolidColor(Color::from_rgba8(
        color[0], color[1], color[2], color[3],
    ));
    paint
}

/// 按图元类型配置实线。线头保持圆形，矩形轮廓使用尖角。
pub(super) fn stroke_for(kind: &AnnotationKind, width: f32) -> Stroke {
    let mut s = stroke_of(width);
    if matches!(kind, AnnotationKind::Rect) {
        s.line_join = LineJoin::Miter;
        s.miter_limit = 4.0;
    }
    s
}

pub(super) fn stroke_of(width: f32) -> Stroke {
    Stroke {
        width: width.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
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

#[cfg(test)]
mod tests;
