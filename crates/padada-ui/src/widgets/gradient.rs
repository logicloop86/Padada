//! 渐变填充与圆角补偿：egui 的 Mesh 不支持圆角，圆角渐变必须分两步绘制。

use egui::{pos2, Color32, Rect};


/// 竖向渐变填满一个**直角**矩形 —— 用于铺满 `rect` 后再由调用方补圆角。
///
/// egui 的 `Mesh` 不支持圆角，`rect_filled` 又不支持渐变。
/// 所以「圆角 + 渐变」必须两步做：先铺直角渐变，再用 [`paint_corner_arcs`] 盖上四角。
pub fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    paint_gradient(painter, rect, top, bottom, false);
}

/// 横向渐变（左 → 右）—— 顶栏底色用：真机左上 (35,42,55) → 右上 (28,34,46)。
pub fn paint_horizontal_gradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    paint_gradient(painter, rect, left, right, true);
}

/// 渐变的**唯一实现**：四角着色 + 两个三角形。`horizontal` 决定哪两端同色。
fn paint_gradient(
    painter: &egui::Painter,
    rect: Rect,
    a: Color32,
    b: Color32,
    horizontal: bool,
) {
    let (tl, tr, bl, br) = if horizontal {
        (a, b, a, b)
    } else {
        (a, a, b, b)
    };
    let mut mesh = egui::Mesh::default();
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// CapCap 圆形渐变色珠（美化弹层的背景色预设）。
///
/// 圆的渐变无法直接交给 Mesh（没有圆形裁剪），这里按 12 条水平弦铺色：
/// 每条弦的左右端点由圆方程算出，颜色在上下两端之间插值。开销可忽略，
/// 但视觉上是真正的"圆里装渐变"，而不是两个半圆拼出来的假渐变。
pub fn paint_gradient_bead(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    const STEPS: usize = 12;
    let r = radius.max(1.0);
    for i in 0..STEPS {
        let t0 = i as f32 / STEPS as f32;
        let t1 = (i + 1) as f32 / STEPS as f32;
        let y0 = center.y - r + 2.0 * r * t0;
        let y1 = center.y - r + 2.0 * r * t1;
        // 取两端的较小半弦，保证整条弦都在圆内。
        let dy = (y1 - center.y).abs().max((y0 - center.y).abs());
        let half = (r * r - dy * dy).max(0.0).sqrt();
        if half <= 0.0 {
            continue;
        }
        let c = crate::theme::mix(top, bottom, (t0 + t1) / 2.0);
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(center.x - half, y0),
                egui::pos2(center.x + half, y1),
            ),
            0,
            c,
        );
    }
    painter.circle_stroke(
        center,
        r,
        egui::Stroke::new(1.0, crate::theme::border_divider()),
    );
}

/// 用 `color` 覆盖 `rect` 的四个**圆角之外**的小区域，把直角“削”成圆角。
///
/// 配合 [`paint_vertical_gradient`] 使用：渐变铺满整块 → 四角补背景色 → 视觉上是圆角渐变。
pub fn paint_corner_arcs(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    if radius <= 0.0 {
        return;
    }
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    // (圆心, 角点, 起始角, 结束角)，角度按屏幕坐标（y 向下）
    let corners = [
        (
            pos2(rect.min.x + r, rect.min.y + r),
            rect.left_top(),
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
        ),
        (
            pos2(rect.max.x - r, rect.min.y + r),
            rect.right_top(),
            1.5 * std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        ),
        (
            pos2(rect.max.x - r, rect.max.y - r),
            rect.right_bottom(),
            0.0,
            0.5 * std::f32::consts::PI,
        ),
        (
            pos2(rect.min.x + r, rect.max.y - r),
            rect.left_bottom(),
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
        ),
    ];
    const STEPS: usize = 8;
    for (center, corner, a0, a1) in corners {
        let mut pts = Vec::with_capacity(STEPS + 1);
        for s in 0..=STEPS {
            let t = a0 + (a1 - a0) * (s as f32 / STEPS as f32);
            pts.push(pos2(center.x + r * t.cos(), center.y + r * t.sin()));
        }
        // 角点 → 弧上的每段，组成弓形（= 直角区域减掉圆角）
        for s in 0..STEPS {
            painter.add(egui::Shape::convex_polygon(
                vec![corner, pts[s], pts[s + 1]],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
}
