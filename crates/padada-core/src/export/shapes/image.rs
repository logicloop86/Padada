//! 图片贴片：普通/旋转图片与放大镜。

use tiny_skia::{LineCap, Pixmap, Transform};

use crate::annotation::Annotation;

use super::annotation::ellipse_path;
use super::stroke::polyline_path;
use super::{paint_of, stroke_of};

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
pub(super) fn draw_image_rotated(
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
pub(super) fn draw_magnifier(pixmap: &mut Pixmap, a: &Annotation, rect: crate::geometry::Rect) {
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

pub(super) fn rotated_copy(a: &Annotation) -> Annotation {
    let mut b = a.clone();
    b.points = a.points.iter().map(|p| a.rotate_point(*p)).collect();
    b.rotation = 0.0;
    b
}

pub(super) fn rotation_transform(a: &Annotation) -> Transform {
    if a.rotation.abs() < 0.0001 {
        return Transform::identity();
    }
    let c = a.rotation_center();
    Transform::from_rotate_at(a.rotation.to_degrees(), c.x, c.y)
}

