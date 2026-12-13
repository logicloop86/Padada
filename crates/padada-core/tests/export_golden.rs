//! 导出光栅化回归：一张覆盖全部 13 种标注的文档，与入库基准逐像素比对。
//!
//! 基准文件：`tests/fixtures/export_golden_13_annotations_640x480.png`
//!
//! 重新生成基准（只在确认产品行为有意变化后）：
//! ```text
//! PADADA_UPDATE_EXPORT_GOLDEN=1 cargo test -p padada-core --test export_golden -- --nocapture
//! ```
//! 字体固定用 `epaint_default_fonts::HACK_REGULAR`（MIT/BSD 许可，随 Cargo 依赖提供，
//! 不入库），保证 Linux/macOS/Windows 上文字栅格结果一致。

use std::path::PathBuf;
use std::sync::Arc;

use padada_core::annotation::Annotation;
use padada_core::document::Doc;
use padada_core::export::{init_fonts, render};
use padada_core::geometry::Pt;
use padada_core::AnnotationKind;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/export_golden_13_annotations_640x480.png")
}

fn ann(id: u64, kind: AnnotationKind, points: Vec<Pt>) -> Annotation {
    Annotation::new(id, kind, points)
}

fn base_image() -> image::RgbaImage {
    let (w, h) = (640u32, 480u32);
    let mut img = image::RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let r = (x * 255 / w) as u8;
            let g = (y * 255 / h) as u8;
            let b = if (x / 40 + y / 40) % 2 == 0 { 200 } else { 80 };
            img.put_pixel(x, y, image::Rgba([r, g, b, 255]));
        }
    }
    img
}

fn golden_doc() -> Doc {
    let mut doc = Doc::new(base_image());

    let mut a = ann(1, AnnotationKind::Rect, vec![Pt::new(40.0, 40.0), Pt::new(180.0, 120.0)]);
    a.filled = true;
    a.corner = 12.0;
    a.rotation = 0.3;
    a.color = [0, 128, 255, 255];
    doc.annotations.push(a);

    let mut a = ann(2, AnnotationKind::Rect, vec![Pt::new(200.0, 40.0), Pt::new(320.0, 110.0)]);
    a.dash = true;
    doc.annotations.push(a);

    let mut a = ann(3, AnnotationKind::Ellipse, vec![Pt::new(340.0, 30.0), Pt::new(470.0, 130.0)]);
    a.filled = true;
    a.color = [255, 140, 0, 255];
    doc.annotations.push(a);

    let mut a = ann(4, AnnotationKind::Ellipse, vec![Pt::new(480.0, 30.0), Pt::new(610.0, 130.0)]);
    a.dash = true;
    a.rotation = -0.4;
    doc.annotations.push(a);

    let mut a = ann(5, AnnotationKind::Line, vec![Pt::new(40.0, 160.0), Pt::new(200.0, 220.0)]);
    a.dash = true;
    doc.annotations.push(a);

    let mut a = ann(6, AnnotationKind::Line, vec![Pt::new(220.0, 160.0), Pt::new(380.0, 230.0)]);
    a.bend = 30.0;
    a.width = 6.0;
    doc.annotations.push(a);

    let a = ann(7, AnnotationKind::Arrow, vec![Pt::new(40.0, 260.0), Pt::new(180.0, 300.0)]);
    doc.annotations.push(a);

    let mut a = ann(8, AnnotationKind::Arrow, vec![Pt::new(200.0, 250.0), Pt::new(350.0, 330.0)]);
    a.bend = -40.0;
    a.dash = true;
    doc.annotations.push(a);

    let mut a = ann(
        9,
        AnnotationKind::Pen,
        vec![
            Pt::new(380.0, 250.0),
            Pt::new(400.0, 280.0),
            Pt::new(430.0, 255.0),
            Pt::new(460.0, 300.0),
        ],
    );
    a.sketch = true;
    a.width = 4.0;
    doc.annotations.push(a);

    let mut a = ann(
        10,
        AnnotationKind::Highlighter,
        vec![Pt::new(40.0, 330.0), Pt::new(180.0, 330.0), Pt::new(180.0, 340.0)],
    );
    a.width = 8.0;
    doc.annotations.push(a);

    let mut a = ann(11, AnnotationKind::Mosaic, vec![Pt::new(40.0, 360.0), Pt::new(180.0, 430.0)]);
    a.block = 12.0;
    a.rotation = 0.2;
    doc.annotations.push(a);

    let mut a = ann(12, AnnotationKind::Blur, vec![Pt::new(200.0, 360.0), Pt::new(340.0, 430.0)]);
    a.block = 10.0;
    doc.annotations.push(a);

    let mut a = ann(13, AnnotationKind::Spotlight, vec![Pt::new(360.0, 340.0), Pt::new(480.0, 440.0)]);
    a.rotation = 0.25;
    doc.annotations.push(a);

    let mut a = ann(14, AnnotationKind::Magnifier, vec![Pt::new(500.0, 340.0), Pt::new(580.0, 420.0)]);
    a.zoom = 2.5;
    a.source = Some(Pt::new(300.0, 200.0));
    a.width = 4.0;
    a.color = [255, 0, 0, 255];
    doc.annotations.push(a);

    let mut a = ann(15, AnnotationKind::Image, vec![Pt::new(380.0, 60.0), Pt::new(480.0, 140.0)]);
    let src = image::RgbaImage::from_pixel(40, 30, image::Rgba([220, 20, 20, 200]));
    a.image = Some(Arc::new(src));
    a.rotation = 0.5;
    doc.annotations.push(a);

    // 只使用 ASCII：基准字体是 Hack（无 CJK 字形）。
    let mut a = ann(
        16,
        AnnotationKind::Text("Padada 123".into()),
        vec![Pt::new(210.0, 80.0)],
    );
    a.font_size = 30.0;
    a.bold = true;
    a.outline = true;
    a.rotation = 0.1;
    doc.annotations.push(a);

    let a = ann(17, AnnotationKind::Number(7), vec![Pt::new(500.0, 200.0)]);
    doc.annotations.push(a);

    doc
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[test]
fn export_matches_golden_13_annotations() {
    init_fonts(Some(epaint_default_fonts::HACK_REGULAR), None, None);
    let out = render(&golden_doc());
    let path = fixture_path();

    if std::env::var_os("PADADA_UPDATE_EXPORT_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        out.save(&path).unwrap();
        eprintln!("基准已写入 {}（{} 字节）", path.display(), std::fs::metadata(&path).unwrap().len());
        return;
    }

    let golden = image::open(&path)
        .unwrap_or_else(|e| panic!("读不到基准 {}：{e}", path.display()))
        .to_rgba8();
    assert_eq!(
        out.dimensions(),
        golden.dimensions(),
        "尺寸不一致：输出 {:?}，基准 {:?}",
        out.dimensions(),
        golden.dimensions()
    );
    let (mut diff_count, mut first_diff) = (0usize, None);
    for (i, (a, b)) in out.as_raw().chunks(4).zip(golden.as_raw().chunks(4)).enumerate() {
        if a != b {
            diff_count += 1;
            if first_diff.is_none() {
                let x = (i as u32) % out.width();
                let y = (i as u32) / out.width();
                first_diff = Some((x, y, [a[0], a[1], a[2], a[3]], [b[0], b[1], b[2], b[3]]));
            }
        }
    }
    if diff_count > 0 {
        let (x, y, got, want) = first_diff.unwrap();
        panic!(
            "导出与基准不一致：{diff_count} 个像素不同，共 {} 个。\n\
             首个差异 ({x},{y})：实际 {got:?}，基准 {want:?}\n\
             实际哈希 {:016x}，基准哈希 {:016x}\n\
             重新生成基准：PADADA_UPDATE_EXPORT_GOLDEN=1 cargo test -p padada-core --test export_golden",
            out.width() * out.height(),
            fnv1a(out.as_raw()),
            fnv1a(golden.as_raw()),
        );
    }
}
