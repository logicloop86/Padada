//! 图床上传的可移植实现。
//!
//! 目前接通「自定义 HTTP 图床」：multipart/form-data + 可选请求头 + 可选 JSON URL 路径。
//! 其余对象存储需要各自的签名算法，未实现时返回 Unsupported，由 UI 提示。

use std::collections::BTreeMap;
use std::time::Duration;

use crate::api::{Capability, PlatformError, UploadBackend, UploadRequest};

pub struct PortableUpload;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
}

impl UploadBackend for PortableUpload {
    fn upload(&self, req: &UploadRequest) -> Result<String, PlatformError> {
        match req.provider.as_str() {
            "custom-http" => custom_http(req),
            "amazon-s3" | "cloudflare-r2" => s3_compatible(req),
            "qiniu-kodo" => qiniu(req),
            "aliyun-oss" => aliyun_oss(req),
            "tencent-cos" => tencent_cos(req),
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

    let mut call = agent().post(endpoint).set(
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
    let canonical_uri = s3_canonical_uri(&base_path, bucket, &key);
    let url = format!("{scheme}://{host}{canonical_uri}");

    let payload_hash = sha256_hex(&req.bytes);
    let (amz_date, date) = utc_stamp();
    let content_type = &req.content_type;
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

    let resp = agent().put(&url)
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

/// S3 path-style canonical URI：无 endpoint 路径时是 `/{bucket}/{key}`，
/// 有路径时保留前缀；绝不产生连续双斜杠。
fn s3_canonical_uri(base_path: &str, bucket: &str, key: &str) -> String {
    let prefix = base_path.trim_end_matches('/');
    let bucket = uri_encode(bucket, false);
    if prefix.is_empty() {
        format!("/{bucket}/{key}")
    } else {
        format!("{prefix}/{bucket}/{key}")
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


fn object_key(req: &UploadRequest) -> String {
    let dir = value(&req.values, "path").trim_matches('/');
    if dir.is_empty() {
        req.file_name.clone()
    } else {
        format!("{dir}/{}", req.file_name)
    }
}

// ---------------- 七牛云 Kodo ----------------

fn qiniu(req: &UploadRequest) -> Result<String, PlatformError> {
    let ak = value(&req.values, "accessKey");
    let sk = value(&req.values, "secretKey");
    let bucket = value(&req.values, "bucket");
    let domain = value(&req.values, "domain");
    if ak.is_empty() || sk.is_empty() || bucket.is_empty() || domain.is_empty() {
        return Err(failed("缺少 AccessKey / SecretKey / 存储空间 / 外链域名"));
    }
    let key = object_key(req);
    let token = qiniu_token(ak, sk, bucket, &key);
    let host = match value(&req.values, "region") {
        "z1" => "upload-z1.qiniup.com",
        "z2" => "upload-z2.qiniup.com",
        "na0" => "upload-na0.qiniup.com",
        "as0" => "upload-as0.qiniup.com",
        "cn-east-2" => "upload-cn-east-2.qiniup.com",
        _ => "upload.qiniup.com",
    };
    let boundary = format!("----Padada{}", unique_suffix());
    let mut body = Vec::new();
    multipart_text(&mut body, &boundary, "token", &token);
    multipart_text(&mut body, &boundary, "key", &key);
    multipart_file(&mut body, &boundary, "file", &req.file_name, &req.content_type, &req.bytes);
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    let resp = agent().post(&format!("https://{host}/"))
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send_bytes(&body)
        .map_err(http_err)?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| failed(&format!("解析七牛响应失败：{e}")))?;
    let returned_key = json["key"].as_str().unwrap_or(&key);
    let base = if domain.starts_with("http") {
        domain.trim_end_matches('/').to_owned()
    } else {
        format!("https://{}", domain.trim_end_matches('/'))
    };
    Ok(format!("{base}/{returned_key}"))
}

fn qiniu_token(ak: &str, sk: &str, bucket: &str, key: &str) -> String {
    let scope = format!("{bucket}:{key}");
    format!("{ak}:{}", b64_url_nopad(&hmac_sha1(sk.as_bytes(), scope.as_bytes())))
}

fn multipart_text(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(value.as_bytes());
    body.extend_from_slice(b"\r\n");
}

fn multipart_file(
    body: &mut Vec<u8>,
    boundary: &str,
    name: &str,
    file_name: &str,
    content_type: &str,
    bytes: &[u8],
) {
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{name}\"; filename=\"{file_name}\"\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n");
}

// ---------------- 阿里云 OSS ----------------

fn aliyun_oss(req: &UploadRequest) -> Result<String, PlatformError> {
    let ak = value(&req.values, "accessKeyId");
    let sk = value(&req.values, "accessKeySecret");
    let bucket = value(&req.values, "bucket");
    let region = value(&req.values, "endpointRegion");
    if ak.is_empty() || sk.is_empty() || bucket.is_empty() || region.is_empty() {
        return Err(failed("缺少 AccessKey / Secret / 存储桶 / Endpoint 地域"));
    }
    let key = object_key(req);
    let host = format!("{bucket}.{region}.aliyuncs.com");
    let encoded = uri_encode(&key, false);
    let date = http_date();
    let signature = aliyun_oss_signature(sk, &req.content_type, &date, bucket, &key);
    let url = format!("https://{host}/{encoded}");
    let resp = agent().put(&url)
        .set("Date", &date)
        .set("Content-Type", &req.content_type)
        .set("Authorization", &format!("OSS {ak}:{signature}"))
        .send_bytes(&req.bytes)
        .map_err(http_err)?;
    let _ = resp.into_string();
    Ok(public_url(req, &format!("https://{host}/{encoded}"), &key))
}

fn aliyun_oss_signature(
    secret: &str,
    content_type: &str,
    date: &str,
    bucket: &str,
    key: &str,
) -> String {
    let string_to_sign = format!("PUT

{content_type}
{date}
/{bucket}/{key}");
    b64_std(&hmac_sha1(secret.as_bytes(), string_to_sign.as_bytes()))
}

// ---------------- 腾讯云 COS ----------------

fn tencent_cos(req: &UploadRequest) -> Result<String, PlatformError> {
    let secret_id = value(&req.values, "secretId");
    let secret_key = value(&req.values, "secretKey");
    let bucket = value(&req.values, "bucket");
    let region = value(&req.values, "region");
    if secret_id.is_empty() || secret_key.is_empty() || bucket.is_empty() || region.is_empty() {
        return Err(failed("缺少 SecretId / SecretKey / 存储桶 / 地域"));
    }
    let key = object_key(req);
    let host = format!("{bucket}.cos.{region}.myqcloud.com");
    let encoded = uri_encode(&key, false);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let sign_time = format!("{now};{}", now + 3600);
    let http_string = format!("put\n/{key}\n\nhost={host}\n");
    let string_to_sign = format!(
        "sha1\n{sign_time}\n{}\n",
        sha1_hex(http_string.as_bytes())
    );
    let signature = hex(&hmac_sha1(secret_key.as_bytes(), string_to_sign.as_bytes()));
    let authorization = tencent_cos_authorization(secret_id, &sign_time, &signature);
    let url = format!("https://{host}/{encoded}");
    let resp = agent().put(&url)
        .set("Authorization", &authorization)
        .send_bytes(&req.bytes)
        .map_err(http_err)?;
    let _ = resp.into_string();
    Ok(public_url(req, &format!("https://{host}/{encoded}"), &key))
}

fn tencent_cos_authorization(secret_id: &str, sign_time: &str, signature: &str) -> String {
    format!(
        "q-sign-algorithm=sha1&q-ak={secret_id}&q-sign-time={sign_time}&q-key-time={sign_time}&q-header-list=host&q-url-param-list=&q-signature={signature}"
    )
}

fn public_url(req: &UploadRequest, fallback: &str, key: &str) -> String {
    if let Some(custom) = non_empty(value(&req.values, "customUrl")) {
        format!("{}/{key}", custom.trim_end_matches('/'))
    } else {
        fallback.to_owned()
    }
}

// ---------------- 签名与时间工具 ----------------

fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    use sha1::Sha1;
    let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn sha1_hex(data: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(data);
    hex(&hasher.finalize())
}

fn b64_std(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn b64_url_nopad(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn http_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    http_date_at(secs)
}

fn http_date_at(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    let weekday = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        [(days + 4).rem_euclid(7) as usize];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][(m - 1) as usize];
    format!(
        "{weekday}, {d:02} {month} {y:04} {:02}:{:02}:{:02} GMT",
        sod / 3600,
        (sod / 60) % 60,
        sod % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha1_matches_known_vector() {
        let sig = hmac_sha1(b"key", b"The quick brown fox jumps over the lazy dog");
        assert_eq!(hex(&sig), "de7c9b85b8b78aa6bc8a7a36f70a90701c9db4d9");
    }

    #[test]
    fn qiniu_token_matches_reference() {
        assert_eq!(
            qiniu_token("ak", "sk", "b", "k.png"),
            "ak:TnTWp6BI48mWjcv2DoT9rSZb-TU"
        );
    }

    #[test]
    fn base64_url_is_unpadded() {
        assert_eq!(b64_url_nopad(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn http_date_formats_fixed_instant() {
        // 2026-12-07T11:53:43Z
        assert_eq!(
            http_date_at(1_796_644_423),
            "Mon, 07 Dec 2026 11:53:43 GMT"
        );
    }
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
        400 | 412 | 422 => format!("请求内容无效（HTTP {status}）{suffix}"),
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

#[cfg(test)]
mod upload_signing_tests {
    use super::*;

    #[test]
    fn hmac_sha256_matches_rfc4231_vector() {
        let key = vec![0x0bu8; 20];
        assert_eq!(
            hex(&hmac_sha256(&key, b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn s3_canonical_uri_has_single_slash_without_prefix() {
        let canonical = s3_canonical_uri("", "demo-bucket", "shots/a.png");
        assert_eq!(canonical, "/demo-bucket/shots/a.png");
        assert!(!canonical.contains("//"));
        let with_prefix = s3_canonical_uri("/prefix/", "demo-bucket", "shots/a.png");
        assert_eq!(with_prefix, "/prefix/demo-bucket/shots/a.png");
        assert!(!with_prefix.contains("//"));
    }

    #[test]
    fn upload_errors_are_classified_and_short() {
        assert!(classify_http(401, "denied").starts_with("鉴权失败"));
        assert!(classify_http(429, "").starts_with("请求限流"));
        assert!(classify_http(400, "bad").starts_with("请求内容无效"));
        assert!(classify_http(503, "").starts_with("服务端错误"));
        assert!(classify_transport("Connection timed out").starts_with("超时"));
        assert!(classify_transport("dns failed").starts_with("网络错误"));
    }

    #[test]
    fn aliyun_oss_signature_matches_fixed_vector() {
        let date = "Mon, 07 Dec 2026 11:53:43 GMT";
        assert_eq!(
            aliyun_oss_signature("secret", "image/png", date, "bucket", "a.png"),
            "CQLishGRgP8SkCLryM45JgFrlgc="
        );
    }

    #[test]
    fn tencent_cos_signature_and_authorization_match_fixed_vector() {
        let sign_time = "1796644423;1796648023";
        let host = "bucket.cos.ap-shanghai.myqcloud.com";
        let key = "a.png";
        let http_string = format!("put
/{key}

host={host}
");
        let string_to_sign = format!(
            "sha1
{sign_time}
{}
",
            sha1_hex(http_string.as_bytes())
        );
        let signature = hex(&hmac_sha1(b"secretKey", string_to_sign.as_bytes()));
        assert_eq!(signature, "e1db8f63763e77f9095f6b43fae0425a80315c30");
        let auth = tencent_cos_authorization("secretId", sign_time, &signature);
        assert!(auth.contains("q-signature=e1db8f63763e77f9095f6b43fae0425a80315c30"));
        assert!(auth.contains("q-ak=secretId"));
    }

    #[test]
    fn object_key_joins_path_and_file() {
        let req = UploadRequest {
            provider: "custom-http".into(),
            file_name: "a.png".into(),
            content_type: "image/png".into(),
            bytes: vec![],
            values: BTreeMap::from([("path".to_owned(), "shots/2026".to_owned())]),
        };
        assert_eq!(object_key(&req), "shots/2026/a.png");
    }
}
