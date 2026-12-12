//! 深色皮肤（默认）：低饱和冷中性石墨阶梯 + 科技蓝 + 翡翠绿选区。

use egui::Color32;

use super::Palette;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            // A. 基础表面层级：每一级亮度差约 +4~6%，层次分明不发脏。
            bg_window: Color32::from_rgb(0x18, 0x19, 0x1D),
            bg_titlebar: Color32::from_rgb(0x18, 0x19, 0x1D),
            bg_sidebar: Color32::from_rgb(0x1D, 0x1F, 0x25),
            bg_content: Color32::from_rgb(0x22, 0x24, 0x2B),
            bg_card: Color32::from_rgb(0x2A, 0x2D, 0x36),
            bg_card_hover: Color32::from_rgb(0x31, 0x35, 0x40),
            bg_input: Color32::from_rgb(0x1B, 0x1D, 0x22),
            bg_popover: Color32::from_rgb(0x2E, 0x31, 0x3B),
            bg_overlay_bar: rgba(0x1D, 0x1F, 0x24, 0xF0),
            bg_scrim: rgba(0x00, 0x00, 0x00, 0x8C),

            // B. 边框与分隔线
            border_window: rgba(0xFF, 0xFF, 0xFF, 26),
            border_panel: rgba(0xFF, 0xFF, 0xFF, 18),
            border_card: rgba(0xFF, 0xFF, 0xFF, 20),
            border_divider: rgba(0xFF, 0xFF, 0xFF, 18),
            border_input: rgba(0xFF, 0xFF, 0xFF, 31),
            border_popover: rgba(0xFF, 0xFF, 0xFF, 36),
            border_focus: Color32::from_rgb(0x3B, 0x82, 0xF6),

            // C. 文本与图标
            text_primary: Color32::from_rgb(0xF3, 0xF4, 0xF6),
            text_secondary: Color32::from_rgb(0x9C, 0xA3, 0xAF),
            text_muted: Color32::from_rgb(0x6E, 0x76, 0x85),
            text_disabled: Color32::from_rgb(0x5E, 0x64, 0x70),
            text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            // D. 交互控件与强调色
            accent: Color32::from_rgb(0x3B, 0x82, 0xF6),
            accent_hover: Color32::from_rgb(0x4F, 0x90, 0xF8),
            accent_active: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_subtle: rgba(0x3B, 0x82, 0xF6, 46),
            capture_accent: Color32::from_rgb(0x22, 0xC5, 0x5E),
            capture_tint: rgba(0x22, 0xC5, 0x5E, 31),
            control_bg: Color32::from_rgb(0x36, 0x3A, 0x46),
            control_hover: Color32::from_rgb(0x41, 0x46, 0x54),
            control_active: Color32::from_rgb(0x2F, 0x33, 0x3E),
            control_disabled: Color32::from_rgb(0x2E, 0x31, 0x3B),
            tile_hover: rgba(0xFF, 0xFF, 0xFF, 18),
            tile_active: rgba(0xFF, 0xFF, 0xFF, 33),
            toggle_off: Color32::from_rgb(0x45, 0x4A, 0x57),
            toggle_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_track: Color32::from_rgb(0x43, 0x48, 0x56),
            scroll_thumb: rgba(0xFF, 0xFF, 0xFF, 56),
            scroll_thumb_hover: rgba(0xFF, 0xFF, 0xFF, 102),

            // E. 语义状态色
            success_fg: Color32::from_rgb(0x4A, 0xDE, 0x80),
            success_bg: rgba(0x22, 0xC5, 0x5E, 41),
            warning_fg: Color32::from_rgb(0xFB, 0xBF, 0x24),
            warning_bg: rgba(0xF5, 0x9E, 0x0B, 41),
            danger_fg: Color32::from_rgb(0xF8, 0x71, 0x71),
            danger_bg: rgba(0xEF, 0x44, 0x44, 41),
            danger_solid: Color32::from_rgb(0xE5, 0x48, 0x4D),
        }
    }
}
