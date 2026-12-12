//! 单个图床的填写内容与校验。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Provider;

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

#[cfg(test)]
mod required_tests {
    use super::*;
    use crate::imagehost::Provider;

    #[test]
    fn access_keys_are_required_for_cos_and_oss() {
        for (provider, key) in [
            (Provider::TencentCos, "secretId"),
            (Provider::AliyunOss, "accessKeyId"),
        ] {
            let mut form = ProviderForm::default();
            assert!(!form.is_valid(provider), "{provider:?} 缺 {key} 不应有效");
            assert!(form.missing(provider).contains(&key));
            // 填满其余必填、只差 key。
            for f in provider.fields() {
                if f.required && f.key != key {
                    form.set(f.key, "x".to_owned());
                }
            }
            assert!(!form.is_valid(provider));
            form.set(key, "x".to_owned());
            assert!(form.is_valid(provider));
        }
    }
}
