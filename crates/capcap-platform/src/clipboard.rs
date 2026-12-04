//! 剪贴板：图片与文本。

use anyhow::Result;
use image::RgbaImage;

/// 把图片写入系统剪贴板（PNG 等价的原始像素，粘贴到 Word / 微信 / Figma 均为无损）。
pub fn copy_image(img: &RgbaImage) -> Result<()> {
    let mut cb = arboard::Clipboard::new()?;
    let data = arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: std::borrow::Cow::Borrowed(img.as_raw().as_slice()),
    };
    cb.set_image(data)?;
    Ok(())
}

pub fn copy_text(text: &str) -> Result<()> {
    let mut cb = arboard::Clipboard::new()?;
    cb.set_text(text.to_string())?;
    Ok(())
}