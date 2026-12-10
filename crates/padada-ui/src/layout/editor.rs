//! 编辑器浮动界面几何（padada `images/editor.png` 实测，单位逻辑点）。
//!
//! 截图是 2x 渲染；这里的值 = 截图像素 / 2。

/// 右侧动作竖栏宽度（80px @2x）
pub const ACTION_W: f32 = 40.0;
/// 竖栏圆角
pub const ACTION_RADIUS: u8 = 9;
/// 单个动作的纵向槽高（图标中心间距 76px @2x）
pub const ACTION_SLOT: f32 = 38.0;
/// 竖栏上下内边距（首个图标中心 = 栏顶 + PAD + SLOT/2）
pub const ACTION_PAD: f32 = 10.0;
/// 图标绘制边长（各图标墨迹 22..37px @2x）
pub const ACTION_ICON: f32 = 17.0;
/// 竖栏与选区右边缘的水平间隙（17px @2x）
pub const ACTION_GAP: f32 = 8.5;
/// 竖栏底沿比选区底沿高出的量（8px @2x）
pub const ACTION_BOTTOM_INSET: f32 = 4.0;
/// 动作个数：长截图 / 上传 / 保存 / 钉图 / 录屏 / 取消 / 确认
pub const ACTION_COUNT: f32 = 7.0;

/// 竖栏总高（7 个槽 + 上下内边距）
pub const ACTION_H: f32 = ACTION_PAD * 2.0 + ACTION_COUNT * ACTION_SLOT;

/// 主工具栏一格的点击边长。
///
/// 真机量到的是 32pt，图标 16pt。那个尺寸在 Windows 上要点得很准，
/// 而且一排小图标不容易认。这里放到 44pt，图标 22pt，大约是原来的 1.4 倍，
/// 1536 宽的桌面仍然能把默认 23 个工具排成一行。
pub const TOOL_TILE: f32 = 44.0;
/// 相邻两格的间隙。比格子放大得少，避免一排按钮糊成一块。
pub const TOOL_GAP: f32 = 8.0;
/// 工具栏内边距。
pub const TOOL_PAD: f32 = 6.0;
/// 格内图标边长。跟格子同比放大，形状不改。
pub const TOOL_ICON: f32 = 22.0;
/// 工具栏与选区边缘的间距。
pub const TOOL_BAR_GAP: f32 = 7.0;
/// 换行后两行之间的间隙。
pub const TOOL_ROW_GAP: f32 = 4.0;

/// 浮动条与窗口边沿的最小距离。四条（工具栏/样式条/动作栏/竖栏）共用。
pub const SCREEN_MARGIN: f32 = 8.0;
/// 两条浮动条之间的最小缝：任何两条都不许贴在一起（更不许互相遮挡）。
pub const BAR_GAP: f32 = 6.0;

/// Keep a grabbable portion of a canvas visible after panning.
pub const PAN_VISIBLE_EDGE: f32 = 40.0;
/// 选区手柄与绿框边沿的命中半径（逻辑点）。手柄圆半径 4，再留一圈才点得中。
pub const SELECTION_HIT: f32 = 7.0;
