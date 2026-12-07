//! 图床上传的可移植实现。
//!
//! 目前接通「自定义 HTTP 图床」：multipart/form-data + 可选请求头 + 可选 JSON URL 路径。
//! 其余对象存储需要各自的签名算法，未实现时返回 Unsupported，由 UI 提示。

use std::collections::BTreeMap;

use crate::api::{Capability, PlatformError, UploadBackend, UploadRequest};

pub struct PortableUpload;

impl UploadBackend for PortableUpload {
    fn upload(&self, req: &UploadRequest) -> Result<String, PlatformError> {
        match req.provider.as_str() {
            "custom-http" => custom_http(req),
            _ => Err(PlatformError::Unsupported(Capability::Upload)),
        }
    }
}

fn custom_http(req: &UploadRequest) -> Result<String, PlatformError> {
    let endpoint = value(&req.values, "endpoint");
    if endpoint.trim().is_empty() {
        return Err(failed("缺少上传接口"));
    }
    let field = non_empty(value(&req.values, "fileField")).unwrap_or("file");
    let boundary = format!("----Padada{}", unique_suffix());
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{field}\"; filename=\"{}\"\r\n",
            req.file_name
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", req.content_type).as_bytes());
    body.extend_from_slice(&req.bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let mut call = ureq::post(endpoint).set(
        "Content-Type",
        &format!("multipart/form-data; boundary={boundary}"),
    );
    for (k, v) in parse_headers(value(&req.values, "headers")) {
        call = call.set(&k, &v);
    }
    let resp = call.send_bytes(&body).map_err(http_err)?;
    let text = resp
        .into_string()
        .map_err(|e| failed(&format!("读取上传响应失败：{e}")))?;

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
        if let Some(path) = non_empty(value(&req.values, "urlPath")) {
            if let Some(url) = json_path(&json, path).and_then(|v| v.as_str()) {
                return Ok(url.to_owned());
            }
        }
        for path in ["url", "data.url", "data.link", "link", "data"] {
            if let Some(url) = json_path(&json, path).and_then(|v| v.as_str()) {
                if url.starts_with("http") {
                    return Ok(url.to_owned());
                }
            }
        }
    }
    let trimmed = text.trim();
    if trimmed.starts_with("http") {
        return Ok(trimmed.to_owned());
    }
    Err(failed(&format!(
        "响应里没有找到 URL：{}",
        trimmed.chars().take(200).collect::<String>()
    )))
}

fn parse_headers(raw: &str) -> Vec<(String, String)> {
    raw.lines()
        .filter_map(|line| {
            let (k, v) = line.split_once(':')?;
            let k = k.trim();
            let v = v.trim();
            if k.is_empty() || v.is_empty() {
                None
            } else {
                Some((k.to_owned(), v.to_owned()))
            }
        })
        .collect()
}

fn json_path<'a>(v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut cur = v;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

fn value<'a>(map: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    map.get(key).map(String::as_str).unwrap_or("")
}

fn non_empty(s: &str) -> Option<&str> {
    let s = s.trim();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn unique_suffix() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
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
