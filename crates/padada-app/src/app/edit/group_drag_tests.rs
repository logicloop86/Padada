use egui::{pos2, Context};
use padada_core::{Pt, Tool};
use padada_ui::editor::{EditorAction, EditorFrame};

use crate::app::App;

#[test]
fn group_moves_after_marquee_reselect_overlap_and_modified_press() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(400, 300));
    let mut rect = |x: f32| {
        doc.create(
            Tool::Rect,
            vec![Pt::new(x, 60.0), Pt::new(x + 24.0, 90.0)],
            [255; 4],
            2.0,
            12.0,
        )
        .unwrap()
    };
    let a = rect(40.0);
    let b = rect(200.0);
    let middle = rect(120.0);
    app.doc = Some(doc);
    app.tool = Tool::Select;
    let frame = EditorFrame {
        actions: vec![],
        image_rect: egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 300.0)),
        spx: 1.0,
        pan_started: false,
        hand_button: None,
        action_bar: None,
        toolbar: None,
    };
    let tick = |app: &mut App, x, y, shift, button: Option<bool>| {
        let pos = pos2(x, y);
        let modifiers = egui::Modifiers {
            shift,
            ..Default::default()
        };
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::ModifiersChanged(modifiers));
        raw.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = button {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            });
        }
        ctx.run_ui(raw, |_| app.editor_input(&ctx, &frame))
            .textures_delta
            .clear();
    };
    tick(&mut app, 20.0, 45.0, false, Some(true));
    tick(&mut app, 240.0, 110.0, false, None);
    tick(&mut app, 240.0, 110.0, false, Some(false));
    assert_eq!(app.multi.len(), 3);
    // Remove the middle item, then start on the unselected item inside the group.
    tick(&mut app, 132.0, 75.0, true, Some(true));
    tick(&mut app, 132.0, 75.0, true, Some(false));
    app.apply_editor_actions(&ctx, vec![EditorAction::SetTool(Tool::Select)]);
    assert_eq!(app.multi, [a, b].into());
    tick(&mut app, 132.0, 75.0, false, Some(true));
    tick(&mut app, 150.0, 80.0, false, None);
    tick(&mut app, 152.0, 85.0, false, Some(false));
    // Keep Shift pressed while dragging a selected item. A click alone would remove it.
    tick(&mut app, 72.0, 85.0, true, Some(true));
    tick(&mut app, 92.0, 100.0, true, None);
    tick(&mut app, 92.0, 100.0, true, Some(false));
    // Starting directly on a member also preserves the group in text-tool mode.
    app.tool = Tool::Text;
    tick(&mut app, 92.0, 100.0, false, Some(true));
    tick(&mut app, 103.0, 109.0, false, None);
    tick(&mut app, 103.0, 109.0, false, Some(false));
    assert_eq!(app.multi, [a, b].into());
    let doc = app.doc.as_ref().unwrap();
    for (id, expected) in [
        (a, Pt::new(91.0, 94.0)),
        (b, Pt::new(251.0, 94.0)),
        (middle, Pt::new(120.0, 60.0)),
    ] {
        assert_eq!(doc.get(id).unwrap().points[0], expected);
    }
}

/// 选中画笔笔迹后，按住选中框里的空白也应能拖动；
/// 只点一下框内不能把选择清掉（旧实现会掉进框选，看起来就是「选中了却拖不动」）。
#[test]
fn drag_inside_selected_stroke_box_moves_it() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(400, 300));
    // C 形笔迹：墨迹只在左半圈，包围盒右半边是空白。
    let mut points = Vec::new();
    for i in 0..=24 {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 / 24.0 * std::f32::consts::PI;
        points.push(Pt::new(100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()));
    }
    let id = doc.create(Tool::Pen, points, [255; 4], 4.0, 12.0).unwrap();
    app.doc = Some(doc);
    app.tool = Tool::Select;
    app.selected = Some(id);
    app.multi.insert(id);
    let frame = EditorFrame {
        actions: vec![],
        image_rect: egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 300.0)),
        spx: 1.0,
        pan_started: false,
        hand_button: None,
        action_bar: None,
        toolbar: None,
    };
    let tick = |app: &mut App, x, y, button: Option<bool>| {
        let pos = pos2(x, y);
        let modifiers = egui::Modifiers::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = button {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            });
        }
        ctx.run_ui(raw, |_| app.editor_input(&ctx, &frame))
            .textures_delta
            .clear();
    };
    // (90,100) 在框内、离墨迹 40px：先点一下，选择必须还在。
    tick(&mut app, 90.0, 100.0, Some(true));
    tick(&mut app, 90.0, 100.0, Some(false));
    assert_eq!(app.selected, Some(id), "click inside the box must keep the selection");
    assert!(app.multi.contains(&id));
    // 再从框内空白拖 20px：整条笔迹跟走。
    tick(&mut app, 90.0, 100.0, Some(true));
    tick(&mut app, 110.0, 100.0, None);
    tick(&mut app, 110.0, 100.0, Some(false));
    assert_eq!(app.selected, Some(id));
    assert_eq!(
        app.doc.as_ref().unwrap().get(id).unwrap().points[0],
        Pt::new(120.0, 150.0)
    );
}

/// 选中画笔后，拖四角手柄要像矩形一样缩放整条笔迹。
#[test]
fn dragging_a_stroke_handle_scales_every_point() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(400, 300));
    let mut points = Vec::new();
    for i in 0..=24 {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 / 24.0 * std::f32::consts::PI;
        points.push(Pt::new(100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()));
    }
    let id = doc.create(Tool::Pen, points, [255; 4], 4.0, 12.0).unwrap();
    let before = doc.get(id).unwrap().bounds();
    app.doc = Some(doc);
    app.tool = Tool::Select;
    app.selected = Some(id);
    app.multi.insert(id);
    let frame = EditorFrame {
        actions: vec![],
        image_rect: egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 300.0)),
        spx: 1.0,
        pan_started: false,
        hand_button: None,
        action_bar: None,
        toolbar: None,
    };
    let tick = |app: &mut App, x, y, button: Option<bool>| {
        let pos = pos2(x, y);
        let modifiers = egui::Modifiers::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = button {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            });
        }
        ctx.run_ui(raw, |_| app.editor_input(&ctx, &frame))
            .textures_delta
            .clear();
    };
    // 左上角手柄在 bounds 外 3pt（selection_handles 的统一几何）。
    let handle = (before.x - 3.0, before.y - 3.0);
    tick(&mut app, handle.0, handle.1, Some(true));
    tick(&mut app, handle.0 - 20.0, handle.1 - 20.0, None);
    tick(&mut app, handle.0 - 20.0, handle.1 - 20.0, Some(false));
    let a = app.doc.as_ref().unwrap().get(id).unwrap();
    let after = a.bounds();
    assert!(after.w > before.w + 10.0, "width must grow: {before:?} -> {after:?}");
    assert!(after.h > before.h + 10.0, "height must grow: {before:?} -> {after:?}");
    assert_ne!(a.points[0], Pt::new(100.0, 150.0), "points must be remapped");
    assert_eq!(a.width, 4.0, "stroke width stays constant");
    assert_eq!(app.selected, Some(id));
}
