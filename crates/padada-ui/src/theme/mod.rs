//! 主题：调色板、字号标度、字体安装、全局 Style 与换肤。
//!
//! 页面禁止直接写色值/字号：颜色走 `Palette`（`dark` / `light` + 换肤覆盖），
//! 字号走 `size::*` 与 `text_*()`；换肤只改这里一处。
//!
//! 外观主题默认深色（`ThemePref::Dark`），可选浅色 / 跟随系统；
//! 用户皮肤文件只能在所选皮肤上覆盖若干颜色 Token。

mod accessors;
mod dark;
mod fonts;
mod getters;
mod light;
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
