//! 导出用的字体集合（进程内单例，字节由上层注入）。

use std::sync::OnceLock;

use fontdue::{Font, FontSettings};

///
/// 字体字节由上层注入（见 [`init_fonts`]）：core 层不碰文件系统、不认识任何平台路径。
pub struct FontSet {
    pub font: Option<Font>,
    pub bytes: Option<&'static [u8]>,
}

static FONTS: OnceLock<FontSet> = OnceLock::new();

/// 初始化字体（应用启动时调用一次）。
///
/// `bytes` 由调用方从平台层取来（`capcap_platform::cjk_font_bytes()`）。
/// 传 `None` 或解析失败时不阻塞流程，界面退回 egui 内置字体。
pub fn init_fonts(bytes: Option<&'static [u8]>) {
    FONTS.get_or_init(|| {
        let font = bytes.and_then(|b| Font::from_bytes(b, FontSettings::default()).ok());
        FontSet { font, bytes }
    });
}

pub fn font_bytes() -> Option<&'static [u8]> {
    FONTS.get().and_then(|f| f.bytes.as_deref())
}

pub(super) fn font() -> Option<&'static Font> {
    FONTS.get().and_then(|f| f.font.as_ref())
}
