//! 编辑器浮动界面几何（capcap `images/editor.png` 实测，单位逻辑点）。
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

// ---------- 文字输入浮层 ----------
/// 输入框高度（与工具栏格同一视觉重量）
pub const TEXT_FIELD_H: f32 = 24.0;
/// 输入框最小宽度（空框也要容得下占位提示）
pub const TEXT_FIELD_MIN_W: f32 = 150.0;
/// 输入框最大宽度（再长就框内横向滚动，不许撑出屏幕）
pub const TEXT_FIELD_MAX_W: f32 = 340.0;
/// 浮层左右内边距
pub const TEXT_PAD: i8 = 6;
/// 浮层上下内边距
pub const TEXT_PAD_Y: i8 = 4;
/// 浮层圆角
pub const TEXT_RADIUS: u8 = 8;
/// 输入框与「完成」按钮的间隙
pub const TEXT_GAP: f32 = 6.0;
/// 「完成」按钮宽度
pub const TEXT_BTN_W: f32 = 46.0;
