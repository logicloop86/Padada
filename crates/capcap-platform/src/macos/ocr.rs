//! 本机 OCR（macOS）：待接 Vision。未实现前返回 Unsupported，界面提示。

use image::RgbaImage;

use crate::api::{Capability, OcrBackend, PlatformError};

pub struct MacOcr;

impl OcrBackend for MacOcr {
    fn recognize(&self, _img: &RgbaImage) -> Result<String, PlatformError> {
        Err(PlatformError::Unsupported(Capability::Ocr))
    }
}
