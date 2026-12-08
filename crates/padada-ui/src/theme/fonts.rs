//! 字体：字号标度、文字样式函数、字体安装（字节由平台层提供）。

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
        // `from_static` 借原始字节，不再 `to_vec()` 复制一份（雅黑/苹方 20 MB 级，
        // 四份字体复制就是几十 MB 常驻内存）。字节本来就由平台层泄漏成 'static。
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
        fonts.font_data.insert("cjk".to_owned(), std::sync::Arc::new(data));
        order.push("cjk".to_owned());
    }
    if let Some((bytes, index)) = symbol {
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
        fonts
            .font_data
            .insert("symbol".to_owned(), std::sync::Arc::new(data));
        order.push("symbol".to_owned());
    }
    if let Some((bytes, index)) = emoji {
        let mut data = egui::FontData::from_static(bytes);
        data.index = index;
        data.tweak.y_offset = TEXT_INK_DY;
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
