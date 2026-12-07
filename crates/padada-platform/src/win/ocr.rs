//! 本机 OCR（Windows）：Windows.Media.Ocr。
//!
//! 不依赖任何外部程序；识别在调用线程完成，app 层必须把它放到后台线程。
//! 系统没装识别语言包时 TryCreateFromUserProfileLanguages 会失败，
//! 这里按「能力不可用」返回 Unsupported，界面提示而不是崩。

use image::RgbaImage;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use pollster::block_on;

use crate::api::{OcrBackend, PlatformError};

pub struct WinOcr;

impl OcrBackend for WinOcr {
    fn supported(&self) -> bool {
        true
    }

    fn recognize(&self, img: &RgbaImage) -> Result<String, PlatformError> {
        unsafe {
            // 后台线程通常没有初始化 COM；RPC_E_CHANGED_MODE 说明已经初始化过，忽略即可。
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return Ok(String::new());
        }
        // WinRT OCR 要 BGRA8；截图 alpha 恒为 255，直接换通道顺序即可。
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for p in img.pixels() {
            bgra.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
        let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)
            .map_err(|e| failed("创建像素缓冲失败", e))?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
        )
        .map_err(|e| failed("创建位图失败", e))?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
            PlatformError::Failed(anyhow::Error::msg(format!("系统 OCR 不可用：{e}")))
        })?;
        let op = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| failed("启动识别失败", e))?;
        let result = block_on(async { op.await }).map_err(|e| failed("识别失败", e))?;

        let mut out = String::new();
        let lines = result.Lines().map_err(|e| failed("读取识别结果失败", e))?;
        let n = lines.Size().map_err(|e| failed("读取识别行数失败", e))?;
        for i in 0..n {
            let line = lines.GetAt(i).map_err(|e| failed("读取识别行失败", e))?;
            let text = line.Text().map_err(|e| failed("读取识别文字失败", e))?;
            out.push_str(&text.to_string());
            out.push('\n');
        }
        Ok(out.trim_end().to_string())
    }
}

fn failed(what: &str, e: windows::core::Error) -> PlatformError {
    PlatformError::Failed(anyhow::Error::msg(format!("{what}：{e}")))
}
