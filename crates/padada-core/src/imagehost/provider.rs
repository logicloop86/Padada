//! 图床提供方枚举与行顺序。

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

use super::fields::{COS_FIELDS, CUSTOM_FIELDS, OSS_FIELDS, QINIU_FIELDS, R2_FIELDS, S3_FIELDS};
use super::Field;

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
