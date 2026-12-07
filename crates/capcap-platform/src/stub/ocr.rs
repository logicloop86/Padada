//! 本机 OCR（Linux / 兜底）：未实现，返回 Unsupported。

use image::RgbaImage;

use crate::api::{Capability, OcrBackend, PlatformError};

pub struct StubOcr;

impl OcrBackend for StubOcr {
    fn recognize(&self, _img: &RgbaImage) -> Result<String, PlatformError> {
        Err(PlatformError::Unsupported(Capability::Ocr))
    }
}
