//! 中文字体路径（macOS 实现）。
//!
//! macOS 没有微软雅黑。PingFang 在新系统上不再以 `/System/Library/Fonts/PingFang.ttc`
//! 形式导出，实测该路径不存在，因此按「观感最接近系统 UI」的顺序退让：
//!
//! 1. Hiragino Sans GB —— 苹果中文界面常用的黑体，观感最接近 PingFang
//! 2. STHeiti Light —— 黑体，观感略粗
//! 3. Arial Unicode MS —— 唯一非字体集合（纯 .ttf），覆盖最全但字形偏西式
//! 4. Songti —— 宋体，仅作兜底
//!
//! 已实测：前三项的 `.ttc` 字体集合都能被 fontdue / ab_glyph 以 index 0 正常解析。

use crate::api::FontsBackend;

/// macOS 字体后端。
pub struct MacFonts;

const CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/System/Library/Fonts/Supplemental/Songti.ttc",
];

/// 修饰键字形只在这几个字体里有：Apple Symbols 最全，Menlo 兜底。
const SYMBOL_CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/Apple Symbols.ttf",
    "/System/Library/Fonts/Menlo.ttc",
];

impl FontsBackend for MacFonts {
    fn cjk_font_candidates(&self) -> &'static [&'static str] {
        CANDIDATES
    }

    fn symbol_font_candidates(&self) -> &'static [&'static str] {
        SYMBOL_CANDIDATES
    }
}
