//! `layout` 的 control 分组（数值唯一真源）。

// ===================== 控件 =====================


/// 弹出式选择 / 次级按钮 / 快捷键胶囊的统一高度（真机下拉框 108..127 = 20）
pub const H: f32 = 20.0;
/// 胶囊开关（真机通用页实测 44×20，右边界 709 = 卡片右 723 - 14）
pub const TOGGLE_W: f32 = 44.0;
/// 大号开关（设置里"双行说明"的行用它）：真机轨道 42×20、把手 25×16 胶囊。
pub const SUB_TOGGLE_W: f32 = 44.0;
pub const SUB_TOGGLE_H: f32 = 20.0;
pub const TOGGLE_H: f32 = 20.0;
/// 弹出式选择的最小宽度
pub const POPUP_MIN_W: f32 = 98.0;
/// 控件圆角
pub const RADIUS: u8 = 6;
/// 卡片圆角
pub const CARD_RADIUS: u8 = 10;
