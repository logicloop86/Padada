//! 编辑器工具栏的**数据模型**（唯一真源）。
//!
//! - 有哪些工具（`ToolbarItem`，30 项，与 capcap 1.7.27 实测一致）
//! - 每个工具归哪条工具栏（`ToolbarLayout`：主 / 侧 / 隐藏）
//! - 默认快捷键的**描述**（`Trigger`，不含任何平台 API）
//!
//! 不管怎么画、不管怎么拖、不碰 egui —— 所以能被单测直接驱动，
//! 也能被以后的 Windows/Linux 前端共用同一份定义。

mod item;
mod layout;
mod persistence;

#[cfg(test)]
mod tests;

pub use item::*;
pub use layout::*;
