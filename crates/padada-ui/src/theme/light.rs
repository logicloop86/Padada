//! 浅色皮肤：同一套层级关系反过来（窗口最浅、卡片纯白、控件最深）。

use egui::Color32;

use super::Palette;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Palette {
    pub fn light() -> Self {
        Self {
            // A. 基础表面层级
            bg_window: Color32::from_rgb(0xF1, 0xF3, 0xF6),
            bg_titlebar: Color32::from_rgb(0xF1, 0xF3, 0xF6),
            bg_sidebar: Color32::from_rgb(0xE9, 0xEC, 0xF1),
            bg_content: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            bg_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_card_hover: Color32::from_rgb(0xF8, 0xF9, 0xFB),
            bg_input: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_popover: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_overlay_bar: rgba(0xFF, 0xFF, 0xFF, 0xF0),
            bg_scrim: rgba(0x00, 0x00, 0x00, 0x80),

            // B. 边框与分隔线
            border_window: rgba(0x00, 0x00, 0x00, 31),
            border_panel: rgba(0x00, 0x00, 0x00, 18),
            border_card: rgba(0x00, 0x00, 0x00, 20),
            border_divider: rgba(0x00, 0x00, 0x00, 18),
            border_input: rgba(0x00, 0x00, 0x00, 36),
            border_popover: rgba(0x00, 0x00, 0x00, 31),
            border_focus: Color32::from_rgb(0x25, 0x63, 0xEB),

            // C. 文本与图标
            text_primary: Color32::from_rgb(0x11, 0x18, 0x27),
            text_secondary: Color32::from_rgb(0x52, 0x5A, 0x69),
            text_muted: Color32::from_rgb(0x7C, 0x84, 0x94),
            text_disabled: Color32::from_rgb(0x9C, 0xA3, 0xAF),
            text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            // D. 交互控件与强调色
            accent: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            accent_active: Color32::from_rgb(0x1E, 0x40, 0xAF),
            accent_subtle: rgba(0x25, 0x63, 0xEB, 31),
            capture_accent: Color32::from_rgb(0x16, 0xA3, 0x4A),
            capture_tint: rgba(0x16, 0xA3, 0x4A, 31),
            control_bg: Color32::from_rgb(0xEE, 0xF0, 0xF4),
            control_hover: Color32::from_rgb(0xE3, 0xE6, 0xED),
            control_active: Color32::from_rgb(0xD7, 0xDB, 0xE4),
            control_disabled: Color32::from_rgb(0xF3, 0xF4, 0xF6),
            tile_hover: rgba(0x00, 0x00, 0x00, 13),
            tile_active: rgba(0x00, 0x00, 0x00, 23),
            toggle_off: Color32::from_rgb(0xC5, 0xCA, 0xD4),
            toggle_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_track: Color32::from_rgb(0xD5, 0xDA, 0xE3),
            scroll_thumb: rgba(0x00, 0x00, 0x00, 56),
            scroll_thumb_hover: rgba(0x00, 0x00, 0x00, 97),

            // E. 语义状态色
            success_fg: Color32::from_rgb(0x15, 0x80, 0x3D),
            success_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
            warning_fg: Color32::from_rgb(0xB4, 0x53, 0x09),
            warning_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            danger_fg: Color32::from_rgb(0xDC, 0x26, 0x26),
            danger_bg: Color32::from_rgb(0xFE, 0xE2, 0xE2),
            danger_solid: Color32::from_rgb(0xDC, 0x26, 0x26),
        }
    }
}
