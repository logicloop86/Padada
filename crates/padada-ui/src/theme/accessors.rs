//! 由调色板派生的颜色：底衬预混、示例图配色与皮肤判断。
//!
//! 示例图（工具栏预览、历史页示意图）画的是"一张截图/一段软件界面"，
//! 不属于产品皮肤，颜色固定，深浅皮肤下保持同一张示意图。

use egui::Color32;

use super::*;

/// 预览示例图底部的浅色胶囊（示例图里的浅色窗口/Dock 状块）。
pub fn preview_mock_pill() -> Color32 {
    Color32::from_rgb(169, 190, 195)
}

/// 预览示例图底部右侧的淡色块。
pub fn preview_mock_block() -> Color32 {
    Color32::from_rgb(64, 110, 121)
}

/// 图标底衬（26×26 圆角方块）**叠在侧栏上之后的实际颜色**。
///
/// 需要它的地方是「挖空」图标：拿不到最终混合色就没法抠内部图形。
/// 统一在 theme 里做一次 alpha 预混，成为全项目唯一真源。
pub fn icon_chip_solid(selected: bool, hovered: bool) -> Color32 {
    let base = bg_sidebar();
    let over = if selected {
        accent_subtle()
    } else if hovered {
        tile_hover()
    } else {
        tile_hover()
    };
    blend_over(base, over)
}

/// 两色线性插值（t=0 取 a，t=1 取 b）。
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(f(ar, br), f(ag, bg), f(ab, bb), f(aa, ba))
}

/// `over` 按自身 alpha 叠到 `base` 上。
fn blend_over(base: Color32, over: Color32) -> Color32 {
    // Color32 内部是**预乘**存储，`over.r()` 拿到的已经是乘过 alpha 的值；
    // 必须走 `to_srgba_unmultiplied()`，否则会再乘一次 alpha。
    let [or_, og, ob, oa] = over.to_srgba_unmultiplied();
    let a = oa as f32 / 255.0;
    let f = |b: u8, o: u8| (b as f32 * (1.0 - a) + o as f32 * a).round() as u8;
    Color32::from_rgb(f(base.r(), or_), f(base.g(), og), f(base.b(), ob))
}

/// 选中态图标底衬渐变的上端。
pub fn icon_chip_top() -> Color32 {
    accent_subtle()
}

/// 选中态图标底衬渐变的下端。
pub fn icon_chip_bottom() -> Color32 {
    accent_subtle()
}

/// 当前是深色皮肤吗（以窗口底色的亮度判断，不额外维护一份状态）。
pub fn is_dark() -> bool {
    bg_window().r() < 128
}

// ---- 示例图配色（固定，不属于皮肤）----
pub fn preview_top() -> Color32 {
    Color32::from_rgb(0x35, 0x54, 0x7C)
}
pub fn preview_bottom() -> Color32 {
    Color32::from_rgb(0x37, 0x69, 0x71)
}
pub fn preview_bar() -> Color32 {
    Color32::from_rgb(0x20, 0x22, 0x23)
}
pub fn preview_bar_sep() -> Color32 {
    Color32::from_rgb(0x71, 0x72, 0x73)
}
pub fn history_screen() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x30, 0x33, 0x3B)
    } else {
        Color32::from_rgb(0xE8, 0xE9, 0xEE)
    }
}
pub fn history_panel() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x03, 0x03, 0x03)
    } else {
        Color32::from_rgb(0x0A, 0x0A, 0x0C)
    }
}
pub fn history_blue() -> Color32 {
    Color32::from_rgb(0x42, 0x91, 0xF8)
}
pub fn history_pill_dim() -> Color32 {
    Color32::from_rgb(0x2B, 0x2B, 0x2C)
}
pub fn history_pill_light() -> Color32 {
    Color32::from_rgb(0x52, 0x52, 0x53)
}
pub fn history_slot() -> Color32 {
    Color32::from_rgb(0x1C, 0x1C, 0x1D)
}

// ---- 截图页投影预览插图（固定浅色示例，不属于皮肤）----
pub fn capture_preview_top() -> Color32 {
    Color32::from_rgb(201, 209, 223)
}
pub fn capture_preview_bottom() -> Color32 {
    Color32::from_rgb(172, 179, 195)
}
pub fn capture_preview_window() -> Color32 {
    Color32::from_rgb(0xFF, 0xFF, 0xFF)
}
pub fn capture_preview_bar() -> Color32 {
    Color32::from_rgb(241, 241, 241)
}
pub fn capture_dot_close() -> Color32 {
    Color32::from_rgb(0xF0, 0x7E, 0x71)
}
pub fn capture_dot_min() -> Color32 {
    Color32::from_rgb(0xF8, 0xCA, 0x58)
}
pub fn capture_dot_zoom() -> Color32 {
    Color32::from_rgb(0x7C, 0xCD, 0x6F)
}

/// 截图页投影预览的柔和阴影层（固定黑色，alpha 由层数决定）。
pub fn capture_preview_shadow(alpha: u8) -> Color32 {
    shadow(alpha)
}

/// 浮层投影用的纯黑（alpha 由层级决定）。颜色只允许从 theme 出。
pub fn shadow(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0, 0, 0, alpha)
}
