//! 导出用的字体集合（进程内单例，字节由上层注入）。

use std::sync::OnceLock;

use fontdue::{Font, FontSettings};

///
/// 字体字节由上层注入（见 [`init_fonts`]）：core 层不碰文件系统、不认识任何平台路径。
pub struct FontSet {
    pub font: Option<Font>,
    pub bold: Option<Font>,
    pub emoji: Option<Font>,
    pub bytes: Option<&'static [u8]>,
}

static FONTS: OnceLock<FontSet> = OnceLock::new();

/// 初始化字体（应用启动时调用一次）。
///
/// `bytes` 由调用方从平台层取来（`padada_platform::cjk_font_bytes()`）。
/// 传 `None` 或解析失败时不阻塞流程，界面退回 egui 内置字体。
pub fn init_fonts(
    bytes: Option<&'static [u8]>,
    emoji_bytes: Option<&'static [u8]>,
    bold_bytes: Option<&'static [u8]>,
) {
    FONTS.get_or_init(|| {
        let font = bytes.and_then(|b| Font::from_bytes(b, FontSettings::default()).ok());
        let emoji = emoji_bytes.and_then(|b| Font::from_bytes(b, FontSettings::default()).ok());
        let bold = bold_bytes.and_then(|b| Font::from_bytes(b, FontSettings::default()).ok());
        FontSet {
            font,
            bold,
            emoji,
            bytes,
        }
    });
}

pub fn font_bytes() -> Option<&'static [u8]> {
    FONTS.get().and_then(|f| f.bytes.as_deref())
}

pub(super) fn font() -> Option<&'static Font> {
    FONTS.get().and_then(|f| f.font.as_ref())
}

/// 按字符挑字体：中文字体缺这个码位时退到 emoji 字体。
///
/// 表情（😀❤）在苹方/雅黑里 lookup 结果为 0，直接 rasterize 会得到空白；
/// 这里按字符回退，导出与预览才能画出表情。
pub(super) fn bold_font() -> Option<&'static Font> {
    FONTS.get().and_then(|f| f.bold.as_ref())
}

pub(super) fn font_for(ch: char) -> Option<&'static Font> {
    let set = FONTS.get()?;
    if let Some(f) = &set.font {
        if f.lookup_glyph_index(ch) != 0 {
            return Some(f);
        }
    }
    if let Some(f) = &set.emoji {
        if f.lookup_glyph_index(ch) != 0 {
            return Some(f);
        }
    }
    set.font.as_ref()
}
