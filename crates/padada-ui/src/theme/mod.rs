//! 主题：调色板、字号标度、字体安装、全局 Style 与换肤。
//!
//! 全软件固定深色：页面禁止直接写色值/字号，颜色只走 `Palette::dark()` 的
//! 语义 Token（可被用户皮肤文件覆盖其中若干键），字号走 `size::*` 与 `text_*()`。
//! 不存在浅色分支，也不再提供浅色/跟随系统入口。

mod accessors;
mod dark;
mod fonts;
mod getters;
mod palette;
mod state;
mod style;

#[cfg(test)]
mod tests;

pub use accessors::*;
pub use fonts::*;
pub use getters::*;
pub use palette::*;
pub use state::*;
pub use style::*;
