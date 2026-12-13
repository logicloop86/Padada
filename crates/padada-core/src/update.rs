//! 自动更新清单与版本比较（纯逻辑，不联网）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 清单里的单个平台资产。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAsset {
    pub urls: Vec<String>,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// 一份 latest.json。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub pub_date: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub signature: String,
    pub assets: BTreeMap<String, UpdateAsset>,
}

/// 发现的新版本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub asset: UpdateAsset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UpdateSource {
    #[default]
    Auto,
    Gitee,
    GitHub,
}

impl UpdateSource {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Gitee, Self::GitHub];

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gitee => "gitee",
            Self::GitHub => "github",
        }
    }

    pub fn label(self, lang: crate::Lang) -> &'static str {
        match self {
            Self::Auto => crate::i18n::tr(lang, "自动", "Auto"),
            Self::Gitee => "Gitee",
            Self::GitHub => "GitHub",
        }
    }
}

pub const WINDOWS_ASSET: &str = "windows-x64";
/// 更新清单签名公钥（ed25519 raw, base64）。私钥离线保存，不进入仓库/CI。
pub const UPDATE_PUBLIC_KEY: &str = "LDKoUSt9oDvKeHaEGAUfTfq9EOproZbUL/wi7Zi2VO0=";
pub const GITEE_FEED: &str =
    "https://gitee.com/myspace1111/padada/raw/master/updates/latest.json";
pub const GITHUB_FEED: &str =
    "https://raw.githubusercontent.com/logicloop86/Padada/master/updates/latest.json";

/// 按设置和界面语言给出 feed 顺序（内部启发式；UI 只显示「自动」，不写地区）。
pub fn feed_urls(source: UpdateSource, lang: crate::Lang) -> Vec<&'static str> {
    match source {
        UpdateSource::Gitee => vec![GITEE_FEED, GITHUB_FEED],
        UpdateSource::GitHub => vec![GITHUB_FEED, GITEE_FEED],
        UpdateSource::Auto => {
            if lang == crate::Lang::Zh {
                vec![GITEE_FEED, GITHUB_FEED]
            } else {
                vec![GITHUB_FEED, GITEE_FEED]
            }
        }
    }
}

/// 数字段比较，忽略 `v` 前缀与预发布后缀；开发版/非法版本视为最低。
pub fn version_key(v: &str) -> Vec<u64> {
    let core = v.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next().unwrap_or("");
    let mut out = Vec::new();
    for part in core.split('.') {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            break;
        }
        out.push(digits.parse().unwrap_or(0));
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    version_key(latest) > version_key(current)
}

pub fn parse_manifest(body: &str) -> Result<UpdateManifest, String> {
    let m: UpdateManifest = serde_json::from_str(body).map_err(|e| format!("清单格式错误：{e}"))?;
    if version_key(&m.version).is_empty() {
        return Err("清单 version 非法".into());
    }
    if m.assets.is_empty() {
        return Err("清单没有 assets".into());
    }
    for (key, a) in &m.assets {
        if a.sha256.len() != 64 || !a.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("{key} 的 sha256 非法"));
        }
        if a.urls.is_empty() {
            return Err(format!("{key} 没有下载地址"));
        }
        for u in &a.urls {
            if !u.starts_with("https://") {
                return Err(format!("{key} 的下载地址必须是 HTTPS"));
            }
            if u.len() > 2048 {
                return Err(format!("{key} 的下载地址过长"));
            }
        }
        if a.size > 100 * 1024 * 1024 {
            return Err(format!("{key} 的 size 超过 100MB"));
        }
    }
    Ok(m)
}

/// 从清单挑出当前平台资产；版本不比 current 新时返回 None。
pub fn available(manifest: &UpdateManifest, current: &str) -> Result<Option<UpdateInfo>, String> {
    if !is_newer(current, &manifest.version) {
        return Ok(None);
    }
    let asset = manifest
        .assets
        .get(WINDOWS_ASSET)
        .ok_or_else(|| "清单没有 windows-x64 资产".to_string())?
        .clone();
    Ok(Some(UpdateInfo {
        version: manifest.version.clone(),
        notes: manifest.notes.clone(),
        asset,
    }))
}

#[derive(Serialize)]
struct ManifestPayload<'a> {
    version: &'a str,
    pub_date: &'a str,
    notes: &'a str,
    assets: &'a std::collections::BTreeMap<String, UpdateAsset>,
}

/// 签名对象：去掉 signature 字段后的规范 JSON（结构体字段顺序）。
pub fn canonical_manifest_bytes(m: &UpdateManifest) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&ManifestPayload {
        version: &m.version,
        pub_date: &m.pub_date,
        notes: &m.notes,
        assets: &m.assets,
    })
    .map_err(|e| e.to_string())
}

/// 校验清单的 ed25519 签名；失败时不解析/不提供继续安装。
pub fn verify_manifest(m: &UpdateManifest, public_key_b64: &str) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    if m.signature.is_empty() {
        return Err("更新清单缺少签名".into());
    }
    let key = STANDARD
        .decode(public_key_b64)
        .map_err(|_| "内置公钥损坏".to_string())?;
    let key: [u8; 32] = key
        .try_into()
        .map_err(|_| "内置公钥长度错误".to_string())?;
    let vk = VerifyingKey::from_bytes(&key).map_err(|_| "内置公钥非法".to_string())?;
    let sig = STANDARD
        .decode(&m.signature)
        .map_err(|_| "更新源校验失败：签名格式错误".to_string())?;
    let sig = Signature::from_slice(&sig)
        .map_err(|_| "更新源校验失败：签名长度错误".to_string())?;
    let bytes = canonical_manifest_bytes(m)?;
    vk.verify(&bytes, &sig)
        .map_err(|_| "更新源校验失败：签名不匹配".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> &'static str {
        r#"{
          "version":"0.1.1",
          "pub_date":"2026-12-13T10:00:00Z",
          "notes":"fix",
          "assets":{"windows-x64":{"urls":["https://example.com/a.zip"],"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":10}}
        }"#
    }

    #[test]
    fn versions_compare_numerically_and_ignore_v_prefix() {
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("v0.9.9", "0.10.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
    }

    #[test]
    fn manifest_parses_and_rejects_bad_urls_and_hash() {
        let m = parse_manifest(manifest()).unwrap();
        assert_eq!(available(&m, "0.1.0").unwrap().unwrap().version, "0.1.1");
        assert!(available(&m, "0.1.1").unwrap().is_none());
        assert!(parse_manifest(&manifest().replace("https://", "http://")).is_err());
        assert!(parse_manifest(&manifest().replace("aaaa", "zzzz")).is_err());
        assert!(parse_manifest("{}").is_err());
    }

    #[test]
    fn feeds_follow_language_and_explicit_source() {
        let zh = feed_urls(UpdateSource::Auto, crate::Lang::Zh);
        let en = feed_urls(UpdateSource::Auto, crate::Lang::En);
        assert_eq!(zh[0], GITEE_FEED);
        assert!(GITEE_FEED.starts_with("https://gitee.com/myspace1111/padada/"));
        assert_eq!(en[0], GITHUB_FEED);
        assert_eq!(feed_urls(UpdateSource::GitHub, crate::Lang::Zh)[0], GITHUB_FEED);
        assert_eq!(feed_urls(UpdateSource::Gitee, crate::Lang::En)[0], GITEE_FEED);
    }

    #[test]
    fn manifest_signature_accepts_good_rejects_tamper() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use ed25519_dalek::{Signer, SigningKey};
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = STANDARD.encode(sk.verifying_key().as_bytes());
        let mut m = parse_manifest(manifest()).unwrap();
        let bytes = canonical_manifest_bytes(&m).unwrap();
        m.signature = STANDARD.encode(sk.sign(&bytes).to_bytes());
        assert!(verify_manifest(&m, &pk).is_ok());
        assert!(verify_manifest(&m, UPDATE_PUBLIC_KEY).is_err());
        let mut bad = m.clone();
        bad.version = "9.9.9".into();
        assert!(verify_manifest(&bad, &pk).is_err());
        let mut missing = m.clone();
        missing.signature.clear();
        assert!(verify_manifest(&missing, &pk).is_err());
    }

    #[test]
    fn auto_label_is_region_neutral() {
        let zh = UpdateSource::Auto.label(crate::Lang::Zh);
        let en = UpdateSource::Auto.label(crate::Lang::En);
        assert_eq!(zh, "自动");
        assert_eq!(en, "Auto");
        assert!(!zh.contains("国内") && !en.contains("China"));
    }
}
