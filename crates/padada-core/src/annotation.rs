//! 标注数据模型。
//!
//! 设计要点（照搬 padada 的核心思路）：标注是**独立可编辑的数据**，不是画进位图的像素。
//! 渲染只是模型的投影，因此「放下之后还能选中、拖动、改样式、撤销」。

use std::sync::Arc;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::geometry::{Pt, Rect};

/// 镜片环宽（图片像素）：线宽太细时环看不见，至少 2px。
///
/// 导出（把环色涂到像素上）与编辑器预览（描边宽度）共用这一条，
/// 保证「预览看到的环 = 导出得到的环」。
pub fn magnifier_ring_width_px(stroke_width: f32) -> f32 {
    stroke_width.max(2.0)
}

/// 放大镜倍率：默认 2.0，可用 +/- 在 1.5–4.0 之间以 0.5 步长调整。
/// 低于 1.5 看不出放大，高于 4.0 只剩马赛克。
pub const MAGNIFIER_ZOOM_MIN: f32 = 1.5;
pub const MAGNIFIER_ZOOM_MAX: f32 = 4.0;
pub const MAGNIFIER_ZOOM_STEP: f32 = 0.5;

/// 取样指示圈半径（图片像素）。
///
/// CapCap 用 12–24 pt；本项目标注一律按图片像素存（2x 屏 1 pt = 2 px），
/// 所以换成 24–48 px，2x 屏上的视觉大小与原版一致。
pub fn magnifier_source_radius(lens_radius: f32) -> f32 {
    (lens_radius * 0.28).clamp(24.0, 48.0)
}

/// 放大镜的取样点与指示器几何（图片像素）。
///
/// 只有取样点被拖离镜片（距离 > 镜头半径 + 指示圈半径 + 2）时才存在：
/// 画一条从镜片边缘指向取样点的连线，并在取样点画一个小圆圈。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifierSource {
    pub source: Pt,
    /// 连线起点：镜片圆周上朝取样点的那一点。
    pub start: Pt,
    /// 连线终点：指示圈边缘。
    pub end: Pt,
    pub radius: f32,
}

/// 马赛克块尺寸的可选范围（与编辑器滑块一致）。
pub const MOSAIC_BLOCK_MIN: f32 = 4.0;
pub const MOSAIC_BLOCK_MAX: f32 = 32.0;

/// 一键预设：小 / 中 / 大。样式条的三个胶囊按钮只写这三个值。
pub const MOSAIC_BLOCK_PRESETS: [f32; 3] = [6.0, 12.0, 20.0];

/// 工具类型（工具栏上的按钮 = 一个工具）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// 全部工具。用于首次运行时给每种工具建立独立的颜色记忆。
    pub const ALL: [Tool; 16] = [
        Tool::Select,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Arrow,
        Tool::Line,
        Tool::Pen,
        Tool::Highlighter,
        Tool::Mosaic,
        Tool::Blur,
        Tool::Spotlight,
        Tool::Text,
        Tool::Number,
        Tool::Eraser,
        Tool::Crop,
        Tool::Magnifier,
        Tool::Emoji,
    ];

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

    /// 该标注对应的样式条工具；图片/放大镜没有可编辑样式。
    pub fn tool(&self) -> Option<Tool> {
        Some(match self {
            AnnotationKind::Rect => Tool::Rect,
            AnnotationKind::Ellipse => Tool::Ellipse,
            AnnotationKind::Arrow => Tool::Arrow,
            AnnotationKind::Line => Tool::Line,
            AnnotationKind::Pen => Tool::Pen,
            AnnotationKind::Highlighter => Tool::Highlighter,
            // 马赛克/模糊/聚光灯的可见参数是区域与块大小，当前样式条没有对应控件，
            // 不显示颜色/线宽条，避免“点了没效果”。
            AnnotationKind::Mosaic
            | AnnotationKind::Blur
            | AnnotationKind::Spotlight => return None,
            AnnotationKind::Text(_) => Tool::Text,
            AnnotationKind::Number(_) => Tool::Number,
            AnnotationKind::Image | AnnotationKind::Magnifier => return None,
        })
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
    /// 描边是否用虚线（矩形/椭圆/直线/箭头）。
    #[serde(default)]
    pub dash: bool,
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
    /// 绕自身中心的旋转角（弧度）。
    #[serde(default)]
    pub rotation: f32,
    /// 文字字号 / 序号字号
    pub font_size: f32,
    /// 马赛克块尺寸
    pub block: f32,
    /// 放大镜倍率（只有 AnnotationKind::Magnifier 使用）。
    #[serde(default)]
    pub zoom: f32,
    /// 放大镜取样中心（图片像素）；None = 经典放大镜，直接取样镜片圆心下方。
    ///
    /// 拖动镜片时钉住旧取样点（对齐 CapCap 的 translatedPreservingSourceFocus）：
    /// 镜片挪走后仍在放大原来那块内容，并用连线 + 小圆圈标出取样位置。
    #[serde(default)]
    pub source: Option<Pt>,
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
            dash: false,
            bold: false,
            corner: 0.0,
            outline: false,
            sketch: false,
            rotation: 0.0,
            font_size: 20.0,
            block: 10.0,
            zoom: 2.0,
            source: None,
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
        let amp = self.sketch_amplitude();
        let last = self.points.len().saturating_sub(1);
        self.points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                // 两端不做抖动：起笔/收笔必须正好落在用户画的位置，不能“多出来”。
                let edge = (i.min(last.saturating_sub(i)) as f32 / 2.0).min(1.0);
                let a = amp * edge;
                let n = (i as f32 * 1.7 + phase).sin();
                let m = (i as f32 * 2.3 + phase * 1.7).cos();
                Pt::new(p.x + n * a, p.y + m * a)
            })
            .collect()
    }

    fn sketch_amplitude(&self) -> f32 {
        (self.width * 0.35).clamp(0.6, 2.2)
    }

    /// 一条笔迹每帧要变换成百上千个点：把旋转角与枢轴提前算一次，
    /// 避免每个点都重算 `rotation_center()`（要遍历整条笔迹求包围盒）。
    pub fn point_rotator(&self) -> impl Fn(Pt) -> Pt {
        let angle = self.rotation;
        let center = if angle.abs() < 0.0001 {
            Pt::ZERO
        } else {
            self.rotation_center()
        };
        move |p| rotate_around(p, center, angle)
    }

    pub fn rotation_center(&self) -> Pt {
        self.base_bounds().center()
    }

    pub fn rotate_point(&self, p: Pt) -> Pt {
        self.point_rotator()(p)
    }

    pub fn unrotate_point(&self, p: Pt) -> Pt {
        rotate_around(p, self.rotation_center(), -self.rotation)
    }

    /// 当前标注是否支持旋转手柄（形状、线条、文字；图片/特效不旋转）。
    pub fn supports_rotation(&self) -> bool {
        matches!(
            self.kind,
            AnnotationKind::Rect
                | AnnotationKind::Ellipse
                | AnnotationKind::Line
                | AnnotationKind::Arrow
                | AnnotationKind::Pen
                | AnnotationKind::Highlighter
                | AnnotationKind::Image
                | AnnotationKind::Mosaic
                | AnnotationKind::Blur
                | AnnotationKind::Spotlight
                | AnnotationKind::Text(_)
        )
    }

    /// 旋转手柄位置（offset 是图片像素的向上偏移）。
    pub fn rotation_handle(&self, offset: f32) -> Option<Pt> {
        if !self.supports_rotation() {
            return None;
        }
        let b = self.base_bounds();
        let top = Pt::new(b.center().x, b.y - offset);
        Some(self.rotate_point(top))
    }

    pub fn bounds(&self) -> Rect {
        let b = self.base_bounds();
        if self.rotation.abs() < 0.001 {
            return b;
        }
        let c = b.center();
        let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
        let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for p in [
            Pt::new(b.x, b.y),
            Pt::new(b.right(), b.y),
            Pt::new(b.right(), b.bottom()),
            Pt::new(b.x, b.bottom()),
        ] {
            let r = rotate_around(p, c, self.rotation);
            min.x = min.x.min(r.x);
            min.y = min.y.min(r.y);
            max.x = max.x.max(r.x);
            max.y = max.y.max(r.y);
        }
        Rect::from_points(min, max)
    }

    /// 旋转前的轴对齐包围盒（命中测试、旋转中心用）。
    pub fn base_bounds(&self) -> Rect {
        match &self.kind {
            AnnotationKind::Pen | AnnotationKind::Highlighter => {
                let Some((&first, rest)) = self.points.split_first() else { return Rect::ZERO };
                let (mut min, mut max) = (first, first);
                for p in rest {
                    min.x = min.x.min(p.x);
                    min.y = min.y.min(p.y);
                    max.x = max.x.max(p.x);
                    max.y = max.y.max(p.y);
                }
                let highlighter = matches!(self.kind, AnnotationKind::Highlighter);
                let width = if highlighter { self.width * 4.0 } else { self.width };
                let jitter = if self.sketch && !highlighter { self.sketch_amplitude() } else { 0.0 };
                Rect::from_points(min, max).expand(width.max(2.0) * 0.5 + jitter + 2.0)
            }
            AnnotationKind::Text(t) => {
                let anchor = self.points.first().copied().unwrap_or(Pt::ZERO);
                // 全角汉字占一字宽，组合附标不单独占位。命中时不加载导出字体，
                // 所以按 East-Asian 显示宽度估算，否则最后一个汉字点不到（无法再编辑）。
                use unicode_width::UnicodeWidthChar;
                let w = t
                    .chars()
                    .map(|ch| match ch.width() {
                        None | Some(0) => 0.0,
                        Some(1) => 0.62,
                        _ => 1.0,
                    })
                    .sum::<f32>()
                    * self.font_size;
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

    /// 坐标系平移（裁剪、画布原点变化）：所有几何一起走，放大镜的取样点也跟着走。
    ///
    /// 用户拖动标注请用 [`Self::move_by`]——那一条要钉住放大镜的取样点，
    /// 两条语义不同，不能合并。
    pub fn translate(&mut self, dx: f32, dy: f32) {
        for p in &mut self.points {
            p.x += dx;
            p.y += dy;
        }
        if let Some(s) = &mut self.source {
            s.x += dx;
            s.y += dy;
        }
    }

    /// 用户拖动标注本体（鼠标拖拽 / 方向键微移）。
    ///
    /// 放大镜要钉住旧取样点（对齐 CapCap 的 `translatedPreservingSourceFocus`）：
    /// 第一次拖动把取样点固定到当时的镜片圆心，之后镜片移走、取样点留在原处，
    /// 画一条连线 + 小圆圈指出「放大的是哪块内容」。
    pub fn move_by(&mut self, dx: f32, dy: f32) {
        if matches!(self.kind, AnnotationKind::Magnifier) && self.source.is_none() {
            self.source = self.magnifier_lens().map(|(c, _)| c);
        }
        for p in &mut self.points {
            p.x += dx;
            p.y += dy;
        }
    }

    /// 放大镜镜头圆：(圆心, 半径)，图片像素。
    pub fn magnifier_lens(&self) -> Option<(Pt, f32)> {
        if !matches!(self.kind, AnnotationKind::Magnifier) || self.points.len() < 2 {
            return None;
        }
        let r = Rect::from_points(self.points[0], self.points[1]);
        let radius = r.w.min(r.h) / 2.0;
        if radius <= 0.5 {
            None
        } else {
            Some((r.center(), radius))
        }
    }

    /// 镜片实际取样的画布点：指定了 `source` 就用它，否则取镜片圆心（经典放大镜）。
    pub fn magnifier_sample_point(&self) -> Option<Pt> {
        let (c, _) = self.magnifier_lens()?;
        Some(self.source.unwrap_or(c))
    }

    /// 取样点被拖离镜片时的指示器几何；没离开（或没有 source）时为 None。
    ///
    /// 判据与 CapCap 一致：距离 > 镜头半径 + 指示圈半径 + 2 才算"脱开"，
    /// 否则取样点还在镜片里，画连线只会糊成一团。
    pub fn magnifier_source_geometry(&self) -> Option<MagnifierSource> {
        let (center, radius) = self.magnifier_lens()?;
        let source = self.source?;
        let dx = source.x - center.x;
        let dy = source.y - center.y;
        let distance = dx.hypot(dy);
        let ir = magnifier_source_radius(radius);
        if distance <= radius + ir + 2.0 {
            return None;
        }
        let (ux, uy) = (dx / distance, dy / distance);
        Some(MagnifierSource {
            source,
            start: Pt::new(center.x + ux * radius, center.y + uy * radius),
            end: Pt::new(source.x - ux * ir, source.y - uy * ir),
            radius: ir,
        })
    }

    /// 取样圈是否被点中：指示圈内（留 `tolerance`）或离连线足够近。
    ///
    /// 判据对齐 CapCap（指示圈半径 + 5、连线 6），容差由调用方按图片像素折算后传入。
    pub fn magnifier_source_hit(&self, p: Pt, tolerance: f32) -> bool {
        let Some(g) = self.magnifier_source_geometry() else {
            return false;
        };
        if p.distance(g.source) <= g.radius + tolerance {
            return true;
        }
        point_segment_distance(p, g.start, g.end) <= tolerance.max(6.0)
    }

    /// 拖动取样圈：把取样点移到 `p`；离镜片圆心不足 `reset_distance` 时重置为 `None`。
    ///
    /// `reset_distance` 由调用方按**屏幕点**折算后传入 —— 手势阈值是屏幕概念
    /// （CapCap 用 8pt），core 里不写屏幕单位。返回是否真的变了。
    pub fn drag_source(&mut self, p: Pt, reset_distance: f32) -> bool {
        let Some((center, _)) = self.magnifier_lens() else {
            return false;
        };
        let next = if p.distance(center) < reset_distance {
            None
        } else {
            Some(p)
        };
        if self.source == next {
            return false;
        }
        self.source = next;
        true
    }

    /// 命中测试。`tolerance` 为额外容差（物理像素）。
    pub fn hit_test(&self, p: Pt, tolerance: f32) -> bool {
        let p = self.unrotate_point(p);
        match &self.kind {
            AnnotationKind::Rect
            | AnnotationKind::Mosaic
            | AnnotationKind::Blur
            | AnnotationKind::Spotlight
            | AnnotationKind::Image => self.base_bounds().expand(tolerance).contains(p),
            AnnotationKind::Magnifier => {
                if self.base_bounds().expand(tolerance).contains(p) {
                    return true;
                }
                // 取样指示圈 / 连线也属于这条标注：点它 = 选中这颗镜片。
                self.magnifier_source_hit(p, tolerance)
            }
            AnnotationKind::Ellipse => {
                let b = self.base_bounds();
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
                self.base_bounds().expand(tolerance).contains(p)
            }
            AnnotationKind::Pen | AnnotationKind::Highlighter => {
                // 画笔/荧光笔的「区域」= 整条笔迹的包围盒（含笔触宽度与手绘抖动余量）。
                // 用户点 C 形笔迹的中间空白也算选中它，不必精确压到线上；
                // 悬停高亮、拖拽、橡皮擦都走这一条，行为才一致。
                self.base_bounds().expand(tolerance).contains(p)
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

pub fn rotate_around(p: Pt, c: Pt, angle: f32) -> Pt {
    if angle.abs() < 0.0001 {
        return p;
    }
    let (s, co) = angle.sin_cos();
    let dx = p.x - c.x;
    let dy = p.y - c.y;
    Pt::new(c.x + dx * co - dy * s, c.y + dx * s + dy * co)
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


/// 把一条折线切成虚线小段（图片坐标）；closed 表示首尾相接。
///
/// dash/gap 用图片像素，调用方一般传 width*3 和 width*2。
pub fn dashed_segments(points: &[Pt], closed: bool, dash: f32, gap: f32) -> Vec<(Pt, Pt)> {
    let mut out = Vec::new();
    if points.len() < 2 {
        return out;
    }
    let dash = dash.max(0.5);
    let gap = gap.max(0.5);
    let period = dash + gap;
    let n = points.len();
    let segs = if closed { n } else { n - 1 };
    let mut phase = 0.0f32;
    let mut emitted = 0usize;
    for i in 0..segs {
        let a = points[i];
        let b = points[(i + 1) % n];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 0.0001 {
            continue;
        }
        let mut t = 0.0f32;
        while t < len - 0.0001 {
            let p = (phase + t) % period;
            if p < dash {
                let step = (dash - p).min(len - t);
                if step <= 0.0001 {
                    t += 0.0005;
                    continue;
                }
                let t0 = t;
                let t1 = (t + step).min(len);
                let p0 = Pt::new(a.x + dx * (t0 / len), a.y + dy * (t0 / len));
                let p1 = Pt::new(a.x + dx * (t1 / len), a.y + dy * (t1 / len));
                out.push((p0, p1));
                emitted += 1;
                if emitted > 4000 {
                    return out;
                }
                t = t1;
            } else {
                let step = (period - p).min(len - t);
                if step <= 0.0001 {
                    t += 0.0005;
                    continue;
                }
                t += step;
            }
        }
        phase = (phase + len) % period;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mosaic_presets_are_inside_the_slider_range_and_increasing() {
        for (i, v) in MOSAIC_BLOCK_PRESETS.iter().enumerate() {
            assert!(*v >= MOSAIC_BLOCK_MIN && *v <= MOSAIC_BLOCK_MAX, "{v}");
            if i > 0 {
                assert!(*v > MOSAIC_BLOCK_PRESETS[i - 1]);
            }
        }
    }

    #[test]
    fn returning_stroke_bounds_include_every_turn_and_the_stroke_edges() {
        let points = vec![
            Pt::new(10.0, 10.0),
            Pt::new(-30.0, 60.0),
            Pt::new(80.0, -15.0),
            Pt::new(10.0, 10.0),
        ];
        for (kind, radius) in [(AnnotationKind::Pen, 4.0), (AnnotationKind::Highlighter, 16.0)] {
            let mut stroke = Annotation::new(1, kind, points.clone());
            stroke.width = 8.0;
            for angle in [0.0, 0.7] {
                stroke.rotation = angle;
                let bounds = stroke.bounds();
                // 下界：每个折返点连同笔触半径都必须在框内。
                for &point in &stroke.points {
                    let p = stroke.rotate_point(point);
                    for probe in [
                        Pt::new(p.x - radius, p.y),
                        Pt::new(p.x + radius, p.y),
                        Pt::new(p.x, p.y - radius),
                        Pt::new(p.x, p.y + radius),
                    ] {
                        assert!(bounds.contains(probe), "bounds miss a stroke edge point");
                    }
                }
                // 上界：框只包住这一条笔迹，不许退化成整张画布。
                assert!(!bounds.contains(Pt::new(500.0, 500.0)));
                assert!(bounds.w < 240.0 && bounds.h < 240.0);
            }
        }
    }


    #[test]
    fn pen_region_is_hit_anywhere_inside_its_bounds() {
        // C 形笔迹：墨迹在左半圈，中心 (100,100) 是空的。
        let mut points = Vec::new();
        for i in 0..=24 {
            let a = std::f32::consts::FRAC_PI_2 + i as f32 / 24.0 * std::f32::consts::PI;
            points.push(Pt::new(100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()));
        }
        let stroke = Annotation::new(1, AnnotationKind::Pen, points);
        // 框内空白（C 的开口里）也算命中。
        assert!(stroke.hit_test(Pt::new(80.0, 100.0), 0.0));
        // 墨迹上当然也算。
        assert!(stroke.hit_test(Pt::new(50.0, 100.0), 0.0));
        // 框外不算。
        assert!(!stroke.hit_test(Pt::new(300.0, 100.0), 0.0));
    }
    #[test]
    fn selection_contains_rendered_curved_ink() {
        for (kind, sketch) in [(AnnotationKind::Pen, false), (AnnotationKind::Pen, true),
            (AnnotationKind::Highlighter, false)] {
            let mut stroke = Annotation::new(1, kind, vec![
                Pt::new(80.0, 80.0), Pt::new(45.0, 50.0), Pt::new(120.0, 100.0),
                Pt::new(100.0, 125.0), Pt::new(80.0, 80.0),
            ]);
            stroke.width = 7.0;
            stroke.sketch = sketch;
            stroke.rotation = 0.4;
            let bounds = stroke.bounds();
            let mut doc = crate::Doc::new(image::RgbaImage::new(180, 180));
            doc.annotations.push(stroke);
            let rendered = crate::export::render(&doc);
            let mut ink_count = 0;
            for (x, y, pixel) in rendered.enumerate_pixels() {
                if pixel[3] != 0 {
                    ink_count += 1;
                    assert!(bounds.contains(Pt::new(x as f32 + 0.5, y as f32 + 0.5)));
                }
            }
            assert!(ink_count > 0);
        }
    }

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
    fn rotation_uses_own_center_and_updates_bounds() {
        let mut a = Annotation::new(
            1,
            AnnotationKind::Rect,
            vec![Pt::new(0.0, 0.0), Pt::new(100.0, 20.0)],
        );
        a.rotation = std::f32::consts::FRAC_PI_2;
        let b = a.bounds();
        assert!((b.w - 28.0).abs() < 0.1, "w={}", b.w);
        assert!((b.h - 108.0).abs() < 0.1, "h={}", b.h);
        let c = a.rotation_center();
        let p = a.rotate_point(Pt::new(0.0, 0.0));
        assert!((p.distance(Pt::new(c.x + 10.0, c.y - 50.0))).abs() < 0.01);
        assert!(a.hit_test(Pt::new(c.x, c.y), 1.0));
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

    fn lens() -> Annotation {
        Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(40.0, 40.0), Pt::new(80.0, 80.0)],
        )
    }

    /// 拖动镜片 = 钉住旧取样点（CapCap 的 translatedPreservingSourceFocus）：
    /// 镜片圆心走了，取样点留在原处，于是出现连线 + 指示圈。
    #[test]
    fn dragging_lens_pins_sample_point() {
        let mut a = lens();
        assert_eq!(a.magnifier_sample_point(), Some(Pt::new(60.0, 60.0)));
        a.move_by(60.0, 20.0);
        assert_eq!(a.source, Some(Pt::new(60.0, 60.0)), "取样点必须钉在原处");
        let (c, r) = a.magnifier_lens().expect("镜头圆");
        assert!((c.x - 120.0).abs() < 0.01 && (c.y - 80.0).abs() < 0.01);
        assert!((r - 20.0).abs() < 0.01);
        assert_eq!(a.magnifier_sample_point(), Some(Pt::new(60.0, 60.0)));

        let g = a.magnifier_source_geometry().expect("取样点已脱离镜片");
        assert!((g.start.distance(c) - r).abs() < 0.01, "连线起点在镜片圆周上");
        assert!((g.end.distance(Pt::new(60.0, 60.0)) - g.radius).abs() < 0.01);
        assert!((g.radius - 24.0).abs() < 0.01, "小镜片的指示圈不小于 24px");
    }

    /// 取样点还在镜片里时不许画连线（那会糊成一团）。
    #[test]
    fn sample_near_center_has_no_indicator() {
        let mut a = lens();
        a.source = Some(Pt::new(65.0, 60.0));
        assert!(a.magnifier_source_geometry().is_none());
    }

    /// 裁剪/画布原点变化走 translate：取样点跟着坐标一起走。
    #[test]
    fn canvas_translate_moves_sample_point() {
        let mut a = lens();
        a.source = Some(Pt::new(60.0, 60.0));
        a.translate(-10.0, -5.0);
        assert_eq!(a.source, Some(Pt::new(50.0, 55.0)));
        assert_eq!(a.magnifier_lens().expect("镜头圆").0, Pt::new(50.0, 55.0));
    }

    /// 拖动取样圈：跟随指针移动；拖到镜片圆心附近重置为 None（恢复经典放大镜）。
    #[test]
    fn dragging_source_moves_and_resets_near_center() {
        let mut a = lens();
        a.source = Some(Pt::new(160.0, 60.0));
        assert!(a.drag_source(Pt::new(200.0, 100.0), 8.0));
        assert_eq!(a.source, Some(Pt::new(200.0, 100.0)));
        // 停在原地不算变化（拖拽每帧都会调）。
        assert!(!a.drag_source(Pt::new(200.0, 100.0), 8.0));
        // 靠近镜片圆心（60,60）→ 重置。
        assert!(a.drag_source(Pt::new(63.0, 62.0), 8.0));
        assert_eq!(a.source, None);
        assert!(a.magnifier_source_geometry().is_none());
    }

    /// 取样圈的命中区包含连线（原版：指示圈半径 + 5、连线 6）。
    #[test]
    fn source_hit_covers_connector_and_ring() {
        let mut a = lens();
        a.source = Some(Pt::new(160.0, 60.0));
        let g = a.magnifier_source_geometry().expect("脱离");
        assert!(a.magnifier_source_hit(g.source, 2.0), "指示圈中心");
        assert!(a.magnifier_source_hit(g.start, 2.0), "连线起点");
        let mid = Pt::new((g.start.x + g.end.x) / 2.0, (g.start.y + g.end.y) / 2.0);
        assert!(a.magnifier_source_hit(mid, 2.0), "连线中点");
        assert!(!a.magnifier_source_hit(Pt::new(60.0, 140.0), 2.0), "圈外空白");
    }

    /// 取样指示圈属于这条标注：点它要能选中镜片，不能当成空白画新标注。
    #[test]
    fn indicator_belongs_to_the_annotation_hit_area() {
        let mut a = lens();
        a.source = Some(Pt::new(0.0, 60.0));
        assert!(a.hit_test(Pt::new(0.0, 60.0), 2.0), "点在取样圈上应命中");
        assert!(!a.hit_test(Pt::new(0.0, 20.0), 2.0), "圈外的空白不该命中");
    }

    /// 指示圈半径随镜片大小走，2x 屏上的视觉大小与 CapCap 的 12–24pt 一致。
    #[test]
    fn source_indicator_radius_follows_lens_size() {
        assert_eq!(magnifier_source_radius(20.0), 24.0);
        assert!((magnifier_source_radius(100.0) - 28.0).abs() < 0.01);
        assert_eq!(magnifier_source_radius(400.0), 48.0);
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

    /// 全角文字的命中宽度要按真实显示宽度算：旧的 0.62×字数 会让最后一个
    /// 汉字落在命中框外，双击也改不回来。
    #[test]
    fn last_chinese_character_is_editable() {
        let mut a = Annotation::new(
            1,
            AnnotationKind::Text("中文输入测试".into()),
            vec![Pt::ZERO],
        );
        a.font_size = 20.0;
        assert!(a.hit_test(Pt::new(110.0, 10.0), 0.0));
        assert!(!a.hit_test(Pt::new(150.0, 10.0), 0.0));
    }
}
