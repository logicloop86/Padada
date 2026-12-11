//! 基础图元的路径与绘制：矩形/椭圆/折线/箭头。

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::annotation::{spotlight_radius, Annotation, AnnotationKind, SPOTLIGHT_DIM_ALPHA};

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

/// 虚线：把折线切成小段后一次性描边。
fn stroke_dashes(pixmap: &mut Pixmap, pts: &[crate::geometry::Pt], closed: bool, a: &Annotation) {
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

/// 按图元类型配置实线。线头保持圆形，矩形轮廓使用尖角。
pub(super) fn stroke_for(kind: &AnnotationKind, width: f32) -> Stroke {
    let mut s = stroke_of(width);
    if matches!(kind, AnnotationKind::Rect) {
        s.line_join = LineJoin::Miter;
        s.miter_limit = 4.0;
    }
    s
}

/// 虚线专用：预览侧用 line_segment 画每一段（平头），这里必须一样，
/// 否则每一小段的端头会各圆出半个线宽，虚线看起来变"胖"。
pub(super) fn stroke_dashed(width: f32) -> Stroke {
    let mut s = stroke_of(width);
    s.line_cap = LineCap::Butt;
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


/// 把插入的图片缩放到目标矩形并叠进画布（alpha 预乘合成）。
fn draw_image(pixmap: &mut Pixmap, src: &image::RgbaImage, rect: crate::geometry::Rect) {
    let x0 = rect.x.round() as i64;
    let y0 = rect.y.round() as i64;
    let w = rect.w.round().max(1.0) as u32;
    let h = rect.h.round().max(1.0) as u32;
    let resized = image::imageops::resize(
        src,
        w.max(1),
        h.max(1),
        image::imageops::FilterType::Triangle,
    );
    let (pw, ph) = (pixmap.width() as i64, pixmap.height() as i64);
    let data = pixmap.data_mut();
    for sy in 0..h as i64 {
        let dy = y0 + sy;
        if dy < 0 || dy >= ph {
            continue;
        }
        for sx in 0..w as i64 {
            let dx = x0 + sx;
            if dx < 0 || dx >= pw {
                continue;
            }
            let s = resized.get_pixel(sx as u32, sy as u32);
            let a = s[3] as u32;
            if a == 0 {
                continue;
            }
            let idx = ((dy * pw + dx) * 4) as usize;
            let inv = 255 - a;
            let sr = (s[0] as u32 * a + 127) / 255;
            let sg = (s[1] as u32 * a + 127) / 255;
            let sb = (s[2] as u32 * a + 127) / 255;
            data[idx] = (sr + data[idx] as u32 * inv / 255) as u8;
            data[idx + 1] = (sg + data[idx + 1] as u32 * inv / 255) as u8;
            data[idx + 2] = (sb + data[idx + 2] as u32 * inv / 255) as u8;
            data[idx + 3] = (a + data[idx + 3] as u32 * inv / 255) as u8;
        }
    }
}


/// 旋转图片：按目标矩形放置后绕中心旋转，逐像素反向采样。
fn draw_image_rotated(
    pixmap: &mut Pixmap,
    src: &image::RgbaImage,
    rect: crate::geometry::Rect,
    center: crate::geometry::Pt,
    angle: f32,
) {
    if angle.abs() < 0.001 || rect.w <= 0.0 || rect.h <= 0.0 {
        draw_image(pixmap, src, rect);
        return;
    }
    let (sin, cos) = angle.sin_cos();
    let rot = |x: f32, y: f32| {
        let dx = x - center.x;
        let dy = y - center.y;
        crate::geometry::Pt::new(center.x + dx * cos - dy * sin, center.y + dx * sin + dy * cos)
    };
    let corners = [
        rot(rect.x, rect.y),
        rot(rect.right(), rect.y),
        rot(rect.right(), rect.bottom()),
        rot(rect.x, rect.bottom()),
    ];
    let x0 = corners.iter().map(|p| p.x).fold(f32::INFINITY, f32::min).floor() as i64;
    let x1 = corners.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let y0 = corners.iter().map(|p| p.y).fold(f32::INFINITY, f32::min).floor() as i64;
    let y1 = corners.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let (pw, ph) = (pixmap.width() as i64, pixmap.height() as i64);
    let (sw, sh) = src.dimensions();
    let data = pixmap.data_mut();
    let (nsin, ncos) = (-angle).sin_cos();
    for y in y0.max(0)..y1.min(ph) {
        for x in x0.max(0)..x1.min(pw) {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let px = center.x + dx * ncos - dy * nsin;
            let py = center.y + dx * nsin + dy * ncos;
            if px < rect.x || py < rect.y || px >= rect.right() || py >= rect.bottom() {
                continue;
            }
            let u = ((px - rect.x) / rect.w).clamp(0.0, 0.999_999);
            let v = ((py - rect.y) / rect.h).clamp(0.0, 0.999_999);
            let s = src.get_pixel((u * sw as f32) as u32, (v * sh as f32) as u32);
            let a = s[3] as u32;
            if a == 0 {
                continue;
            }
            let idx = ((y * pw + x) * 4) as usize;
            let inv = 255 - a;
            let sr = (s[0] as u32 * a + 127) / 255;
            let sg = (s[1] as u32 * a + 127) / 255;
            let sb = (s[2] as u32 * a + 127) / 255;
            data[idx] = (sr + data[idx] as u32 * inv / 255) as u8;
            data[idx + 1] = (sg + data[idx + 1] as u32 * inv / 255) as u8;
            data[idx + 2] = (sb + data[idx + 2] as u32 * inv / 255) as u8;
            data[idx + 3] = (a + data[idx + 3] as u32 * inv / 255) as u8;
        }
    }
}

/// 放大镜贴片：把镜片覆盖的内容放大，画成圆形镜片并加一圈描边。
///
/// 取样中心默认是镜片圆心；`Annotation::source` 有值时取那里（取样点脱离镜片），
/// 并画一条连线 + 一个小圆圈指出取样位置（对齐 CapCap 的 MagnifierAnnotation）。
fn draw_magnifier(pixmap: &mut Pixmap, a: &Annotation, rect: crate::geometry::Rect) {
    let x0 = rect.x.round() as i64;
    let y0 = rect.y.round() as i64;
    let w = rect.w.round().max(2.0) as i64;
    let h = rect.h.round().max(2.0) as i64;
    let (pw, ph) = (pixmap.width() as i64, pixmap.height() as i64);
    let zoom = a.zoom.max(1.2);
    let cx = x0 as f32 + w as f32 / 2.0;
    let cy = y0 as f32 + h as f32 / 2.0;
    let radius = (w.min(h) as f32) / 2.0;
    let ring = crate::annotation::magnifier_ring_width_px(a.width);
    let color = a.color;
    // 取样点可能被拖到画布外（例如裁剪之后）：夹回画布内，保证总有像素可采。
    let sample = a
        .magnifier_sample_point()
        .map(|p| {
            crate::geometry::Pt::new(
                p.x.clamp(0.0, (pw - 1) as f32),
                p.y.clamp(0.0, (ph - 1) as f32),
            )
        })
        .unwrap_or(crate::geometry::Pt::new(cx, cy));

    // 取样窗口：镜片覆盖的源区域边长 = 2·radius/zoom，中心在 sample，四周多留 2px。
    // 取样点脱离镜片时它可能在远处，必须按它开窗——旧的"先拷镜片矩形再在里面采样"
    // 永远只能取到镜片自己那块像素。
    let half = radius / zoom + 2.0;
    let wx0 = ((sample.x - half).floor() as i64).clamp(0, pw);
    let wy0 = ((sample.y - half).floor() as i64).clamp(0, ph);
    let wx1 = ((sample.x + half).ceil() as i64).clamp(0, pw);
    let wy1 = ((sample.y + half).ceil() as i64).clamp(0, ph);
    if wx1 <= wx0 || wy1 <= wy0 {
        return;
    }
    let sw = (wx1 - wx0) as usize;
    let sh = (wy1 - wy0) as usize;
    let mut src = Vec::with_capacity(sw * sh * 4);
    for y in wy0..wy1 {
        for x in wx0..wx1 {
            let idx = ((y * pw + x) * 4) as usize;
            src.extend_from_slice(&pixmap.data()[idx..idx + 4]);
        }
    }

    let data = pixmap.data_mut();
    for dy in 0..h {
        for dx in 0..w {
            let px = x0 + dx;
            let py = y0 + dy;
            if px < 0 || py < 0 || px >= pw || py >= ph {
                continue;
            }
            let vx = px as f32 + 0.5 - cx;
            let vy = py as f32 + 0.5 - cy;
            let dist = (vx * vx + vy * vy).sqrt();
            if dist > radius {
                continue;
            }
            let idx = ((py * pw + px) * 4) as usize;
            if dist > radius - ring {
                // 镜片外圈：用标注颜色画描边。
                data[idx] = ((color[0] as u32 * color[3] as u32 + 127) / 255) as u8;
                data[idx + 1] = ((color[1] as u32 * color[3] as u32 + 127) / 255) as u8;
                data[idx + 2] = ((color[2] as u32 * color[3] as u32 + 127) / 255) as u8;
                data[idx + 3] = 255;
                continue;
            }
            // 以取样点为轴放大：源坐标 = 取样点 + 偏移 / zoom。
            let src_x = (sample.x + vx / zoom).round() as i64;
            let src_y = (sample.y + vy / zoom).round() as i64;
            let sx = (src_x - wx0).clamp(0, sw as i64 - 1) as usize;
            let sy = (src_y - wy0).clamp(0, sh as i64 - 1) as usize;
            let si = (sy * sw + sx) * 4;
            data[idx..idx + 4].copy_from_slice(&src[si..si + 4]);
        }
    }

    // 取样点脱离镜片：连线 + 小圆圈，几何与编辑器预览共用 core 的唯一实现。
    if let Some(g) = a.magnifier_source_geometry() {
        let paint = paint_of(color);
        let mut line = stroke_of(a.width);
        line.line_cap = LineCap::Butt;
        if let Some(path) = polyline_path(&[g.start, g.end], false) {
            pixmap.stroke_path(&path, &paint, &line, Transform::identity(), None);
        }
        if let Some(path) = ellipse_path(g.source.x, g.source.y, g.radius, g.radius) {
            pixmap.stroke_path(&path, &paint, &stroke_of(a.width), Transform::identity(), None);
        }
    }
}

fn rotated_copy(a: &Annotation) -> Annotation {
    let mut b = a.clone();
    b.points = a.points.iter().map(|p| a.rotate_point(*p)).collect();
    b.rotation = 0.0;
    b
}

fn rotation_transform(a: &Annotation) -> Transform {
    if a.rotation.abs() < 0.0001 {
        return Transform::identity();
    }
    let c = a.rotation_center();
    Transform::from_rotate_at(a.rotation.to_degrees(), c.x, c.y)
}

pub(super) fn draw_annotation(pixmap: &mut Pixmap, a: &Annotation) {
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

fn rect_path(a: &Annotation) -> Option<tiny_skia::Path> {
    let r = a.bounds_rect()?;
    let mut pb = PathBuilder::new();
    if a.corner > 0.5 {
        let radius = a.corner.min(r.w * 0.5).min(r.h * 0.5);
        push_round_rect(&mut pb, r.x, r.y, r.w, r.h, radius);
    } else {
        pb.push_rect(tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h)?);
    }
    pb.finish()
}

/// 聚光灯：整张压暗，亮区用 EvenOdd 挖出一个圆角矩形洞。
/// 旋转马赛克：目标像素反旋转到原矩形，按原网格取块中心颜色。
fn pixelate_rotated(
    pixmap: &mut Pixmap,
    rect: crate::geometry::Rect,
    block: f32,
    center: crate::geometry::Pt,
    angle: f32,
) {
    if angle.abs() < 0.001 {
        pixelate(pixmap, rect, block);
        return;
    }
    let b = block.max(2.0);
    let (w, h) = (pixmap.width(), pixmap.height());
    let src = pixmap.data().to_vec();
    let stride = w as usize * 4;
    let (sin, cos) = (-angle).sin_cos();
    let corners = [
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.x, rect.y), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.right(), rect.y), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.right(), rect.bottom()), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.x, rect.bottom()), center, angle),
    ];
    let x0 = corners.iter().map(|p| p.x).fold(f32::INFINITY, f32::min).floor() as i64;
    let x1 = corners.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let y0 = corners.iter().map(|p| p.y).fold(f32::INFINITY, f32::min).floor() as i64;
    let y1 = corners.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let data = pixmap.data_mut();
    for y in y0.max(0)..y1.min(h as i64) {
        for x in x0.max(0)..x1.min(w as i64) {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let px = center.x + dx * cos - dy * sin;
            let py = center.y + dx * sin + dy * cos;
            if px < rect.x || py < rect.y || px >= rect.right() || py >= rect.bottom() {
                continue;
            }
            let bx = rect.x + ((px - rect.x) / b).floor() * b + b / 2.0;
            let by = rect.y + ((py - rect.y) / b).floor() * b + b / 2.0;
            let sx = bx.floor().clamp(0.0, (w - 1) as f32) as usize;
            let sy = by.floor().clamp(0.0, (h - 1) as f32) as usize;
            let si = sy * stride + sx * 4;
            let di = y as usize * stride + x as usize * 4;
            data[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

/// 旋转模糊：先在原矩形上做一次模糊，再按目标像素反旋转采样。
fn blur_rotated(
    pixmap: &mut Pixmap,
    rect: crate::geometry::Rect,
    radius: f32,
    center: crate::geometry::Pt,
    angle: f32,
) {
    if angle.abs() < 0.001 {
        blur_region(pixmap, rect, radius);
        return;
    }
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some(mut temp) = Pixmap::new(w, h) else {
        return;
    };
    temp.data_mut().copy_from_slice(pixmap.data());
    blur_region(&mut temp, rect, radius);
    let (sin, cos) = (-angle).sin_cos();
    let corners = [
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.x, rect.y), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.right(), rect.y), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.right(), rect.bottom()), center, angle),
        crate::annotation::rotate_around(crate::geometry::Pt::new(rect.x, rect.bottom()), center, angle),
    ];
    let x0 = corners.iter().map(|p| p.x).fold(f32::INFINITY, f32::min).floor() as i64;
    let x1 = corners.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let y0 = corners.iter().map(|p| p.y).fold(f32::INFINITY, f32::min).floor() as i64;
    let y1 = corners.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max).ceil() as i64;
    let stride = w as usize * 4;
    let src = temp.data();
    let dst = pixmap.data_mut();
    for y in y0.max(0)..y1.min(h as i64) {
        for x in x0.max(0)..x1.min(w as i64) {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let px = center.x + dx * cos - dy * sin;
            let py = center.y + dx * sin + dy * cos;
            if px < rect.x || py < rect.y || px >= rect.right() || py >= rect.bottom() {
                continue;
            }
            let di = y as usize * stride + x as usize * 4;
            let si = py.floor().clamp(0.0, (h - 1) as f32) as usize * stride
                + px.floor().clamp(0.0, (w - 1) as f32) as usize * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

fn in_round_rect(p: crate::geometry::Pt, r: crate::geometry::Rect, rad: f32) -> bool {
    if p.x < r.x || p.y < r.y || p.x > r.right() || p.y > r.bottom() {
        return false;
    }
    let cx = p.x.clamp(r.x + rad, r.right() - rad);
    let cy = p.y.clamp(r.y + rad, r.bottom() - rad);
    let dx = p.x - cx;
    let dy = p.y - cy;
    dx * dx + dy * dy <= rad * rad
}

/// 旋转聚光灯：目标像素反旋转后判断是否落在圆角亮区外，外圈压暗。
fn draw_spotlight_rotated(
    pixmap: &mut Pixmap,
    r: crate::geometry::Rect,
    center: crate::geometry::Pt,
    angle: f32,
) {
    if angle.abs() < 0.001 {
        draw_spotlight(pixmap, r);
        return;
    }
    let radius = spotlight_radius(r).min(r.w * 0.5).min(r.h * 0.5);
    let (w, h) = (pixmap.width(), pixmap.height());
    let data = pixmap.data_mut();
    let (sin, cos) = (-angle).sin_cos();
    let keep = 255u32 - SPOTLIGHT_DIM_ALPHA as u32;
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let px = center.x + dx * cos - dy * sin;
            let py = center.y + dx * sin + dy * cos;
            if in_round_rect(crate::geometry::Pt::new(px, py), r, radius) {
                continue;
            }
            let i = (y as usize * w as usize + x as usize) * 4;
            for c in 0..3 {
                data[i + c] = (data[i + c] as u32 * keep / 255) as u8;
            }
            data[i + 3] = ((SPOTLIGHT_DIM_ALPHA as u32)
                + data[i + 3] as u32 * keep / 255)
                .min(255) as u8;
        }
    }
}

fn draw_spotlight(pixmap: &mut Pixmap, r: crate::geometry::Rect) {
    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
    let Some(full) = tiny_skia::Rect::from_ltrb(0.0, 0.0, w, h) else {
        return;
    };
    let mut pb = PathBuilder::new();
    pb.push_rect(full);
    let radius = spotlight_radius(r).min(r.w * 0.5).min(r.h * 0.5);
    push_round_rect(&mut pb, r.x, r.y, r.w, r.h, radius);
    let Some(path) = pb.finish() else {
        return;
    };
    let dim = paint_of([0, 0, 0, SPOTLIGHT_DIM_ALPHA]);
    pixmap.fill_path(&path, &dim, FillRule::EvenOdd, Transform::identity(), None);
}

/// 圆角矩形子路径（tiny-skia 0.11 没有 `push_round_rect`）。
fn push_round_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let (x1, y1) = (x + w, y + h);
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.quad_to(x1, y, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.quad_to(x, y1, x, y1 - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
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
mod tests {
    use super::*;
    use crate::annotation::SPOTLIGHT_DIM_ALPHA;
    use crate::document::Doc;
    use crate::geometry::Pt;

    fn spotlight_doc() -> Doc {
        let img = image::RgbaImage::from_pixel(100, 80, image::Rgba([128, 128, 128, 255]));
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Spotlight,
            vec![Pt::new(20.0, 20.0), Pt::new(80.0, 60.0)],
        );
        a.width = 4.0;
        doc.annotations.push(a);
        doc
    }

    #[test]
    fn rotated_spotlight_keeps_rotated_hole() {
        let bg = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
        let mut doc = Doc::new(bg);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Spotlight,
            vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
        );
        a.rotation = std::f32::consts::FRAC_PI_2;
        doc.annotations.push(a);
        let out = crate::export::render(&doc);
        let inside = out.get_pixel(50, 15).0;
        assert!(inside[0] > 240, "inside={:?}", inside);
        let outside = out.get_pixel(10, 50).0;
        assert!(outside[0] < 180, "outside={:?}", outside);
    }

    #[test]
    fn rotated_blur_changes_rotated_area_only() {
        let mut img = image::RgbaImage::new(100, 100);
        for y in 0..100 {
            for x in 0..100 {
                let c = if (x / 2 + y / 2) % 2 == 0 {
                    image::Rgba([255, 0, 0, 255])
                } else {
                    image::Rgba([0, 0, 255, 255])
                };
                img.put_pixel(x, y, c);
            }
        }
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Blur,
            vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
        );
        a.block = 10.0;
        a.rotation = std::f32::consts::FRAC_PI_2;
        doc.annotations.push(a);
        let out = crate::export::render(&doc);
        let inside = out.get_pixel(50, 15).0;
        let base = doc.image.get_pixel(50, 15).0;
        assert_ne!(inside, base);
        let outside = out.get_pixel(10, 50).0;
        let base_out = doc.image.get_pixel(10, 50).0;
        assert_eq!(outside, base_out);
    }

    #[test]
    fn rotated_mosaic_changes_rotated_area_only() {
        let mut img = image::RgbaImage::new(100, 100);
        for y in 0..100 {
            for x in 0..100 {
                let c = if (x / 5) % 2 == 0 {
                    image::Rgba([255, 0, 0, 255])
                } else {
                    image::Rgba([0, 0, 255, 255])
                };
                img.put_pixel(x, y, c);
            }
        }
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Mosaic,
            vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
        );
        a.block = 10.0;
        a.rotation = std::f32::consts::FRAC_PI_2;
        doc.annotations.push(a);
        let out = crate::export::render(&doc);
        let inside = out.get_pixel(50, 15).0;
        let base = doc.image.get_pixel(50, 15).0;
        assert_ne!(inside, base);
        let outside = out.get_pixel(10, 50).0;
        let base_out = doc.image.get_pixel(10, 50).0;
        assert_eq!(outside, base_out);
    }

    #[test]
    fn rotated_image_renders_rotated() {
        let bg = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
        let mut doc = Doc::new(bg);
        let src = image::RgbaImage::from_pixel(40, 20, image::Rgba([220, 20, 20, 255]));
        let mut a = Annotation::new(
            1,
            AnnotationKind::Image,
            vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
        );
        a.image = Some(std::sync::Arc::new(src));
        a.rotation = std::f32::consts::FRAC_PI_2;
        doc.annotations.push(a);
        let out = crate::export::render(&doc);
        let inside = out.get_pixel(50, 15).0;
        assert!(inside[0] > 180 && inside[1] < 80, "inside={:?}", inside);
        let outside = out.get_pixel(10, 50).0;
        assert!(outside[0] > 240 && outside[1] > 240, "outside={:?}", outside);
    }

    #[test]
    fn rotated_rect_renders_rotated() {
        let img = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Rect,
            vec![Pt::new(20.0, 20.0), Pt::new(80.0, 40.0)],
        );
        a.filled = true;
        a.rotation = std::f32::consts::FRAC_PI_2;
        doc.annotations.push(a);
        let out = crate::export::render(&doc);
        let inside = out.get_pixel(50, 10).0;
        assert!(inside[0] > 200 && inside[1] < 90, "inside={:?}", inside);
        let outside = out.get_pixel(20, 30).0;
        assert!(outside[0] > 240 && outside[1] > 240, "outside={:?}", outside);
    }

    #[test]
    fn spotlight_dims_outside_and_keeps_inside() {
        let out = crate::export::render(&spotlight_doc());
        let inside = out.get_pixel(50, 40).0;
        assert_eq!(
            &inside[..3],
            &[128, 128, 128],
            "亮区内部应保持原样，实际 {inside:?}"
        );
        let outside = out.get_pixel(5, 5).0;
        let expected = (128.0 * (1.0 - SPOTLIGHT_DIM_ALPHA as f32 / 255.0)).round() as i32;
        assert!(
            (outside[0] as i32 - expected).abs() <= 2,
            "亮区外应被压暗到约 {expected}，实际 {}",
            outside[0]
        );
    }
#[cfg(test)]
mod magnifier_tests {
    use super::*;

    /// 取一个像素（tiny-skia 只有 data slice，没有 get_pixel）。
    fn px(pm: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * pm.width() + x) * 4) as usize;
        let d = &pm.data()[i..i + 4];
        [d[0], d[1], d[2], d[3]]
    }
    use crate::annotation::{Annotation, AnnotationKind};
    use crate::geometry::Pt;

    /// 镜片必须做到三件事，缺一就是「放大镜看起来有问题」：
    /// 1) 圆外像素一个都不动；
    /// 2) 圆心处的像素就是原图圆心像素（采样以中心为轴）；
    /// 3) 边缘是描边色，不是被拉伸的原图。
    #[test]
    fn lens_only_touches_the_circle_and_samples_about_the_center() {
        let (w, h) = (120u32, 120u32);
        let mut pm = Pixmap::new(w, h).expect("pixmap");
        // 画一张棋盘，便于看出采样是否错位。
        for y in 0..h {
            for x in 0..w {
                let c = if ((x / 6) + (y / 6)) % 2 == 0 { 255u8 } else { 0u8 };
                pm.data_mut()[((y * w + x) * 4) as usize..][..4]
                    .copy_from_slice(&[c, c, c, 255]);
            }
        }
        let before = pm.data().to_vec();
        let mut ann = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(40.0, 40.0), Pt::new(80.0, 80.0)],
        );
        ann.color = [255, 0, 0, 255];
        ann.width = 2.0;
        ann.zoom = 2.0;
        let r = ann.bounds_rect().expect("rect");
        draw_magnifier(&mut pm, &ann, r);
        let after = pm.data().to_vec();
        let (cx, cy) = (60usize, 60usize);
        // 1) 圆外不动
        for y in 0..h as usize {
            for x in 0..w as usize {
                let d = (((x as f32 - cx as f32).powi(2) + (y as f32 - cy as f32).powi(2)) as f32).sqrt();
                if d > 21.0 {
                    let i = (y * w as usize + x) * 4;
                    assert_eq!(before[i..i + 4], after[i..i + 4], "圆外被改写 at ({x},{y})");
                }
            }
        }
        // 2) 圆心像素与原图圆心一致
        let i = (cy * w as usize + cx) * 4;
        assert_eq!(before[i..i + 4], after[i..i + 4], "圆心采样错位");
    }

    /// 取样点脱离镜片后：镜片里必须是取样点周围的像素，且要画连线 + 指示圈；
    /// 默认（source = None）仍然取样镜片下方。
    #[test]
    fn detached_source_samples_elsewhere_and_draws_indicator() {
        let (w, h) = (160u32, 80u32);
        let checker = || {
            let mut pm = Pixmap::new(w, h).expect("pixmap");
            for y in 0..h {
                for x in 0..w {
                    let c = if x < 80 { 0u8 } else { 255u8 };
                    pm.data_mut()[((y * w + x) * 4) as usize..][..4]
                        .copy_from_slice(&[c, c, c, 255]);
                }
            }
            pm
        };
        let mut ann = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(10.0, 20.0), Pt::new(50.0, 60.0)],
        );
        ann.color = [255, 0, 0, 255];
        ann.width = 2.0;
        ann.zoom = 2.0;
        let r = ann.bounds_rect().expect("rect");

        // 默认：镜片压在黑色区域，采样结果仍是黑的。
        let mut pm = checker();
        draw_magnifier(&mut pm, &ann, r);
        let inside = px(&pm, 30, 40);
        assert!(inside[0] < 30, "默认应取样镜片下方（黑）：{inside:?}");

        // 取样点挪到白色区域（距离 90 > 半径 20 + 指示圈 24 + 2）：镜片里必须是白的。
        let mut pm = checker();
        ann.source = Some(Pt::new(120.0, 40.0));
        draw_magnifier(&mut pm, &ann, r);
        let inside = px(&pm, 30, 40);
        assert!(inside[0] > 200, "应取样 source 处的白色：{inside:?}");
        // 连线（镜片右沿 50 → 指示圈左沿 96）与指示圈（圆心 120,40 半径 24）。
        let link = px(&pm, 70, 40);
        assert!(link[0] > 150 && link[1] < 90, "连线应可见：{link:?}");
        let ring = px(&pm, 120, 16);
        assert!(ring[0] > 150 && ring[1] < 90, "指示圈应可见：{ring:?}");
        // 远离镜片与指示圈的地方不许被改。
        let far = px(&pm, 30, 10);
        assert!(far[0] < 30, "镜片外不应被改写：{far:?}");
    }
}

}