//! 调色板结构、换肤覆盖与皮肤文件解析。
//!
//! 字段严格对齐《Padada UI 改版方案与界面规范》3.1 节的 46 个语义 Token：
//! 表面 10 + 边框 7 + 文本 5 + 交互 17 + 语义状态 7。
//! 页面只能用语义名，禁止再新增"某页专用"的碎片色。

use egui::Color32;

use super::{builtin_palette, set_palette};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    // ---- A. 基础表面层级 ----
    /// 窗口底板 / 壳层外框
    pub bg_window: Color32,
    /// 顶部标题栏
    pub bg_titlebar: Color32,
    /// 左侧导航面板
    pub bg_sidebar: Color32,
    /// 右侧主内容区
    pub bg_content: Color32,
    /// 标准卡片 / 块容器
    pub bg_card: Color32,
    /// 可点击卡片悬停
    pub bg_card_hover: Color32,
    /// 输入框 / 搜索框（凹陷面）
    pub bg_input: Color32,
    /// 下拉触发器 / 选择器表面（深色比输入框亮一档）
    pub bg_select: Color32,
    /// 下拉菜单 / 右键菜单 / 调色盘
    pub bg_popover: Color32,
    /// 浮动工具栏 / 尺寸胶囊 / 钉图条（轻雾 HUD）
    pub bg_overlay_bar: Color32,
    /// 全屏压暗遮罩
    pub bg_scrim: Color32,
    /// 页内柔和展开带 / 分段槽底（比内容面低一档，无描边）
    pub bg_subtle: Color32,

    // ---- A2. 侧栏导航强调 ----
    /// 选中胶囊渐变上端（亮钴蓝）
    pub nav_active_top: Color32,
    /// 选中胶囊渐变下端
    pub nav_active_bottom: Color32,
    /// 未选中导航图标底衬（22×22，极淡）
    pub nav_icon_chip: Color32,
    /// 选中导航图标底衬（白色半透明）
    pub nav_icon_chip_active: Color32,

    // ---- B. 边框与分隔线 ----
    pub border_window: Color32,
    pub border_panel: Color32,
    pub border_card: Color32,
    pub border_divider: Color32,
    pub border_input: Color32,
    pub border_popover: Color32,
    pub border_focus: Color32,

    // ---- C. 文本与图标 ----
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_disabled: Color32,
    pub text_on_accent: Color32,

    // ---- D. 交互控件与强调色 ----
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    pub accent_subtle: Color32,
    /// 截图选区虚线框、8 手柄外环、确认 ✓（翡翠绿）
    pub capture_accent: Color32,
    pub capture_tint: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub control_active: Color32,
    pub control_disabled: Color32,
    pub tile_hover: Color32,
    pub tile_active: Color32,
    pub toggle_off: Color32,
    pub toggle_knob: Color32,
    pub slider_track: Color32,
    pub scroll_thumb: Color32,
    pub scroll_thumb_hover: Color32,

    // ---- E. 语义状态色 ----
    pub success_fg: Color32,
    pub success_bg: Color32,
    pub warning_fg: Color32,
    pub warning_bg: Color32,
    pub danger_fg: Color32,
    pub danger_bg: Color32,
    pub danger_solid: Color32,
}

impl Palette {
    /// 按字段名覆盖一个颜色。名字不认识就返回 `false`（调用方可以记日志）。
    ///
    /// 同时接受旧皮肤文件里的历史键名（`card_bg`、`text_dim` 等），
    /// 映射到对应语义 Token；新皮肤请直接写 Token 名。
    pub fn set(&mut self, key: &str, c: Color32) -> bool {
        let slot = match key {
            "bg_window" | "window_bg" => &mut self.bg_window,
            "bg_titlebar" | "titlebar_bg" | "titlebar_bg_right" | "toolbar_bg_solid" => {
                &mut self.bg_titlebar
            }
            "bg_sidebar" | "panel" | "panel_side" | "panel_side_top" | "panel_side_bottom" => {
                &mut self.bg_sidebar
            }
            "bg_content" | "content_panel" => &mut self.bg_content,
            "bg_card" | "card_bg" | "card_bg_end" | "block_bg" | "tool_card_bg" => {
                &mut self.bg_card
            }
            "bg_card_hover" => &mut self.bg_card_hover,
            "bg_input" | "input_bg" | "log_bg" | "ocr_field_bg" | "tool_badge_bg" => {
                &mut self.bg_input
            }
            "bg_select" | "select_bg" => &mut self.bg_select,
            "bg_popover" | "popup_bg" => &mut self.bg_popover,
            "bg_overlay_bar" | "toolbar_bg" => &mut self.bg_overlay_bar,
            "bg_scrim" => &mut self.bg_scrim,
            "bg_subtle" | "bg_subtle_band" => &mut self.bg_subtle,
            "nav_active_top" => &mut self.nav_active_top,
            "nav_active_bottom" => &mut self.nav_active_bottom,
            "nav_icon_chip" => &mut self.nav_icon_chip,
            "nav_icon_chip_active" => &mut self.nav_icon_chip_active,
            "border_window" => &mut self.border_window,
            "border_panel" | "stroke_subtle" | "icon_chip_stroke" => &mut self.border_panel,
            "border_card" | "card_stroke" | "block_stroke" | "tool_tile_stroke" => {
                &mut self.border_card
            }
            "border_divider" | "row_sep" | "nav_sep" | "link_sep" => &mut self.border_divider,
            "border_input" | "input_stroke" | "tool_slot_dash" => &mut self.border_input,
            "border_popover" | "toolbar_border" => &mut self.border_popover,
            "border_focus" => &mut self.border_focus,
            "text_primary" | "text" | "tool_icon" | "tool_badge_text" => &mut self.text_primary,
            "text_secondary" | "text_dim" | "text_desc" => &mut self.text_secondary,
            "text_muted" | "slider_tick" => &mut self.text_muted,
            "text_disabled" | "text_off" | "text_off_dim" | "text_btn_off" => {
                &mut self.text_disabled
            }
            "text_on_accent" => &mut self.text_on_accent,
            "accent" | "select_blue" | "switch_on" | "slider_fill" | "slider_fill_soft" => {
                &mut self.accent
            }
            "accent_hover" => &mut self.accent_hover,
            "accent_active" | "accent_dim" => &mut self.accent_active,
            "accent_subtle" => &mut self.accent_subtle,
            "capture_accent" => &mut self.capture_accent,
            "capture_tint" | "sel_hint" => &mut self.capture_tint,
            "control_bg" | "capsule_bg" | "tool_tile_bg" => &mut self.control_bg,
            "control_hover" | "control_bg_hover" | "tool_tile_hover" => &mut self.control_hover,
            "control_active" => &mut self.control_active,
            "control_disabled" | "control_bg_off" => &mut self.control_disabled,
            "tile_hover" | "popup_hover" | "icon_chip" => &mut self.tile_hover,
            "tile_active" | "icon_chip_on" => &mut self.tile_active,
            "toggle_off" => &mut self.toggle_off,
            "toggle_knob" | "slider_knob" | "slider_knob_dim" | "slider_knob_dim2" => {
                &mut self.toggle_knob
            }
            "slider_track" | "slider_track_tick" | "slider_track_dim" | "scroll_track" => {
                &mut self.slider_track
            }
            "scroll_thumb" => &mut self.scroll_thumb,
            "scroll_thumb_hover" => &mut self.scroll_thumb_hover,
            "success_fg" | "badge_ok_fg" | "tool_rec_stroke" => &mut self.success_fg,
            "success_bg" | "badge_ok_bg" | "badge_bg" | "tool_rec_badge" => &mut self.success_bg,
            "warning_fg" | "status_warn" | "badge_warn_fg" => &mut self.warning_fg,
            "warning_bg" | "status_warn_bg" | "badge_warn_bg" => &mut self.warning_bg,
            "danger_fg" => &mut self.danger_fg,
            "danger_bg" => &mut self.danger_bg,
            "danger_solid" | "danger" | "traffic_close" => &mut self.danger_solid,
            _ => return false,
        };
        *slot = c;
        true
    }
}

// ===================== 换肤：从文件加载 =====================
//
// 皮肤文件是一个 JSON，`base` 选内置底子，`colors` 里逐项覆盖。
// 键名与 `Palette` 字段同名（旧键名也兼容），值写 `#RRGGBB` 或 `#RRGGBBAA`。
//
// ```json
// { "base": "dark", "colors": { "bg_card": "#333843", "accent": "#3F7BF0" } }
// ```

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
