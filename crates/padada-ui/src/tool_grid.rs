//! 工具格网格：设置页「主工具栏 / 侧工具栏 / 隐藏的工具」三处共用。
//!
//! # 为什么必须是公共组件
//!
//! 三段网格的形状完全一样（34×44 的格子、8px 间距、底部 12px 角标、虚线空位），
//! 区别只有「放哪些工具」。如果每段各画一遍，改一个圆角就要改三处，迟早走形。
//!
//! # 度量来源
//!
//! 全部来自 `layout::tool_grid`（唯一定义），本文件不出现裸数字。
//! 规范：原版 1.7.27 实测 —— 格 34×44、间距 8、9 列自适应、角标距格顶 28。

use padada_core::toolbar::ToolbarItem;
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

use crate::layout::tool_grid::{
    BADGE_H, BADGE_INSET, BADGE_RADIUS, GAP, TILE_H, TILE_RADIUS, TILE_W, TILE_INSET,
    ICON_CENTER_DY, ICON_SIZE,
};
use crate::theme::{self, cr};
use padada_core::Lang;
use crate::{tool_icons, widgets};

/// 一段网格里发生的事。
#[derive(Clone, Debug)]
pub struct GridResponse {
    /// 网格整体占位（供上层做拖拽命中与插入指示）
    pub rect: Rect,
    /// 当前悬停的格子
    pub hovered: Option<ToolbarItem>,
    /// 本帧被点击（松手且没拖动）的格子
    pub clicked: Option<ToolbarItem>,
    pub secondary_clicked: Option<ToolbarItem>,
    /// 列数（拖拽换算插入位要用）
    pub columns: usize,
    /// 本段有格子正在被拖动（只有"被按住的那一格所在的段"会报，跨段落点由上层统一算）
    pub dragged: Option<ToolbarItem>,
}

/// 给定可用宽度，能排几列。
pub fn columns_for(width: f32) -> usize {
    (((width + GAP) / (TILE_W + GAP)).floor() as usize).max(1)
}

/// 需要显示几行：至少 2 行（原版空网格也是两行虚线槽）。
pub fn rows_for(count: usize, columns: usize) -> usize {
    ((count + columns.max(1) - 1) / columns.max(1)).max(2)
}

/// 第 `index` 个格子的矩形（相对网格左上角）。
pub fn slot_rect(index: usize, columns: usize) -> Rect {
    let cols = columns.max(1);
    let col = index % cols;
    let row = index / cols;
    Rect::from_min_size(
        pos2(
            col as f32 * (TILE_W + GAP),
            row as f32 * (TILE_H + GAP),
        ),
        vec2(TILE_W, TILE_H),
    )
}

/// 指针落在第几个**插入位**（0..=count）。
///
/// 拖拽重排唯一使用的落点算法，三个网格共用：
/// - 先按最近格算出「想插到哪一格前面」，再按指针在该格左半/右半决定插前还是插后；
/// - 结果夹在 `0..=count`，`count` 表示"拖到最后"；
/// - 网格外（上方/下方）按 y 夹到首行/末行，拖到底部空白也能落到末尾。
pub fn slot_index_at(local: (f32, f32), columns: usize, count: usize) -> usize {
    let cols = columns.max(1);
    let step_x = TILE_W + GAP;
    let step_y = TILE_H + GAP;
    let col = ((local.0 / step_x).floor() as isize).clamp(0, cols as isize - 1) as usize;
    let row = (local.1 / step_y).floor().max(0.0) as usize;
    let mut index = row * cols + col;
    // 落在格子的右半边 → 插到这一格后面
    let within_x = local.0 - col as f32 * step_x;
    if within_x > TILE_W * 0.5 {
        index += 1;
    }
    index.min(count)
}

/// 网格总高度
pub fn grid_height(count: usize, columns: usize) -> f32 {
    let rows = rows_for(count, columns);
    rows as f32 * TILE_H + (rows.saturating_sub(1)) as f32 * GAP
}

/// 画一段网格并返回交互结果。
///
/// `shortcut_of` 给出角标文字（`N/A` 用于未绑定），由上层统一决定，
/// 避免三个网格各写一套「没绑定显示什么」。
pub fn show(
    ui: &mut Ui,
    salt: &str,
    items: &[ToolbarItem],
    shortcut_of: &dyn Fn(ToolbarItem) -> String,
    recording: Option<ToolbarItem>,
    lang: Lang,
) -> GridResponse {
    let width = ui.available_width();
    let columns = columns_for(width);
    let height = grid_height(items.len(), columns);

    let (outer, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter();

    // 先画虚线空位（在实心格下面，被实心格覆盖的部分自然看不见）
    let total = rows_for(items.len(), columns) * columns;
    for index in items.len()..total {
        let slot = slot_rect(index, columns).translate(outer.min.to_vec2()).shrink(TILE_INSET);
        paint_empty_slot(painter, slot);
    }

    let mut out = GridResponse {
        rect: outer,
        columns,
        hovered: None,
        clicked: None,
        secondary_clicked: None,
        dragged: None,
    };

    for (index, item) in items.iter().enumerate() {
        let slot = slot_rect(index, columns).translate(outer.min.to_vec2());
        let resp = ui.interact(
            slot,
            ui.scope_id().with((salt, index, item.id())),
            Sense::click_and_drag(),
        );
        let resp = resp.on_hover_text(format!(
            "{}  {}",
            item.title(lang),
            shortcut_of(*item)
        ));
        let hovered = resp.hovered();
        if hovered {
            out.hovered = Some(*item);
        }
        if resp.clicked() {
            out.clicked = Some(*item);
        }
        if resp.secondary_clicked() {
            out.secondary_clicked = Some(*item);
        }
        if resp.dragged() {
            out.dragged = Some(*item);
        }
        // 拖动中的那一格不画（视觉上"拿起来了"，由上层在指针处画浮起格）
        let picked_up = out.dragged == Some(*item);
        if !picked_up {
            paint_tile(
            ui,
            slot,
            *item,
            hovered,
            shortcut_of(*item),
            recording == Some(*item),
        );
        } else {
            paint_empty_slot(ui.painter(), slot.shrink(TILE_INSET));
        }
    }

    out
}

/// 一个实心工具格：圆角底 + 1px 描边 + 图标 + 角标。
pub fn paint_tile(
    ui: &Ui,
    slot: Rect,
    item: ToolbarItem,
    hovered: bool,
    shortcut: String,
    recording: bool,
) {
    let p = ui.painter();
    let fill = if hovered { theme::tool_tile_hover() } else { theme::tool_tile_bg() };
    // 录制态不画 1px 灰描边：否则 2px 绿框外侧会漏出一条灰线（真机是纯绿边）
    widgets::paint_surface(
        p,
        slot,
        TILE_RADIUS,
        fill,
        if recording { None } else { Some(theme::tool_tile_stroke()) },
    );

    // 图标：16×16，中心在「格顶 + 13.5」
    let icon_rect = Rect::from_center_size(
        pos2(slot.center().x, slot.min.y + ICON_CENTER_DY),
        vec2(ICON_SIZE, ICON_SIZE),
    );
    let color = match item.tint_role() {
        padada_core::toolbar::IconRole::Danger => theme::danger(),
        padada_core::toolbar::IconRole::Accent => theme::capture_accent(),
        padada_core::toolbar::IconRole::Normal => theme::tool_icon(),
    };
    tool_icons::paint(p, icon_rect, item, color, fill);

    // 角标：距格顶 28、高 13、左右各内缩 3、圆角 4.5
    let badge = Rect::from_min_size(
        pos2(slot.min.x + BADGE_INSET, slot.min.y + (TILE_H - BADGE_H - BADGE_BOTTOM)),
        vec2(TILE_W - BADGE_INSET * 2.0, BADGE_H),
    );
    if recording {
        // 录制态（真机实测）：角标底换绿、内容换成三个点，格子外圈 2px 绿描边
        p.rect_filled(badge, cr(BADGE_RADIUS), theme::tool_rec_badge());
        // 真机是**两个**点（x≈303 / 306，badge 中心 304.5），不是三个
        let dot_y = badge.center().y;
        for i in [-0.5_f32, 0.5] {
            p.circle_filled(
                pos2(badge.center().x + i * REC_DOT_GAP, dot_y),
                REC_DOT_R,
                theme::tool_badge_text(),
            );
        }
        p.rect_stroke(
            slot,
            cr(TILE_RADIUS),
            egui::Stroke::new(2.0, theme::tool_rec_stroke()),
            egui::StrokeKind::Inside,
        );
        return;
    }
    p.rect_filled(badge, cr(BADGE_RADIUS), theme::tool_badge_bg());
    // 按墨迹居中（`Align2::CENTER_CENTER` 居中行盒，8pt 会偏上 4px）
    widgets::text_ink_centered(
        p,
        badge,
        &fitted(&shortcut, badge.width() - 4.0),
        theme::text_micro_mono(),
        theme::tool_badge_text(),
        badge.width() - 4.0,
    );
}

/// 录制态两个点的间距与半径（真机 x≈303 / 306，直径约 2px）。
const REC_DOT_GAP: f32 = 3.0;
const REC_DOT_R: f32 = 1.0;

/// 角标距格底的距离（实测 4px：44 - 13 - 4 = 27 ≈ 距顶 28）。
const BADGE_BOTTOM: f32 = 4.0;

/// 空槽位：只有一圈虚线，不填充。
fn paint_empty_slot(painter: &egui::Painter, slot: Rect) {
    widgets::paint_dashed_surface(
        painter,
        slot,
        TILE_RADIUS - 1,
        Stroke::new(1.0, theme::tool_slot_dash()),
        3.0,
        3.0,
    );
}

/// 角标文字放不下时按原版截断成 `..`（例如「双击 ⌘」→「双..」）。
fn fitted(text: &str, max_width: f32) -> String {
    // 8pt 等宽：每个半角字符约 4.8px，全角约 9.6px
    let width_of = |s: &str| -> f32 {
        s.chars()
            .map(|c| if (c as u32) < 0x2E80 { 4.8 } else { 9.6 })
            .sum()
    };
    if width_of(text) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}..");
        if width_of(&candidate) > max_width {
            break;
        }
        out.push(ch);
    }
    format!("{out}..")
}

/// 未绑定快捷键时角标显示的文字（与原版一致）。
pub fn unbound_label(lang: padada_core::Lang) -> &'static str {
    padada_core::i18n::tr(lang, "N/A", "N/A")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 九列自适应与实测一致() {
        // 实测：卡片内宽 434、内距 16 → 可用 402 → 9 列
        assert_eq!(columns_for(402.0), 9);
        assert_eq!(columns_for(370.0), 9);
        assert_eq!(columns_for(300.0), 7);
    }

    #[test]
    fn 空网格也显示两行() {
        assert_eq!(rows_for(0, 9), 2);
        assert_eq!(rows_for(7, 9), 2);
        assert_eq!(rows_for(23, 9), 3);
        assert_eq!(rows_for(18, 9), 2);
    }

    #[test]
    fn 角标超宽按原版截断() {
        assert_eq!(fitted("N/A", 28.0), "N/A");
        assert_eq!(fitted("⌘Z", 28.0), "⌘Z");
        assert_eq!(fitted("双击 ⌘", 28.0), "双..");
    }

    #[test]
    fn 插入位落在格左半算插前右半算插后() {
        let step_x = TILE_W + GAP; // 42
        let step_y = TILE_H + GAP; // 52
        // 第 0 格左半
        assert_eq!(slot_index_at((2.0, 2.0), 9, 23), 0);
        // 第 0 格右半 → 插到 1
        assert_eq!(slot_index_at((TILE_W - 2.0, 2.0), 9, 23), 1);
        // 第 3 格左半
        assert_eq!(slot_index_at((3.0 * step_x + 2.0, 2.0), 9, 23), 3);
        // 第 2 行第 1 格 → 9 + 1
        assert_eq!(slot_index_at((step_x + 2.0, step_y + 2.0), 9, 23), 10);
        // 拖出网格右上角 → 夹到最后一格之后
        assert_eq!(slot_index_at((9999.0, 9999.0), 9, 23), 23);
        // 拖到左上角外 → 0
        assert_eq!(slot_index_at((-50.0, -50.0), 9, 23), 0);
        // 空网格：只有一个插入位
        assert_eq!(slot_index_at((5.0, 5.0), 9, 0), 0);
    }

    #[test]
    fn 网格高度按行数累加() {
        // 3 行：44*3 + 8*2 = 148
        assert_eq!(grid_height(23, 9), 148.0);
        // 2 行：44*2 + 8 = 96
        assert_eq!(grid_height(0, 9), 96.0);
    }
}
