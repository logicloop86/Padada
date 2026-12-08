//! 验证：用 egui 生成界面，交给 padada-render 的 CPU 光栅器画成 3072×1920 位图。
//!
//! 跑法：cargo run -p padada-render --example page --release
//! 输出：target/cpu_page.png + 每帧耗时。

use std::sync::Arc;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2,
    Rect, Stroke, StrokeKind, Ui,
};
use padada_render::{render, TextureStore};

const W: f32 = 1536.0;
const H: f32 = 960.0;
const PPP: f32 = 2.0;

fn main() {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        let mut data = FontData::from_owned(bytes);
        data.index = 0;
        fonts.font_data.insert("cjk".into(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().insert(0, "cjk".into());
        }
    }
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts);
    ctx.set_visuals(egui::Visuals::dark());
    ctx.set_pixels_per_point(PPP);

    let px_w = (W * PPP) as u32;
    let px_h = (H * PPP) as u32;
    let mut textures = TextureStore::new();
    let mut out = vec![Color32::TRANSPARENT; (px_w * px_h) as usize];

    let mut ui_ms = 0.0;
    let mut raster_ms = 0.0;
    for frame in 0..12 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))),
            time: Some(frame as f64 * 0.016),
            ..Default::default()
        };
        let t0 = std::time::Instant::now();
        let full = ctx.run_ui(raw, |ui| draw(ui));
        textures.apply(&full.textures_delta);
        let prims = ctx.tessellate(full.shapes, PPP);
        let t1 = std::time::Instant::now();
        let stats = render(
            &prims,
            &textures,
            [px_w, px_h],
            PPP,
            Color32::from_rgb(11, 11, 12),
            &mut out,
        );
        let t2 = std::time::Instant::now();
        ui_ms = (t1 - t0).as_secs_f64() * 1000.0;
        raster_ms = (t2 - t1).as_secs_f64() * 1000.0;
        println!(
            "frame {frame:2}: ui+tess {ui_ms:6.2} ms | raster {raster_ms:6.2} ms | tris {:5} px {}",
            stats.triangles, stats.pixels
        );
    }
    println!("last frame: ui {ui_ms:.2} ms, raster {raster_ms:.2} ms");

    let img: image::RgbaImage = image::ImageBuffer::from_fn(px_w, px_h, |x, y| {
        let c = out[(y * px_w + x) as usize];
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        image::Rgba([r, g, b, a])
    });
    img.save("target/cpu_page.png").unwrap();
    println!("saved target/cpu_page.png");

    if std::env::var_os("PAGE_HOLD").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(15));
    }
}

fn draw(ui: &mut Ui) {
    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_size(Pos2::ZERO, vec2(W, H)),
        CornerRadius::ZERO,
        Color32::from_rgb(11, 11, 12),
    );

    // 侧栏
    p.rect_filled(
        Rect::from_min_size(Pos2::ZERO, vec2(250.0, H)),
        CornerRadius::ZERO,
        Color32::from_rgb(24, 26, 31),
    );
    for i in 0..12 {
        let y = 60.0 + i as f32 * 42.0;
        if y > H - 50.0 {
            break;
        }
        let sel = i == 0;
        let r = Rect::from_min_size(pos2(12.0, y), vec2(226.0, 32.0));
        p.rect_filled(
            r,
            CornerRadius::same(8),
            if sel {
                Color32::from_rgb(143, 169, 230)
            } else {
                Color32::from_rgb(24, 26, 31)
            },
        );
        p.text(
            pos2(44.0, y + 16.0),
            Align2::LEFT_CENTER,
            format!("菜单 {i}"),
            FontId::proportional(14.0),
            if sel {
                Color32::from_rgb(20, 22, 28)
            } else {
                Color32::from_rgb(200, 205, 215)
            },
        );
    }

    // 内容面板
    let panel = Rect::from_min_max(pos2(265.0, 57.0), pos2(W - 10.0, H - 15.0));
    p.rect_filled(panel, CornerRadius::same(12), Color32::from_rgb(28, 30, 36));
    p.rect_stroke(
        panel,
        CornerRadius::same(12),
        Stroke::new(1.0, Color32::from_rgb(52, 54, 62)),
        StrokeKind::Inside,
    );
    p.text(
        pos2(272.0, 70.0),
        Align2::LEFT_TOP,
        "通用",
        FontId::proportional(20.0),
        Color32::WHITE,
    );

    // 三张卡
    for c in 0..3 {
        let y = 110.0 + c as f32 * 130.0;
        let card = Rect::from_min_size(pos2(272.0, y), vec2(panel.width() - 14.0, 110.0));
        p.rect_filled(card, CornerRadius::same(10), Color32::from_rgb(51, 53, 61));
        for r in 0..2 {
            let ry = y + 20.0 + r as f32 * 40.0;
            p.text(
                pos2(290.0, ry),
                Align2::LEFT_TOP,
                format!("设置项 {} 中文标签", c * 2 + r),
                FontId::proportional(14.0),
                Color32::from_rgb(230, 232, 238),
            );
            let tr = Rect::from_min_size(pos2(card.max.x - 58.0, ry - 2.0), vec2(44.0, 20.0));
            p.rect_filled(
                tr,
                CornerRadius::same(10),
                if r == 0 {
                    Color32::from_rgb(10, 132, 255)
                } else {
                    Color32::from_rgb(70, 72, 80)
                },
            );
            let knob_x = tr.min.x + if r == 0 { 24.0 } else { 10.0 };
            p.circle_filled(pos2(knob_x, tr.center().y), 8.0, Color32::WHITE);
        }
        p.line_segment(
            [
                pos2(card.min.x + 10.0, y + 72.0),
                pos2(card.max.x - 10.0, y + 72.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(63, 65, 72)),
        );
    }
}
