//! 贴图（钉在屏幕上）用例：创建置顶小窗、跟随拖动、双击关闭。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use padada_core::export;
use padada_ui::tex;
use egui::{pos2, vec2, Color32, Context, Id, Key, Sense, ViewportCommand};

use super::App;

/// 一张已经钉住的图。
pub(crate) struct PinWindow {
    pub(crate) id: egui::ViewportId,
    pub(crate) title: String,
    pub(crate) texture: egui::TextureHandle,
    /// 当前窗口尺寸（拖动右下角手柄会改它）。
    pub(crate) size: Arc<Mutex<egui::Vec2>>,
    /// 原始宽高比，缩放时保持。
    pub(crate) aspect: f32,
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
        let size = vec2(
            (thumb.width() as f32 / ppp).min(PIN_MAX_POINTS),
            (thumb.height() as f32 / ppp).min(PIN_MAX_POINTS),
        );
        let aspect = if size.y > 1.0 { size.x / size.y } else { 1.0 };
        self.pins.push(PinWindow {
            id,
            title: title.clone(),
            texture,
            size: Arc::new(Mutex::new(size)),
            aspect,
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
            let size = *pin.size.lock().unwrap_or_else(|e| e.into_inner());
            let size_handle = pin.size.clone();
            let aspect = pin.aspect.max(0.01);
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
                            let mut size = *size_handle.lock().unwrap_or_else(|e| e.into_inner());
                            ui.painter().image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );

                            let resp = ui.interact(
                                rect,
                                Id::unique("pin-surface"),
                                Sense::click_and_drag(),
                            );

                            // 右下角缩放手柄：保持原图宽高比。
                            let grip = egui::Rect::from_min_size(
                                pos2(rect.max.x - 18.0, rect.max.y - 18.0),
                                vec2(18.0, 18.0),
                            );
                            let rz = ui.interact(
                                grip,
                                Id::unique("pin-resize"),
                                Sense::drag(),
                            );
                            if rz.hovered() || rz.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                            }
                            if rz.dragged() {
                                let d = ui.input(|i| i.pointer.delta());
                                let w = (size.x + d.x).clamp(80.0, 1600.0);
                                let mut h = w / aspect;
                                let mut w = w;
                                if h < 60.0 {
                                    h = 60.0;
                                    w = h * aspect;
                                }
                                size = vec2(w, h);
                                *size_handle.lock().unwrap_or_else(|e| e.into_inner()) = size;
                                ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
                            }
                            let a = if rz.hovered() || rz.dragged() {
                                padada_ui::theme::accent()
                            } else {
                                Color32::from_white_alpha(170)
                            };
                            let p = ui.painter();
                            p.line_segment(
                                [
                                    pos2(grip.max.x - 4.0, grip.max.y - 14.0),
                                    pos2(grip.max.x - 14.0, grip.max.y - 4.0),
                                ],
                                egui::Stroke::new(1.5, a),
                            );
                            p.line_segment(
                                [
                                    pos2(grip.max.x - 4.0, grip.max.y - 8.0),
                                    pos2(grip.max.x - 8.0, grip.max.y - 4.0),
                                ],
                                egui::Stroke::new(1.5, a),
                            );

                            if resp.drag_started() && !rz.hovered() {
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
