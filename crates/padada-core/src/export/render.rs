//! 整图光栅化入口。

use image::RgbaImage;
use tiny_skia::Pixmap;

use crate::document::Doc;
use crate::AnnotationKind;

use super::shapes::{draw_annotation, draw_spotlights};

/// 主入口：输出最终图片。
pub fn render(doc: &Doc) -> RgbaImage {
    render_excluding(doc, &[])
}

/// 与 render 相同，但跳过 skip 里的标注。
///
/// 拖动中的标注由 UI 用矢量叠加实时绘制。烘焙纹理必须把这一组排除：
/// 否则纹理里还留着它**旧位置**的像素，叠加层又在新位置画一遍，
/// 拖动时看到的就是一条拖不走的双影。
pub fn render_excluding(doc: &Doc, skip: &[u64]) -> RgbaImage {
    let (w, h) = doc.size();
    if w == 0 || h == 0 {
        return (*doc.image).clone();
    }
    let Some(size) = tiny_skia::IntSize::from_wh(w, h) else {
        return (*doc.image).clone();
    };
    let mut pixmap = match Pixmap::from_vec(doc.image.as_raw().clone(), size) {
        Some(p) => p,
        None => return (*doc.image).clone(),
    };

    let mut spotlights_done = false;
    for a in &doc.annotations {
        if skip.contains(&a.id) {
            continue;
        }
        if matches!(a.kind, AnnotationKind::Spotlight) {
            if !spotlights_done {
                let spots: Vec<&crate::annotation::Annotation> = doc
                    .annotations
                    .iter()
                    .filter(|s| !skip.contains(&s.id))
                    .filter(|s| matches!(s.kind, AnnotationKind::Spotlight))
                    .collect();
                draw_spotlights(&mut pixmap, &spots);
                spotlights_done = true;
            }
            continue;
        }
        draw_annotation(&mut pixmap, a);
    }

    match pixmap.take() {
        data => RgbaImage::from_raw(w, h, data).unwrap_or_else(|| (*doc.image).clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::{render, render_excluding};
    use crate::{Doc, Pt, Tool};

    /// 8×8 透明底 + 左上红块 + 右下蓝块。
    fn doc_with_two_blocks() -> (Doc, u64, u64) {
        let base = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0]));
        let mut doc = Doc::new(base);
        let red = doc
            .create(
                Tool::Rect,
                vec![Pt::new(0.0, 0.0), Pt::new(4.0, 4.0)],
                [255, 0, 0, 255],
                1.0,
                10.0,
            )
            .expect("rect");
        let blue = doc
            .create(
                Tool::Rect,
                vec![Pt::new(4.0, 4.0), Pt::new(8.0, 8.0)],
                [0, 0, 255, 255],
                1.0,
                10.0,
            )
            .expect("rect");
        if let Some(a) = doc.get_mut(red) {
            a.filled = true;
        }
        if let Some(a) = doc.get_mut(blue) {
            a.filled = true;
        }
        (doc, red, blue)
    }

    fn pixel(img: &image::RgbaImage, x: u32, y: u32) -> [u8; 4] {
        img.get_pixel(x, y).0
    }

    #[test]
    fn skipping_an_annotation_removes_it_from_the_raster() {
        let (doc, red, _blue) = doc_with_two_blocks();
        let full = render(&doc);
        assert_eq!(pixel(&full, 2, 2), [255, 0, 0, 255]);
        assert_eq!(pixel(&full, 6, 6), [0, 0, 255, 255]);

        let without_red = render_excluding(&doc, &[red]);
        assert_eq!(pixel(&without_red, 2, 2), [0, 0, 0, 0], "被跳过的红块应留空");
        assert_eq!(pixel(&without_red, 6, 6), [0, 0, 255, 255], "其它标注必须照常画");
    }

    #[test]
    fn empty_skip_list_matches_plain_render() {
        let (doc, _, _) = doc_with_two_blocks();
        assert_eq!(render(&doc).as_raw(), render_excluding(&doc, &[]).as_raw());
    }

    #[test]
    fn unknown_skip_id_changes_nothing() {
        let (doc, _, _) = doc_with_two_blocks();
        assert_eq!(
            render(&doc).as_raw(),
            render_excluding(&doc, &[u64::MAX]).as_raw()
        );
    }
}

