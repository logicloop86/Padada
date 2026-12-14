//! 深色皮肤（默认）：CapCap 轻量化石墨阶梯 + 钴蓝强调。
//!
//! 关键口径：窗 / 顶栏 / 侧栏同为 `#181B20`，主内容单层表面 `#1D2026`；
//! 卡片与内容同色（不再"卡中卡"），只用 1px 极淡分隔线分组。

use egui::Color32;

use super::Palette;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            // A. 基础表面层级（CapCap 轻量化深色备用）
            bg_window: Color32::from_rgb(0x18, 0x1B, 0x20),
            bg_titlebar: Color32::from_rgb(0x18, 0x1B, 0x20),
            bg_sidebar: Color32::from_rgb(0x18, 0x1B, 0x20),
            bg_content: Color32::from_rgb(0x1D, 0x20, 0x26),
            // 单层表面：卡片与内容面同色，页面不再出现第二层底。
            bg_card: Color32::from_rgb(0x1D, 0x20, 0x26),
            bg_card_hover: Color32::from_rgb(0x23, 0x27, 0x30),
            bg_input: Color32::from_rgb(0x17, 0x1A, 0x20),
            bg_select: Color32::from_rgb(0x23, 0x27, 0x30),
            bg_popover: Color32::from_rgb(0x23, 0x27, 0x30),
            bg_overlay_bar: rgba(0x1E, 0x21, 0x28, 0xEB),
            bg_scrim: rgba(0x08, 0x0A, 0x0F, 0x7A),
            bg_subtle: Color32::from_rgb(0x23, 0x27, 0x30),
            nav_active_top: Color32::from_rgb(0x4B, 0x8C, 0xF5),
            nav_active_bottom: Color32::from_rgb(0x31, 0x72, 0xE8),
            nav_icon_chip: rgba(0xFF, 0xFF, 0xFF, 12),
            nav_icon_chip_active: rgba(0xFF, 0xFF, 0xFF, 51),

            // B. 边框与分隔线（极淡 hairline）
            border_window: rgba(0xFF, 0xFF, 0xFF, 23),
            border_panel: rgba(0xFF, 0xFF, 0xFF, 20),
            border_card: rgba(0xFF, 0xFF, 0xFF, 15),
            border_divider: rgba(0xFF, 0xFF, 0xFF, 15),
            border_input: rgba(0xFF, 0xFF, 0xFF, 28),
            border_popover: rgba(0xFF, 0xFF, 0xFF, 26),
            border_focus: Color32::from_rgb(0x4B, 0x8C, 0xF5),

            // C. 文本与图标
            text_primary: Color32::from_rgb(0xEC, 0xEF, 0xF5),
            text_secondary: Color32::from_rgb(0x8B, 0x95, 0xA8),
            text_muted: Color32::from_rgb(0x6C, 0x75, 0x87),
            text_disabled: Color32::from_rgb(0x51, 0x59, 0x6A),
            text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            // D. 交互控件与强调色
            accent: Color32::from_rgb(0x34, 0x78, 0xF6),
            accent_hover: Color32::from_rgb(0x4B, 0x8C, 0xF5),
            accent_active: Color32::from_rgb(0x28, 0x66, 0xD8),
            accent_subtle: rgba(0x34, 0x78, 0xF6, 46),
            capture_accent: Color32::from_rgb(0x22, 0xC5, 0x5E),
            capture_tint: rgba(0x22, 0xC5, 0x5E, 41),
            control_bg: rgba(0xFF, 0xFF, 0xFF, 13),
            control_hover: rgba(0xFF, 0xFF, 0xFF, 15),
            control_active: rgba(0xFF, 0xFF, 0xFF, 31),
            control_disabled: rgba(0xFF, 0xFF, 0xFF, 8),
            tile_hover: rgba(0xFF, 0xFF, 0xFF, 15),
            tile_active: rgba(0xFF, 0xFF, 0xFF, 31),
            toggle_off: Color32::from_rgb(0x36, 0x3B, 0x46),
            toggle_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_track: rgba(0xFF, 0xFF, 0xFF, 26),
            scroll_thumb: rgba(0xFF, 0xFF, 0xFF, 41),
            scroll_thumb_hover: rgba(0xFF, 0xFF, 0xFF, 82),

            // E. 语义状态色
            success_fg: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            success_bg: rgba(0x22, 0xC5, 0x5E, 36),
            warning_fg: Color32::from_rgb(0xFB, 0xBF, 0x24),
            warning_bg: rgba(0xF5, 0x9E, 0x0B, 36),
            danger_fg: Color32::from_rgb(0xF2, 0x74, 0x74),
            danger_bg: rgba(0xEF, 0x44, 0x44, 36),
            danger_solid: Color32::from_rgb(0xD0, 0x3A, 0x3F),
        }
    }
}
