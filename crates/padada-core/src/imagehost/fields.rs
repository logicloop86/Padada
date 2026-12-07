//! 各图床的字段表与单字段规格。

use crate::i18n::Lang;

// 各图床的字段表。写成 `const` 数组而不是函数里的字面量：
// 函数返回 `&'static [Field]`，字面量只在函数体内提升不出静态生命周期。
// 腾讯云 COS 六项是实测的（真机展开后逐个量过框和标签）。
pub(super) const COS_FIELDS: [Field; 6] = [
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
pub(super) const QINIU_FIELDS: [Field; 6] = [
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
pub(super) const OSS_FIELDS: [Field; 6] = [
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
pub(super) const S3_FIELDS: [Field; 7] = [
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
pub(super) const R2_FIELDS: [Field; 6] = [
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
pub(super) const CUSTOM_FIELDS: [Field; 4] = [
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
