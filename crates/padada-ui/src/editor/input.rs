use egui::{Color32, FontId, Frame, Id, Margin, TextEdit};

pub fn annotation_input(
    buffer: &mut String,
    id: Id,
    font: f32,
    color: Color32,
    width: f32,
) -> TextEdit<'_> {
    TextEdit::singleline(buffer)
        .id(id)
        .font(FontId::proportional(font))
        .text_color(color)
        .desired_width(width)
        .align(egui::Align2::LEFT_CENTER)
        .clip_text(true)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
}
