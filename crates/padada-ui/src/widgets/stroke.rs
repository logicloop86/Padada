//! 折线描边：自己生成「圆角连接 + 圆头收笔」的带状 mesh。
//!
//! # 为什么不用 epaint 的路径描边
//!
//! epaint 0.37 的折角只有 miter 一种，而且是 normal / |normal|²（tessellator.rs:407-421）：
//! 直角拐角尖端伸到 2×半宽，正确值应是 √2×半宽；闭合路径更直接
//! （CUT_OFF_SHARP_CORNERS = false，tessellator.rs:461），连削角都没有。
//! 画折线/画笔时每个拐角都"尖出去"，而导出侧是 LineJoin::Round。
//!
//! epaint 又不暴露 join / cap 配置，所以这里自己拼：**与 tiny-skia 的
//! Round join + Round cap 同一种几何**，这样预览和导出的折角、线头完全一致
//! （core::export::shapes::stroke_of）。
//!
//! # 拼法
//!
//! 每个拐点拆成「内侧一个交点 + 外侧一段圆弧」：
//!
//! * 内侧取两条内侧偏移线的**交点**（miter，接近折返时按 INNER_MITER_LIMIT 截断），
//!   前后两段共用这一个顶点；
//! * 外侧从进入侧的偏移点沿半径 = 半宽的圆弧走到离开侧的偏移点；
//! * 圆弧用**以内侧交点为顶点的扇形**补，扇形两条边正好是前后两段的端边，
//!   所以整条带子既不重叠也不留缝 —— 半透明笔刷不会在拐角处叠深。
//! * 开放路径两端各加一个半圆扇面（圆头），与 LineCap::Round 一致。
//!
//! # 单位
//!
//! 输入是屏幕点（与 egui 一致），width 是屏幕像素宽度。

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Pos2, Shape, Vec2};

/// 内侧斜接长度上限（相对半宽）。只影响接近 180° 的折返，正常笔画碰不到。
const INNER_MITER_LIMIT: f32 = 8.0;
/// 尖角连接的长度上限（相对半宽），与导出侧矩形的 miter_limit = 4 对齐。
const MITER_LIMIT: f32 = 4.0;
/// 圆弧每段的最大圆心角（弧度，约 9°）：半宽 10px 时弦高 < 0.03px。
const ARC_STEP: f32 = 0.16;
/// 单条圆弧最多分几段，防止病态折返生成上千个三角形。
const ARC_MAX: usize = 24;
/// 小于这个圆心角当作直线：不插圆弧点，密集采样点上也就不堆三角形。
const ARC_MIN: f32 = 0.02;

/// 拐角风格。必须与导出侧一类一类对上：
/// * Round = tiny-skia 的 LineJoin::Round（画笔、折线、箭头）；
/// * Miter = tiny-skia 的 LineJoin::Miter（矩形轮廓，四角保持尖角）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Join {
    Round,
    Miter,
}

/// 画一条开放折线（圆角连接 + 圆头收笔）：画笔、折线、箭头杆的唯一入口。
pub fn paint_polyline(
    painter: &Painter,
    points: &[Pos2],
    closed: bool,
    width: f32,
    color: Color32,
) {
    let mesh = stroke_mesh(points, closed, width, color);
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// 画一条闭合轮廓（尖角连接、无线头）：旋转后的矩形走这里，四角与导出一致。
pub fn paint_outline(painter: &Painter, points: &[Pos2], width: f32, color: Color32) {
    let mesh = stroke_mesh_with(points, true, width, color, Join::Miter);
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// 纯几何：把折线变成三角形带。与 paint_polyline 同一份实现，测试直接调它。
pub fn stroke_mesh(points: &[Pos2], closed: bool, width: f32, color: Color32) -> Mesh {
    stroke_mesh_with(points, closed, width, color, Join::Round)
}

fn stroke_mesh_with(
    points: &[Pos2],
    closed: bool,
    width: f32,
    color: Color32,
    join: Join,
) -> Mesh {
    let pts = dedup(points, closed);
    let n = pts.len();
    if n < 2 || width <= 0.0 {
        return Mesh::default();
    }
    let mut b = Builder::default();
    let half = width * 0.5;

    let secs: Vec<Section> = (0..n)
        .map(|i| section(&pts, i, closed, half, color, join, &mut b))
        .collect();

    // 段与段之间：内点共用，外侧各用自己那一侧的偏移点，拼成两个三角形。
    for i in 0..n - 1 {
        let (s, t) = (&secs[i], &secs[i + 1]);
        b.tri(s.inner, s.outer_out, t.outer_in);
        b.tri(s.inner, t.outer_in, t.inner);
    }

    // 拐角 / 线头的圆弧扇面（锚点由 section 决定：拐角锚在交点，线头锚在端点）。
    for s in &secs {
        for w in s.arc.windows(2) {
            b.tri(s.anchor, w[0], w[1]);
        }
    }

    // 闭合路径最后一段接回起点：闭合环没有线头，只有拐角。
    if closed && n > 2 {
        let (s, t) = (&secs[n - 1], &secs[0]);
        b.tri(s.inner, s.outer_out, t.outer_in);
        b.tri(s.inner, t.outer_in, t.inner);
    }
    b.mesh
}

struct Section {
    /// 扇面顶点：拐角是内侧交点，线头是端点本身。
    anchor: u32,
    /// 内侧交点（前后两段共用）。
    inner: u32,
    /// 进入侧的偏移点（上一段用）。
    outer_in: u32,
    /// 离开侧的偏移点（下一段用）。
    outer_out: u32,
    /// 扇面边界（含两端）。直线拐角退化成空扇面。
    arc: Vec<u32>,
}

#[derive(Default)]
struct Builder {
    mesh: Mesh,
}

impl Builder {
    fn v(&mut self, pos: Pos2, color: Color32) -> u32 {
        let idx = self.mesh.vertices.len() as u32;
        self.mesh.vertices.push(Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
        idx
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.mesh.indices.extend_from_slice(&[a, b, c]);
    }
}

fn section(
    pts: &[Pos2],
    i: usize,
    closed: bool,
    half: f32,
    color: Color32,
    join: Join,
    b: &mut Builder,
) -> Section {
    let n = pts.len();
    let cur = pts[i];
    let prev = if i > 0 {
        Some(pts[i - 1])
    } else if closed {
        Some(pts[n - 1])
    } else {
        None
    };
    let next = if i + 1 < n {
        Some(pts[i + 1])
    } else if closed {
        Some(pts[0])
    } else {
        None
    };

    let (Some(d_in), Some(d_out)) = (
        prev.and_then(|p| unit(p, cur)),
        next.and_then(|q| unit(cur, q)),
    ) else {
        return cap_section(cur, prev, next, half, color, b);
    };

    let n_in = normal(d_in);
    let n_out = normal(d_out);
    let cross = d_in.x * d_out.y - d_in.y * d_out.x;
    let dot = d_in.x * d_out.x + d_in.y * d_out.y;

    let sum = n_in + n_out;
    let sum_len = sum.length();

    // 直线、以及要尖角的闭合轮廓：两侧各一个点，没有圆弧，相邻两段共用整条截面。
    if join == Join::Miter || (cross.abs() < 1e-6 && dot > 0.0) {
        let bis = if sum_len < 1e-4 { n_in } else { sum / sum_len };
        let t = if join == Join::Miter {
            (2.0 * half / sum_len.max(1e-4)).min(half * MITER_LIMIT)
        } else {
            half
        };
        let a = b.v(cur + bis * t, color);
        let c = b.v(cur - bis * t, color);
        return Section {
            anchor: a,
            inner: a,
            outer_in: c,
            outer_out: c,
            arc: Vec::new(),
        };
    }

    // 屏幕 y 向下：cross > 0 表示朝「正法线」那一侧拐，那一侧是内侧。
    // 内侧取两条偏移线的交点（miter）；接近折返时按上限截断，避免长尖刺。
    let inner = if sum_len < 1e-4 {
        // 原路折返：内侧没有交点，退化成端点，外侧走半圆。
        cur
    } else {
        let t = (2.0 * half / sum_len).min(half * INNER_MITER_LIMIT);
        let dir = sum / sum_len;
        cur + if cross > 0.0 { dir * t } else { -dir * t }
    };

    let out_in = cur + if cross > 0.0 { -n_in } else { n_in } * half;
    let out_out = cur + if cross > 0.0 { -n_out } else { n_out } * half;

    let anchor = b.v(inner, color);
    let in_idx = b.v(out_in, color);
    if out_in.distance(out_out) < 0.01 {
        return Section {
            anchor,
            inner: anchor,
            outer_in: in_idx,
            outer_out: in_idx,
            arc: Vec::new(),
        };
    }
    let out_idx = b.v(out_out, color);
    let mid = arc_points(cur, half, out_in - cur, out_out - cur);
    let mut arc = Vec::with_capacity(mid.len() + 2);
    arc.push(in_idx);
    for p in mid {
        arc.push(b.v(p, color));
    }
    arc.push(out_idx);
    Section {
        anchor,
        inner: anchor,
        outer_in: in_idx,
        outer_out: out_idx,
        arc,
    }
}

/// 开放路径的两个端点：横截面两个点 + 半圆扇面（圆头）。
///
/// 截面两点的「正负侧」必须与内部拐点一致，否则前后两段的四边形会拧成蝴蝶结，
/// 竖着的那一段会凭空少掉半边（2026-12-10 实测：预览墨迹比导出窄 1px）。
fn cap_section(
    cur: Pos2,
    prev: Option<Pos2>,
    next: Option<Pos2>,
    half: f32,
    color: Color32,
    b: &mut Builder,
) -> Section {
    // 前进方向：起笔指向下一个点，收笔来自上一个点。
    let forward = match (prev, next) {
        (Some(p), _) => unit(p, cur),
        (_, Some(q)) => unit(cur, q),
        _ => None,
    }
    .unwrap_or(Vec2::new(1.0, 0.0));
    let n = normal(forward);
    let anchor = b.v(cur, color);
    let a = b.v(cur + n * half, color);
    let c = b.v(cur - n * half, color);
    // 半圆必须朝外：起笔朝「-forward」，收笔朝「+forward」。
    // 从 +n 起扫 ±π，中点就是朝外那一侧；扫错方向会把半圆画进线段里。
    let delta = if prev.is_some() {
        -std::f32::consts::PI
    } else {
        std::f32::consts::PI
    };
    let mid = arc_sweep(cur, half, n.y.atan2(n.x), delta);
    let mut arc = Vec::with_capacity(mid.len() + 2);
    arc.push(a);
    for p in mid {
        arc.push(b.v(p, color));
    }
    arc.push(c);
    Section {
        anchor,
        inner: a,
        outer_in: c,
        outer_out: c,
        arc,
    }
}

/// 从单位向量 from 转到 to 的短弧（不含两端），半径 radius。
fn arc_points(center: Pos2, radius: f32, from: Vec2, to: Vec2) -> Vec<Pos2> {
    let a0 = from.y.atan2(from.x);
    let a1 = to.y.atan2(to.x);
    let mut delta = a1 - a0;
    while delta > std::f32::consts::PI {
        delta -= std::f32::consts::TAU;
    }
    while delta < -std::f32::consts::PI {
        delta += std::f32::consts::TAU;
    }
    arc_sweep(center, radius, a0, delta)
}

/// 从 a0 扫 delta 弧度的圆弧（不含两端），半径 radius。
fn arc_sweep(center: Pos2, radius: f32, a0: f32, delta: f32) -> Vec<Pos2> {
    if delta.abs() < ARC_MIN {
        return Vec::new();
    }
    let steps = ((delta.abs() / ARC_STEP).ceil() as usize).clamp(1, ARC_MAX);
    (1..steps)
        .map(|k| {
            let t = a0 + delta * (k as f32 / steps as f32);
            center + Vec2::new(t.cos(), t.sin()) * radius
        })
        .collect()
}

fn unit(a: Pos2, b: Pos2) -> Option<Vec2> {
    let d = b - a;
    (d.length() > 1e-4).then(|| d.normalized())
}

fn normal(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// 去掉重合点（自由手绘会有大量重复采样），闭合路径再去掉与起点重合的收尾点。
fn dedup(points: &[Pos2], closed: bool) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().map_or(true, |q: &Pos2| q.distance(*p) > 0.01) {
            out.push(*p);
        }
    }
    if closed && out.len() > 1 {
        if let (Some(first), Some(last)) = (out.first(), out.last()) {
            if first.distance(*last) <= 0.01 {
                out.pop();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;