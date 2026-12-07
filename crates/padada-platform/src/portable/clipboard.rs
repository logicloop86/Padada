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

    fn read_image(&self) -> Result<Option<RgbaImage>, PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        let data = match cb.get_image() {
            Ok(d) => d,
            // 剪贴板里没有图片是常态（用户复制的是文字），不是失败。
            Err(arboard::Error::ContentNotAvailable) => return Ok(None),
            Err(e) => return Err(wrap(e)),
        };
        let expected = data.width.saturating_mul(data.height).saturating_mul(4);
        if data.bytes.len() < expected {
            return Ok(None);
        }
        Ok(RgbaImage::from_raw(
            data.width as u32,
            data.height as u32,
            data.bytes[..expected].to_vec(),
        ))
    }

    fn read_text(&self) -> Result<Option<String>, PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        match cb.get_text() {
            Ok(t) => Ok(Some(t)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(wrap(e)),
        }
    }

    fn read_files(&self) -> Result<Vec<std::path::PathBuf>, PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        match cb.get().file_list() {
            Ok(files) => Ok(files),
            Err(arboard::Error::ContentNotAvailable) => Ok(Vec::new()),
            Err(e) => Err(wrap(e)),
        }
    }

    fn copy_files(&self, files: &[std::path::PathBuf]) -> Result<(), PlatformError> {
        let mut cb = arboard::Clipboard::new().map_err(wrap)?;
        cb.set().file_list(files).map_err(wrap)?;
        Ok(())
    }
}

fn wrap(e: arboard::Error) -> PlatformError {
    PlatformError::Failed(anyhow::Error::new(e).context(format!("写入{}失败", Capability::Clipboard.label())))
}
