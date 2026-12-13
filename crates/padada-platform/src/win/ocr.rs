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

use crate::api::{OcrBackend, OcrLine, PlatformError};

pub struct WinOcr;

impl OcrBackend for WinOcr {
    fn supported(&self) -> bool {
        true
    }

    fn recognize(&self, img: &RgbaImage) -> Result<String, PlatformError> {
        Ok(self
            .recognize_lines(img)?
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    fn recognize_lines(&self, img: &RgbaImage) -> Result<Vec<OcrLine>, PlatformError> {
        unsafe {
            // 后台线程通常没有初始化 COM；RPC_E_CHANGED_MODE 说明已经初始化过，忽略即可。
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return Ok(Vec::new());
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
        // 选已安装的识别语言：优先中文（Windows 中文 OCR 引擎同时认英文），
        // 否则用第一个可用语言；一个都没装就是缺语言包。
        let lang_list = OcrEngine::AvailableRecognizerLanguages()
            .map_err(|e| failed("读取 OCR 语言包失败", e))?;
        let n = lang_list.Size().map_err(|e| failed("读取 OCR 语言包数量失败", e))?;
        if n == 0 {
            return Err(PlatformError::Failed(anyhow::Error::msg(
                "系统未安装 OCR 语言包（设置 → 时间和语言 → 语言 → 添加中文/英文的识别组件）",
            )));
        }
        let mut chosen = None;
        let mut first = None;
        for i in 0..n {
            let language = lang_list
                .GetAt(i)
                .map_err(|e| failed("读取 OCR 语言失败", e))?;
            let tag = language
                .LanguageTag()
                .map_err(|e| failed("读取 OCR 语言标记失败", e))?
                .to_string();
            if first.is_none() {
                first = Some(language.clone());
            }
            if tag.to_ascii_lowercase().starts_with("zh") {
                chosen = Some(language);
                break;
            }
        }
        let Some(language) = chosen.or(first) else {
            return Err(PlatformError::Failed(anyhow::Error::msg(
                "系统未安装 OCR 语言包",
            )));
        };
        let engine = OcrEngine::TryCreateFromLanguage(&language).map_err(|e| {
            PlatformError::Failed(anyhow::Error::msg(format!(
                "系统 OCR 语言包不可用（{}）：{e}",
                language.LanguageTag().map(|t| t.to_string()).unwrap_or_default()
            )))
        })?;
        let op = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| failed("启动识别失败", e))?;
        let result = block_on(async { op.await }).map_err(|e| failed("识别失败", e))?;

        let mut out = Vec::new();
        let lines = result.Lines().map_err(|e| failed("读取识别结果失败", e))?;
        let n = lines.Size().map_err(|e| failed("读取识别行数失败", e))?;
        for i in 0..n {
            let line = lines.GetAt(i).map_err(|e| failed("读取识别行失败", e))?;
            let text = line.Text().map_err(|e| failed("读取识别文字失败", e))?;
            // 行框 = 该行所有词框的并集（Windows OCR 词框是图片像素）。
            let mut bbox: Option<padada_core::Rect> = None;
            if let Ok(words) = line.Words() {
                let wn = words.Size().unwrap_or(0);
                for wi in 0..wn {
                    let Ok(word) = words.GetAt(wi) else { continue };
                    let Ok(r) = word.BoundingRect() else { continue };
                    let rect = padada_core::Rect::new(
                        r.X as f32,
                        r.Y as f32,
                        r.Width as f32,
                        r.Height as f32,
                    );
                    bbox = Some(match bbox {
                        Some(b) => padada_core::Rect::new(
                            b.x.min(rect.x),
                            b.y.min(rect.y),
                            b.right().max(rect.right()) - b.x.min(rect.x),
                            b.bottom().max(rect.bottom()) - b.y.min(rect.y),
                        ),
                        None => rect,
                    });
                }
            }
            out.push(OcrLine {
                text: text.to_string(),
                bbox,
            });
        }
        Ok(out)
    }
}

fn failed(what: &str, e: windows::core::Error) -> PlatformError {
    PlatformError::Failed(anyhow::Error::msg(format!("{what}：{e}")))
}
