//! 折线描边：自己生成带 miter limit 的带状 mesh。
//!
//! # 为什么不用 epaint 的路径描边
//!
//! epaint 0.37 的折角只有 miter 一种，而且是 `normal / |normal|²`
//! （tessellator.rs:407-421）：直角拐角尖端伸到 2×半宽，正确值应是 √2×半宽；
//! 闭合路径更直接（`CUT_OFF_SHARP_CORNERS = false`，tessellator.rs:461），
//! 连削角都没有。画折线/画笔时每个拐角都"尖出去"，而导出侧（tiny-skia 的
//! `Round` join）没有这个现象。
//!
//! epaint 又不暴露 join 配置，所以这里自己拼一条 ribbon：
//!
//! * 每个顶点算一条共享的左右偏移点（斜接长度上限 `MITER_LIMIT`），
//! * 相邻顶点的偏移点连成四边形（两个三角形），
//! * 相邻四边形**共用**顶点 → 不会有重叠，半透明笔刷也不会在拐角处叠深。
//!
//! miter 被限制后，尖角自然变成小倒角 —— 与 SVG 的 `stroke-miterlimit` 同一语义。
//!
//! # 单位
//!
//! 输入是屏幕点（与 egui 一致），`width` 是屏幕像素宽度。

use egui::{Color32, Mesh, Painter, Pos2, Shape};
use egui::epaint::Vertex;

/// 斜接长度上限（相对半宽）。1.5 ≈ SVG 的 miterlimit 1.5：
/// 转角超过约 48° 就倒角，直角（需要 1.414）仍然保留尖角。
const MITER_LIMIT: f32 = 1.0;

/// 画一条描边折线：预览侧折线/画笔/闭合轮廓的唯一入口。
pub fn paint_polyline(
    painter: &Painter,
    points: &[Pos2],
    closed: bool,
    width: f32,
    color: Color32,
) {
    let n = points.len();
    if n < 2 || width <= 0.0 {
        return;
    }
    let half = width * 0.5;
    let offsets: Vec<(Pos2, Pos2)> = (0..n)
        .map(|i| offsets_at(points, i, closed, half))
        .collect();

    let mut mesh = Mesh::default();
    for (left, right) in &offsets {
        mesh.vertices.push(Vertex {
            pos: *left,
            uv: egui::epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(Vertex {
            pos: *right,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let j = (i + 1) % n;
        let (l0, r0) = (2 * i as u32, 2 * i as u32 + 1);
        let (l1, r1) = (2 * j as u32, 2 * j as u32 + 1);
        // 两个三角形共用同一条边，不会重叠。
        mesh.indices.extend_from_slice(&[l0, r0, r1, l0, r1, l1]);
    }
    painter.add(Shape::mesh(mesh));
}

/// 第 `i` 个顶点处左右两侧的偏移点。
///
/// 斜接方向 = 两侧法线的角平分线；斜接长度 = `half / cos(θ/2)`，超过
/// `half × MITER_LIMIT` 就截断（等于倒角）。
fn offsets_at(points: &[Pos2], i: usize, closed: bool, half: f32) -> (Pos2, Pos2) {
    let n = points.len();
    let cur = points[i];
    let prev = if i == 0 {
        if closed {
            Some(points[n - 1])
        } else {
            None
        }
    } else {
        Some(points[i - 1])
    };
    let next = if i + 1 == n {
        if closed {
            Some(points[0])
        } else {
            None
        }
    } else {
        Some(points[i + 1])
    };

    let dir_to = |a: Pos2, b: Pos2| {
        let d = b - a;
        (d.length() > 1e-4).then(|| d.normalized())
    };
    let incoming = prev.and_then(|p| dir_to(p, cur));
    let outgoing = next.and_then(|p| dir_to(cur, p));

    // 端点（开放路径）：法线直接取唯一一段的方向。
    let (nx, ny) = match (incoming, outgoing) {
        (Some(u), Some(v)) => {
            let n = (u.rot90() + v.rot90()) * 0.5;
            let len = n.length();
            if len < 1e-4 {
                // 180° 折返：没有可用的角平分线，退回入射法线（等价于平头）。
                (u.rot90().x, u.rot90().y)
            } else {
                let unit = n / len;
                // cos(θ/2) = |n|，斜接长度 = half / |n|
                let miter = (1.0 / len).min(MITER_LIMIT);
                (unit.x * miter, unit.y * miter)
            }
        }
        (Some(u), None) => (u.rot90().x, u.rot90().y),
        (None, Some(v)) => (v.rot90().x, v.rot90().y),
        (None, None) => (0.0, 1.0),
    };
    let off = egui::vec2(nx * half, ny * half);
    (cur + off, cur - off)
}
