//! 本机文字识别（OCR）的接口契约（零 cfg）。
//!
//! 识别是重活，调用方必须放到后台线程；接口本身只表达「给我图，还我文字」。

use image::RgbaImage;

use super::PlatformError;

pub trait OcrBackend: Send + Sync {
    /// 此平台是否有本机 OCR。
    fn supported(&self) -> bool {
        false
    }

    /// 识别整张图的文字，按行用换行拼接。没有识别到时返回空串。
    fn recognize(&self, img: &RgbaImage) -> Result<String, PlatformError>;
}
