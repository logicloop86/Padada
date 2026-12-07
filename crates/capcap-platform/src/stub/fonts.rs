//! 中文字体路径（Linux / 兜底实现）。
//!
//! Linux 发行版字体位置分散，这里只列出最常见的几条 Noto / 文泉驿路径。
//! 找不到时不上报错误，程序会退回 egui 内置字体（英文正常、中文显示为方块），
//! 属于「能力缺失降级」而非崩溃。

use crate::api::FontsBackend;

/// 兜底字体后端。
pub struct StubFonts;

const CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/arphic/uming.ttc",
];

impl FontsBackend for StubFonts {
    fn cjk_font_candidates(&self) -> &'static [&'static str] {
        CANDIDATES
    }

    fn emoji_font_candidates(&self) -> &'static [&'static str] {
        &[
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        ]
    }

    /// Linux 预留：DejaVu Sans 自带 ⌘⌥⇧⌃。
    fn symbol_font_candidates(&self) -> &'static [&'static str] {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]
    }
}
