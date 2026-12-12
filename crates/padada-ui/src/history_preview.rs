//! 历史记录页第 2 张卡里的**显示方式示意图**。
//!
//! 真机画法（1.7.27 实测）：一块浅色「屏幕」贴住卡片下沿，屏幕中间偏下浮一块
//! 纯黑圆角面板，面板里两行药丸代表历史条目 —— 第一行窄（列表行）、第二行宽
//! （缩略图卡），每行第一个是蓝色选中态。
//!
//! 几何全部来自 `layout::history`，颜色全部来自 `theme`，本文件不写一个字面量
//! 颜色、不自己算一次比例。

use egui::{pos2, vec2, Painter, Rect};

use crate::layout::history as L;
use crate::theme::{self, cr};

/// 在卡 2 里画出「屏幕 + 黑面板 + 两行药丸」。
///
/// `card` 是卡 2 的外框（含描边），屏幕从 `SCREEN_DY` 一直贴到卡底。
pub fn show(p: &Painter, card: Rect, notch: bool) {
    let screen = Rect::from_min_max(
        pos2(card.left() + 1.0, card.top() + L::SCREEN_DY),
        pos2(card.right() - 1.0, card.bottom() - 1.0),
    );
    p.rect_filled(screen, L::SCREEN_RADIUS, theme::history_screen());

    // 弹窗：浮在屏幕中下方；顶部停靠条/刘海：贴屏幕顶部的一条宽面板。
    let panel = if notch {
        Rect::from_min_size(
            pos2(screen.left() + 10.0, screen.top() + 8.0),
            vec2(screen.width() - 20.0, L::PANEL_H * 0.62),
        )
    } else {
        Rect::from_min_size(
            pos2(
                screen.center().x - L::PANEL_W / 2.0,
                screen.bottom() - L::PANEL_BOTTOM - L::PANEL_H,
            ),
            vec2(L::PANEL_W, L::PANEL_H),
        )
    };
    p.rect_filled(panel, L::PANEL_RADIUS, theme::history_panel());

    for (i, (dx, w)) in L::PILL_ROW1.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(panel.left() + dx, panel.top() + L::PILL_ROW1_Y),
            vec2(*w, L::PILL_ROW1_H),
        );
        let color = if i == 0 {
            theme::history_blue()
        } else {
            theme::history_pill_dim()
        };
        p.rect_filled(r, cr((L::PILL_ROW1_H / 2.0) as u8), color);
    }
    for (dx, w) in L::PILL_ROW2_SLOTS.iter() {
        let slot = Rect::from_min_size(
            pos2(panel.left() + dx, panel.top() + L::PILL_ROW2_SLOT_Y),
            vec2(*w, L::PILL_ROW2_SLOT_H),
        );
        p.rect_filled(slot, L::PILL_ROW2_SLOT_RADIUS, theme::history_slot());
    }
    for (i, (dx, w)) in L::PILL_ROW2.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(panel.left() + dx, panel.top() + L::PILL_ROW2_Y),
            vec2(*w, L::PILL_ROW2_H),
        );
        let color = if i == 0 {
            theme::history_blue()
        } else {
            theme::history_pill_light()
        };
        p.rect_filled(r, cr((L::PILL_ROW2_H / 2.0) as u8), color);
    }
}
