//! 文字与序号角标的光栅化。

use tiny_skia::{FillRule, Pixmap, Transform};

use crate::annotation::Annotation;

use super::fonts::{bold_font, font, font_for};
use super::shapes::{ellipse_path, paint_of};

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

pub(super) fn draw_text(
    pixmap: &mut Pixmap,
    text: &str,
    anchor: crate::geometry::Pt,
    font_size: f32,
    color: [u8; 4],
    bold: bool,
    outline: bool,
    rotation: f32,
    center: crate::geometry::Pt,
) {
    if rotation.abs() < 0.001 {
        draw_text_layer(pixmap, text, anchor, font_size, color, bold, outline);
        return;
    }
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some(mut layer) = Pixmap::new(w, h) else {
        return;
    };
    draw_text_layer(&mut layer, text, anchor, font_size, color, bold, outline);
    let src = layer.data().to_vec();
    let (sin, cos) = (-rotation).sin_cos();
    let dst = pixmap.data_mut();
    let stride = w as usize * 4;
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 + 0.5 - center.x;
            let dy = y as f32 + 0.5 - center.y;
            let sx = (center.x + dx * cos - dy * sin).floor() as i32;
            let sy = (center.y + dx * sin + dy * cos).floor() as i32;
            if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                continue;
            }
            let si = (sy as usize * stride) + sx as usize * 4;
            let sa = src[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let di = y as usize * stride + x as usize * 4;
            let inv = 255 - sa;
            for c in 0..3 {
                dst[di + c] = (src[si + c] as u32 + dst[di + c] as u32 * inv / 255) as u8;
            }
            dst[di + 3] = (sa + dst[di + 3] as u32 * inv / 255) as u8;
        }
    }
}

fn draw_text_layer(
    pixmap: &mut Pixmap,
    text: &str,
    anchor: crate::geometry::Pt,
    font_size: f32,
    color: [u8; 4],
    bold: bool,
    outline: bool,
) {
    if outline {
        let edge = (font_size * 0.06).clamp(1.0, 2.5);
        for (dx, dy) in [(-edge, 0.0), (edge, 0.0), (0.0, -edge), (0.0, edge)] {
            draw_text_once(
                pixmap,
                text,
                crate::geometry::Pt::new(anchor.x + dx, anchor.y + dy),
                font_size,
                [0, 0, 0, 210],
                bold,
            );
        }
    }
    draw_text_once(pixmap, text, anchor, font_size, color, bold);
}

fn draw_text_once(
    pixmap: &mut Pixmap,
    text: &str,
    anchor: crate::geometry::Pt,
    font_size: f32,
    color: [u8; 4],
    bold: bool,
) {
    let Some(default_font) = font() else { return };
    let (w, h) = (pixmap.width(), pixmap.height());
    let stride = w as usize * 4;
    let line_h = font_size * 1.3;
    let mut pen = anchor;
    for line in text.split('\n') {
        pen.x = anchor.x;
        let baseline = pen.y + font_size;
        for ch in line.chars() {
            let bold_for_ch = if bold {
                bold_font().filter(|f| f.lookup_glyph_index(ch) != 0)
            } else {
                None
            };
            let font = bold_for_ch.or_else(|| font_for(ch)).unwrap_or(default_font);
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

/// 一段文字按导出字体排出来的近似外接尺寸（图片像素）。
///
/// 只用于水印这类「先量再摆」的场景；与 `draw_text` 共用同一套
/// advance/line-height 规则，宽度按字形前进量累加。
pub(crate) fn text_extent(text: &str, font_size: f32, bold: bool) -> (f32, f32) {
    let Some(default_font) = font() else {
        return (text.chars().count() as f32 * font_size * 0.6, font_size * 1.3);
    };
    let line_h = font_size * 1.3;
    let mut max_w = 0.0f32;
    let mut lines = 0u32;
    for line in text.split('\n') {
        lines += 1;
        let mut w = 0.0f32;
        for ch in line.chars() {
            let bold_for_ch = if bold {
                bold_font().filter(|f| f.lookup_glyph_index(ch) != 0)
            } else {
                None
            };
            let font = bold_for_ch.or_else(|| font_for(ch)).unwrap_or(default_font);
            w += font.metrics(ch, font_size).advance_width;
        }
        max_w = max_w.max(w);
    }
    let h = (lines.max(1) as f32 - 1.0) * line_h + font_size;
    (max_w, h)
}

pub(super) fn draw_badge(pixmap: &mut Pixmap, anchor: crate::geometry::Pt, n: u32, a: &Annotation) {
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
