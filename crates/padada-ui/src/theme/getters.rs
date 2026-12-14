//! 调色板字段的取值函数：页面只用这些，禁止直接写色值。

use egui::Color32;

use super::palette;

// ===================== 46 个语义 Token =====================
//
// 页面里禁止出现 `Color32::from_rgb(...)`，一律走下面这些函数，
// 这样换肤才能一处生效。

macro_rules! color_getters {
    ($($name:ident),* $(,)?) => {
        $(
            pub fn $name() -> Color32 { palette().$name }
        )*

        /// 全部色值快照，供测试与换肤校验遍历。
        ///
        /// 必须由宏自动生成：手写一份清单迟早会漏掉新加的字段，
        /// 而漏掉的那个恰好就是出问题的那个。
        pub fn all_colors() -> Vec<(&'static str, Color32)> {
            vec![$((stringify!($name), palette().$name)),*]
        }
    };
}

color_getters!(
    bg_window, bg_titlebar, bg_sidebar, bg_content, bg_card, bg_card_hover, bg_input, bg_select,
    bg_popover, bg_overlay_bar, bg_scrim, bg_subtle,
    nav_active_top, nav_active_bottom, nav_icon_chip, nav_icon_chip_active,
    border_window, border_panel, border_card, border_divider, border_input, border_popover,
    border_focus,
    text_primary, text_secondary, text_muted, text_disabled, text_on_accent,
    accent, accent_hover, accent_active, accent_subtle, capture_accent, capture_tint,
    control_bg, control_hover, control_active, control_disabled,
    tile_hover, tile_active, toggle_off, toggle_knob, slider_track, scroll_thumb,
    scroll_thumb_hover,
    success_fg, success_bg, warning_fg, warning_bg, danger_fg, danger_bg, danger_solid,
);

// ===================== 兼容别名（旧组件仍在用）=====================
//
// Step 1 只换设计基石；控件库在 Step 2 升级。这些别名让旧页面先跑在
// 新 Token 上（不再是碎片色），Step 2 随组件改造逐个删除，禁止新增。

/// 旧名 `accent_dim` → 按下态强调色。
pub fn accent_dim() -> Color32 {
    accent_active()
}

/// 旧名 `danger` → 危险实色。
pub fn danger() -> Color32 {
    danger_solid()
}

pub fn window_bg() -> Color32 {
    bg_window()
}
pub fn titlebar_bg() -> Color32 {
    bg_titlebar()
}
pub fn titlebar_bg_right() -> Color32 {
    bg_titlebar()
}
pub fn panel() -> Color32 {
    bg_sidebar()
}
pub fn panel_side_top() -> Color32 {
    bg_sidebar()
}
pub fn panel_side_bottom() -> Color32 {
    bg_sidebar()
}
pub fn content_panel() -> Color32 {
    bg_content()
}
pub fn card_bg() -> Color32 {
    bg_card()
}
pub fn card_bg_end() -> Color32 {
    bg_card()
}
pub fn card_stroke() -> Color32 {
    border_card()
}
pub fn capsule_bg() -> Color32 {
    control_bg()
}
pub fn control_bg_hover() -> Color32 {
    control_hover()
}
pub fn control_bg_off() -> Color32 {
    control_disabled()
}
pub fn stroke_subtle() -> Color32 {
    border_panel()
}
pub fn row_sep() -> Color32 {
    border_divider()
}
pub fn nav_sep() -> Color32 {
    border_divider()
}
pub fn link_sep() -> Color32 {
    border_divider()
}
pub fn text() -> Color32 {
    text_primary()
}
pub fn text_dim() -> Color32 {
    text_secondary()
}
pub fn text_desc() -> Color32 {
    text_secondary()
}
pub fn text_off() -> Color32 {
    text_disabled()
}
pub fn text_off_dim() -> Color32 {
    text_disabled()
}
pub fn text_btn_off() -> Color32 {
    text_disabled()
}
pub fn select_blue() -> Color32 {
    accent()
}
pub fn switch_on() -> Color32 {
    accent()
}
pub fn nav_selected() -> Color32 {
    accent()
}
pub fn select_bg() -> Color32 {
    bg_select()
}
pub fn ocr_field_bg() -> Color32 {
    bg_input()
}
pub fn input_bg() -> Color32 {
    bg_input()
}
pub fn input_stroke() -> Color32 {
    border_input()
}
pub fn log_bg() -> Color32 {
    bg_input()
}
pub fn block_bg() -> Color32 {
    bg_card()
}
pub fn block_stroke() -> Color32 {
    border_card()
}
pub fn toolbar_bg() -> Color32 {
    bg_overlay_bar()
}
pub fn toolbar_border() -> Color32 {
    border_popover()
}
pub fn popup_bg() -> Color32 {
    bg_popover()
}
pub fn popup_hover() -> Color32 {
    tile_hover()
}
pub fn icon_chip() -> Color32 {
    tile_hover()
}
pub fn icon_chip_stroke() -> Color32 {
    border_panel()
}
pub fn icon_chip_on() -> Color32 {
    tile_active()
}
pub fn status_warn() -> Color32 {
    warning_fg()
}
pub fn status_warn_bg() -> Color32 {
    warning_bg()
}
pub fn badge_ok_bg() -> Color32 {
    success_bg()
}
pub fn badge_ok_fg() -> Color32 {
    success_fg()
}
pub fn badge_warn_bg() -> Color32 {
    warning_bg()
}
pub fn badge_warn_fg() -> Color32 {
    warning_fg()
}
pub fn badge_bg() -> Color32 {
    success_bg()
}
pub fn sel_hint() -> Color32 {
    capture_tint()
}
/// 滚动条轨道：规范没有单独 Token，按内容面混入 6% 前景色派生，
/// 深浅两套都只比内容面亮/暗一档，不会像 `bg_input` 那样在浅色下变成白条。
pub fn scroll_track() -> Color32 {
    super::mix(bg_content(), text_primary(), 0.06)
}
pub fn tool_tile_bg() -> Color32 {
    control_bg()
}
pub fn tool_tile_hover() -> Color32 {
    control_hover()
}
pub fn tool_tile_stroke() -> Color32 {
    border_card()
}
pub fn tool_icon() -> Color32 {
    text_primary()
}
pub fn tool_badge_bg() -> Color32 {
    bg_input()
}
pub fn tool_badge_text() -> Color32 {
    text_primary()
}
pub fn tool_slot_dash() -> Color32 {
    border_input()
}
pub fn tool_card_bg() -> Color32 {
    bg_card()
}
pub fn tool_rec_stroke() -> Color32 {
    success_fg()
}
pub fn tool_rec_badge() -> Color32 {
    success_bg()
}
pub fn slider_track_tick() -> Color32 {
    slider_track()
}
pub fn slider_track_dim() -> Color32 {
    slider_track()
}
pub fn slider_fill() -> Color32 {
    accent()
}
pub fn slider_fill_soft() -> Color32 {
    accent()
}
pub fn slider_knob() -> Color32 {
    toggle_knob()
}
pub fn slider_knob_dim() -> Color32 {
    toggle_knob()
}
pub fn slider_knob_dim2() -> Color32 {
    toggle_knob()
}
pub fn slider_tick() -> Color32 {
    text_muted()
}
pub fn traffic_close() -> Color32 {
    danger_solid()
}
pub fn traffic_idle() -> Color32 {
    text_disabled()
}
