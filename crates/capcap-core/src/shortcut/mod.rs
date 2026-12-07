//! 快捷键：平台无关的按键描述、序列化文本与默认绑定。
//!
//! 这一层不依赖 egui，也不碰操作系统：只描述「哪个动作绑了哪些键」。
//! 真正把物理按键翻译成 `Trigger` 的活在 `capcap-ui::keymap`（读 egui 事件）
//! 与各平台的 `hotkey` 后端（读系统全局按键）里，两边翻译结果都收敛到这个类型，
//! 因此不存在「Windows 存一套格式、macOS 存另一套」的重复代码。

mod action;
mod key;

#[cfg(test)]
mod tests;

pub use action::*;
pub use key::*;
