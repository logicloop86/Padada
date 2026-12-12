//! 右键上下文菜单 —— 全项目唯一一份弹出菜单实现。
//!
//! 为什么不用 `egui::Popup`：真机的菜单是「无描边、无分隔线、纯色圆角块 + 单列文字」，
//! 而 egui 自带弹出带描边、阴影与内边距，逐项关掉反而比自绘更难对齐。这里按
//! padada 1.7.27 实测值画（设置 › 工具栏 › 右键工具格弹出的那个方块）。
//!
//! 分工（铁律三）：本模块只负责「把 labels 画出来并报告用户点了第几项」，
//! 不持有任何业务状态；打开/关闭与选中后做什么，全部由 `padada-app` 决定。

use egui::{Context, Id, Pos2, Rect, Sense, Ui, Vec2};

/// 视觉常量：全部来自真机实测，不要按"我觉得好看"改。
pub mod metrics {
    /// 行高：两行文字墨迹中心 425.5 / 449.5 → 间距 24（不是把 56 均分）
    pub const ROW_H: f32 = 24.0;
    /// 行盒上下留白：56 = 4 + 24 + 24 + 4
    pub const PAD_V: f32 = 4.0;
    /// 文字左内边距：菜单左沿 306 → 文字左沿 322
    pub const PAD_LEFT: f32 = 16.0;
    /// 文字右内边距：真机 384→401 是 17，但我们的中文字面比真机宽约 2px（同一字号不同栅格），
    /// 取 14 让**菜单框**回到 96 宽，宁可右边紧一点也不要整块变宽
    pub const PAD_RIGHT: f32 = 14.0;
    /// 圆角（放大 7 倍目测，约 10）
    pub const RADIUS: u8 = 10;
    /// 字号：文字墨迹高 13px
    pub const FONT_SIZE: f32 = 13.0;
    /// 菜单左上相对右键点的偏移（实测菜单 306..401 × 410..465，右键点 304,415）
    pub const OFFSET: egui::Vec2 = egui::Vec2::new(3.0, -5.0);
}

/// 一次弹出的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 还开着，什么都不用做
    Open,
    /// 用户点了第 index 项
    Chosen(usize),
    /// 用户点了别处 / 按了 Esc
    Dismissed,
}

/// 菜单当前占据的矩形（供调用方判断"这一下点击是不是点在菜单上"）。
pub fn menu_rect(
    ctx: &Context,
    anchor: Pos2,
    labels: &[&str],
    window: Rect,
) -> Rect {
    let width = labels
        .iter()
        .map(|l| text_width(ctx, l))
        .fold(0.0_f32, f32::max)
        + metrics::PAD_LEFT
        + metrics::PAD_RIGHT;
    let size = Vec2::new(
        width.ceil(),
        metrics::ROW_H * labels.len() as f32 + metrics::PAD_V * 2.0,
    );

    // 默认出现在右键点右上；贴到窗口边缘时翻转，保证整块都留在窗口内
    let mut min = anchor + metrics::OFFSET;
    if min.x + size.x > window.max.x {
        min.x = anchor.x - size.x - metrics::OFFSET.x;
    }
    if min.y + size.y > window.max.y {
        min.y = anchor.y - size.y - metrics::OFFSET.y;
    }
    min.x = min.x.max(window.min.x);
    min.y = min.y.max(window.min.y);
    Rect::from_min_size(min, size)
}

fn text_width(ctx: &Context, text: &str) -> f32 {
    ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            text.to_owned(),
            crate::theme::text_body(),
            egui::Color32::WHITE,
        )
        .rect
        .width()
    })
}

/// 画菜单并处理交互。
///
/// - `window`：菜单要留在这个范围内（一般是窗口 rect）。
///
/// 关闭条件用 `any_pressed`（按下）而不是 `any_click`：右键的 up 事件常常落在下一帧，
/// 用 click 会在刚弹出时被自己那次右键"顺手关掉"。
pub fn show(
    ctx: &Context,
    id: Id,
    anchor: Pos2,
    labels: &[&str],
    window: Rect,
) -> Outcome {
    if labels.is_empty() {
        return Outcome::Open;
    }
    let rect = menu_rect(ctx, anchor, labels, window);
    let mut outcome = Outcome::Open;

    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(true)
        .show(ctx, |ui: &mut Ui| {
            let (area, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
            let painter = ui.painter();
            // 规范 3.4：浮层统一 1px 高对比描边 + 轻柔投影。
            crate::widgets::paint_elevation(
                painter,
                area,
                metrics::RADIUS,
                crate::widgets::Elevation::Low,
            );
            painter.rect_filled(area, crate::theme::cr(metrics::RADIUS), crate::theme::popup_bg());
            painter.rect_stroke(
                area,
                crate::theme::cr(metrics::RADIUS),
                egui::Stroke::new(1.0, crate::theme::border_popover()),
                egui::StrokeKind::Inside,
            );

            let pointer = ui.ctx().pointer_latest_pos();
            for (i, label) in labels.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(
                        area.min.x,
                        area.min.y + metrics::PAD_V + metrics::ROW_H * i as f32,
                    ),
                    Vec2::new(area.width(), metrics::ROW_H),
                );
                let hovered = pointer.is_some_and(|p| row.contains(p));
                if hovered {
                    // 悬停底只铺在文字行范围，圆角随菜单（首/末行只圆外侧太难，原机也几乎看不出）
                    painter.rect_filled(
                        row.shrink2(Vec2::new(3.0, 1.0)),
                        crate::theme::cr(metrics::RADIUS.saturating_sub(3)),
                        crate::theme::popup_hover(),
                    );
                }
                // 左对齐 + 墨迹垂直居中（不能用 LEFT_CENTER，中文会偏上 2~3px）
                crate::widgets::text_ink_left(
                    painter,
                    Rect::from_min_max(
                        Pos2::new(row.min.x + metrics::PAD_LEFT, row.min.y),
                        row.max,
                    ),
                    label,
                    crate::theme::text_body(),
                    crate::theme::text_primary(),
                    f32::INFINITY,
                );

                let resp = ui.interact(row, id.with(i), Sense::click());
                if resp.clicked() {
                    outcome = Outcome::Chosen(i);
                }
            }
        });

    if outcome != Outcome::Open {
        return outcome;
    }

    // 用 consume_key 而不是 key_pressed：菜单开着时 Esc 只关菜单，
    // 不能顺带把设置窗口也关掉（同一帧 app 层还会再看一次 Esc）。
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return Outcome::Dismissed;
    }
    // 点在别处：左键/右键都算
    if ctx.input(|i| i.pointer.any_pressed()) {
        let inside = ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| rect.contains(p));
        if !inside {
            return Outcome::Dismissed;
        }
    }
    Outcome::Open
}
