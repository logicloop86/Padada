//! `layout` 的 tool_grid 分组（数值唯一真源）。

// ===================== 工具栏页 =====================


// ---- 工具格 ----
/// 格宽（实测 34）
pub const TILE_W: f32 = 34.0;
/// 格高（实测 44）
pub const TILE_H: f32 = 44.0;
/// 格间距（横向纵向都是 8）
pub const GAP: f32 = 8.0;
/// 格圆角（原版 8）
pub const TILE_RADIUS: u8 = 8;
/// 空槽位相对格位的内缩（原版 inset 1）
pub const TILE_INSET: f32 = 1.0;

/// 角标高（原版 13）
pub const BADGE_H: f32 = 13.0;
/// 角标左右内缩（原版 3）
pub const BADGE_INSET: f32 = 3.0;
/// 角标圆角（原版 4.5，egui 只能整数取 5）
pub const BADGE_RADIUS: u8 = 5;

/// 图标中心距格顶（实测 13.5）
pub const ICON_CENTER_DY: f32 = 14.0;
/// 图标绘制区边长（SF Symbols 15pt 的视觉框 ≈16）
/// 真机 SF Symbol 的**墨迹**实测：最宽 18px（矩形、聚光）、最窄 11px（箭头、A 笔），
/// 说明真机实际渲染画布约 18–20px，不是 16px。定 16 会让所有图标系统性地小一圈。
pub const ICON_SIZE: f32 = 18.0;

// ---- 页面排版（来自源码：stack spacing 8 / 卡片内距 16 / 卡片间距 14）----
/// 卡片内距
/// 工具栏页专属：本页卡片比其它页**再窄 17px**（实测卡片右边界 706，其它页 723）。
/// 原因不在我们这边——真机本页的 ScrollView 用的是占位式 scroller，
/// 其它页（通用/录制/截图/历史/文件/图床）都是 723 不占位。照抄实测，不要统一。
pub const CARD_RIGHT_INSET: f32 = 17.0;
pub const CARD_PAD: f32 = 16.0;
/// 两张卡片之间的间距
pub const CARD_GAP: f32 = 14.0;
/// 卡片圆角
pub const CARD_RADIUS: u8 = 12;
/// 小节标题行高（13pt 苹方 ≈ 16）
pub const TITLE_H: f32 = 16.0;
/// 小节标题与说明之间
pub const TITLE_GAP: f32 = 2.0;
/// 说明文字行高（11pt ≈ 14）
pub const HINT_H: f32 = 14.0;
/// 说明与网格之间
pub const HINT_GAP: f32 = 10.0;
/// 网格与下一个小节标题之间
pub const SECTION_GAP: f32 = 16.0;
/// 最后一个网格与脚注之间
pub const NOTE_GAP: f32 = 14.0;

// ---- 预览卡 ----
/// 预览卡内距（源码 14）
pub const PREVIEW_PAD: f32 = 14.0;
/// 预览区高度（实测 199，由「侧工具栏 7 个 + 上下留白」推出来）
pub const PREVIEW_H: f32 = 199.0;
/// 预览区圆角
pub const PREVIEW_RADIUS: u8 = 8;
/// 选区左边距（源码 44）
pub const SEL_LEFT: f32 = 44.0;
/// 选区右侧留给侧工具栏（源码 70）
pub const SEL_RIGHT: f32 = 70.0;
/// 选区上方留白（源码 22）
pub const SEL_TOP: f32 = 22.0;
/// 选区下方留给主工具栏（源码：胶囊厚度 27 + 16 = 43）
pub const SEL_BOTTOM: f32 = 43.0;
/// 迷你按钮边长（源码 15）
pub const MINI_BTN: f32 = 15.0;
/// 迷你按钮间距（源码 3）
pub const MINI_GAP: f32 = 3.0;
/// 迷你条内距（源码 6）
pub const MINI_PAD: f32 = 6.0;
/// 迷你条与选区的距离（源码 10）
pub const MINI_OFFSET: f32 = 10.0;
/// 预览区左右安全边距（源码 14）
pub const PREVIEW_MARGIN: f32 = 16.0;
/// 选区虚线手柄边长（源码 5）
pub const HANDLE: f32 = 5.0;

/// 预览图里"截图区"的高度（实测：预览 199 高，截图区只到 176，下面 24px 是示例图底部）
///
/// 这一条解释了工具栏页预览里最反直觉的现象：**主工具条只显示 10px**。
/// 主条本身还是 27 高、起点 275（= 选区底 265 + 10），但截图区在 284 处截断，
/// 于是 27 高只露出 9px，条内 15px 的图标被裁到只剩底边一行 —— 真机就是这样。
pub const MOCK_H: f32 = 176.0;
/// 侧工具条最小高度（实测 154 = 130..284；7 个按钮内容只有 135，底部留 19 空）
pub const SIDE_MIN_H: f32 = 154.0;
/// 示例图底部浅色胶囊：左内缩（实测 303 - 预览左 286）
pub const MOCK_PILL_X0: f32 = 17.0;
/// 示例图底部浅色胶囊：右端（实测 636 - 286）
pub const MOCK_PILL_X1: f32 = 350.0;
/// 示例图底部浅色胶囊：距预览顶（实测 288 - 108）
pub const MOCK_PILL_DY: f32 = 180.0;
/// 示例图底部浅色胶囊：高（实测 288..298 = 11 行）
pub const MOCK_PILL_H: f32 = 11.0;
/// 示例图底部右侧淡色块：右端（实测 676 - 286）
pub const MOCK_BLOCK_X1: f32 = 390.0;
