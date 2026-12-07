//! 贴图（钉在屏幕上）用例：创建置顶小窗、跟随拖动、双击关闭。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use padada_core::export;
use padada_ui::tex;
use egui::{pos2, vec2, Color32, Context, Id, Key, Sense, ViewportCommand};

use super::App;

/// 一张已经钉住的图。
pub(crate) struct PinWindow {
    pub(crate) id: egui::ViewportId,
    pub(crate) title: String,
    pub(crate) texture: egui::TextureHandle,
    pub(crate) size: egui::Vec2,
    pub(crate) alive: Arc<AtomicBool>,
}

const PIN_MAX_W: u32 = 1400;
const PIN_MAX_POINTS: f32 = 560.0;

/// 窗口是 deferred viewport 创建的，HWND 可能晚于首帧；按标题重试。
fn pin_title_when_ready(title: String, pinned: bool) {
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        match padada_platform::window_pin::set_window_pinned(&title, pinned) {
            Ok(()) => return,
            Err(e) => {
                if !pinned && e.to_string().contains("尚未创建") {
                    return;
                }
            }
        }
    }
    eprintln!("[pin] 跨桌面显示设置失败：{title} pinned={pinned}");
}

impl App {
    /// 把当前编辑结果钉到屏幕上。
    pub(crate) fn pin_current(&mut self, ctx: &Context) {
        let Some(img) = self.doc.as_ref().map(export::render) else {
            return;
        };
        self.pin_image(ctx, &img);
    }

    /// 把任意一张图钉到屏幕上（编辑器、剪贴板、历史共用这一份）。
    pub(crate) fn pin_image(&mut self, ctx: &Context, img: &image::RgbaImage) {
        let fitted = tex::fit_width(img, PIN_MAX_W);
        let thumb = fitted.as_ref();

        self.pin_counter += 1;
        let seq = self.pin_counter;
        let id = egui::ViewportId::from_hash_of(format!("pin-{seq}"));
        let title = format!("{}-pin-{seq}", padada_core::brand::NAME);
        let pin_all = self.settings.pin_all_spaces;
        let texture = tex::upload(ctx, format!("pin-{seq}"), thumb);

        let ppp = ctx.pixels_per_point().max(0.1);
        self.pins.push(PinWindow {
            id,
            title: title.clone(),
            texture,
            size: vec2(
                (thumb.width() as f32 / ppp).min(PIN_MAX_POINTS),
                (thumb.height() as f32 / ppp).min(PIN_MAX_POINTS),
            ),
            alive: Arc::new(AtomicBool::new(true)),
        });
        if pin_all {
            std::thread::spawn(move || pin_title_when_ready(title, true));
        }
        self.toast("已钉在屏幕上");
        ctx.request_repaint();
    }

    /// 设置页切换「在所有桌面显示」时，对所有已有贴图重设。
    pub(crate) fn apply_pin_all_spaces(&mut self, on: bool) {
        let titles: Vec<String> = self.pins.iter().map(|p| p.title.clone()).collect();
        for title in titles {
            std::thread::spawn(move || pin_title_when_ready(title, on));
        }
    }

    /// 每帧刷新所有贴图窗口，并回收已关闭的。
    pub(crate) fn update_pins(&mut self, ctx: &Context) {
        for pin in &self.pins {
            let texture = pin.texture.clone();
            let size = pin.size;
            let alive = pin.alive.clone();
            ctx.show_viewport_deferred(
                pin.id,
                egui::ViewportBuilder::default()
                    .with_title(pin.title.clone())
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_inner_size(size)
                    .with_taskbar(false)
                    .with_resizable(false),
                move |ctx, _class| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let rect = ui.max_rect();
                            ui.painter().image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            let resp =
                                ui.interact(rect, Id::unique("pin-surface"), Sense::click_and_drag());
                            if resp.drag_started() {
                                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            if resp.double_clicked()
                                || ui.input(|i| i.key_pressed(Key::Escape))
                            {
                                alive.store(false, Ordering::Relaxed);
                                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                            }
                        });
                },
            );
        }
        self.pins.retain(|p| p.alive.load(Ordering::Relaxed));
    }
}
