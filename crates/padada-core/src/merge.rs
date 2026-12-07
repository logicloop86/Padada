//! 图片合并：把多张图按顺序竖排成一张。
//!
//! 纯像素运算，不依赖 UI/平台；应用层只负责选文件与打开结果。

use image::{Rgba, RgbaImage};

/// 竖排合并：等宽画布（取最宽一张）、每张水平居中、中间留 gap、背景填充 bg。
///
/// 空列表返回 None；总高度超过 100000 也返回 None，避免一次分配几 GB。
pub fn stack_vertical(images: &[RgbaImage], gap: u32, bg: [u8; 4]) -> Option<RgbaImage> {
    if images.is_empty() {
        return None;
    }
    let width = images.iter().map(|i| i.width()).max().unwrap_or(1).max(1);
    let gaps = gap.saturating_mul(images.len().saturating_sub(1) as u32);
    let height = images
        .iter()
        .map(|i| i.height())
        .fold(0u32, |a, b| a.saturating_add(b))
        .saturating_add(gaps);
    if height == 0 || height > 100_000 {
        return None;
    }
    let mut out = RgbaImage::from_pixel(width, height, Rgba(bg));
    let mut y = 0u32;
    for img in images {
        let x = (width - img.width()) / 2;
        image::imageops::overlay(&mut out, img, x as i64, y as i64);
        y = y.saturating_add(img.height()).saturating_add(gap);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_with_centering_and_gap() {
        let a = RgbaImage::from_pixel(10, 4, Rgba([255, 0, 0, 255]));
        let b = RgbaImage::from_pixel(6, 3, Rgba([0, 255, 0, 255]));
        let out = stack_vertical(&[a, b], 2, [0, 0, 0, 255]).unwrap();
        assert_eq!(out.dimensions(), (10, 9));
        // 第二张水平居中：x = 2
        assert_eq!(out.get_pixel(2, 6)[1], 255);
        assert_eq!(out.get_pixel(0, 6)[1], 0);
        // gap 是背景色
        assert_eq!(out.get_pixel(5, 4)[0], 0);
    }

    #[test]
    fn empty_is_none() {
        assert!(stack_vertical(&[], 8, [255, 255, 255, 255]).is_none());
    }
}
