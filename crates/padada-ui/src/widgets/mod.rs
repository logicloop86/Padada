//! 设置界面的通用控件原语。
//!
//! 这些是「写一次、各页复用」的最小零件：页面标题、卡片、分隔线、胶囊开关、行容器。
//! 任何设置页都只允许调用这里的函数拼装，禁止自己再画一遍开关或卡片，
//! 否则 12 个页面会出现 12 种高度和圆角，后期无法统一修改。
//!
//! 按控件族拆成子模块；对外仍以 `widgets::xxx` 暴露（本文件只做汇总）。

// 尺寸不在本文件定义：全部来自 `layout`（唯一真源）。
pub use crate::layout::control::H as CONTROL_H;
pub use crate::layout::control::TOGGLE_H;
pub use crate::layout::control::{CHECK, TOGGLE_W};
pub use crate::layout::row::H as ROW_H;
pub use crate::layout::row::H_SUB as ROW_H_SUB;
pub use crate::layout::row::FIRST_EXTRA as ROW_FIRST_EXTRA;
pub use crate::layout::row::PAD as ROW_PAD;

mod badge;
mod button;
mod chrome;
mod field;
mod fold;
mod gradient;
mod imagehost;
mod path;
mod popup;
mod row;
mod scrollbar;
mod selection;
mod stroke;
mod tabs;
mod surface;
mod text;
mod toggle;

pub use badge::*;
pub use button::*;
pub use chrome::*;
pub use field::*;
pub use fold::*;
pub use gradient::*;
pub use imagehost::*;
pub use path::*;
pub use popup::*;
pub use row::*;
pub use scrollbar::*;
pub use selection::*;
pub use stroke::*;
pub use tabs::*;
pub use surface::*;
pub use text::*;
pub use toggle::*;

/// 标准告警条：warning 语义底色/描边、16×12 内边距、标题 13、明细 12/18。
pub fn alert_banner(ui: &mut egui::Ui, title: &str, items: &[String]) {
    let w = crate::layout::grid::card_width(ui.available_width());
    // 轻柔语义带：无外框、12 圆角、16×12 内距（不再做成一张黄色厚卡片）。
    egui::Frame::new()
        .fill(crate::theme::warning_bg())
        .corner_radius(crate::theme::cr(12))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width((w - 32.0).max(1.0));
            ui.label(
                egui::RichText::new(title)
                    .font(crate::theme::text_body_medium())
                    .color(crate::theme::warning_fg()),
            );
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for item in items {
                ui.label(
                    egui::RichText::new(item)
                        .font(crate::theme::text_sub())
                        .color(crate::theme::warning_fg()),
                );
            }
        });
    ui.add_space(16.0);
}
