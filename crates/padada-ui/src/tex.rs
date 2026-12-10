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

/// 同上，但**接手所有权**：整图上传时不再多拷一份像素。
///
/// 只允许用于「像素本来就是预乘/不透明」的图（export::render 的产物、截图）：
/// tiny-skia 的 pixmap、抓屏结果都满足这一点；从磁盘解码出来的 PNG 是直通 RGBA，
/// 半透明处语义不同，别用这个入口。
pub fn upload_owned(
    ctx: &Context,
    name: impl Into<String>,
    img: RgbaImage,
    options: TextureOptions,
) -> TextureHandle {
    ctx.load_texture(name, color_image_owned(img), options)
}

/// RgbaImage 转 ColorImage，把像素缓冲原地交给 egui（零拷贝）。
///
/// Color32 是 [u8; 4] 的透明包装（对齐 1），两块缓冲布局完全一致，
/// 所以这里只是重新解释所有权：长度与容量都除以 4（向下取整，绝不会越过原分配）。
fn color_image_owned(img: RgbaImage) -> ColorImage {
    let (w, h) = img.dimensions();
    let mut raw = img.into_raw();
    debug_assert_eq!(raw.len() % 4, 0, "RGBA 缓冲必须是 4 的整数倍");
    let len = raw.len() / 4;
    let cap = raw.capacity() / 4;
    let ptr = raw.as_mut_ptr().cast::<egui::Color32>();
    // SAFETY: 见上面说明。ptr 来自同一个 Vec 的分配，len/cap 都按 4 字节像素折算，
    // 释放仍由同一个分配器完成（Vec<Color32> 与 Vec<u8> 的布局参数相同）。
    std::mem::forget(raw);
    let pixels = unsafe { Vec::from_raw_parts(ptr, len, cap) };
    ColorImage {
        size: [w as usize, h as usize],
        // 与 egui 的 from_rgba_unmultiplied 保持一致：非缩略图，source_size 就是 size。
        source_size: egui::vec2(w as f32, h as f32),
        pixels,
    }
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

    /// 零拷贝转换必须逐字节保真（含 alpha），否则预览/缩略图会悄悄变色。
    #[test]
    fn owned_conversion_keeps_pixels() {
        let img = RgbaImage::from_raw(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 128]).expect("img");
        let ci = color_image_owned(img);
        assert_eq!(ci.size, [2, 1]);
        assert_eq!(ci.pixels[0].to_array(), [1, 2, 3, 255]);
        assert_eq!(ci.pixels[1].to_array(), [4, 5, 6, 128]);
    }
}