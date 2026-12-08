//! 导出用的字体集合（进程内单例，字节由上层注入）。
//!
//! # 为什么是懒解析
//!
//! `fontdue::Font::from_bytes` 会把整张字体表读进来（雅黑/苹方 20 MB 级，
//! 表情字体再加 10 MB）。实测在本机启动时同步解析三份要 **750–850 ms**，
//! 全部落在「双击图标到窗口出现」这段关键路径上，用户看到的就是「启动要卡一下」。
//!
//! 而导出字体只在**真的要画文字**时才用得到（复制/保存/钉图），启动时一次都不用。
//! 所以这里只存字节（`init_fonts` 变成纯赋值），解析推迟到第一次取字体。
//! 实测常驻内存也随之下落：解析三份字体约多占 400 MB（164 MB → 562 MB），
//! 改成懒解析后只在真画文字的那次导出多花一次解析时间。
//!
//! 解析失败仍然返回 `None`，界面退回 egui 内置字体，不 panic。

use std::sync::OnceLock;

use fontdue::{Font, FontSettings};

/// 上层注入的原始字节。只做保存，不解析。
struct Sources {
    regular: Option<&'static [u8]>,
    bold: Option<&'static [u8]>,
    emoji: Option<&'static [u8]>,
}

static SOURCES: OnceLock<Sources> = OnceLock::new();

/// 三份字体的解析结果，各自第一次用到时才解析（解析一次后缓存）。
static REGULAR: OnceLock<Option<Font>> = OnceLock::new();
static BOLD: OnceLock<Option<Font>> = OnceLock::new();
static EMOJI: OnceLock<Option<Font>> = OnceLock::new();

fn parse(bytes: Option<&'static [u8]>) -> Option<Font> {
    let bytes = bytes?;
    Font::from_bytes(bytes, FontSettings::default()).ok()
}

/// 初始化字体（应用启动时调用一次）。
///
/// 现在只记下字节指针，**不解析**；调用开销是一次赋值。
pub fn init_fonts(
    bytes: Option<&'static [u8]>,
    emoji_bytes: Option<&'static [u8]>,
    bold_bytes: Option<&'static [u8]>,
) {
    let _ = SOURCES.set(Sources {
        regular: bytes,
        bold: bold_bytes,
        emoji: emoji_bytes,
    });
}

pub fn font_bytes() -> Option<&'static [u8]> {
    SOURCES.get().and_then(|s| s.regular)
}

fn emoji_font() -> Option<&'static Font> {
    EMOJI
        .get_or_init(|| parse(SOURCES.get().and_then(|s| s.emoji)))
        .as_ref()
}

pub(super) fn font() -> Option<&'static Font> {
    REGULAR
        .get_or_init(|| parse(SOURCES.get().and_then(|s| s.regular)))
        .as_ref()
}

/// 粗体字面。同样懒解析：只有标题/加粗文字会用到。
pub(super) fn bold_font() -> Option<&'static Font> {
    BOLD
        .get_or_init(|| parse(SOURCES.get().and_then(|s| s.bold)))
        .as_ref()
}

/// 按字符挑字体：中文字体缺这个码位时退到 emoji 字体。
///
/// 表情（😀❤）在苹方/雅黑里 lookup 结果为 0，直接 rasterize 会得到空白；
/// 这里按字符回退，导出与预览才能画出表情。
pub(super) fn font_for(ch: char) -> Option<&'static Font> {
    if let Some(f) = font() {
        if f.lookup_glyph_index(ch) != 0 {
            return Some(f);
        }
    }
    if let Some(f) = emoji_font() {
        if f.lookup_glyph_index(ch) != 0 {
            return Some(f);
        }
    }
    font()
}
