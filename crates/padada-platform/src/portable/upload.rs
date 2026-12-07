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
            "amazon-s3" | "cloudflare-r2" => s3_compatible(req),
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


/// S3 / Cloudflare R2 共用的 SigV4 PUT。
fn s3_compatible(req: &UploadRequest) -> Result<String, PlatformError> {
    let access = value(&req.values, "accessKeyId");
    let secret = value(&req.values, "secretAccessKey");
    let bucket = value(&req.values, "bucket");
    let region = value(&req.values, "region");
    if access.is_empty() || secret.is_empty() || bucket.is_empty() {
        return Err(failed("缺少 Access Key / Secret / 存储桶"));
    }
    let is_r2 = req.provider == "cloudflare-r2";
    let base = if is_r2 {
        let account = value(&req.values, "accountId");
        if account.is_empty() {
            return Err(failed("缺少账户 ID"));
        }
        format!("https://{account}.r2.cloudflarestorage.com")
    } else {
        let region = if region.is_empty() { "us-east-1" } else { region };
        non_empty(value(&req.values, "endpoint"))
            .map(normalize_scheme)
            .unwrap_or_else(|| format!("https://s3.{region}.amazonaws.com"))
    };
    let (scheme, host, base_path) = split_endpoint(&base)?;
    let region = if region.is_empty() { "auto" } else { region };

    let file_name = uri_encode(&req.file_name, false);
    let dir = value(&req.values, "path").trim_matches('/');
    let key = if dir.is_empty() {
        file_name
    } else {
        format!("{}/{file_name}", uri_encode(dir, false))
    };
    let canonical_uri = format!(
        "{}/{}/{}",
        base_path.trim_end_matches('/'),
        uri_encode(bucket, false),
        key
    );
    let url = format!("{scheme}://{host}{canonical_uri}");

    let payload_hash = sha256_hex(&req.bytes);
    let (amz_date, date) = utc_stamp();
    let content_type = "image/png";
    let canonical_headers = format!(
        "content-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let scope = format!("{date}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let k_date = hmac_sha256(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={access}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    let resp = ureq::put(&url)
        .set("Content-Type", content_type)
        .set("x-amz-content-sha256", &payload_hash)
        .set("x-amz-date", &amz_date)
        .set("Authorization", &authorization)
        .send_bytes(&req.bytes)
        .map_err(http_err)?;
    let _ = resp.into_string();

    if let Some(custom) = non_empty(value(&req.values, "customUrl")) {
        return Ok(format!("{}/{key}", custom.trim_end_matches('/')));
    }
    if is_r2 {
        Ok(format!("{base}/{bucket}/{key}"))
    } else {
        Ok(format!("https://{bucket}.s3.{region}.amazonaws.com/{key}"))
    }
}

fn normalize_scheme(s: &str) -> String {
    let s = s.trim().trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_owned()
    } else {
        format!("https://{s}")
    }
}

/// 拆出 scheme / host（含端口）/ 基础路径。
fn split_endpoint(url: &str) -> Result<(String, String, String), PlatformError> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| failed("接口地址缺少 https://"))?;
    let (host, path) = match rest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (rest, String::new()),
    };
    if host.is_empty() {
        return Err(failed("接口地址缺少域名"));
    }
    Ok((scheme.to_owned(), host.to_owned(), path))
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

/// 返回 YYYYMMDDTHHMMSSZ 与 YYYYMMDD。
fn utc_stamp() -> (String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    let date = format!("{y:04}{m:02}{d:02}");
    let stamp = format!(
        "{date}T{:02}{:02}{:02}Z",
        sod / 3600,
        (sod / 60) % 60,
        sod % 60
    );
    (stamp, date)
}

/// Howard Hinnant 的 civil_from_days。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn uri_encode(s: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b'/' && !encode_slash {
            out.push('/');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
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
