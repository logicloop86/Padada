//! 描边带的几何断言：圆的线头、圆的拐角、尖角轮廓，以及「预览 vs 导出」。
//!
//! 这里不跑 GPU：直接把 mesh 的三角形当多边形做点包含测试 / 光栅化，
//! 因此断的是"预览真的会画成什么形状"，而不是"代码调了哪个函数"。

use egui::{pos2, Color32, Mesh, Pos2};

use super::*;

const BLACK: Color32 = Color32::from_rgb(0, 0, 0);

fn mesh_bbox(mesh: &Mesh) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in &mesh.vertices {
        b.0 = b.0.min(v.pos.x);
        b.1 = b.1.min(v.pos.y);
        b.2 = b.2.max(v.pos.x);
        b.3 = b.3.max(v.pos.y);
    }
    b
}

fn in_tri(a: Pos2, b: Pos2, c: Pos2, p: Pos2) -> bool {
    let side = |p1: Pos2, p2: Pos2, p3: Pos2| {
        (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
    };
    let d1 = side(p, a, b);
    let d2 = side(p, b, c);
    let d3 = side(p, c, a);
    if side(a, b, c).abs() <= f32::EPSILON {
        return false;
    }
    (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0) || (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0)
}

fn covered(mesh: &Mesh, p: Pos2) -> bool {
    mesh.indices.chunks_exact(3).any(|t| {
        in_tri(
            mesh.vertices[t[0] as usize].pos,
            mesh.vertices[t[1] as usize].pos,
            mesh.vertices[t[2] as usize].pos,
            p,
        )
    })
}

/// 3×3 超采样光栅化：任一点被三角形覆盖过半就算墨迹。
fn rasterize(mesh: &Mesh, w: u32, h: u32) -> Vec<bool> {
    let mut out = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for sy in 0..3 {
                for sx in 0..3 {
                    let p = pos2(
                        x as f32 + (sx as f32 + 0.5) / 3.0,
                        y as f32 + (sy as f32 + 0.5) / 3.0,
                    );
                    if covered(mesh, p) {
                        hits += 1;
                    }
                }
            }
            out[(y * w + x) as usize] = hits >= 5;
        }
    }
    out
}

fn ink_bbox(mask: &[bool], w: u32, h: u32) -> Option<(f32, f32, f32, f32)> {
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                let (x0, y0, x1, y1) = b.unwrap_or((x as f32, y as f32, x as f32, y as f32));
                b = Some((
                    x0.min(x as f32),
                    y0.min(y as f32),
                    x1.max(x as f32),
                    y1.max(y as f32),
                ));
            }
        }
    }
    b
}

/// 线头必须是半圆：两端各多出半个线宽。平头会让两端各短半个线宽。
#[test]
fn round_caps_extend_half_a_width_past_both_ends() {
    let mesh = stroke_mesh(&[pos2(10.0, 50.0), pos2(90.0, 50.0)], false, 10.0, BLACK);
    let (x0, y0, x1, y1) = mesh_bbox(&mesh);
    assert!((x0 - 5.0).abs() < 0.2, "左端 x0={x0}，应为 10-5=5");
    assert!((x1 - 95.0).abs() < 0.2, "右端 x1={x1}，应为 90+5=95");
    assert!((y0 - 45.0).abs() < 0.2, "上边 y0={y0}");
    assert!((y1 - 55.0).abs() < 0.2, "下边 y1={y1}");
}

/// 90° 拐角的外侧必须走圆弧：圆弧上（距拐点 4.5px）有墨，倒角（弦）上那一块没有。
#[test]
fn round_join_fills_the_arc_not_the_bevel() {
    let corner = pos2(50.0, 50.0);
    let mesh = stroke_mesh(
        &[pos2(10.0, 50.0), corner, pos2(50.0, 90.0)],
        false,
        10.0,
        BLACK,
    );
    // 外侧角平分线方向（右下）。
    let dir = egui::vec2(1.0, -1.0).normalized();
    let on_arc = corner + dir * 4.5;
    let outside = corner + dir * 5.6;
    assert!(covered(&mesh, on_arc), "圆弧内 {on_arc:?} 应该被覆盖（倒角会漏掉这里）");
    assert!(!covered(&mesh, outside), "{outside:?} 超出半宽，不该有墨");
    // 拐角的墨迹不会超过半宽（有 miter limit 兜底，不会尖出去）。
    let (_, y0, x1, _) = mesh_bbox(&mesh);
    assert!(x1 <= 55.1, "拐角右侧 x1={x1} 不应超过半宽");
    assert!(y0 >= 44.9, "拐角上侧 y0={y0} 不应超过半宽");
}

/// 闭合矩形轮廓保持尖角（与导出矩形的 LineJoin::Miter 一致）：
/// 四个角上，距角点 6px 的对角点（圆弧够不到）必须有墨。
#[test]
fn miter_outline_keeps_square_corners() {
    // paint_outline 需要 Painter；这里直接调同一个内部 miter 版本。
    let painter_mesh = stroke_mesh_with(
        &[
            pos2(20.0, 20.0),
            pos2(80.0, 20.0),
            pos2(80.0, 80.0),
            pos2(20.0, 80.0),
        ],
        true,
        10.0,
        BLACK,
        LineJoin::Miter,
    );
    let sharp = pos2(16.0, 16.0); // 距角点 5.66px，圆弧(5px)够不到，尖角覆盖得到
    assert!(covered(&painter_mesh, sharp), "尖角 {sharp:?} 应被覆盖");
    let (x0, y0, _, _) = mesh_bbox(&painter_mesh);
    assert!(x0 <= 15.1, "尖角左边界 x0={x0} 应到 15");
    assert!(y0 <= 15.1, "尖角上边界 y0={y0} 应到 15");
}

/// 圆角连接不能把线画"胖"：任意点都不该超出半宽。
#[test]
fn round_join_never_exceeds_half_width() {
    let pts = [pos2(20.0, 100.0), pos2(60.0, 30.0), pos2(100.0, 100.0)];
    let mesh = stroke_mesh(&pts, false, 12.0, BLACK);
    let half = 6.0;
    for v in &mesh.vertices {
        // 到折线的最短距离必须 <= 半宽（误差 0.05 给浮点）。
        let d = pts
            .windows(2)
            .map(|w| seg_dist(v.pos, w[0], w[1]))
            .fold(f32::MAX, f32::min);
        assert!(d <= half + 0.05, "顶点 {:?} 距折线 {d}，超过半宽 {half}", v.pos);
    }
}

/// 半透明笔迹交叉时，每个位置只接受一次填色。
#[test]
fn self_crossing_stroke_covers_the_crossing_once() {
    let mesh = stroke_mesh(
        &[
            pos2(30.0, 30.0),
            pos2(70.0, 70.0),
            pos2(30.0, 70.0),
            pos2(70.0, 30.0),
        ],
        false,
        10.0,
        BLACK,
    );
    let sample = pos2(50.31, 50.49);
    let count = mesh
        .indices
        .chunks_exact(3)
        .filter(|tri| {
            in_tri(
                mesh.vertices[tri[0] as usize].pos,
                mesh.vertices[tri[1] as usize].pos,
                mesh.vertices[tri[2] as usize].pos,
                sample,
            )
        })
        .count();
    assert_eq!(count, 1);
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= 1e-6 {
        return p.distance(a);
    }
    let t = (((p - a).dot(ab)) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

// ---------------------------------------------------------------------------
// 预览 vs 导出：同一组点，两边各自的墨迹形状必须一致。
// ---------------------------------------------------------------------------

fn export_ink(points: &[[f32; 2]], width: f32, w: u32, h: u32) -> Vec<bool> {
    use padada_core::annotation::{Annotation, AnnotationKind};
    use padada_core::{Doc, Pt};

    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(img);
    let pts: Vec<Pt> = points.iter().map(|p| Pt::new(p[0], p[1])).collect();
    doc.annotations.push(
        Annotation::new(1, AnnotationKind::Pen, pts).with_style([0, 0, 0, 255], width, 16.0),
    );
    let out = padada_core::export::render(&doc);
    out.pixels()
        .map(|p| p.0[0] < 128)
        .collect::<Vec<bool>>()
}

/// a 里有、但 b 的 1px 邻域里没有的像素个数。
fn uncovered_by(a: &[bool], b: &[bool], w: u32, h: u32) -> usize {
    let mut miss = 0;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = (y as u32 * w + x as u32) as usize;
            if !a[i] {
                continue;
            }
            let mut hit = false;
            'near: for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    if b[(ny as u32 * w + nx as u32) as usize] {
                        hit = true;
                        break 'near;
                    }
                }
            }
            if !hit {
                miss += 1;
            }
        }
    }
    miss
}

fn centroid(mask: &[bool], w: u32, h: u32) -> (f32, f32) {
    let mut n = 0.0;
    let (mut sx, mut sy) = (0.0, 0.0);
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                n += 1.0;
                sx += x as f32 + 0.5;
                sy += y as f32 + 0.5;
            }
        }
    }
    if n == 0.0 {
        return (0.0, 0.0);
    }
    (sx / n, sy / n)
}

/// NEXT 第 1 条的验收：90° 拐角 + 30° 拐角 + 圆头，预览与导出的墨迹包围盒
/// 每个方向都不得超过 1.5px，重叠率不得低于 0.90。
#[test]
fn preview_matches_export_ink() {
    const W: u32 = 240;
    const H: u32 = 240;
    let width = 10.0;
    let cases: &[&[[f32; 2]]] = &[
        // 90° 拐角
        &[[30.0, 60.0], [120.0, 60.0], [120.0, 150.0]],
        // 30° 锐角
        &[[40.0, 180.0], [120.0, 100.0], [200.0, 175.0]],
        // 密集采样下的急折返和连续换向。
        &[[100.0, 100.0], [102.0, 100.0], [100.0, 100.5]],
        &[[100.0, 100.0], [102.0, 100.0], [100.0, 100.0]],
        &[[40.0, 100.0], [102.0, 100.0], [100.0, 100.5]],
        &[[80.0, 80.0], [82.0, 80.0], [82.0, 82.0], [84.0, 82.0]],
        &[[40.0, 70.0], [80.0, 70.0], [80.0, 110.0], [120.0, 110.0]],
    ];
    for pts in cases {
        let mesh = stroke_mesh(
            &pts.iter().map(|p| pos2(p[0], p[1])).collect::<Vec<_>>(),
            false,
            width,
            BLACK,
        );
        let mine = rasterize(&mesh, W, H);
        let theirs = export_ink(pts, width, W, H);

        let (a0, b0) = (ink_bbox(&mine, W, H).expect("预览墨迹为空"), ink_bbox(&theirs, W, H).expect("导出墨迹为空"));
        let preview = [a0.0, a0.1, a0.2, a0.3];
        let export = [b0.0, b0.1, b0.2, b0.3];
        for (i, name) in ["left", "top", "right", "bottom"].iter().enumerate() {
            let d = (preview[i] - export[i]).abs();
            assert!(
                d <= 1.5,
                "{name} 边界差 {d}px（预览 {preview:?} vs 导出 {export:?}），超过 1.5px"
            );
        }

        // 形状比对：允许抗锯齿带来的 1px 边缘差，两个方向都必须落在对方 1px 内，
        // 再要求墨迹重心偏差 <= 0.5px（只看包围盒会漏掉"整体偏移"）。
        let miss_a = uncovered_by(&mine, &theirs, W, H);
        let miss_b = uncovered_by(&theirs, &mine, W, H);
        assert_eq!(miss_a, 0, "预览有 {miss_a} 个像素在导出的 1px 之外（{pts:?}）");
        assert_eq!(miss_b, 0, "导出有 {miss_b} 个像素在预览的 1px 之外（{pts:?}）");
        let (mx, my) = centroid(&mine, W, H);
        let (tx, ty) = centroid(&theirs, W, H);
        let drift = ((mx - tx).powi(2) + (my - ty).powi(2)).sqrt();
        assert!(drift <= 0.5, "墨迹重心差 {drift:.2}px（预览 {mx:.2},{my:.2} / 导出 {tx:.2},{ty:.2}）");
    }
}
