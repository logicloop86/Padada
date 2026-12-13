//! 导出渲染：把「底图 + 标注」光栅化成最终 RGBA 图。
//!
//! 为什么要自己光栅化而不是截 UI：导出必须与屏幕缩放无关，
//! 输出分辨率永远等于选区物理像素，1:1 无损。

mod effects;
mod fonts;
mod render;
mod shapes;
mod text;

pub use fonts::{font_bytes, init_fonts};
pub use render::{render, render_excluding};
pub use shapes::stroke_outline;
pub use tiny_skia::{LineJoin, PathSegment};

/// 水印等叠加层用的文字光栅化入口（不旋转、不带序号角标）。
///
/// 与标注文字共用同一份 `text::draw_text`，保证「预览/导出」字形一致。
pub fn draw_overlay_text(
    pixmap: &mut tiny_skia::Pixmap,
    text: &str,
    anchor: crate::geometry::Pt,
    font_size: f32,
    color: [u8; 4],
    bold: bool,
) {
    text::draw_text(pixmap, text, anchor, font_size, color, bold, false, 0.0, crate::geometry::Pt::ZERO);
}

/// 与 [`draw_overlay_text`] 同源的文字尺寸（图片像素），用于先量后摆。
pub fn overlay_text_extent(text: &str, font_size: f32, bold: bool) -> (f32, f32) {
    text::text_extent(text, font_size, bold)
}

/// 把一段文本渲染成白底卡片（用于钉起剪贴板文本）。
///
/// 纯像素输出，字体由 init_fonts 注入；字体缺失时仍返回一张白卡，
/// 不会 panic。
pub fn text_card(text: &str) -> image::RgbaImage {
    let wrapped = wrap_text(text, 72);
    let lines = wrapped.lines().count().max(1);
    let longest = wrapped.lines().map(|l| l.chars().count()).max().unwrap_or(1);
    let w = ((longest as f32 * 11.0) + 48.0).clamp(180.0, 900.0) as u32;
    let h = ((lines as f32 * 26.0) + 48.0).max(120.0) as u32;
    let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h) else {
        return image::RgbaImage::from_pixel(w.max(1), h.max(1), image::Rgba([255, 255, 255, 255]));
    };
    pixmap.fill(tiny_skia::Color::WHITE);
    text::draw_text(
        &mut pixmap,
        &wrapped,
        crate::geometry::Pt::new(24.0, 24.0),
        18.0,
        [35, 35, 40, 255],
        false,
        false,
        0.0,
        crate::geometry::Pt::ZERO,
    );
    image::RgbaImage::from_raw(w, h, pixmap.take())
        .unwrap_or_else(|| image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255])))
}

fn wrap_text(text: &str, max_chars: usize) -> String {
    let max_chars = max_chars.max(1);
    let mut out = String::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut count = 0usize;
        for ch in para.chars() {
            if count >= max_chars {
                out.push_str(&line);
                out.push('\n');
                line.clear();
                count = 0;
            }
            line.push(ch);
            count += 1;
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::wrap_text;

    #[test]
    fn wraps_long_paragraphs() {
        let s = wrap_text("abcdefghij", 4);
        assert_eq!(s, "abcd\nefgh\nij\n");
    }

    #[test]
    fn keeps_explicit_newlines() {
        assert_eq!(wrap_text("a\nb", 8), "a\nb\n");
    }
}
