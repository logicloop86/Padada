//! `layout` 的 capture 分组（数值唯一真源）。

// ===================== 截图与贴图页 =====================
//
// 全部来自真机实测（capcap 1.7.27 / 760×560 / 滚 0）。这里只放**卡片内部**的
// 纵向节奏：卡片左右内边距、宽度由调用方按 `PAD` 与滚条宽度算。

/// 卡片之间的间隙（实测 13，比工具栏页紧 1）
pub const CARD_GAP: f32 = 13.0;
/// 卡片左右内边距（真机文字墨迹起于卡沿 +14，滑杆轨道 286..692 也是 +14）
pub const PAD: f32 = 14.0;

/// 卡片 1（倒计时秒数）：94..207
pub const C1_H: f32 = 113.0;
/// 标题/值文本的墨迹中心（相对卡片顶）
pub const C1_HEAD_DY: f32 = 21.5;
/// 滑杆中心的纵向位置
pub const C1_SLIDER_DY: f32 = 50.5;
/// 说明文字墨迹中心
pub const C1_HINT_DY: f32 = 78.5;

/// 卡片 2（窗口截图阴影 + 投影大小 + 预览）：220..504
pub const C2_H: f32 = 284.0;
pub const C2_HEAD_DY: f32 = 22.0;
pub const C2_SUB_DY: f32 = 38.5;
pub const C2_SEP_DY: f32 = 66.0;
pub const C2_SIZE_DY: f32 = 84.5;
pub const C2_SLIDER_DY: f32 = 109.5;
/// 卡宽裁减：真机这一页卡右沿 706（宽 434），比其它页的 451 窄 17。
pub const CARD_WIDTH_TRIM: f32 = 17.0;
/// 插图左右缩进（真机 286..692，相对卡沿 14）。
pub const PREVIEW_PAD: f32 = 14.0;
pub const C2_PREVIEW_TOP: f32 = 127.0;
pub const C2_PREVIEW_H: f32 = 120.0;
pub const C2_HINT_DY: f32 = 263.5;

/// 卡片 3（贴图跨桌面显示）：517..577
pub const C3_H: f32 = 60.0;
pub const C3_HEAD_DY: f32 = 21.5;
pub const C3_SUB_DY: f32 = 37.5;

/// 本页的开关是 large 尺寸（42×21），通用页是 34×20——真机就是这样，不要统一。
pub const TOGGLE_W: f32 = 42.0;
pub const TOGGLE_H: f32 = 21.0;
/// 开关的纵向中心：比标题墨迹低 7px（开关在「标题+副标题」整行里居中，不是与标题对齐）
pub const TOGGLE_DY: f32 = 29.5;

/// 预览插图：浅色渐变底 + 一枚带投影的小窗口
pub const PREVIEW_RADIUS: u8 = 6;
/// 渐变两端（上、下）
pub const PREVIEW_TOP: (u8, u8, u8) = (201, 209, 223);
pub const PREVIEW_BOTTOM: (u8, u8, u8) = (172, 179, 195);
/// 小窗口（相对预览区左上）
pub const WIN_X: f32 = 100.0;
pub const WIN_Y: f32 = 26.0;
pub const WIN_W: f32 = 208.0;
pub const WIN_H: f32 = 63.0;
pub const WIN_RADIUS: u8 = 6;
/// 窗口标题栏高度与底色（真机：上 15px 是 #F1F1F1，下面是纯白，中间没有分隔线）
pub const WIN_BAR_H: f32 = 15.0;
pub const WIN_BAR: (u8, u8, u8) = (241, 241, 241);
/// 窗口左上角三个红绿灯：直径、间距、距窗口左/上
// 真机三枚灯 ⌀7、中心距 11.5，红心 (397,380.5)；窗口左 386、顶 373。
pub const DOT_D: f32 = 7.0;
pub const DOT_GAP: f32 = 4.5;
pub const DOT_LEFT: f32 = 7.5;
pub const DOT_TOP: f32 = 4.0;
