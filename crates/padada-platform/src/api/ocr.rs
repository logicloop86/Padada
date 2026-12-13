//! 本机文字识别（OCR）的接口契约（零 cfg）。
//!
//! 识别是重活，调用方必须放到后台线程；接口本身只表达「给我图，还我文字」。

use image::RgbaImage;
use padada_core::Rect;

use super::PlatformError;

/// 一条识别行：文字 + 图片像素包围盒（平台不提供词框时为 None）。
#[derive(Clone, Debug, PartialEq)]
pub struct OcrLine {
    pub text: String,
    pub bbox: Option<Rect>,
}

pub trait OcrBackend: Send + Sync {
    /// 此平台是否有本机 OCR。
    fn supported(&self) -> bool {
        false
    }

    /// 识别整张图的文字，按行用换行拼接。没有识别到时返回空串。
    fn recognize(&self, img: &RgbaImage) -> Result<String, PlatformError>;

    /// 识别并返回逐行包围盒（自动打码用）。
    ///
    /// 默认实现只给文字、不给框；能出词框的平台覆写它。
    fn recognize_lines(&self, img: &RgbaImage) -> Result<Vec<OcrLine>, PlatformError> {
        Ok(self
            .recognize(img)?
            .lines()
            .map(|l| OcrLine {
                text: l.to_owned(),
                bbox: None,
            })
            .collect())
    }
}
