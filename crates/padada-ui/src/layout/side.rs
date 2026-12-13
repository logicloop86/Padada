//! `layout` 的 side 分组（数值唯一真源）。

// ===================== 侧栏 =====================


/// 设置窗左上角三个圆点：直径 14、中心间距 23（间隙 9）、
/// 第一点左沿 9、上沿 9（真机实测 x 9..22 / 32..45 / 55..68，y 9..22）。
pub const DOT_D: f32 = 14.0;
pub const DOT_STEP: f32 = 23.0;
pub const DOT_LEFT: f32 = 9.0;
pub const DOT_TOP: f32 = 9.0;
/// Windows 习惯的标题栏关闭钮：40×28、距窗口右边 5、在 38 高顶栏里竖直居中；
/// 圆角 6，× 的半臂长 5。macOS 用左侧三个圆点，不用这组常量。
pub const TITLE_CLOSE_W: f32 = 40.0;
pub const TITLE_CLOSE_H: f32 = 28.0;
pub const TITLE_CLOSE_INSET_R: f32 = 5.0;
pub const TITLE_CLOSE_RADIUS: u8 = 6;
pub const TITLE_CLOSE_ARM: f32 = 5.0;
/// 侧栏与窗口左右边的距离
pub const PAD: f32 = 14.0;
/// 自绘顶栏高度（padada 无系统标题栏，顶栏可拖拽）
pub const TOP: f32 = 40.0;
/// 面板底边与窗口底的距离（实测底边 y=536）
pub const BOTTOM: f32 = 12.0;
/// 面板宽度（x 14→229）
pub const W: f32 = 204.0;
/// 条目高（人体工程学建议 34–36；34 让 11 项 + 分组呼吸位在 640 高内免滚）
pub const ITEM_H: f32 = 34.0;
/// 组内条目间隙
pub const ITEM_GAP: f32 = 2.0;
/// 组标题上方留白：拉大「组与组」的距离，强化格式塔分组。
pub const GROUP_GAP_BEFORE: f32 = 12.0;
/// 组标题下方留白：与上方 12pt 形成「近本组、远上组」的层级。
pub const GROUP_GAP_AFTER: f32 = 4.0;
/// 旧名保留（不再参与分组间距计算）。
pub const GROUP_GAP: f32 = 6.0;
/// 列表左右内缩
pub const LIST_INSET: f32 = 8.0;
/// 列表顶部内缩
pub const LIST_TOP: f32 = 8.0;
/// 条目左内缩（胶囊左边界 = 面板左 + 14，实测 x=28）
pub const ITEM_INSET: f32 = 8.0;
/// 条目右内缩（胶囊右边界 = 面板右 - 6，实测 x=223）
pub const ITEM_INSET_RIGHT: f32 = 8.0;
/// 图标中心距条目左边的距离（实测图标方块 36..62）
pub const ICON_LEFT: f32 = 18.0;
/// 图标中心相对**行框中心**的垂直偏移。
///
/// 真机图标是与「文字字形」垂直居中的，而 egui 里的 `rect.center()` 给的是
/// **行框**中心；汉字字形在行框内偏上约 2px，所以图标必须跟着上移同样的量，
/// 否则整条侧栏的图标会比文字低一档（2026-12-05 实测 chip 中心差 2px）。
pub const ICON_DY: f32 = -3.0;
/// 文字距条目左边的距离（实测文字起点 x=81）
pub const TEXT_LEFT: f32 = 38.0;
/// 「退出应用」文字中线（实测 y=512）
pub const QUIT_CENTER_Y: f32 = 603.0;
/// 列表底与「退出应用」之间的呼吸位
pub const NAV_LIST_GAP: f32 = 8.0;
/// 图标底衬：正方形（原版是 26×26 带 1px 描边的圆角方块，不是扁矩形）
pub const ICON_CHIP: f32 = 22.0;
/// 底衬圆角
pub const ICON_CHIP_RADIUS: f32 = 9.0;
/// 底衬内图标的可用边长。线标按这个正方形归一化绘制。
pub const ICON_GLYPH: f32 = 16.0;
/// 顶栏产品名左内距
pub const TITLE_TEXT_X: f32 = 16.0;
/// 产品名与关闭按钮之间的空隙
pub const TITLE_TEXT_GAP: f32 = 8.0;
/// 关闭按钮边长
pub const TITLE_CLOSE: f32 = 22.0;
/// 关闭按钮距窗口右边
pub const TITLE_CLOSE_INSET: f32 = 12.0;
/// 叉号相对按钮内缩
pub const TITLE_CLOSE_PAD: f32 = 6.0;
/// 叉号笔画宽
pub const TITLE_MARK_STROKE: f32 = 1.4;
/// 分组分隔线左右内缩
/// 分组分隔线左右各内缩多少（实测线 x=65..188，列表 28..223 → 内缩 36）
pub const NAV_SEP_INSET: f32 = 36.0;
/// 分组分隔线相对「组间间隙中点」的纵向修正（实测真机在中点上方 2px）
pub const NAV_SEP_DY: f32 = -2.0;

/// 搜索框高度与上下间距（规范 §3.3 侧栏顶部快捷搜索）。
pub const SEARCH_H: f32 = 26.0;
pub const SEARCH_GAP: f32 = 8.0;
/// 分组小标题行高。13pt 让「组前 12 + 组后 4」的呼吸位在 640 高内放得下
/// （Windows 11 项一遍扫完不滚；文字墨迹约 8px，仍居中不压行）。
pub const GROUP_LABEL_H: f32 = 13.0;
/// 「退出应用」行高（沿用导航项）。
pub const QUIT_H: f32 = 34.0;

/// 侧栏列表内容总高：`n` 个导航项 + `groups` 个分组标题 + 组内外间隙。
///
/// 输入是「每组条目数」，用来在单测里守住「640 高默认窗口下 11 项免滚」。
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
        assert!(h <= 496.0, "侧栏内容 {h} 超过 640 窗口的列表高度 496");
    }

    #[test]
    fn group_spacing_favors_next_group() {
        // 组前 12 > 组后 4：视觉上靠向本组首项。
        assert!(GROUP_GAP_BEFORE > GROUP_GAP_AFTER);
    }
}
