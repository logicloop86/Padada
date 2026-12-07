//! 文本二维码：纯像素渲染，供托盘/编辑器使用。

use image::{Luma, Rgba, RgbaImage};
use qrcode::QrCode;

/// 生成白底黑码，scale 是每个模块的像素边长。
pub fn render(text: &str, scale: u32) -> Option<RgbaImage> {
    if text.trim().is_empty() {
        return None;
    }
    let code = QrCode::new(text.as_bytes()).ok()?;
    let luma = code
        .render::<Luma<u8>>()
        .quiet_zone(true)
        .module_dimensions(scale.max(1), scale.max(1))
        .build();
    let mut out = RgbaImage::new(luma.width(), luma.height());
    for (x, y, px) in luma.enumerate_pixels() {
        let v = px[0];
        out.put_pixel(x, y, Rgba([v, v, v, 255]));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn rejects_empty_text() {
        assert!(render("   ", 4).is_none());
    }

    #[test]
    fn renders_black_and_white_modules() {
        let img = render("https://example.com", 4).unwrap();
        assert!(img.width() > 40 && img.height() > 40);
        assert!(img.pixels().any(|p| p[0] == 0));
        assert!(img.pixels().any(|p| p[0] == 255));
    }
}
