//! 字体：6 级字号标度、文字样式函数、字体安装（字节由平台层提供）。

use egui::{FontFamily, FontId};

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// 标题字体。egui 自带字体集没有粗体字面，这里暂时同字号同字重；
/// 需要真 semibold 时按 `docs/FEATURES.md` 的「标题字重」条目补粗体字面。
// ---- 粗体字面 ----
/// 粗体字体族名。装不上粗体字面时为 `None`，`title_font` 自动退回常规字重。
const BOLD_FAMILY: &str = "padada-bold";
static HAS_BOLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// 标题字体（页面标题、版本号等）。
pub fn title_font(size: f32) -> FontId {
    if *HAS_BOLD.get().unwrap_or(&false) {
        FontId::new(size, FontFamily::Name(BOLD_FAMILY.into()))
    } else {
        font(size)
    }
}

// ===================== 6 级字阶 =====================
//
// 字号不允许散落在页面里：页面只用下面的 6 级标度与对应 `text_*()`。

/// 6 级标准字阶（对齐规范 3.2 节）。
pub mod size {
    /// 设置页顶部标题（CapCap 轻量化：17/600，不再 20+ 巨型标题）
    pub const PAGE_TITLE: f32 = 17.0;
    /// 弹窗标题、卡片组主标题、关于页应用名
    pub const SECTION: f32 = 15.0;
    /// 设置项主标签、侧栏导航、按钮/下拉/输入框正文（13.5/400）
    pub const BODY: f32 = 13.5;
    /// 设置项副标题、分组小标题、菜单项、Toast、工具提示
    pub const SUB: f32 = 12.0;
    /// 状态胶囊、尺寸标签、放大镜 RGB/坐标、文件名预览、时间戳、路径
    pub const CAPTION: f32 = 11.0;
    /// 工具栏网格快捷键角标、RELEASE 标签、放大镜倍率角标
    pub const MICRO: f32 = 10.0;
    /// 特例：倒计时屏幕中央超大数字
    pub const COUNTDOWN: f32 = 56.0;
}

/// 字形级垂直校正：按字号比例应用（规范 3.2 节）。
///
/// 以前所有字号都固定 `y_offset = -3`；行盒随字号变化，标题与小角标会被
/// 校正过头。改为 `FontTweak::y_offset_factor`，由 egui 乘以字号。
pub const TEXT_INK_FACTOR: f32 = -0.22;

/// 兼容旧调用点的绝对校正量（仅用于页面里少数手工基线）。
pub const TEXT_OPTICAL_DY: f32 = 3.0;
/// 标题字形的额外上沿修正。
///
/// **特例**：标题按 `LEFT_TOP` 对齐，这一档是苹方/雅黑行盒顶部到 ink 的固定差，
/// 不参与 `TEXT_INK_FACTOR` 的比例校正；已在 AGENTS §0.1 #10 登记。
pub const TITLE_INK_DY: f32 = -2.0;

pub fn text_page_title() -> FontId {
    title_font(size::PAGE_TITLE)
}
pub fn text_section() -> FontId {
    title_font(size::SECTION)
}
pub fn text_body() -> FontId {
    font(size::BODY)
}
/// 行主文字的"中黑"档：侧栏导航、设置行标题、卡片小标题。
pub fn text_body_medium() -> FontId {
    title_font(size::BODY)
}
pub fn text_sub() -> FontId {
    font(size::SUB)
}
pub fn text_caption() -> FontId {
    font(size::CAPTION)
}
pub fn text_caption_mono() -> FontId {
    text_mono(size::CAPTION)
}
pub fn text_micro() -> FontId {
    font(size::MICRO)
}
/// 工具格角标：10pt 等宽。
///
/// 必须用 Monospace 族：等宽才能让 `⌘Z`、`N/A` 这类短标签的字符间距稳定；
/// 中文靠 `install_fonts` 把 CJK 字体追加到 Monospace 族尾部兜底。
pub fn text_micro_mono() -> FontId {
    text_mono(size::MICRO)
}
pub fn text_countdown() -> FontId {
    title_font(size::COUNTDOWN)
}

/// 等宽字体（输入框模板、预览文件名都用它）。
pub fn text_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// 安装字体：CJK（否则中文是豆腐块）+ 符号字体（否则 ⌘⇧⌥⌃ 是豆腐块）。
///
/// 两个字体字节都由平台层提供，本函数不碰文件系统，也不判断操作系统。
pub fn install_fonts(
    ctx: &egui::Context,
    cjk: Option<(&'static [u8], u32)>,
    symbol: Option<(&'static [u8], u32)>,
    bold: Option<(&'static [u8], u32)>,
    emoji: Option<(&'static [u8], u32)>,
) {
    let mut fonts = egui::FontDefinitions::default();
    let mut order: Vec<String> = Vec::new();
    if std::env::var("PADADA_DEBUG_FONTS").is_ok() {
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
        // `from_static` 借原始字节，不再 `to_vec()` 复制一份。
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = 0.0;
        data.tweak.y_offset_factor = TEXT_INK_FACTOR;
        fonts.font_data.insert("cjk".to_owned(), std::sync::Arc::new(data));
        order.push("cjk".to_owned());
    }
    if let Some((bytes, index)) = symbol {
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = 0.0;
        data.tweak.y_offset_factor = TEXT_INK_FACTOR;
        fonts
            .font_data
            .insert("symbol".to_owned(), std::sync::Arc::new(data));
        order.push("symbol".to_owned());
    }
    if let Some((bytes, index)) = emoji {
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = 0.0;
        data.tweak.y_offset_factor = TEXT_INK_FACTOR;
        fonts
            .font_data
            .insert("emoji".to_owned(), std::sync::Arc::new(data));
        order.push("emoji".to_owned());
    }
    // 粗体字面：单独一个具名字体族，只给标题类文本用。
    let mut bold_installed = false;
    if let Some((bytes, index)) = bold {
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = 0.0;
        data.tweak.y_offset_factor = TEXT_INK_FACTOR;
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
    apply_family_order(&mut fonts, &order);
    ctx.set_fonts(fonts);
}

/// 把注入字体挂进两个族：
/// - Proportional：CJK 放最前（中文优先，符号/emoji 兜底）；
/// - Monospace：真等宽字体（egui 内置 Hack 等）必须留在最前，CJK 只能追加到末尾。
///
/// 以前对两个族都用 `insert(0)`，比例中文字体劫持了 Monospace，
/// 数字、坐标、HEX、文件名模板全部不等宽。
fn apply_family_order(fonts: &mut egui::FontDefinitions, order: &[String]) {
    let prop = fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    for (i, name) in order.iter().enumerate() {
        prop.insert(i, name.clone());
    }
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    for name in order {
        mono.push(name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monospace_keeps_true_mono_first_and_append_cjk_fallback() {
        let mut fonts = egui::FontDefinitions::default();
        let before_mono = fonts.families[&FontFamily::Monospace].clone();
        let order = vec!["cjk".to_owned(), "symbol".to_owned()];
        apply_family_order(&mut fonts, &order);

        let prop = &fonts.families[&FontFamily::Proportional];
        assert_eq!(prop[0], "cjk", "比例字体应把 CJK 放最前");
        assert_eq!(prop[1], "symbol");

        let mono = &fonts.families[&FontFamily::Monospace];
        assert_eq!(
            &mono[..before_mono.len()],
            before_mono.as_slice(),
            "Monospace 原有真等宽字体必须保持在最前，不能被 CJK 顶掉"
        );
        assert_eq!(mono.last().unwrap(), "symbol", "CJK/符号只能追加到末尾");
        assert_eq!(mono[mono.len() - 2], "cjk");
    }
}
