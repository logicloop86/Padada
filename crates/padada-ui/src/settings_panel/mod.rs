//! 设置窗口：外壳（侧栏 + 内容区）+ 12 个页面模块。
//!
//! 只做呈现与意图映射：状态在 app 层，这里只读 view、写 action。
//! 所有行/卡片/开关都取自 `widgets`，页面里不允许出现自绘开关或自绘卡片，
//! 否则 12 个页面迟早会出现 12 套高度和圆角。
//!
//! `mod.rs` 只负责挂模块与对外导出；外壳在 `shell`，类型在 `types`，
//! 每个页面一个子模块，页面函数只描述"这一页有哪些行"。

mod about;
mod capture;
mod files;
mod general;
mod history;
mod imagehost;
mod ocr;
mod permission;
mod recording;
mod shell;
mod shortcuts;
#[cfg(test)]
mod tests;
mod toolbar;
mod translate;
mod types;

pub use shell::show;
pub use types::{SettingsAction, SettingsTab, SettingsView, ToolbarDrag, ToolbarMenu};
