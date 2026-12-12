//! 翻译提供商的接口契约（零 cfg）。
//!
//! 上层只表达「把这段文字翻成哪种语言、用哪家提供商、配置是什么」；
//! 具体 HTTP 请求、鉴权头、响应解析全部在 portable 实现里。

use std::collections::BTreeMap;

use super::PlatformError;

#[derive(Clone, Debug)]
pub struct TranslateRequest {
    /// 提供商 id：openai / deepseek / deepl / deeplx / custom-openai / claude / apple
    pub provider: String,
    pub text: String,
    /// 目标语言：zh / en
    pub target_lang: String,
    /// 是否词典模式（单词/短语查词）；由调用方按设置与文本判定。
    pub dictionary: bool,
    /// 该提供商在设置页里填的字段（API Key、模型、地址等）。
    pub values: BTreeMap<String, String>,
}

pub trait TranslateBackend: Send + Sync {
    fn translate(&self, req: &TranslateRequest) -> Result<String, PlatformError>;
}
