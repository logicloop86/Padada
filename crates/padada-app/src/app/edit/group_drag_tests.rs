use super::*;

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
