//! 深色皮肤（默认）。

use egui::Color32;

impl super::Palette {

pub fn dark() -> Self {
        Self {
            accent: Color32::from_rgb(0x32, 0xD7, 0x4B),
            accent_dim: Color32::from_rgba_premultiplied(0x1B, 0x6B, 0x26, 0xFF),
            danger: Color32::from_rgb(0xFF, 0x45, 0x3A),

            // 真机窗口底（内容面板之外那圈）实测 (33,34,40)：中性偏暗，
            // 不是侧栏那种蓝调；早先用 (35,43,56) 会让窗口右侧/底部透出一条蓝边。
            window_bg: Color32::from_rgb(0x21, 0x22, 0x28),
            titlebar_bg: Color32::from_rgb(0x23, 0x2A, 0x37),
            titlebar_bg_right: Color32::from_rgb(0x1C, 0x22, 0x2E),
            panel: Color32::from_rgb(0x1F, 0x22, 0x29),
            // 实测（capcap 1.7.27 暗色）：左上 (41,56,78) → 右下 (35,49,69)，
            // 带蓝调的纵向渐变。写成单色会让整块侧栏"发灰"，与真机一眼可辨。
            panel_side_top: Color32::from_rgb(0x29, 0x38, 0x4E),
            panel_side_bottom: Color32::from_rgb(0x23, 0x31, 0x45),
            // 卡片只比内容面板亮 5 个点：原版是"面板里嵌卡片"，不是卡中卡。
            card_bg: Color32::from_rgb(0x34, 0x37, 0x40),
            card_bg_end: Color32::from_rgb(0x2E, 0x31, 0x37),
            card_stroke: Color32::from_rgb(0x3F, 0x40, 0x49),
            // 真机「录制」这类小按钮底色 (65,67,73)；原先 #3C414B 偏蓝偏暗。
            control_bg: Color32::from_rgb(0x41, 0x43, 0x4A),
            control_bg_hover: Color32::from_rgb(0x45, 0x4B, 0x57),
            control_disabled: Color32::from_rgb(0x4A, 0x4A, 0x4E),
            control_bg_off: Color32::from_rgb(0x37, 0x3A, 0x3F),
            capsule_bg: Color32::from_rgb(0x41, 0x43, 0x4A),
            title_pill_bg: Color32::from_rgb(0x2C, 0x2C, 0x30),
            row_sep: Color32::from_rgb(0x25, 0x28, 0x30),
            stroke_subtle: Color32::from_rgb(0x36, 0x3A, 0x43),

            // 真机正文峰值实测 243/243/244（图床标题、快捷键行标题同值），
            // 原先 #ECEDF1 只有 236，整页看着比真机"灰"一档。
            text: Color32::from_rgb(0xF2, 0xF2, 0xF3),
            text_dim: Color32::from_rgb(0xAA, 0xAB, 0xAE),
            text_off: Color32::from_rgb(0x85, 0x86, 0x8B),
            text_off_dim: Color32::from_rgb(0x69, 0x6B, 0x70),
            text_btn_off: Color32::from_rgb(0x4B, 0x4D, 0x52),
            select_blue: Color32::from_rgb(0x4A, 0x86, 0xF7),
            // 真机暗色实测（RT2 词典模式/Apple/DeepSeek 三处同色）：
            // 开启轨道 (57,123,245)、关闭轨道 (65,68,73)、滑块 (227,227,228)。
            // 原先写的是 #0A84FF，比真机亮一档、偏青，成片看着"晃眼"。
            // 真机实测：开关「开」态轨道是石墨灰 #4C4E53（不是系统蓝），
            // 蓝色只出现在侧栏选中项。五个页面逐页取样都没有一个蓝像素。
            switch_on: Color32::from_rgb(0x4C, 0x4E, 0x53),
            toggle_off: Color32::from_rgb(0x41, 0x44, 0x49),
            toggle_knob: Color32::from_rgb(0xE3, 0xE3, 0xE4),
            select_bg: Color32::from_rgb(65, 67, 74),
            ocr_field_bg: Color32::from_rgb(57, 60, 68),

            toolbar_bg: Color32::from_rgba_premultiplied(0x1A, 0x1A, 0x1C, 0xFA),
            toolbar_bg_solid: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            toolbar_border: Color32::from_rgba_premultiplied(0x3A, 0x3A, 0x3C, 0xCC),
            tile_chip: Color32::from_rgba_premultiplied(0x0A, 0x0A, 0x0A, 0x0A),
            // 侧栏 hover 高亮：真机实测（2026-12-05，鼠标悬停「快捷键」项，
            // 底 (39,56,76) → 悬停 (50,66,85)，三点反解 alpha≈0.050，即 13/255）。
            // **必须 unmultiplied**：写成 premultiplied(0xFF,0xFF,0xFF,0x1E) 时
            // 每通道都已"加满白"，渲染出来是一整块不透明白斑（踩过，见 tests）。
            // 悬停底衬用**淡蓝**而不是白色：侧栏底是蓝色渐变 (39,54,76)，
            // 叠 5% 纯白会把饱和度洗掉一层（实测变成 (50,64,85)），看着像
            // 贴了一块不协调的灰白纸；叠同色相的淡蓝 (0xA8,0xD0,0xFF,0x14)
            // 得到 (49,66,90)，提亮同样约 +11 但色相不变，才"和底色是一家"。
            tile_hover: Color32::from_rgba_unmultiplied(0xA8, 0xD0, 0xFF, 0x14),
            tile_active: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x14),

            // 注意：半透明白必须用 unmultiplied，写成 premultiplied(255,255,255,a)
            // 会被当成不透明白（rgb 已大于 alpha），底衬和分隔线会变成实心白块。
            icon_chip: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x0E),
            icon_chip_stroke: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x16),
            // 选中项底衬 = 胶囊底上叠 22% 白（实测 122,153,226 在 84,124,218 上）
            icon_chip_on: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x38),
            // 应用图标是品牌色，两套皮肤相同：实测品牌图上端 (245,109,5) → 下端 (174,49,1)。
            app_icon_top: Color32::from_rgb(245, 109, 5),
            app_icon_bottom: Color32::from_rgb(174, 49, 1),
            app_icon_ink: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            nav_sep: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x12),
            // 真机实测 2026-12-05：(143,169,230)；原来配成 #547CDA 深了一档，
            // 导致「选中项是个深蓝块」，和真机的亮蓝胶囊完全不是一个观感。
            // 真机实测胶囊底：纯色 (84,124,218)，选中项内部不再叠渐变
            nav_selected: Color32::from_rgb(0x54, 0x7C, 0xDA),
            // 真机右侧大面板底实测 (39,42,49)（面板内 y=300 多处取样一致）。
            content_panel: Color32::from_rgb(0x27, 0x2A, 0x31),
            block_bg: Color32::from_rgb(0x30, 0x33, 0x3A),
            input_bg: Color32::from_rgb(35, 34, 33),
            input_stroke: Color32::from_rgb(59, 62, 68),
            // 真机实测（R0 状态胶囊文字/圆点）：#F09748
            status_warn: Color32::from_rgb(0xF0, 0x97, 0x48),
            status_warn_bg: Color32::from_rgb(0x4C, 0x40, 0x3C),
            log_bg: Color32::from_rgb(36, 37, 42),
            text_desc: Color32::from_rgb(163, 165, 168),
            block_stroke: Color32::from_rgb(0x40, 0x43, 0x4B),
            scroll_thumb: Color32::from_rgb(0xA2, 0xA3, 0xA7),
            scroll_track: Color32::from_rgb(0x2F, 0x32, 0x39),

            sel_hint: Color32::from_rgba_unmultiplied(50, 215, 75, 26),
            badge_bg: Color32::from_rgb(0x0B, 0x2E, 0x12),
            badge_ok_bg: Color32::from_rgb(0x3C, 0x50, 0x45),
            badge_ok_fg: Color32::from_rgb(0x68, 0xCE, 0x67),
            link_sep: Color32::from_rgb(0x3D, 0x3F, 0x47),
            badge_warn_bg: Color32::from_rgb(0x55, 0x46, 0x3E),
            badge_warn_fg: Color32::from_rgb(0xF0, 0x97, 0x48),

            // 工具格：实测 7×7 中位数（格子 67,70,77 / 描边 77,80,86 / 角标 35,36,40）
            tool_tile_bg: Color32::from_rgb(0x42, 0x43, 0x4B),
            tool_tile_hover: Color32::from_rgb(0x4C, 0x50, 0x5A),
            tool_tile_stroke: Color32::from_rgb(0x4B, 0x4D, 0x54),
            tool_icon: Color32::from_rgb(0xDA, 0xD9, 0xDA),
            tool_badge_bg: Color32::from_rgb(0x23, 0x24, 0x28),
            tool_badge_text: Color32::from_rgb(0xF2, 0xF3, 0xF5),
            tool_slot_dash: Color32::from_rgb(0x48, 0x4B, 0x50),
            tool_card_bg: Color32::from_rgb(0x2F, 0x31, 0x37),
            // 预览渐变实测：顶 (53,84,124) → 底 (55,105,113)
            preview_top: Color32::from_rgb(0x35, 0x54, 0x7C),
            preview_bottom: Color32::from_rgb(0x37, 0x69, 0x71),
            preview_bar: Color32::from_rgb(0x20, 0x22, 0x23),
            tool_rec_stroke: Color32::from_rgb(0x60, 0xD1, 0x75),
            tool_rec_badge: Color32::from_rgb(0x4B, 0x6B, 0x56),
            // 真机上下文菜单实测：底 (41,42,47)，无描边无分隔线，文字近白
            popup_bg: Color32::from_rgb(0x22, 0x24, 0x28),
            popup_hover: Color32::from_rgb(0x35, 0x37, 0x3D),
            slider_track_tick: Color32::from_rgb(0x50, 0x51, 0x57),
            slider_track: Color32::from_rgb(0x44, 0x46, 0x4C),
            slider_fill: Color32::from_rgb(0x61, 0x63, 0x67),
            slider_knob: Color32::from_rgb(0xE0, 0xE1, 0xE2),
            slider_knob_dim: Color32::from_rgb(0xD3, 0xD3, 0xD2),
            slider_tick: Color32::from_rgb(0x64, 0x65, 0x6C),
            slider_track_dim: Color32::from_rgb(0x3C, 0x3E, 0x46),
            slider_knob_dim2: Color32::from_rgb(0x6D, 0x6D, 0x73),
            preview_bar_sep: Color32::from_rgb(0x71, 0x72, 0x73),
            history_screen: Color32::from_rgb(0x30, 0x33, 0x3B),
            history_panel: Color32::from_rgb(0x03, 0x03, 0x03),
            history_blue: Color32::from_rgb(0x42, 0x91, 0xF8),
            history_pill_dim: Color32::from_rgb(0x2B, 0x2B, 0x2C),
            history_pill_light: Color32::from_rgb(0x52, 0x52, 0x53),
            history_slot: Color32::from_rgb(0x1C, 0x1C, 0x1D),
            slider_fill_soft: Color32::from_rgb(0x3E, 0x5C, 0x84),
        }
    }
}
