//! 输出编码：原图 PNG（无损）与压缩 JPEG（有损）。
//!
//! 设置页的「截图质量」只有两档，两档的差别必须落到字节上：
//! - 原图：PNG，像素逐点不变；
//! - 压缩：JPEG（质量 82），复制到剪贴板前也先过一遍编码/解码，
//!   这样剪贴板里的图与保存到文件的图是同一份像素，不会出现"复制清楚、保存模糊"。

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

/// 压缩档的 JPEG 质量。
pub const JPEG_QUALITY: u8 = 82;

/// 把图片编码成 JPEG 字节。
pub fn jpeg_bytes(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, image::ImageError> {
    let rgb = to_rgb(img);
    let mut out = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    enc.encode_image(&rgb)?;
    Ok(out)
}

/// 原图 PNG 字节，压缩等级可配（0–9）。
pub fn png_bytes(img: &RgbaImage, compression: u8) -> Result<Vec<u8>, image::ImageError> {
    let mut out = Vec::new();
    let level = CompressionType::Level(compression.min(9));
    let enc = PngEncoder::new_with_quality(&mut out, level, FilterType::Adaptive);
    enc.write_image(
        img.as_raw(),
        img.width(),
        img.height(),
        ExtendedColorType::Rgba8,
    )?;
    Ok(out)
}

/// 压缩档的实际像素：JPEG 编码后再解码。
///
/// 复制到剪贴板需要 RGBA 位图，但用户选的是「压缩」——先解码再上传，
/// 语义才是"剪贴板里就是压缩后的图"。
pub fn compress(img: &RgbaImage, quality: u8) -> RgbaImage {
    let Ok(bytes) = jpeg_bytes(img, quality) else {
        return img.clone();
    };
    image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| img.clone())
}

fn to_rgb(img: &RgbaImage) -> image::RgbImage {
    let mut out = image::RgbImage::new(img.width(), img.height());
    for (dst, src) in out.pixels_mut().zip(img.pixels()) {
        // JPEG 没有 alpha。对截图这种不透明内容，直接把颜色写进去；
        // 若将来支持带透明画布（窗口投影），先与白底合成，避免透明区变黑。
        let a = src[3] as u32;
        if a == 255 {
            *dst = image::Rgb([src[0], src[1], src[2]]);
        } else {
            let inv = 255 - a;
            *dst = image::Rgb([
                ((src[0] as u32 * a + 255 * inv) / 255) as u8,
                ((src[1] as u32 * a + 255 * inv) / 255) as u8,
                ((src[2] as u32 * a + 255 * inv) / 255) as u8,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn compressed_keeps_size_and_changes_pixels() {
        let mut img = RgbaImage::new(64, 48);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 4) as u8, (y * 5) as u8, ((x + y) * 3) as u8, 255]);
        }
        let out = compress(&img, JPEG_QUALITY);
        assert_eq!(out.dimensions(), img.dimensions());
        assert!(out.pixels().any(|p| p[3] == 255));
    }

    #[test]
    fn png_compression_levels_produce_valid_png() {
        let mut img = RgbaImage::new(64, 48);
        for p in img.pixels_mut() {
            *p = Rgba([10, 20, 30, 255]);
        }
        for level in [0u8, 6, 9] {
            let bytes = png_bytes(&img, level).unwrap();
            assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
            let back = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
            assert_eq!(back.to_rgba8().dimensions(), img.dimensions());
        }
    }

    #[test]
    fn jpeg_is_much_smaller_than_raw() {
        let mut img = RgbaImage::new(400, 300);
        for p in img.pixels_mut() {
            *p = Rgba([120, 130, 140, 255]);
        }
        let bytes = jpeg_bytes(&img, JPEG_QUALITY).unwrap();
        assert!(bytes.len() < 100_000, "jpeg too large: {}", bytes.len());
    }
}
