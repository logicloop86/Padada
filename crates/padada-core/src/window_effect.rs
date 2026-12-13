//! 窗口截图的圆角与投影。
//!
//! 点选窗口截图时，padada 会把窗口内容裁成圆角，并在透明画布上补一层
//! macOS 风格的向下投影。这里用有符号距离场（SDF）直接算：
//! - 圆角：按圆角矩形的 SDF 给源图 alpha 乘覆盖率；
//! - 投影：把同一形状向下偏移一点，按距离向外衰减 alpha。
//!
//! 纯像素运算，无平台调用，导出与预览共用同一份结果。

use image::{Rgba, RgbaImage};

/// 给窗口截图加圆角与投影，返回四周带透明留白的新图。
///
/// shadow_size 与设置页的「投影大小」同值（1..70）：越大扩散越远、越柔和。
pub fn window_with_shadow(src: &RgbaImage, shadow_size: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    let radius = ((sw.min(sh) as f32) * 0.02).clamp(8.0, 24.0);
    let pad = shadow_size.clamp(1, 70);
    window_with_effect(
        src,
        shadow_size,
        radius,
        (pad as f32 * 0.22).max(1.0),
        0.34,
    )
}

/// 可配置圆角/投影偏移/投影强度；投影模糊范围由 shadow_size 决定。
pub fn window_with_effect(
    src: &RgbaImage,
    shadow_size: u32,
    radius: f32,
    shadow_offset: f32,
    shadow_strength: f32,
) -> RgbaImage {
    let pad = shadow_size.clamp(1, 70);
    let (sw, sh) = src.dimensions();
    let w = sw + pad * 2;
    let h = sh + pad * 2;
    let mut out = RgbaImage::new(w, h);
    let radius = radius.clamp(0.0, sw.min(sh).min(pad * 2) as f32 / 2.0);
    let win = RectF {
        x: pad as f32,
        y: pad as f32,
        w: sw as f32,
        h: sh as f32,
    };
    let offset = shadow_offset.clamp(0.0, pad as f32);
    let strength = shadow_strength.clamp(0.0, 1.0);

    for y in 0..h {
        for x in 0..w {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // 投影：形状比窗口更靠下一点，向外按距离衰减。
            let shadow_rect = RectF {
                y: win.y + offset,
                ..win
            };
            let sd = rounded_rect_sdf(px, py, shadow_rect, radius);
            let shadow_a = if sd <= 0.0 {
                1.0
            } else if sd < pad as f32 {
                1.0 - sd / pad as f32
            } else {
                0.0
            };
            let shadow_a = (shadow_a.powf(1.7) * strength * 255.0) as u8;

            // 窗口内容：圆角外透明，边缘 1px 做抗锯齿。
            let inner = -rounded_rect_sdf(px, py, win, radius);
            let cover = inner.clamp(0.0, 1.0);
            let sx = (x as i32 - pad as i32).clamp(0, sw as i32 - 1) as u32;
            let sy = (y as i32 - pad as i32).clamp(0, sh as i32 - 1) as u32;
            let s = src.get_pixel(sx, sy);
            let src_a = (s[3] as f32 * cover) as u8;

            let (r, g, b, a) = over(
                [s[0], s[1], s[2], src_a],
                [0, 0, 0, shadow_a],
            );
            out.put_pixel(x, y, Rgba([r, g, b, a]));
        }
    }
    out
}

#[derive(Clone, Copy)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// 圆角矩形的有符号距离：外面为正、里面为负。
fn rounded_rect_sdf(px: f32, py: f32, r: RectF, radius: f32) -> f32 {
    let cx = r.x + r.w / 2.0;
    let cy = r.y + r.h / 2.0;
    let qx = (px - cx).abs() - (r.w / 2.0 - radius);
    let qy = (py - cy).abs() - (r.h / 2.0 - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

/// 源色覆盖在底色上（source-over），输入输出都是非预乘 RGBA。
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
    (mix(src[0], dst[0]), mix(src[1], dst[1]), mix(src[2], dst[2]), (a * 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba(c))
    }

    #[test]
    fn output_has_transparent_margin() {
        let src = solid(80, 60, [200, 100, 50, 255]);
        let out = window_with_shadow(&src, 10);
        assert_eq!(out.dimensions(), (100, 80));
        assert_eq!(out.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn center_keeps_color_and_corner_is_rounded() {
        let src = solid(80, 60, [200, 100, 50, 255]);
        let out = window_with_shadow(&src, 10);
        let c = out.get_pixel(50, 40);
        assert!(c[3] > 240, "center alpha {}", c[3]);
        // 圆角外（窗口左上角 10px 处）应该已经被切掉。
        let corner = out.get_pixel(11, 11);
        assert!(corner[3] < 220, "corner alpha {}", corner[3]);
    }

    #[test]
    fn shadow_is_darker_below_than_above() {
        let src = solid(80, 60, [255, 255, 255, 255]);
        let out = window_with_shadow(&src, 12);
        // 窗口中心 x，窗口下方留白处应有可见投影；上方同距离处应更淡。
        let below = out.get_pixel(50, 72)[3];
        let above = out.get_pixel(50, 7)[3];
        assert!(below > above, "below {below} above {above}");
    }
}
