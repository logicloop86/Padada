//! 翻译提供商：设置页「翻译」页的唯一数据来源。
//!
//! 卡片顺序按真机 capcap 1.7.27 实测（逐卡抄写）：
//! 词典模式（独立开关卡）/ Apple Translation / OpenAI / DeepSeek /
//! DeepL / DeepLX / 自定义 OpenAI 兼容 / Claude。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};
use crate::imagehost::Field;

/// 一家翻译提供商。
pub struct Provider {
    /// 稳定 id（写进 settings.json）
    pub id: &'static str,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    /// 折叠态也显示的一行说明（真机只有 Apple Translation 有）
    pub desc_zh: Option<&'static str>,
    pub desc_en: Option<&'static str>,
    /// 展开后的字段表。**空 = 真机该卡尚无已核对的字段**（不许凭空编）。
    pub fields: &'static [Field],
}

impl Provider {
    pub fn title(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Zh => self.title_zh,
            Lang::En => self.title_en,
        }
    }
    pub fn desc(&self, lang: Lang) -> Option<&'static str> {
        match lang {
            Lang::Zh => self.desc_zh,
            Lang::En => self.desc_en,
        }
    }
}

/// DeepSeek 的三个字段（真机逐框抄写）。
const DEEPSEEK_FIELDS: &[Field] = &[
    Field::secret("api_key", "API Key", "API Key", "API key"),
    Field::new("model", "模型", "Model", "deepseek-v4-flash", true),
    Field {
        key: "base_url",
        label_zh: "可选接口地址",
        label_en: "Optional endpoint",
        placeholder: "https://api.deepseek.com/chat/completions",
        required: false,
        secret: false,
        eye: false,
    },
];

/// 七家提供商（顺序即真机页内顺序）。
pub fn providers() -> &'static [Provider] {
    &[
        Provider {
            id: "apple",
            title_zh: "Apple Translation",
            title_en: "Apple Translation",
            desc_zh: Some("使用 Apple 设备端模型，可能需要下载语言数据"),
            desc_en: Some("Uses Apple's on-device model; language data may need downloading"),
            fields: &[],
        },
        Provider {
            id: "openai",
            title_zh: "OpenAI",
            title_en: "OpenAI",
            desc_zh: None,
            desc_en: None,
            fields: &[],
        },
        Provider {
            id: "deepseek",
            title_zh: "DeepSeek",
            title_en: "DeepSeek",
            desc_zh: None,
            desc_en: None,
            fields: DEEPSEEK_FIELDS,
        },
        Provider {
            id: "deepl",
            title_zh: "DeepL",
            title_en: "DeepL",
            desc_zh: None,
            desc_en: None,
            fields: &[],
        },
        Provider {
            id: "deeplx",
            title_zh: "DeepLX",
            title_en: "DeepLX",
            desc_zh: None,
            desc_en: None,
            fields: &[],
        },
        Provider {
            id: "custom-openai",
            title_zh: "自定义 OpenAI 兼容",
            title_en: "Custom OpenAI-compatible",
            desc_zh: None,
            desc_en: None,
            fields: &[],
        },
        Provider {
            id: "claude",
            title_zh: "Claude",
            title_en: "Claude",
            desc_zh: None,
            desc_en: None,
            fields: &[],
        },
    ]
}

/// 单家提供商的界面状态。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProviderForm {
    pub enabled: bool,
    /// 与 `enabled` 解耦：关掉开关不会自动收起
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
}

impl ProviderForm {
    pub fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }
    /// 必填项缺哪些。
    pub fn missing(&self, p: &Provider) -> Vec<&'static str> {
        p.fields
            .iter()
            .filter(|f| f.required && self.value(f.key).trim().is_empty())
            .map(|f| f.key)
            .collect()
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
}

/// 翻译页整体设置。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TranslateSettings {
    /// 「词典模式」开关（默认开）
    pub dictionary_mode: bool,
    #[serde(default)]
    pub forms: BTreeMap<String, ProviderForm>,
}

impl Default for TranslateSettings {
    fn default() -> Self {
        let mut forms = BTreeMap::new();
        for p in providers() {
            forms.insert(p.id.to_owned(), ProviderForm::default());
        }
        // 真机首屏：Apple Translation / DeepSeek 开着；其余关着
        for id in ["apple", "deepseek"] {
            if let Some(f) = forms.get_mut(id) {
                f.enabled = true;
            }
        }
        // DeepSeek 在真机首屏就是**展开**的（有 3 个字段），其余家折叠
        if let Some(f) = forms.get_mut("deepseek") {
            f.expanded = true;
        }
        Self {
            dictionary_mode: true,
            forms,
        }
    }
}

impl TranslateSettings {
    pub fn form(&self, id: &str) -> ProviderForm {
        self.forms.get(id).cloned().unwrap_or_default()
    }
    pub fn form_mut(&mut self, id: &str) -> &mut ProviderForm {
        self.forms.entry(id.to_owned()).or_default()
    }
    /// 词典模式那段说明（真机两行，第二行只有「和难度」三个字）。
    pub fn dictionary_desc(lang: Lang) -> String {
        tr(
            lang,
            "开启后，截图翻译识别出单个英文单词时，显示词条、音标、释义、例句和难度",
            "When on, translating a single English word shows the entry, phonetics, meanings, examples and level",
        )
        .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_order_matches_the_real_page() {
        let ids: Vec<&str> = providers().iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "apple",
                "openai",
                "deepseek",
                "deepl",
                "deeplx",
                "custom-openai",
                "claude"
            ]
        );
    }

    #[test]
    fn deepseek_fields_match_the_real_card() {
        let p = providers().iter().find(|p| p.id == "deepseek").unwrap();
        let keys: Vec<&str> = p.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys, ["api_key", "model", "base_url"]);
        assert_eq!(p.fields.iter().filter(|f| f.required).count(), 2);
        assert!(p.fields[0].secret && p.fields[0].eye);
    }

    #[test]
    fn defaults_match_the_first_screen() {
        let s = TranslateSettings::default();
        assert!(s.dictionary_mode);
        assert!(s.form("apple").enabled);
        assert!(s.form("deepseek").enabled);
        assert!(!s.form("openai").enabled);
    }
}
