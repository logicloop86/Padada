//! Contents of the recording controls window.

use std::time::Duration;

use egui::{Ui, ViewportCommand};
use padada_core::{i18n::tr, Lang};

pub enum RecordingAction {
    Stop,
}

pub fn title(lang: Lang) -> &'static str {
    tr(lang, "屏幕录制", "Screen recording")
}

pub fn show(ui: &mut Ui, lang: Lang, elapsed: Option<Duration>) -> Option<RecordingAction> {
    let ctx = ui.ctx();
    let close = ctx.input(|input| input.viewport().close_requested());
    if close {
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
    }
    let Some(elapsed) = elapsed else {
        ui.horizontal_centered(|ui| {
            ui.label(tr(lang, "正在保存录制…", "Saving recording…"));
        });
        return None;
    };
    ctx.request_repaint_after(Duration::from_secs(1));
    let seconds = elapsed.as_secs();
    let label = format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    );
    let stop = ui
        .horizontal_centered(|ui| {
            ui.label(label);
            ui.button(tr(lang, "停止录制", "Stop recording")).clicked()
        })
        .inner;
    (close || stop).then_some(RecordingAction::Stop)
}
