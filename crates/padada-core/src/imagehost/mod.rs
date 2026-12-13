//! 图床配置：纯数据 + 校验规则，不含任何网络与 UI。
//!
//! 真机这一页是"一行一个图床"，每行右侧一个开关；打开后被选中的图床行
//! 原地展开成一张大卡：标题 + 开关、若干「标签右对齐 + 输入框」、状态胶囊、
//! 三个按钮（清空 / 保存 / 设为默认）、最下面一块等宽字体的日志。
//!
//! 字段标签一律用 `Localizable.strings` 里的原文（`uploadField*`），
//! 不放宽也不改写，否则和真机对照时字宽对不上。

mod fields;
mod form;
mod link;
mod log;
mod provider;
mod settings;

#[cfg(test)]
mod tests;

pub use fields::Field;
pub use form::ProviderForm;
pub use link::{format_link, markdown_link};
pub use log::{log_stamp, log_stamp_of, missing_line};
pub use provider::Provider;
pub use settings::{ImageHostSettings, LOG_MAX_LINES};
