//! 编辑器光标：悬停在标注手柄/本体、截图绿框边沿、以及拖拽过程中时，
//! 给出对应的方向光标。绘制与命中一律复用 `padada_ui::editor` / `widgets`
//! 的同一份手柄几何，避免"画在这里、点在别处"。

use egui::{Context, CursorIcon as Icon, Pos2};
use padada_core::{AnnotationKind, Rect, Tool};
use padada_ui::editor::{self, EditorFrame};
use padada_ui::layout::editor::SELECTION_HIT as HIT;
use padada_ui::map::ImageMap;

use super::selection::selection_bounds;
use crate::app::{App, Drag};

/// 选中的标注落在四角手柄上时，返回手柄序号（0 左上 / 1 右上 / 2 右下 / 3 左下）。
/// 绘制（`paint_selection_box`）与命中必须共用 `editor::selection_handles` 这一份几何。
pub(super) fn corner(b: Rect, map: &ImageMap, p: Pos2) -> Option<usize> {
    editor::selection_handles(b, &|pt| map.to_screen(pt))
        .iter()
        .position(|h| h.distance(p) <= HIT)
}

/// 手柄序号 → 方向光标。0/2/4/6 是角（NW-SE / NE-SW），1/3/5/7 是边（竖直 / 水平）。
fn resize(handle: usize) -> Icon {
    match handle % 4 {
        0 => Icon::ResizeNwSe,
        1 => Icon::ResizeVertical,
        2 => Icon::ResizeNeSw,
        _ => Icon::ResizeHorizontal,
    }
}

/// 拖拽进行中的光标：移动类用 Move，缩放类按手柄给方向。
fn active(drag: &Drag) -> Option<Icon> {
    match drag {
        Drag::MovingSelection { .. } | Drag::MovingAnnotations { .. }
        | Drag::PendingSelectionDrag { .. } | Drag::MagnifierSource { .. } => Some(Icon::Move),
        Drag::ResizingLineEndpoint { .. } | Drag::BendingArrow { .. } => Some(Icon::Crosshair),
        Drag::ResizingSelection { handle, .. }
        | Drag::ResizingFrame { handle, .. }
        | Drag::ResizingShape { handle, .. }
        | Drag::ResizingText { handle, .. }
        | Drag::ResizingStroke { handle, .. }
        | Drag::ResizingGroup { handle, .. } => Some(resize(*handle)),
        _ => None,
    }
}

/// 以输入处理后的状态为准，按下当帧就反馈，释放当帧移除光环。
pub(in crate::app) fn show_drag_feedback(ctx: &Context, drag: &Drag) {
    if !ctx.input(|i| i.pointer.primary_down()) {
        return;
    }
    if let (Some(icon), Some(p)) = (active(drag), ctx.pointer_hover_pos()) {
        ctx.set_cursor_icon(icon);
        editor::paint_drag_indicator(&ctx.debug_painter(), p);
    }
}

pub(super) fn line_endpoint(a: &padada_core::Annotation, map: &ImageMap, p: Pos2) -> Option<usize> {
    if !matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
        return None;
    }
    a.points.iter().take(2).position(|pt| map.to_screen(*pt).distance(p) <= 8.0)
}

/// 指针是否落在绿框**边沿**（不含内区）以及边沿上对应哪种光标。
/// 内区返回 None（内区留给标注命中）；边沿上落在 8 个手柄之一给方向，其余给 Move。
fn frame_hit(r: egui::Rect, p: Pos2) -> Option<Icon> {
    if !r.expand(HIT).contains(p) || r.shrink(HIT).contains(p) {
        return None;
    }
    Some(frame_handle(r, p).map_or(Icon::Move, resize))
}

/// 绿框 8 个手柄的位置（与 `editor_frame_input` 的 `full.handles()` 同源）。
fn frame_handle(r: egui::Rect, p: Pos2) -> Option<usize> {
    padada_ui::widgets::selection_handle_points(r)
        .iter()
        .position(|h| h.distance(p) <= HIT)
}

impl App {
    /// 边缘光标总入口：返回 true 表示本帧已开始一次"拖动绿框边沿移动选区"的拖拽，
    /// 调用方应据此跳过后面的键盘/画布输入。
    ///
    /// 两类命中：
    /// 1. 标注手柄/本体：**只改光标**（返回 false），真正的拖拽仍交给 `editor_input`；
    /// 2. 截图绿框边沿：无选中标注且可微调时，8 个手柄交给 `editor_frame_input`
    ///    （`Drag::ResizingFrame`）缩放，手柄之间的边沿在这里起 `Drag::MovingSelection`。
    pub(super) fn edge_cursor(
        &mut self,
        ctx: &Context,
        frame: &EditorFrame,
        capture: Option<ImageMap>,
        rotation: Option<Pos2>,
    ) -> bool {
        let Some(p) = ctx.pointer_hover_pos() else {
            return false;
        };
        if !matches!(self.drag, Drag::None)
            || self.text_editor.is_some()
            || self.eyedropper
            || frame.over_action_controls(p)
            || self.beautify_panel_rect.is_some_and(|r| r.contains(p))
            || rotation.is_some_and(|h| h.distance(p) <= 9.0)
        {
            return false;
        }
        let r = frame.image_rect;
        let map = ImageMap::new(r.min, frame.spx);
        let additive = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
        // 1) 标注手柄 / 本体：只给光标，不消费按下。
        if !self.hand_tool && r.contains(p) && !additive {
            if let Some(doc) = self.doc.as_ref() {
                let ip = map.to_image(p);
                let group = self.multi.len() > 1;
                if !group && self.selected.and_then(|id| doc.get(id))
                    .is_some_and(|a| line_endpoint(a, &map, p).is_some() || self.bend_start(&map, p).is_some())
                {
                    ctx.set_cursor_icon(Icon::PointingHand);
                    return false;
                }
                let bounds = if group {
                    self.multi_bounds(doc)
                } else {
                    self.selected.and_then(|id| doc.get(id)).and_then(|a| {
                        (a.kind.is_area()
                            || matches!(
                                a.kind,
                                AnnotationKind::Pen
                                    | AnnotationKind::Highlighter
                                    | AnnotationKind::Text(_)
                            ))
                        .then(|| a.bounds())
                    })
                };
                if let Some(b) = bounds {
                    if self.tool == Tool::Select
                        || (group && b.contains(ip))
                        || self.tool == Tool::Text
                            && self
                                .selected
                                .and_then(|id| doc.get(id))
                                .is_some_and(|a| matches!(a.kind, AnnotationKind::Text(_)))
                    {
                        if let Some(index) = corner(b, &map, p) {
                            ctx.set_cursor_icon(resize(index * 2));
                            return false;
                        }
                    }
                }
                if (group && bounds.is_some_and(|b| b.contains(ip)))
                    || self.tool == Tool::Select
                        && (selection_bounds(doc, &self.multi)
                            .is_some_and(|b| b.expand(4.0 / map.scale.max(0.001)).contains(ip))
                            || doc.hit_test(ip, 4.0 / map.scale).is_some())
                {
                    // Windows 将 Grab / Grabbing / Move 都映射为同一个四向箭头。
                    ctx.set_cursor_icon(Icon::PointingHand);
                    return false;
                }
            }
        }
        // 2) 截图绿框边沿：仅在"无选中标注、可微调、且冻结帧还在"时生效。
        if !self.frame_adjustable() {
            return false;
        }
        let (Some(original), Some(map), Some(icon)) = (self.selection, capture, frame_hit(r, p)) else {
            return false;
        };
        if self.frozen.is_none() {
            return false;
        }
        ctx.set_cursor_icon(icon);
        if !ctx.input(|i| i.pointer.primary_pressed()) {
            return false;
        }
        // 手柄位置的缩放交给 editor_frame_input（同一几何的 ResizingFrame），
        // 这里只处理手柄之间的边沿：拖边沿 = 移动整块选区。
        if frame_handle(r, p).is_some() {
            return false;
        }
        self.drag = Drag::MovingSelection {
            grab: map.to_image(p),
            original,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    use padada_core::{Pt, Rect as CRect};

    fn frame(min: Pos2, max: Pos2) -> egui::Rect {
        egui::Rect::from_min_max(min, max)
    }

    #[test]
    fn border_only_and_directional_handles() {
        let r = frame(pos2(10., 10.), pos2(210., 110.));
        // 内区不是边沿（内区留给标注 / 框选）。
        assert_eq!(frame_hit(r, r.center()), None);
        // 上边沿的中间段（不在手柄上）→ 移动。
        assert_eq!(frame_hit(r, pos2(50., 10.)), Some(Icon::Move));
        // 边中手柄：左右 → 水平缩放，上下 → 竖直缩放。
        assert_eq!(frame_hit(r, r.left_center()), Some(Icon::ResizeHorizontal));
        assert_eq!(frame_hit(r, r.center_top()), Some(Icon::ResizeVertical));
        // 四角手柄。
        assert_eq!(frame_hit(r, r.left_top()), Some(Icon::ResizeNwSe));
        assert_eq!(frame_hit(r, r.right_top()), Some(Icon::ResizeNeSw));
        // 超出边沿 7pt 之外不命中。
        assert_eq!(frame_hit(r, pos2(50., -20.)), None);
    }

    #[test]
    fn active_cursor_matches_drag_mode() {
        let one = CRect::new(0.0, 0.0, 1.0, 1.0);
        assert_eq!(active(&Drag::None), None);
        assert_eq!(
            active(&Drag::MovingAnnotations { ids: vec![1], last: Pt::ZERO }),
            Some(Icon::Move)
        );
        assert_eq!(
            active(&Drag::MovingSelection { grab: Pt::ZERO, original: one }),
            Some(Icon::Move)
        );
        assert_eq!(
            active(&Drag::ResizingSelection { handle: 0, original: one }),
            Some(Icon::ResizeNwSe)
        );
        assert_eq!(
            active(&Drag::ResizingSelection { handle: 1, original: one }),
            Some(Icon::ResizeVertical)
        );
        assert_eq!(
            active(&Drag::ResizingShape { id: 7, handle: 2, original: one }),
            Some(Icon::ResizeNeSw)
        );
        // 绿框手柄 5 = 底边中点 → 竖直缩放。
        assert_eq!(
            active(&Drag::ResizingFrame { handle: 5, original: one }),
            Some(Icon::ResizeVertical)
        );
        // 文字缩放手柄 4 = 右下角 → NW-SE。
        assert_eq!(
            active(&Drag::ResizingText {
                handle: 4,
                id: 9,
                font0: 12.0,
                fixed: Pt::ZERO,
                start_dist: 10.0,
            }),
            Some(Icon::ResizeNwSe)
        );
    }

    #[test]
    fn corner_hit_follows_image_map_scale() {
        let b = CRect::new(10.0, 20.0, 100.0, 60.0);
        // 图像像素 → 屏幕点：原点 (5,7)，每像素 2 点。手柄几何必须按同一张图算。
        let map = ImageMap::new(pos2(5.0, 7.0), 2.0);
        let handles = editor::selection_handles(b, &|pt| map.to_screen(pt));
        for (i, h) in handles.iter().enumerate() {
            assert_eq!(corner(b, &map, *h), Some(i), "第 {i} 个角应命中");
        }
        // 框中心离四角都很远，不命中。
        let c = map.to_screen(Pt::new(b.x + b.w / 2.0, b.y + b.h / 2.0));
        assert_eq!(corner(b, &map, c), None);
    }
}

#[test]
fn frame_and_annotation_share_feedback_until_release() {
    use egui::{Event, PointerButton, RawInput, pos2};
    let original = Rect::new(10., 10., 100., 50.);
    let pos = pos2(60., 10.);
    for (drag, icon) in [
        (Drag::MovingSelection { grab: padada_core::Pt::ZERO, original }, Icon::Move),
        (Drag::ResizingFrame { handle: 1, original }, Icon::ResizeVertical),
        (Drag::ResizingSelection { handle: 3, original }, Icon::ResizeHorizontal),
        (Drag::MovingAnnotations { ids: vec![1], last: padada_core::Pt::ZERO }, Icon::Move),
    ] {
        let ctx = Context::default();
        for pressed in [true, false] {
            let mut raw = RawInput::default();
            raw.events.push(Event::PointerMoved(pos));
            raw.events.push(Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Default::default(),
            });
            let mut out = ctx.run_pass(raw, |ctx| show_drag_feedback(ctx, &drag));
            out.textures_delta.clear();
            assert_eq!(out.platform_output.cursor_icon, if pressed { icon } else { Icon::Default });
            let rings = out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::Circle(_))).count();
            assert_eq!(rings, if pressed { 2 } else { 0 });
        }
    }
}
