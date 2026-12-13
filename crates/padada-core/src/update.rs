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
    /// 命中的资产键（`windows-x64` / `macos-x86_64` / `macos-arm64` / `macos-universal`）。
    pub asset_key: String,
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
/// macOS 更新资产键。`macos-arm64` / `macos-universal` 为后续发布预留：
/// 清单里没有精确架构的包时，回退到 universal 通用包。
pub const MACOS_X86_64_ASSET: &str = "macos-x86_64";
pub const MACOS_ARM64_ASSET: &str = "macos-arm64";
pub const MACOS_UNIVERSAL_ASSET: &str = "macos-universal";

/// 当前目标平台的资产键候选，优先级从高到低。
///
/// 这是「按平台/架构选 asset」的唯一实现：调用方只传 `std::env::consts::OS`
/// 与 `ARCH`，不在这里之外写平台判断。
pub fn asset_keys(target_os: &str, target_arch: &str) -> &'static [&'static str] {
    match target_os {
        "windows" => &[WINDOWS_ASSET],
        "macos" => match target_arch {
            "aarch64" => &[MACOS_ARM64_ASSET, MACOS_UNIVERSAL_ASSET],
            // 未知架构（含 x86_64）按 Intel 包处理，通用包兜底。
            _ => &[MACOS_X86_64_ASSET, MACOS_UNIVERSAL_ASSET],
        },
        // Linux 等未支持平台：不提供任何候选，由上层给出「不支持」的明确错误。
        _ => &[],
    }
}

/// 下载包的封装格式。macOS 同时支持 zip 与 dmg；Windows 只有 zip。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetFormat {
    Zip,
    Dmg,
}

/// 按第一个下载地址的扩展名判断格式（忽略查询串/锚点）。
/// 未知扩展名按 zip 处理，与现有 Windows 行为一致。
pub fn asset_format(asset: &UpdateAsset) -> AssetFormat {
    let url = asset.urls.first().map(String::as_str).unwrap_or("");
    let path = url.split(['?', '#']).next().unwrap_or("");
    if path.to_ascii_lowercase().ends_with(".dmg") {
        AssetFormat::Dmg
    } else {
        AssetFormat::Zip
    }
}

/// 下载后的文件名（扩展名决定解包方式）。
pub fn asset_file_name(asset: &UpdateAsset) -> &'static str {
    match asset_format(asset) {
        AssetFormat::Zip => "padada-update.zip",
        AssetFormat::Dmg => "padada-update.dmg",
    }
}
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

/// 从清单挑出当前平台/架构的资产；版本不比 current 新时返回 None。
///
/// 候选键由 [`asset_keys`] 决定：精确架构优先，其次是 `macos-universal`。
/// 一个都没有时返回明确错误（不静默跳过更新）。
pub fn available_for(
    manifest: &UpdateManifest,
    current: &str,
    target_os: &str,
    target_arch: &str,
) -> Result<Option<UpdateInfo>, String> {
    if !is_newer(current, &manifest.version) {
        return Ok(None);
    }
    let keys = asset_keys(target_os, target_arch);
    if keys.is_empty() {
        return Err(format!("当前平台（{target_os}）不支持自动更新"));
    }
    for key in keys {
        if let Some(asset) = manifest.assets.get(*key) {
            return Ok(Some(UpdateInfo {
                version: manifest.version.clone(),
                notes: manifest.notes.clone(),
                asset_key: (*key).to_owned(),
                asset: asset.clone(),
            }));
        }
    }
    Err(format!("清单没有 {} 资产", keys[0]))
}

/// Windows 历史入口，语义与 `available_for(.., "windows", "x86_64")` 完全一致。
pub fn available(manifest: &UpdateManifest, current: &str) -> Result<Option<UpdateInfo>, String> {
    available_for(manifest, current, "windows", "x86_64")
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

    fn mac_manifest(assets: &str) -> String {
        format!(
            r#"{{"version":"0.2.0","notes":"mac","assets":{{{assets}}}}}"#
        )
    }

    fn asset_json(url: &str) -> String {
        format!(
            r#""urls":["{url}"],"sha256":"{}","size":10"#,
            "b".repeat(64)
        )
    }

    #[test]
    fn windows_selection_is_unchanged() {
        let m = parse_manifest(manifest()).unwrap();
        let info = available_for(&m, "0.1.0", "windows", "x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(info.asset_key, WINDOWS_ASSET);
        assert_eq!(info.asset.urls[0], "https://example.com/a.zip");
        // 非 Windows 平台不应误取 Windows 包。
        assert!(available_for(&m, "0.1.0", "macos", "x86_64").is_err());
    }

    #[test]
    fn macos_assets_follow_arch_and_fall_back_to_universal() {
        let assets = format!(
            r#""macos-x86_64":{{{}}},"macos-arm64":{{{}}},"macos-universal":{{{}}}"#,
            asset_json("https://example.com/a-x64.zip"),
            asset_json("https://example.com/a-arm64.dmg"),
            asset_json("https://example.com/a-universal.zip"),
        );
        let m = parse_manifest(&mac_manifest(&assets)).unwrap();

        let x64 = available_for(&m, "0.1.0", "macos", "x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(x64.asset_key, MACOS_X86_64_ASSET);
        assert_eq!(asset_format(&x64.asset), AssetFormat::Zip);
        assert_eq!(asset_file_name(&x64.asset), "padada-update.zip");

        let arm = available_for(&m, "0.1.0", "macos", "aarch64")
            .unwrap()
            .unwrap();
        assert_eq!(arm.asset_key, MACOS_ARM64_ASSET);
        assert_eq!(asset_format(&arm.asset), AssetFormat::Dmg);
        assert_eq!(asset_file_name(&arm.asset), "padada-update.dmg");

        // 只有 universal 时，两种架构都回退到它。
        let only_universal = format!(
            r#""macos-universal":{{{}}}"#,
            asset_json("https://example.com/u.zip")
        );
        let m = parse_manifest(&mac_manifest(&only_universal)).unwrap();
        for arch in ["x86_64", "aarch64"] {
            let info = available_for(&m, "0.1.0", "macos", arch)
                .unwrap()
                .unwrap();
            assert_eq!(info.asset_key, MACOS_UNIVERSAL_ASSET);
        }
    }

    #[test]
    fn asset_key_candidates_are_exact_and_ordered() {
        // 锁死唯一的选择表：精确架构优先，universal 兜底，未支持平台为空。
        assert_eq!(
            asset_keys("windows", "x86_64").to_vec(),
            vec![WINDOWS_ASSET]
        );
        assert_eq!(
            asset_keys("macos", "x86_64").to_vec(),
            vec![MACOS_X86_64_ASSET, MACOS_UNIVERSAL_ASSET]
        );
        assert_eq!(
            asset_keys("macos", "aarch64").to_vec(),
            vec![MACOS_ARM64_ASSET, MACOS_UNIVERSAL_ASSET]
        );
        assert!(asset_keys("linux", "x86_64").is_empty());
    }

    #[test]
    fn missing_macos_asset_is_an_explicit_error() {
        // 只有 Windows 包的清单，在 macOS 上必须拒绝，而不是静默无更新。
        let m = parse_manifest(manifest()).unwrap();
        let err = available_for(&m, "0.1.0", "macos", "x86_64").unwrap_err();
        assert!(err.contains(MACOS_X86_64_ASSET), "{err}");

        // manifest 版本不比当前新时仍然是 None（不因缺资产报错）。
        let assets = format!(r#""macos-x86_64":{{{}}}"#, asset_json("https://e.com/a.zip"));
        let m = parse_manifest(&mac_manifest(&assets)).unwrap();
        assert!(available_for(&m, "0.2.0", "macos", "x86_64").unwrap().is_none());

        // 未支持平台要给出明确错误。
        assert!(available_for(&m, "0.1.0", "linux", "x86_64").is_err());
    }

    #[test]
    fn tampered_macos_asset_fails_signature_check() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use ed25519_dalek::{Signer, SigningKey};
        let sk = SigningKey::from_bytes(&[9u8; 32]);
        let pk = STANDARD.encode(sk.verifying_key().as_bytes());
        let assets = format!(r#""macos-x86_64":{{{}}}"#, asset_json("https://e.com/a.zip"));
        let mut m = parse_manifest(&mac_manifest(&assets)).unwrap();
        let bytes = canonical_manifest_bytes(&m).unwrap();
        m.signature = STANDARD.encode(sk.sign(&bytes).to_bytes());
        assert!(verify_manifest(&m, &pk).is_ok());

        // 篡改下载地址后签名必须失效，客户端拒绝安装。
        let mut tampered = m.clone();
        tampered.assets.get_mut(MACOS_X86_64_ASSET).unwrap().urls =
            vec!["https://evil.example/a.zip".into()];
        assert!(verify_manifest(&tampered, &pk).is_err());
    }

    #[test]
    fn asset_format_ignores_query_and_case() {
        let mut a = UpdateAsset {
            urls: vec!["https://e.com/Padada.DMG?token=x#frag".into()],
            sha256: "b".repeat(64),
            size: 1,
        };
        assert_eq!(asset_format(&a), AssetFormat::Dmg);
        a.urls = vec!["https://e.com/a.zip?x=.dmg".into()];
        assert_eq!(asset_format(&a), AssetFormat::Zip);
        a.urls = vec!["https://e.com/no-extension".into()];
        assert_eq!(asset_format(&a), AssetFormat::Zip);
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

    #[test]
    fn two_asset_manifest_canonical_is_sorted_and_roundtrips() {
        // JSON 的书写顺序 windows 在前；BTreeMap/canonical 必须输出 macos 在前。
        let raw = r#"{
          "version":"0.2.0",
          "pub_date":"2026-12-13T18:00:00Z",
          "notes":"n",
          "assets":{
            "windows-x64":{"urls":["https://e.com/w.zip"],"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":10},
            "macos-x86_64":{"urls":["https://e.com/m.dmg"],"sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","size":20}
          }
        }"#;
        let mut m = parse_manifest(raw).unwrap();
        let bytes = canonical_manifest_bytes(&m).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.find("macos-x86_64").unwrap() < text.find("windows-x64").unwrap());
        use base64::{engine::general_purpose::STANDARD, Engine};
        use ed25519_dalek::{Signer, SigningKey};
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        m.signature = STANDARD.encode(sk.sign(&bytes).to_bytes());
        assert!(verify_manifest(&m, &STANDARD.encode(sk.verifying_key().to_bytes())).is_ok());
    }
}
