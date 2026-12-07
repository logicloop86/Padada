//! 中文字体路径（macOS 实现）。
//!
//! macOS 的中文界面字体是苹方（PingFang）。新系统不再把它放在
//! `/System/Library/Fonts/`，而是在 MobileAsset 里：
//!
//! `/System/Library/AssetsV2/com_apple_MobileAsset_Font8/<hash>/AssetData/PingFang.ttc`
//!
//! 这个集合的字面顺序（已用 ttc 的 name 表实测）：
//! 3 = PingFang SC Regular，7 = PingFang SC Medium，11 = PingFang SC Semibold。
//! capcap 界面的正文/标题就是 SC Medium，所以常规与"中黑"都取这个集合的对应 index。
//!
//! 兜底顺序：Hiragino Sans GB W3（index 0）→ STHeiti Light → Arial Unicode → Songti。
//! 注意 `Hiragino Sans GB.ttc` 的 index 1 是「.Hiragino Sans GB Interface W3」，
//! 那是**裁剪过的界面字面**，字形不全——早期误当成 W6 用在标题上，
//! 结果"通用"这类字缺笔画，看着像只显示了一半。**禁止再用 index 1。**

use crate::api::{FontFile, FontsBackend};

/// macOS 字体后端。
pub struct MacFonts;

/// 苹方集合（首选）。
const PINGFANG: &str = "/System/Library/AssetsV2/com_apple_MobileAsset_Font8/86ba2c91f017a3749571a82f2c6d890ac7ffb2fb.asset/AssetData/PingFang.ttc";
/// 苹方集合里 PingFang SC Regular 的 index
const PINGFANG_SC_REGULAR: u32 = 3;
/// 苹方集合里 PingFang SC Medium 的 index（界面正文/标题的字重）
const PINGFANG_SC_MEDIUM: u32 = 7;

const CANDIDATES: &[&str] = &[
    PINGFANG,
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/System/Library/Fonts/Supplemental/Songti.ttc",
];

/// 修饰键字形（⌘⌥⇧⌃）只在这几个字体里有。
///
/// **顺序很重要**：真机（AppKit）用的是 SF Pro 的修饰键字形，Apple Symbols 的
/// 同一码位字形偏小、笔画也不一样，肉眼能看出区别 —— 所以 SFNS 必须排第一。
const SYMBOL_CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/SFNS.ttf",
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

    fn emoji_font_candidates(&self) -> &'static [&'static str] {
        &[
            "/System/Library/Fonts/Apple Color Emoji.ttc",
            "/System/Library/Fonts/Apple Symbols.ttf",
        ]
    }

    /// 苹方 SC Regular。苹方不存在时退回冬青黑体 W3（index 0）。
    fn cjk_face(&self) -> Option<FontFile> {
        if std::path::Path::new(PINGFANG).exists() {
            Some(FontFile {
                path: PINGFANG,
                index: PINGFANG_SC_REGULAR,
            })
        } else {
            Some(FontFile {
                path: CANDIDATES[1],
                index: 0,
            })
        }
    }

    /// "中黑"字面：苹方 SC Medium（index 7）。
    /// 早期用冬青黑体 index 1（实为裁剪的界面字面 W3），标题缺笔画，已废弃。
    fn cjk_bold_face(&self) -> Option<FontFile> {
        if std::path::Path::new(PINGFANG).exists() {
            Some(FontFile {
                path: PINGFANG,
                index: PINGFANG_SC_MEDIUM,
            })
        } else {
            Some(FontFile {
                path: "/System/Library/Fonts/Hiragino Sans GB.ttc",
                index: 2, // W6，真正的粗体
            })
        }
    }
}
