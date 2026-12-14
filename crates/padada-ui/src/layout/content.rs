//! `layout` 的 content 分组（数值唯一真源）。
//!
//! CapCap 轻量化口径：内容区是**一整块单层表面**（顶栏之下、侧栏之右），
//! 不再有"浮在窗口上的圆角大面板 + 卡中卡"。页边距 32、模块间距 24，
//! 页面标题 17/600 直接落在表面左上，行与行只用 1px 极淡分隔线。

// ===================== 内容区 =====================

/// 内容表面左上角相对窗口左上角（顶栏之下、侧栏之右）。
pub const SURFACE_LEFT: f32 = crate::layout::side::W;
pub const SURFACE_TOP: f32 = crate::layout::side::TOP;

/// 页面内边距（规范：32px）
pub const PAGE_PAD: f32 = 32.0;
/// 页面顶部内边距（标题上沿离表面顶 28）
pub const PAGE_TOP: f32 = 28.0;
/// 页面底部内边距
pub const PAGE_BOTTOM: f32 = 24.0;

/// 页面标题占位高度（17pt 标题行盒 24）
pub const TITLE_H: f32 = 24.0;
/// 标题与第一组内容之间的空隙（规范 22）
pub const TITLE_GAP: f32 = 22.0;
/// 模块（分组）之间的间距（规范 24）
pub const SECTION_GAP: f32 = 24.0;

// ---- 旧名兼容（外壳与历史测试仍引用；新代码请用上面的常量）----
/// 旧「大面板左内距」= 页面左右内边距。
pub const PANEL_PAD: f32 = PAGE_PAD;
/// 旧「大面板圆角」：单层表面不再画圆角，保留常量给历史测试。
pub const PANEL_RADIUS: u8 = 0;
/// 旧「面板左边界距侧栏右边界」：单层表面贴侧栏，故为 0。
pub const PANEL_X: f32 = 0.0;
/// 旧「面板右边界距窗口右边」：单层表面贴窗口右边，故为 0。
pub const PANEL_RIGHT: f32 = 0.0;
/// 旧「面板顶边」。
pub const PANEL_TOP: f32 = SURFACE_TOP;
/// 旧「面板底边」。
pub const PANEL_BOTTOM: f32 = 0.0;

/// 滚动条宽（12，轻量化后仍细）
pub const SCROLLBAR_W: f32 = 5.0;
/// 滚动条右边缘距表面右边（留 6 的呼吸位）
pub const SCROLLBAR_INSET: f32 = 5.0;
/// 滚动条下沿相对视口底的上收
pub const SCROLLBAR_BOTTOM: f32 = 0.0;
/// 滚动条最小高度
pub const SCROLLBAR_MIN_H: f32 = 28.0;
/// 滚动条圆角
pub const SCROLLBAR_RADIUS: u8 = 255;

/// 旧内容左缩进（保留给旧测试）。
pub const X: f32 = PAGE_PAD;
/// 旧内容右缩进（保留给旧测试）。
pub const RIGHT: f32 = PAGE_PAD;
/// 旧内容区顶。
pub const TOP: f32 = SURFACE_TOP + PAGE_TOP;
/// 旧内容区底。
pub const BOTTOM: f32 = PAGE_BOTTOM;
/// 滚动内容底部内边距（保持 0：滚到底时最后一行贴视口底）。
pub const SCROLL_PAD_BOTTOM: f32 = 0.0;
