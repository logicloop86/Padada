//! 由调色板派生的颜色：底衬预混、渐变中间色、系统装饰色。

use egui::Color32;

use super::*;

/// 卡片渐变的中间色（`egui::Frame` 只能纯色填充时用它，误差最小）。
pub fn card_bg_mid() -> Color32 {
    let (a, b) = (palette().card_bg, palette().card_bg_end);
    let f = |x: u8, y: u8| ((x as u16 + y as u16) / 2) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
/// 预览示例图底部的浅色胶囊（实测 (169,190,195)）。这不是控件，是示例图里的
/// 一个浅色窗口/Dock 状块；用户圈的就是这一块，缺了它预览底部会显得空。
pub fn preview_mock_pill() -> Color32 {
    Color32::from_rgb(169, 190, 195)
}

/// 预览示例图底部右侧的淡色块（实测 (64,110,121)，约等于 8% 白叠在蓝色底上）。
pub fn preview_mock_block() -> Color32 {
    Color32::from_rgb(64, 110, 121)
}

/// 设置窗左上角的「关闭」红点。真机实测 (236,103,101)：不是 macOS 标准的
/// #FF5F57 —— AppKit 在窗口失焦时会压低一档饱和度。这里照抄实测值。
pub fn traffic_close() -> Color32 {
    Color32::from_rgb(236, 103, 101)
}

/// 另外两个点（最小化/缩放）在 padada 的设置窗里是**禁用灰**：它的 NSPanel
/// 不带 miniaturizable/resizable，AppKit 就把这两个画成灰点。实测 (70,78,91)。
pub fn traffic_idle() -> Color32 {
    Color32::from_rgb(70, 78, 91)
}

/// 弹出菜单里当前选中行的底色（真机实测 #558ADF）。
pub fn menu_selected() -> Color32 {
    Color32::from_rgb(85, 138, 223)
}

/// 输入框底色。真机实测就是中性灰 (36,36,36)：比卡底更暗，且不带卡底的蓝调。
pub fn field_bg() -> Color32 {
    Color32::from_rgb(36, 36, 36)
}
/// 图标底衬（26×26 圆角方块）**叠在侧栏上之后的实际颜色**。
///
/// 为什么需要它：底衬是半透明白，画在侧栏底色上；有些图标要用"挖空"的方式
/// 抠出内部图形（例：图床的云里那个向上箭头），拿不到最终混合色就只能用
/// 近似值糊，换肤后会露馅。这里统一做一次 alpha 预混，成为全项目唯一真源。
pub fn icon_chip_solid(selected: bool, hovered: bool) -> Color32 {
    if selected {
        // 选中态底衬是**垂直渐变**（真机实测：上 (124,155,226) → 下 (84,124,218)），
        // 单色近似取中间值，只给需要"挖空"的图标当背景用。
        return Color32::from_rgb(0x68, 0x8C, 0xDE);
    }
    // 侧栏现在是渐变：预混用一个代表色（上下端中值），保证"挖空"图标不会跳色。
    let base = mix(panel_side_top(), panel_side_bottom(), 0.5);
    let over = if hovered {
        tile_hover()
    } else {
        icon_chip()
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
    // 必须走 `to_srgba_unmultiplied()`，否则会再乘一次 alpha —— 白 0x38 直接变黑，
    // 表现为"选中项的胶囊底漆黑"。这个坑踩过一次，别改回去。
    let [or_, og, ob, oa] = over.to_srgba_unmultiplied();
    let a = oa as f32 / 255.0;
    let f = |b: u8, o: u8| (b as f32 * (1.0 - a) + o as f32 * a).round() as u8;
    Color32::from_rgb(f(base.r(), or_), f(base.g(), og), f(base.b(), ob))
}

/// 选中态图标底衬渐变的上端（真机实测）。
pub fn icon_chip_top() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x7C, 0x9B, 0xE2)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

/// 选中态图标底衬渐变的下端（真机实测）。
pub fn icon_chip_bottom() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x6C, 0x8A, 0xD8)
    } else {
        Color32::from_rgb(0xE6, 0xEA, 0xF4)
    }
}

/// 当前是深色皮肤吗（以面板底色的亮度判断，不额外维护一份状态）。
pub fn is_dark() -> bool {
    palette().panel.r() < 128
}
