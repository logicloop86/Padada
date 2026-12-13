//! 像素效果：旋转马赛克/模糊、聚光灯挖洞与压暗。

use tiny_skia::{FillRule, PathBuilder, Pixmap, Transform};

use crate::annotation::{spotlight_radius, Annotation, SPOTLIGHT_DIM_ALPHA};
use crate::export::effects::{blur_region, pixelate};

use super::paint_of;

pub(super) fn rect_path(a: &Annotation) -> Option<tiny_skia::Path> {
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
pub(super) fn pixelate_rotated(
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
pub(super) fn blur_rotated(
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

/// 多个聚光灯合成：整张图只压暗一次，像素落在任一灯洞里就保持原样。
/// 逐灯调用 `draw_spotlight` 会把 150 alpha 反复叠加，3 个就接近全黑。
pub(crate) fn draw_spotlights(
    pixmap: &mut Pixmap,
    anns: &[&crate::annotation::Annotation],
) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some(mut mask) = Pixmap::new(w, h) else { return };
    let white = paint_of([255, 255, 255, 255]);
    let mut any = false;
    for a in anns {
        if a.points.len() < 2 {
            continue;
        }
        let r = crate::geometry::Rect::from_points(a.points[0], a.points[1]);
        if r.w <= 0.0 || r.h <= 0.0 {
            continue;
        }
        let radius = spotlight_radius(r).min(r.w * 0.5).min(r.h * 0.5);
        let mut pb = PathBuilder::new();
        push_round_rect(&mut pb, r.x, r.y, r.w, r.h, radius);
        let Some(path) = pb.finish() else { continue };
        let transform = if a.rotation.abs() > 0.001 {
            let c = a.rotation_center();
            Transform::from_rotate_at(a.rotation.to_degrees(), c.x, c.y)
        } else {
            Transform::identity()
        };
        // 每个洞单独盖到遮罩上；重叠只取最大覆盖率，不会重复变暗。
        mask.fill_path(&path, &white, FillRule::EvenOdd, transform, None);
        any = true;
    }
    if !any {
        return;
    }
    let keep = (255u32 - SPOTLIGHT_DIM_ALPHA as u32) as f32 / 255.0;
    let dim_a = SPOTLIGHT_DIM_ALPHA as f32;
    let coverage = mask.data().to_vec();
    let data = pixmap.data_mut();
    for i in (0..data.len()).step_by(4) {
        let cov = coverage[i + 3] as f32 / 255.0;
        if cov >= 0.999 {
            continue;
        }
        let factor = keep + cov * (1.0 - keep);
        let a = data[i + 3] as f32;
        for c in 0..3 {
            data[i + c] = (data[i + c] as f32 * factor).round() as u8;
        }
        data[i + 3] = ((dim_a + a * keep) * (1.0 - cov) + a * cov)
            .round()
            .clamp(0.0, 255.0) as u8;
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

pub(super) fn draw_spotlight_rotated(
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

pub(super) fn draw_spotlight(pixmap: &mut Pixmap, r: crate::geometry::Rect) {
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

