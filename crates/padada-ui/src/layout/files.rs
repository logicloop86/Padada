//! `layout` 的 files 分组（数值唯一真源）。

/// 组标题行（单层表面上的小节标题）
pub const GROUP_H: f32 = 40.0;
/// 普通行（标题 + 右侧控件）
pub const ROW_H: f32 = 48.0;
/// 开关行（标题 + 说明，比普通行高）
pub const TOGGLE_H: f32 = 56.0;
/// 路径文字列相对**行矩形左**的偏移（真机「保存路径」卡 ink 起 x=374，行矩形左 273）
pub const PATH_DX: f32 = 101.0;
/// 行内小按钮宽（「选择」「显示」）
pub const BTN_W: f32 = 44.0;
/// 两个小按钮之间的间距
pub const BTN_GAP: f32 = 8.0;
/// 两个小按钮组的右端相对行右的内缩（真机「显示」按钮墨迹 661..681）
pub const BTN_RIGHT: f32 = 12.5;
/// 模板输入框高（规范：32 热区）
pub const FIELD_H: f32 = 32.0;
/// 带输入框的行高（输入框 + 下面一行预览）
pub const ROW_INPUT_H: f32 = 76.0;
/// 变量行高
pub const ROW_VAR_H: f32 = 48.0;
/// 变量胶囊高（真机 492..511）
pub const CHIP_H: f32 = 20.0;
/// 胶囊左右内边距（真机「日期」胶囊 419..453、文字 421..449）
pub const CHIP_PAD_X: f32 = 7.0;
/// 变量胶囊之间的间距（真机 453 → 467）
pub const CHIP_GAP: f32 = 14.0;
/// 变量胶囊右端相对卡片右沿的内缩（旧真机 682 vs 706；外沿统一后本步未重算）
// 真机实测：最后一个胶囊"尺寸"右边界 692，与输入框/下拉的右边界完全对齐
// （旧口径：卡右描边 706 − ROW_PAD 13 − 1）。
// 注：卡内可用宽右边界旧实测 703，故再 −3；Step 3/4 页面重做时统一复测。
pub const CHIP_RIGHT: f32 = 11.0;
/// 正文列相对行左的偏移（真机行左 274 → 输入框左 333）
pub const VALUE_DX: f32 = 60.0;
/// 输入框内文字左内边距（真机框左 333 → 文字 ink 340）
pub const FIELD_PAD_X: f32 = 10.0;
/// 预览文字左缩进（真机预览 ink 334，几乎贴着框左）
pub const PREVIEW_DX: f32 = 1.0;
/// 预设下拉宽（真机 454..692）
// 真机实测：预设下拉按钮 x 453..692（宽 240），右侧距卡右描边 14（= ROW_PAD 13 + 1）。
pub const PRESET_W: f32 = 240.0;
/// 输入框顶相对行顶
pub const FIELD_DY: f32 = 8.0;
/// 预览文字中心相对行顶
pub const PREVIEW_DY: f32 = 56.0;
