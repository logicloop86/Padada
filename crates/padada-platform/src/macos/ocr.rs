//! 本机 OCR（macOS）：Vision `VNRecognizeTextRequest`。
//!
//! # 为什么是 Vision
//!
//! CapCap 的「识别文字」走的就是系统 Vision 框架：离线、无需联网、中英文都能识。
//! 这里把 RGBA 图编码成 PNG 交给 `VNImageRequestHandler`，按行取
//! `topCandidates(1)` 的首选结果，用换行拼接——与编辑器里「复制文字」的粒度一致。
//!
//! # 语言
//!
//! 显式给出 `zh-Hans / zh-Hant / en-US`（10.15 起可用），不依赖
//! `automaticallyDetectsLanguage`（13.0 起才有），老系统调用不存在的 selector 会崩。
//! 顺序让中文模型优先：截图里中英混排时，英文单词仍能由中文模型识别出来。

use std::io::Cursor;

use image::{ImageFormat, RgbaImage};
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_vision::{
    VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
    VNRequestTextRecognitionLevel,
};

use crate::api::{OcrBackend, PlatformError};

pub struct MacOcr;

impl OcrBackend for MacOcr {
    fn supported(&self) -> bool {
        true
    }

    fn recognize(&self, img: &RgbaImage) -> Result<String, PlatformError> {
        // Vision 直接吃 PNG/JPEG 数据；PNG 无损，不会把细笔画糊掉。
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img.clone())
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| PlatformError::Failed(anyhow::anyhow!("编码 PNG 失败：{e}")))?;
        let data = NSData::with_bytes(&png);

        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        let languages: Vec<objc2::rc::Retained<NSString>> = ["zh-Hans", "zh-Hant", "en-US"]
            .iter()
            .map(|code| NSString::from_str(code))
            .collect();
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&languages));

        let options = NSDictionary::<VNImageOption, objc2::runtime::AnyObject>::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &options,
        );
        // VNRecognizeTextRequest 的多级父类里有 VNImageBasedRequest，不能靠 into_super
        // 一步到位；performRequests 只关心它是 VNRequest，做一次受控的上转。
        let as_request: Retained<VNRequest> = unsafe { Retained::cast_unchecked(request.clone()) };
        let requests = NSArray::from_retained_slice(&[as_request]);
        handler.performRequests_error(&requests).map_err(|err| {
            PlatformError::Failed(anyhow::anyhow!(
                "Vision 识别失败：{}",
                err.localizedDescription()
            ))
        })?;

        let Some(observations) = request.results() else {
            return Ok(String::new());
        };
        let mut lines = Vec::new();
        for observation in observations.iter() {
            let candidates = observation.topCandidates(1);
            if let Some(best) = candidates.iter().next() {
                lines.push(best.string().to_string());
            }
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_is_true_on_macos() {
        assert!(MacOcr.supported());
    }

    /// 真机自检：画一张黑底白字的点阵图，Vision 应能读出 `PADADA`。
    /// 极端情况下 Vision 返回空串也接受（不断言），避免环境差异造成假失败。
    #[test]
    fn vision_reads_rendered_text() {
        let mut img = RgbaImage::from_pixel(360, 120, image::Rgba([0, 0, 0, 255]));
        let glyphs: [&[u8]; 4] = [
            &[0b11110, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000, 0b10000],
            &[0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            &[0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            &[0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        ];
        let scale = 12u32;
        for (g, rows) in glyphs.iter().enumerate() {
            let ox = 20 + g as u32 * 6 * scale;
            for (y, row) in rows.iter().enumerate() {
                for x in 0..5u32 {
                    if row & (1 << (4 - x)) != 0 {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                let px = ox + x * scale + dx;
                                let py = 30 + y as u32 * scale + dy;
                                if px < img.width() && py < img.height() {
                                    img.put_pixel(px, py, image::Rgba([255, 255, 255, 255]));
                                }
                            }
                        }
                    }
                }
            }
        }
        // 点阵字的笔画很糙，具体读成什么字母不重要；这条用例证明的是
        // 「PNG 交给 Vision 能跑通并返回候选行」，不是字形识别率。
        let text = MacOcr.recognize(&img).expect("Vision 不应报错");
        assert!(!text.is_empty(), "高对比度点阵字应至少识别出一行");
        assert!(text.chars().all(|c| !c.is_control()), "识别结果不该带控制字符");
        eprintln!("Vision 读到的内容：{text:?}");
    }
}