//! 编辑器浮动界面几何（padada `images/editor.png` 实测，单位逻辑点）。
//!
//! 截图是 2x 渲染；这里的值 = 截图像素 / 2。

/// 右侧动作竖栏宽度（80px @2x）
pub const ACTION_W: f32 = 40.0;
/// 竖栏圆角
pub const ACTION_RADIUS: u8 = 9;
/// 单个动作的纵向槽高（图标中心间距 76px @2x）
pub const ACTION_SLOT: f32 = 40.0;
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
/// 2+1 收敛后定为 34pt，图标 19pt；默认 18 个工具 + 4 组分隔一行 ≤720pt。
pub const TOOL_TILE: f32 = 32.0;
/// 相邻两格的间隙。比格子放大得少，避免一排按钮糊成一块。
pub const TOOL_GAP: f32 = 4.0;
/// 工具栏内边距。
pub const TOOL_PAD: f32 = 6.0;
/// 格内图标边长。跟格子同比放大，形状不改。
pub const TOOL_ICON: f32 = 18.0;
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

/// 拖动标注时显示对齐参考线的距离阈值（逻辑点）。
///
/// 用屏幕逻辑点而不是图片像素：缩放画布不改变"贴到多近才显示"的手感。
/// 视图层按 `图片距离 × 缩放比例` 与它比较。
pub const GUIDE_DISTANCE: f32 = 3.0;
/// 对齐参考线宽度（逻辑点）。
pub const GUIDE_WIDTH: f32 = 1.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// 参考线必须比手柄命中区更细、更"敏感"，三者顺序不能反。
    #[test]
    fn guides_are_finer_than_the_handle_hit_zone() {
        assert!(GUIDE_WIDTH > 0.0 && GUIDE_WIDTH < GUIDE_DISTANCE && GUIDE_DISTANCE < SELECTION_HIT);
    }
}
