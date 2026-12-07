//! 中文字体路径（Windows 实现）。
//!
//! 优先微软雅黑：字形与 macOS 的 PingFang 最接近，且 Windows 7 以后必有。
//! 后续依次退让到等线、黑体、宋体。

use crate::api::{FontFile, FontsBackend};

/// Windows 字体后端。
pub struct WinFonts;

const CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyh.ttf",
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
];

/// Windows 的符号字体：Segoe UI Symbol 覆盖 ⌘⌥⌃⇧，兜底用 Segoe UI。
const SYMBOL_CANDIDATES: &[&str] = &[
    "C:\\Windows\\Fonts\\seguisym.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
];

impl FontsBackend for WinFonts {
    fn cjk_font_candidates(&self) -> &'static [&'static str] {
        CANDIDATES
    }

    fn symbol_font_candidates(&self) -> &'static [&'static str] {
        SYMBOL_CANDIDATES
    }

    fn emoji_font_candidates(&self) -> &'static [&'static str] {
        &["C:\\Windows\\Fonts\\seguiemj.ttf"]
    }

    /// 微软雅黑粗体是独立文件 `msyhbd.ttc`；缺失时退回常规字重的同一集合。
    fn cjk_bold_face(&self) -> Option<FontFile> {
        let path = if std::path::Path::new("C:\\Windows\\Fonts\\msyhbd.ttc").exists() {
            "C:\\Windows\\Fonts\\msyhbd.ttc"
        } else {
            CANDIDATES[0]
        };
        Some(FontFile { path, index: 0 })
    }
}
