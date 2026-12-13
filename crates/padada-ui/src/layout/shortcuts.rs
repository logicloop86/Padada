//! `layout` 的 shortcuts 分组（数值唯一真源）。

// ===================== 快捷键页 =====================


/// 每行独立块的固定高（实测第一行 95..142）
pub const BLOCK_H: f32 = 44.0;
/// 行块之间的间隙（实测 143..154 共 12px）
pub const BLOCK_GAP: f32 = 12.0;
/// 行块圆角
pub const BLOCK_RADIUS: u8 = 8;
/// 行节奏 = 块高 + 间隙（实测周期 59）
pub const ROW_H: f32 = BLOCK_H + BLOCK_GAP;
/// 录制按钮宽
pub const BTN_W: f32 = 64.0;
/// 快捷键胶囊宽
pub const CAP_W: f32 = 120.0;
/// 胶囊与按钮的间隙
pub const GAP: f32 = 8.0;
