//! 云端 OCR：OpenAI 兼容视觉模型与 Ollama。
//!
//! 请求体/响应解析拆纯函数；图片先限最长边并用 JPEG 压缩，避免超大请求。
//! 错误按鉴权/限流/内容/服务端/网络/超时分类；密钥与图片内容不写日志。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use image::RgbaImage;

use crate::api::PlatformError;

pub struct CloudOcrRequest {
    /// openai-compatible / ollama / baidu / tencent / google-vision / azure-vision / ocr-space
    pub provider: String,
    pub base_url: String,
    pub api_key: String,
    pub api_secret: String,
    pub region: String,
    pub model: String,
    /// 最长边；0 = 不缩放。
    pub max_side: u32,
    pub jpeg_quality: u8,
    /// 用户取消标志（目前 Azure 轮询会检查）。
    pub cancel: Option<Arc<AtomicBool>>,
}

pub fn recognize(req: &CloudOcrRequest, img: &RgbaImage) -> Result<String, PlatformError> {
    let base = req.base_url.trim();
    if base.is_empty() {
        return Err(failed("缺少接口地址"));
    }
    let (b64, data_url, bytes) = prepare_image(img, req.max_side, req.jpeg_quality)?;
    match req.provider.as_str() {
        "baidu" => baidu(req, base, &b64),
        "tencent" => tencent(req, base, &b64),
        "google-vision" => google(req, base, &b64),
        "azure-vision" => azure(req, base, &bytes),
        "ocr-space" => ocr_space(req, base, &data_url),
        "openai-compatible" => openai(req, base, &data_url),
        "ollama" => ollama(req, base, &b64),
        _ => Err(PlatformError::Unsupported(crate::api::Capability::Ocr)),
    }
}

fn prepare_image(
    img: &RgbaImage,
    max_side: u32,
    jpeg_quality: u8,
) -> Result<(String, String, Vec<u8>), PlatformError> {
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
    Ok((b64.clone(), format!("data:image/jpeg;base64,{b64}"), bytes))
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

// ---------------- 百度 OCR ----------------

struct CachedToken {
    key: String,
    secret: String,
    token: String,
    expires: Instant,
}

static BAIDU_TOKEN: OnceLock<Mutex<Option<CachedToken>>> = OnceLock::new();

fn cache_fresh(expires: Instant, now: Instant) -> bool {
    expires > now
}

fn baidu_token(req: &CloudOcrRequest, base: &str) -> Result<String, PlatformError> {
    let key = req.api_key.trim();
    let secret = req.api_secret.trim();
    if key.is_empty() || secret.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key / Secret Key"));
    }
    let cache = BAIDU_TOKEN.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cache.lock() {
        if let Some(c) = guard.as_ref() {
            if c.key == key && c.secret == secret && cache_fresh(c.expires, Instant::now()) {
                return Ok(c.token.clone());
            }
        }
        *guard = None;
    }
    let url = format!("{}/oauth/2.0/token", base.trim_end_matches('/'));
    let resp = agent()
        .post(&url)
        .send_form(&[
            ("grant_type", "client_credentials"),
            ("client_id", key),
            ("client_secret", secret),
        ])
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析 token 失败：{e}")))?;
    let token = json["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("鉴权失败：百度未返回 access_token"))?
        .to_owned();
    let ttl = json["expires_in"].as_u64().unwrap_or(30 * 24 * 3600);
    if let Ok(mut guard) = cache.lock() {
        *guard = Some(CachedToken {
            key: key.to_owned(),
            secret: secret.to_owned(),
            token: token.clone(),
            // 提前 60 秒过期，避免边界 401。
            expires: Instant::now() + Duration::from_secs(ttl.saturating_sub(60)),
        });
    }
    Ok(token)
}

fn baidu(req: &CloudOcrRequest, base: &str, b64: &str) -> Result<String, PlatformError> {
    let token = baidu_token(req, base)?;
    let url = format!(
        "{}/rest/2.0/ocr/v1/accurate_basic?access_token={token}",
        base.trim_end_matches('/')
    );
    let resp = agent()
        .post(&url)
        .send_form(&[("image", b64)])
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_baidu(&json)
}

fn parse_baidu(json: &serde_json::Value) -> Result<String, PlatformError> {
    if let Some(code) = json["error_code"].as_i64() {
        let kind = match code {
            110 | 111 => "鉴权失败",
            17 | 18 | 19 => "请求限流",
            500 | 501 => "服务端错误",
            _ => "内容错误",
        };
        return Err(failed(&format!(
            "{kind}（百度 OCR {code}）：{}",
            json["error_msg"].as_str().unwrap_or("")
        )));
    }
    let Some(rows) = json["words_result"].as_array() else {
        return Err(failed("内容错误：响应里没有识别结果"));
    };
    let text = rows
        .iter()
        .filter_map(|r| r["words"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        Err(failed("内容错误：响应里没有识别结果"))
    } else {
        Ok(text)
    }
}

// ---------------- 腾讯云 OCR ----------------

fn tencent(req: &CloudOcrRequest, base: &str, b64: &str) -> Result<String, PlatformError> {
    let id = req.api_key.trim();
    let key = req.api_secret.trim();
    if id.is_empty() || key.is_empty() {
        return Err(failed("鉴权失败：缺少 SecretId / SecretKey"));
    }
    let host = base
        .trim()
        .trim_end_matches('/')
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or(rest))
        .unwrap_or(base)
        .to_owned();
    let payload = serde_json::json!({ "ImageBase64": b64 }).to_string();
    let ts = unix_now();
    let region = req.region.trim();
    let (authorization, date) = tencent_tc3(id, key, &host, "ocr", "GeneralBasicOCR", &payload, ts);
    let url = format!("{}/", base.trim_end_matches('/'));
    let mut call = agent()
        .post(&url)
        .set("Content-Type", "application/json; charset=utf-8")
        .set("Host", &host)
        .set("X-TC-Action", "GeneralBasicOCR")
        .set("X-TC-Version", "2018-11-19")
        .set("X-TC-Timestamp", &ts.to_string())
        .set("Authorization", &authorization)
        .set("X-TC-Date", &date);
    if !region.is_empty() {
        call = call.set("X-TC-Region", region);
    }
    let resp = call.send_bytes(payload.as_bytes()).map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_tencent(&json)
}

fn parse_tencent(json: &serde_json::Value) -> Result<String, PlatformError> {
    if let Some(code) = json["Response"]["Error"]["Code"].as_str() {
        let low = code.to_ascii_lowercase();
        let kind = if low.contains("auth") || low.contains("unauthorized") {
            "鉴权失败"
        } else if low.contains("limit") || low.contains("qps") {
            "请求限流"
        } else if low.contains("internal") {
            "服务端错误"
        } else {
            "内容错误"
        };
        return Err(failed(&format!(
            "{kind}（腾讯 OCR {code}）：{}",
            json["Response"]["Error"]["Message"].as_str().unwrap_or("")
        )));
    }
    let Some(rows) = json["Response"]["TextDetections"].as_array() else {
        return Err(failed("内容错误：响应里没有识别结果"));
    };
    let text = rows
        .iter()
        .filter_map(|r| r["DetectedText"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        Err(failed("内容错误：响应里没有识别结果"))
    } else {
        Ok(text)
    }
}

fn tencent_tc3(
    secret_id: &str,
    secret_key: &str,
    host: &str,
    service: &str,
    action: &str,
    payload: &str,
    timestamp: u64,
) -> (String, String) {
    let date = utc_date(timestamp);
    let action_lower = action.to_ascii_lowercase();
    let payload_hash = sha256_hex(payload.as_bytes());
    let canonical_headers = format!(
        "content-type:application/json; charset=utf-8\nhost:{host}\nx-tc-action:{action_lower}\n"
    );
    let signed = "content-type;host;x-tc-action";
    let canonical_request =
        format!("POST\n/\n\n{canonical_headers}\n{signed}\n{payload_hash}");
    let scope = format!("{date}/{service}/tc3_request");
    let string_to_sign = format!(
        "TC3-HMAC-SHA256\n{timestamp}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let k_date = hmac_sha256(format!("TC3{secret_key}").as_bytes(), date.as_bytes());
    let k_service = hmac_sha256(&k_date, service.as_bytes());
    let k_signing = hmac_sha256(&k_service, b"tc3_request");
    let signature = hex(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));
    let auth = format!(
        "TC3-HMAC-SHA256 Credential={secret_id}/{scope}, SignedHeaders={signed}, Signature={signature}"
    );
    (auth, date)
}

// ---------------- Google Cloud Vision ----------------

fn google(req: &CloudOcrRequest, base: &str, b64: &str) -> Result<String, PlatformError> {
    let key = req.api_key.trim();
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let url = endpoint(base, "/v1/images:annotate");
    let body = google_body(b64);
    let resp = agent()
        .post(&url)
        .set("X-Goog-Api-Key", key)
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_google(&json)
}

fn google_body(b64: &str) -> serde_json::Value {
    serde_json::json!({
        "requests": [{
            "image": { "content": b64 },
            "features": [{ "type": "DOCUMENT_TEXT_DETECTION" }],
        }],
    })
}

fn parse_google(json: &serde_json::Value) -> Result<String, PlatformError> {
    if let Some(err) = json["error"]["message"].as_str() {
        let low = err.to_ascii_lowercase();
        let kind = if low.contains("api key") || low.contains("permission") {
            "鉴权失败"
        } else if low.contains("quota") || low.contains("rate") {
            "请求限流"
        } else {
            "内容错误"
        };
        return Err(failed(&format!("{kind}（Google Vision）：{err}")));
    }
    json["responses"][0]["fullTextAnnotation"]["text"]
        .as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| failed("内容错误：响应里没有识别结果"))
}

// ---------------- Azure AI Vision (Read) ----------------

fn azure(req: &CloudOcrRequest, base: &str, bytes: &[u8]) -> Result<String, PlatformError> {
    let key = req.api_key.trim();
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let url = format!(
        "{}/vision/v3.2/read/analyze",
        base.trim_end_matches('/')
    );
    let resp = agent_with_timeout(Duration::from_secs(30))
        .post(&url)
        .set("Ocp-Apim-Subscription-Key", key)
        .set("Content-Type", "application/octet-stream")
        .send_bytes(bytes)
        .map_err(http_err)?;
    let op = resp
        .header("Operation-Location")
        .ok_or_else(|| failed("内容错误：Azure 未返回 Operation-Location"))?
        .to_owned();
    loop {
        if req.cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(failed("已取消"));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(failed("超时：Azure OCR 未完成"));
        }
        let resp = agent_with_timeout(remaining.min(Duration::from_secs(5)))
            .get(&op)
            .set("Ocp-Apim-Subscription-Key", key)
            .call()
            .map_err(http_err)?;
        let json: serde_json::Value = resp
            .into_json()
            .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
        match json["status"].as_str().unwrap_or("") {
            "succeeded" => return parse_azure(&json),
            "failed" => {
                return Err(failed(&format!(
                    "Azure OCR 失败：{}",
                    json["analyzeResult"]["errors"][0]["message"]
                        .as_str()
                        .unwrap_or("unknown")
                )))
            }
            _ => std::thread::sleep(Duration::from_millis(300)),
        }
    }
}

fn parse_azure(json: &serde_json::Value) -> Result<String, PlatformError> {
    let Some(pages) = json["analyzeResult"]["readResults"].as_array() else {
        return Err(failed("内容错误：响应里没有识别结果"));
    };
    let text = pages
        .iter()
        .flat_map(|p| p["lines"].as_array().into_iter().flatten())
        .filter_map(|l| l["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if text.trim().is_empty() {
        Err(failed("内容错误：响应里没有识别结果"))
    } else {
        Ok(text)
    }
}

// ---------------- OCR.space ----------------

fn ocr_space(req: &CloudOcrRequest, base: &str, data_url: &str) -> Result<String, PlatformError> {
    let key = req.api_key.trim();
    if key.is_empty() {
        return Err(failed("鉴权失败：缺少 API Key"));
    }
    let url = endpoint(base, "/parse/image");
    let resp = agent()
        .post(&url)
        .send_form(&[
            ("apikey", key),
            ("base64Image", data_url),
            ("language", "auto"),
        ])
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("内容错误：解析响应失败：{e}")))?;
    parse_ocr_space(&json)
}

fn parse_ocr_space(json: &serde_json::Value) -> Result<String, PlatformError> {
    if json["IsErroredOnProcessing"].as_bool().unwrap_or(false) {
        let err = json["ErrorMessage"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .or_else(|| json["ErrorMessage"].as_str())
            .unwrap_or("unknown");
        let low = err.to_ascii_lowercase();
        let kind = if low.contains("api key") {
            "鉴权失败"
        } else if low.contains("limit") {
            "请求限流"
        } else {
            "内容错误"
        };
        return Err(failed(&format!("{kind}（OCR.space）：{err}")));
    }
    let text = json["ParsedResults"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| r["ParsedText"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    if text.trim().is_empty() {
        Err(failed("内容错误：响应里没有识别结果"))
    } else {
        Ok(text)
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn utc_date(secs: u64) -> String {
    let days = secs / 86_400;
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn agent() -> ureq::Agent {
    agent_with_timeout(Duration::from_secs(30))
}

fn agent_with_timeout(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(timeout).build()
}

/// ureq Transport 的 Display 会带完整 URL（含 access_token/key）；日志只保留
/// scheme/host/path，去掉查询串。
fn strip_query(s: &str) -> String {
    let Some(pos) = s.find('?') else {
        return s.to_owned();
    };
    let mut out = String::with_capacity(s.len());
    out.push_str(&s[..pos]);
    let mut skipping = true;
    for ch in s[pos + 1..].chars() {
        if skipping {
            if ch.is_whitespace() {
                skipping = false;
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
    }
    out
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
    let s = strip_query(s);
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
    fn baidu_and_tencent_responses_parse() {
        let b = serde_json::json!({"words_result":[{"words":"第一行"},{"words":"第二行"}]});
        assert_eq!(parse_baidu(&b).unwrap(), "第一行
第二行");
        assert!(parse_baidu(&serde_json::json!({"error_code":110})).is_err());
        let t = serde_json::json!({"Response":{"TextDetections":[{"DetectedText":"A"},{"DetectedText":"B"}]}});
        assert_eq!(parse_tencent(&t).unwrap(), "A
B");
        assert!(parse_tencent(&serde_json::json!({"Response":{"Error":{"Code":"AuthFailure"}}})).is_err());
    }

    #[test]
    fn google_azure_and_ocr_space_responses_parse() {
        let g = serde_json::json!({"responses":[{"fullTextAnnotation":{"text":" hello "}}]});
        assert_eq!(parse_google(&g).unwrap(), "hello");
        let a = serde_json::json!({"analyzeResult":{"readResults":[{"lines":[{"text":"one"},{"text":"two"}]}]}});
        assert_eq!(parse_azure(&a).unwrap(), "one
two");
        let o = serde_json::json!({"ParsedResults":[{"ParsedText":"ocr space"}],"IsErroredOnProcessing":false});
        assert_eq!(parse_ocr_space(&o).unwrap(), "ocr space");
        assert!(parse_ocr_space(&serde_json::json!({"IsErroredOnProcessing":true,"ErrorMessage":["bad"]})).is_err());
    }

    #[test]
    fn tencent_tc3_signature_matches_fixed_vector() {
        let payload = r#"{"ImageBase64":"AA=="}"#;
        let (auth, date) = tencent_tc3(
            "AKID",
            "SECRET",
            "ocr.tencentcloudapi.com",
            "ocr",
            "GeneralBasicOCR",
            payload,
            1_796_644_423,
        );
        assert_eq!(date, "20261207");
        assert!(auth.ends_with(
            "Signature=8e2327ba6af5a334845d473c38e6c27c0e4bc705d961ca807fff7e773a60de14"
        ));
    }

    #[test]
    fn baidu_token_cache_expiry_is_respected() {
        let now = Instant::now();
        assert!(cache_fresh(now + Duration::from_secs(10), now));
        assert!(!cache_fresh(now - Duration::from_secs(1), now));
    }

    #[test]
    fn transport_errors_strip_credentials_from_query() {
        let stripped = strip_query(
            "https://vision.googleapis.com/v1/images:annotate?key=SECRET: dns: failed",
        );
        assert!(!stripped.contains("SECRET"));
        assert!(stripped.contains("images:annotate"));
        let baidu = strip_query(
            "https://aip.baidubce.com/rest?access_token=TOKEN: connection failed",
        );
        assert!(!baidu.contains("TOKEN"));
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
