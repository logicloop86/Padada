//! 标注就地文字输入的唯一控件构造器。
//!
//! 编辑层不是「输入框」：无外框、无内边距，字体与颜色跟画布上的文字一致，
//! 所以双击/新建时看起来就是「光标直接落在那行字里」，不会再冒出第二个框。
//!
//! 用多行 + 单行高：Enter 交给换行/输入法选词，提交走 Ctrl/Cmd+Enter
//! （见 `padada-app` 的 `text_editor`）。多行输入法与组合事件因此能共存。

use egui::{Color32, FontId, Frame, Id, Margin, TextEdit};

/// 构造标注文字输入控件。全项目只允许这一份，避免 app 与测试各写一套配置。
pub fn annotation_input(
    buffer: &mut String,
    id: Id,
    font: f32,
    color: Color32,
    width: f32,
) -> TextEdit<'_> {
    TextEdit::multiline(buffer)
        .id(id)
        .desired_width(width)
        .desired_rows(1)
        .font(FontId::proportional(font))
        .text_color(color)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
}
