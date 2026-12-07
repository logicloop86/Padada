//! 标注数据模型。
//!
//! 设计要点（照搬 padada 的核心思路）：标注是**独立可编辑的数据**，不是画进位图的像素。
//! 渲染只是模型的投影，因此「放下之后还能选中、拖动、改样式、撤销」。

use std::sync::Arc;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::geometry::{Pt, Rect};

/// 工具类型（工具栏上的按钮 = 一个工具）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    /// 选择/移动已有标注
    Select,
    Rect,
    Ellipse,
    Arrow,
    Line,
    Pen,
    Highlighter,
    Mosaic,
    Blur,
    Spotlight,
    Text,
    Number,
    Eraser,
    /// 裁剪：拖一个矩形，松手把底图裁到该区域（整图操作，不进标注列表）。
    Crop,
    /// 放大镜贴片：拖一个区域，区域内内容按 zoom 放大。
    Magnifier,
    /// 表情：单击放置一个 emoji（内容由 app 的当前选择决定）。
    Emoji,
}

impl Tool {
    /// 需要「拖拽两点之间」定义几何的工具。
    pub fn is_drag_shape(self) -> bool {
        matches!(
            self,
            Tool::Rect
                | Tool::Ellipse
                | Tool::Arrow
                | Tool::Line
                | Tool::Blur
                | Tool::Mosaic
                | Tool::Spotlight
                | Tool::Magnifier
        )
    }

    /// 自由绘制类工具（采集轨迹点）。
    pub fn is_freehand(self) -> bool {
        matches!(self, Tool::Pen | Tool::Highlighter)
    }

    /// 单击即落点类工具。
    pub fn is_click_place(self) -> bool {
        matches!(self, Tool::Text | Tool::Number | Tool::Emoji)
    }

    /// 文字类工具（字号可调）。
    pub fn is_text_like(self) -> bool {
        matches!(self, Tool::Text | Tool::Number)
    }

    pub fn is_mosaic_family(self) -> bool {
        matches!(self, Tool::Mosaic | Tool::Blur)
    }
}

/// 标注种类。几何统一放在 `Annotation::points`，避免每种类型一套结构体。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Rect,
    Ellipse,
    Arrow,
    Line,
    Pen,
    Highlighter,
    Mosaic,
    Blur,
    /// 聚光灯：选区外整张压暗，选区内保持原样（圆角矩形亮区）。
    Spotlight,
    Text(String),
    Number(u32),
    /// 插入的图片：像素数据放在 Annotation::image 里，points 是目标矩形。
    Image,
    /// 放大镜贴片：points 是区域，zoom 是倍率。
    Magnifier,
}

/// 聚光灯外部压暗的 alpha（导出与编辑器预览共用）。
pub const SPOTLIGHT_DIM_ALPHA: u8 = 150;

/// 聚光灯亮区圆角半径（图片像素）。导出与预览共用同一算式，避免两处形状不一致。
pub fn spotlight_radius(r: Rect) -> f32 {
    (r.w.min(r.h) * 0.12).clamp(6.0, 36.0)
}

impl AnnotationKind {
    pub fn is_text_like(&self) -> bool {
        matches!(self, AnnotationKind::Text(_) | AnnotationKind::Number(_))
    }

    /// 面积型标注（可用矩形命中）。
    pub fn is_area(&self) -> bool {
        matches!(
            self,
            AnnotationKind::Rect
                | AnnotationKind::Ellipse
                | AnnotationKind::Mosaic
                | AnnotationKind::Blur
                | AnnotationKind::Spotlight
                | AnnotationKind::Image
                | AnnotationKind::Magnifier
        )
    }
}

/// 一条标注。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Annotation {
    pub id: u64,
    pub kind: AnnotationKind,
    /// 几何控制点（物理像素，图片坐标系）：
    /// - 矩形/椭圆/马赛克/模糊：`[起点, 终点]`
    /// - 箭头/直线：`[起点, 终点]`
    /// - 画笔/高亮：连续轨迹
    /// - 文字/序号：`[锚点]`
    pub points: Vec<Pt>,
    pub color: [u8; 4],
    pub width: f32,
    /// 矩形/椭圆是否填充
    pub filled: bool,
    /// 文字是否加粗。
    #[serde(default)]
    pub bold: bool,
    /// 矩形的圆角半径（0 = 直角）。
    #[serde(default)]
    pub corner: f32,
    /// 文字是否描边。
    #[serde(default)]
    pub outline: bool,
    /// 画笔是否使用手绘抖动笔触。
    #[serde(default)]
    pub sketch: bool,
    /// 文字字号 / 序号字号
    pub font_size: f32,
    /// 马赛克块尺寸
    pub block: f32,
    /// 放大镜倍率（只有 AnnotationKind::Magnifier 使用）。
    #[serde(default)]
    pub zoom: f32,
    /// 曲线中点相对直线的垂直偏移（箭头/直线使用；0 = 直线）。
    #[serde(default)]
    pub bend: f32,
    /// 插入图片的像素（只有 AnnotationKind::Image 使用）。
    /// 不进序列化：截图文档本身不落盘，撤销栈用 Arc 共享，复制成本是一次引用计数。
    #[serde(skip)]
    pub image: Option<Arc<RgbaImage>>,
}

impl Annotation {
    pub fn new(id: u64, kind: AnnotationKind, points: Vec<Pt>) -> Self {
        Self {
            id,
            kind,
            points,
            color: [255, 59, 48, 255],
            width: 4.0,
            filled: false,
            bold: false,
            corner: 0.0,
            outline: false,
            sketch: false,
            font_size: 20.0,
            block: 10.0,
            zoom: 2.5,
            bend: 0.0,
            image: None,
        }
    }

    pub fn with_style(mut self, color: [u8; 4], width: f32, font_size: f32) -> Self {
        self.color = color;
        self.width = width;
        self.font_size = font_size;
        self
    }

    /// 轴对齐包围盒（用于命中与裁剪）。
    /// 把区域类标注（矩形/椭圆/马赛克/模糊/聚光/图片/放大镜）改成新的外接矩形。
    pub fn set_bounds(&mut self, r: Rect) {
        if !self.kind.is_area() || self.points.len() < 2 {
            return;
        }
        self.points[0] = Pt::new(r.x, r.y);
        self.points[1] = Pt::new(r.right(), r.bottom());
    }

    /// 曲线控制点（二次贝塞尔），仅箭头/直线有效。
    pub fn curve_control(&self) -> Option<Pt> {
        if !matches!(self.kind, AnnotationKind::Line | AnnotationKind::Arrow)
            || self.points.len() < 2
        {
            return None;
        }
        let a = self.points[0];
        let b = *self.points.last()?;
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return Some(Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
        }
        let n = Pt::new(-dy / len, dx / len);
        let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        Some(Pt::new(mid.x + n.x * self.bend * 2.0, mid.y + n.y * self.bend * 2.0))
    }

    /// 曲线中点手柄（用户拖拽的位置）。
    pub fn curve_handle(&self) -> Option<Pt> {
        let c = self.curve_control()?;
        let mid = Pt::new(
            (self.points[0].x + self.points.last()?.x) / 2.0,
            (self.points[0].y + self.points.last()?.y) / 2.0,
        );
        Some(Pt::new((mid.x + c.x) / 2.0, (mid.y + c.y) / 2.0))
    }

    /// 把拖拽点投影到垂直方向，更新 bend。
    pub fn set_bend_from_point(&mut self, p: Pt) {
        if self.points.len() < 2 {
            return;
        }
        let a = self.points[0];
        let b = *self.points.last().unwrap();
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return;
        }
        let n = Pt::new(-dy / len, dx / len);
        let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        self.bend = (p.x - mid.x) * n.x + (p.y - mid.y) * n.y;
    }

    /// 二次贝塞尔采样点。
    pub fn curve_point(&self, t: f32) -> Option<Pt> {
        let c = self.curve_control()?;
        let a = self.points[0];
        let b = *self.points.last()?;
        let u = 1.0 - t;
        Some(Pt::new(
            u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
            u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
        ))
    }

    /// 手绘笔触：按点序号做确定性抖动，预览与导出共用。
    pub fn sketch_points(&self, phase: f32) -> Vec<Pt> {
        let amp = (self.width * 0.35).clamp(0.6, 2.2);
        self.points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let n = (i as f32 * 1.7 + phase).sin();
                let m = (i as f32 * 2.3 + phase * 1.7).cos();
                Pt::new(p.x + n * amp, p.y + m * amp)
            })
            .collect()
    }

    pub fn bounds(&self) -> Rect {
        match &self.kind {
            AnnotationKind::Text(t) => {
                let anchor = self.points.first().copied().unwrap_or(Pt::ZERO);
                let w = (t.chars().count() as f32) * self.font_size * 0.62;
                Rect::new(anchor.x, anchor.y, w.max(8.0), self.font_size * 1.35)
            }
            AnnotationKind::Number(n) => {
                let anchor = self.points.first().copied().unwrap_or(Pt::ZERO);
                let r = self.badge_radius();
                let digits = n.to_string().len() as f32;
                Rect::new(
                    anchor.x - r * digits.max(1.0) * 0.6,
                    anchor.y - r,
                    r * 2.0 * digits.max(1.0) * 0.6,
                    r * 2.0,
                )
            }
            _ => match (self.points.first(), self.points.last()) {
                (Some(a), Some(b)) => {
                    let mut r = Rect::from_points(*a, *b);
                    if let Some(h) = self.curve_handle() {
                        let x0 = r.x.min(h.x);
                        let y0 = r.y.min(h.y);
                        let x1 = r.right().max(h.x);
                        let y1 = r.bottom().max(h.y);
                        r = Rect::new(x0, y0, x1 - x0, y1 - y0);
                    }
                    // 线宽/画笔外扩，避免细线命中不到
                    r = r.expand(self.width.max(2.0) * 0.5 + 2.0);
                    r
                }
                _ => Rect::ZERO,
            },
        }
    }

    pub fn badge_radius(&self) -> f32 {
        (self.font_size * 0.85).max(11.0)
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        for p in &mut self.points {
            p.x += dx;
            p.y += dy;
        }
    }

    /// 命中测试。`tolerance` 为额外容差（物理像素）。
    pub fn hit_test(&self, p: Pt, tolerance: f32) -> bool {
        match &self.kind {
            AnnotationKind::Rect
            | AnnotationKind::Mosaic
            | AnnotationKind::Blur
            | AnnotationKind::Spotlight
            | AnnotationKind::Image
            | AnnotationKind::Magnifier => self.bounds().expand(tolerance).contains(p),
            AnnotationKind::Ellipse => {
                let b = self.bounds();
                if b.w <= 0.0 || b.h <= 0.0 {
                    return false;
                }
                let c = b.center();
                let rx = b.w / 2.0 + tolerance;
                let ry = b.h / 2.0 + tolerance;
                let nx = (p.x - c.x) / rx;
                let ny = (p.y - c.y) / ry;
                nx * nx + ny * ny <= 1.0
            }
            AnnotationKind::Text(_) | AnnotationKind::Number(_) => {
                self.bounds().expand(tolerance).contains(p)
            }
            _ => {
                // 折线类：逐段距离
                let tol = (self.width * 0.5 + tolerance).max(4.0);
                if self.points.len() == 1 {
                    return self.points[0].distance(p) <= tol;
                }
                if matches!(self.kind, AnnotationKind::Line | AnnotationKind::Arrow)
                    && self.bend.abs() > 0.5
                {
                    let mut prev = self.curve_point(0.0);
                    for i in 1..=16 {
                        let cur = self.curve_point(i as f32 / 16.0);
                        if let (Some(a0), Some(a1)) = (prev, cur) {
                            if point_segment_distance(p, a0, a1) <= tol {
                                return true;
                            }
                        }
                        prev = cur;
                    }
                    return false;
                }
                self.points
                    .windows(2)
                    .any(|w| point_segment_distance(p, w[0], w[1]) <= tol)
            }
        }
    }
}

/// 点到线段距离。
pub fn point_segment_distance(p: Pt, a: Pt, b: Pt) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len2 = abx * abx + aby * aby;
    if len2 <= f32::EPSILON {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len2).clamp(0.0, 1.0);
    let proj = Pt::new(a.x + abx * t, a.y + aby * t);
    p.distance(proj)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_midpoint_is_offset_from_straight_line() {
        let mut a = Annotation::new(
            1,
            AnnotationKind::Arrow,
            vec![Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)],
        );
        a.bend = 20.0;
        let h = a.curve_handle().unwrap();
        assert!((h.x - 50.0).abs() < 0.01);
        assert!((h.y - 20.0).abs() < 0.01);
        let mid = a.curve_point(0.5).unwrap();
        assert!((mid.x - h.x).abs() < 0.01);
        assert!((mid.y - h.y).abs() < 0.01);
    }

    #[test]
    fn sketch_points_are_deterministic_and_bounded() {
        let mut a = Annotation::new(
            1,
            AnnotationKind::Pen,
            vec![Pt::new(10.0, 10.0), Pt::new(20.0, 10.0), Pt::new(30.0, 20.0)],
        );
        a.width = 4.0;
        let one = a.sketch_points(0.0);
        let two = a.sketch_points(0.0);
        assert_eq!(one.len(), 3);
        assert_eq!(one[0].x, two[0].x);
        assert_eq!(one[0].y, two[0].y);
        assert!((one[0].x - 10.0).abs() <= 2.21);
        assert!((one[0].y - 10.0).abs() <= 2.21);
        assert!(one[1].x != 20.0 || one[1].y != 10.0);
    }

    #[test]
    fn drag_point_projects_to_bend() {
        let mut a = Annotation::new(
            1,
            AnnotationKind::Line,
            vec![Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)],
        );
        a.set_bend_from_point(Pt::new(50.0, -15.0));
        assert!((a.bend + 15.0).abs() < 0.01);
    }
}
