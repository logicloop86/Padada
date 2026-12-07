//! 选区宽高比锁定：唯一实现 + 单测。
//!
//! 只做纯几何，不关心鼠标：给定锚点、当前点与目标比例，返回被约束后的矩形。
//! 框选创建、角手柄调整都必须调用这里，禁止各写一套比例公式。

use crate::geometry::{Pt, Rect};

/// 可选的锁定比例：`None` = 自由框选。
pub type Aspect = Option<f32>;

/// 预设序列：自由 → 1:1 → 4:3 → 16:9，按 R 键循环。
pub const PRESETS: [Aspect; 4] = [None, Some(1.0), Some(4.0 / 3.0), Some(16.0 / 9.0)];

/// 循环到下一个预设。
pub fn next(cur: Aspect) -> Aspect {
    let idx = PRESETS
        .iter()
        .position(|p| match (p, cur) {
            (None, None) => true,
            (Some(a), Some(b)) => (*a - b).abs() < 0.001,
            _ => false,
        })
        .unwrap_or(0);
    PRESETS[(idx + 1) % PRESETS.len()]
}

/// 比例的可读标签，如 `16:9`。
pub fn label(ratio: f32) -> String {
    for (name, value) in [("1:1", 1.0), ("4:3", 4.0 / 3.0), ("16:9", 16.0 / 9.0)] {
        if (value - ratio).abs() < 0.001 {
            return name.to_string();
        }
    }
    format!("{ratio:.2}:1")
}

/// 以 `anchor` 为不动点，把 `cur` 吸附到目标比例上。
///
/// 规则：取"更远"的那一维作为驱动（横向更远则由宽度决定高度），
/// 这样鼠标往哪个方向拖都不会突然跳变。
pub fn constrain(anchor: Pt, cur: Pt, ratio: Aspect) -> Rect {
    let Some(r) = ratio.filter(|r| *r > 0.001) else {
        return Rect::from_points(anchor, cur);
    };

    let dx = cur.x - anchor.x;
    let dy = cur.y - anchor.y;
    let aw = dx.abs();
    let ah = dy.abs();

    // 哪个方向拖得更"远"就由它决定尺寸
    let w = if aw >= ah * r { aw } else { ah * r };
    let h = w / r;

    let sx = if dx < 0.0 { -1.0 } else { 1.0 };
    let sy = if dy < 0.0 { -1.0 } else { 1.0 };

    Rect::from_points(anchor, Pt::new(anchor.x + w * sx, anchor.y + h * sy))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.5
    }

    #[test]
    fn free_mode_keeps_raw_rect() {
        let r = constrain(Pt::new(0.0, 0.0), Pt::new(100.0, 30.0), None);
        assert!(approx(r.w, 100.0) && approx(r.h, 30.0));
    }

    #[test]
    fn square_when_ratio_is_one() {
        let r = constrain(Pt::new(10.0, 10.0), Pt::new(90.0, 20.0), Some(1.0));
        assert!(approx(r.w, 80.0));
        assert!(approx(r.h, 80.0));
    }

    #[test]
    fn wide_ratio_driven_by_width() {
        let r = constrain(Pt::new(0.0, 0.0), Pt::new(160.0, 10.0), Some(16.0 / 9.0));
        assert!(approx(r.w, 160.0));
        assert!(approx(r.h, 90.0));
    }

    #[test]
    fn tall_drag_driven_by_height() {
        let r = constrain(Pt::new(0.0, 0.0), Pt::new(10.0, 90.0), Some(16.0 / 9.0));
        assert!(approx(r.h, 90.0));
        assert!(approx(r.w, 160.0));
    }

    #[test]
    fn negative_direction_is_preserved() {
        let r = constrain(Pt::new(100.0, 100.0), Pt::new(20.0, 90.0), Some(1.0));
        assert!(r.x < 100.0 && r.right() <= 100.0 + 0.5);
        assert!(approx(r.w, 80.0) && approx(r.h, 80.0));
    }

    #[test]
    fn cyles_through_presets_and_wraps() {
        assert_eq!(next(None), Some(1.0));
        let last = PRESETS[PRESETS.len() - 1];
        assert_eq!(next(last), None);
    }
}
