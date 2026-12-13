//! 翻译提供商：设置页「翻译」页的唯一数据来源。
//!
//! 卡片顺序按真机 padada 1.7.27 实测（逐卡抄写）：
//! 词典模式（独立开关卡）/ Apple Translation / OpenAI / DeepSeek /
//! DeepL / DeepLX / 自定义 OpenAI 兼容 / Claude。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

const fn default_true() -> bool {
    true
}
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


/// OpenAI 的三个字段。字段集来自真机偏好 `translation.openai.config = {apiKey, model, endpoint}`，
/// 地址占位符取二进制内 `https://api.openai.com/v1/chat/completions`、模型占位符 `e.g. gpt-4o-mini`。
const OPENAI_FIELDS: &[Field] = &[
    Field::secret("api_key", "API Key", "API Key", "API Key"),
    Field::new("model", "模型", "Model", "e.g. gpt-4o-mini", true),
    Field {
        key: "base_url",
        label_zh: "可选接口地址",
        label_en: "Optional endpoint",
        placeholder: "https://api.openai.com/v1/chat/completions",
        required: false,
        secret: false,
        eye: false,
    },
];

/// DeepL：只有 API Key + 接口地址（无模型）。地址占位符是真机里的
/// `Auto: api-free.deepl.com for :fx keys`——`:fx` 结尾的 key 会自动走免费域名。
const DEEPL_FIELDS: &[Field] = &[
    Field::secret("api_key", "API Key", "API Key", "API Key"),
    Field {
        key: "base_url",
        label_zh: "接口地址",
        label_en: "Endpoint",
        placeholder: "Auto: api-free.deepl.com for :fx keys",
        required: false,
        secret: false,
        eye: false,
    },
];

/// DeepLX：地址必填、key 可选（`https://api.deeplx.org/{{apiKey}}/translate`）。
const DEEPLX_FIELDS: &[Field] = &[
    Field::secret_opt("api_key", "可选 API Key", "Optional API Key", "API Key"),
    Field {
        key: "base_url",
        label_zh: "接口地址",
        label_en: "Endpoint",
        placeholder: "https://api.deeplx.org/{{apiKey}}/translate",
        required: true,
        secret: false,
        eye: false,
    },
];

/// 自定义 OpenAI 兼容：三字段，地址必填（示例地址来自真机二进制）。
const CUSTOM_FIELDS: &[Field] = &[
    Field::secret("api_key", "API Key", "API Key", "API Key"),
    Field::new("model", "模型", "Model", "e.g. gpt-4o-mini", true),
    Field {
        key: "base_url",
        label_zh: "接口地址",
        label_en: "Endpoint",
        placeholder: "https://api.example.com/v1/chat/completions",
        required: true,
        secret: false,
        eye: false,
    },
];

/// Claude：三字段，模型占位 `claude-3-5-haiku-latest`，地址可选。
const CLAUDE_FIELDS: &[Field] = &[
    Field::secret("api_key", "API Key", "API Key", "API Key"),
    Field::new("model", "模型", "Model", "claude-3-5-haiku-latest", true),
    Field {
        key: "base_url",
        label_zh: "可选接口地址",
        label_en: "Optional endpoint",
        placeholder: "https://api.anthropic.com/v1/messages",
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
            fields: OPENAI_FIELDS,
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
            fields: DEEPL_FIELDS,
        },
        Provider {
            id: "deeplx",
            title_zh: "DeepLX",
            title_en: "DeepLX",
            desc_zh: None,
            desc_en: None,
            fields: DEEPLX_FIELDS,
        },
        Provider {
            id: "custom-openai",
            title_zh: "自定义 OpenAI 兼容",
            title_en: "Custom OpenAI-compatible",
            desc_zh: None,
            desc_en: None,
            fields: CUSTOM_FIELDS,
        },
        Provider {
            id: "claude",
            title_zh: "Claude",
            title_en: "Claude",
            desc_zh: None,
            desc_en: None,
            fields: CLAUDE_FIELDS,
        },
    ]
}

/// 单家提供商的界面状态。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderForm {
    /// 缺省 false：手写/旧版 settings.json 里只写了 expanded 时不能让整条反序列化失败，
    /// 否则 serde 会把整个 TranslateSettings 退回默认值（真机踩过：全展开的配置没生效）。
    #[serde(default)]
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

/// 翻译目标语言（源语言自动）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetLang {
    /// 跟随界面语言（旧行为）
    #[default]
    Auto,
    Zh,
    En,
    Ja,
    Ko,
    Fr,
    De,
    Es,
    Ru,
}

impl TargetLang {
    pub const ALL: [Self; 9] = [
        Self::Auto,
        Self::Zh,
        Self::En,
        Self::Ja,
        Self::Ko,
        Self::Fr,
        Self::De,
        Self::Es,
        Self::Ru,
    ];
    pub fn code(self, ui_lang: Lang) -> &'static str {
        match self {
            Self::Auto => match ui_lang {
                Lang::Zh => "zh",
                Lang::En => "en",
            },
            Self::Zh => "zh",
            Self::En => "en",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Fr => "fr",
            Self::De => "de",
            Self::Es => "es",
            Self::Ru => "ru",
        }
    }
    pub fn label(self, ui_lang: Lang) -> &'static str {
        match self {
            Self::Auto => tr(ui_lang, "自动", "Auto"),
            Self::Zh => tr(ui_lang, "中文", "Chinese"),
            Self::En => tr(ui_lang, "英语", "English"),
            Self::Ja => tr(ui_lang, "日语", "Japanese"),
            Self::Ko => tr(ui_lang, "韩语", "Korean"),
            Self::Fr => tr(ui_lang, "法语", "French"),
            Self::De => tr(ui_lang, "德语", "German"),
            Self::Es => tr(ui_lang, "西班牙语", "Spanish"),
            Self::Ru => tr(ui_lang, "俄语", "Russian"),
        }
    }
}

/// 翻译页整体设置。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslateSettings {
    /// 「词典模式」开关（默认开）。缺省必须为 true——缺这一项会让整条
    /// TranslateSettings 反序列化失败，进而整个 Settings 退回默认值。
    #[serde(default = "default_true")]
    pub dictionary_mode: bool,
    /// 目标语言；Auto = 跟随界面语言（兼容旧设置）。
    #[serde(default)]
    pub target_lang: TargetLang,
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
            target_lang: TargetLang::Auto,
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
            "开启后，截图翻译识别出单个英文单词时，显示词条、音标、释义和例句",
            "When on, translating a single English word shows the entry, phonetics, meanings and examples",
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

#[cfg(test)]
mod target_lang_tests {
    use super::*;

    #[test]
    fn target_language_codes_and_default() {
        let s = TranslateSettings::default();
        assert_eq!(s.target_lang, TargetLang::Auto);
        assert_eq!(TargetLang::Auto.code(Lang::Zh), "zh");
        assert_eq!(TargetLang::Auto.code(Lang::En), "en");
        assert_eq!(TargetLang::Zh.code(Lang::En), "zh");
        assert_eq!(TargetLang::En.code(Lang::Zh), "en");
        assert_eq!(TargetLang::Ja.code(Lang::Zh), "ja");
        assert_eq!(TargetLang::Ko.code(Lang::Zh), "ko");
        assert_eq!(TargetLang::Fr.code(Lang::Zh), "fr");
        assert_eq!(TargetLang::De.code(Lang::Zh), "de");
        assert_eq!(TargetLang::Es.code(Lang::Zh), "es");
        assert_eq!(TargetLang::Ru.code(Lang::Zh), "ru");
        assert_eq!(TargetLang::ALL.len(), 9);
    }

    #[test]
    fn old_settings_default_target_to_auto() {
        let s: TranslateSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.target_lang, TargetLang::Auto);
        let t: TranslateSettings =
            serde_json::from_str(r#"{"target_lang":"En"}"#).unwrap();
        assert_eq!(t.target_lang, TargetLang::En);
    }
}
#[cfg(test)]
mod label_tests {
    use super::TargetLang;

    #[test]
    fn target_language_labels_use_ui_font_safe_scripts() {
        assert_eq!(TargetLang::Ko.label(crate::Lang::Zh), "韩语");
        assert_eq!(TargetLang::Ru.label(crate::Lang::Zh), "俄语");
        assert_eq!(TargetLang::Ja.label(crate::Lang::En), "Japanese");
        for t in TargetLang::ALL {
            let zh = t.label(crate::Lang::Zh);
            let en = t.label(crate::Lang::En);
            assert!(zh.chars().all(|c| c.is_ascii() || ('一'..='鿿').contains(&c)));
            assert!(en.is_ascii());
        }
    }
}
