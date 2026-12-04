//! 剪贴板的可移植实现（基于 `arboard`）。
//!
//! Windows（OpenClipboard / CF_DIB）与 macOS（NSPasteboard）共用这一份代码，
//! 差异由 `arboard` 内部消化，我们不需要感知。

use image::RgbaImage;

use crate::api::{Capability, ClipboardBackend, PlatformError};

/// 跨平台剪贴板后端。
pub struct PortableClipboard;

impl ClipboardBackend for PortableClipboard {
    /// 把图片写入系统剪贴板（原始像素，粘贴到 Word / 微信 / Figma 均为无损）。
    fn copy_image(&self, img: &RgbaImage) -> Result<(), PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        let data = arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: std::borrow::Cow::Borrowed(img.as_raw().as_slice()),
        };
        cb.set_image(data).map_err(wrap)?;
        Ok(())
    }

    fn copy_text(&self, text: &str) -> Result<(), PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        cb.set_text(text.to_string()).map_err(wrap)?;
        Ok(())
    }
}

fn wrap(e: arboard::Error) -> PlatformError {
    PlatformError::Failed(anyhow::Error::new(e).context(format!("写入{}失败", Capability::Clipboard.label())))
}
