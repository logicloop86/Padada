//! 视觉主题：颜色、圆角、字体、控件样式。
//!
//! 取色思路与 capcap 一致：近黑半透明工具栏 + 细描边 + 单色高亮（绿），
//! 强调色只出现在「当前工具」和「确认」两个地方，其余保持中性。

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub const ACCENT: Color32 = Color32::from_rgb(0x32, 0xD7, 0x4B);
pub const ACCENT_DIM: Color32 = Color32::from_rgba_premultiplied(0x1B, 0x6B, 0x26, 0xFF);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x45, 0x3A);

pub const TOOLBAR_BG: Color32 = Color32::from_rgba_premultiplied(0x1A, 0x1A, 0x1C, 0xFA);
pub const TOOLBAR_BG_SOLID: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
pub const TOOLBAR_BORDER: Color32 = Color32::from_rgba_premultiplied(0x3A, 0x3A, 0x3C, 0xCC);
pub const TILE_HOVER: Color32 = Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x1E);
pub const TILE_ACTIVE: Color32 = Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x2E);

pub const TEXT: Color32 = Color32::from_rgb(0xEC, 0xED, 0xF1);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xAB);
pub const PANEL: Color32 = Color32::from_rgb(0x1F, 0x22, 0x29);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x28, 0x2C, 0x34);
pub const STROKE_SUBTLE: Color32 = Color32::from_rgb(0x36, 0x3A, 0x43);

// ---- 设置窗口配色 ----
//
// 取值依据：capcap 真机 `screencapture -l` 抓窗口后按区域取均值。
// 注意真机窗口是 vibrancy 材质，桌面壁纸会透上来（侧栏实测偏蓝 rgb(32,45,64)），
// 所以这里**不复刻它的绝对值**，只复刻同一色系（冷灰）与亮度层级关系：
//   窗口底 < 侧栏 < 卡片 < 控件，行分隔线比卡片更暗（在卡片内"刻"出分隔感）。
// 这样即使换成任何壁纸，窗口内部各区块的相对关系都与 capcap 一致。
/// 设置窗口底色（最暗的一层）
pub const WINDOW_BG: Color32 = Color32::from_rgb(0x20, 0x23, 0x2A);
/// 侧栏面板底色（比窗口底亮一档）
pub const PANEL_SIDE: Color32 = Color32::from_rgb(0x28, 0x2C, 0x34);
/// 设置页卡片底色（比侧栏再亮一档，是界面最亮的面）
pub const CARD_BG: Color32 = Color32::from_rgb(0x2E, 0x32, 0x3B);
/// 侧栏选中胶囊
pub const SELECT_BLUE: Color32 = Color32::from_rgb(0x4A, 0x86, 0xF7);
/// 开关开启态（系统蓝，与选中胶囊不同色）
pub const SWITCH_ON: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);
/// 卡内行分隔线（比卡片暗，而不是亮——capcap 是暗刻线）
pub const ROW_SEP: Color32 = Color32::from_rgb(0x25, 0x28, 0x30);
/// 次级按钮 / 弹出式选择 / 快捷键胶囊底色（比卡片亮一档，浮在卡片上）
pub const CONTROL_BG: Color32 = Color32::from_rgb(0x3C, 0x41, 0x4B);
/// 控件悬停态（比常态再亮一档）
pub const CONTROL_BG_HOVER: Color32 = Color32::from_rgb(0x45, 0x4B, 0x57);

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

/// 安装字体：CJK（否则中文是豆腐块）+ 符号字体（否则 ⌘⇧⌥⌃ 是豆腐块）。
///
/// 两个字体字节都由平台层提供，本函数不碰文件系统，也不判断操作系统。
pub fn install_fonts(
    ctx: &egui::Context,
    cjk: Option<&'static [u8]>,
    symbol: Option<&'static [u8]>,
    bold: Option<(&'static [u8], u32)>,
) {
    let mut fonts = egui::FontDefinitions::default();
    let mut order: Vec<String> = Vec::new();
    if let Some(bytes) = cjk {
        fonts.font_data.insert(
            "cjk".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes.to_vec())),
        );
        order.push("cjk".to_owned());
    }
    if let Some(bytes) = symbol {
        fonts.font_data.insert(
            "symbol".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes.to_vec())),
        );
        order.push("symbol".to_owned());
    }
    // 粗体字面：单独一个具名字体族，只给标题类文本用。
    let mut bold_installed = false;
    if let Some((bytes, index)) = bold {
        let mut data = egui::FontData::from_owned(bytes.to_vec());
        data.index = index;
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
        style.visuals.panel_fill = PANEL;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = Color32::from_rgb(0x14, 0x14, 0x16);
        style.visuals.widgets.noninteractive.bg_stroke = stroke(STROKE_SUBTLE);
        style.visuals.widgets.inactive.bg_fill = CONTROL_BG;
        style.visuals.widgets.inactive.weak_bg_fill = CONTROL_BG;
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x30, 0x30, 0x34);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x30, 0x30, 0x34);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(0x3A, 0x3A, 0x3F);
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        style.visuals.window_corner_radius = cr(12);
        style.visuals.window_stroke = stroke(STROKE_SUBTLE);
        style.visuals.widgets.inactive.corner_radius = cr(6);
        style.visuals.widgets.hovered.corner_radius = cr(6);
        style.visuals.widgets.active.corner_radius = cr(8);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.text_styles.insert(TextStyle::Body, font(13.0));
        style.text_styles.insert(TextStyle::Button, font(13.0));
        style.text_styles.insert(TextStyle::Small, font(11.0));
        style.text_styles.insert(TextStyle::Heading, font(18.0));
    });
}