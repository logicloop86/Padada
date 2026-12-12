//! 编辑器视图：拆成「准备一帧」/「叠加层与指针」/「键盘动作」三步。

mod frame;
mod keys;
mod overlays;

use padada_core::Rect;
use padada_ui::editor::EditorFrame;
use egui::Ui;

use crate::app::App;

/// 一帧已建好的编辑器视图，后两步共享同一份几何与动作。
pub(super) struct ShownEdit {
    pub frame: EditorFrame,
    pub selected_frames: Vec<(u64, Rect)>,
    pub hover_bounds: Option<Rect>,
    pub handling_capture_drag: bool,
}

impl App {
    pub(crate) fn view_edit(&mut self, ui: &mut Ui) {
        let Some(shown) = self.view_edit_frame(ui) else {
            return;
        };
        let ctx = ui.ctx().clone();
        if !self.view_edit_overlays(&ctx, ui, &shown) {
            return;
        }
        let Some(actions) = self.view_edit_keys(&ctx, &shown) else {
            return;
        };
        self.apply_editor_actions(&ctx, actions);
        self.editor_input(&ctx, &shown.frame);
        self.text_editor_ui(&ctx, &shown.frame);
        if self.close_due() {
            self.go_hidden(&ctx);
            return;
        }
        // 只有「即将自动收起」需要定时再画；其余输入由 egui 在事件到达时重绘。
        if self.hide_at.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
}
