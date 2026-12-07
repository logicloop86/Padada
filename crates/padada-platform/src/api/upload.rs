//! 图床上传的接口契约（零 cfg）。
//!
//! 上层只给「文件字节 + 提供商 + 设置字段」，签名/请求/解析全部在实现里。

use std::collections::BTreeMap;

use super::PlatformError;

#[derive(Clone, Debug)]
pub struct UploadRequest {
    /// 提供商 id：custom-http / amazon-s3 / cloudflare-r2 / tencent-cos / qiniu-kodo / aliyun-oss
    pub provider: String,
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub values: BTreeMap<String, String>,
}

pub trait UploadBackend: Send + Sync {
    /// 返回可访问的 URL。失败时把可读原因放进 PlatformError。
    fn upload(&self, req: &UploadRequest) -> Result<String, PlatformError>;
}
