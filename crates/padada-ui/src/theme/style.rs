//! 基础换算（圆角 / 颜色 / 描边）与全局 egui Style。

use egui::{Color32, CornerRadius, Stroke, TextStyle};

use super::{
    accent, accent_subtle, bg_input, bg_window, border_panel, control_active, control_bg,
    control_hover, font, is_dark, text_primary,
};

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

/// 全局样式：紧凑间距、中性控件；深浅两套皮肤都由 Token 驱动。
pub fn apply_style(ctx: &egui::Context) {
    let dark = is_dark();
    ctx.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    ctx.all_styles_mut(|style| {
        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = bg_window();
        // 默认 egui 浮层（tooltip / 原生 Window）统一轻表面；tooltip 走 8 圆角。
        visuals.window_fill = super::bg_popover();
        visuals.window_stroke = stroke(super::border_popover());
        visuals.extreme_bg_color = bg_input();
        visuals.override_text_color = Some(text_primary());
        visuals.widgets.noninteractive.bg_stroke = stroke(border_panel());
        visuals.widgets.inactive.bg_fill = control_bg();
        visuals.widgets.inactive.weak_bg_fill = control_bg();
        visuals.widgets.hovered.bg_fill = control_hover();
        visuals.widgets.hovered.weak_bg_fill = control_hover();
        visuals.widgets.active.bg_fill = control_active();
        visuals.selection.bg_fill = accent_subtle();
        visuals.selection.stroke = Stroke::new(1.0, accent());
        visuals.window_corner_radius = cr(8);
        visuals.menu_corner_radius = cr(12);
        // CapCap 轻量化：控件统一 8 圆角（输入/下拉/按钮），菜单 10–12。
        visuals.widgets.inactive.corner_radius = cr(8);
        visuals.widgets.hovered.corner_radius = cr(8);
        visuals.widgets.active.corner_radius = cr(8);
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        // 悬停提示（Tooltip）：egui 默认要求指针「完全静止」0.5s 才弹。
        // 真鼠标/触控板持续有 1px 级抖动，`is_still()` 永远为 false，
        // 结果是提示一次都不出现。关掉「必须静止」，延迟压到 0.35s。
        style.interaction.show_tooltips_only_when_still = false;
        style.interaction.tooltip_delay = 0.35;
        style.spacing.tooltip_width = 260.0;
        style.spacing.menu_margin = egui::Margin::symmetric(10, 6);
        // 滚动条：egui 自带滚动条一律隐藏，滚动条由 `widgets::paint_scrollbar` 统一画。
        style.text_styles.insert(TextStyle::Body, font(super::size::BODY));
        style.text_styles.insert(TextStyle::Button, font(super::size::BODY));
        style.text_styles.insert(TextStyle::Small, font(super::size::CAPTION));
        style.text_styles.insert(TextStyle::Heading, font(super::size::SECTION));
    });
}
