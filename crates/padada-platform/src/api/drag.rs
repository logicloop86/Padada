//! 贴图拖出：把钉住的图片作为文件拖到其他应用。
//!
//! Windows 用 Shell 的 SHDoDragDrop；macOS/Linux 暂返回 Unsupported。

use image::RgbaImage;

use super::PlatformError;

pub trait DragBackend: Send + Sync {
    fn supported(&self) -> bool;

    /// 从标题对应的顶层窗口发起一次文件拖放（临时 PNG）。
    fn drag_out(&self, title: &str, image: &RgbaImage) -> Result<(), PlatformError>;
}
