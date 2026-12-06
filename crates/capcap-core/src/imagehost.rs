//! 图床配置：纯数据 + 校验规则，不含任何网络与 UI。
//!
//! 真机这一页是"一行一个图床"，每行右侧一个开关；打开后被选中的图床行
//! 原地展开成一张大卡：标题 + 开关、若干「标签右对齐 + 输入框」、状态胶囊、
//! 三个按钮（清空 / 保存 / 设为默认）、最下面一块等宽字体的日志。
//!
//! 字段标签一律用 `Localizable.strings` 里的原文（`uploadField*`），
//! 不放宽也不改写，否则和真机对照时字宽对不上。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// 图床提供方。顺序即页面里的行顺序（Markdown 行不算图床，另有开关）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Provider {
    /// 腾讯云 COS
    TencentCos,
    /// 七牛云 Kodo
    QiniuKodo,
    /// 阿里云 OSS
    AliyunOss,
    /// Amazon S3
    AmazonS3,
    /// Cloudflare R2
    CloudflareR2,
    /// 自定义 HTTP 图床
    CustomHttp,
}

impl Provider {
    /// 页面里的行顺序（第一行是 Markdown 开关，不在这里）。
    pub const ALL: [Self; 6] = [
        Self::TencentCos,
        Self::QiniuKodo,
        Self::AliyunOss,
        Self::AmazonS3,
        Self::CloudflareR2,
        Self::CustomHttp,
    ];

    /// 落盘用的稳定 id（也是 `BTreeMap` 的键）。
    pub fn id(self) -> &'static str {
        match self {
            Self::TencentCos => "tencent-cos",
            Self::QiniuKodo => "qiniu-kodo",
            Self::AliyunOss => "aliyun-oss",
            Self::AmazonS3 => "amazon-s3",
            Self::CloudflareR2 => "cloudflare-r2",
            Self::CustomHttp => "custom-http",
        }
    }

    /// 卡片标题（真机文案：`provider*`）。
    pub fn title(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::TencentCos, Lang::Zh) => "腾讯云 COS",
            (Self::TencentCos, Lang::En) => "Tencent COS",
            (Self::QiniuKodo, Lang::Zh) => "七牛云 Kodo",
            (Self::QiniuKodo, Lang::En) => "Qiniu Kodo",
            (Self::AliyunOss, Lang::Zh) => "阿里云 OSS",
            (Self::AliyunOss, Lang::En) => "Aliyun OSS",
            (Self::AmazonS3, _) => "Amazon S3",
            (Self::CloudflareR2, _) => "Cloudflare R2",
            (Self::CustomHttp, Lang::Zh) => "自定义 HTTP 图床",
            (Self::CustomHttp, Lang::En) => "Custom HTTP host",
        }
    }

    /// 该图床要填哪些字段（顺序即真机输入框自上而下的顺序）。
    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::TencentCos => &COS_FIELDS,
            Self::QiniuKodo => &QINIU_FIELDS,
            Self::AliyunOss => &OSS_FIELDS,
            Self::AmazonS3 => &S3_FIELDS,
            Self::CloudflareR2 => &R2_FIELDS,
            Self::CustomHttp => &CUSTOM_FIELDS,
        }
    }
}

// 各图床的字段表。写成 `const` 数组而不是函数里的字面量：
// 函数返回 `&'static [Field]`，字面量只在函数体内提升不出静态生命周期。
// 腾讯云 COS 六项是实测的（真机展开后逐个量过框和标签）。
const COS_FIELDS: [Field; 6] = [
    Field::new("secretId", "SecretId", "SecretId", "", false),
    Field::secret("secretKey", "SecretKey", "SecretKey", ""),
    Field::new(
        "bucket",
        "存储桶",
        "Bucket",
        "examplebucket-1250000000",
        true,
    ),
    Field::new("region", "地域", "Region", "ap-shanghai", true),
    Field::new("path", "可选路径", "Optional path", "screenshots", false),
    Field::new(
        "customUrl",
        "可选自定义域名",
        "Optional custom domain",
        "https://cdn.example.com",
        false,
    ),
];

// 七牛实测（2026-12-06 打开真机「七牛云 Kodo」逐框核对）：
// AccessKey（密文）/ SecretKey（密文 + 眼睛）/ 存储空间 / 外链域名 /
// 可选区域 / 可选路径。注意两个坑：存储桶叫「存储空间」，且没有「地域」而是
// 「可选区域」，外链域名不是「可选自定义域名」。
const QINIU_FIELDS: [Field; 6] = [
    Field::secret("accessKey", "AccessKey", "AccessKey", ""),
    Field::secret("secretKey", "SecretKey", "SecretKey", ""),
    Field::new("bucket", "存储空间", "Space", "my-bucket", true),
    Field::new(
        "domain",
        "外链域名",
        "Domain",
        "https://cdn.example.com",
        true,
    ),
    Field::new(
        "region",
        "可选区域",
        "Optional region",
        "z0 / z1 / z2 / na0 / as0 / cn-east-2",
        false,
    ),
    Field::new("path", "可选路径", "Optional path", "screenshots", false),
];

// 阿里云 OSS 实测：AccessKey Id（明文）/ AccessKey Secret（密文 + 眼睛）/
// 存储桶 / **Endpoint 地域**（不是「地域」）/ 可选路径 / 可选自定义域名。
const OSS_FIELDS: [Field; 6] = [
    Field::new("accessKeyId", "AccessKey Id", "AccessKey Id", "", false),
    Field::secret(
        "accessKeySecret",
        "AccessKey Secret",
        "AccessKey Secret",
        "",
    ),
    Field::new("bucket", "存储桶", "Bucket", "my-bucket", true),
    Field::new(
        "endpointRegion",
        "Endpoint 地域",
        "Endpoint region",
        "oss-cn-hangzhou",
        true,
    ),
    Field::new("path", "可选路径", "Optional path", "screenshots", false),
    Field::new(
        "customUrl",
        "可选自定义域名",
        "Optional custom domain",
        "https://cdn.example.com",
        false,
    ),
];

// Amazon S3 实测（2026-12-06 滚到底逐框核对）：
// Access Key ID（**明文**，占位 AKIAxxxxxxxx）/ Secret Access Key（密 + 眼睛）/
// 存储桶 / 地域（us-east-1）/ **可选 Endpoint**（minio.example.com）/
// 可选路径 / 可选自定义域名 —— 共 7 个框，比 COS 多一个「可选 Endpoint」。
// 必填 = accessKeyId, secretAccessKey, bucket, region（真机日志原文）。
const S3_FIELDS: [Field; 7] = [
    Field::new(
        "accessKeyId",
        "Access Key ID",
        "Access Key ID",
        "AKIAxxxxxxxx",
        true,
    ),
    Field::secret("secretAccessKey", "Secret Access Key", "Secret Access Key", ""),
    Field::new("bucket", "存储桶", "Bucket", "my-bucket", true),
    Field::new("region", "地域", "Region", "us-east-1", true),
    Field::new(
        "endpoint",
        "可选 Endpoint",
        "Optional Endpoint",
        "minio.example.com",
        false,
    ),
    Field::new("path", "可选路径", "Optional path", "screenshots", false),
    Field::new(
        "customUrl",
        "可选自定义域名",
        "Optional custom domain",
        "https://cdn.example.com",
        false,
    ),
];

// Cloudflare R2 实测：Access Key ID（**密文但没有眼睛**）/ Secret Access Key（密 + 眼睛）/
// 账户 ID（占位 Cloudflare Account ID）/ 存储桶 / 可选路径 /
// 可选自定义域名（占位 https://img.example.com，注意不是 cdn）。
// **没有「可选 Endpoint」**——早先按 S3 类推加的那一项是错的。
// 必填 = accessKeyId, secretAccessKey, accountId, bucket（真机日志原文）。
const R2_FIELDS: [Field; 6] = [
    Field::masked("accessKeyId", "Access Key ID", "Access Key ID"),
    Field::secret("secretAccessKey", "Secret Access Key", "Secret Access Key", ""),
    Field::new(
        "accountId",
        "账户 ID",
        "Account ID",
        "Cloudflare Account ID",
        true,
    ),
    Field::new("bucket", "存储桶", "Bucket", "my-bucket", true),
    Field::new("path", "可选路径", "Optional path", "screenshots", false),
    Field::new(
        "customUrl",
        "可选自定义域名",
        "Optional custom domain",
        "https://img.example.com",
        false,
    ),
];

// 自定义 HTTP 图床实测：上传接口 / 文件字段名 / **请求头（可选）**（密 + 眼睛）/
// **URL 路径（可选）**（占位 data.url）——共 4 个框。
// 必填只有 endpoint（真机日志原文「缺少必填字段: endpoint」），
// 文件字段名留空也能过校验。
const CUSTOM_FIELDS: [Field; 4] = [
    Field::new(
        "endpoint",
        "上传接口",
        "Upload endpoint",
        "https://img.example.com/api/upload",
        true,
    ),
    Field::new("fileField", "文件字段名", "File field", "file", false),
    Field::secret_opt(
        "headers",
        "请求头（可选）",
        "Headers (optional)",
        "Authorization: Bearer token",
    ),
    Field::new(
        "urlPath",
        "URL 路径（可选）",
        "URL path (optional)",
        "data.url",
        false,
    ),
];

/// 一个输入框的规格。
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// 落盘键，也是日志里报缺字段时用的名字
    pub key: &'static str,
    /// 中文标签（真机原文）
    pub label_zh: &'static str,
    /// 英文标签
    pub label_en: &'static str,
    /// 框里的占位提示
    pub placeholder: &'static str,
    /// 必填：空着时「保存」会报缺字段
    pub required: bool,
    /// 密文：显示为圆点
    pub secret: bool,
    /// 右侧有没有眼睛按钮。真机上「密文」和「有眼睛」不是一回事：
    /// Cloudflare R2 的 Access Key ID 是密文，但右端没有眼睛。
    pub eye: bool,
}

impl Field {
    /// 普通明文框。
    pub const fn new(
        key: &'static str,
        label_zh: &'static str,
        label_en: &'static str,
        placeholder: &'static str,
        required: bool,
    ) -> Self {
        Self {
            key,
            label_zh,
            label_en,
            placeholder,
            required,
            secret: false,
            eye: false,
        }
    }

    /// 必填密文框 + 眼睛（密钥类字段的标准形态）。
    pub const fn secret(
        key: &'static str,
        label_zh: &'static str,
        label_en: &'static str,
        placeholder: &'static str,
    ) -> Self {
        Self {
            key,
            label_zh,
            label_en,
            placeholder,
            required: true,
            secret: true,
            eye: true,
        }
    }

    /// 可选密文框 + 眼睛（自定义 HTTP 的「请求头（可选）」）。
    pub const fn secret_opt(
        key: &'static str,
        label_zh: &'static str,
        label_en: &'static str,
        placeholder: &'static str,
    ) -> Self {
        Self {
            key,
            label_zh,
            label_en,
            placeholder,
            required: false,
            secret: true,
            eye: true,
        }
    }

    /// 必填密文框、**没有眼睛**（R2 的 Access Key ID）。
    pub const fn masked(
        key: &'static str,
        label_zh: &'static str,
        label_en: &'static str,
    ) -> Self {
        Self {
            key,
            label_zh,
            label_en,
            placeholder: "********",
            required: true,
            secret: true,
            eye: false,
        }
    }

    /// 框里的占位提示（真机密文框空着时显示**灰色圆点**，所以密文且没写占位的
    /// 字段统一回落到 `********`，别让它显示成空框）。
    pub fn hint(self) -> &'static str {
        if self.secret && self.placeholder.is_empty() {
            "********"
        } else {
            self.placeholder
        }
    }

    /// 按语言取标签。
    pub fn label(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Zh => self.label_zh,
            Lang::En => self.label_en,
        }
    }
}

/// 单个图床的填写内容。
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProviderForm {
    /// 开关是否打开（打开 = 允许上传选它）。**不等于展开**：
    /// 真机把开关关掉后卡不收起，只是状态变成「未测试」。
    pub enabled: bool,
    /// 这一行是否展开（用户点开过就一直是展开，直到再点一次）
    #[serde(default)]
    pub expanded: bool,
    /// 字段值：键 = `Field::key`
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// 是否为默认图床（真机上「设为默认」成功后这一项才有意义）
    #[serde(default)]
    pub is_default: bool,
}

impl ProviderForm {
    /// 取字段值（缺失 = 空串）。
    pub fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }

    /// 改字段值。
    pub fn set(&mut self, key: &str, v: String) {
        self.values.insert(key.to_owned(), v);
    }

    /// 清空所有字段（「清空」按钮）。
    pub fn clear(&mut self) {
        self.values.clear();
    }

    /// 必填项里还空着的字段（按字段顺序），用于日志文案。
    pub fn missing(&self, provider: Provider) -> Vec<&'static str> {
        provider
            .fields()
            .iter()
            .filter(|f| f.required && self.value(f.key).trim().is_empty())
            .map(|f| f.key)
            .collect()
    }

    /// 必填都填了没。
    pub fn is_valid(&self, provider: Provider) -> bool {
        self.missing(provider).is_empty()
    }
}

/// 图床页的整体设置。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ImageHostSettings {
    /// 复制为 Markdown 链接（关 = 复制普通 URL）
    pub markdown_link: bool,
    /// 各图床的填写内容，键 = `Provider::id`
    #[serde(default)]
    pub forms: BTreeMap<String, ProviderForm>,
    /// 默认图床（键 = `Provider::id`）
    #[serde(default)]
    pub default_provider: Option<String>,
    /// 日志（键 = `Provider::id`）。真机关掉应用再打开日志还在（时间戳还是上一次的），
    /// 所以必须落盘，不能只活在运行期内存里。
    #[serde(default)]
    pub logs: BTreeMap<String, Vec<String>>,
}

impl Default for ImageHostSettings {
    fn default() -> Self {
        let mut forms = BTreeMap::new();
        for p in Provider::ALL {
            forms.insert(p.id().to_owned(), ProviderForm::default());
        }
        Self {
            markdown_link: false,
            forms,
            default_provider: None,
            logs: BTreeMap::new(),
        }
    }
}

/// 日志最多留多少行：真机日志框能滚，但没必要无限增长。
pub const LOG_MAX_LINES: usize = 64;

impl ImageHostSettings {
    /// 往某家图床的日志里追加一行（**全项目唯一实现**，UI 与 app 都走这里）。
    /// 超过 `LOG_MAX_LINES` 从最旧的开始丢。
    pub fn push_log(&mut self, provider_id: &str, line: String) {
        let v = self.logs.entry(provider_id.to_owned()).or_default();
        v.push(line);
        if v.len() > LOG_MAX_LINES {
            let cut = v.len() - LOG_MAX_LINES;
            v.drain(0..cut);
        }
    }

    /// 取某家图床的日志（没有就是空）。
    pub fn log_of(&self, provider_id: &str) -> &[String] {
        self.logs
            .get(provider_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// 清空某家图床的日志。
    pub fn clear_log(&mut self, provider_id: &str) {
        self.logs.remove(provider_id);
    }

    /// 取某个图床的表单（没有就 `None`）。
    pub fn form(&self, p: Provider) -> Option<&ProviderForm> {
        self.forms.get(p.id())
    }

    /// 取某个图床的表单，缺项时给一份空表单（只读用，避免 UI 到处判断 None）。
    pub fn form_or_default(&self, p: Provider) -> ProviderForm {
        self.forms.get(p.id()).cloned().unwrap_or_default()
    }

    /// 可变的表单（缺项时自动补一份）。
    pub fn form_mut(&mut self, p: Provider) -> &mut ProviderForm {
        self.forms.entry(p.id().to_owned()).or_default()
    }

    /// 现在有哪些图床是打开的。
    pub fn enabled(&self) -> Vec<Provider> {
        Provider::ALL
            .into_iter()
            .filter(|p| self.forms.get(p.id()).map(|f| f.enabled).unwrap_or(false))
            .collect()
    }
}

/// 日志一行的时间前缀，形如 `[02:45:28]`。传入当天已过的秒数即可。
pub fn log_stamp(secs_of_day: u32) -> String {
    format!(
        "[{:02}:{:02}:{:02}]",
        secs_of_day / 3600,
        (secs_of_day / 60) % 60,
        secs_of_day % 60
    )
}

/// 把 app 层注入的 `HH:MM:SS` 包成日志前缀 `[HH:MM:SS]`。
///
/// 时钟由平台层查（UI 层不许碰系统时间），这里只做括号包装，
/// 免得 UI 里出现字符串拼接的第二种写法。
pub fn log_stamp_of(hms: &str) -> String {
    format!("[{hms}]")
}

/// 「缺少必填字段: a, b, c」——真机日志原文。
pub fn missing_line(lang: Lang, missing: &[&str]) -> String {
    let joined = missing.join(", ");
    match lang {
        Lang::Zh => format!("缺少必填字段: {joined}"),
        Lang::En => format!("Missing required fields: {joined}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_ids_are_unique_and_stable() {
        let mut ids: Vec<_> = Provider::ALL.iter().map(|p| p.id()).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "provider id 必须唯一");
    }

    #[test]
    fn cos_form_reports_missing_in_field_order() {
        let mut s = ImageHostSettings::default();
        // 只填 SecretId，其余必填项按顺序报出来
        s.form_mut(Provider::TencentCos)
            .set("secretId", "AKIDxxx".into());
        let f = s.form(Provider::TencentCos).unwrap();
        assert_eq!(
            f.missing(Provider::TencentCos),
            vec!["secretKey", "bucket", "region"]
        );
    }

    #[test]
    fn filled_form_is_valid_and_optional_fields_ignored() {
        let mut s = ImageHostSettings::default();
        let f = s.form_mut(Provider::TencentCos);
        f.set("secretId", "a".into());
        f.set("secretKey", "b".into());
        f.set("bucket", "c".into());
        f.set("region", "d".into());
        assert!(s.form(Provider::TencentCos).unwrap().is_valid(Provider::TencentCos));
    }

    #[test]
    fn default_settings_have_every_provider_and_all_off() {
        let s = ImageHostSettings::default();
        assert_eq!(s.forms.len(), Provider::ALL.len());
        assert!(s.enabled().is_empty());
        assert!(!s.markdown_link);
    }

    #[test]
    fn s3_r2_custom_field_keys_match_the_real_app() {
        // 真机滚到底逐框核对（2026-12-06）：
        // S3 = 7 框（比 COS 多「可选 Endpoint」）
        // R2 = 6 框（没有可选 Endpoint，多了「账户 ID」）
        // 自定义 HTTP = 4 框（只有上传接口必填）
        let keys = |p: Provider| -> Vec<&'static str> {
            p.fields().iter().map(|f| f.key).collect()
        };
        assert_eq!(
            keys(Provider::AmazonS3),
            vec![
                "accessKeyId",
                "secretAccessKey",
                "bucket",
                "region",
                "endpoint",
                "path",
                "customUrl"
            ]
        );
        assert_eq!(
            keys(Provider::CloudflareR2),
            vec![
                "accessKeyId",
                "secretAccessKey",
                "accountId",
                "bucket",
                "path",
                "customUrl"
            ]
        );
        assert_eq!(
            keys(Provider::CustomHttp),
            vec!["endpoint", "fileField", "headers", "urlPath"]
        );
        // R2 的 Access Key ID 是密文但没眼睛；S3 的是明文。
        let r2 = Provider::CloudflareR2.fields()[0];
        assert!(r2.secret && !r2.eye);
        let s3 = Provider::AmazonS3.fields()[0];
        assert!(!s3.secret);
        // 自定义 HTTP 只有上传接口必填
        let req: Vec<&'static str> = Provider::CustomHttp
            .fields()
            .iter()
            .filter(|f| f.required)
            .map(|f| f.key)
            .collect();
        assert_eq!(req, vec!["endpoint"]);
        // 必填集合与真机日志一致
        assert_eq!(
            Provider::CloudflareR2
                .fields()
                .iter()
                .filter(|f| f.required)
                .map(|f| f.key)
                .collect::<Vec<_>>(),
            vec!["accessKeyId", "secretAccessKey", "accountId", "bucket"]
        );
    }

    #[test]
    fn qiniu_and_oss_field_keys_match_the_real_app() {
        // 真机逐个打开核对过的字段顺序（2026-12-06）：
        // 七牛 = accessKey / secretKey / bucket / domain / region / path
        // 阿里云 = accessKeyId / accessKeySecret / bucket / endpointRegion / path / customUrl
        let keys = |p: Provider| -> Vec<&'static str> {
            p.fields().iter().map(|f| f.key).collect()
        };
        assert_eq!(
            keys(Provider::QiniuKodo),
            vec!["accessKey", "secretKey", "bucket", "domain", "region", "path"]
        );
        assert_eq!(
            keys(Provider::AliyunOss),
            vec![
                "accessKeyId",
                "accessKeySecret",
                "bucket",
                "endpointRegion",
                "path",
                "customUrl"
            ]
        );
        // 七牛的 AccessKey 在真机上是密文（显示为圆点），别写成明文
        assert!(Provider::QiniuKodo.fields()[0].secret);
        assert!(!Provider::AliyunOss.fields()[0].secret);
    }

    #[test]
    fn log_stamp_pads_to_two_digits() {
        assert_eq!(log_stamp(9915), "[02:45:15]");
        assert_eq!(log_stamp(0), "[00:00:00]");
    }
}
