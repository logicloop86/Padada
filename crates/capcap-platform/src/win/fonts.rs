//! 中文字体路径（Windows 实现）。
//!
//! 优先微软雅黑：字形与 macOS 的 PingFang 最接近，且 Windows 7 以后必有。
//! 后续依次退让到等线、黑体、宋体。

use crate::api::FontsBackend;

/// Windows 字体后端。
pub struct WinFonts;

const CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\msyh.ttf",
    r"C:\Windows\Fonts\Deng.ttf",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\simsun.ttc",
];

impl FontsBackend for WinFonts {
    fn cjk_font_candidates(&self) -> &'static [&'static str] {
        CANDIDATES
    }
}
