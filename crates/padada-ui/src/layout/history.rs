//! `layout` 的 history 分组（数值唯一真源）。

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
/// 卡 1 内两大功能块（图片 / 文本）之间的呼吸位：分隔线上下各一段（12–16pt）。
pub const BLOCK_BREATH: f32 = 14.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_breath_is_in_ergonomic_range() {
        assert!((12.0..=16.0).contains(&BLOCK_BREATH));
    }
}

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

/// 历史列表卡：标题行 44、每行 72、缩略图 96×54、内距 14、按钮 52×24。
pub const LIST_HEADER_H: f32 = 44.0;
pub const LIST_ROW_H: f32 = 72.0;
pub const LIST_THUMB_W: f32 = 96.0;
pub const LIST_THUMB_H: f32 = 54.0;
pub const LIST_PAD: f32 = 14.0;
pub const LIST_BTN_W: f32 = 52.0;
pub const LIST_BTN_H: f32 = 24.0;
pub const LIST_EMPTY_H: f32 = 56.0;
/// 搜索框：顶部偏移 44，高 26，列表整体再下移 32。
pub const LIST_SEARCH_DY: f32 = 44.0;
pub const LIST_SEARCH_H: f32 = 26.0;
pub const LIST_SEARCH_OFFSET: f32 = 32.0;
