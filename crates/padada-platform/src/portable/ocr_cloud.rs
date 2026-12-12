//! 云端 OCR：OpenAI 兼容视觉模型与 Ollama。
//!
//! 请求体/响应解析拆纯函数；图片先限最长边并用 JPEG 压缩，避免超大请求。
//! 错误按鉴权/限流/内容/服务端/网络/超时分类；密钥与图片内容不写日志。

use std::time::Duration;

use base64::Engine;
use image::RgbaImage;

use crate::api::PlatformError;

pub struct CloudOcrRequest {
    /// openai-compatible / ollama
    pub provider: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    /// 最长边；0 = 不缩放。
    pub max_side: u32,
    pub jpeg_quality: u8,
}

pub fn recognize(req: &CloudOcrRequest, img: &RgbaImage) -> Result<String, PlatformError> {
    let base = req.base_url.trim();
    if base.is_empty() {
        return Err(failed("缺少接口地址"));
    }
    let (b64, data_url) = prepare_image(img, req.max_side, req.jpeg_quality)?;
    match req.provider.as_str() {
        "openai-compatible" => openai(req, base, &data_url),
        "ollama" => ollama(req, base, &b64),
        _ => Err(PlatformError::Unsupported(crate::api::Capability::Ocr)),
    }
}

fn prepare_image(
    img: &RgbaImage,
    max_side: u32,
    jpeg_quality: u8,
) -> Result<(String, String), PlatformError> {
    let (w, h) = img.dimensions();
    let longest = w.max(h);
    let image = if max_side > 0 && longest > max_side {
        let scale = max_side as f32 / longest as f32;
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image::imageops::resize(img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let bytes = padada_core::encode::jpeg_bytes(&image, jpeg_quality)
        .map_err(|e| failed(&format!("图片编码失败：{e}")))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok((b64.clone(), format!("data:image/jpeg;base64,{b64}")))
}

fn openai(req: &CloudOcrRequest, base: &str, data_url: &str) -> Result<String, PlatformError> {
    if req.api_key.trim().is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    if req.model.trim().is_empty() {
        return Err(failed("内容错误：缺少模型"));
    }
    let url = endpoint(base, "/chat/completions");
    let body = openai_body(req.model.trim(), data_url);
    let resp = agent()
        .post(&url)
        .set("Authorization", &format!("Bearer {}", req.api_key.trim()))
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_openai(&json)
}

fn ollama(req: &CloudOcrRequest, base: &str, b64: &str) -> Result<String, PlatformError> {
    if req.model.trim().is_empty() {
        return Err(failed("内容错误：缺少模型"));
    }
    let url = endpoint(base, "/api/generate");
    let body = ollama_body(req.model.trim(), b64);
    let resp = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_ollama(&json)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
}

/// 拼接 endpoint：base 可带也可不带 API 路径；不重复添加。
fn endpoint(base: &str, suffix: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.ends_with(suffix) {
        base.to_owned()
    } else {
        format!("{base}{suffix}")
    }
}

const PROMPT: &str =
    "Extract all text from the image. Return only the text, preserving line breaks.";

fn openai_body(model: &str, data_url: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "temperature": 0.0,
        "messages": [{
            "role": "user",
            "content": [
                { "type": "text", "text": PROMPT },
                { "type": "image_url", "image_url": { "url": data_url } },
            ],
        }],
    })
}

fn ollama_body(model: &str, b64: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "prompt": PROMPT,
        "images": [b64],
        "stream": false,
    })
}

fn parse_openai(json: &serde_json::Value) -> Result<String, PlatformError> {
    let content = &json["choices"][0]["message"]["content"];
    let text = content
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            content.as_array().and_then(|parts| {
                parts
                    .iter()
                    .find_map(|p| p["text"].as_str().map(str::to_owned))
            })
        })
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    text.ok_or_else(|| failed("内容错误：响应里没有识别结果"))
}

fn parse_ollama(json: &serde_json::Value) -> Result<String, PlatformError> {
    json["response"]
        .as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("内容错误：响应里没有识别结果"))
}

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

fn failed(msg: &str) -> PlatformError {
    PlatformError::Failed(anyhow::Error::msg(msg.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_body_has_text_and_data_image() {
        let body = openai_body("gpt-4o-mini", "data:image/jpeg;base64,AA==");
        assert_eq!(body["model"], "gpt-4o-mini");
        assert_eq!(body["messages"][0]["content"][0]["type"], "text");
        assert_eq!(
            body["messages"][0]["content"][1]["image_url"]["url"],
            "data:image/jpeg;base64,AA=="
        );
    }

    #[test]
    fn ollama_body_has_images_and_no_stream() {
        let body = ollama_body("llava", "AA==");
        assert_eq!(body["model"], "llava");
        assert_eq!(body["images"][0], "AA==");
        assert_eq!(body["stream"], false);
    }

    #[test]
    fn openai_and_ollama_responses_parse() {
        let o = serde_json::json!({"choices":[{"message":{"content":" hello "}}]});
        assert_eq!(parse_openai(&o).unwrap(), "hello");
        let arr = serde_json::json!({"choices":[{"message":{"content":[{"type":"text","text":"hi"}]}}]});
        assert_eq!(parse_openai(&arr).unwrap(), "hi");
        let l = serde_json::json!({"response":" 你好\n"});
        assert_eq!(parse_ollama(&l).unwrap(), "你好");
        assert!(parse_ollama(&serde_json::json!({})).is_err());
    }

    #[test]
    fn endpoints_are_joined_without_duplication() {
        assert_eq!(
            endpoint("https://api.openai.com/v1", "/chat/completions"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint("http://127.0.0.1:11434/", "/api/generate"),
            "http://127.0.0.1:11434/api/generate"
        );
    }

    #[test]
    fn errors_are_classified() {
        assert!(classify_http(401, "x").starts_with("鉴权失败"));
        assert!(classify_http(429, "").starts_with("请求限流"));
        assert!(classify_http(400, "").starts_with("内容错误"));
        assert!(classify_http(503, "").starts_with("服务端错误"));
        assert!(classify_transport("timed out").starts_with("超时"));
        assert!(classify_transport("dns").starts_with("网络错误"));
    }
}
