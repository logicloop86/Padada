//! 拖动标注时的对齐参考线。
//!
//! 纯几何计算：给定「正在拖动的矩形」「画布矩形」「其它标注的矩形」，
//! 分别找出每个轴上最近的一条对齐线（中心 / 起始边 / 结束边）。
//!
//! 这里不做距离过滤——返回的是**最近**的那条，哪怕它离得很远。
//! 是否需要显示由视图层按逻辑点阈值（`layout::editor::GUIDE_DISTANCE`）决定，
//! 这样缩放画布不会改变触发距离。

use crate::{Pt, Rect};

/// 一条对齐参考线：两个端点是图片坐标，`distance` 是拖动矩形到该线的图片像素距离。
#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub ends: [Pt; 2],
    pub distance: f32,
}

/// 每个轴最多一条参考线（竖向 / 横向）。
#[derive(Default, Clone, Copy, Debug)]
pub struct Guides {
    vertical: Option<Guide>,
    horizontal: Option<Guide>,
}

impl Guides {
    pub fn iter(&self) -> impl Iterator<Item = &Guide> {
        self.vertical.iter().chain(self.horizontal.iter())
    }
}

/// 在某个轴上比较「拖动矩形」与「目标矩形」。
///
/// 统一换算到轴坐标再比较：竖向取 x，横向取 y，两个方向共用同一套平局规则。
/// `canvas == true` 时目标只比较中心线（画布中心优先，且不画到画布边）。
fn consider(best: &mut Option<Guide>, moving: Rect, target: Rect, vertical: bool, canvas: bool) {
    let axes = |r: Rect| {
        if vertical {
            ([r.center().x, r.x, r.right()], r.y, r.bottom())
        } else {
            ([r.center().y, r.y, r.bottom()], r.x, r.right())
        }
    };
    let (source, lo, hi) = axes(moving);
    let (dest, start, end) = axes(target);
    for &at in &dest[..if canvas { 1 } else { 3 }] {
        let distance = source
            .iter()
            .map(|v| (v - at).abs())
            .fold(f32::INFINITY, f32::min);
        // `<=` 而不是 `<`：画布先遍历，所以平局时画布中心胜出。
        if best.is_some_and(|g| g.distance <= distance) {
            continue;
        }
        let point = |t| {
            if vertical {
                Pt::new(at, t)
            } else {
                Pt::new(t, at)
            }
        };
        *best = Some(Guide {
            // 线段要同时盖住拖动集合与目标，否则看起来像"只画了一半"。
            ends: [point(lo.min(start)), point(hi.max(end))],
            distance,
        });
    }
}

/// 每个轴返回最近的一条对齐线；画布中心在平局时优先。
pub fn nearest(moving: Rect, canvas: Rect, others: impl IntoIterator<Item = Rect>) -> Guides {
    let mut guides = Guides::default();
    for (r, is_canvas) in
        std::iter::once((canvas, true)).chain(others.into_iter().map(|b| (b, false)))
    {
        consider(&mut guides.vertical, moving, r, true, is_canvas);
        consider(&mut guides.horizontal, moving, r, false, is_canvas);
    }
    guides
}

#[cfg(test)]
mod tests {
    use super::*;
    const CANVAS: Rect = Rect::new(0., 0., 200., 100.);

    fn vertical_distance(g: &Guides) -> f32 {
        g.vertical.expect("vertical guide").distance
    }

    fn horizontal_distance(g: &Guides) -> f32 {
        g.horizontal.expect("horizontal guide").distance
    }

    #[test]
    fn canvas_crosses_at_center() {
        let g = nearest(Rect::new(90., 40., 20., 20.), CANVAS, []);
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(100., 0.), Pt::new(100., 100.)]
        );
        assert_eq!(
            g.horizontal.unwrap().ends,
            [Pt::new(0., 50.), Pt::new(200., 50.)]
        );
        assert_eq!(vertical_distance(&g), 0.);
        assert_eq!(horizontal_distance(&g), 0.);
    }

    #[test]
    fn independent_targets_and_nearest_edge() {
        let g = nearest(
            Rect::new(10., 10., 20., 20.),
            CANVAS,
            [
                Rect::new(32., 70., 10., 10.),
                Rect::new(80., 9., 5., 5.),
                Rect::new(31., 60., 10., 10.),
            ],
        );
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(31., 10.), Pt::new(31., 70.)]
        );
        assert_eq!(
            g.horizontal.unwrap().ends,
            [Pt::new(10., 9.), Pt::new(85., 9.)]
        );
        assert!(g.iter().all(|line| line.distance == 1.));
    }

    /// 画布先遍历，平局时画布中心胜出，且线段贯穿整块画布。
    #[test]
    fn canvas_center_wins_ties() {
        let g = nearest(
            Rect::new(90., 40., 20., 20.),
            CANVAS,
            [Rect::new(95., 20., 10., 10.)],
        );
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(100., 0.), Pt::new(100., 100.)]
        );
        assert_eq!(vertical_distance(&g), 0.);
    }

    /// 三条源边（中心 / 起始 / 结束）都要参与比较：这里是「右边缘贴目标左边缘」。
    #[test]
    fn any_source_edge_can_align() {
        let g = nearest(
            Rect::new(10., 10., 20., 20.),
            CANVAS,
            [Rect::new(30., 0., 2., 2.)],
        );
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(30., 0.), Pt::new(30., 30.)]
        );
        assert_eq!(vertical_distance(&g), 0.);
    }

    /// 参考线的两个端点必须盖住「拖动矩形 ∪ 目标矩形」的范围。
    #[test]
    fn guide_spans_moving_and_target() {
        let g = nearest(
            Rect::new(50., 60., 20., 20.),
            CANVAS,
            [Rect::new(48., 10., 5., 5.)],
        );
        // 竖向：拖动左边缘 50 对齐目标中心 50.5（距离 0.5），线段从目标顶 10 到拖动底 80。
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(50.5, 10.), Pt::new(50.5, 80.)]
        );
        assert_eq!(vertical_distance(&g), 0.5);
    }

    /// 核心层不做阈值过滤：离得远也返回最近的那条，由视图层决定画不画。
    #[test]
    fn nearest_is_returned_even_when_far() {
        let g = nearest(Rect::new(10., 10., 20., 20.), CANVAS, []);
        assert_eq!(
            g.vertical.unwrap().ends,
            [Pt::new(100., 0.), Pt::new(100., 100.)]
        );
        assert_eq!(vertical_distance(&g), 70.);
        assert_eq!(horizontal_distance(&g), 20.);
    }

    /// `iter` 固定先竖向、后横向，视图层一次遍历即可画完两条线。
    #[test]
    fn iter_yields_vertical_then_horizontal() {
        let g = nearest(Rect::new(90., 40., 20., 20.), CANVAS, []);
        let ends: Vec<[Pt; 2]> = g.iter().map(|line| line.ends).collect();
        assert_eq!(
            ends,
            vec![
                [Pt::new(100., 0.), Pt::new(100., 100.)],
                [Pt::new(0., 50.), Pt::new(200., 50.)],
            ]
        );
    }
}
