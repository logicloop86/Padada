//! 编辑器视图：拆成「准备一帧」/「叠加层与指针」/「键盘动作」三步。

mod frame;
mod keys;
mod overlays;

use padada_core::Rect;
use padada_ui::editor::EditorFrame;
use padada_ui::map::ImageMap;
use egui::Ui;

use crate::app::App;

/// 一帧已建好的编辑器视图，后两步共享同一份几何与动作。
pub(super) struct ShownEdit {
    frame: EditorFrame,
    selected_frames: Vec<(u64, Rect)>,
    hover_bounds: Option<Rect>,
    handling_capture_drag: bool,
    /// 屏幕 → 冻结帧像素的映射（含画布缩放/平移），拖裂图边沿时用来换算抓取点。
    shifted_capture_map: Option<ImageMap>,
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

#[test]
fn spotlight_pointer_drag_emits_one_dim_layer() {
    use egui::{pos2, Event, PointerButton, RawInput};
    use padada_core::{Doc, Tool, SPOTLIGHT_DIM_ALPHA};
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, None, None, None);
    app.doc = Some(Doc::new(image::RgbaImage::from_pixel(800, 600, image::Rgba([255; 4]))));
    app.tool = Tool::Spotlight;
    app.rebuild_preview(&ctx);
    let tick = |app: &mut App, pos, button: Option<bool>| {
        let mut raw = RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_max(pos2(0., 0.), pos2(800., 600.)));
        raw.events.push(Event::PointerMoved(pos));
        if let Some(pressed) = button {
            raw.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let mut out = ctx.run_ui(raw, |ui| {
            let shown = app.view_edit_frame(ui).unwrap();
            app.editor_input(&ctx, &shown.frame);
        });
        out.textures_delta.clear();
        let dim = egui::Color32::from_black_alpha(SPOTLIGHT_DIM_ALPHA);
        out.shapes.iter().filter(|s| {
            matches!(&s.shape, egui::Shape::Rect(r) if r.fill == dim)
        }).count()
    };
    tick(&mut app, pos2(180., 240.), None);
    for (i, x) in [180., 350., 520.].into_iter().enumerate() {
        tick(&mut app, pos2(x, 240.), Some(true));
        let end = pos2(x + 85., 330.);
        tick(&mut app, end, None);
        assert_eq!(tick(&mut app, end, None), 1);
        assert_eq!(app.baked, 0);
        tick(&mut app, end, Some(false));
        assert_eq!(tick(&mut app, end, None), 1);
        assert_eq!(app.doc.as_ref().unwrap().annotations.len(), i + 1);
        assert_eq!(app.baked, 0);
    }
}
