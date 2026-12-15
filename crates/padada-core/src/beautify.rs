//! 美化：背景（纯色/渐变/壁纸）+ 内边距 + 圆角 + 投影 + 可选装饰。
//!
//! 纯像素变换，无 IO；壁纸由调用方加载后传入。导出与预览共用同一个 render。

use image::{imageops, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::window_effect::window_with_effect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeautifyBackground {
    Solid,
    Gradient,
    Wallpaper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallpaperFit {
    Cover,
    Contain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeautifyPreset {
    Paper,
    Midnight,
    Ocean,
    Sunset,
}

impl BeautifyPreset {
    pub const ALL: [Self; 4] = [Self::Paper, Self::Midnight, Self::Ocean, Self::Sunset];
    pub fn id(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Midnight => "midnight",
            Self::Ocean => "ocean",
            Self::Sunset => "sunset",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BeautifySettings {
    pub enabled: bool,
    pub background: BeautifyBackground,
    /// 纯色/渐变起点；页面上可直接改色。
    pub top_color: [u8; 3],
    pub bottom_color: [u8; 3],
    /// 四周留白（图片像素）。
    pub padding: u32,
    pub radius: u32,
    pub shadow: u32,
    pub shadow_offset: u32,
    pub shadow_strength: f32,
    pub title_bar: bool,
    pub dots: bool,
    pub wallpaper_path: String,
    pub wallpaper_fit: WallpaperFit,
    pub preset: BeautifyPreset,
}

impl Default for BeautifySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            background: BeautifyBackground::Gradient,
            top_color: [0xF7, 0xF8, 0xFB],
            bottom_color: [0xE7, 0xE9, 0xF0],
            padding: 32,
            radius: 18,
            shadow: 36,
            shadow_offset: 10,
            shadow_strength: 0.34,
            title_bar: false,
            dots: false,
            wallpaper_path: String::new(),
            wallpaper_fit: WallpaperFit::Cover,
            preset: BeautifyPreset::Paper,
        }
    }
}

impl BeautifySettings {
    pub fn clamped(mut self) -> Self {
        self.padding = self.padding.min(200);
        self.radius = self.radius.min(128);
        self.shadow = self.shadow.min(70);
        self.shadow_offset = self.shadow_offset.min(70);
        self.shadow_strength = self.shadow_strength.clamp(0.0, 1.0);
        self
    }

    pub fn apply_preset(&mut self, preset: BeautifyPreset) {
        self.preset = preset;
        match preset {
            BeautifyPreset::Paper => {
                self.background = BeautifyBackground::Gradient;
                self.top_color = [0xF7, 0xF8, 0xFB];
                self.bottom_color = [0xE7, 0xE9, 0xF0];
                self.padding = 32;
                self.shadow = 36;
                self.shadow_strength = 0.34;
            }
            BeautifyPreset::Midnight => {
                self.background = BeautifyBackground::Gradient;
                self.top_color = [0x1B, 0x1D, 0x22];
                self.bottom_color = [0x0D, 0x0F, 0x12];
                self.padding = 44;
                self.shadow = 52;
                self.shadow_strength = 0.65;
            }
            BeautifyPreset::Ocean => {
                self.background = BeautifyBackground::Gradient;
                self.top_color = [0x1D, 0x4E, 0xD8];
                self.bottom_color = [0x0F, 0x76, 0x6E];
                self.padding = 36;
                self.shadow = 42;
                self.shadow_strength = 0.45;
            }
            BeautifyPreset::Sunset => {
                self.background = BeautifyBackground::Gradient;
                self.top_color = [0xF9, 0x7B, 0x4A];
                self.bottom_color = [0xD9, 0x3B, 0x67];
                self.padding = 40;
                self.shadow = 46;
                self.shadow_strength = 0.5;
            }
        }
    }
}

/// 最终输出尺寸：与 [`render_at`]（scale = 1）产出的画布严格一致。
pub fn output_size(src: (u32, u32), settings: &BeautifySettings) -> (u32, u32) {
    let s = settings.clone().clamped();
    let shadow_pad = s.shadow.clamp(1, 70);
    let chrome = if s.title_bar { 28 } else { 0 };
    let border = s.padding + shadow_pad;
    (
        src.0.saturating_add(border.saturating_mul(2)),
        src.1
            .saturating_add(chrome)
            .saturating_add(border.saturating_mul(2)),
    )
}

/// 源截图左上角在最终输出中的偏移（输出像素）：左侧留白 = 内边距 + 投影留白，
/// 顶部还要再让出标题栏高度。
pub fn content_offset(settings: &BeautifySettings) -> (u32, u32) {
    let s = settings.clone().clamped();
    let shadow_pad = s.shadow.clamp(1, 70);
    let left = s.padding + shadow_pad;
    let top = left + if s.title_bar { 28 } else { 0 };
    (left, top)
}

/// 旧入口：默认样式（保留给已有调用/测试）。
pub fn beautify(src: &RgbaImage) -> RgbaImage {
    render(src, &BeautifySettings::default(), None)
}

/// 生成最终图。`wallpaper` 由调用方按 settings.wallpaper_path 加载。
pub fn render(
    src: &RgbaImage,
    settings: &BeautifySettings,
    wallpaper: Option<&RgbaImage>,
) -> RgbaImage {
    render_at(src, settings, wallpaper, 1.0)
}

/// 按 scale 同比缩放 padding/圆角/投影/标题栏，用于面板缩略预览。
pub fn render_at(
    src: &RgbaImage,
    settings: &BeautifySettings,
    wallpaper: Option<&RgbaImage>,
    scale: f32,
) -> RgbaImage {
    let s = settings.clone().clamped();
    let scale = scale.max(0.05);
    let padding = (s.padding as f32 * scale).round().max(0.0) as u32;
    let shadow_pad = (s.shadow as f32 * scale).round().max(1.0) as u32;
    let radius = s.radius as f32 * scale;
    let offset = s.shadow_offset as f32 * scale;
    let chrome = if s.title_bar {
        (28.0 * scale).round().max(1.0) as u32
    } else {
        0
    };
    let (sw, sh) = src.dimensions();
    let mut windowed = RgbaImage::new(sw, sh + chrome);
    for y in 0..sh {
        for x in 0..sw {
            windowed.put_pixel(x, y + chrome, *src.get_pixel(x, y));
        }
    }
    if chrome > 0 {
        paint_title_bar(&mut windowed, &s, chrome, scale);
    }
    let framed = window_with_effect(
        &windowed,
        shadow_pad,
        radius,
        offset,
        s.shadow_strength,
    );
    let out_w = framed.width() + padding * 2;
    let out_h = framed.height() + padding * 2;
    let mut out = RgbaImage::new(out_w, out_h);
    paint_background(&mut out, &s, wallpaper);
    let ox = padding as i64;
    let oy = padding as i64;
    for y in 0..framed.height() {
        for x in 0..framed.width() {
            let p = framed.get_pixel(x, y);
            if p[3] == 0 {
                continue;
            }
            let dx = (x as i64 + ox).clamp(0, out_w as i64 - 1) as u32;
            let dy = (y as i64 + oy).clamp(0, out_h as i64 - 1) as u32;
            let bg = out.get_pixel(dx, dy);
            let (r, g, b, a) = over([p[0], p[1], p[2], p[3]], [bg[0], bg[1], bg[2], bg[3]]);
            out.put_pixel(dx, dy, Rgba([r, g, b, a]));
        }
    }
    out
}

fn paint_background(out: &mut RgbaImage, s: &BeautifySettings, wallpaper: Option<&RgbaImage>) {
    let (w, h) = out.dimensions();
    match s.background {
        BeautifyBackground::Wallpaper => {
            // contain 时先把背景铺满，避免壁纸外出现透明黑边。
            paint_solid_like(out, s);
            if let Some(wall) = wallpaper {
                paint_wallpaper(out, wall, s.wallpaper_fit);
            }
        }
        BeautifyBackground::Solid => {
            let c = s.top_color;
            for p in out.pixels_mut() {
                *p = Rgba([c[0], c[1], c[2], 255]);
            }
        }
        BeautifyBackground::Gradient => {
            for y in 0..h {
                let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
                let c = [
                    lerp(s.top_color[0], s.bottom_color[0], t),
                    lerp(s.top_color[1], s.bottom_color[1], t),
                    lerp(s.top_color[2], s.bottom_color[2], t),
                ];
                for x in 0..w {
                    out.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
                }
            }
        }
    }
}

fn paint_solid_like(out: &mut RgbaImage, s: &BeautifySettings) {
    let c = s.top_color;
    for p in out.pixels_mut() {
        *p = Rgba([c[0], c[1], c[2], 255]);
    }
}

fn paint_wallpaper(out: &mut RgbaImage, wall: &RgbaImage, fit: WallpaperFit) {
    let (w, h) = out.dimensions();
    let (ww, wh) = wall.dimensions();
    if ww == 0 || wh == 0 {
        return;
    }
    match fit {
        WallpaperFit::Contain => {
            let scale = (w as f32 / ww as f32).min(h as f32 / wh as f32);
            let dw = (ww as f32 * scale).round().max(1.0) as u32;
            let dh = (wh as f32 * scale).round().max(1.0) as u32;
            let scaled = imageops::resize(wall, dw, dh, imageops::FilterType::Triangle);
            let ox = (w.saturating_sub(dw)) / 2;
            let oy = (h.saturating_sub(dh)) / 2;
            for y in 0..dh {
                for x in 0..dw {
                    let p = scaled.get_pixel(x, y);
                    let dx = ox + x;
                    let dy = oy + y;
                    if dx < w && dy < h {
                        let bg = out.get_pixel(dx, dy);
                        let (r, g, b, a) = over(
                            [p[0], p[1], p[2], p[3]],
                            [bg[0], bg[1], bg[2], bg[3]],
                        );
                        out.put_pixel(dx, dy, Rgba([r, g, b, a]));
                    }
                }
            }
        }
        WallpaperFit::Cover => {
            let scale = (w as f32 / ww as f32).max(h as f32 / wh as f32);
            let dw = (ww as f32 * scale).round().max(1.0) as u32;
            let dh = (wh as f32 * scale).round().max(1.0) as u32;
            let scaled = imageops::resize(wall, dw, dh, imageops::FilterType::Triangle);
            let ox = (dw.saturating_sub(w)) / 2;
            let oy = (dh.saturating_sub(h)) / 2;
            for y in 0..h {
                for x in 0..w {
                    let p = scaled.get_pixel((ox + x).min(dw - 1), (oy + y).min(dh - 1));
                    let bg = out.get_pixel(x, y);
                    let (r, g, b, a) = over(
                        [p[0], p[1], p[2], p[3]],
                        [bg[0], bg[1], bg[2], bg[3]],
                    );
                    out.put_pixel(x, y, Rgba([r, g, b, a]));
                }
            }
        }
    }
}

fn paint_title_bar(out: &mut RgbaImage, s: &BeautifySettings, chrome: u32, scale: f32) {
    let (w, _h) = out.dimensions();
    let base = bar_color(s);
    for y in 0..chrome {
        for x in 0..w {
            out.put_pixel(x, y, Rgba([base[0], base[1], base[2], 255]));
        }
    }
    // 1px 底边线
    let line = if dark_background(s) { [255, 255, 255, 40] } else { [0, 0, 0, 28] };
    for x in 0..w {
        let p = out.get_pixel(x, chrome.saturating_sub(1));
        let (r, g, b, a) = over([line[0], line[1], line[2], line[3]], [p[0], p[1], p[2], p[3]]);
        out.put_pixel(x, chrome.saturating_sub(1), Rgba([r, g, b, a]));
    }
    if s.dots {
        let r = (5.0 * scale).round().max(1.0) as i32;
        let cy = (chrome / 2) as i32;
        let x0 = (12.0 * scale).round().max(6.0) as i32;
        for (i, color) in [[0xFF, 0x5F, 0x57], [0xFF, 0xBD, 0x2E], [0x28, 0xC8, 0x40]]
            .into_iter()
            .enumerate()
        {
            draw_dot(out, x0 + i as i32 * (r * 2 + 4), cy, r, color);
        }
    }
}

fn bar_color(s: &BeautifySettings) -> [u8; 3] {
    let base = if s.background == BeautifyBackground::Wallpaper {
        s.top_color
    } else {
        s.top_color
    };
    if dark_background(s) {
        [
            base[0].saturating_add(18),
            base[1].saturating_add(18),
            base[2].saturating_add(18),
        ]
    } else {
        [
            base[0].saturating_sub(6),
            base[1].saturating_sub(6),
            base[2].saturating_sub(6),
        ]
    }
}

fn dark_background(s: &BeautifySettings) -> bool {
    let l = s.top_color[0] as u32 + s.top_color[1] as u32 + s.top_color[2] as u32;
    l < 3 * 128
}

/// 抗锯齿圆点：边缘按覆盖率混合。
fn draw_dot(out: &mut RgbaImage, cx: i32, cy: i32, r: i32, c: [u8; 3]) {
    let (w, h) = out.dimensions();
    for y in (cy - r - 1)..=(cy + r + 1) {
        for x in (cx - r - 1)..=(cx + r + 1) {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            let dx = x as f32 - cx as f32;
            let dy = y as f32 - cy as f32;
            let cover = (r as f32 + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let p = out.get_pixel(x as u32, y as u32);
            let (rr, gg, bb, aa) = over(
                [c[0], c[1], c[2], (cover * 255.0) as u8],
                [p[0], p[1], p[2], p[3]],
            );
            out.put_pixel(x as u32, y as u32, Rgba([rr, gg, bb, aa]));
        }
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)) as u8
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn output_size_and_content_offset_match_rendered_image() {
        let src = RgbaImage::from_pixel(120, 80, Rgba([12, 34, 56, 255]));
        for preset in BeautifyPreset::ALL {
            for title_bar in [false, true] {
                let mut s = BeautifySettings::default();
                s.apply_preset(preset);
                s.title_bar = title_bar;
                s.background = BeautifyBackground::Solid;
                s.top_color = [200, 100, 50];
                let out = render(&src, &s, None);
                assert_eq!(out.dimensions(), output_size((120, 80), &s));
                let (ox, oy) = content_offset(&s);
                assert_eq!(out.get_pixel(ox + 20, oy + 10).0, [12, 34, 56, 255]);
                assert!(ox > 0 && oy >= ox);
            }
        }
    }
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

    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba(c))
    }

    #[test]
    fn output_dimensions_include_padding_and_shadow() {
        let src = solid(200, 100, [10, 20, 30, 255]);
        let mut s = BeautifySettings {
            enabled: true,
            background: BeautifyBackground::Solid,
            padding: 20,
            shadow: 10,
            title_bar: false,
            dots: false,
            ..BeautifySettings::default()
        };
        let out = render(&src, &s, None);
        assert_eq!(out.width(), 200 + 20 + 20 * 2);
        assert_eq!(out.height(), 100 + 20 + 20 * 2);
        let corner = out.get_pixel(0, 0);
        assert_eq!(corner[3], 255, "背景必须不透明");
        s.title_bar = true;
        let out2 = render(&src, &s, None);
        assert_eq!(out2.height(), out.height() + 28);
    }

    #[test]
    fn center_keeps_source_and_gradient_covers() {
        let src = solid(120, 80, [12, 34, 56, 255]);
        let mut s = BeautifySettings::default();
        s.enabled = true;
        s.shadow = 8;
        s.padding = 12;
        let out = render(&src, &s, None);
        let c = out.get_pixel(out.width() / 2, out.height() / 2);
        assert!(c[0].abs_diff(12) <= 3 && c[1].abs_diff(34) <= 3);
        assert_eq!(out.get_pixel(0, 0)[3], 255);
    }

    #[test]
    fn wallpaper_cover_fills_output() {
        let src = solid(50, 30, [1, 2, 3, 255]);
        let wall = solid(20, 40, [200, 30, 10, 255]);
        let s = BeautifySettings {
            enabled: true,
            background: BeautifyBackground::Wallpaper,
            wallpaper_fit: WallpaperFit::Cover,
            padding: 8,
            shadow: 2,
            ..BeautifySettings::default()
        };
        let out = render(&src, &s, Some(&wall));
        let p = out.get_pixel(0, 0);
        assert_eq!([p[0], p[1], p[2]], [200, 30, 10]);
    }

    #[test]
    fn wallpaper_contain_keeps_opaque_base_at_corners() {
        let src = solid(50, 30, [1, 2, 3, 255]);
        let wall = solid(20, 40, [200, 30, 10, 255]);
        let s = BeautifySettings {
            enabled: true,
            background: BeautifyBackground::Wallpaper,
            wallpaper_fit: WallpaperFit::Contain,
            top_color: [9, 19, 29],
            padding: 8,
            shadow: 2,
            ..BeautifySettings::default()
        };
        let out = render(&src, &s, Some(&wall));
        for (x, y) in [(0, 0), (out.width() - 1, 0), (0, out.height() - 1)] {
            assert_eq!(out.get_pixel(x, y)[3], 255, "corner alpha at {x},{y}");
        }
        let p = out.get_pixel(0, 0);
        assert_eq!([p[0], p[1], p[2]], [9, 19, 29]);
    }

    #[test]
    fn transparent_wallpaper_still_has_opaque_background() {
        let src = solid(30, 20, [1, 2, 3, 255]);
        let wall = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 0]));
        let s = BeautifySettings {
            enabled: true,
            background: BeautifyBackground::Wallpaper,
            wallpaper_fit: WallpaperFit::Cover,
            padding: 6,
            shadow: 2,
            ..BeautifySettings::default()
        };
        let out = render(&src, &s, Some(&wall));
        assert_eq!(out.get_pixel(0, 0)[3], 255);
    }

    #[test]
    fn title_bar_uses_screenshot_width_before_shadow() {
        let src = solid(120, 80, [12, 34, 56, 255]);
        let s = BeautifySettings {
            enabled: true,
            title_bar: true,
            dots: true,
            padding: 10,
            shadow: 6,
            top_color: [30, 30, 30],
            ..BeautifySettings::default()
        };
        let out = render(&src, &s, None);
        // 标题栏与截图同宽后统一加 shadow：输出宽 = 源宽 + 2*shadow + 2*padding。
        assert_eq!(out.width(), 120 + 6 * 2 + 10 * 2);
        // 标题栏区域应被深色底覆盖，而不是透明。
        let p = out.get_pixel(10 + 6 + 2, 10 + 6 + 2);
        assert_eq!(p[3], 255);
        assert!(p[0] < 80);
    }

    #[test]
    fn presets_change_background_and_clamp() {
        let mut s = BeautifySettings::default();
        s.apply_preset(BeautifyPreset::Midnight);
        assert_eq!(s.top_color[0], 0x1B);
        s.padding = 9999;
        s.shadow_strength = 9.0;
        let s = s.clamped();
        assert_eq!(s.padding, 200);
        assert_eq!(s.shadow_strength, 1.0);
    }
}
