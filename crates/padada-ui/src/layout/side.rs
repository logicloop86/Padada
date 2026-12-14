//! `layout` 的 side 分组（数值唯一真源）。
//!
//! CapCap 轻量化侧栏：贴窗口左边、通高（顶栏之下），宽 196；
//! 行高 36、图标底衬 22、选中项是整行蓝色渐变胶囊。

// ===================== 侧栏 =====================

/// 侧栏宽度（规范 196）
pub const W: f32 = 196.0;
/// 自绘顶栏高度（现代轻量标题栏 38）
pub const TOP: f32 = 38.0;
/// 侧栏与窗口左侧的距离（贴边）
pub const PAD: f32 = 0.0;
/// 侧栏底边（贴窗口底）
pub const BOTTOM: f32 = 0.0;

/// 导航条目高（规范 36）
pub const ITEM_H: f32 = 34.0;
/// 条目间距
pub const ITEM_GAP: f32 = 2.0;
/// 组标题上方留白
pub const GROUP_GAP_BEFORE: f32 = 8.0;
/// 组标题下方留白
pub const GROUP_GAP_AFTER: f32 = 3.0;
/// 旧名保留。
pub const GROUP_GAP: f32 = 6.0;
/// 分组小标题行高（12pt ≈ 16）
pub const GROUP_LABEL_H: f32 = 15.0;

/// 列表左右内缩
pub const ITEM_INSET: f32 = 10.0;
pub const ITEM_INSET_RIGHT: f32 = 10.0;
/// 列表顶部内缩
pub const LIST_TOP: f32 = 8.0;

/// 图标底衬（22×22 极淡圆角方块）
pub const ICON_CHIP: f32 = 22.0;
/// 底衬圆角（6）
pub const ICON_CHIP_RADIUS: u8 = 6;
/// 底衬内图标可用边长（13–14）
pub const ICON_GLYPH: f32 = 14.0;
/// 图标中心距条目左边的距离（底衬左沿 = 条目内缩，中心再 +11）
pub const ICON_LEFT: f32 = ITEM_INSET + ICON_CHIP / 2.0;
/// 文字距条目左边的距离（图标底衬右沿 + 9）
pub const TEXT_LEFT: f32 = ITEM_INSET + ICON_CHIP + 9.0;
/// 文字/图标相对**行框中心**的垂直偏移（字形光学居中）
pub const ICON_DY: f32 = -0.5;

/// 「退出应用」行中心（窗口底 640 − 12 − 18）
pub const QUIT_CENTER_Y: f32 = 611.0;
/// 列表底与「退出应用」之间的呼吸位
pub const NAV_LIST_GAP: f32 = 8.0;
/// 「退出应用」行高
pub const QUIT_H: f32 = 34.0;

/// 搜索框高度与上下间距（32 高、白底细描边）
pub const SEARCH_H: f32 = 32.0;
pub const SEARCH_GAP: f32 = 8.0;

/// 顶栏产品名左内距
pub const TITLE_TEXT_X: f32 = 16.0;
/// 产品名与关闭按钮之间的空隙
pub const TITLE_TEXT_GAP: f32 = 8.0;
/// 关闭按钮边长（Windows 右上角轻量线性按钮）
pub const TITLE_CLOSE: f32 = 22.0;
/// 关闭按钮距窗口右边
pub const TITLE_CLOSE_INSET: f32 = 12.0;
/// 叉号相对按钮内缩
pub const TITLE_CLOSE_PAD: f32 = 6.0;
/// 叉号笔画宽
pub const TITLE_MARK_STROKE: f32 = 1.4;

/// Windows 习惯的标题栏关闭钮（36×26 热区）
pub const TITLE_CLOSE_W: f32 = 36.0;
pub const TITLE_CLOSE_H: f32 = 26.0;
pub const TITLE_CLOSE_INSET_R: f32 = 8.0;
pub const TITLE_CLOSE_RADIUS: u8 = 6;
pub const TITLE_CLOSE_ARM: f32 = 5.0;

/// macOS 三个圆点（保留真机实测）
pub const DOT_D: f32 = 12.0;
pub const DOT_STEP: f32 = 20.0;
pub const DOT_LEFT: f32 = 14.0;
pub const DOT_TOP: f32 = 13.0;

/// 分组分隔线（已不画；保留常量给旧引用）
pub const NAV_SEP_INSET: f32 = 12.0;
pub const NAV_SEP_DY: f32 = -2.0;

/// 侧栏列表内容总高：`n` 个导航项 + `groups` 个分组标题 + 组内外间隙。
pub fn nav_content_height(group_sizes: &[usize]) -> f32 {
    let items: usize = group_sizes.iter().sum();
    let within: usize = group_sizes.iter().map(|n| n.saturating_sub(1)).sum();
    items as f32 * ITEM_H
        + within as f32 * ITEM_GAP
        + group_sizes.len() as f32 * GROUP_LABEL_H
        + group_sizes.len().saturating_sub(1) as f32 * GROUP_GAP_BEFORE
        + group_sizes.len() as f32 * GROUP_GAP_AFTER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_eleven_items_fit_without_scrolling() {
        // Windows 隐藏「权限」：3 / 2 / 3 / 3。
        let h = nav_content_height(&[3, 2, 3, 3]);
        assert!(h <= 500.0, "侧栏内容 {h} 超过 640 窗口的列表高度");
    }

    #[test]
    fn group_spacing_favors_next_group() {
        assert!(GROUP_GAP_BEFORE > GROUP_GAP_AFTER);
    }
}
