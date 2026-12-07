//! 基础换算（圆角 / 颜色 / 描边）与全局 egui Style。

use egui::{Color32, CornerRadius, Stroke, TextStyle};

use super::{accent, control_bg, font, panel, stroke_subtle};

pub fn cr(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

/// `[r,g,b,a]` → 颜色。标注颜色数组与界面颜色之间只允许走这一对函数。
pub fn to_color(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// 颜色 → `[r,g,b,a]`。
pub fn to_rgba(c: Color32) -> [u8; 4] {
    [c.r(), c.g(), c.b(), c.a()]
}

pub fn stroke(color: Color32) -> Stroke {
    Stroke::new(1.0, color)
}

/// 全局样式：暗色、紧凑间距、中性控件。
pub fn apply_style(ctx: &egui::Context) {
    // egui 0.32+ 起样式按主题分开存储，这里强制深色并同时改写两套样式，
    // 避免系统切到浅色时界面突然变白。
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = panel();
        style.visuals.window_fill = panel();
        style.visuals.extreme_bg_color = Color32::from_rgb(0x14, 0x14, 0x16);
        style.visuals.widgets.noninteractive.bg_stroke = stroke(stroke_subtle());
        style.visuals.widgets.inactive.bg_fill = control_bg();
        style.visuals.widgets.inactive.weak_bg_fill = control_bg();
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x30, 0x30, 0x34);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x30, 0x30, 0x34);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(0x3A, 0x3A, 0x3F);
        style.visuals.selection.bg_fill = accent().gamma_multiply(0.35);
        style.visuals.selection.stroke = Stroke::new(1.0, accent());
        style.visuals.window_corner_radius = cr(12);
        style.visuals.window_stroke = stroke(stroke_subtle());
        style.visuals.widgets.inactive.corner_radius = cr(6);
        style.visuals.widgets.hovered.corner_radius = cr(6);
        style.visuals.widgets.active.corner_radius = cr(8);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        // 悬停提示（Tooltip）：egui 默认要求指针「完全静止」0.5s 才弹。
        // 真鼠标/触控板持续有 1px 级抖动，`is_still()` 永远为 false，
        // 结果是提示一次都不出现（用 SetCursorPos 无抖动时却能弹出）。
        // 关掉「必须静止」，延迟压到 0.35s，与常见工具栏的手感一致。
        style.interaction.show_tooltips_only_when_still = false;
        style.interaction.tooltip_delay = 0.35;
        // 滚动条：原版是常显的实心细条（x 732..746，宽 14，浅灰），
        // 不是 egui 默认的"悬停才出现的浮条"。这条属全局 Style，页面不许各写一套。
        // egui 自带滚动条一律隐藏，滚动条由 `widgets::paint_scrollbar` 统一画。
        style.text_styles.insert(TextStyle::Body, font(13.0));
        style.text_styles.insert(TextStyle::Button, font(13.0));
        style.text_styles.insert(TextStyle::Small, font(11.0));
        style.text_styles.insert(TextStyle::Heading, font(18.0));
    });
}
