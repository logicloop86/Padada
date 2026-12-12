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
pub use crate::layout::control::TOGGLE_W;
pub use crate::layout::row::H as ROW_H;
pub use crate::layout::row::H_SUB as ROW_H_SUB;
pub use crate::layout::row::FIRST_EXTRA as ROW_FIRST_EXTRA;
pub use crate::layout::row::PAD as ROW_PAD;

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
mod stroke;
mod surface;
mod text;
mod toggle;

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
pub use stroke::*;
pub use surface::*;
pub use text::*;
pub use toggle::*;
