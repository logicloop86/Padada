//! 图元真正盖住的像素，而不是顶点的外接矩形。
//!
//! 矩形描边的顶点分布在四条边上，外接框却是整块内部。
//! 用外接框当脏区域，拖动时会把框里的截图整块重采样。
//! 这里按三角形收成细带：同一条边上的三角形并在一起，
//! 横边和竖边只在角上碰到，不会并成实心矩形。

use egui::epaint::{ClippedPrimitive, Primitive};

/// 把一个图元收成若干脏矩形（物理像素，已裁到屏幕内）。
pub fn mesh_cover(prim: &ClippedPrimitive, pixels_per_point: f32, size: [u32; 2]) -> Vec<[i32; 4]> {
    let Primitive::Mesh(mesh) = &prim.primitive else {
        return Vec::new();
    };
    let clip = clip_px(prim.clip_rect, pixels_per_point, size);
    let mut rects = Vec::new();
    for tri in mesh.indices.chunks_exact(3) {
        let (Ok(i0), Ok(i1), Ok(i2)) = (
            usize::try_from(tri[0]),
            usize::try_from(tri[1]),
            usize::try_from(tri[2]),
        ) else {
            continue;
        };
        let (Some(v0), Some(v1), Some(v2)) = (
            mesh.vertices.get(i0),
            mesh.vertices.get(i1),
            mesh.vertices.get(i2),
        ) else {
            continue;
        };
        if let Some(r) = tri_bounds([v0.pos, v1.pos, v2.pos], pixels_per_point, clip) {
            rects.push(r);
        }
    }
    // 画笔轨迹会堆出上千个三角形。逐个合并是 O(n²)，退回整块外接框，
    // 和原来的行为一样。矩形描边只有几十个三角形，走细带。
    if rects.len() > 280 {
        return match bounds_of(&rects) {
            Some(r) => merge_cover(vec![r], size),
            None => Vec::new(),
        };
    }
    merge_cover(rects, size)
}

/// 合并相交的矩形。并集会多出一大块空白时保持分开。
pub fn merge_cover(rects: Vec<[i32; 4]>, size: [u32; 2]) -> Vec<[i32; 4]> {
    let mut flat = Vec::new();
    let mut tall = Vec::new();
    let mut other = Vec::new();
    for mut r in rects {
        r[0] -= 1;
        r[1] -= 1;
        r[2] += 1;
        r[3] += 1;
        let Some(r) = clip_rect(r, size) else {
            continue;
        };
        let w = r[2] - r[0];
        let h = r[3] - r[1];
        if w >= h.saturating_mul(3) {
            absorb(&mut flat, r);
        } else if h >= w.saturating_mul(3) {
            absorb(&mut tall, r);
        } else {
            absorb(&mut other, r);
        }
    }
    flat.retain(|r| r[2] > r[0] && r[3] > r[1]);
    tall.retain(|r| r[2] > r[0] && r[3] > r[1]);
    other.retain(|r| r[2] > r[0] && r[3] > r[1]);
    flat.extend(tall);
    flat.extend(other);
    flat
}

fn absorb(groups: &mut Vec<[i32; 4]>, rect: [i32; 4]) {
    for group in groups.iter_mut() {
        if !overlaps(*group, rect) {
            continue;
        }
        let joined = union(*group, rect);
        let grown = rect_area(joined);
        let separate = rect_area(*group) + rect_area(rect);
        // 1.25 倍：共线的描边段并成一条带；拐角处横竖两条带并完会变成实心，拒绝。
        if grown * 4 <= separate * 5 {
            *group = joined;
            return;
        }
    }
    groups.push(rect);
}

fn tri_bounds(pts: [egui::Pos2; 3], ppp: f32, clip: [i32; 4]) -> Option<[i32; 4]> {
    let mut r = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for p in pts {
        let x = (p.x * ppp).floor() as i32;
        let y = (p.y * ppp).floor() as i32;
        r[0] = r[0].min(x);
        r[1] = r[1].min(y);
        r[2] = r[2].max(x + 1);
        r[3] = r[3].max(y + 1);
    }
    r[0] = r[0].max(clip[0]);
    r[1] = r[1].max(clip[1]);
    r[2] = r[2].min(clip[2]);
    r[3] = r[3].min(clip[3]);
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

fn bounds_of(rects: &[[i32; 4]]) -> Option<[i32; 4]> {
    let mut r = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for b in rects {
        r[0] = r[0].min(b[0]);
        r[1] = r[1].min(b[1]);
        r[2] = r[2].max(b[2]);
        r[3] = r[3].max(b[3]);
    }
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

fn clip_px(rect: egui::Rect, ppp: f32, size: [u32; 2]) -> [i32; 4] {
    [
        (rect.min.x * ppp).floor().max(0.0) as i32,
        (rect.min.y * ppp).floor().max(0.0) as i32,
        (rect.max.x * ppp).ceil().min(size[0] as f32) as i32,
        (rect.max.y * ppp).ceil().min(size[1] as f32) as i32,
    ]
}

fn clip_rect(r: [i32; 4], size: [u32; 2]) -> Option<[i32; 4]> {
    let r = [
        r[0].max(0),
        r[1].max(0),
        r[2].min(size[0] as i32),
        r[3].min(size[1] as i32),
    ];
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

fn union(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn rect_area(r: [i32; 4]) -> u64 {
    (r[2] - r[0]).max(0) as u64 * (r[3] - r[1]).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_stays_four_strips() {
        let size = [1000, 800];
        let (x0, y0, x1, y1, t) = (10, 20, 700, 500, 4);
        let merged = merge_cover(
            vec![
                [x0, y0, x1, y0 + t],
                [x0, y1 - t, x1, y1],
                [x0, y0, x0 + t, y1],
                [x1 - t, y0, x1, y1],
            ],
            size,
        );
        let area: u64 = merged.iter().copied().map(rect_area).sum();
        let bbox = (x1 - x0) as u64 * (y1 - y0) as u64;
        assert!(merged.len() <= 8, "{merged:?}");
        assert!(area * 5 < bbox, "area {area} bbox {bbox}");
    }
}
