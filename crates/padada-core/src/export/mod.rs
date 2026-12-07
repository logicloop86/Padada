//! 导出渲染：把「底图 + 标注」光栅化成最终 RGBA 图。
//!
//! 为什么要自己光栅化而不是截 UI：导出必须与屏幕缩放无关，
//! 输出分辨率永远等于选区物理像素，1:1 无损。

mod effects;
mod fonts;
mod render;
mod shapes;
mod text;

pub use fonts::{font_bytes, init_fonts, FontSet};
pub use render::render;
