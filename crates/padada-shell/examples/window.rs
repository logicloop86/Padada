//! 演示：真实窗口里的 egui 界面，由 CPU 光栅 + softbuffer 呈现。
//! 跑法：cargo run -p padada-shell --example window --release

use std::sync::Arc;

use egui::{
    pos2, vec2, Align2, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Pos2, Rect, Stroke, StrokeKind, Ui,
};
use padada_shell::App;

#[derive(Default)]
struct Demo {
    on: bool,
    frames: u32,
    child: bool,
}

impl App for Demo {
    fn setup(&mut self, ctx: &Context) {
        let mut fonts = FontDefinitions::default();
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
            let mut data = FontData::from_owned(bytes);
            data.index = 0;
            fonts.font_data.insert("cjk".into(), Arc::new(data));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(family).or_default().insert(0, "cjk".into());
            }
        }
        ctx.set_fonts(fonts);
        ctx.set_visuals(egui::Visuals::dark());
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.frames = self.frames.wrapping_add(1);
        if self.frames == 2 {
            self.child = true;
        }
        if self.child {
            let ctx = ui.ctx().clone();
            ctx.show_viewport_deferred(
                egui::ViewportId::from_hash_of("demo-child"),
                egui::ViewportBuilder::default()
                    .with_title("贴图测试")
                    .with_inner_size([320.0, 200.0])
                    .with_position([200.0, 200.0])
                    .with_always_on_top()
                    .with_resizable(false),
                |ctx, _class| {
                    let mut close = false;
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(Color32::from_rgb(30, 32, 38)))
                        .show(ctx, |ui| {
                            ui.label("这是一个 deferred viewport（贴图）子窗口");
                            if ui.button("关闭").clicked() {
                                close = true;
                            }
                        });
                    if close {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                },
            );
        }
        let full = ui.max_rect();
        let w = full.width();
        let h = full.height();
        let p = ui.painter();

        p.rect_filled(full, CornerRadius::ZERO, Color32::from_rgb(11, 11, 12));
        p.rect_filled(
            Rect::from_min_size(Pos2::ZERO, vec2(250.0, h)),
            CornerRadius::ZERO,
            Color32::from_rgb(24, 26, 31),
        );

        for i in 0..12 {
            let y = 60.0 + i as f32 * 42.0;
            if y > h - 50.0 {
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

        let panel = Rect::from_min_max(pos2(265.0, 57.0), pos2(w - 10.0, h - 15.0));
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
            "通用（CPU 光栅）",
            FontId::proportional(20.0),
            Color32::WHITE,
        );

        // 交互验证：悬停变亮、点击切换文字。
        let btn = Rect::from_min_size(pos2(w - 240.0, h - 76.0), vec2(200.0, 46.0));
        let resp = ui.interact(btn, egui::Id::unique("demo-btn"), egui::Sense::click());
        if resp.clicked() {
            self.on = !self.on;
        }
        let bg = if self.on {
            Color32::from_rgb(39, 174, 96)
        } else if resp.hovered() {
            Color32::from_rgb(70, 74, 84)
        } else {
            Color32::from_rgb(50, 53, 61)
        };
        p.rect_filled(btn, CornerRadius::same(9), bg);
        p.text(
            btn.center(),
            Align2::CENTER_CENTER,
            if self.on { "已点击（再点切换）" } else { "点我验证输入" },
            FontId::proportional(15.0),
            Color32::WHITE,
        );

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
}

fn main() {
    padada_shell::run(Demo::default()).expect("event loop");
}