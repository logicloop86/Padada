//! 图床页的整体设置与日志维护。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Provider, ProviderForm};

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
