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
