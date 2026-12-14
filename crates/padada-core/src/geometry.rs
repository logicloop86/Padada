//! 基础几何类型。
//!
//! 约定：核心层所有坐标、尺寸单位一律是**物理像素**，原点在虚拟桌面左上角（可为负）。
//! 视图层负责换算成 egui 的逻辑点（points），换算只发生在视图边界。

use serde::{Deserialize, Serialize};

/// 点（物理像素）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const ZERO: Pt = Pt { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Pt) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    pub fn lerp(self, other: Pt, t: f32) -> Pt {
        Pt::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    pub fn snapped(self) -> Pt {
        Pt::new(self.x.round(), self.y.round())
    }
}

/// 轴对齐矩形（物理像素）。宽高始终为正，由构造函数保证归一化。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const ZERO: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };

    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// 用两个对角点构造，自动归一化（支持反向拖拽）。
    pub fn from_points(a: Pt, b: Pt) -> Self {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Self {
            x,
            y,
            w: (b.x - a.x).abs(),
            h: (b.y - a.y).abs(),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> Pt {
        Pt::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn is_empty(&self) -> bool {
        self.w < 1.0 || self.h < 1.0
    }

    pub fn area(&self) -> f32 {
        self.w * self.h
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - d * 2.0).max(0.0),
            (self.h - d * 2.0).max(0.0),
        )
    }

    pub fn expand(&self, d: f32) -> Rect {
        self.inset(-d)
    }

    pub fn union(&self, o: Rect) -> Rect {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return *self;
        }
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        let r = self.right().max(o.right());
        let b = self.bottom().max(o.bottom());
        Rect::new(x, y, r - x, b - y)
    }

    pub fn intersect(&self, o: Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        if r <= x || b <= y {
            Rect::ZERO
        } else {
            Rect::new(x, y, r - x, b - y)
        }
    }

    /// 平移后夹进边界，宽高不变。框选拖动与编辑态拖绿框共用这一份。
    pub fn translate_within(self, delta: Pt, bounds: Rect) -> Rect {
        Rect::new(self.x + delta.x, self.y + delta.y, self.w, self.h).clamp_to(bounds)
    }

    /// 约束到给定边界内（用于防止选区拖出屏幕）。
    pub fn clamp_to(&self, bounds: Rect) -> Rect {
        let w = self.w.min(bounds.w);
        let h = self.h.min(bounds.h);
        let x = self.x.clamp(bounds.x, bounds.right() - w);
        let y = self.y.clamp(bounds.y, bounds.bottom() - h);
        Rect::new(x, y, w, h)
    }

    /// 四个角 + 四条边的中点，供手柄命中测试。
    pub fn handles(&self) -> [Pt; 8] {
        [
            Pt::new(self.x, self.y),
            Pt::new(self.center().x, self.y),
            Pt::new(self.right(), self.y),
            Pt::new(self.right(), self.center().y),
            Pt::new(self.right(), self.bottom()),
            Pt::new(self.center().x, self.bottom()),
            Pt::new(self.x, self.bottom()),
            Pt::new(self.x, self.center().y),
        ]
    }
}

/// 拖动第 `handle` 个手柄后的新矩形（顺序同 [`Rect::handles`]：左上起顺时针）。
///
/// 角手柄在 `ratio` 约束下按「对角不动」保持比例，边手柄自由拉伸；
/// 结果裁进 `bounds`，退化（宽或高不足 1px）时返回 `None`。
///
/// 框选态与编辑态共用这一份手柄算式，禁止任何一侧再抄一遍。
pub fn resize_by_handle(
    original: Rect,
    handle: usize,
    p: Pt,
    bounds: Rect,
    ratio: Option<f32>,
) -> Option<Rect> {
    let corner = matches!(handle, 0 | 2 | 4 | 6);
    let r = if ratio.is_some() && corner {
        let anchor = match handle {
            0 => Pt::new(original.right(), original.bottom()),
            2 => Pt::new(original.x, original.bottom()),
            6 => Pt::new(original.right(), original.y),
            _ => Pt::new(original.x, original.y),
        };
        crate::aspect::constrain(anchor, p, ratio)
    } else {
        let mut a = Pt::new(original.x, original.y);
        let mut b = Pt::new(original.right(), original.bottom());
        match handle {
            0 => a = p,
            1 => a.y = p.y,
            2 => {
                a.y = p.y;
                b.x = p.x;
            }
            3 => b.x = p.x,
            4 => b = p,
            5 => b.y = p.y,
            6 => {
                a.x = p.x;
                b.y = p.y;
            }
            _ => a.x = p.x,
        }
        Rect::from_points(a, b)
    };
    if r.is_empty() {
        None
    } else {
        Some(r.clamp_to(bounds))
    }
}

/// 拖动画笔/荧光笔的角手柄后的点集：以**对角**为锚点做轴向缩放。
///
/// 与 [`resize_by_handle`] 的差别在"跨轴"：矩形类标注 `new.x/new.w` 恒为正，
/// 只能表达"缩到 0 再翻回来"，镜像信息丢了；笔迹是点集，必须把负比例原样
/// 乘到每个点上——拖过对角之后笔画整体镜像，锚点所在的那一端始终钉住不动。
///
/// - `original`：按下时的包围盒（手柄坐标基准，通常来自 [`Rect::handles`]）。
/// - `handle`：被拖动的手柄号；锚点取它的对角 `(handle + 4) % 8`。
/// - `points`：按下时的**画布坐标**点集（旋转过的笔迹先转到画布坐标再传进来）。
/// - 返回 `None`：指针落在锚点或边界使包围盒退化（与 `resize_by_handle` 一致）。
pub fn resize_stroke(
    original: Rect,
    handle: usize,
    pointer: Pt,
    bounds: Rect,
    points: &[Pt],
) -> Option<Vec<Pt>> {
    let handles = original.handles();
    let start = *handles.get(handle)?;
    let anchor = handles[(handle + 4) % handles.len()];
    let pointer = Pt::new(
        pointer.x.clamp(bounds.x, bounds.right()),
        pointer.y.clamp(bounds.y, bounds.bottom()),
    );
    let target = resize_by_handle(original, handle, pointer, bounds, None)?;
    // 跨轴后 `target.w/h` 仍是正数（Rect 归一化），符号只能由"指针相对锚点"给出：
    // 指针越过锚点 ⇒ `to - fixed` 反向 ⇒ 比例取负 ⇒ 点集镜像。
    let scale = |from: f32, fixed: f32, to: f32, span: f32| {
        if from == fixed {
            1.0
        } else {
            span.copysign(to - fixed) / (from - fixed)
        }
    };
    let sx = scale(start.x, anchor.x, pointer.x, target.w);
    let sy = scale(start.y, anchor.y, pointer.y, target.h);
    Some(
        points
            .iter()
            .map(|p| {
                Pt::new(
                    anchor.x + (p.x - anchor.x) * sx,
                    anchor.y + (p.y - anchor.y) * sy,
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_within_keeps_size_and_stays_inside() {
        let r = Rect::new(10.0, 20.0, 100.0, 40.0);
        let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
        assert_eq!(
            r.translate_within(Pt::new(15.0, -5.0), bounds),
            Rect::new(25.0, 15.0, 100.0, 40.0)
        );
        // 再往左上推，贴边但不改宽高，内容不会被拉出冻结帧。
        assert_eq!(
            r.translate_within(Pt::new(-80.0, -80.0), bounds),
            Rect::new(0.0, 0.0, 100.0, 40.0)
        );
        assert_eq!(
            r.translate_within(Pt::new(500.0, 500.0), bounds),
            Rect::new(100.0, 60.0, 100.0, 40.0)
        );
    }

    #[test]
    fn resize_corner_moves_only_that_corner() {
        let r = Rect::new(10.0, 10.0, 100.0, 50.0);
        let b = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        assert_eq!(
            resize_by_handle(r, 4, Pt::new(150.0, 80.0), b, None),
            Some(Rect::new(10.0, 10.0, 140.0, 70.0))
        );
    }

    #[test]
    fn resize_edge_keeps_other_axis() {
        let r = Rect::new(10.0, 10.0, 100.0, 50.0);
        let b = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        assert_eq!(
            resize_by_handle(r, 3, Pt::new(200.0, 999.0), b, None),
            Some(Rect::new(10.0, 10.0, 190.0, 50.0))
        );
    }

    #[test]
    fn resize_with_ratio_keeps_ratio() {
        let r = Rect::new(0.0, 0.0, 100.0, 100.0);
        let b = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        let out = resize_by_handle(r, 4, Pt::new(200.0, 100.0), b, Some(2.0)).unwrap();
        assert!((out.w / out.h - 2.0).abs() < 0.01, "{out:?}");
    }

    /// 四个角、正/负比例：跨轴时锚点（对角）必须不动，点集相对锚点镜像。
    #[test]
    fn stroke_resize_keeps_anchor_and_reverses_when_crossed() {
        let original = Rect::new(40., 40., 20., 20.);
        let bounds = Rect::new(0., 0., 100., 100.);
        for handle in [0, 2, 4, 6] {
            let fixed = original.handles()[(handle + 4) % 8];
            let start = original.handles()[handle];
            // 点集里放一个正好落在锚点上的点，翻转时它必须钉住。
            let ink = [fixed, Pt::new(45., 55.), start];
            for (sx, sy) in [(-1., 1.), (1., -1.), (-2., -1.), (1., 1.)] {
                let map = |p: Pt| {
                    Pt::new(
                        fixed.x + (p.x - fixed.x) * sx,
                        fixed.y + (p.y - fixed.y) * sy,
                    )
                };
                assert_eq!(
                    resize_stroke(original, handle, map(start), bounds, &ink),
                    Some(vec![fixed, map(ink[1]), map(start)]),
                    "handle {handle} scale ({sx},{sy})"
                );
            }
            // 指针落回锚点 = 包围盒退化，与 resize_by_handle 一样返回 None。
            assert!(resize_stroke(original, handle, fixed, bounds, &ink).is_none());
        }
    }

    /// 未跨轴（正常放大）时，点集线性映射到新包围盒内，不产生镜像。
    #[test]
    fn stroke_resize_scales_linearly_without_flip() {
        let original = Rect::new(40., 40., 20., 20.);
        let bounds = Rect::new(0., 0., 100., 100.);
        let ink = [Pt::new(40., 40.), Pt::new(50., 50.), Pt::new(60., 60.)];
        let out = resize_stroke(original, 0, Pt::new(20., 20.), bounds, &ink).unwrap();
        // 左上拉到 (20,20)、右下锚点 (60,60)：比例 = 40/20 = 2。
        assert_eq!(out, vec![Pt::new(20., 20.), Pt::new(40., 40.), Pt::new(60., 60.)]);
    }
}