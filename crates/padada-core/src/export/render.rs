//! 整图光栅化入口。

use image::RgbaImage;
use tiny_skia::Pixmap;

use crate::document::Doc;

use super::shapes::draw_annotation;

/// 主入口：输出最终图片。
pub fn render(doc: &Doc) -> RgbaImage {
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

    for a in &doc.annotations {
        draw_annotation(&mut pixmap, a);
    }

    match pixmap.take() {
        data => RgbaImage::from_raw(w, h, data).unwrap_or_else(|| (*doc.image).clone()),
    }
}

