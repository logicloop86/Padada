//! 编辑器视图：拆成「准备一帧」/「叠加层与指针」/「键盘动作」三步。

mod frame;
mod keys;
mod overlays;

use padada_core::Rect;
use padada_ui::editor::{self, DeleteMenuAction, EditorAction, EditorFrame};
use padada_ui::map::ImageMap;
use egui::Ui;

use crate::app::{App, Drag};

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
        // 右键删除菜单优先接管输入：菜单开着时不再画叠加层/走画布输入。
        if self.view_edit_delete_menu(&ctx, ui, &shown) {
            return;
        }
        if !self.view_edit_overlays(&ctx, ui, &shown) {
            return;
        }
        let Some(actions) = self.view_edit_keys(&ctx, &shown) else {
            return;
        };
        self.apply_editor_actions(&ctx, actions);
        self.editor_input(&ctx, &shown.frame);
        super::cursor::show_annotation_drag(&ctx, &self.drag);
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

    /// 右键删除菜单：返回 true 表示这一帧的编辑器输入已被菜单接管。
    ///
    /// 打开只在「没有文字输入/取色/抓手/拖拽/截图拖拽/图片选择」时发生；
    /// 命中要求右键点在当前（多选）包围盒内，且命中的标注属于当前集合。
    pub(super) fn view_edit_delete_menu(
        &mut self,
        ctx: &egui::Context,
        ui: &Ui,
        shown: &ShownEdit,
    ) -> bool {
        if self.delete_menu.is_none()
            && self.text_editor.is_none()
            && !self.eyedropper
            && !self.hand_tool
            && !shown.handling_capture_drag
            && !self.image_picker.is_pending()
            && matches!(self.drag, Drag::None)
            && ctx.input(|i| i.pointer.secondary_pressed())
        {
            self.sync_multi();
            if let Some(anchor) = ctx
                .pointer_interact_pos()
                .and_then(|p| self.delete_menu_anchor(&shown.frame, p))
            {
                self.delete_menu = Some(anchor);
                // 打开的那一帧不画：`context_menu` 用「任意按下」判点外，
                // 同一帧画会把这次右键当成点外而立刻关闭（菜单闪一下就没）。
                ctx.request_repaint();
                return true;
            }
        }
        let Some(anchor) = self.delete_menu else {
            return false;
        };
        match editor::delete_menu(ctx, anchor, ui.max_rect(), self.settings.lang) {
            DeleteMenuAction::Wait => {}
            result => {
                self.delete_menu = None;
                if matches!(result, DeleteMenuAction::Delete) {
                    self.apply_editor_actions(ctx, vec![EditorAction::DeleteSelected]);
                }
                ctx.request_repaint();
            }
        }
        true
    }

    /// 右键点能否打开删除菜单；能则返回菜单锚点（屏幕点）。
    ///
    /// 命中口径：画布内、不在浮动控件上、落在当前选中集合的包围盒内，
    /// 且命中的标注（如果有）必须在集合里。包围盒内的空白（多选时
    /// 两块之间的缝隙）也算集合，避免"必须精确点在图形上"。
    pub(super) fn delete_menu_anchor(
        &self,
        frame: &EditorFrame,
        p: egui::Pos2,
    ) -> Option<egui::Pos2> {
        if !frame.image_rect.contains(p) || frame.over_action_controls(p) {
            return None;
        }
        let doc = self.doc.as_ref()?;
        let map = ImageMap::new(frame.image_rect.min, frame.spx);
        let ip = map.to_image(p);
        let bounds = self.multi_bounds(doc)?;
        if !bounds.contains(ip) {
            return None;
        }
        match doc.hit_test(ip, 4.0 / map.scale) {
            None => Some(p),
            Some(id) if self.multi.contains(&id) => Some(p),
            // 点到别人的标注：不删当前选择，也不弹菜单。
            Some(_) => None,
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
