//! 图片合并：把多张图按顺序排成一张。
//!
//! 纯像素运算，不依赖 UI/平台；应用层只负责选文件与打开结果。

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

/// 合并布局：竖向、横向、2×2。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MergeMode {
    /// 等宽画布（取最宽一张），自上而下。
    #[default]
    Vertical,
    /// 等高画布（取最高一张），自左而右。
    Horizontal,
    /// 两列网格，单元格取最大宽高，图在单元格内居中。
    #[serde(rename = "grid-2x2")]
    Grid2x2,
}

impl MergeMode {
    pub const ALL: [Self; 3] = [Self::Vertical, Self::Horizontal, Self::Grid2x2];

    /// 稳定 id（写进 settings.json，不随文案变）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
            Self::Grid2x2 => "grid-2x2",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Vertical => tr(lang, "竖向", "Vertical"),
            Self::Horizontal => tr(lang, "横向", "Horizontal"),
            Self::Grid2x2 => tr(lang, "2×2", "2×2"),
        }
    }
}

/// 按模式合并。空列表返回 None；任一维超过 100000 也返回 None，
/// 避免一次分配几 GB。
pub fn merge(images: &[RgbaImage], mode: MergeMode, gap: u32, bg: [u8; 4]) -> Option<RgbaImage> {
    match mode {
        MergeMode::Vertical => stack_vertical(images, gap, bg),
        MergeMode::Horizontal => stack_horizontal(images, gap, bg),
        MergeMode::Grid2x2 => grid_2x2(images, gap, bg),
    }
}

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

/// 横排合并：等高画布（取最高一张）、每张竖直居中、中间留 gap、背景填充 bg。
pub fn stack_horizontal(images: &[RgbaImage], gap: u32, bg: [u8; 4]) -> Option<RgbaImage> {
    if images.is_empty() {
        return None;
    }
    let height = images.iter().map(|i| i.height()).max().unwrap_or(1).max(1);
    let gaps = gap.saturating_mul(images.len().saturating_sub(1) as u32);
    let width = images
        .iter()
        .map(|i| i.width())
        .fold(0u32, |a, b| a.saturating_add(b))
        .saturating_add(gaps);
    if width == 0 || width > 100_000 {
        return None;
    }
    let mut out = RgbaImage::from_pixel(width, height, Rgba(bg));
    let mut x = 0u32;
    for img in images {
        let y = (height - img.height()) / 2;
        image::imageops::overlay(&mut out, img, x as i64, y as i64);
        x = x.saturating_add(img.width()).saturating_add(gap);
    }
    Some(out)
}

/// 2×2 网格：两列，行数 = ceil(n / 2)。单元格取最大宽高，图在格内居中。
///
/// 只有 1 张图时仍占左上格，画布为 1 个单元格大小（不会留出空白右半）。
pub fn grid_2x2(images: &[RgbaImage], gap: u32, bg: [u8; 4]) -> Option<RgbaImage> {
    if images.is_empty() {
        return None;
    }
    let cell_w = images.iter().map(|i| i.width()).max().unwrap_or(1).max(1);
    let cell_h = images.iter().map(|i| i.height()).max().unwrap_or(1).max(1);
    let rows = (images.len() as u32).div_ceil(2);
    let cols = if images.len() == 1 { 1 } else { 2 };
    let width = cell_w
        .saturating_mul(cols)
        .saturating_add(gap.saturating_mul(cols.saturating_sub(1)));
    let height = cell_h
        .saturating_mul(rows)
        .saturating_add(gap.saturating_mul(rows.saturating_sub(1)));
    if width == 0 || height == 0 || width > 100_000 || height > 100_000 {
        return None;
    }
    let mut out = RgbaImage::from_pixel(width, height, Rgba(bg));
    for (i, img) in images.iter().enumerate() {
        let col = (i as u32) % 2;
        let row = (i as u32) / 2;
        let cell_x = col * (cell_w + gap);
        let cell_y = row * (cell_h + gap);
        let x = cell_x + (cell_w - img.width()) / 2;
        let y = cell_y + (cell_h - img.height()) / 2;
        image::imageops::overlay(&mut out, img, x as i64, y as i64);
    }
    Some(out)
}

/// 在每块图左上角画 A/B 角标（26×26 蓝底 + 白色 5×7 点阵字）。
///
/// 角标直接烘焙进位图：它是「竞品对比」的成品的一部分，导出即所见；
/// 点阵字不依赖字体文件，测试与无字体的环境都能画出。
pub fn label_panels(img: &mut RgbaImage, panels: &[(u32, u32)], labels: &[&str]) {
    for ((x, y), label) in panels.iter().zip(labels) {
        let (bx, by) = (x.saturating_add(10), y.saturating_add(10));
        for py in 0..26u32 {
            for px in 0..26u32 {
                let ix = bx + px;
                let iy = by + py;
                if ix < img.width() && iy < img.height() {
                    // 圆角：四角 3px 内不收（简单的方形观感，深色底上更清楚）。
                    img.put_pixel(ix, iy, Rgba([0x2F, 0x6F, 0xE0, 230]));
                }
            }
        }
        let pattern = match *label {
            "A" => [
                "01110", "10001", "10001", "11111", "10001", "10001", "10001",
            ],
            "B" => [
                "11110", "10001", "10001", "11110", "10001", "10001", "11110",
            ],
            _ => [
                "11111", "10000", "10000", "11110", "10000", "10000", "11111",
            ],
        };
        let scale = 2u32;
        let ox = bx + 8;
        let oy = by + 6;
        for (row, bits) in pattern.iter().enumerate() {
            for (col, ch) in bits.chars().enumerate() {
                if ch != '1' {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let ix = ox + col as u32 * scale + sx;
                        let iy = oy + row as u32 * scale + sy;
                        if ix < img.width() && iy < img.height() {
                            img.put_pixel(ix, iy, Rgba([255, 255, 255, 255]));
                        }
                    }
                }
            }
        }
    }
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
        assert!(stack_horizontal(&[], 8, [255; 4]).is_none());
        assert!(grid_2x2(&[], 8, [255; 4]).is_none());
    }

    #[test]
    fn horizontal_stacks_side_by_side_and_centers_vertically() {
        let a = RgbaImage::from_pixel(4, 10, Rgba([255, 0, 0, 255]));
        let b = RgbaImage::from_pixel(3, 6, Rgba([0, 255, 0, 255]));
        let out = stack_horizontal(&[a, b], 2, [0, 0, 0, 255]).unwrap();
        assert_eq!(out.dimensions(), (9, 10));
        // 第二张竖直居中：y = 2
        assert_eq!(out.get_pixel(6, 2)[1], 255);
        assert_eq!(out.get_pixel(6, 0)[1], 0);
        // 中间一列 gap 是背景
        assert_eq!(out.get_pixel(4, 5)[0], 0);
    }

    #[test]
    fn grid_2x2_uses_cells_and_centers() {
        let a = RgbaImage::from_pixel(4, 4, Rgba([255, 0, 0, 255])); // 左上
        let b = RgbaImage::from_pixel(2, 2, Rgba([0, 255, 0, 255])); // 右上，居中
        let c = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 255, 255])); // 左下
        let out = grid_2x2(&[a, b, c], 2, [0, 0, 0, 255]).unwrap();
        assert_eq!(out.dimensions(), (10, 10));
        // 右上格居中：cell_x = 6，x = 6 + 1 = 7，y = 0 + 1
        assert_eq!(out.get_pixel(7, 1)[1], 255);
        assert_eq!(out.get_pixel(6, 0)[1], 0);
        // 左下格从 y = 6 起
        assert_eq!(out.get_pixel(0, 6)[2], 255);
    }

    #[test]
    fn grid_single_image_has_no_empty_column() {
        let a = RgbaImage::from_pixel(4, 3, Rgba([1, 2, 3, 255]));
        let out = grid_2x2(&[a], 2, [0; 4]).unwrap();
        assert_eq!(out.dimensions(), (4, 3));
    }

    #[test]
    fn merge_dispatches_by_mode() {
        let a = RgbaImage::from_pixel(4, 2, Rgba([9, 9, 9, 255]));
        let b = RgbaImage::from_pixel(2, 4, Rgba([9, 9, 9, 255]));
        assert_eq!(merge(&[a.clone(), b.clone()], MergeMode::Vertical, 0, [0; 4]).unwrap().dimensions(), (4, 6));
        assert_eq!(merge(&[a.clone(), b.clone()], MergeMode::Horizontal, 0, [0; 4]).unwrap().dimensions(), (6, 4));
        assert_eq!(merge(&[a, b], MergeMode::Grid2x2, 0, [0; 4]).unwrap().dimensions(), (8, 4));
    }

    #[test]
    fn modes_round_trip_through_stable_ids() {
        for m in MergeMode::ALL {
            let json = serde_json::to_string(&m).unwrap();
            assert_eq!(json, format!("\"{}\"", m.id()));
            let back: MergeMode = serde_json::from_str(&json).unwrap();
            assert_eq!(back, m);
        }
        assert_eq!(MergeMode::default(), MergeMode::Vertical);
    }
}
