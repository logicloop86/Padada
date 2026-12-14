//! `layout` 的 control 分组（数值唯一真源）。

// ===================== 控件 =====================


/// 弹出式选择 / 输入框 / 按钮 / 快捷键键帽的统一高度（规范：32 热区）
pub const H: f32 = 32.0;
/// 胶囊开关（CapCap 宽胶囊：44×26 轨道 + 22×18 宽滑块）
pub const TOGGLE_W: f32 = 44.0;
pub const TOGGLE_H: f32 = 24.0;
/// 弹出式选择的最小宽度
pub const POPUP_MIN_W: f32 = 112.0;
/// 控件圆角（按钮/输入/下拉 = 8）
pub const RADIUS: u8 = 8;
/// 卡片圆角
pub const CARD_RADIUS: u8 = crate::layout::grid::RADIUS_LG;

// ===================== 展开表单（图床 / 翻译共用）=====================
/// 表单输入框高度：满足 ≥32pt 点击热区，文字在其内垂直居中。
pub const FIELD_H: f32 = 32.0;
/// 表单字段竖向间距。
pub const FIELD_GAP: f32 = 12.0;
/// 展开卡标题区高度：第一行字段从卡顶 + 此值开始，分隔线画在这里，
/// 不会切进第一行字段的标签。
pub const FORM_HEADER_H: f32 = 48.0;
/// 最后一个字段底到按钮行中心的间距。
pub const FORM_ACTION_GAP: f32 = 20.0;
/// 表单按钮视觉高度（与标准按钮一致）。
pub const FORM_BUTTON_H: f32 = 32.0;
/// 按钮行底部到卡片底的留白。
pub const FORM_BOTTOM_PAD: f32 = 12.0;

/// 展开卡字段区的底边（相对卡顶）：标题区 + n 个框 + (n-1) 段间距。
pub fn form_fields_end(n: usize) -> f32 {
    FORM_HEADER_H + n as f32 * FIELD_H + n.saturating_sub(1) as f32 * FIELD_GAP
}

/// 展开卡总高：字段区 + 按钮行 + 底部留白。
///
/// n=2 → 172、n=3 → 216；不再用 `28n + 96` 的旧口径（那是 23pt 输入框时代的值）。
pub fn form_card_height(n: usize) -> f32 {
    form_fields_end(n) + FORM_ACTION_GAP + FORM_BUTTON_H / 2.0 + FORM_BOTTOM_PAD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_card_height_tracks_field_count() {
        assert_eq!(form_fields_end(1), 48.0 + 32.0);
        assert_eq!(form_card_height(1), 48.0 + 32.0 + 20.0 + 16.0 + 12.0);
        assert_eq!(form_card_height(2), 172.0);
        assert_eq!(form_card_height(3), 216.0);
        // 每多一个字段增高「框高 + 间距」。
        assert_eq!(form_card_height(3) - form_card_height(2), FIELD_H + FIELD_GAP);
    }

    #[test]
    fn separator_sits_above_first_field() {
        // 分隔线在 FORM_HEADER_H，第一行字段也从这里开始 → 二者不重叠。
        assert!(FORM_HEADER_H <= form_fields_end(1));
    }
}

/// 复选框 / 单选框的点击方块（18×18）。
pub const CHECK: f32 = 18.0;
/// 复选框圆角。
pub const CHECK_RADIUS: u8 = 5;
/// 快捷键键帽（标准 32；内联微键帽 22 由页面另传）。
pub const KEYCAP_H: f32 = 32.0;
pub const KEYCAP_RADIUS: u8 = 8;
/// 标签页：行高 36、标签间距 16、底部 2px 蓝指示条。
pub const TAB_H: f32 = 36.0;
pub const TAB_GAP: f32 = 16.0;
pub const TAB_INDICATOR_H: f32 = 2.0;
