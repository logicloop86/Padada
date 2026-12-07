//! 文字识别（OCR）提供商：设置页「OCR 提供商」下拉的唯一数据来源。
//!
//! 选项与顺序按真机 capcap 1.7.27 实测（点开下拉逐行抄写）：
//! Apple · 本地识别 / 百度 OCR / 腾讯云 OCR / Google Cloud Vision /
//! Azure AI Vision / OCR.space / OpenAI 兼容视觉模型 / Ollama。
//! 这里只描述"有哪些提供商、叫什么"，不包含任何识别实现。

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

/// OCR 提供商。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OcrProvider {
    /// 系统自带（macOS Vision）
    Apple,
    Baidu,
    Tencent,
    GoogleVision,
    AzureVision,
    OcrSpace,
    /// 任何 OpenAI 兼容的多模态接口
    OpenAiCompatible,
    Ollama,
}

impl Default for OcrProvider {
    fn default() -> Self {
        Self::Apple
    }
}

impl OcrProvider {
    /// 全部选项，**顺序即真机菜单顺序**。
    pub fn all() -> [Self; 8] {
        [
            Self::Apple,
            Self::Baidu,
            Self::Tencent,
            Self::GoogleVision,
            Self::AzureVision,
            Self::OcrSpace,
            Self::OpenAiCompatible,
            Self::Ollama,
        ]
    }

    /// 稳定 id（写进 settings.json，不许随文案变）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Apple => "apple",
            Self::Baidu => "baidu",
            Self::Tencent => "tencent",
            Self::GoogleVision => "google-vision",
            Self::AzureVision => "azure-vision",
            Self::OcrSpace => "ocr-space",
            Self::OpenAiCompatible => "openai-compatible",
            Self::Ollama => "ollama",
        }
    }

    /// 菜单里显示的名字。
    pub fn label(self, lang: Lang) -> String {
        match self {
            Self::Apple => tr(lang, "Apple · 本地识别", "Apple · On-device").to_owned(),
            Self::Baidu => tr(lang, "百度 OCR", "Baidu OCR").to_owned(),
            Self::Tencent => tr(lang, "腾讯云 OCR", "Tencent Cloud OCR").to_owned(),
            Self::GoogleVision => "Google Cloud Vision".to_owned(),
            Self::AzureVision => "Azure AI Vision".to_owned(),
            Self::OcrSpace => "OCR.space".to_owned(),
            Self::OpenAiCompatible => {
                tr(lang, "OpenAI 兼容视觉模型", "OpenAI-compatible vision model").to_owned()
            }
            Self::Ollama => "Ollama".to_owned(),
        }
    }

    /// 这页底下那行说明：本地识别不上传图片，云端提供商要上传。
    pub fn on_device(self) -> bool {
        matches!(self, Self::Apple | Self::Ollama)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_order_matches_the_real_menu() {
        let ids: Vec<&str> = OcrProvider::all().iter().map(|p| p.id()).collect();
        assert_eq!(
            ids,
            [
                "apple",
                "baidu",
                "tencent",
                "google-vision",
                "azure-vision",
                "ocr-space",
                "openai-compatible",
                "ollama"
            ]
        );
    }

    #[test]
    fn default_is_apple_on_device() {
        assert_eq!(OcrProvider::default(), OcrProvider::Apple);
        assert!(OcrProvider::Apple.on_device());
        assert!(!OcrProvider::Baidu.on_device());
    }
}
