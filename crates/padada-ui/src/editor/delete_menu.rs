//! 编辑画布的右键「删除」菜单。
//!
//! 只负责「把菜单画出来并报告用户点了什么」，不判断右键能不能开、
//! 也不改标注（那是 `padada-app` 的事，铁律三）。
//!
//! 菜单本体复用 `crate::context_menu`（全项目唯一弹出菜单实现）：
//! 深色底、圆角、1px 高对比描边、悬停高亮与 Esc/点外关闭都与其他页面一致。

use egui::{Context, Id, Pos2, Rect};
use padada_core::i18n::{tr, Lang};

use crate::context_menu::{self, Outcome};

/// 一帧的结算结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteMenuAction {
    /// 菜单还开着（本帧什么都不做）。
    Wait,
    /// 菜单已关闭，不删除。
    Close,
    /// 用户点了「删除」。
    Delete,
}

impl DeleteMenuAction {
    fn from_outcome(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Open => Self::Wait,
            Outcome::Chosen(0) => Self::Delete,
            // 菜单目前只有一项；将来加项时，未接的项按关闭处理而不是误删。
            Outcome::Chosen(_) | Outcome::Dismissed => Self::Close,
        }
    }
}

/// 在 `anchor`（右键点）附近画「删除」菜单并处理交互。
///
/// `window` 是菜单必须留在其中的矩形（一般是编辑器窗口）。
///
/// 注意：`context_menu` 用「任意按下」判「点了别处」，所以**右键按下的那一帧
/// 不要调用本函数**——同一次按压会被当成点外，菜单会闪一下就消失。
/// 调用方应在下一帧开始调用（见 `app::edit::view`）。
pub fn delete_menu(ctx: &Context, anchor: Pos2, window: Rect, lang: Lang) -> DeleteMenuAction {
    let label = tr(lang, "删除", "Delete");
    DeleteMenuAction::from_outcome(context_menu::show(
        ctx,
        Id::unique("annotation-delete-menu"),
        anchor,
        &[label],
        window,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chosen_first_item_deletes() {
        assert_eq!(
            DeleteMenuAction::from_outcome(Outcome::Open),
            DeleteMenuAction::Wait
        );
        assert_eq!(
            DeleteMenuAction::from_outcome(Outcome::Chosen(0)),
            DeleteMenuAction::Delete
        );
        // 未接的菜单项不能误删。
        assert_eq!(
            DeleteMenuAction::from_outcome(Outcome::Chosen(1)),
            DeleteMenuAction::Close
        );
        assert_eq!(
            DeleteMenuAction::from_outcome(Outcome::Dismissed),
            DeleteMenuAction::Close
        );
    }

    /// 菜单画得出来，且点击行内/行外分别得到 Delete / Close。
    /// 这几帧模拟的是「打开之后的下一帧起」——右键按下那一帧由调用方跳过。
    #[test]
    fn click_inside_deletes_and_click_outside_closes() {
        let ctx = Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0));
        let anchor = egui::pos2(80.0, 80.0);

        let pass = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(area),
                events,
                ..Default::default()
            };
            let mut result = DeleteMenuAction::Wait;
            let mut out = ctx.run_ui(raw, |_| {
                result = delete_menu(&ctx, anchor, area, Lang::Zh);
            });
            out.textures_delta.clear();
            result
        };
        let pointer = |pos: Pos2, button: egui::PointerButton, pressed: bool| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Default::default(),
                },
            ]
        };

        // 第一帧：只画菜单。
        assert_eq!(
            pass(vec![egui::Event::PointerMoved(anchor)]),
            DeleteMenuAction::Wait
        );

        // 菜单几何与其他页面共用同一份实现，用来定位「删除」这一行。
        let menu = context_menu::menu_rect(&ctx, anchor, &["删除"], area);
        let row = egui::pos2(menu.min.x + menu.width() / 2.0, menu.min.y + 16.0);

        // 真实操作一定先悬停再按下（egui 的 hover 比指针晚一帧）。
        assert_eq!(
            pass(vec![egui::Event::PointerMoved(row)]),
            DeleteMenuAction::Wait
        );
        // 菜单内按下 + 松开 = 选中「删除」。
        assert_eq!(
            pass(pointer(row, egui::PointerButton::Primary, true)),
            DeleteMenuAction::Wait
        );
        assert_eq!(
            pass(pointer(row, egui::PointerButton::Primary, false)),
            DeleteMenuAction::Delete
        );

        // 重开一次，点菜单外 = 关闭。
        assert_eq!(
            pass(vec![egui::Event::PointerMoved(anchor)]),
            DeleteMenuAction::Wait
        );
        assert_eq!(
            pass(vec![egui::Event::PointerMoved(anchor)]),
            DeleteMenuAction::Wait
        );
        let outside = egui::pos2(5.0, 5.0);
        assert_eq!(
            pass(pointer(outside, egui::PointerButton::Primary, true)),
            DeleteMenuAction::Close
        );
    }
}
