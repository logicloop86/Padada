//! 标注编辑用例：按职责拆成 input / actions / styles / selection / view / preview。
//!
//! 拆分只移动代码，不改任何业务逻辑与可见性（模块内 `pub(crate)` 保持）。

mod actions;
mod beautify_panel;
pub(crate) mod beautify_worker;
mod cursor;
pub(super) use cursor::show_drag_feedback;
mod input;
pub(crate) mod ocr_panel;
pub(crate) mod translate_panel;
mod preview;
mod selection;
mod styles;
mod text_editor;
mod view;

/// 正在输入的文字标注。
pub(crate) struct TextEditor {
    pub(crate) id: u64,
    pub(crate) buffer: String,
    /// 重编辑前的原文：编辑期间画布上的文字被临时清空，Esc 取消要能恢复。
    pub(crate) original: String,
    /// 输入框是否已经拿到过焦点（拿到后丢失 = 提交）。
    pub(crate) got_focus: bool,
    /// 输入法是否正在组词。组词期间的上屏/取消键不能当成标注的提交/取消。
    pub(crate) composing: bool,
    /// 输入层上一帧的屏幕矩形：判断「点在框内」时不能新建标注。
    pub(crate) rect: Option<egui::Rect>,
    /// 是不是这次新建的文字（新建时 Esc 取消要删除标注；重编辑时只放弃修改）。
    pub(crate) is_new: bool,
}

#[cfg(test)]
mod group_drag_tests;

#[cfg(test)]
mod tests;
