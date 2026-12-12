//! 界面几何的**唯一真源**。
//!
//! # 为什么要有这个文件
//!
//! 之前这些数字散落在 `widgets.rs` 和 `settings_panel.rs` 里，看着各管一块，
//! 实际互相咬合：侧栏底边一变，列表可视区就跟着变；行内距一变，所有页的文字
//! 基线都动；卡片左边界一变，标题、分割线、右侧控件全偏。结果是「改一处、
//! 别处坏」，而且坏了不容易发现。
//!
//! 现在**所有尺寸只在这里定义一次**，页面只管用。要调就改这里，
//! 然后跑 `tools/ui_check.py` 做回归（它会逐页截图量锚点）。
//!
//! # 约束
//!
//! - 只放数值，不放颜色（颜色在 `theme`，换肤要能改）。
//! - 不允许在页面里写几何字面量；确需一次性的临时偏移，就地写注释说明原因。
//! - 本文件末尾的测试是**不变量测试**：相互咬合的边必须保持顺序关系，
//!   否则界面会出现「文字压住文字」「内容跑到面板外」这类问题。


// ===================== 窗口 =====================

/// 设置窗口默认逻辑尺寸（规范 Q2：880×640，可缩放）
pub const WINDOW_W: f32 = 880.0;
pub const WINDOW_H: f32 = 640.0;
/// 最小窗口尺寸（规范 Q2）
pub const WINDOW_MIN_W: f32 = 780.0;
pub const WINDOW_MIN_H: f32 = 560.0;
/// 窗口外轮廓圆角（规范 radius LG）
pub const WINDOW_RADIUS: u8 = 12;


pub mod grid;
pub mod side;
pub mod editor;
pub mod content;
pub mod row;
pub mod recording;
pub mod control;
pub mod shortcuts;
pub mod tool_grid;
pub mod capture;
pub mod scroll;
pub mod history;
pub mod history_popup;
pub mod files;
pub mod imagehost;


// ===================== 由上面推导出来的量 =====================

/// 侧栏面板矩形（相对窗口左上角）
pub fn side_panel() -> (f32, f32, f32, f32) {
    (
        side::PAD,
        side::TOP,
        side::W,
        WINDOW_H - side::TOP - side::BOTTOM,
    )
}

/// 侧栏列表可视区底边 —— 必须停在「退出应用」上沿，
/// 否则后面的条目会滚到退出按钮底下，文字互相压住。
pub fn nav_list_bottom() -> f32 {
    // 留 6px 呼吸位：列表最后一行贴着「退出应用」时，两行文字看上去像挤在一起
    side::QUIT_CENTER_Y - side::ITEM_H / 2.0 - side::NAV_LIST_GAP
}

/// 「退出应用」行矩形
pub fn quit_row() -> (f32, f32, f32, f32) {
    (
        side::PAD,
        side::QUIT_CENTER_Y - side::ITEM_H / 2.0,
        side::W,
        side::ITEM_H,
    )
}

/// 卡片（设置页内容卡）的水平范围
pub fn card_x() -> (f32, f32) {
    (
        side::PAD + side::W + content::PANEL_X + content::PANEL_PAD,
        WINDOW_W - content::PANEL_RIGHT - content::PANEL_PAD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 侧栏面板必须完整包住列表和退出项。
    #[test]
    fn panel_covers_list_and_quit() {
        let (_, top, _, h) = side_panel();
        let bottom = top + h;
        assert!(bottom > nav_list_bottom(), "面板底边必须在列表底边之下");
        assert!(
            bottom >= side::QUIT_CENTER_Y + side::ITEM_H / 2.0,
            "面板底边必须包住退出项（否则文字会掉到窗口底色上）"
        );
    }

    /// 列表必须停在退出项上沿，不能与退出项重叠。
    #[test]
    fn list_stops_above_quit() {
        let (_, qtop, _, _) = quit_row();
        assert!(
            nav_list_bottom() <= qtop + 0.5,
            "列表底边不能压进退出项，否则两段文字会叠在一起"
        );
    }

    /// 卡片必须落在侧栏右侧、窗口右侧留白之内。
    #[test]
    fn card_inside_window() {
        let (left, right) = card_x();
        let side_right = side::PAD + side::W;
        assert!(left > side_right, "卡片不能压到侧栏");
        assert!(right < WINDOW_W, "卡片不能超出窗口");
        assert!(right - left > 300.0, "卡片过窄，说明常量被改坏了");
    }

    /// 内容区必须能放下标题 + 至少一行卡片。
    #[test]
    fn content_fits_title_and_row() {
        let usable = WINDOW_H - content::TOP - content::BOTTOM;
        assert!(
            usable > content::TITLE_H + content::TITLE_GAP + row::H,
            "内容区高度不够放下标题和一行"
        );
    }

    /// 侧栏一屏要放得下当前菜单（7 项）。
    #[test]
    fn sidebar_shows_enough_items() {
        let visible = (nav_list_bottom() - side::TOP - side::LIST_TOP) / (side::ITEM_H + side::ITEM_GAP);
        assert!(visible >= 6.5, "一屏可见条目过少：{visible}");
    }
}

