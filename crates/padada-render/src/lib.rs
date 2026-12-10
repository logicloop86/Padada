//! 跨平台 CPU 光栅化后端。
//!
//! egui 只负责「布局 + 生成三角形」，这里把 `ClippedPrimitive` 画进一块 RGBA 缓冲：
//! - 纹理：字体图集、图片都存成 CPU 里的 `Color32` 表（premultiplied）；
//! - 三角形：重心坐标插值 + 双线性采样 + premultiplied alpha 混合；
//! - 纯色三角形走快速填充（背景/卡片占大多数像素）。
//!
//! 呈现层（Windows GDI/DIB、macOS CoreGraphics、Linux SHM）由 softbuffer 负责，
//! 本 crate 不依赖任何平台 API。

mod damage;
pub mod raster;
pub mod renderer;
pub mod texture;

pub use raster::{render, RenderStats};
pub use renderer::{FrameStats, Renderer};
pub use texture::TextureStore;
