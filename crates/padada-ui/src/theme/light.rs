//! 浅色皮肤（CapCap 轻量化主线）：雾白底 `#F7F8FA` + 纯白单层表面。
//!
//! 侧栏、顶栏与窗底同为 `#F7F8FA`；主内容是一整块 `#FFFFFF`。
//! 蓝色只用于侧栏选中胶囊、开态开关与主按钮。

use egui::Color32;

use super::Palette;

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Palette {
    pub fn light() -> Self {
        Self {
            // A. 基础表面层级
            bg_window: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            bg_titlebar: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            bg_sidebar: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            bg_content: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            // 单层表面：卡片与内容面同色。
            bg_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_card_hover: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            bg_input: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_select: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_popover: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_overlay_bar: rgba(0xFF, 0xFF, 0xFF, 0xF0),
            bg_scrim: rgba(15, 23, 42, 0x38),
            bg_subtle: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            nav_active_top: Color32::from_rgb(0x4B, 0x8C, 0xF5),
            nav_active_bottom: Color32::from_rgb(0x31, 0x72, 0xE8),
            nav_icon_chip: rgba(15, 23, 42, 10),
            nav_icon_chip_active: rgba(0xFF, 0xFF, 0xFF, 51),

            // B. 边框与分隔线（极淡 hairline）
            border_window: rgba(15, 23, 42, 23),
            border_panel: rgba(15, 23, 42, 15),
            border_card: rgba(15, 23, 42, 15),
            border_divider: rgba(15, 23, 42, 15),
            border_input: rgba(15, 23, 42, 31),
            border_popover: rgba(15, 23, 42, 26),
            border_focus: Color32::from_rgb(0x34, 0x78, 0xF6),

            // C. 文本与图标
            text_primary: Color32::from_rgb(0x18, 0x20, 0x2C),
            text_secondary: Color32::from_rgb(0x5E, 0x6A, 0x7D),
            text_muted: Color32::from_rgb(0x7C, 0x87, 0x98),
            text_disabled: Color32::from_rgb(0xA7, 0xB1, 0xC2),
            text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            // D. 交互控件与强调色
            accent: Color32::from_rgb(0x34, 0x78, 0xF6),
            accent_hover: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_active: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            accent_subtle: rgba(0x34, 0x78, 0xF6, 31),
            capture_accent: Color32::from_rgb(0x16, 0xA3, 0x4A),
            capture_tint: rgba(0x16, 0xA3, 0x4A, 31),
            control_bg: Color32::from_rgb(0xF2, 0xF4, 0xF8),
            control_hover: Color32::from_rgb(0xF4, 0xF6, 0xFA),
            control_active: Color32::from_rgb(0xDD, 0xE3, 0xEC),
            control_disabled: Color32::from_rgb(0xF4, 0xF6, 0xF9),
            tile_hover: rgba(15, 23, 42, 13),
            tile_active: rgba(15, 23, 42, 23),
            toggle_off: Color32::from_rgb(0xE2, 0xE7, 0xF0),
            toggle_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_track: Color32::from_rgb(0xE9, 0xEE, 0xF6),
            scroll_thumb: rgba(15, 23, 42, 41),
            scroll_thumb_hover: rgba(15, 23, 42, 82),

            // E. 语义状态色
            success_fg: Color32::from_rgb(0x15, 0x80, 0x3D),
            success_bg: Color32::from_rgb(0xEC, 0xFD, 0xF3),
            warning_fg: Color32::from_rgb(0xD9, 0x77, 0x06),
            warning_bg: Color32::from_rgb(0xFF, 0xFB, 0xEB),
            danger_fg: Color32::from_rgb(0xD9, 0x48, 0x48),
            danger_bg: Color32::from_rgb(0xFE, 0xF2, 0xF2),
            danger_solid: Color32::from_rgb(0xD0, 0x3A, 0x3F),
        }
    }
}
