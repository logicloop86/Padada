//! 调色板结构、换肤覆盖与皮肤文件解析。

use egui::Color32;

use super::{builtin_palette, set_palette};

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
    /// 关于页应用图标的橙色底（品牌色，上亮下暗；两套皮肤取值相同）
    pub app_icon_top: Color32,
    pub app_icon_bottom: Color32,
    /// 图标上的白色裁切框 / P / 星光
    pub app_icon_ink: Color32,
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
            "app_icon_top" => &mut self.app_icon_top,
            "app_icon_bottom" => &mut self.app_icon_bottom,
            "app_icon_ink" => &mut self.app_icon_ink,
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
