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
    /// 文字字号 / 序号字号
    pub font_size: f32,
    /// 马赛克块尺寸
    pub block: f32,
    /// 放大镜倍率（只有 AnnotationKind::Magnifier 使用）。
    #[serde(default)]
    pub zoom: f32,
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
            font_size: 20.0,
            block: 10.0,
            zoom: 2.5,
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