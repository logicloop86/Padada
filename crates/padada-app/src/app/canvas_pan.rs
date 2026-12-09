//! Hand-tool gestures move the editor view without changing the document.

use egui::{vec2, Context, Key, Rect, Vec2};

use super::{App, Drag};

impl App {
    pub(super) fn reset_canvas_pan(&mut self) {
        self.canvas_offset = Vec2::ZERO;
        self.hand_tool = false;
        if matches!(self.drag, Drag::PanningCanvas { .. }) {
            self.drag = Drag::None;
        }
    }

    /// 进入编辑器：清掉上一次平移，并把当前工具切到手形。
    ///
    /// 手形拖选区时只移动虚线框，截图留在原地。整张画布平移要拖工具栏上的手形按钮。
    pub(super) fn enter_editor_canvas(&mut self) {
        self.reset_canvas_pan();
        self.canvas_zoom = 1.0;
        self.hand_tool = true;
    }

    pub(super) fn start_canvas_pan(&mut self, ctx: &Context, image_rect: Rect) {
        if let Some(grab) = ctx.input(|i| i.pointer.press_origin()) {
            self.drag = Drag::PanningCanvas {
                grab,
                offset: self.canvas_offset,
                image_rect,
            };
            ctx.request_repaint();
        }
    }

    pub(super) fn update_canvas_pan(&mut self, ctx: &Context, viewport: Rect) {
        let Drag::PanningCanvas {
            grab,
            offset,
            image_rect,
        } = self.drag
        else {
            return;
        };
        let (down, released, pointer, cancel) = ctx.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.key_pressed(Key::Escape),
            )
        });
        if cancel || (!down && !released) {
            self.canvas_offset = offset;
            self.drag = Drag::None;
            return;
        }
        if let Some(pointer) = pointer {
            self.canvas_offset = offset + clamp_pan(image_rect, viewport, pointer - grab);
        }
        if released {
            self.drag = Drag::None;
        }
    }
}

fn clamp_pan(image: Rect, viewport: Rect, delta: Vec2) -> Vec2 {
    let edge = padada_ui::layout::editor::PAN_VISIBLE_EDGE;
    let x = edge.min(image.width()).min(viewport.width());
    let y = edge.min(image.height()).min(viewport.height());
    vec2(
        delta.x.clamp(
            viewport.left() + x - image.right(),
            viewport.right() - x - image.left(),
        ),
        delta.y.clamp(
            viewport.top() + y - image.bottom(),
            viewport.bottom() - y - image.top(),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn pan_moves_a_fullscreen_canvas_and_keeps_a_grabbable_edge() {
        let viewport = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        assert_eq!(
            clamp_pan(viewport, viewport, vec2(110.0, 75.0)),
            vec2(110.0, 75.0)
        );
        let moved = viewport.translate(clamp_pan(viewport, viewport, vec2(2000.0, -2000.0)));
        let visible = moved.intersect(viewport);
        let edge = padada_ui::layout::editor::PAN_VISIBLE_EDGE;
        assert_eq!(visible.size(), vec2(edge, edge));
    }
}
