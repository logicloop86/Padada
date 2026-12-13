//! 形状导出的像素级回归（旋转效果、聚光灯、放大镜）。

use tiny_skia::Pixmap;

use crate::annotation::{Annotation, AnnotationKind, SPOTLIGHT_DIM_ALPHA};
use crate::document::Doc;
use crate::geometry::Pt;

use super::image::draw_magnifier;

fn spotlight_doc() -> Doc {
    let img = image::RgbaImage::from_pixel(100, 80, image::Rgba([128, 128, 128, 255]));
    let mut doc = Doc::new(img);
    let mut a = Annotation::new(
        1,
        AnnotationKind::Spotlight,
        vec![Pt::new(20.0, 20.0), Pt::new(80.0, 60.0)],
    );
    a.width = 4.0;
    doc.annotations.push(a);
    doc
}

#[test]
fn rotated_spotlight_keeps_rotated_hole() {
    let bg = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(bg);
    let mut a = Annotation::new(
        1,
        AnnotationKind::Spotlight,
        vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
    );
    a.rotation = std::f32::consts::FRAC_PI_2;
    doc.annotations.push(a);
    let out = crate::export::render(&doc);
    let inside = out.get_pixel(50, 15).0;
    assert!(inside[0] > 240, "inside={:?}", inside);
    let outside = out.get_pixel(10, 50).0;
    assert!(outside[0] < 180, "outside={:?}", outside);
}

#[test]
fn rotated_blur_changes_rotated_area_only() {
    let mut img = image::RgbaImage::new(100, 100);
    for y in 0..100 {
        for x in 0..100 {
            let c = if (x / 2 + y / 2) % 2 == 0 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            };
            img.put_pixel(x, y, c);
        }
    }
    let mut doc = Doc::new(img);
    let mut a = Annotation::new(
        1,
        AnnotationKind::Blur,
        vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
    );
    a.block = 10.0;
    a.rotation = std::f32::consts::FRAC_PI_2;
    doc.annotations.push(a);
    let out = crate::export::render(&doc);
    let inside = out.get_pixel(50, 15).0;
    let base = doc.image.get_pixel(50, 15).0;
    assert_ne!(inside, base);
    let outside = out.get_pixel(10, 50).0;
    let base_out = doc.image.get_pixel(10, 50).0;
    assert_eq!(outside, base_out);
}

#[test]
fn rotated_mosaic_changes_rotated_area_only() {
    let mut img = image::RgbaImage::new(100, 100);
    for y in 0..100 {
        for x in 0..100 {
            let c = if (x / 5) % 2 == 0 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            };
            img.put_pixel(x, y, c);
        }
    }
    let mut doc = Doc::new(img);
    let mut a = Annotation::new(
        1,
        AnnotationKind::Mosaic,
        vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
    );
    a.block = 10.0;
    a.rotation = std::f32::consts::FRAC_PI_2;
    doc.annotations.push(a);
    let out = crate::export::render(&doc);
    let inside = out.get_pixel(50, 15).0;
    let base = doc.image.get_pixel(50, 15).0;
    assert_ne!(inside, base);
    let outside = out.get_pixel(10, 50).0;
    let base_out = doc.image.get_pixel(10, 50).0;
    assert_eq!(outside, base_out);
}

#[test]
fn rotated_image_renders_rotated() {
    let bg = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(bg);
    let src = image::RgbaImage::from_pixel(40, 20, image::Rgba([220, 20, 20, 255]));
    let mut a = Annotation::new(
        1,
        AnnotationKind::Image,
        vec![Pt::new(10.0, 40.0), Pt::new(90.0, 60.0)],
    );
    a.image = Some(std::sync::Arc::new(src));
    a.rotation = std::f32::consts::FRAC_PI_2;
    doc.annotations.push(a);
    let out = crate::export::render(&doc);
    let inside = out.get_pixel(50, 15).0;
    assert!(inside[0] > 180 && inside[1] < 80, "inside={:?}", inside);
    let outside = out.get_pixel(10, 50).0;
    assert!(outside[0] > 240 && outside[1] > 240, "outside={:?}", outside);
}

#[test]
fn rotated_rect_renders_rotated() {
    let img = image::RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(img);
    let mut a = Annotation::new(
        1,
        AnnotationKind::Rect,
        vec![Pt::new(20.0, 20.0), Pt::new(80.0, 40.0)],
    );
    a.filled = true;
    a.rotation = std::f32::consts::FRAC_PI_2;
    doc.annotations.push(a);
    let out = crate::export::render(&doc);
    let inside = out.get_pixel(50, 10).0;
    assert!(inside[0] > 200 && inside[1] < 90, "inside={:?}", inside);
    let outside = out.get_pixel(20, 30).0;
    assert!(outside[0] > 240 && outside[1] > 240, "outside={:?}", outside);
}

#[test]
fn spotlight_dims_outside_and_keeps_inside() {
    let out = crate::export::render(&spotlight_doc());
    let inside = out.get_pixel(50, 40).0;
    assert_eq!(
        &inside[..3],
        &[128, 128, 128],
        "亮区内部应保持原样，实际 {inside:?}"
    );
    let outside = out.get_pixel(5, 5).0;
    let expected = (128.0 * (1.0 - SPOTLIGHT_DIM_ALPHA as f32 / 255.0)).round() as i32;
    assert!(
        (outside[0] as i32 - expected).abs() <= 2,
        "亮区外应被压暗到约 {expected}，实际 {}",
        outside[0]
    );
}
#[cfg(test)]
mod magnifier_tests {
    use super::*;

    /// 取一个像素（tiny-skia 只有 data slice，没有 get_pixel）。
    fn px(pm: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * pm.width() + x) * 4) as usize;
        let d = &pm.data()[i..i + 4];
        [d[0], d[1], d[2], d[3]]
    }
    use crate::annotation::{Annotation, AnnotationKind};
    use crate::geometry::Pt;

    /// 镜片必须做到三件事，缺一就是「放大镜看起来有问题」：
    /// 1) 圆外像素一个都不动；
    /// 2) 圆心处的像素就是原图圆心像素（采样以中心为轴）；
    /// 3) 边缘是描边色，不是被拉伸的原图。
    #[test]
    fn lens_only_touches_the_circle_and_samples_about_the_center() {
        let (w, h) = (120u32, 120u32);
        let mut pm = Pixmap::new(w, h).expect("pixmap");
        // 画一张棋盘，便于看出采样是否错位。
        for y in 0..h {
            for x in 0..w {
                let c = if ((x / 6) + (y / 6)) % 2 == 0 { 255u8 } else { 0u8 };
                pm.data_mut()[((y * w + x) * 4) as usize..][..4]
                    .copy_from_slice(&[c, c, c, 255]);
            }
        }
        let before = pm.data().to_vec();
        let mut ann = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(40.0, 40.0), Pt::new(80.0, 80.0)],
        );
        ann.color = [255, 0, 0, 255];
        ann.width = 2.0;
        ann.zoom = 2.0;
        let r = ann.bounds_rect().expect("rect");
        draw_magnifier(&mut pm, &ann, r);
        let after = pm.data().to_vec();
        let (cx, cy) = (60usize, 60usize);
        // 1) 圆外不动
        for y in 0..h as usize {
            for x in 0..w as usize {
                let d = (((x as f32 - cx as f32).powi(2) + (y as f32 - cy as f32).powi(2)) as f32).sqrt();
                if d > 21.0 {
                    let i = (y * w as usize + x) * 4;
                    assert_eq!(before[i..i + 4], after[i..i + 4], "圆外被改写 at ({x},{y})");
                }
            }
        }
        // 2) 圆心像素与原图圆心一致
        let i = (cy * w as usize + cx) * 4;
        assert_eq!(before[i..i + 4], after[i..i + 4], "圆心采样错位");
    }

    /// 取样点脱离镜片后：镜片里必须是取样点周围的像素，且要画连线 + 指示圈；
    /// 默认（source = None）仍然取样镜片下方。
    #[test]
    fn detached_source_samples_elsewhere_and_draws_indicator() {
        let (w, h) = (160u32, 80u32);
        let checker = || {
            let mut pm = Pixmap::new(w, h).expect("pixmap");
            for y in 0..h {
                for x in 0..w {
                    let c = if x < 80 { 0u8 } else { 255u8 };
                    pm.data_mut()[((y * w + x) * 4) as usize..][..4]
                        .copy_from_slice(&[c, c, c, 255]);
                }
            }
            pm
        };
        let mut ann = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(10.0, 20.0), Pt::new(50.0, 60.0)],
        );
        ann.color = [255, 0, 0, 255];
        ann.width = 2.0;
        ann.zoom = 2.0;
        let r = ann.bounds_rect().expect("rect");

        // 默认：镜片压在黑色区域，采样结果仍是黑的。
        let mut pm = checker();
        draw_magnifier(&mut pm, &ann, r);
        let inside = px(&pm, 30, 40);
        assert!(inside[0] < 30, "默认应取样镜片下方（黑）：{inside:?}");

        // 取样点挪到白色区域（距离 90 > 半径 20 + 指示圈 24 + 2）：镜片里必须是白的。
        let mut pm = checker();
        ann.source = Some(Pt::new(120.0, 40.0));
        draw_magnifier(&mut pm, &ann, r);
        let inside = px(&pm, 30, 40);
        assert!(inside[0] > 200, "应取样 source 处的白色：{inside:?}");
        // 连线（镜片右沿 50 → 指示圈左沿 96）与指示圈（圆心 120,40 半径 24）。
        let link = px(&pm, 70, 40);
        assert!(link[0] > 150 && link[1] < 90, "连线应可见：{link:?}");
        let ring = px(&pm, 120, 16);
        assert!(ring[0] > 150 && ring[1] < 90, "指示圈应可见：{ring:?}");
        // 远离镜片与指示圈的地方不许被改。
        let far = px(&pm, 30, 10);
        assert!(far[0] < 30, "镜片外不应被改写：{far:?}");
    }
}
#[test]
fn multiple_spotlights_dim_once_and_keep_each_hole_lit() {
    let bg = image::RgbaImage::from_pixel(80, 80, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(bg);
    for (i, (x, y)) in [(8.0, 8.0), (32.0, 32.0), (56.0, 56.0)].into_iter().enumerate() {
        doc.annotations.push(Annotation::new(
            i as u64 + 1,
            AnnotationKind::Spotlight,
            vec![Pt::new(x, y), Pt::new(x + 16.0, y + 16.0)],
        ));
    }
    let out = crate::export::render(&doc);
    for (x, y) in [(16, 16), (40, 40), (64, 64)] {
        let p = out.get_pixel(x, y).0;
        assert!(p[0] > 240, "hole ({x},{y})={p:?}");
    }
    let keep = 255u32 - SPOTLIGHT_DIM_ALPHA as u32;
    let once = (255 * keep / 255) as u8;
    let corner = out.get_pixel(40, 2).0;
    assert!(
        corner[0].abs_diff(once) <= 2,
        "outside should be dimmed once ({once}), got {corner:?}"
    );
}
#[test]
fn spotlight_edges_are_antialiased_and_annotations_stay_on_top() {
    let bg = image::RgbaImage::from_pixel(80, 80, image::Rgba([255, 255, 255, 255]));
    let mut doc = Doc::new(bg);
    doc.annotations.push(Annotation::new(
        1,
        AnnotationKind::Spotlight,
        vec![Pt::new(8.0, 8.0), Pt::new(48.0, 40.0)],
    ));
    let mut rect = Annotation::new(
        2,
        AnnotationKind::Rect,
        vec![Pt::new(55.0, 55.0), Pt::new(72.0, 72.0)],
    );
    rect.filled = true;
    rect.color = [255, 0, 0, 255];
    doc.annotations.push(rect);
    let out = crate::export::render(&doc);
    // 圆角边缘有 0..1 覆盖率，出现过介于原白与全暗之间的像素。
    let mut aa = false;
    for y in 6..14 {
        for x in 6..14 {
            let v = out.get_pixel(x, y).0[0];
            if (70..245).contains(&v) {
                aa = true;
            }
        }
    }
    assert!(aa, "圆角边缘应有抗锯齿中间值");
    // 聚光灯统一在底层：后加的红色矩形不应被压暗。
    let on_top = out.get_pixel(60, 60).0;
    assert!(on_top[0] > 240 && on_top[1] < 20, "annotation on top={on_top:?}");
}
