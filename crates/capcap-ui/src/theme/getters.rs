//! 调色板字段的取值函数：页面只用这些，禁止直接写色值。

use egui::Color32;

use super::palette;

// ===================== 颜色取值（页面只用这些）=====================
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
    accent, accent_dim, danger, window_bg, titlebar_bg, titlebar_bg_right, panel, panel_side_top, panel_side_bottom,
    card_bg, card_bg_end, card_stroke, control_bg,
    control_bg_hover, control_disabled, control_bg_off, capsule_bg, title_pill_bg, row_sep, stroke_subtle,
    text, text_dim, text_off, text_off_dim, text_btn_off, select_blue, switch_on, toggle_off, toggle_knob, select_bg, toolbar_bg, toolbar_bg_solid, input_bg, input_stroke, status_warn, status_warn_bg, log_bg, text_desc,
    toolbar_border, tile_chip, tile_hover, tile_active, sel_hint, badge_bg,
    badge_ok_bg, badge_ok_fg, badge_warn_bg, badge_warn_fg, link_sep,
    icon_chip, icon_chip_stroke, icon_chip_on, app_icon_top, app_icon_bottom, app_icon_ink, nav_sep, nav_selected, content_panel, block_bg,
    scroll_thumb, scroll_track,
    tool_tile_bg, tool_tile_hover, tool_tile_stroke, tool_icon, tool_badge_bg, tool_badge_text,
    tool_slot_dash, tool_card_bg, preview_top, preview_bottom, preview_bar, preview_bar_sep, block_stroke,
    history_screen, history_panel, history_blue, history_pill_dim, history_pill_light, history_slot,
    slider_fill_soft,
    popup_bg, popup_hover, tool_rec_stroke, tool_rec_badge,
    slider_track_tick, slider_track, slider_fill, slider_knob, slider_knob_dim, slider_tick,
    slider_track_dim, slider_knob_dim2, ocr_field_bg,
);
