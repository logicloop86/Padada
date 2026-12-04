//! 导出渲染：把「底图 + 标注」光栅化成最终 RGBA 图。
//!
//! 为什么要自己光栅化而不是截 UI：导出必须与屏幕缩放无关，
//! 输出分辨率永远等于选区物理像素，1:1 无损。

use std::sync::OnceLock;

use fontdue::{Font, FontSettings};
use image::RgbaImage;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::annotation::{Annotation, AnnotationKind};
use crate::document::Doc;

/// 文本渲染用的字体集合（懒加载、进程内单例）。
pub struct FontSet {
    pub font: Option<Font>,
    pub bytes: Option<Vec<u8>>,
}

static FONTS: OnceLock<FontSet> = OnceLock::new();

const FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyh.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
];

/// 初始化字体（应用启动时调用一次，失败不阻塞流程）。
pub fn init_fonts() {
    FONTS.get_or_init(|| {
        for path in FONT_CANDIDATES {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(font) = Font::from_bytes(bytes.as_slice(), FontSettings::default()) {
                    return FontSet {
                        font: Some(font),
                        bytes: Some(bytes),
                    };
                }
            }
        }
        FontSet {
            font: None,
            bytes: None,
        }
    });
}

pub fn font_bytes() -> Option<&'static [u8]> {
    FONTS.get().and_then(|f| f.bytes.as_deref())
}

fn font() -> Option<&'static Font> {
    FONTS.get().and_then(|f| f.font.as_ref())
}

/// 主入口：输出最终图片。
pub fn render(doc: &Doc) -> RgbaImage {
    let (w, h) = doc.size();
    if w == 0 || h == 0 {
        return doc.image.clone();
    }
    let Some(size) = tiny_skia::IntSize::from_wh(w, h) else {
        return doc.image.clone();
    };
    let mut pixmap = match Pixmap::from_vec(doc.image.as_raw().clone(), size) {
        Some(p) => p,
        None => return doc.image.clone(),
    };

    for a in &doc.annotations {
        draw_annotation(&mut pixmap, a);
    }

    match pixmap.take() {
        data => RgbaImage::from_raw(w, h, data).unwrap_or_else(|| doc.image.clone()),
    }
}

fn paint_of(color: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = tiny_skia::Shader::SolidColor(Color::from_rgba8(
        color[0], color[1], color[2], color[3],
    ));
    paint
}

fn stroke_of(width: f32) -> Stroke {
    Stroke {
        width: width.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

fn draw_annotation(pixmap: &mut Pixmap, a: &Annotation) {
    match &a.kind {
        AnnotationKind::Rect => {
            if let Some(r) = rect_path(a) {
                let paint = paint_of(a.color);
                if a.filled {
                    pixmap.fill_path(&r, &paint, FillRule::Winding, Transform::identity(), None);
                } else {
                    pixmap.stroke_path(
                        &r,
                        &paint,
                        &stroke_of(a.width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Ellipse => {
            if let Some((rx, ry, cx, cy)) = ellipse_geom(a) {
                if let Some(path) = ellipse_path(cx, cy, rx, ry) {
                    let paint = paint_of(a.color);
                    if a.filled {
                        pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    } else {
                        pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke_of(a.width),
                            Transform::identity(),
                            None,
                        );
                    }
                }
            }
        }
        AnnotationKind::Line => {
            if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                if let Some(path) = polyline_path(&[*from, *to], false) {
                    pixmap.stroke_path(
                        &path,
                        &paint_of(a.color),
                        &stroke_of(a.width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Arrow => {
            if let (Some(from), Some(to)) = (a.points.first(), a.points.last()) {
                draw_arrow(pixmap, *from, *to, a);
            }
        }
        AnnotationKind::Pen | AnnotationKind::Highlighter => {
            let color = if matches!(a.kind, AnnotationKind::Highlighter) {
                [a.color[0], a.color[1], a.color[2], 96]
            } else {
                a.color
            };
            if a.points.len() >= 2 {
                if let Some(path) = polyline_path(&a.points, false) {
                    let width = if matches!(a.kind, AnnotationKind::Highlighter) {
                        a.width * 4.0
                    } else {
                        a.width
                    };
                    pixmap.stroke_path(
                        &path,
                        &paint_of(color),
                        &stroke_of(width),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        AnnotationKind::Mosaic => {
            if let Some(r) = a.bounds_rect() {
                pixelate(pixmap, r, a.block.max(3.0));
            }
        }
        AnnotationKind::Blur => {
            if let Some(r) = a.bounds_rect() {
                blur_region(pixmap, r, (a.block * 0.6).max(2.0));
            }
        }
        AnnotationKind::Text(text) => {
            if let Some(anchor) = a.points.first() {
                draw_text(pixmap, text, *anchor, a.font_size, a.color);
            }
        }
        AnnotationKind::Number(n) => {
            if let Some(anchor) = a.points.first() {
                draw_badge(pixmap, *anchor, *n, a);
            }
        }
    }
}

impl Annotation {
    /// 面积型标注的矩形区域。
    pub fn bounds_rect(&self) -> Option<crate::geometry::Rect> {
        if self.points.len() < 2 {
            return None;
        }
        let r = crate::geometry::Rect::from_points(self.points[0], self.points[1]);
        if r.is_empty() {
            None
        } else {
            Some(r)
        }
    }
}

fn rect_path(a: &Annotation) -> Option<tiny_skia::Path> {
    let r = a.bounds_rect()?;
    let mut pb = PathBuilder::new();
    pb.push_rect(tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h)?);
    pb.finish()
}

fn ellipse_geom(a: &Annotation) -> Option<(f32, f32, f32, f32)> {
    let r = a.bounds_rect()?;
    Some((r.w / 2.0, r.h / 2.0, r.center().x, r.center().y))
}

/// 用四段三次贝塞尔逼近椭圆。
fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<tiny_skia::Path> {
    const K: f32 = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy);
    pb.close();
    pb.finish()
}

fn polyline_path(points: &[crate::geometry::Pt], close: bool) -> Option<tiny_skia::Path> {
    if points.is_empty() {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].x, points[0].y);
    for p in &points[1..] {
        pb.line_to(p.x, p.y);
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn draw_arrow(pixmap: &mut Pixmap, from: crate::geometry::Pt, to: crate::geometry::Pt, a: &Annotation) {
    let len = from.distance(to);
    if len < 1.0 {
        return;
    }
    let head_len = (a.width * 3.6).max(12.0).min(len * 0.55);
    let head_w = head_len * 0.72;
    let dir = ((to.x - from.x) / len, (to.y - from.y) / len);
    let base = (to.x - dir.0 * head_len, to.y - dir.1 * head_len);
    let normal = (-dir.1, dir.0);

    let paint = paint_of(a.color);
    // 杆：止于箭头根部，避免钝头
    if let Some(path) = polyline_path(&[from, crate::geometry::Pt::new(base.0, base.1)], false) {
        pixmap.stroke_path(&path, &paint, &stroke_of(a.width), Transform::identity(), None);
    }
    // 头：实心三角
    let mut pb = PathBuilder::new();
    pb.move_to(to.x, to.y);
    pb.line_to(base.0 + normal.0 * head_w / 2.0, base.1 + normal.1 * head_w / 2.0);
    pb.line_to(base.0 - normal.0 * head_w / 2.0, base.1 - normal.1 * head_w / 2.0);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn clamp_rect(r: crate::geometry::Rect, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = r.x.floor().max(0.0) as u32;
    let y0 = r.y.floor().max(0.0) as u32;
    let x1 = (r.right().ceil().max(0.0) as u32).min(w);
    let y1 = (r.bottom().ceil().max(0.0) as u32).min(h);
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}

/// 马赛克：按块取均值再回填（块边界对齐图片网格，移动标注后重心化也能正确重算）。
fn pixelate(pixmap: &mut Pixmap, rect: crate::geometry::Rect, block: f32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some((x0, y0, x1, y1)) = clamp_rect(rect, w, h) else {
        return;
    };
    let bs = block.round().max(2.0) as u32;
    let data = pixmap.data_mut();
    let stride = w as usize * 4;

    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + bs).min(x1);
            let ey = (by + bs).min(y1);
            let mut acc = [0u64; 4];
            let mut cnt = 0u64;
            for y in by..ey {
                for x in bx..ex {
                    let i = y as usize * stride + x as usize * 4;
                    for c in 0..4 {
                        acc[c] += data[i + c] as u64;
                    }
                    cnt += 1;
                }
            }
            if cnt > 0 {
                let avg: [u8; 4] = [
                    (acc[0] / cnt) as u8,
                    (acc[1] / cnt) as u8,
                    (acc[2] / cnt) as u8,
                    (acc[3] / cnt) as u8,
                ];
                for y in by..ey {
                    for x in bx..ex {
                        let i = y as usize * stride + x as usize * 4;
                        data[i..i + 4].copy_from_slice(&avg);
                    }
                }
            }
            bx += bs;
        }
        by += bs;
    }
}

/// 高斯模糊的近似：三次盒式模糊，效果足够，复杂度 O(n)。
fn blur_region(pixmap: &mut Pixmap, rect: crate::geometry::Rect, radius: f32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some((x0, y0, x1, y1)) = clamp_rect(rect, w, h) else {
        return;
    };
    let rw = (x1 - x0) as usize;
    let rh = (y1 - y0) as usize;
    if rw == 0 || rh == 0 {
        return;
    }
    let stride = w as usize * 4;
    // 拷出区域
    let mut buf = vec![0u8; rw * rh * 4];
    {
        let data = pixmap.data();
        for y in 0..rh {
            let src = (y0 as usize + y) * stride + x0 as usize * 4;
            let dst = y * rw * 4;
            buf[dst..dst + rw * 4].copy_from_slice(&data[src..src + rw * 4]);
        }
    }
    let rad = radius.round().max(1.0) as usize;
    for _ in 0..2 {
        box_blur_h(&mut buf, rw, rh, rad);
        box_blur_v(&mut buf, rw, rh, rad);
    }
    let data = pixmap.data_mut();
    for y in 0..rh {
        let dst = (y0 as usize + y) * stride + x0 as usize * 4;
        let src = y * rw * 4;
        data[dst..dst + rw * 4].copy_from_slice(&buf[src..src + rw * 4]);
    }
}

fn box_blur_h(buf: &mut [u8], w: usize, h: usize, r: usize) {
    let mut out = vec![0u8; buf.len()];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            for sx in lo..=hi {
                let i = (y * w + sx) * 4;
                for c in 0..4 {
                    acc[c] += buf[i + c] as u32;
                }
                n += 1;
            }
            let o = (y * w + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    buf.copy_from_slice(&out);
}

fn box_blur_v(buf: &mut [u8], w: usize, h: usize, r: usize) {
    let mut out = vec![0u8; buf.len()];
    for x in 0..w {
        for y in 0..h {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            for sy in lo..=hi {
                let i = (sy * w + x) * 4;
                for c in 0..4 {
                    acc[c] += buf[i + c] as u32;
                }
                n += 1;
            }
            let o = (y * w + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    buf.copy_from_slice(&out);
}

/// 在 pixmap 上混合单个字形覆盖度（premultiplied 目标，覆盖率与线性 alpha 混合）。
fn blend_glyph(
    data: &mut [u8],
    stride: usize,
    w: u32,
    h: u32,
    x0: i32,
    y0: i32,
    gw: usize,
    gh: usize,
    coverage: &[u8],
    color: [u8; 4],
) {
    let a_col = color[3] as f32 / 255.0;
    for gy in 0..gh {
        let y = y0 + gy as i32;
        if y < 0 || y >= h as i32 {
            continue;
        }
        for gx in 0..gw {
            let x = x0 + gx as i32;
            if x < 0 || x >= w as i32 {
                continue;
            }
            let cov = coverage[gy * gw + gx] as f32 / 255.0;
            let a = cov * a_col;
            if a <= 0.0 {
                continue;
            }
            let i = y as usize * stride + x as usize * 4;
            for c in 0..3 {
                let dst = data[i + c] as f32 / 255.0;
                let src = color[c] as f32 / 255.0 * a;
                data[i + c] = (((src + dst * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0)) as u8;
            }
            let dst_a = data[i + 3] as f32 / 255.0;
            data[i + 3] = (((a + dst_a * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0)) as u8;
        }
    }
}

fn draw_text(
    pixmap: &mut Pixmap,
    text: &str,
    anchor: crate::geometry::Pt,
    font_size: f32,
    color: [u8; 4],
) {
    let Some(font) = font() else { return };
    let (w, h) = (pixmap.width(), pixmap.height());
    let stride = w as usize * 4;
    let line_h = font_size * 1.3;
    let mut pen = anchor;
    for line in text.split('\n') {
        pen.x = anchor.x;
        let baseline = pen.y + font_size;
        for ch in line.chars() {
            let (metrics, bitmap) = font.rasterize(ch, font_size);
            if metrics.width > 0 && metrics.height > 0 {
                let gx = (pen.x + metrics.xmin as f32).round() as i32;
                let gy = (baseline as i32) - (metrics.ymin + metrics.height as i32);
                blend_glyph(
                    pixmap.data_mut(),
                    stride,
                    w,
                    h,
                    gx,
                    gy,
                    metrics.width,
                    metrics.height,
                    &bitmap,
                    color,
                );
            }
            pen.x += metrics.advance_width;
        }
        pen.y += line_h;
    }
}

fn draw_badge(pixmap: &mut Pixmap, anchor: crate::geometry::Pt, n: u32, a: &Annotation) {
    let r = a.badge_radius();
    if let Some(path) = ellipse_path(anchor.x, anchor.y, r, r) {
        pixmap.fill_path(
            &path,
            &paint_of(a.color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    let label = n.to_string();
    let font_size = (r * 1.15).max(10.0);
    let (w, h) = (pixmap.width(), pixmap.height());
    let stride = w as usize * 4;
    // 居中
    let approx_w = label.chars().count() as f32 * font_size * 0.58;
    let mut pen = crate::geometry::Pt::new(
        anchor.x - approx_w / 2.0,
        anchor.y - font_size / 2.0 - font_size * 0.08,
    );
    if let Some(font) = font() {
        let baseline = pen.y + font_size;
        for ch in label.chars() {
            let (metrics, bitmap) = font.rasterize(ch, font_size);
            if metrics.width > 0 && metrics.height > 0 {
                let gx = (pen.x + metrics.xmin as f32).round() as i32;
                let gy = (baseline as i32) - (metrics.ymin + metrics.height as i32);
                blend_glyph(
                    pixmap.data_mut(),
                    stride,
                    w,
                    h,
                    gx,
                    gy,
                    metrics.width,
                    metrics.height,
                    &bitmap,
                    [255, 255, 255, 255],
                );
            }
            pen.x += metrics.advance_width;
        }
    }
}