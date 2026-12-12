//! 文字识别（OCR）提供商：设置页「OCR 提供商」下拉的唯一数据来源。
//!
//! 选项与顺序按真机 padada 1.7.27 实测（点开下拉逐行抄写）：
//! Apple · 本地识别 / 百度 OCR / 腾讯云 OCR / Google Cloud Vision /
//! Azure AI Vision / OCR.space / OpenAI 兼容视觉模型 / Ollama。
//! 这里只描述"有哪些提供商、叫什么"，不包含任何识别实现。

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

/// 云端 OCR 端点的配置。密钥只落 settings，不进日志。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OcrEndpoint {
    pub enabled: bool,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl Default for OcrEndpoint {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            api_key: String::new(),
            model: String::new(),
        }
    }
}

/// OpenAI 兼容 / Ollama 两条云端 OCR 配置。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OcrCloudSettings {
    pub openai: OcrEndpoint,
    pub ollama: OcrEndpoint,
}

impl Default for OcrCloudSettings {
    fn default() -> Self {
        Self {
            openai: OcrEndpoint {
                enabled: false,
                base_url: "https://api.openai.com/v1".to_owned(),
                api_key: String::new(),
                model: "gpt-4o-mini".to_owned(),
            },
            ollama: OcrEndpoint {
                enabled: false,
                base_url: "http://127.0.0.1:11434".to_owned(),
                api_key: String::new(),
                model: "llava".to_owned(),
            },
        }
    }
}

impl OcrCloudSettings {
    pub fn endpoint(&self, provider: OcrProvider) -> Option<&OcrEndpoint> {
        match provider {
            OcrProvider::OpenAiCompatible => Some(&self.openai),
            OcrProvider::Ollama => Some(&self.ollama),
            _ => None,
        }
    }
    pub fn endpoint_mut(&mut self, provider: OcrProvider) -> Option<&mut OcrEndpoint> {
        match provider {
            OcrProvider::OpenAiCompatible => Some(&mut self.openai),
            OcrProvider::Ollama => Some(&mut self.ollama),
            _ => None,
        }
    }
}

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
    #[serde(rename = "openai-compatible", alias = "open-ai-compatible")]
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

#[cfg(test)]
mod cloud_settings_tests {
    use super::*;

    #[test]
    fn cloud_defaults_are_disabled_but_prefilled() {
        let c = OcrCloudSettings::default();
        assert!(!c.openai.enabled && !c.ollama.enabled);
        assert_eq!(c.openai.base_url, "https://api.openai.com/v1");
        assert_eq!(c.ollama.model, "llava");
        assert!(c.endpoint(OcrProvider::OpenAiCompatible).is_some());
        assert!(c.endpoint(OcrProvider::Baidu).is_none());
    }

    #[test]
    fn old_settings_get_cloud_defaults() {
        let c: OcrCloudSettings = serde_json::from_str("{}").unwrap();
        assert!(!c.openai.enabled);
        assert_eq!(c.ollama.base_url, "http://127.0.0.1:11434");
    }
}

#[cfg(test)]
mod serde_id_tests {
    use super::*;

    #[test]
    fn every_provider_serializes_to_its_stable_id() {
        for p in OcrProvider::all() {
            let json = serde_json::to_string(&p).unwrap();
            assert_eq!(json, format!("\"{}\"", p.id()), "{:?}", p);
            let back: OcrProvider = serde_json::from_str(&json).unwrap();
            assert_eq!(back, p);
        }
    }
}
