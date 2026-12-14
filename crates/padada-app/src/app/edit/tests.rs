//! 预览烘焙 / 叠加层 / 多选拖拽的回归测试。

    use super::preview::{overlay_annotations, plan_preview_bake, PreviewBake};

    fn plan(
        dirty: bool,
        live: bool,
        live_pending: bool,
        has_pending: bool,
        effect: bool,
        busy: bool,
        idle: bool,
    ) -> PreviewBake {
        plan_preview_bake(dirty, live, live_pending, has_pending, effect, busy, idle)
    }

    #[test]
    fn dragging_a_baked_annotation_does_not_rebake() {
        // 核心回归：移动已画好的标注时 n == baked、preview_dirty 每帧为真，
        // 但纹理一帧都不许再烘（否则就是"移动特别卡"）。
        assert_eq!(plan(true, true, false, false, false, false, false), PreviewBake::Skip);
        assert_eq!(plan(true, true, false, false, false, true, false), PreviewBake::Skip);
    }

    #[test]
    fn entering_and_leaving_the_drag_bakes_exactly_once() {
        // 进入拖动：把标注从纹理里拿掉；退出：烘回去。
        assert_eq!(plan(false, true, true, false, false, false, false), PreviewBake::Now);
        assert_eq!(plan(false, false, true, false, false, false, false), PreviewBake::Now);
    }

    #[test]
    fn drawing_a_new_annotation_still_defers_until_idle() {
        assert_eq!(plan(true, false, false, true, false, true, false), PreviewBake::Defer);
        assert_eq!(plan(true, false, false, true, false, false, true), PreviewBake::Defer);
        assert_eq!(plan(true, false, false, true, false, false, false), PreviewBake::Now);
    }

    #[test]
    fn effects_bake_immediately() {
        assert_eq!(plan(true, false, false, true, true, true, true), PreviewBake::Now);
    }

    #[test]
    fn clean_texture_is_a_noop() {
        assert_eq!(plan(false, false, false, false, false, false, false), PreviewBake::Skip);
    }

    #[test]
    fn additive_selection_survives_a_drag_on_any_member() {
        let mut members = std::collections::BTreeSet::new();
        let mut selected = Some(1);
        super::selection::select_for_drag(&mut members, &mut selected, 2, true);
        super::selection::select_for_drag(&mut members, &mut selected, 3, true);
        super::selection::select_for_drag(&mut members, &mut selected, 1, false);
        assert_eq!(members, [1, 2, 3].into());
        super::selection::select_for_drag(&mut members, &mut selected, 1, true);
        assert_eq!(members, [2, 3].into());
        assert_eq!(selected, Some(2));
        super::selection::select_for_drag(&mut members, &mut selected, 4, false);
        assert_eq!(members, [4].into());
    }

    fn doc_with_three_rects() -> (padada_core::Doc, Vec<u64>) {
        use padada_core::{Pt, Tool};
        let base = image::RgbaImage::from_pixel(32, 32, image::Rgba([0, 0, 0, 0]));
        let mut doc = padada_core::Doc::new(base);
        let mut ids = Vec::new();
        for i in 0..3u32 {
            let x = i as f32 * 8.0;
            ids.push(
                doc.create(
                    Tool::Rect,
                    vec![Pt::new(x, 0.0), Pt::new(x + 4.0, 4.0)],
                    [255, 0, 0, 255],
                    1.0,
                    10.0,
                )
                .expect("rect"),
            );
        }
        (doc, ids)
    }

    #[test]
    fn moved_shapes_can_reuse_background_until_a_pixel_effect_is_added() {
        use crate::app::output::vector_shape_preview;
        let (mut doc, ids) = doc_with_three_rects();
        doc.get_mut(ids[0]).unwrap().move_by(8.0, 4.0);
        assert!(vector_shape_preview(&doc));
        assert_eq!(overlay_annotations(&doc, 0, &[ids[0]]).len(), ids.len());
        doc.get_mut(ids[1]).unwrap().kind = padada_core::AnnotationKind::Blur;
        assert!(!vector_shape_preview(&doc));
    }

    #[test]
    fn preview_caps_combined_pen_work_and_bakes_effects() {
        use crate::app::output::vector_shape_preview;
        let (mut doc, ids) = doc_with_three_rects();
        for id in &ids[..2] {
            let a = doc.get_mut(*id).unwrap();
            a.kind = padada_core::AnnotationKind::Pen;
            a.sketch = false;
            a.points.resize(128, padada_core::Pt::new(1., 2.));
        }
        assert!(vector_shape_preview(&doc));
        doc.get_mut(ids[1]).unwrap().points.push(padada_core::Pt::new(3., 4.));
        assert!(!vector_shape_preview(&doc));
        doc.get_mut(ids[1]).unwrap().points.pop();
        doc.get_mut(ids[0]).unwrap().sketch = true;
        assert!(!vector_shape_preview(&doc));
    }

    #[test]
    fn live_annotations_are_drawn_as_overlay_even_when_baked() {
        let (doc, ids) = doc_with_three_rects();
        // 三条都已烘进纹理，但第二条正在拖动 → 叠加层只画它（否则旧位置有残影）。
        let got: Vec<u64> = overlay_annotations(&doc, 3, &[ids[1]])
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(got, vec![ids[1]]);
    }

    #[test]
    fn overlay_keeps_document_order_and_never_duplicates() {
        let (doc, ids) = doc_with_three_rects();
        // 后缀从第 1 条开始 + 第 0 条正在拖动：三条都要画，且按文档顺序。
        let got: Vec<u64> = overlay_annotations(&doc, 1, &[ids[0]])
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(got, vec![ids[0], ids[1], ids[2]]);
    }

    #[test]
    fn baked_texture_without_live_has_nothing_to_overlay() {
        let (doc, _) = doc_with_three_rects();
        assert!(overlay_annotations(&doc, 3, &[]).is_empty());
        // baked 大于标注数也不能越界。
        assert!(overlay_annotations(&doc, 99, &[]).is_empty());
    }

    #[test]
    fn spotlight_drafts_and_moves_share_one_mask_even_with_mosaic() {
        use padada_core::{export, Doc, Pt, Tool};
        let ctx = egui::Context::default();
        let mut app = crate::app::App::new(&ctx, None, None, None);
        let white = image::Rgba([255; 4]);
        app.doc = Some(Doc::new(image::RgbaImage::from_pixel(160, 80, white)));
        let add = |doc: &mut Doc, tool, x| {
            doc.create(
                tool,
                vec![Pt::new(x, 10.), Pt::new(x + 30., 40.)],
                [255; 4],
                2.,
                12.,
            ).unwrap()
        };
        let first = add(app.doc.as_mut().unwrap(), Tool::Spotlight, 10.);
        app.rebuild_preview(&ctx);
        assert_eq!(app.baked, 0);
        let dim = *export::render(app.doc.as_ref().unwrap()).get_pixel(0, 0);
        assert_ne!(dim, white);
        let second = add(app.doc.as_mut().unwrap(), Tool::Spotlight, 50.);
        app.active_id = Some(second);
        app.rebuild_preview(&ctx);
        assert_eq!(app.baked, 0);
        app.active_id = None;
        add(app.doc.as_mut().unwrap(), Tool::Mosaic, 125.);
        app.rebuild_preview(&ctx);
        assert_eq!(app.baked, 3);
        let third = add(app.doc.as_mut().unwrap(), Tool::Spotlight, 90.);
        for moving in [false, true] {
            if moving {
                app.live_annotations.push(first);
                app.doc.as_mut().unwrap().get_mut(first).unwrap().move_by(0., 5.);
            } else {
                app.active_id = Some(third);
            }
            app.rebuild_preview(&ctx);
            let doc = app.doc.as_ref().unwrap();
            let overlay = overlay_annotations(doc, app.baked, &app.preview_excluded);
            assert_eq!(overlay.iter().map(|a| a.id).collect::<Vec<_>>(), [first, second, third]);
            let base = export::render_excluding(doc, &app.preview_excluded);
            assert_eq!(*base.get_pixel(0, 0), white);
            app.live_annotations.clear();
            app.active_id = None;
            app.rebuild_preview(&ctx);
            assert!(app.preview_excluded.is_empty());
            let result = export::render(app.doc.as_ref().unwrap());
            assert_eq!(*result.get_pixel(0, 0), dim);
            for x in [25, 65, 105] {
                assert_eq!(*result.get_pixel(x, 25), white);
            }
        }
    }

// ---------------------------------------------------------------------------
// 右键删除菜单
// ---------------------------------------------------------------------------

fn editor_frame_200x120() -> padada_ui::editor::EditorFrame {
    padada_ui::editor::EditorFrame {
        actions: Vec::new(),
        image_rect: egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 120.0)),
        spx: 1.0,
        pan_started: false,
        hand_button: None,
        action_bar: None,
        toolbar: None,
    }
}

fn rect_at(doc: &mut padada_core::Doc, x: f32, y: f32, w: f32, h: f32) -> u64 {
    use padada_core::{Pt, Tool};
    doc.create(
        Tool::Rect,
        vec![Pt::new(x, y), Pt::new(x + w, y + h)],
        [255, 0, 0, 255],
        2.0,
        12.0,
    )
    .expect("rect")
}

#[test]
fn right_click_hits_inside_selected_bounds_only() {
    let ctx = egui::Context::default();
    let mut app = crate::app::App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(200, 120));
    let id = rect_at(&mut doc, 20.0, 20.0, 40.0, 30.0);
    app.doc = Some(doc);
    app.selected = Some(id);
    app.multi.insert(id);
    let frame = editor_frame_200x120();

    // 选中标注本体 → 可以删。
    assert_eq!(
        app.delete_menu_anchor(&frame, egui::pos2(40.0, 35.0)),
        Some(egui::pos2(40.0, 35.0))
    );
    // 包围盒外的空白 → 不弹。
    assert_eq!(
        app.delete_menu_anchor(&frame, egui::pos2(120.0, 100.0)),
        None
    );
    // 画布外 → 不弹。
    assert_eq!(app.delete_menu_anchor(&frame, egui::pos2(-2.0, 35.0)), None);
    // 浮动工具条压在点上 → 不弹。
    let mut covered = editor_frame_200x120();
    covered.action_bar = Some(egui::Rect::from_min_size(
        egui::pos2(30.0, 30.0),
        egui::vec2(40.0, 20.0),
    ));
    assert_eq!(
        app.delete_menu_anchor(&covered, egui::pos2(40.0, 35.0)),
        None
    );

    // 没有选中 → 不弹。
    app.selected = None;
    app.multi.clear();
    assert_eq!(app.delete_menu_anchor(&frame, egui::pos2(40.0, 35.0)), None);
}

#[test]
fn right_click_on_any_member_or_gap_of_multi_selection_opens() {
    let ctx = egui::Context::default();
    let mut app = crate::app::App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(200, 120));
    let a = rect_at(&mut doc, 10.0, 10.0, 20.0, 20.0);
    let b = rect_at(&mut doc, 110.0, 10.0, 20.0, 20.0);
    // 第三块故意落在 a/b 联合包围盒内部，且在上层：点到它不算多选成员。
    let other = rect_at(&mut doc, 60.0, 10.0, 15.0, 20.0);
    app.doc = Some(doc);
    app.selected = Some(a);
    app.multi = [a, b].into();
    let frame = editor_frame_200x120();

    // 任选一个成员都能删。
    assert!(
        app.delete_menu_anchor(&frame, egui::pos2(20.0, 20.0))
            .is_some()
    );
    assert!(
        app.delete_menu_anchor(&frame, egui::pos2(120.0, 20.0))
            .is_some()
    );
    // 成员之间真正的空白（两侧都不在 4px 命中容差内）也能删。
    assert!(
        app.delete_menu_anchor(&frame, egui::pos2(45.0, 20.0))
            .is_some()
    );
    // 包围盒内的非成员标注：不删当前选择。
    assert_eq!(
        app.doc
            .as_ref()
            .unwrap()
            .hit_test(padada_core::Pt::new(65.0, 20.0), 0.0),
        Some(other)
    );
    assert_eq!(
        app.delete_menu_anchor(&frame, egui::pos2(65.0, 20.0)),
        None
    );
    // 联合包围盒之外 → 不弹。
    assert_eq!(
        app.delete_menu_anchor(&frame, egui::pos2(160.0, 100.0)),
        None
    );
}

#[test]
fn delete_selected_removes_all_members_and_undo_restores_them() {
    use padada_ui::editor::EditorAction;
    let ctx = egui::Context::default();
    let mut app = crate::app::App::new(&ctx, None, None, None);
    let mut doc = padada_core::Doc::new(image::RgbaImage::new(200, 120));
    let a = rect_at(&mut doc, 10.0, 10.0, 20.0, 20.0);
    let b = rect_at(&mut doc, 60.0, 10.0, 20.0, 20.0);
    app.doc = Some(doc);
    app.selected = Some(a);
    app.multi = [a, b].into();

    app.apply_editor_actions(&ctx, vec![EditorAction::DeleteSelected]);
    let doc = app.doc.as_ref().unwrap();
    assert!(doc.annotations.is_empty(), "多选删除必须一次删掉全部成员");
    assert!(doc.get(a).is_none());
    assert!(doc.get(b).is_none());
    assert!(app.selected.is_none());
    assert!(app.multi.is_empty());
    assert!(app.preview_dirty);

    app.apply_editor_actions(&ctx, vec![EditorAction::Undo]);
    let doc = app.doc.as_ref().unwrap();
    assert_eq!(doc.annotations.len(), 2, "删除必须可撤销");
    assert!(doc.get(a).is_some());
    assert!(doc.get(b).is_some());
}
