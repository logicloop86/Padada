//! 视觉主题：颜色、圆角、字体、控件样式。
//!
//! 取色思路与 capcap 一致：近黑半透明工具栏 + 细描边 + 单色高亮（绿），
//! 强调色只出现在「当前工具」和「确认」两个地方，其余保持中性。

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

// ===================== 调色板（换肤的唯一入口）=====================
//
// 以前这些是 `pub const`，颜色散在常量里，换肤无从谈起，也容易在页面里
// 直接写死一个 `Color32::from_rgb`。现在统一收进 `Palette`：
//   页面 → `theme::card_bg()` 之类的取值函数 → 当前皮肤。
// 换肤只允许换 `Palette`，不允许在页面里改颜色。

/// 一套皮肤的全部颜色。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub accent: Color32,
    pub accent_dim: Color32,
    pub danger: Color32,

    pub window_bg: Color32,
    /// 自绘顶栏底色：比窗口底**暗**一档，真机靠这层压出"标题栏"的层次。
    /// 是**横向渐变**（左上 (35,42,55) → 右上 (28,34,46)），不是单色。
    pub titlebar_bg: Color32,
    pub titlebar_bg_right: Color32,
    pub panel: Color32,
    /// 侧栏面板的**纵向渐变**上端（真机是 vibrancy 材质，上亮下暗；单色一定不像）
    pub panel_side_top: Color32,
    pub panel_side_bottom: Color32,
    pub card_bg: Color32,
    /// 卡片底色的**右端**（真机卡片是横向渐变：左 #343740 → 右 #2E3137）
    pub card_bg_end: Color32,
    /// 卡片 1px 描边（比 stroke_subtle 亮，真机实测 (63,64,73)）
    pub card_stroke: Color32,
    pub control_bg: Color32,
    pub control_bg_hover: Color32,
    /// hover/按压时更亮的那一档（历史上被叫成 disabled，实际用法是"高亮"）
    pub control_disabled: Color32,
    /// **真·禁用**控件底：比 control_bg 暗一档（真机录制页「麦克风输入设备」
    /// 行实测 (55,58,63)，正常下拉是 (60,65,75)）。
    pub control_bg_off: Color32,
    pub capsule_bg: Color32,
    pub title_pill_bg: Color32,
    pub row_sep: Color32,
    pub stroke_subtle: Color32,

    pub text: Color32,
    pub text_dim: Color32,
    /// 禁用行的标题色（真机「麦克风输入设备」实测 (133,134,139)）
    pub text_off: Color32,
    /// 禁用行里控件上的文字色（真机「系统默认」实测 (105,107,112)）
    pub text_off_dim: Color32,
    /// 禁用按钮的字（比 text_off_dim 更暗一档：真机「设为默认」字峰值 78）
    pub text_btn_off: Color32,
    pub select_blue: Color32,
    pub switch_on: Color32,
    pub toggle_off: Color32,
    /// 开关把手（大号胶囊开关的滑块）：真机实测 (227,228,228)，不是纯白。
    pub toggle_knob: Color32,
    /// 下拉**按钮**常态底：真机实测 (65,67,74)，比普通控件底 (60,65,75) 亮一档。
    /// 注意别和 `popup_bg` 混：那个是弹出**菜单**的底 (#222428)。
    pub select_bg: Color32,
    /// 文字识别页整行下拉的底（浮在窗口底上，真机 (57,60,68)，比行内下拉暗一档）
    pub ocr_field_bg: Color32,

    pub toolbar_bg: Color32,
    pub toolbar_bg_solid: Color32,
    pub toolbar_border: Color32,
    pub tile_chip: Color32,
    pub tile_hover: Color32,
    pub tile_active: Color32,

    /// 侧栏导航图标底部那块正方形底衬（淡）
    pub icon_chip: Color32,
    /// 底衬的 1px 描边（比底色亮一点，缺了这块底衬会"糊在背景上"）
    pub icon_chip_stroke: Color32,
    /// 选中项图标底衬：不透明白，图标反色成深色
    pub icon_chip_on: Color32,
    /// 侧栏分组之间的 1px 分隔线
    pub nav_sep: Color32,
    /// 侧栏选中胶囊（比开关蓝更偏紫、更暗，实测 #5B82E8）
    pub nav_selected: Color32,
    /// 内容区的大面板（右侧那一整块圆角底，标题与卡片都在它里面）
    pub content_panel: Color32,
    /// 独立行块的底（快捷键页那种"每行一块"，比同卡内的卡片再亮一点）
    pub block_bg: Color32,
    /// 图床页输入框底（真机实测 (35,34,33)）
    pub input_bg: Color32,
    /// 图床页输入框描边（(59,62,68)）
    pub input_stroke: Color32,
    /// 图床页状态胶囊/日志文字（暗橙 (164,109,61)）
    pub status_warn: Color32,
    /// 状态胶囊底色（真机 R0 实测 #4C403C；不是简单的琥珀叠加，蓝色分量比卡底还低，直接写死）
    pub status_warn_bg: Color32,
    /// 图床页日志框底（(36,37,42)）
    pub log_bg: Color32,
    /// 说明文字（真机图床页 Markdown 行三行说明的灰 (163,165,168)）
    pub text_desc: Color32,
    /// 行块描边（实测 (64,67,75)；比 block_bg 亮一档，缺了它行块和面板糊在一起）
    pub block_stroke: Color32,
    /// 权限页「已授权」徽章：底色 / 文字色（真机实测 #3C5045 / #68CE67）
    pub badge_ok_bg: Color32,
    pub badge_ok_fg: Color32,
    /// 权限页导航行的通栏分隔线（真机实测 #3D3F47，比 row_sep 亮一档）
    pub link_sep: Color32,
    /// 权限页「未授权」徽章：底色 / 文字色（真机实测 #55463E / #F09748）
    pub badge_warn_bg: Color32,
    pub badge_warn_fg: Color32,
    /// 滚动条把手
    pub scroll_thumb: Color32,
    /// 滚动条轨道底（原版常显，比面板亮一点）
    pub scroll_track: Color32,

    /// 编辑器选区提示（半透明绿）
    pub sel_hint: Color32,
    /// 尺寸/标签底
    pub badge_bg: Color32,

    // ---- 工具栏设置页（工具格 / 角标 / 预览图）----
    /// 工具格底
    pub tool_tile_bg: Color32,
    /// 工具格悬停底
    pub tool_tile_hover: Color32,
    /// 工具格 1px 描边
    pub tool_tile_stroke: Color32,
    /// 格内图标
    pub tool_icon: Color32,
    /// 快捷键角标底（比格子暗很多，原版是黑 48%）
    pub tool_badge_bg: Color32,
    /// 快捷键角标文字
    pub tool_badge_text: Color32,
    /// 空槽位虚线
    pub tool_slot_dash: Color32,
    /// 工具栏页的卡片底（比通用页卡片略亮一档）
    pub tool_card_bg: Color32,
    /// 预览示意图背景渐变（上）
    pub preview_top: Color32,
    /// 预览示意图背景渐变（下）
    pub preview_bottom: Color32,
    /// 预览里的迷你工具条底
    pub preview_bar: Color32,
    /// 预览里的迷你工具条分隔线
    pub preview_bar_sep: Color32,
    /// 历史记录页示意图：外层"屏幕"底（真机 #30333B）
    pub history_screen: Color32,
    /// 历史记录页示意图：黑色面板（真机 #030303）
    pub history_panel: Color32,
    /// 历史记录页示意图：选中项蓝（真机 #4291F8）
    pub history_blue: Color32,
    /// 历史记录页示意图：暗药丸（真机 #2B2B2C）
    pub history_pill_dim: Color32,
    /// 历史记录页示意图：亮药丸（真机 #525253）
    pub history_pill_light: Color32,
    /// 历史记录页示意图：第二行药丸的暗槽（真机 #1C1C1D）
    pub history_slot: Color32,
    /// 带刻度的滑杆：已填充段（蓝 36% 压在轨道上，真机 #3E5C84）
    pub slider_fill_soft: Color32,

    /// 录制快捷键时格子外圈的 2px 描边（真机实测 (96,209,117)）
    pub tool_rec_stroke: Color32,
    /// 录制快捷键时角标底（真机实测 (75,107,86) = 绿压在深底上）
    pub tool_rec_badge: Color32,
    /// 右键上下文菜单底（实测真机 #292A2F，比卡片底更暗，是"浮起来的暗块"）
    pub popup_bg: Color32,
    /// 菜单项悬停底
    pub popup_hover: Color32,
    /// 滑杆：带刻度的那条（NSSlider）轨道色
    pub slider_track_tick: Color32,
    /// 滑杆：普通那条的轨道底（未填充部分）
    pub slider_track: Color32,
    /// 滑杆：已填充段（真机是**浅灰**，不是 accent 蓝）
    pub slider_fill: Color32,
    /// 滑杆：圆形把手（普通那条）
    pub slider_knob: Color32,
    /// 滑杆：竖胶囊把手（带刻度那条，比圆形略灰）
    pub slider_knob_dim: Color32,
    /// 滑杆刻度点
    pub slider_tick: Color32,
    /// 历史页「文本/文件数量」滑杆的暗轨（真机 60,62,70）
    pub slider_track_dim: Color32,
    /// 同一根滑杆的暗把手（真机 109,109,115）
    pub slider_knob_dim2: Color32,
}

impl Palette {
    /// 默认皮肤：近黑冷灰（对齐 capcap 观感）。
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

    /// 浅色皮肤：同一套层级关系反过来（窗口最浅、卡片更浅、控件最深）。
    pub fn light() -> Self {
        Self {
            accent: Color32::from_rgb(0x1F, 0xA8, 0x4B),
            accent_dim: Color32::from_rgba_premultiplied(0x14, 0x6B, 0x33, 0xFF),
            danger: Color32::from_rgb(0xD7, 0x00, 0x15),

            window_bg: Color32::from_rgb(0xEC, 0xED, 0xF0),
            titlebar_bg: Color32::from_rgb(0xE6, 0xE9, 0xEF),
            titlebar_bg_right: Color32::from_rgb(0xDC, 0xE0, 0xE8),
            panel: Color32::from_rgb(0xE4, 0xE6, 0xEA),
            panel_side_top: Color32::from_rgb(0xE4, 0xE8, 0xEF),
            panel_side_bottom: Color32::from_rgb(0xD7, 0xDC, 0xE6),
            card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_bg_end: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_stroke: Color32::from_rgb(0xDA, 0xDD, 0xE3),
            control_bg: Color32::from_rgb(0xF1, 0xF2, 0xF5),
            control_bg_hover: Color32::from_rgb(0xE6, 0xE8, 0xED),
            control_disabled: Color32::from_rgb(0xC7, 0xC9, 0xCE),
            control_bg_off: Color32::from_rgb(0xEC, 0xED, 0xF0),
            capsule_bg: Color32::from_rgb(0xF1, 0xF2, 0xF5),
            title_pill_bg: Color32::from_rgb(0xDD, 0xDF, 0xE4),
            row_sep: Color32::from_rgb(0xDE, 0xE0, 0xE6),
            stroke_subtle: Color32::from_rgb(0xC9, 0xCC, 0xD2),

            text: Color32::from_rgb(0x1B, 0x1D, 0x21),
            text_dim: Color32::from_rgb(0x6A, 0x6E, 0x77),
            text_off: Color32::from_rgb(0x8C, 0x8E, 0x94),
            text_off_dim: Color32::from_rgb(0xA8, 0xAA, 0xB0),
            text_btn_off: Color32::from_rgb(0x96, 0x97, 0x9C),
            select_blue: Color32::from_rgb(0x2F, 0x6F, 0xE8),
            switch_on: Color32::from_rgb(0x0A, 0x84, 0xFF),
            toggle_off: Color32::from_rgb(0xC4, 0xC7, 0xCD),
            toggle_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            select_bg: Color32::from_rgb(0xF2, 0xF3, 0xF5),
            ocr_field_bg: Color32::from_rgb(0xE9, 0xEA, 0xEE),

            toolbar_bg: Color32::from_rgba_premultiplied(0xF7, 0xF7, 0xF9, 0xFA),
            toolbar_bg_solid: Color32::from_rgb(0xF7, 0xF7, 0xF9),
            toolbar_border: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x33),
            tile_chip: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x0A),
            tile_hover: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x0D),
            tile_active: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x14),
            icon_chip: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x0A),
            icon_chip_stroke: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x18),
            icon_chip_on: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            nav_sep: Color32::from_rgba_premultiplied(0x00, 0x00, 0x00, 0x10),
            nav_selected: Color32::from_rgb(0x3D, 0x6B, 0xD8),
            content_panel: Color32::from_rgb(0xF3, 0xF4, 0xF7),
            block_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            input_stroke: Color32::from_rgb(0xD4, 0xD7, 0xDD),
            status_warn: Color32::from_rgb(0xB4, 0x6A, 0x22),
            status_warn_bg: Color32::from_rgb(0xFB, 0xEB, 0xDD),
            log_bg: Color32::from_rgb(0xF4, 0xF5, 0xF7),
            text_desc: Color32::from_rgb(0x6A, 0x6D, 0x73),
            block_stroke: Color32::from_rgb(0xE0, 0xE2, 0xE7),
            scroll_thumb: Color32::from_rgb(0x9A, 0x9C, 0xA2),
            scroll_track: Color32::from_rgb(0xE6, 0xE7, 0xEC),


            sel_hint: Color32::from_rgba_unmultiplied(31, 168, 75, 26),
            badge_bg: Color32::from_rgb(0xE2, 0xF4, 0xE6),
            badge_ok_bg: Color32::from_rgb(0xDF, 0xF3, 0xE3),
            badge_ok_fg: Color32::from_rgb(0x1F, 0x7A, 0x3A),
            link_sep: Color32::from_rgb(0xDE, 0xE0, 0xE6),
            badge_warn_bg: Color32::from_rgb(0xFB, 0xEB, 0xD8),
            badge_warn_fg: Color32::from_rgb(0xA5, 0x60, 0x1A),

            // 浅色皮肤：格子比卡片暗一档，角标仍保持深底白字（原版就是反色角标）
            tool_tile_bg: Color32::from_rgb(0xEF, 0xF1, 0xF5),
            tool_tile_hover: Color32::from_rgb(0xE4, 0xE7, 0xEE),
            tool_tile_stroke: Color32::from_rgb(0xDB, 0xDE, 0xE5),
            tool_icon: Color32::from_rgb(0x2A, 0x2C, 0x31),
            tool_badge_bg: Color32::from_rgb(0x23, 0x24, 0x28),
            tool_badge_text: Color32::from_rgb(0xF2, 0xF3, 0xF5),
            tool_slot_dash: Color32::from_rgb(0xC2, 0xC5, 0xCC),
            tool_card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            // 预览图是"一张截图"的示意，深浅皮肤都保持同样的湖蓝渐变
            preview_top: Color32::from_rgb(0x35, 0x54, 0x7C),
            preview_bottom: Color32::from_rgb(0x37, 0x69, 0x71),
            preview_bar: Color32::from_rgb(0x20, 0x22, 0x23),
            preview_bar_sep: Color32::from_rgb(0x71, 0x72, 0x73),
            tool_rec_stroke: Color32::from_rgb(0x1F, 0xA8, 0x44),
            tool_rec_badge: Color32::from_rgb(0xB9, 0xE3, 0xC3),
            popup_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            popup_hover: Color32::from_rgb(0xF1, 0xF2, 0xF4),
            slider_track_tick: Color32::from_rgb(0xD4, 0xD6, 0xDC),
            slider_track: Color32::from_rgb(0xD4, 0xD6, 0xDC),
            slider_fill: Color32::from_rgb(0x2E, 0x74, 0xE8),
            slider_knob: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_knob_dim: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            slider_tick: Color32::from_rgb(0xB4, 0xB6, 0xBD),
            slider_track_dim: Color32::from_rgb(0xC6, 0xC8, 0xCE),
            slider_knob_dim2: Color32::from_rgb(0x9A, 0x9C, 0xA2),
            history_screen: Color32::from_rgb(0xE8, 0xE9, 0xEE),
            history_panel: Color32::from_rgb(0x0A, 0x0A, 0x0C),
            history_blue: Color32::from_rgb(0x42, 0x91, 0xF8),
            history_pill_dim: Color32::from_rgb(0x2B, 0x2B, 0x2C),
            history_pill_light: Color32::from_rgb(0x52, 0x52, 0x53),
            history_slot: Color32::from_rgb(0x1C, 0x1C, 0x1D),
            slider_fill_soft: Color32::from_rgb(0xB9, 0xCF, 0xEA),
        }
    }
}

static CURRENT: std::sync::OnceLock<std::sync::RwLock<Palette>> = std::sync::OnceLock::new();

fn cell() -> &'static std::sync::RwLock<Palette> {
    CURRENT.get_or_init(|| std::sync::RwLock::new(Palette::dark()))
}

/// 当前皮肤。整份 copy，页面可以随便用，不存在借用冲突。
pub fn palette() -> Palette {
    *cell().read().unwrap()
}

/// 切皮肤。所有页面下一次重绘就跟着变，不需要重启。
pub fn set_palette(p: Palette) {
    *cell().write().unwrap() = p;
}

/// 按名字取内置皮肤。未知名字返回 `None`（调用方据此给出友好提示）。
pub fn builtin_palette(name: &str) -> Option<Palette> {
    match name {
        "dark" | "深色" => Some(Palette::dark()),
        "light" | "浅色" => Some(Palette::light()),
        _ => None,
    }
}

/// 调色板（工具默认色，与 capcap 的红/黄/绿/蓝/黑/白一致）。
pub const SWATCHES: [[u8; 4]; 8] = [
    [255, 59, 48, 255],
    [255, 149, 0, 255],
    [255, 214, 10, 255],
    [50, 215, 75, 255],
    [0, 122, 255, 255],
    [175, 82, 222, 255],
    [28, 28, 30, 255],
    [255, 255, 255, 255],
];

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

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// 标题字体。egui 自带字体集没有粗体字面，这里暂时同字号同字重；
/// 需要真 semibold 时按 `docs/FEATURES.md` 的「标题字重」条目补粗体字面。
// ---- 粗体字面 ----
/// 粗体字体族名。装不上粗体字面时为 `None`，`title_font` 自动退回常规字重。
const BOLD_FAMILY: &str = "ccwin-bold";
static HAS_BOLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// 标题字体（页面标题、版本号等）。
///
/// 不自己造粗体：真粗体字面由平台层给出（macOS 是冬青黑体 W6，
/// Windows 是微软雅黑 Bold）。拿不到就用常规字重，视觉略轻但不会错位。
pub fn title_font(size: f32) -> FontId {
    if *HAS_BOLD.get().unwrap_or(&false) {
        FontId::new(size, FontFamily::Name(BOLD_FAMILY.into()))
    } else {
        font(size)
    }
}

// ===================== 排版标度 =====================
//
// 字号不允许散落在页面里（之前 `font(14.0)` 出现 6 次、`font(13.0)` 7 次，
// 换皮肤时改不动、也不一致）。这里定义唯一一套字号，页面只用函数。

/// 字号标度
pub mod size {
    /// 页面标题（苹方 ink 高 19px，原版字形块 18~19px）
    pub const TITLE: f32 = 20.0;
    /// 区块标题 / 关于页版本号
    pub const SECTION: f32 = 18.0;
    /// 行主文字
    pub const BODY: f32 = 14.0;
    /// 控件文字（按钮、下拉、胶囊）
    pub const LABEL: f32 = 13.0;
    /// 次要说明
    pub const SMALL: f32 = 12.0;
    /// 行副标题
    pub const SUB: f32 = 11.5;
    /// 图床页多行说明（真机墨迹 11px、行距 14；用 SUB 的 11.5 会高出 3~4px）
    pub const NOTE: f32 = 10.8;
    /// 极小的角标
    pub const TINY: f32 = 10.5;
    /// 权限页导航行的标题（真机 ink 高 12、单字宽 12.75 → 12.5pt 粗体）
    pub const LINK: f32 = 12.5;
    /// 导航行的说明文字（真机单字宽 10.9 → 11pt；用 SUB 的 11.5 会宽出 6~7px）
    pub const LINK_SUB: f32 = 11.0;
}

/// 全局字形上移量（逻辑点，对所有字号等量）。
///
/// 苹方的行盒（ascender/descender）比冬青黑体高，同一行按行盒居中时，
/// 汉字 ink 会比原来低 3px——换字体后侧栏 8 行、快捷键 4 行锚点整体下移 3px
/// 就是这个原因。用 `FontTweak::y_offset` 在**字体层**一次性校正，
/// 页面层不用改任何一个坐标（改 60 处坐标那种返工永远做不干净）。
pub const TEXT_OPTICAL_DY: f32 = 3.0;

pub const TEXT_INK_DY: f32 = -3.0;

/// 标题字形的额外上沿修正：标题按 LEFT_TOP 对齐，苹方行盒顶部到 ink 还有 2px。
/// 这是**字体度量**，不是布局，所以留在 theme 而不是 layout。
pub const TITLE_INK_DY: f32 = -2.0;

pub fn text_title() -> FontId {
    title_font(size::TITLE)
}
pub fn text_section() -> FontId {
    title_font(size::SECTION)
}
/// 行主文字的"中黑"档：侧栏导航、设置行标题用它。
///
/// 原版这些文字是 medium 字重；egui 只有常规/粗体两档，取粗体字面但在
/// 14pt 下视觉刚好，和原版逐行对齐过。
pub fn text_body_medium() -> FontId {
    title_font(size::BODY)
}
pub fn text_link_medium() -> FontId {
    title_font(size::LINK)
}
/// 组标题专用：12.5pt **常规字重**（真机卡内组名比行标题细一档）。
pub fn text_link_regular() -> FontId {
    font(size::LINK)
}
/// 卡片渐变的中间色（`egui::Frame` 只能纯色填充时用它，误差最小）。
pub fn card_bg_mid() -> Color32 {
    let (a, b) = (palette().card_bg, palette().card_bg_end);
    let f = |x: u8, y: u8| ((x as u16 + y as u16) / 2) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn text_link_sub() -> FontId {
    font(size::LINK_SUB)
}
pub fn text_body() -> FontId {
    font(size::BODY)
}
/// 13pt 中黑：设置页**卡片内的小标题**（真机 13 semibold，14pt 会宽出 8px）。
pub fn text_label_medium() -> FontId {
    title_font(size::LABEL)
}
pub fn text_label() -> FontId {
    font(size::LABEL)
}
pub fn text_small() -> FontId {
    font(size::SMALL)
}
pub fn text_sub() -> FontId {
    font(size::SUB)
}
pub fn text_note() -> FontId {
    font(size::NOTE)
}
pub fn text_tiny() -> FontId {
    font(size::TINY)
}

/// 等宽字体（输入框模板、预览文件名都用它，真机是 monospacedSystemFont）。
pub fn text_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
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

/// 另外两个点（最小化/缩放）在 capcap 的设置窗里是**禁用灰**：它的 NSPanel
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

/// 工具格角标：8pt 等宽（原版 monospacedSystemFont 8 semibold）。
///
/// 必须用 Monospace 族：等宽才能让 `⌘Z`、`N/A` 这类短标签的字符间距稳定；
/// 中文（`双..`）靠 `install_fonts` 把苹方挂到 Monospace 族尾部兜底。
pub fn text_badge() -> FontId {
    FontId::new(8.0, FontFamily::Monospace)
}

/// 安装字体：CJK（否则中文是豆腐块）+ 符号字体（否则 ⌘⇧⌥⌃ 是豆腐块）。
///
/// 两个字体字节都由平台层提供，本函数不碰文件系统，也不判断操作系统。
pub fn install_fonts(
    ctx: &egui::Context,
    cjk: Option<(&'static [u8], u32)>,
    symbol: Option<(&'static [u8], u32)>,
    bold: Option<(&'static [u8], u32)>,
) {
    let mut fonts = egui::FontDefinitions::default();
    let mut order: Vec<String> = Vec::new();
    if std::env::var("CCWIN_DEBUG_FONTS").is_ok() {
        eprintln!(
            "[fonts] cjk={} symbol={} bold={}",
            cjk.map(|(b, i)| format!("{}B idx{i}", b.len())).unwrap_or_default(),
            symbol.map(|(b, i)| format!("{}B idx{i}", b.len())).unwrap_or_default(),
            bold.map(|(b, i)| format!("{}B idx{i}", b.len())).unwrap_or_default(),
        );
    }
    // 字体集合（.ttc）里必须带上 index：苹方的 Regular 是 index 3、Medium 是 7，
    // 丢了 index 就等于永远拿第一面（不同的字面/字重）。
    if let Some((bytes, index)) = cjk {
        let mut data = egui::FontData::from_owned(bytes.to_vec());
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
        fonts.font_data.insert("cjk".to_owned(), std::sync::Arc::new(data));
        order.push("cjk".to_owned());
    }
    if let Some((bytes, index)) = symbol {
        let mut data = egui::FontData::from_owned(bytes.to_vec());
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
        fonts
            .font_data
            .insert("symbol".to_owned(), std::sync::Arc::new(data));
        order.push("symbol".to_owned());
    }
    // 粗体字面：单独一个具名字体族，只给标题类文本用。
    let mut bold_installed = false;
    if let Some((bytes, index)) = bold {
        let mut data = egui::FontData::from_owned(bytes.to_vec());
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
        fonts
            .font_data
            .insert("cjk-bold".to_owned(), std::sync::Arc::new(data));
        let mut family: Vec<String> = vec!["cjk-bold".to_owned()];
        family.extend(order.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(BOLD_FAMILY.into()), family);
        bold_installed = true;
    }
    let _ = HAS_BOLD.set(bold_installed);

    if order.is_empty() {
        return;
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        for (i, name) in order.iter().enumerate() {
            list.insert(i, name.clone());
        }
    }
    ctx.set_fonts(fonts);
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
        // 滚动条：原版是常显的实心细条（x 732..746，宽 14，浅灰），
        // 不是 egui 默认的"悬停才出现的浮条"。这条属全局 Style，页面不许各写一套。
        // egui 自带滚动条一律隐藏，滚动条由 `widgets::paint_scrollbar` 统一画。
        style.text_styles.insert(TextStyle::Body, font(13.0));
        style.text_styles.insert(TextStyle::Button, font(13.0));
        style.text_styles.insert(TextStyle::Small, font(11.0));
        style.text_styles.insert(TextStyle::Heading, font(18.0));
    });
}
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
    icon_chip, icon_chip_stroke, icon_chip_on, nav_sep, nav_selected, content_panel, block_bg,
    scroll_thumb, scroll_track,
    tool_tile_bg, tool_tile_hover, tool_tile_stroke, tool_icon, tool_badge_bg, tool_badge_text,
    tool_slot_dash, tool_card_bg, preview_top, preview_bottom, preview_bar, preview_bar_sep, block_stroke,
    history_screen, history_panel, history_blue, history_pill_dim, history_pill_light, history_slot,
    slider_fill_soft,
    popup_bg, popup_hover, tool_rec_stroke, tool_rec_badge,
    slider_track_tick, slider_track, slider_fill, slider_knob, slider_knob_dim, slider_tick,
    slider_track_dim, slider_knob_dim2, ocr_field_bg,
);

// ===================== 换肤：从文件加载 =====================
//
// 皮肤文件是一个 JSON，`base` 选内置底子，`colors` 里逐项覆盖。
// 键名与 `Palette` 字段同名，值写 `#RRGGBB` 或 `#RRGGBBAA`。
//
// ```json
// { "base": "dark", "colors": { "card_bg": "#333843", "select_blue": "#3F7BF0" } }
// ```
//
// 查找顺序（后者优先）：内置名 → `<data_dir>/theme.json` → 命令行 `--skin=`。

/// 把 `#RGB` / `#RRGGBB` / `#RRGGBBAA` 解析成颜色。
pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    match h.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(v(0)?, v(2)?, v(4)?, v(6)?)),
        3 => {
            let d = |i: usize| u8::from_str_radix(&h[i..i + 1].repeat(2), 16).ok();
            Some(Color32::from_rgb(d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}

impl Palette {
    /// 按字段名覆盖一个颜色。名字不认识就返回 `false`（调用方可以记日志）。
    pub fn set(&mut self, key: &str, c: Color32) -> bool {
        let slot = match key {
            "accent" => &mut self.accent,
            "accent_dim" => &mut self.accent_dim,
            "danger" => &mut self.danger,
            "window_bg" => &mut self.window_bg,
            "titlebar_bg" => &mut self.titlebar_bg,
            "titlebar_bg_right" => &mut self.titlebar_bg_right,
            "panel" => &mut self.panel,
            // 旧皮肤文件写的是单色 panel_side：映射到渐变上端，下端按上端自动压暗
            "panel_side" => &mut self.panel_side_top,
            "panel_side_top" => &mut self.panel_side_top,
            "panel_side_bottom" => &mut self.panel_side_bottom,
            "card_stroke" => &mut self.card_stroke,
            "card_bg" => &mut self.card_bg,
            "card_bg_end" => &mut self.card_bg_end,
            "control_bg" => &mut self.control_bg,
            "control_bg_hover" => &mut self.control_bg_hover,
            "control_disabled" => &mut self.control_disabled,
            "control_bg_off" => &mut self.control_bg_off,
            "capsule_bg" => &mut self.capsule_bg,
            "title_pill_bg" => &mut self.title_pill_bg,
            "row_sep" => &mut self.row_sep,
            "stroke_subtle" => &mut self.stroke_subtle,
            "text" => &mut self.text,
            "text_dim" => &mut self.text_dim,
            "text_off" => &mut self.text_off,
            "text_off_dim" => &mut self.text_off_dim,
            "text_btn_off" => &mut self.text_btn_off,
            "select_blue" => &mut self.select_blue,
            "switch_on" => &mut self.switch_on,
            "toggle_off" => &mut self.toggle_off,
            "toggle_knob" => &mut self.toggle_knob,
            "select_bg" => &mut self.select_bg,
            "input_bg" => &mut self.input_bg,
            "input_stroke" => &mut self.input_stroke,
            "status_warn" => &mut self.status_warn,
            "status_warn_bg" => &mut self.status_warn_bg,
            "log_bg" => &mut self.log_bg,
            "text_desc" => &mut self.text_desc,
            "toolbar_bg" => &mut self.toolbar_bg,
            "toolbar_bg_solid" => &mut self.toolbar_bg_solid,
            "toolbar_border" => &mut self.toolbar_border,
            "tile_chip" => &mut self.tile_chip,
            "tile_hover" => &mut self.tile_hover,
            "tile_active" => &mut self.tile_active,
            "sel_hint" => &mut self.sel_hint,
            "badge_bg" => &mut self.badge_bg,
            "badge_ok_bg" => &mut self.badge_ok_bg,
            "badge_ok_fg" => &mut self.badge_ok_fg,
            "badge_warn_bg" => &mut self.badge_warn_bg,
            "badge_warn_fg" => &mut self.badge_warn_fg,
            "link_sep" => &mut self.link_sep,
            "icon_chip" => &mut self.icon_chip,
            "icon_chip_stroke" => &mut self.icon_chip_stroke,
            "icon_chip_on" => &mut self.icon_chip_on,
            "nav_sep" => &mut self.nav_sep,
            "nav_selected" => &mut self.nav_selected,
            "content_panel" => &mut self.content_panel,
            "block_bg" => &mut self.block_bg,
            "block_stroke" => &mut self.block_stroke,
            "scroll_thumb" => &mut self.scroll_thumb,
            "scroll_track" => &mut self.scroll_track,
            "tool_tile_bg" => &mut self.tool_tile_bg,
            "tool_tile_hover" => &mut self.tool_tile_hover,
            "tool_tile_stroke" => &mut self.tool_tile_stroke,
            "tool_icon" => &mut self.tool_icon,
            "tool_badge_bg" => &mut self.tool_badge_bg,
            "tool_badge_text" => &mut self.tool_badge_text,
            "tool_slot_dash" => &mut self.tool_slot_dash,
            "tool_card_bg" => &mut self.tool_card_bg,
            "preview_top" => &mut self.preview_top,
            "preview_bottom" => &mut self.preview_bottom,
            "preview_bar" => &mut self.preview_bar,
            "history_screen" => &mut self.history_screen,
            "history_panel" => &mut self.history_panel,
            "history_blue" => &mut self.history_blue,
            "history_pill_dim" => &mut self.history_pill_dim,
            "history_pill_light" => &mut self.history_pill_light,
            "history_slot" => &mut self.history_slot,
            "slider_fill_soft" => &mut self.slider_fill_soft,
            "preview_bar_sep" => &mut self.preview_bar_sep,
            "tool_rec_stroke" => &mut self.tool_rec_stroke,
            "tool_rec_badge" => &mut self.tool_rec_badge,
            "popup_bg" => &mut self.popup_bg,
            "popup_hover" => &mut self.popup_hover,
            "slider_track_tick" => &mut self.slider_track_tick,
            "slider_track" => &mut self.slider_track,
            "slider_fill" => &mut self.slider_fill,
            "slider_knob" => &mut self.slider_knob,
            "slider_knob_dim" => &mut self.slider_knob_dim,
            "slider_tick" => &mut self.slider_tick,
            "slider_track_dim" => &mut self.slider_track_dim,
            "slider_knob_dim2" => &mut self.slider_knob_dim2,
            "ocr_field_bg" => &mut self.ocr_field_bg,
            _ => return false,
        };
        *slot = c;
        true
    }
}

/// 从 JSON 文本解析皮肤。`base` 缺省为深色。
pub fn palette_from_json(text: &str) -> Result<Palette, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut p = v
        .get("base")
        .and_then(|b| b.as_str())
        .and_then(builtin_palette)
        .unwrap_or_else(Palette::dark);
    if let Some(map) = v.get("colors").and_then(|c| c.as_object()) {
        for (k, val) in map {
            let s = val.as_str().ok_or_else(|| format!("{k} 的值必须是字符串颜色"))?;
            let c = parse_hex(s).ok_or_else(|| format!("{k} 的颜色无法解析：{s}"))?;
            if !p.set(k, c) {
                return Err(format!("未知颜色键：{k}"));
            }
        }
    }
    Ok(p)
}

/// 应用皮肤：先按内置名找，再按文件路径读。
///
/// 任何一步失败都不 panic、不改动当前皮肤，只返回错误字符串给调用方提示。
pub fn apply_skin(spec: &str) -> Result<&'static str, String> {
    if let Some(p) = builtin_palette(spec) {
        set_palette(p);
        return Ok("内置");
    }
    let text = std::fs::read_to_string(spec).map_err(|e| format!("读不到皮肤文件 {spec}：{e}"))?;
    let p = palette_from_json(&text)?;
    set_palette(p);
    Ok("文件")
}

#[cfg(test)]
mod skin_tests {
    use super::*;

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#FF453A"), Some(Color32::from_rgb(0xFF, 0x45, 0x3A)));
        assert_eq!(parse_hex("f00"), Some(Color32::from_rgb(0xFF, 0x00, 0x00)));
        assert_eq!(parse_hex("#zzzzzz"), None);
    }

    #[test]
    fn json_overrides_base() {
        let p = palette_from_json(r##"{"base":"light","colors":{"card_bg":"#123456"}}"##).unwrap();
        assert_eq!(p.card_bg, Color32::from_rgb(0x12, 0x34, 0x56));
        // 未覆盖的字段保持 light 底子
        assert_eq!(p.window_bg, Palette::light().window_bg);
    }

    #[test]
    fn unknown_key_is_error() {
        assert!(palette_from_json(r##"{"colors":{"nope":"#000000"}}"##).is_err());
    }

    #[test]
    fn switching_palette_is_visible_everywhere() {
        let before = text();
        set_palette(Palette::light());
        assert_eq!(text(), Palette::light().text);
        set_palette(Palette::dark());
        assert_eq!(text(), before);
    }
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

// ===================== 校验 =====================
//
// 这几条不变式是"证明"而不是"提醒"：任何一次改色只要破坏它们，
// `cargo test` 直接红，不需要等到截图被人看出来。

#[cfg(test)]
mod tests {
    use super::*;

    /// `Color32` 内部是**预乘**存储，任一通道不得超过 alpha。
    ///
    /// 为什么必须测：`from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x1E)` 这种写法
    /// 合法编译、看着像"12% 白"，实际含义是"每一通道都加满白"，
    /// 画到深色底上就是一块**纯白不透明**。侧栏 hover 白底就是这么来的。
    /// 这类错误肉眼在代码里几乎不可见，只能靠机器兜。
    #[test]
    fn premultiplied_channels_never_exceed_alpha() {
        for (name, c) in all_colors() {
            let a = c.a();
            assert!(
                c.r() <= a && c.g() <= a && c.b() <= a,
                "色值 `{name}` 的预乘通道超过 alpha：{c:?}（alpha={a}）。\
                 若想要「a/255 的白色提亮」，用 from_rgba_unmultiplied。"
            );
        }
    }

    /// 半透明色必须真的半透明：全不透明的"hover 高亮"等于盖住底下的内容。
    #[test]
    fn hover_layers_are_translucent() {
        for (name, c) in [
            ("tile_hover", tile_hover()),
            ("tile_active", tile_active()),
            ("tile_chip", tile_chip()),
            ("icon_chip", icon_chip()),
        ] {
            assert!(c.a() < 255, "`{name}` 应当半透明，当前 alpha={}", c.a());
            assert!(c.a() > 0, "`{name}` 完全透明，等于没有效果");
        }
    }

    /// 两套内置皮肤都要满足上面两条（宏只跑当前 palette，故逐个切一遍）。
    #[test]
    fn both_skins_satisfy_invariants() {
        for base in ["dark", "light"] {
            apply_skin(base).expect("内置皮肤必须可应用");
            for (name, c) in all_colors() {
                let a = c.a();
                assert!(
                    c.r() <= a && c.g() <= a && c.b() <= a,
                    "`{base}` 皮肤里 `{name}` 预乘通道超过 alpha：{c:?}"
                );
            }
        }
        apply_skin("dark").expect("恢复深色");
    }
}
