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
        // 默认选择/标注，首帧可直接画/选；Space 临时抓手。
        self.hand_tool = false;
        // 新文档：上一轮拖动留下的叠加层 id 不再有意义。
        self.live_annotations.clear();
        self.live_bake_pending = false;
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

/// 平移量夹取：对齐 CapCap 的滚动视图——**画布边缘不许离开视口边缘**。
///
/// * 画面比视口大：可以滚到两端，但不能滚出空白（放大后查看细节就是这么用的）；
/// * 画面比视口小：可以挪动，但不能挪出窗口。
///
/// 两种情况其实是同一个区间（只是端点顺序相反），所以一个 min/max 就够，
/// 不再用旧实现那套「至少留 PAN_VISIBLE_EDGE 可抓」的经验值。
fn clamp_pan(image: Rect, viewport: Rect, delta: Vec2) -> Vec2 {
    let axis = |d: f32, a: f32, b: f32, lo: f32, hi: f32| {
        let (l, h) = ((lo - a).min(hi - b), (lo - a).max(hi - b));
        d.clamp(l, h)
    };
    vec2(
        axis(
            delta.x,
            image.left(),
            image.right(),
            viewport.left(),
            viewport.right(),
        ),
        axis(
            delta.y,
            image.top(),
            image.bottom(),
            viewport.top(),
            viewport.bottom(),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn pan_cannot_expose_blank_edges() {
        let viewport = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        // 画面和视口一样大：没有可藏的内容，不许移动。
        assert_eq!(clamp_pan(viewport, viewport, vec2(110.0, 75.0)), vec2(0.0, 0.0));
        // 画面比视口大 400×300：最多滚到两端，滚过头会被夹住。
        let image = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0));
        let p = clamp_pan(image, viewport, vec2(-9999.0, -9999.0));
        let moved = image.translate(p);
        // 滚到最左：画面右边缘贴住视口右边缘，左边多出的 400 留在窗口外。
        assert!((moved.right() - viewport.right()).abs() < 0.01);
        assert!((moved.left() + 400.0).abs() < 0.01);
        assert!((moved.bottom() - viewport.bottom()).abs() < 0.01);
        // 画面比视口小：可以挪，但不许挪出窗口。
        let small = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 150.0));
        let p = clamp_pan(small, viewport, vec2(9999.0, 9999.0));
        let moved = small.translate(p);
        assert!(moved.right() <= viewport.right() + 0.01);
        assert!(moved.bottom() <= viewport.bottom() + 0.01);
    }
}
