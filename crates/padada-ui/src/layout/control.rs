//! `layout` 的 control 分组（数值唯一真源）。

// ===================== 控件 =====================


/// 弹出式选择 / 次级按钮 / 快捷键键帽的统一高度（规范 3.5：28pt）
pub const H: f32 = 28.0;
/// 胶囊开关（全项目唯一尺寸：40×22 轨道 + ⌀16 圆把手；旧右边界 709 = 卡右 723 − 14，
/// Step 1 外沿统一 724 后页内控件待 Step 3/4 复测）
pub const TOGGLE_W: f32 = 40.0;
pub const TOGGLE_H: f32 = 22.0;
/// 弹出式选择的最小宽度
pub const POPUP_MIN_W: f32 = 98.0;
/// 控件圆角
pub const RADIUS: u8 = 6;
/// 卡片圆角
pub const CARD_RADIUS: u8 = crate::layout::grid::RADIUS_LG;
