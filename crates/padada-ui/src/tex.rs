//! 图片 → egui 纹理的**唯一实现**。
//!
//! 冻结帧、编辑预览、钉图、历史缩略图，凡是要把 `RgbaImage` 变成纹理的地方都必须走这里，
//! 禁止在调用处各写一份 `ColorImage::from_rgba_unmultiplied` + `load_texture`。

use std::borrow::Cow;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::RgbaImage;

/// RGBA8 图像 → egui 的 `ColorImage`。像素格式转换只允许在这里发生。
pub fn color_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

/// 以线性过滤上传为纹理。`name` 只是调试用的纹理标识，重复也无害。
pub fn upload(ctx: &Context, name: impl Into<String>, img: &RgbaImage) -> TextureHandle {
    upload_with(ctx, name, img, TextureOptions::LINEAR)
}

/// 同上，但可指定过滤方式（放大镜的像素级预览需要 NEAREST）。
pub fn upload_with(
    ctx: &Context,
    name: impl Into<String>,
    img: &RgbaImage,
    options: TextureOptions,
) -> TextureHandle {
    ctx.load_texture(name, color_image(img), options)
}

/// 等比缩放到不超过 `max_w` 宽。未超宽时原样借用，避免无谓的大图拷贝。
pub fn fit_width(img: &RgbaImage, max_w: u32) -> Cow<'_, RgbaImage> {
    let (w, h) = fit_size(img.width(), img.height(), max_w);
    if w == img.width() {
        Cow::Borrowed(img)
    } else {
        Cow::Owned(image::imageops::resize(
            img,
            w,
            h,
            image::imageops::FilterType::Triangle,
        ))
    }
}

/// 等比缩放后的尺寸，宽度不超过 `max_w`，高度至少 1 像素。
pub fn fit_size(w: u32, h: u32, max_w: u32) -> (u32, u32) {
    if w <= max_w || w == 0 {
        return (w.max(1), h.max(1));
    }
    let scale = max_w as f32 / w as f32;
    (max_w.max(1), ((h as f32 * scale).round() as u32).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_aspect_ratio() {
        let (w, h) = fit_size(3840, 2160, 2200);
        assert_eq!(w, 2200);
        assert_eq!(h, 1238); // 2160 * (2200/3840) ≈ 1237.5 → 1238
    }

    #[test]
    fn no_upscale_when_small() {
        assert_eq!(fit_size(800, 600, 2200), (800, 600));
    }

    #[test]
    fn never_zero_height() {
        let (w, h) = fit_size(4000, 1, 2200);
        assert!(w > 0 && h >= 1);
    }
}

