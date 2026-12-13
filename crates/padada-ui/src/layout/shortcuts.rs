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
/// 录制按钮宽（≥32pt 点击热区，左右各 12pt 内边距）
pub const BTN_W: f32 = 64.0;
/// 快捷键胶囊宽（容纳 `Ctrl + Shift + 6` 这类最长组合）
pub const CAP_W: f32 = 150.0;
/// 胶囊与录制按钮的水平间隙。原来页面里虽然声明了 GAP，但右对齐子 Ui 的
/// `item_spacing.x` 被外层设成 0，实际视觉间隙只有 2–3px。现在由页面显式
/// `add_space(GAP)`，并把这个值拉到 10pt。
pub const GAP: f32 = 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycap_button_gap_is_ergonomic() {
        assert!((8.0..=10.0).contains(&GAP), "键帽与录制按钮间隙应为 8–10pt");
        assert!(CAP_W >= 120.0 && BTN_W >= 48.0);
    }
}
