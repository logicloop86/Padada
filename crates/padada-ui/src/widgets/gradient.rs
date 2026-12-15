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
/// 过去用 12 条水平色带近似圆，边缘会露出明显的阶梯锯齿。现在按 48 段
/// 三角扇铺真实圆面：顶点按纵向位置取渐变色，最外圈补 1px 透明羽化环，
/// 边缘平滑且颜色过渡连续。
pub fn paint_gradient_bead(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    const SEGMENTS: usize = 48;
    let r = radius.max(1.0);
    let inner_r = (r - 0.5).max(r * 0.75);
    let outer_r = r + 0.5;
    let color_at = |y: f32| -> Color32 {
        let t = ((y - (center.y - r)) / (2.0 * r)).clamp(0.0, 1.0);
        crate::theme::mix(top, bottom, t)
    };
    let feather = |c: Color32| -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 0)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, crate::theme::mix(top, bottom, 0.5));
    for i in 0..SEGMENTS {
        let a = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let (sin, cos) = a.sin_cos();
        let inner = pos2(center.x + cos * inner_r, center.y + sin * inner_r);
        mesh.colored_vertex(inner, color_at(inner.y));
        let outer = pos2(center.x + cos * outer_r, center.y + sin * outer_r);
        mesh.colored_vertex(outer, feather(color_at(outer.y)));
    }
    let idx = |ring: usize, i: usize| -> u32 { 1 + (i % SEGMENTS) as u32 * 2 + ring as u32 };
    for i in 0..SEGMENTS {
        let cur = i;
        let next = i + 1;
        mesh.add_triangle(0, idx(0, cur), idx(0, next));
        mesh.add_triangle(idx(0, cur), idx(1, cur), idx(0, next));
        mesh.add_triangle(idx(0, next), idx(1, cur), idx(1, next));
    }
    painter.add(egui::Shape::mesh(mesh));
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
