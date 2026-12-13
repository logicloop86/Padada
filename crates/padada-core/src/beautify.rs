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
    let s = settings.clone().clamped();
    let shadow_pad = s.shadow;
    let framed = window_with_effect(
        src,
        shadow_pad,
        s.radius as f32,
        s.shadow_offset as f32,
        s.shadow_strength,
    );
    let chrome = if s.title_bar || s.dots { 28 } else { 0 };
    let out_w = framed.width() + s.padding * 2;
    let out_h = framed.height() + s.padding * 2 + chrome;
    let mut out = RgbaImage::new(out_w, out_h);
    paint_background(&mut out, &s, wallpaper);
    let ox = s.padding as i64;
    let oy = (s.padding + chrome) as i64;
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
    if s.title_bar || s.dots {
        paint_chrome(&mut out, &s, chrome, framed.width());
    }
    out
}

fn paint_background(out: &mut RgbaImage, s: &BeautifySettings, wallpaper: Option<&RgbaImage>) {
    let (w, h) = out.dimensions();
    match s.background {
        BeautifyBackground::Wallpaper => {
            if let Some(wall) = wallpaper {
                paint_wallpaper(out, wall, s.wallpaper_fit);
                return;
            }
            paint_solid_like(out, s);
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
                        out.put_pixel(dx, dy, *p);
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
                    out.put_pixel(x, y, *p);
                }
            }
        }
    }
}

fn paint_chrome(out: &mut RgbaImage, s: &BeautifySettings, chrome: u32, framed_w: u32) {
    let y0 = s.padding + chrome / 2;
    let x0 = s.padding + 16;
    if s.dots {
        for (i, color) in [[0xFF, 0x5F, 0x57], [0xFF, 0xBD, 0x2E], [0x28, 0xC8, 0x40]]
            .into_iter()
            .enumerate()
        {
            draw_dot(out, x0 + i as u32 * 14, y0, 5, color);
        }
    }
    if s.title_bar {
        let bar_w = framed_w.min(out.width().saturating_sub(s.padding * 2));
        let alpha = if dark_background(s) { 60 } else { 28 };
        for yy in s.padding..s.padding + chrome.saturating_sub(6) {
            for xx in s.padding..s.padding + bar_w {
                if xx < out.width() && yy < out.height() {
                    let p = out.get_pixel(xx, yy);
                    let (r, g, b, a) = over([255, 255, 255, alpha], [p[0], p[1], p[2], p[3]]);
                    out.put_pixel(xx, yy, Rgba([r, g, b, a]));
                }
            }
        }
    }
}

fn dark_background(s: &BeautifySettings) -> bool {
    let l = s.top_color[0] as u32 + s.top_color[1] as u32 + s.top_color[2] as u32;
    l < 3 * 128
}

fn draw_dot(out: &mut RgbaImage, cx: u32, cy: u32, r: u32, c: [u8; 3]) {
    let (w, h) = out.dimensions();
    for y in cy.saturating_sub(r)..=(cy + r).min(h.saturating_sub(1)) {
        for x in cx.saturating_sub(r)..=(cx + r).min(w.saturating_sub(1)) {
            let dx = x as i64 - cx as i64;
            let dy = y as i64 - cy as i64;
            if dx * dx + dy * dy <= (r * r) as i64 {
                let p = out.get_pixel(x, y);
                let (rr, gg, bb, aa) = over([c[0], c[1], c[2], 255], [p[0], p[1], p[2], p[3]]);
                out.put_pixel(x, y, Rgba([rr, gg, bb, aa]));
            }
        }
    }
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
