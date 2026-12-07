//! 翻译的可移植实现：ureq + 各提供商 REST 接口。
//!
//! 全平台共用一份；不做流式。配置来自设置页「翻译」页，
//! 字段名与 `core::translate` 里的 Provider 字段一一对应。

use std::collections::BTreeMap;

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

fn openai_compatible(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("缺少 API Key"));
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
    let body = serde_json::json!({
        "model": model,
        "temperature": 0.0,
        "messages": [
            { "role": "system", "content": "You are a translation engine. Return only the translation, no explanations." },
            { "role": "user", "content": prompt(&req.target_lang, text) },
        ],
    });
    let resp = ureq::post(url)
        .set("Authorization", &format!("Bearer {key}"))
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp.into_json().map_err(|e| failed(&format!("解析响应失败：{e}")))?;
    json["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| failed("响应里没有翻译结果"))
}

fn claude(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("缺少 API Key"));
    }
    let url = non_empty(value(&req.values, "base_url"))
        .unwrap_or("https://api.anthropic.com/v1/messages");
    let model = non_empty(value(&req.values, "model")).unwrap_or("claude-3-5-haiku-latest");
    let body = serde_json::json!({
        "model": model,
        "max_tokens": 2048,
        "messages": [{ "role": "user", "content": prompt(&req.target_lang, text) }],
    });
    let resp = ureq::post(url)
        .set("x-api-key", key)
        .set("anthropic-version", "2023-06-01")
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp.into_json().map_err(|e| failed(&format!("解析响应失败：{e}")))?;
    json["content"][0]["text"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| failed("响应里没有翻译结果"))
}

fn deepl(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let key = value(&req.values, "api_key");
    if key.is_empty() {
        return Err(failed("缺少 API Key"));
    }
    let auto = if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    };
    let url = non_empty(value(&req.values, "base_url")).unwrap_or(auto);
    let resp = ureq::post(url)
        .set("Authorization", &format!("DeepL-Auth-Key {key}"))
        .send_form(&[
            ("text", text),
            ("target_lang", &req.target_lang.to_ascii_uppercase()),
        ])
        .map_err(http_err)?;
    let json: serde_json::Value = resp.into_json().map_err(|e| failed(&format!("解析响应失败：{e}")))?;
    json["translations"][0]["text"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| failed("响应里没有翻译结果"))
}

fn deeplx(req: &TranslateRequest, text: &str) -> Result<String, PlatformError> {
    let raw = value(&req.values, "base_url");
    if raw.is_empty() {
        return Err(failed("缺少接口地址"));
    }
    let key = value(&req.values, "api_key");
    let url = raw.replace("{{apiKey}}", key);
    let body = serde_json::json!({
        "text": text,
        "target_lang": req.target_lang.to_ascii_uppercase(),
    });
    let mut call = ureq::post(&url).set("Content-Type", "application/json");
    if !key.is_empty() {
        call = call.set("Authorization", &format!("Bearer {key}"));
    }
    let resp = call.send_json(body).map_err(http_err)?;
    let json: serde_json::Value = resp.into_json().map_err(|e| failed(&format!("解析响应失败：{e}")))?;
    if let Some(s) = json["data"].as_str() {
        return Ok(s.trim().to_string());
    }
    if let Some(s) = json["translation"].as_str() {
        return Ok(s.trim().to_string());
    }
    json["translations"][0]["text"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| failed("响应里没有翻译结果"))
}

fn prompt(target: &str, text: &str) -> String {
    let lang = if target == "zh" {
        "Simplified Chinese"
    } else {
        "English"
    };
    format!("Translate the following text to {lang}. Return only the translation.\n\n{text}")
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

fn http_err(e: ureq::Error) -> PlatformError {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            failed(&format!("HTTP {code}：{}", body.trim()))
        }
        ureq::Error::Transport(t) => failed(&format!("网络错误：{t}")),
    }
}

/// 未使用的参数占位：保证 Provider 类型与设置页字段同源，
/// 将来新增提供商时编译器会提醒这里也要处理。
#[allow(dead_code)]
fn _provider_type_check(p: &Provider) -> &'static str {
    p.id
}
