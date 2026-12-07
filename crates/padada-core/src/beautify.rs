//! 美化：给截图加内边距、圆角与投影，铺在浅色渐变底上。
//!
//! 只是一次纯像素变换，不依赖任何平台/界面；点击「美化」即应用默认样式。
//! 结果进入文档的整图撤销栈，可以撤销。

use image::{Rgba, RgbaImage};

use crate::window_effect::window_with_shadow;

/// 默认美化：四周留白 + 圆角投影 + 从 #F7F8FB 到 #E7E9F0 的竖向渐变。
pub fn beautify(src: &RgbaImage) -> RgbaImage {
    let (w, h) = src.dimensions();
    let shadow = ((w.min(h) as f32) * 0.04).clamp(16.0, 48.0) as u32;
    let extra = ((w.min(h) as f32) * 0.03).clamp(12.0, 40.0) as u32;
    let framed = window_with_shadow(src, shadow);
    let cw = framed.width() + extra * 2;
    let ch = framed.height() + extra * 2;
    let mut out = RgbaImage::new(cw, ch);

    let top = [0xF7, 0xF8, 0xFB];
    let bottom = [0xE7, 0xE9, 0xF0];
    for y in 0..ch {
        let t = if ch > 1 { y as f32 / (ch - 1) as f32 } else { 0.0 };
        let bg = [
            lerp(top[0], bottom[0], t),
            lerp(top[1], bottom[1], t),
            lerp(top[2], bottom[2], t),
        ];
        for x in 0..cw {
            let fx = x as i32 - extra as i32;
            let fy = y as i32 - extra as i32;
            let fg = if fx >= 0
                && fy >= 0
                && (fx as u32) < framed.width()
                && (fy as u32) < framed.height()
            {
                let p = framed.get_pixel(fx as u32, fy as u32);
                [p[0], p[1], p[2], p[3]]
            } else {
                [0, 0, 0, 0]
            };
            let (r, g, b, a) = over(fg, [bg[0], bg[1], bg[2], 255]);
            out.put_pixel(x, y, Rgba([r, g, b, a]));
        }
    }
    out
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)) as u8
}

fn over(src: [u8; 4], dst: [u8; 4]) -> (u8, u8, u8, u8) {
    let sa = src[3] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;
    let a = sa + da * (1.0 - sa);
    if a <= 0.0001 {
        return (0, 0, 0, 0);
    }
    let mix = |s: u8, d: u8| -> u8 {
        ((s as f32 * sa + d as f32 * da * (1.0 - sa)) / a) as u8
    };
    (
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
        (a * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_opaque_and_larger() {
        let src = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        let out = beautify(&src);
        assert!(out.width() > src.width());
        assert!(out.height() > src.height());
        assert_eq!(out.get_pixel(0, 0)[3], 255, "背景必须不透明");
    }

    #[test]
    fn center_keeps_screenshot_color() {
        let src = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        let out = beautify(&src);
        let p = out.get_pixel(out.width() / 2, out.height() / 2);
        assert!(p[0].abs_diff(10) <= 3 && p[1].abs_diff(20) <= 3);
    }
}
