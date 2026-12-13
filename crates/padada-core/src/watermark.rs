//! 店铺水印：图层参数 + 光栅叠加（编辑器预览与导出共用同一套几何）。
//!
//! 水印是「输出图上的最后一道叠加」，不写进标注模型：撤销水印不进入标注撤销栈，
//! 关掉开关即可整体消失。编辑器按 [`overlay_origin`] 在屏幕上画预览，导出用
//! [`apply`] 把同一位置落到像素上，两边的摆放规则只有一个来源。

use image::{imageops, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

/// 水印位置：四角或居中。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WatermarkPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
    Center,
}

impl WatermarkPosition {
    pub const ALL: [Self; 5] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::Center,
    ];

    /// 稳定 id（写进 settings.json）。
    pub fn id(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
            Self::Center => "center",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::TopLeft => tr(lang, "左上", "Top left"),
            Self::TopRight => tr(lang, "右上", "Top right"),
            Self::BottomLeft => tr(lang, "左下", "Bottom left"),
            Self::BottomRight => tr(lang, "右下", "Bottom right"),
            Self::Center => tr(lang, "居中", "Center"),
        }
    }
}

/// 店铺水印参数。字段全部带 serde 默认值，旧配置缺项不会让整份 Settings 失效。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WatermarkSettings {
    pub enabled: bool,
    /// 文字水印；为空时回落到图片水印。
    pub text: String,
    /// 图片水印路径（PNG/JPEG）；为空时只用文字。
    pub image_path: String,
    pub position: WatermarkPosition,
    /// 不透明度 0–100。
    pub opacity: u8,
    /// 距边缘的留白（图片像素）。
    pub margin: u32,
    /// 文字字号（图片像素）。图片水印按底图宽度自适应，不用这个值。
    pub font_size: f32,
}

impl Default for WatermarkSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            text: String::new(),
            image_path: String::new(),
            position: WatermarkPosition::BottomRight,
            // 店铺水印常见是"看得见但不抢主体"，默认 60%。
            opacity: 60,
            margin: 24,
            font_size: 22.0,
        }
    }
}

/// 水印在底图中的左上角坐标（图片像素）。
///
/// 居中时忽略 `margin`；四角时按 margin 内缩。水印比底图还大时退回居中并夹到 0，
/// 保证不会摆出负坐标。
pub fn overlay_origin(
    base: (u32, u32),
    overlay: (u32, u32),
    position: WatermarkPosition,
    margin: u32,
) -> (i64, i64) {
    let (bw, bh) = (base.0 as i64, base.1 as i64);
    let (ow, oh) = (overlay.0 as i64, overlay.1 as i64);
    let m = margin as i64;
    let x = match position {
        WatermarkPosition::TopLeft | WatermarkPosition::BottomLeft => m,
        WatermarkPosition::TopRight | WatermarkPosition::BottomRight => bw - ow - m,
        WatermarkPosition::Center => (bw - ow) / 2,
    };
    let y = match position {
        WatermarkPosition::TopLeft | WatermarkPosition::TopRight => m,
        WatermarkPosition::BottomLeft | WatermarkPosition::BottomRight => bh - oh - m,
        WatermarkPosition::Center => (bh - oh) / 2,
    };
    if ow > bw {
        return (((bw - ow) / 2).max(0), y.max(0));
    }
    if oh > bh {
        return (x.max(0), ((bh - oh) / 2).max(0));
    }
    (x.max(0), y.max(0))
}

/// 把水印叠到导出图上。`image` 由调用方按 `image_path` 预加载。
///
/// 关掉开关、既无文字也无图片时原样返回，不做任何拷贝。
pub fn apply(
    base: &RgbaImage,
    settings: &WatermarkSettings,
    image: Option<&RgbaImage>,
) -> RgbaImage {
    if !settings.enabled {
        return base.clone();
    }
    let opacity = settings.opacity.min(100) as u32;
    if opacity == 0 {
        return base.clone();
    }
    if !settings.image_path.trim().is_empty() {
        if let Some(img) = image {
            return apply_image(base, img, settings, opacity);
        }
    }
    if settings.text.trim().is_empty() {
        return base.clone();
    }
    apply_text(base, settings, opacity)
}

fn apply_text(base: &RgbaImage, settings: &WatermarkSettings, opacity: u32) -> RgbaImage {
    let (w, h) = base.dimensions();
    let Some(size) = tiny_skia::IntSize::from_wh(w, h) else {
        return base.clone();
    };
    let Some(mut pixmap) = tiny_skia::Pixmap::from_vec(base.as_raw().clone(), size) else {
        return base.clone();
    };
    let font_size = settings.font_size.max(8.0);
    let (tw, th) = crate::export::overlay_text_extent(&settings.text, font_size, true);
    let (tw, th) = (tw.ceil().max(1.0) as u32, th.ceil().max(1.0) as u32);
    let (x, y) = overlay_origin((w, h), (tw, th), settings.position, settings.margin);
    let anchor = crate::geometry::Pt::new(x as f32, y as f32 + font_size);
    // 先描一圈半透明黑边，浅色底图上仍能读清；再落白字。
    let shadow = [0, 0, 0, (opacity as f32 * 0.65) as u8];
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        crate::export::draw_overlay_text(
            &mut pixmap,
            &settings.text,
            crate::geometry::Pt::new(anchor.x + dx, anchor.y + dy),
            font_size,
            shadow,
            true,
        );
    }
    crate::export::draw_overlay_text(
        &mut pixmap,
        &settings.text,
        anchor,
        font_size,
        [255, 255, 255, (opacity * 255 / 100) as u8],
        true,
    );
    RgbaImage::from_raw(w, h, pixmap.take()).unwrap_or_else(|| base.clone())
}

fn apply_image(
    base: &RgbaImage,
    image: &RgbaImage,
    settings: &WatermarkSettings,
    opacity: u32,
) -> RgbaImage {
    let (bw, bh) = base.dimensions();
    let Some(scaled) = scale_overlay(image, bw, bh) else {
        return base.clone();
    };
    let (ow, oh) = scaled.dimensions();
    let (x, y) = overlay_origin((bw, bh), (ow, oh), settings.position, settings.margin);
    let mut tinted = scaled;
    for px in tinted.pixels_mut() {
        px.0[3] = ((px.0[3] as u32 * opacity) / 100) as u8;
    }
    let mut out = base.clone();
    imageops::overlay(&mut out, &tinted, x, y);
    out
}

/// 图片水印在给定底图上的实际尺寸（预览与导出共用）。
///
/// 按底图宽度的 1/5 等比缩放，且不超过底图高度的 1/3；小图不放大。
pub fn scaled_overlay_size(base: (u32, u32), image: (u32, u32)) -> (u32, u32) {
    let (w, h) = image;
    let (base_w, base_h) = base;
    if w == 0 || h == 0 || base_w == 0 || base_h == 0 {
        return (1, 1);
    }
    let max_w = (base_w / 5).max(1);
    let max_h = (base_h / 3).max(1);
    let sx = max_w as f32 / w as f32;
    let sy = max_h as f32 / h as f32;
    let s = sx.min(sy).min(1.0);
    (
        ((w as f32 * s).round() as u32).max(1),
        ((h as f32 * s).round() as u32).max(1),
    )
}

/// 图片水印按底图宽度的 1/5 等比缩放，且不超过底图高度的 1/3。
fn scale_overlay(image: &RgbaImage, base_w: u32, base_h: u32) -> Option<RgbaImage> {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 || base_w == 0 || base_h == 0 {
        return None;
    }
    let (nw, nh) = scaled_overlay_size((base_w, base_h), (w, h));
    if nw == w && nh == h {
        return Some(image.clone());
    }
    Some(imageops::resize(image, nw, nh, imageops::FilterType::Triangle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn settings() -> WatermarkSettings {
        WatermarkSettings {
            enabled: true,
            text: "WM".to_owned(),
            opacity: 100,
            font_size: 16.0,
            margin: 8,
            ..WatermarkSettings::default()
        }
    }

    #[test]
    fn origins_follow_position_and_margin() {
        let base = (100u32, 80u32);
        let over = (20u32, 10u32);
        assert_eq!(overlay_origin(base, over, WatermarkPosition::TopLeft, 4), (4, 4));
        assert_eq!(
            overlay_origin(base, over, WatermarkPosition::TopRight, 4),
            (76, 4)
        );
        assert_eq!(
            overlay_origin(base, over, WatermarkPosition::BottomLeft, 4),
            (4, 66)
        );
        assert_eq!(
            overlay_origin(base, over, WatermarkPosition::BottomRight, 4),
            (76, 66)
        );
        assert_eq!(
            overlay_origin(base, over, WatermarkPosition::Center, 4),
            (40, 35)
        );
    }

    #[test]
    fn oversized_overlay_is_clamped_not_negative() {
        let (x, y) = overlay_origin((10, 10), (40, 40), WatermarkPosition::BottomRight, 8);
        assert!(x >= 0 && y >= 0);
        let (x, y) = overlay_origin((100, 100), (0, 0), WatermarkPosition::TopLeft, 8);
        assert_eq!((x, y), (8, 8));
    }

    #[test]
    fn disabled_is_byte_identical() {
        let base = RgbaImage::from_pixel(64, 48, Rgba([10, 20, 30, 255]));
        let mut s = settings();
        s.enabled = false;
        let out = apply(&base, &s, None);
        assert_eq!(out.as_raw(), base.as_raw());
    }

    #[test]
    fn text_watermark_keeps_dimensions_without_fonts() {
        // 测试进程没有注入导出字体，draw_text 会安全地什么都不画；
        // 这里只钉住「不 panic、尺寸不变」。文字落点由 overlay_origin 的几何测试覆盖。
        let base = RgbaImage::from_pixel(240, 120, Rgba([0, 0, 0, 255]));
        let out = apply(&base, &settings(), None);
        assert_eq!(out.dimensions(), (240, 120));
    }

    #[test]
    fn image_watermark_is_scaled_and_placed() {
        let base = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        let mark = RgbaImage::from_pixel(10, 10, Rgba([255, 0, 0, 255]));
        let mut s = settings();
        s.text.clear();
        s.image_path = "logo.png".to_owned();
        s.margin = 5;
        s.position = WatermarkPosition::BottomRight;
        let out = apply(&base, &s, Some(&mark));
        assert_eq!(out.get_pixel(85, 85)[0], 255);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
    }

    #[test]
    fn positions_round_trip_through_stable_ids() {
        for p in WatermarkPosition::ALL {
            let json = serde_json::to_string(&p).unwrap();
            assert_eq!(json, format!("\"{}\"", p.id()));
            let back: WatermarkPosition = serde_json::from_str(&json).unwrap();
            assert_eq!(back, p);
        }
    }

    #[test]
    fn old_settings_get_defaults() {
        let s: WatermarkSettings = serde_json::from_str("{}").unwrap();
        assert!(!s.enabled);
        assert_eq!(s.position, WatermarkPosition::BottomRight);
        assert_eq!(s.opacity, 60);
    }
}
