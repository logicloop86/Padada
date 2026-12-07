//! 当前调色板状态、内置皮肤选择与工具默认色。

use super::Palette;

static CURRENT: std::sync::OnceLock<std::sync::RwLock<Palette>> = std::sync::OnceLock::new();

fn cell() -> &'static std::sync::RwLock<Palette> {
    CURRENT.get_or_init(|| std::sync::RwLock::new(Palette::dark()))
}

/// 当前皮肤。整份 copy，页面可以随便用，不存在借用冲突。
pub fn palette() -> Palette {
    *cell().read().unwrap()
}

/// 切皮肤。所有页面下一次重绘就跟着变，不需要重启。
pub fn set_palette(p: Palette) {
    *cell().write().unwrap() = p;
}

/// 按名字取内置皮肤。未知名字返回 `None`（调用方据此给出友好提示）。
pub fn builtin_palette(name: &str) -> Option<Palette> {
    match name {
        "dark" | "深色" => Some(Palette::dark()),
        "light" | "浅色" => Some(Palette::light()),
        _ => None,
    }
}

/// 调色板（工具默认色，与 capcap 的红/黄/绿/蓝/黑/白一致）。
pub const SWATCHES: [[u8; 4]; 8] = [
    [255, 59, 48, 255],
    [255, 149, 0, 255],
    [255, 214, 10, 255],
    [50, 215, 75, 255],
    [0, 122, 255, 255],
    [175, 82, 222, 255],
    [28, 28, 30, 255],
    [255, 255, 255, 255],
];
