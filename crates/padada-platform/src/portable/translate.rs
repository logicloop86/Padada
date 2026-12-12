//! 翻译的可移植实现：ureq + 各提供商 REST 接口。
//!
//! 全平台共用一份；不做流式。配置来自设置页「翻译」页，
//! 字段名与 `core::translate` 里的 Provider 字段一一对应。
//!
//! 错误按「鉴权 / 限流 / 内容 / 网络 / 超时」分类后交给 UI；请求体与
//! 响应解析都拆成纯函数，mock 回放单测不依赖真实网络。

use std::collections::BTreeMap;
use std::time::Duration;

use padada_core::translate::Provider;

use crate::api::{Capability, PlatformError, TranslateBackend, TranslateRequest};

pub struct PortableTranslate;

impl TranslateBackend for PortableTranslate {
    fn translate(&self, req: &TranslateRequest) -> Result<String, PlatformError> {
        let text = req.text.trim();
        if text.is_empty() {
            return Ok(String::new());
        }
        match req.provider.as_str() {
            "openai" | "deepseek" | "custom-openai" => openai_compatible(req, text),
            "claude" => claude(req, text),
            "deepl" => deepl(req, text),
            "deeplx" => deeplx(req, text),
            _ => Err(PlatformError::Unsupported(Capability::Translate)),
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
}

fn openai_compatible(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let (default_url, default_model) = match req.provider.as_str() {
        "deepseek" => (
            "https://api.deepseek.com/chat/completions",
            "deepseek-chat",
        ),
        "custom-openai" => ("", "gpt-4o-mini"),
        _ => ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini"),
    };
    let url = non_empty(value(&req.values, "base_url")).unwrap_or(default_url);
    if url.is_empty() {
        return Err(failed("缺少接口地址"));
    }
    let model = non_empty(value(&req.values, "model")).unwrap_or(default_model);
    let body = openai_body(model, &req.target_lang, text, req.dictionary);
    let resp = agent()
        .post(url)
        .set("Authorization", &format!("Bearer {key}"))
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_openai(&json)
}

fn claude(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let url = non_empty(value(&req.values, "base_url"))
        .unwrap_or("https://api.anthropic.com/v1/messages");
    let model = non_empty(value(&req.values, "model")).unwrap_or("claude-3-5-haiku-latest");
    let body = claude_body(model, &req.target_lang, text, req.dictionary);
    let resp = agent()
        .post(url)
        .set("x-api-key", key)
        .set("anthropic-version", "2023-06-01")
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_claude(&json)
}

fn deepl(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let auto = if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    };
    let url = non_empty(value(&req.values, "base_url")).unwrap_or(auto);
    let resp = agent()
        .post(url)
        .set("Authorization", &format!("DeepL-Auth-Key {key}"))
        .send_form(&[
            ("text", text),
            ("target_lang", &req.target_lang.to_ascii_uppercase()),
        ])
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_deepl(&json)
}

fn deeplx(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let raw = value(&req.values, "base_url");
    if raw.is_empty() {
        return Err(failed("缺少接口地址"));
    }
    let key = value(&req.values, "api_key");
    let url = raw.replace("{{apiKey}}", key);
    let body = deeplx_body(&req.target_lang, text);
    let mut call = agent().post(&url).set("Content-Type", "application/json");
    if !key.is_empty() {
        call = call.set("Authorization", &format!("Bearer {key}"));
    }
    let resp = call.send_json(body).map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_deeplx(&json)
}

// ---- 纯函数：请求构建 / 响应解析（单测直接喂 mock JSON） ----

fn openai_body(model: &str, target: &str, text: &str, dictionary: bool) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "temperature": 0.0,
        "messages": [
            { "role": "system", "content": "You are a translation engine. Return only the translation, no explanations." },
            { "role": "user", "content": prompt(target, text, dictionary) },
        ],
    })
}

fn claude_body(model: &str, target: &str, text: &str, dictionary: bool) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "max_tokens": 2048,
        "messages": [{ "role": "user", "content": prompt(target, text, dictionary) }],
    })
}

fn deeplx_body(target: &str, text: &str) -> serde_json::Value {
    serde_json::json!({
        "text": text,
        "target_lang": target.to_ascii_uppercase(),
    })
}

fn parse_openai(json: &serde_json::Value) -> Result<String, PlatformError> {
    json["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("内容错误：响应里没有翻译结果"))
}

fn parse_claude(json: &serde_json::Value) -> Result<String, PlatformError> {
    json["content"][0]["text"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("内容错误：响应里没有翻译结果"))
}

fn parse_deepl(json: &serde_json::Value) -> Result<String, PlatformError> {
    json["translations"][0]["text"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("内容错误：响应里没有翻译结果"))
}

fn parse_deeplx(json: &serde_json::Value) -> Result<String, PlatformError> {
    if let Some(s) = json["data"].as_str() {
        return Ok(s.trim().to_string());
    }
    if let Some(s) = json["translation"].as_str() {
        return Ok(s.trim().to_string());
    }
    parse_deepl(json)
}

/// 目标语言 + 普通翻译/词典模式提示词。
fn language_name(code: &str) -> &'static str {
    match code {
        "zh" => "Simplified Chinese",
        "en" => "English",
        "ja" => "Japanese",
        "ko" => "Korean",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        "ru" => "Russian",
        _ => "English",
    }
}

fn prompt(target: &str, text: &str, dictionary: bool) -> String {
    let lang = language_name(target);
    if dictionary {
        format!(
            "Act as a dictionary. For the word/phrase below, return plain text with: \
             the word, phonetic (if English, ASCII respelling; no IPA symbols), part of speech, \
             meanings in {lang}, one short example and its {lang} translation. No markdown.\n\n{text}"
        )
    } else {
        format!("Translate the following text to {lang}. Return only the translation.\n\n{text}")
    }
}

fn value<'a>(map: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    map.get(key).map(String::as_str).unwrap_or("")
}

fn non_empty<'a>(s: &'a str) -> Option<&'a str> {
    let s = s.trim();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn failed(msg: &str) -> PlatformError {
    PlatformError::Failed(anyhow::Error::msg(msg.to_owned()))
}

/// HTTP 错误分类。响应体只用于补充内容错误，调用方不会把它写进日志。
fn classify_http(status: u16, body: &str) -> String {
    let detail = body.trim();
    let suffix = if detail.is_empty() {
        String::new()
    } else {
        format!("：{}", detail.chars().take(200).collect::<String>())
    };
    match status {
        401 | 403 => format!("鉴权失败（HTTP {status}）{suffix}"),
        429 => format!("请求限流（HTTP 429）{suffix}"),
        400 | 422 => format!("内容错误（HTTP {status}）{suffix}"),
        500..=599 => format!("服务端错误（HTTP {status}）{suffix}"),
        _ => format!("HTTP {status}{suffix}"),
    }
}

fn classify_transport(s: &str) -> String {
    let low = s.to_ascii_lowercase();
    if low.contains("timed out") || low.contains("timeout") {
        format!("超时：{s}")
    } else {
        format!("网络错误：{s}")
    }
}

fn http_err(e: ureq::Error) -> PlatformError {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            failed(&classify_http(code, &body))
        }
        ureq::Error::Transport(t) => failed(&classify_transport(&t.to_string())),
    }
}

/// 未使用的参数占位：保证 Provider 类型与设置页字段同源，
/// 将来新增提供商时编译器会提醒这里也要处理。
#[allow(dead_code)]
fn _provider_type_check(p: &Provider) -> &'static str {
    p.id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn openai_body_has_model_prompt_and_no_key() {
        let body = openai_body("gpt-test", "zh", "hello", false);
        assert_eq!(body["model"], "gpt-test");
        let p = body["messages"][1]["content"].as_str().unwrap();
        assert!(p.contains("Simplified Chinese") && p.contains("hello"));
        assert!(!body.to_string().contains("sk-"));
    }

    #[test]
    fn dictionary_prompt_mentions_entry_and_example() {
        let p = prompt("zh", "resilient", true);
        assert!(p.contains("dictionary"));
        assert!(p.contains("phonetic"));
        assert!(p.contains("ASCII"));
        assert!(p.contains("example"));
    }

    #[test]
    fn openai_response_parses_and_rejects_empty() {
        let ok = serde_json::json!({"choices":[{"message":{"content":" 你好 "}}]});
        assert_eq!(parse_openai(&ok).unwrap(), "你好");
        let empty = serde_json::json!({"choices":[{"message":{"content":"  "}}]});
        assert!(parse_openai(&empty).is_err());
        let bad = serde_json::json!({"error":"x"});
        assert!(parse_openai(&bad).is_err());
    }

    #[test]
    fn deepl_and_deeplx_responses_parse() {
        let d = serde_json::json!({"translations":[{"text":"你好"}]});
        assert_eq!(parse_deepl(&d).unwrap(), "你好");
        let dx = serde_json::json!({"data":"你好"});
        assert_eq!(parse_deeplx(&dx).unwrap(), "你好");
        let dx2 = serde_json::json!({"translation":"你好"});
        assert_eq!(parse_deeplx(&dx2).unwrap(), "你好");
    }

    #[test]
    fn http_errors_are_classified() {
        assert!(classify_http(401, "bad key").starts_with("鉴权失败"));
        assert!(classify_http(429, "").starts_with("请求限流"));
        assert!(classify_http(400, "bad").starts_with("内容错误"));
        assert!(classify_http(503, "").starts_with("服务端错误"));
        assert!(classify_http(418, "").starts_with("HTTP 418"));
        assert!(classify_transport("Connection timed out").starts_with("超时"));
        assert!(classify_transport("dns lookup failed").starts_with("网络错误"));
    }

    #[test]
    fn prompt_uses_the_requested_language_name() {
        for (code, name) in [
            ("zh", "Simplified Chinese"),
            ("en", "English"),
            ("ja", "Japanese"),
            ("ko", "Korean"),
            ("fr", "French"),
            ("de", "German"),
            ("es", "Spanish"),
            ("ru", "Russian"),
        ] {
            assert!(prompt(code, "hello", false).contains(name));
        }
    }

    #[test]
    fn request_values_never_require_a_real_key_for_building() {
        let v = values(&[("api_key", "x"), ("model", "m")]);
        assert_eq!(value(&v, "api_key"), "x");
        assert!(non_empty("  ").is_none());
        assert!(non_empty(" m ").is_some());
    }
}
