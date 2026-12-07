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

/// 设置窗口逻辑尺寸（实测 capcap 760×560，不可缩放）
pub const WINDOW_W: f32 = 760.0;
pub const WINDOW_H: f32 = 560.0;
/// 窗口外轮廓圆角
pub const WINDOW_RADIUS: u8 = 10;

// ===================== 侧栏 =====================

pub mod side {
    /// 设置窗左上角三个圆点：直径 14、中心间距 23（间隙 9）、
    /// 第一点左沿 9、上沿 9（真机实测 x 9..22 / 32..45 / 55..68，y 9..22）。
    pub const DOT_D: f32 = 14.0;
    pub const DOT_STEP: f32 = 23.0;
    pub const DOT_LEFT: f32 = 9.0;
    pub const DOT_TOP: f32 = 9.0;
    /// 侧栏与窗口左右边的距离
    pub const PAD: f32 = 14.0;
    /// 自绘顶栏高度（capcap 无系统标题栏，顶栏可拖拽）
    pub const TOP: f32 = 38.0;
    /// 面板底边与窗口底的距离（实测底边 y=536）
    pub const BOTTOM: f32 = 24.0;
    /// 面板宽度（x 14→229）
    pub const W: f32 = 215.0;
    /// 条目高
    pub const ITEM_H: f32 = 46.0;
    /// 组内条目间隙（46+6=52 的行节奏）
    pub const ITEM_GAP: f32 = 6.0;
    /// 组间间隙（实测组节奏 67 = 46+21；23 会顶掉第 7 行锚点，别乱调）
    pub const GROUP_GAP: f32 = 21.0;
    /// 列表左右内缩
    pub const LIST_INSET: f32 = 8.0;
    /// 列表顶部内缩
    pub const LIST_TOP: f32 = 16.0;
    /// 条目左内缩（胶囊左边界 = 面板左 + 14，实测 x=28）
    pub const ITEM_INSET: f32 = 14.0;
    /// 条目右内缩（胶囊右边界 = 面板右 - 6，实测 x=223）
    pub const ITEM_INSET_RIGHT: f32 = 6.0;
    /// 图标中心距条目左边的距离（实测图标方块 36..62）
    pub const ICON_LEFT: f32 = 25.5;
    /// 图标中心相对**行框中心**的垂直偏移。
    ///
    /// 真机图标是与「文字字形」垂直居中的，而 egui 里的 `rect.center()` 给的是
    /// **行框**中心；汉字字形在行框内偏上约 2px，所以图标必须跟着上移同样的量，
    /// 否则整条侧栏的图标会比文字低一档（2026-12-05 实测 chip 中心差 2px）。
    pub const ICON_DY: f32 = -3.0;
    /// 文字距条目左边的距离（实测文字起点 x=81）
    pub const TEXT_LEFT: f32 = 53.0;
    /// 「退出应用」文字中线（实测 y=512）
    pub const QUIT_CENTER_Y: f32 = 512.0;
    /// 列表底与「退出应用」之间的呼吸位
    pub const NAV_LIST_GAP: f32 = 13.0;
    /// 图标底衬：正方形（原版是 26×26 带 1px 描边的圆角方块，不是扁矩形）
    pub const ICON_CHIP: f32 = 26.0;
    /// 底衬圆角
    pub const ICON_CHIP_RADIUS: f32 = 9.0;
    /// 底衬内图标的可用边长。线标按这个正方形归一化绘制。
    pub const ICON_GLYPH: f32 = 20.0;
    /// 顶栏产品名左内距
    pub const TITLE_TEXT_X: f32 = 16.0;
    /// 产品名与关闭按钮之间的空隙
    pub const TITLE_TEXT_GAP: f32 = 8.0;
    /// 关闭按钮边长
    pub const TITLE_CLOSE: f32 = 22.0;
    /// 关闭按钮距窗口右边
    pub const TITLE_CLOSE_INSET: f32 = 12.0;
    /// 关闭按钮圆角
    pub const TITLE_CLOSE_RADIUS: u8 = 6;
    /// 叉号相对按钮内缩
    pub const TITLE_CLOSE_PAD: f32 = 6.0;
    /// 叉号笔画宽
    pub const TITLE_MARK_STROKE: f32 = 1.4;
    /// 分组分隔线左右内缩
    /// 分组分隔线左右各内缩多少（实测线 x=65..188，列表 28..223 → 内缩 36）
    pub const NAV_SEP_INSET: f32 = 36.0;
    /// 分组分隔线相对「组间间隙中点」的纵向修正（实测真机在中点上方 2px）
    pub const NAV_SEP_DY: f32 = -2.0;
}

// ===================== 内容区 =====================

pub mod content {
    /// 大面板：左边界距侧栏右边界（实测描边列 x=250，侧栏右 229）
    pub const PANEL_X: f32 = 21.0;
    /// 大面板：右边界距窗口右边（实测描边列 x=746）
    pub const PANEL_RIGHT: f32 = 14.0;
    /// 大面板：顶边（实测上描边 y=38，与侧栏面板同顶）
    pub const PANEL_TOP: f32 = 38.0;
    /// 大面板：底边（实测下描边 y=545）
    pub const PANEL_BOTTOM: f32 = 15.0;
    /// 大面板圆角
    pub const PANEL_RADIUS: u8 = 12;
    /// 大面板左右内距（标题/卡片 x=272 = 250 + 22；卡片右 724 = 746 - 22，两侧对称）
    pub const PANEL_PAD: f32 = 22.0;

    /// 滚动条宽（实测 handle/track x 732..742，11px）
    pub const SCROLLBAR_W: f32 = 11.0;
    /// 滚动条右边缘距面板右描边（面板右 746、条右沿 743）
    pub const SCROLLBAR_INSET: f32 = 3.0;
    /// 滚动条下沿相对视口底的上收（真机轨道 93..536，视口到 546）
    pub const SCROLLBAR_BOTTOM: f32 = 10.0;
    /// 滚动条最小高度（按比例算，实测 handle 165 / 视口 444 正好是内容比例，不再额外抬）
    pub const SCROLLBAR_MIN_H: f32 = 20.0;
    /// 滚动条圆角（12 宽全圆）
    pub const SCROLLBAR_RADIUS: u8 = 6;

    /// 内容区左边与侧栏右边界的偏移（实测卡片左边界 x=272，侧栏右 229）
    pub const X: f32 = 43.0;
    /// 内容区右边与窗口右边的距离（实测卡片右边界 x=724）
    pub const RIGHT: f32 = 36.0;
    /// 内容区顶（页面标题顶）
    pub const TOP: f32 = 59.0;
    /// 内容区底与窗口底的距离（实测卡片可画到 y=546，视口底就是 546）
    pub const BOTTOM: f32 = 14.0;
    /// 页面标题占位高度（标题字形 59..76，占位到 81）
    pub const TITLE_H: f32 = 22.0;
    /// 滚动内容底部内边距。
    ///
    /// 实测为 **0**：让内容底与视口底齐平后，文件页滚到底时的输入框/分隔线
    /// 才与真机逐像素对齐（真机 368/430，我方 369/431）。加任何正值都会把
    /// 整页往上顶同样的距离，之前 14 让整卡上移 14px，是典型的"猜一个留白"。
    pub const SCROLL_PAD_BOTTOM: f32 = 0.0;
    /// 标题与卡片之间的空隙（实测卡片顶 y=94 = 59 + 22 + 13）
    pub const TITLE_GAP: f32 = 13.0;
}

// ===================== 卡内行 =====================

pub mod row {
    /// 单行高（真机通用页实测：卡片 94 起，分隔线 142 / 179 / 216）
    /// 94→142 是首行 48，142→179 与 179→216 是 37。
    pub const H: f32 = 37.0;
    /// 卡片首行额外高度：真机首行 48 而不是 37，内容在 48 里垂直居中。
    /// 只有「卡片第一行」加这一段，中间行一律 37。
    pub const FIRST_EXTRA: f32 = 10.0;
    /// 带副标题的行高（真机 216→274 = 58，274 即卡片底描边所在行）
    pub const H_SUB: f32 = 58.0;
    /// 行左右内边距（真机文字 ink 左边界 x=286 = 卡片描边 272 + 13 + 1）
    pub const PAD: f32 = 13.0;
    /// 「标题 + 徽章 / 说明 / 右侧箭头」的导航行高（权限页实测 62：94→156→217→280）
    pub const H_LINK: f32 = 62.0;
    /// 权限页三行高度（真机分隔线 157/217/280，卡顶 95）：62 / 60 / 63。
    pub const PERMISSION_HS: [f32; 3] = [62.0, 60.0, 63.0];
    /// 三行文字的垂直微调（真机文字等距 60，首行多 1.5）。
    pub const PERMISSION_DY: [f32; 3] = [0.0, -1.5, -1.5];
    /// 导航行里标题基线的纵向偏移（行顶 +25 是字形中心，实测 y=119）
    /// 标题墨迹相对行顶的中心（真机三行 118/178.5/238.5，行顶 96/158/218）。
    /// 行高不等（62/60/63）但文字等距 60 排，所以第 2、3 行额外 -1.5/-1.5 由页面传入。
    pub const LINK_TITLE_DY: f32 = 25.5;
    /// 导航行里说明文字的纵向偏移（实测字形中心 y=137.5）
    pub const LINK_SUB_DY: f32 = 46.5;
    /// 右侧箭头距行右边的距离（实测中心 x=706，卡片右 723）
    pub const LINK_CHEVRON_RIGHT: f32 = 15.0;
    /// 58 高带副标题行里标题字形中心相对行顶（实测 216..274 行，标题 ink 中心 +18.5）
    pub const SUB_TITLE_DY: f32 = 18.5;
    /// 同上，副标题字形中心（实测 +39）
    pub const SUB_TEXT_DY: f32 = 39.0;
}

// ===================== 录制页 =====================

/// 录制页（设置第 4 项）实测：卡 272..723 / 94..340，
/// 分隔线 140 / 217 / 294，四行高度依次 46 / 77 / 77 / 46。
/// 与「文件与输出」页不同——那页开关行 57.5、普通行 41，两页行高互不通用。
pub mod recording {
    /// 四行高度（真机分隔线 140/217/294、卡 94..340 反推）。
    ///
    /// 为什么不是整齐的 46/77/77/46：真机 AppKit 的行矩形是 94..141 / 141..218 /
    /// 218..295 / 295..341，分隔线是**覆盖画在行末那一行**上的（不占布局）。
    /// 所以每行都比"线间距"多 1，最后少 1 收在 341（描边压 340）。
    /// 这样行内居中控件（开关 171..186、下拉 108..127 / 307..326）才对得上真机。
    pub const ROW_H1: f32 = 47.0;
    pub const ROW_H2: f32 = 77.0;
    pub const ROW_H3: f32 = 76.0;
    pub const ROW_H4: f32 = 47.0;
    pub const SUB_TITLE_DY: f32 = 30.0;
    pub const SUB_TEXT_DY: f32 = 50.0;
    pub const SELECT_W: f32 = 150.0;
}

// ===================== 控件 =====================

pub mod control {
    /// 弹出式选择 / 次级按钮 / 快捷键胶囊的统一高度（真机下拉框 108..127 = 20）
    pub const H: f32 = 20.0;
    /// 胶囊开关（真机通用页实测 44×20，右边界 709 = 卡片右 723 - 14）
    pub const TOGGLE_W: f32 = 44.0;
    /// 大号开关（设置里"双行说明"的行用它）：真机轨道 42×20、把手 25×16 胶囊。
    pub const SUB_TOGGLE_W: f32 = 44.0;
    pub const SUB_TOGGLE_H: f32 = 20.0;
    pub const TOGGLE_H: f32 = 20.0;
    /// 弹出式选择的最小宽度
    pub const POPUP_MIN_W: f32 = 98.0;
    /// 控件圆角
    pub const RADIUS: u8 = 6;
    /// 卡片圆角
    pub const CARD_RADIUS: u8 = 10;
}

// ===================== 快捷键页 =====================

pub mod shortcuts {
    /// 每行独立块的固定高（实测第一行 95..142）
    pub const BLOCK_H: f32 = 47.0;
    /// 行块之间的间隙（实测 143..154 共 12px）
    pub const BLOCK_GAP: f32 = 12.0;
    /// 行块圆角
    pub const BLOCK_RADIUS: u8 = 8;
    /// 行节奏 = 块高 + 间隙（实测周期 59）
    pub const ROW_H: f32 = BLOCK_H + BLOCK_GAP;
    /// 录制按钮宽
    pub const BTN_W: f32 = 60.0;
    /// 快捷键胶囊宽
    pub const CAP_W: f32 = 108.0;
    /// 胶囊与按钮的间隙
    pub const GAP: f32 = 6.0;
}

// ===================== 工具栏页 =====================

pub mod tool_grid {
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
}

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
    (side::PAD + side::W + content::X, WINDOW_W - content::RIGHT)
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

// ===================== 截图与贴图页 =====================
//
// 全部来自真机实测（capcap 1.7.27 / 760×560 / 滚 0）。这里只放**卡片内部**的
// 纵向节奏：卡片左右内边距、宽度由调用方按 `PAD` 与滚条宽度算。
pub mod capture {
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
}

/// 「文件与输出」页专用度量（真机 capcap 1.7.27 实测）。
///
/// 该页行高与通用页不同：组标题 38 / 普通行 41 / 开关行 57.5。
/// 只此一份，禁止页面里写字面量。
/// 内容区滚动：真机滚动条是**占位**的（出现时卡片右边界从 723 收到 706）。
pub mod scroll {
    /// 滚动条出现时内容右侧让出的宽度（真机实测 17）
    pub const RESERVE: f32 = 17.0;
}

pub mod history {
    //! 历史记录页（真机 1.7.27 实测：卡 95..353、卡 2 365..546）。

    /// 第 1 行「缓存截图」：标题墨迹 110、副标题 128、开关中心 123.5
    pub const ROW_A_H: f32 = 52.0;
    /// 第 2 行「图片与媒体历史数量」：标题 162、滑杆 188..205
    pub const ROW_B_H: f32 = 79.0;
    /// 第 3 行「记录剪贴板文本与文件」：标题 241、副标题 259、开关 247..262
    pub const ROW_C_H: f32 = 52.0;
    /// 第 4 行「文本 / 文件历史数量」：标题 293、滑杆 319..337
    pub const ROW_D_H: f32 = 75.0;

    /// 滑杆行标题的排版偏移（真机墨迹 162 / 293，实测 12 正好落位）
    pub const TITLE_DY: f32 = 12.0;
    /// 副标题墨迹顶相对行顶（128 - 95）
    pub const SUB_DY: f32 = 33.0;
    /// 行内文字中心相对行顶（标题墨迹中心 116 - 95）
    pub const TITLE_CY: f32 = 21.0;
    /// 副标题中心相对行顶（`p.text` 居中按行盒，墨迹比行盒高 3，故 38+3）
    pub const SUB_CY: f32 = 41.0;
    /// 滑杆矩形顶相对行顶（188 - 147）
    pub const SLIDER_DY: f32 = 41.0;
    /// 刻度点首个相对轨道左（真机 345 - 284）
    pub const TICK_INSET: f32 = 3.0;
    /// 刻度点跨度（真机 345 → 624）
    pub const TICK_SPAN: f32 = 399.0;
    /// 行 2 的刻度点数（真机 10 个、间距 44，第一个压在把手下）
    pub const TICK_COUNT2: usize = 10;
    /// 行 1 的刻度点数（真机 20 个、间距 21）
    pub const TICK_COUNT: usize = 20;

    /// 第 2 张卡（显示方式示意图）：365 → 546
    pub const CARD2_H: f32 = 181.0;
    /// 卡 2 标题墨迹顶相对卡顶（381 - 365）
    pub const CARD2_TITLE_DY: f32 = 16.0;
    /// 卡 2 说明墨迹顶相对卡顶（411 - 365）
    pub const CARD2_HINT_DY: f32 = 46.0;
    /// 示意图「屏幕」相对卡顶（447 - 365），左右贴卡内沿、下贴卡底
    pub const SCREEN_DY: f32 = 82.0;
    /// 示意图黑面板宽 / 高（真机 344..634 × 468..545）
    pub const PANEL_W: f32 = 290.0;
    pub const PANEL_H: f32 = 77.0;
    /// 黑面板下沿相对屏幕底的内缩（545 - 545 = 0）
    pub const PANEL_BOTTOM: f32 = 0.0;
    pub const PANEL_RADIUS: u8 = 12;
    pub const SCREEN_RADIUS: u8 = 10;

    /// 面板内两行药丸（相对面板左上）
    pub const PILL_ROW1_Y: f32 = 12.0;
    pub const PILL_ROW1_H: f32 = 10.0;
    pub const PILL_ROW2_Y: f32 = 52.0;
    pub const PILL_ROW2_H: f32 = 8.0;
    /// 第二行的暗槽（真机 510..537、每个宽 55~56、圆角 7），药丸压在槽里
    pub const PILL_ROW2_SLOT_Y: f32 = 42.0;
    pub const PILL_ROW2_SLOT_H: f32 = 28.0;
    pub const PILL_ROW2_SLOT_RADIUS: u8 = 7;
    pub const PILL_ROW2_SLOTS: [(f32, f32); 4] = [(18.0, 56.0), (85.0, 55.0), (151.0, 55.0), (217.0, 56.0)];
    /// 第 1 行：(x, w)：362/46、418/34、462/34、506/34（相对面板左 344）
    pub const PILL_ROW1: [(f32, f32); 4] = [(18.0, 46.0), (74.0, 34.0), (118.0, 34.0), (162.0, 34.0)];
    /// 第 2 行：(x, w)：370/40、436/41、502/41、569/40
    pub const PILL_ROW2: [(f32, f32); 4] = [(26.0, 40.0), (92.0, 41.0), (158.0, 41.0), (225.0, 40.0)];
}

pub mod files {
    /// 组标题行（卡片顶部「保存路径」这种小字行）
    /// 本页卡片右沿 706（其它页 723）：卡内可用宽再减 19 才落到 706。
    pub const CARD_INSET: f32 = 19.0;
    // 真机：卡顶 95 → 第一条分隔线 132，即组标题行 37（旧值 38 让整页每行低 1px）
    pub const GROUP_H: f32 = 37.0;
    /// 普通行（标题 + 右侧控件）
    pub const ROW_H: f32 = 41.0;
    /// 开关行（真机这一页的开关行比普通行更高）
    // 真机开关行：分隔线 214 → 271，即 57
    pub const TOGGLE_H: f32 = 57.0;
    /// 路径文字列相对**行矩形左**的偏移（真机「保存路径」卡 ink 起 x=374，行矩形左 273）
    pub const PATH_DX: f32 = 101.0;
    /// 行内小按钮宽（「选择」「显示」）
    pub const BTN_W: f32 = 44.0;
    /// 两个小按钮之间的间距
    pub const BTN_GAP: f32 = 8.0;
    /// 两个小按钮组的右端相对行右的内缩（真机「显示」按钮墨迹 661..681）
    pub const BTN_RIGHT: f32 = 12.5;
    /// 模板输入框高（真机 371..394 = 23）
    pub const FIELD_H: f32 = 23.0;
    /// 带输入框的行高（输入框 + 下面一行预览）。真机 357→419 / 419→481。
    pub const ROW_INPUT_H: f32 = 62.0;
    /// 变量行高（真机 481→523）
    pub const ROW_VAR_H: f32 = 42.0;
    /// 变量胶囊高（真机 492..511）
    pub const CHIP_H: f32 = 20.0;
    /// 胶囊左右内边距（真机「日期」胶囊 419..453、文字 421..449）
    pub const CHIP_PAD_X: f32 = 7.0;
    /// 变量胶囊之间的间距（真机 453 → 467）
    pub const CHIP_GAP: f32 = 14.0;
    /// 变量胶囊右端相对卡片右沿的内缩（真机 682 vs 卡右 706）
    // 真机实测：最后一个胶囊"尺寸"右边界 692，与输入框/下拉的右边界完全对齐
    // （= 卡右描边 706 − ROW_PAD 13 − 1）。旧值 24 让胶囊整体左缩 10px。
    // 注：卡内 `available_width` 的右边界实测落在 703（不是描边 706），故再 −3 才落到 692。
    pub const CHIP_RIGHT: f32 = 11.0;
    /// 正文列相对行左的偏移（真机行左 274 → 输入框左 333）
    pub const VALUE_DX: f32 = 60.0;
    /// 输入框内文字左内边距（真机框左 333 → 文字 ink 340）
    pub const FIELD_PAD_X: f32 = 7.0;
    /// 预览文字左缩进（真机预览 ink 334，几乎贴着框左）
    pub const PREVIEW_DX: f32 = 1.0;
    /// 预设下拉宽（真机 454..692）
    // 真机实测：预设下拉按钮 x 453..692（宽 240），右侧距卡右描边 14（= ROW_PAD 13 + 1）。
    pub const PRESET_W: f32 = 240.0;
    /// 输入框顶相对行顶（真机 368 - 357 = 11）
    pub const FIELD_DY: f32 = 11.0;
    /// 预览文字中心相对行顶（真机 403.5 - 357）
    pub const PREVIEW_DY: f32 = 46.5;
}

/// 图床页几何（全部实测自真机展开「腾讯云 COS」的截图）。
///
/// 这一页跟别的页不一样的地方：**每行一张独立卡**（卡底 `card_bg`、描边
/// `card_stroke`，不是 `block_bg`），行高 56、行间距 12；第一行是
/// 「复制为 Markdown 链接」，带三行说明，整卡 84 高。
pub mod imagehost {
    /// 单行卡高度（含 1px 描边）
    pub const ROW_H: f32 = 56.0;
    /// 行与行之间的空隙
    pub const ROW_GAP: f32 = 12.0;
    /// 第一行（Markdown）卡高度
    pub const MARKDOWN_H: f32 = 84.0;
    /// 卡片右沿相对内容区右沿的内缩（真机卡右 706，其它页 723）
    pub const CARD_TRIM: f32 = 17.0;
    /// 卡内左右内边距（标题 x = 卡左 + 14）
    pub const PAD_X: f32 = 14.0;

    /// 第一行标题墨迹中心相对卡顶（真机 ink 108..120，卡顶 94）
    pub const MD_TITLE_DY: f32 = 21.0;
    /// 第一行三行说明的墨迹中心（126..137 / 140..151 / 154..165）
    pub const MD_SUB_DY: [f32; 3] = [38.5, 52.5, 66.5];
    /// 单行卡标题墨迹中心相对卡顶（真机 ink 207..219，卡顶 191）
    pub const ROW_TITLE_DY: f32 = 26.0;
    /// 单行卡里开关的中心相对卡顶（真机滑块 205..220、卡顶 191 → 中心 21.5，
    /// 与标题墨迹对齐，而不是与卡中心对齐）
    pub const ROW_TOGGLE_DY: f32 = 21.5;

    /// 展开卡：字段区顶部相对卡顶（真机 COS 首框 233、卡顶 191 → 42）
    pub const FIELDS_TOP: f32 = 43.0;
    /// 输入框高度
    pub const FIELD_H: f32 = 23.0;
    /// 输入框之间的竖向间距
    pub const FIELD_GAP: f32 = 10.0;
    /// 输入框右沿相对卡右的内缩（真机框右 695、卡右 706）
    // 真机量：框底色 441..691（宽 250、右缩 15 到卡右 706）。原先 11/261 宽出 8px。
    pub const FIELD_RIGHT: f32 = 15.0;
    /// 输入框宽度（真机 434..695）
    pub const FIELD_W: f32 = 252.0;
    /// 标签右沿与输入框左沿之间留的空（真机标签墨迹止于 428、框起 440）
    pub const LABEL_GAP: f32 = 11.0;

    /// 状态行（胶囊 + 三个按钮）墨迹中心相对卡顶（真机 368..382）
    pub const STATUS_DY: f32 = 242.0; // 仅作 COS(6 框) 的校验值，实际用 fields_end + 17
    /// 日志框顶部相对卡顶（真机约 395）
    pub const LOG_TOP: f32 = 262.0;
    /// 日志框高度（真机 395..517）
    pub const LOG_H: f32 = 122.0;
    /// 日志框左右内缩（真机 287..693，卡 272..706）
    pub const LOG_INSET_L: f32 = 15.0;
    pub const LOG_INSET_R: f32 = 13.0;
    /// 展开卡底部留白（真机日志底 517、卡底 528）
    pub const PANEL_PAD_BOTTOM: f32 = 11.0;
}
