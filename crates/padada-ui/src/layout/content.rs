//! `layout` 的 content 分组（数值唯一真源）。

// ===================== 内容区 =====================


/// 大面板：左边界距侧栏右边界（实测描边列 x=250，侧栏右 229）
pub const PANEL_X: f32 = 12.0;
/// 大面板：右边界距窗口右边（实测描边列 x=746）
pub const PANEL_RIGHT: f32 = 12.0;
/// 大面板：顶边（实测上描边 y=38，与侧栏面板同顶）
pub const PANEL_TOP: f32 = 40.0;
/// 大面板：底边（实测下描边 y=545）
pub const PANEL_BOTTOM: f32 = 12.0;
/// 大面板圆角
pub const PANEL_RADIUS: u8 = 12;
/// 大面板左右内距（标题/卡片 x=272 = 250 + 22；卡片右 724 = 746 - 22，两侧对称）
pub const PANEL_PAD: f32 = 24.0;

/// 滚动条宽（实测 handle/track x 732..742，11px）
pub const SCROLLBAR_W: f32 = 8.0;
/// 滚动条右边缘距面板右描边（面板右 746、条右沿 743）
pub const SCROLLBAR_INSET: f32 = 4.0;
/// 滚动条下沿相对视口底的上收（真机轨道 93..536，视口到 546）
pub const SCROLLBAR_BOTTOM: f32 = 0.0;
/// 滚动条最小高度（按比例算，实测 handle 165 / 视口 444 正好是内容比例，不再额外抬）
pub const SCROLLBAR_MIN_H: f32 = 20.0;
/// 滚动条圆角（12 宽全圆）
pub const SCROLLBAR_RADIUS: u8 = 4;

/// 内容区左边与侧栏右边界的偏移（实测卡片左边界 x=272，侧栏右 229）
/// 旧内容左缩进（外壳已改用 PANEL_X/PANEL_PAD，保留给旧测试）。
pub const X: f32 = 24.0;
/// 内容区右边与窗口右边的距离（实测卡片右边界 x=724）
/// 旧内容右缩进（外壳已改用 PANEL_RIGHT/PANEL_PAD）。
pub const RIGHT: f32 = 24.0;
/// 内容区顶（页面标题顶）
pub const TOP: f32 = 40.0;
/// 内容区底与窗口底的距离（实测卡片可画到 y=546，视口底就是 546）
pub const BOTTOM: f32 = 12.0;
/// 页面标题占位高度（标题字形 59..76，占位到 81）
pub const TITLE_H: f32 = 28.0;
/// 滚动内容底部内边距。
///
/// 实测为 **0**：让内容底与视口底齐平后，文件页滚到底时的输入框/分隔线
/// 才与真机逐像素对齐（真机 368/430，我方 369/431）。加任何正值都会把
/// 整页往上顶同样的距离，之前 14 让整卡上移 14px，是典型的"猜一个留白"。
pub const SCROLL_PAD_BOTTOM: f32 = 0.0;
/// 标题与卡片之间的空隙（实测卡片顶 y=94 = 59 + 22 + 13）
pub const TITLE_GAP: f32 = 16.0;
