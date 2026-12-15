//! 贴图（钉在屏幕上）用例：创建置顶小窗、跟随拖动、双击关闭。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use padada_core::export;
use padada_core::i18n::tr;
use padada_core::Lang;
use padada_ui::tex;
use egui::{pos2, vec2, Color32, Context, Id, Key, Sense, ViewportCommand};

use super::App;

/// 贴图窗口发回主线程的动作。
pub(crate) enum PinCommand {
    /// 把这张图重新放进编辑器。
    Edit(image::RgbaImage),
    /// 对这张钉图做 OCR。
    Ocr(image::RgbaImage),
    /// 另存为 PNG。
    SaveAs(image::RgbaImage),
    /// 文本贴图另存为 .txt。
    SaveTextAs(String),
    /// 关闭全部钉图。
    CloseAll,
}

/// 把命令排给主线程并唤醒根窗口（贴图窗的 repaint 只路由到自己，
/// 隐藏态根窗不会因此跑帧，命令就会一直没人取）。
fn enqueue_pin_command(ctx: &Context, commands: &Arc<Mutex<Vec<PinCommand>>>, cmd: PinCommand) {
    commands
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(cmd);
    ctx.request_repaint_of(egui::ViewportId::ROOT);
}

/// 关闭一张钉图并唤醒根窗口回收这张贴图。
fn close_pin_window(ctx: &Context, alive: &Arc<AtomicBool>) {
    alive.store(false, Ordering::Relaxed);
    ctx.request_repaint_of(egui::ViewportId::ROOT);
    ctx.send_viewport_cmd(ViewportCommand::Close);
}

/// 一张已经钉住的图。
pub(crate) struct PinWindow {
    pub(crate) id: egui::ViewportId,
    pub(crate) title: String,
    pub(crate) texture: egui::TextureHandle,
    /// 原图（复制/保存用，不是缩略图）。
    pub(crate) image: Arc<image::RgbaImage>,
    pub(crate) seq: u64,
    pub(crate) lang: Lang,
    /// 当前窗口尺寸（拖动右下角手柄会改它）。
    pub(crate) size: Arc<Mutex<egui::Vec2>>,
    /// 原始宽高比，缩放时保持。
    pub(crate) aspect: f32,
    /// 图内工具栏的短暂状态（已复制/已保存/失败）。
    pub(crate) status: Arc<Mutex<Option<(String, Instant)>>>,
    pub(crate) alpha: Arc<Mutex<f32>>,
    pub(crate) pos: Option<egui::Pos2>,
    pub(crate) alive: Arc<AtomicBool>,
    /// Some = 文本贴图（OCR 钉住）；None = 普通图片贴图。
    pub(crate) text: Option<Arc<String>>,
}

const PIN_MAX_W: u32 = 1400;
const PIN_MAX_POINTS: f32 = 560.0;

/// 把钉图左上角夹进显示器可用区域（逻辑点）。
fn clamp_pin_pos(p: egui::Pos2, size: egui::Vec2, mon: padada_core::Rect) -> egui::Pos2 {
    pos2(
        p.x.clamp(mon.x + 4.0, (mon.right() - size.x - 4.0).max(mon.x + 4.0)),
        p.y.clamp(mon.y + 4.0, (mon.bottom() - size.y - 4.0).max(mon.y + 4.0)),
    )
}

/// 连续钉图落点重合时沿右下错开，避免多张钉图完全叠在一起。
fn cascade_pin_pos(
    start: egui::Pos2,
    size: egui::Vec2,
    mon: padada_core::Rect,
    existing: &[egui::Pos2],
) -> egui::Pos2 {
    let mut p = clamp_pin_pos(start, size, mon);
    for _ in 0..24 {
        let stacked = existing
            .iter()
            .any(|q| (q.x - p.x).abs() < 8.0 && (q.y - p.y).abs() < 8.0);
        if !stacked {
            break;
        }
        let next = clamp_pin_pos(pos2(p.x + 24.0, p.y + 24.0), size, mon);
        if (next - p).length() < 0.5 {
            break;
        }
        p = next;
    }
    p
}

/// 钉图初始窗口尺寸：宽高同时受上限约束，始终保持原图长宽比。
fn pin_fit_size(w: u32, h: u32, ppp: f32, max_points: f32) -> egui::Vec2 {
    let max_px = max_points * ppp;
    let scale = (max_px / w.max(1) as f32)
        .min(max_px / h.max(1) as f32)
        .min(1.0);
    egui::vec2(
        w.max(1) as f32 * scale / ppp,
        h.max(1) as f32 * scale / ppp,
    )
}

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

/// 贴图悬停条的矢量图标（统一线宽/圆头，不依赖字体字形）。
fn paint_pin_icon(p: &egui::Painter, r: egui::Rect, kind: u8, color: Color32) {
    let c = r.center();
    let s = r.width().min(r.height()) * 0.32;
    let stroke = egui::Stroke::new(1.4, color);
    match kind {
        0 => {
            // 铅笔：斜置笔身 + 笔尖三角 + 顶部橡皮短线。
            let body = vec![
                pos2(c.x - s * 0.75, c.y + s * 0.15),
                pos2(c.x + s * 0.25, c.y - s * 0.85),
                pos2(c.x + s * 0.55, c.y - s * 0.55),
                pos2(c.x - s * 0.45, c.y + s * 0.45),
            ];
            p.add(egui::Shape::convex_polygon(body, color, egui::Stroke::NONE));
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - s * 0.75, c.y + s * 0.15),
                    pos2(c.x - s * 0.45, c.y + s * 0.45),
                    pos2(c.x - s * 0.98, c.y + s * 0.98),
                ],
                color,
                egui::Stroke::NONE,
            ));
            p.line_segment([
                pos2(c.x + s * 0.0, c.y - s * 0.6),
                pos2(c.x + s * 0.2, c.y - s * 0.4),
            ], stroke);
        }
        1 => {
            let b = egui::Rect::from_center_size(c, vec2(s * 1.7, s * 1.5));
            p.rect_stroke(b, 2.0, stroke, egui::StrokeKind::Inside);
            for dy in [-s * 0.35, 0.0, s * 0.35] {
                p.line_segment([pos2(b.left() + 3.0, c.y + dy), pos2(b.right() - 3.0, c.y + dy)], stroke);
            }
        }
        2 => {
            let a = egui::Rect::from_center_size(pos2(c.x - s * 0.15, c.y - s * 0.15), vec2(s * 1.3, s * 1.3));
            let b = egui::Rect::from_center_size(pos2(c.x + s * 0.35, c.y + s * 0.35), vec2(s * 1.3, s * 1.3));
            p.rect_stroke(a, 1.5, stroke, egui::StrokeKind::Inside);
            p.rect_stroke(b, 1.5, stroke, egui::StrokeKind::Inside);
        }
        3 => {
            for (ax, ay) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tip = pos2(c.x + ax * s, c.y + ay * s);
                p.line_segment([c, tip], stroke);
                let (px, py) = (-ay, ax);
                p.line_segment([tip, pos2(tip.x - ax * 4.0 + px * 3.0, tip.y - ay * 4.0 + py * 3.0)], stroke);
                p.line_segment([tip, pos2(tip.x - ax * 4.0 - px * 3.0, tip.y - ay * 4.0 - py * 3.0)], stroke);
            }
        }
        4 => {
            p.line_segment([pos2(c.x, c.y - s), pos2(c.x, c.y + s * 0.3)], stroke);
            p.line_segment([pos2(c.x - s * 0.45, c.y - s * 0.1), pos2(c.x, c.y + s * 0.35)], stroke);
            p.line_segment([pos2(c.x + s * 0.45, c.y - s * 0.1), pos2(c.x, c.y + s * 0.35)], stroke);
            let b = egui::Rect::from_center_size(pos2(c.x, c.y + s * 0.75), vec2(s * 1.6, s * 0.5));
            p.line_segment([pos2(b.left(), b.top()), pos2(b.left(), b.bottom())], stroke);
            p.line_segment([pos2(b.left(), b.bottom()), pos2(b.right(), b.bottom())], stroke);
            p.line_segment([pos2(b.right(), b.bottom()), pos2(b.right(), b.top())], stroke);
        }
        _ => {
            p.line_segment([pos2(c.x - s, c.y - s), pos2(c.x + s, c.y + s)], stroke);
            p.line_segment([pos2(c.x + s, c.y - s), pos2(c.x - s, c.y + s)], stroke);
        }
    }
}

impl App {
    /// 把当前编辑结果钉到屏幕上。
    pub(crate) fn pin_current(&mut self, _ctx: &Context) {
        if self.pin_render_rx.is_some() {
            self.toast("正在生成钉图…");
            return;
        }
        let Some(doc) = self.doc.as_ref().map(|d| d.snapshot_for_export()) else {
            return;
        };
        let (beautify, wallpaper) = self.beautify_parts();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.hotkey_wake.clone();
        std::thread::spawn(move || {
            let img = export::render(&doc);
            let img = if beautify.enabled {
                padada_core::beautify::render(&img, &beautify, wallpaper.as_deref())
            } else {
                img
            };
            let _ = tx.send(img);
            wake();
        });
        self.pin_render_rx = Some(rx);
        self.toast("正在生成钉图…");
    }

    pub(crate) fn poll_pin_render(&mut self, ctx: &Context) {
        let Some(rx) = self.pin_render_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(img) => {
                self.pin_render_rx = None;
                self.pin_image(ctx, &img);
                if self.recorder.is_none() {
                    self.go_hidden(ctx);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pin_render_rx = None;
                self.toast("生成钉图线程异常退出");
            }
        }
    }

    /// 把任意一张图钉到屏幕上（编辑器、剪贴板、历史共用这一份）。
    pub(crate) fn pin_image(&mut self, ctx: &Context, img: &image::RgbaImage) {
        // 贴图是 deferred viewport（独立小窗）。当前 CPU 外壳只支持单窗口，
        // 先明确提示，避免点了没反应。
        if !padada_shell::multi_viewport_supported() {
            self.toast("贴图窗口暂未接入 CPU 外壳");
            return;
        }
        let fitted = tex::fit_width(img, PIN_MAX_W);
        let thumb = fitted.as_ref();

        self.pin_counter += 1;
        let seq = self.pin_counter;
        let id = egui::ViewportId::from_hash_of(format!("pin-{seq}"));
        let title = format!("{}-pin-{seq}", padada_core::brand::NAME);
        let pin_all = self.settings.pin_all_spaces;
        let texture = tex::upload(ctx, format!("pin-{seq}"), thumb);

        let ppp = ctx.pixels_per_point().max(0.1);
        let size = pin_fit_size(thumb.width(), thumb.height(), ppp, PIN_MAX_POINTS);
        let aspect = if size.y > 1.0 { size.x / size.y } else { 1.0 };
        let pos = {
            let point = if matches!(self.mode, super::Mode::Edit) {
                self.selection.map(|sel| {
                    let s = self.screen_scale.max(0.0001);
                    pos2(
                        self.screen_bounds.x + sel.x / s,
                        self.screen_bounds.y + sel.y / s,
                    )
                })
            } else {
                None
            }
            .or_else(|| ctx.input(|i| i.pointer.hover_pos()).map(|p| p - size * 0.5));
            // 用包含目标点的显示器做钳制；副屏/异倍率下不能回主屏。
            let mon = point
                .and_then(|p| {
                    padada_platform::monitors()
                        .into_iter()
                        .find(|m| {
                            p.x >= m.bounds.x
                                && p.x <= m.bounds.right()
                                && p.y >= m.bounds.y
                                && p.y <= m.bounds.bottom()
                        })
                        .map(|m| m.bounds)
                })
                .or_else(|| (self.screen_bounds.w > 0.0).then_some(self.screen_bounds))
                .or_else(|| {
                    padada_platform::monitors()
                        .into_iter()
                        .find(|m| m.primary)
                        .map(|m| m.bounds)
                })
                .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
            let existing: Vec<egui::Pos2> = self
                .pins
                .iter()
                .filter(|p| p.alive.load(Ordering::Relaxed))
                .filter_map(|p| p.pos)
                .collect();
            point.map(|p| cascade_pin_pos(p, size, mon, &existing))
        };
        self.pins.push(PinWindow {
            id,
            title: title.clone(),
            texture,
            image: Arc::new(img.clone()),
            seq,
            lang: self.settings.lang,
            size: Arc::new(Mutex::new(size)),
            aspect,
            status: Arc::new(Mutex::new(None)),
            alpha: Arc::new(Mutex::new(1.0)),
            pos,
            alive: Arc::new(AtomicBool::new(true)),
            text: None,
        });
        if pin_all {
            std::thread::spawn(move || pin_title_when_ready(title, true));
        }
        self.toast("已钉在屏幕上");
        ctx.request_repaint();
    }

    /// 把一段文字钉成文本贴图：复用图片贴图窗口，正文只读可划选。
    pub(crate) fn pin_text(&mut self, ctx: &Context, text: &str) {
        let img = padada_core::export::text_card(text);
        self.pin_image(ctx, &img);
        if let Some(pin) = self.pins.last_mut() {
            pin.text = Some(Arc::new(text.to_owned()));
            // 文本贴图用固定可读尺寸；图片贴图仍按图片比例。
            let size = egui::vec2(420.0, 260.0);
            *pin.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
            pin.aspect = 420.0 / 260.0;
        }
        if self.recorder.is_none() {
            self.go_hidden(ctx);
        }
    }

    /// 设置页切换「在所有桌面显示」时，对所有已有贴图重设。
    pub(crate) fn apply_pin_all_spaces(&mut self, on: bool) {
        let titles: Vec<String> = self.pins.iter().map(|p| p.title.clone()).collect();
        for title in titles {
            std::thread::spawn(move || pin_title_when_ready(title, on));
        }
    }

    /// 消化贴图窗口发回主线程的动作。
    pub(crate) fn poll_pin_commands(&mut self, ctx: &Context) {
        if let Some(rx) = self.pin_save_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok(path)) => {
                    self.pin_save_rx = None;
                    self.toast(format!("已保存：{}", path.display()));
                }
                Ok(Err(e)) => {
                    self.pin_save_rx = None;
                    if e == "已取消" {
                        self.toast("已取消");
                    } else {
                        self.toast(format!("保存失败：{e}"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pin_save_rx = None;
                    self.toast("保存线程异常退出");
                }
            }
        }
        let commands = {
            let mut q = self.pin_commands.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *q)
        };
        for cmd in commands {
            match cmd {
                PinCommand::Edit(image) => self.open_image_doc(ctx, image),
                PinCommand::Ocr(image) => {
                    self.open_image_doc(ctx, image);
                    self.start_ocr(ctx);
                }
                PinCommand::SaveAs(image) => {
                    if self.pin_save_rx.is_some() {
                        self.toast("正在保存钉图…");
                    } else {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let wake = self.hotkey_wake.clone();
                        std::thread::spawn(move || {
                            let path = rfd::FileDialog::new()
                                .set_file_name("padada-pin.png")
                                .add_filter("PNG", &["png"])
                                .save_file();
                            let out = match path {
                                Some(path) => {
                                    let path = if path
                                        .extension()
                                        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                                    {
                                        path
                                    } else {
                                        path.with_extension("png")
                                    };
                                    image::DynamicImage::ImageRgba8(image)
                                        .save(&path)
                                        .map(|()| path)
                                        .map_err(|e| e.to_string())
                                }
                                None => Err("已取消".to_owned()),
                            };
                            let _ = tx.send(out);
                            wake();
                        });
                        self.pin_save_rx = Some(rx);
                    }
                }
                PinCommand::SaveTextAs(text) => {
                    if self.pin_save_rx.is_some() {
                        self.toast("正在保存钉图…");
                    } else {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let wake = self.hotkey_wake.clone();
                        std::thread::spawn(move || {
                            let path = rfd::FileDialog::new()
                                .set_file_name("padada-pin.txt")
                                .add_filter("Text", &["txt"])
                                .save_file();
                            let out = match path {
                                Some(path) => {
                                    let path = if path
                                        .extension()
                                        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
                                    {
                                        path
                                    } else {
                                        path.with_extension("txt")
                                    };
                                    std::fs::write(&path, text.as_bytes())
                                        .map(|()| path)
                                        .map_err(|e| e.to_string())
                                }
                                None => Err("已取消".to_owned()),
                            };
                            let _ = tx.send(out);
                            wake();
                        });
                        self.pin_save_rx = Some(rx);
                    }
                }
                PinCommand::CloseAll => {
                    for pin in &self.pins {
                        pin.alive.store(false, Ordering::Relaxed);
                        ctx.send_viewport_cmd_to(pin.id, ViewportCommand::Close);
                    }
                }
            }
        }
    }

    /// 每帧刷新所有贴图窗口，并回收已关闭的。
    pub(crate) fn update_pins(&mut self, ctx: &Context) {
        let commands = self.pin_commands.clone();
        for pin in &self.pins {
            // 已经点了关闭：本帧不要再 show_viewport_deferred，
            // 否则关闭命令刚生效又会被下一帧重新创建出来。
            if !pin.alive.load(Ordering::Relaxed) {
                continue;
            }
            let texture = pin.texture.clone();
            let image = pin.image.clone();
            let title = pin.title.clone();
            let seq = pin.seq;
            let lang = pin.lang;
            let size = *pin.size.lock().unwrap_or_else(|e| e.into_inner());
            let size_handle = pin.size.clone();
            let aspect = pin.aspect.max(0.01);
            let status = pin.status.clone();
            let alpha = pin.alpha.clone();
            let pin_pos = pin.pos;
            let commands = commands.clone();
            let alive = pin.alive.clone();
            let pin_text = pin.text.clone();
            let mut builder = egui::ViewportBuilder::default()
                .with_title(title.clone())
                .with_decorations(false)
                .with_always_on_top()
                .with_inner_size(size)
                .with_taskbar(false)
                .with_resizable(false);
            if let Some(pos) = pin_pos {
                builder = builder.with_position(pos);
            }
            ctx.show_viewport_deferred(
                pin.id,
                builder,
                move |ctx, _class| {
                    if ctx.input(|i| i.viewport().close_requested()) {
                        alive.store(false, Ordering::Relaxed);
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            if let Some(text) = pin_text.clone() {
                                text_pin_ui(ui, &text, &alive, seq, lang, &commands);
                                return;
                            }
                            let rect = ui.max_rect();
                            let mut size = *size_handle.lock().unwrap_or_else(|e| e.into_inner());
                            // 滚轮缩放（保持比例）；Ctrl+滚轮调透明度。
                            let (scroll, ctrl) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command));
                            if scroll.abs() > 0.01 && rect.contains(ui.ctx().pointer_hover_pos().unwrap_or(pos2(-1.0, -1.0))) {
                                if ctrl {
                                    let mut a = *alpha.lock().unwrap_or_else(|e| e.into_inner());
                                    a = (a + scroll * 0.0015).clamp(0.2, 1.0);
                                    *alpha.lock().unwrap_or_else(|e| e.into_inner()) = a;
                                    *status.lock().unwrap_or_else(|e| e.into_inner()) =
                                        Some((format!("透明度 {:.0}%", a * 100.0), Instant::now()));
                                    let _ = padada_platform::window_pin::set_window_alpha(&title, a);
                                } else {
                                    let base = pin_fit_size(
                                        image.width(),
                                        image.height(),
                                        ui.ctx().pixels_per_point().max(0.1),
                                        PIN_MAX_POINTS,
                                    );
                                    let scale = (1.0 + scroll * 0.0015).clamp(0.5, 2.0);
                                    let w = (size.x * scale).clamp(80.0, 1400.0);
                                    size = vec2(w, (w / aspect).max(40.0));
                                    *size_handle.lock().unwrap_or_else(|e| e.into_inner()) = size;
                                    *status.lock().unwrap_or_else(|e| e.into_inner()) = Some((
                                        format!("{:.0}%", (size.x / base.x.max(1.0)) * 100.0),
                                        Instant::now(),
                                    ));
                                    ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(size));
                                }
                                ui.ctx().request_repaint();
                            }
                            // 1px 描边，窄窗也清楚边界。
                            ui.painter().rect_stroke(
                                rect,
                                0,
                                egui::Stroke::new(1.0, Color32::from_white_alpha(70)),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );

                            // 指针在悬浮工具条上时，画布不再抢点击/拖动：
                            // 否则 click_and_drag 会先占住指针，条上的按钮永远点不到。
                            let pointer = ui.ctx().pointer_hover_pos();
                            let in_bar = pointer
                                .map(|p| {
                                    let bar = egui::Rect::from_min_size(
                                        pos2(rect.min.x + 8.0, rect.min.y + 8.0),
                                        vec2(6.0 * 28.0 + 5.0 * 2.0 + 6.0, 30.0),
                                    );
                                    bar.contains(p)
                                })
                                .unwrap_or(false);

                            let hovered = pointer.map(|p| rect.contains(p)).unwrap_or(false);
                            let mut status_text: Option<String> = None;
                            {
                                let mut st = status.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some((text, at)) = st.as_ref() {
                                    if at.elapsed() < std::time::Duration::from_secs(2) {
                                        status_text = Some(text.clone());
                                    } else {
                                        *st = None;
                                    }
                                }
                            }
                            let show_bar = hovered || status_text.is_some();
                            let mut bar_hover = false;
                            let mut did_close = false;
                            if show_bar {
                                let inset = 8.0;
                                let btn = 28.0;
                                let gap = 2.0;
                                let avail = (rect.width() - inset * 2.0).max(0.0);
                                let count: usize = if avail >= 184.0 {
                                    6
                                } else if avail >= 154.0 {
                                    5
                                } else if avail >= 124.0 {
                                    4
                                } else {
                                    3
                                };
                                let bar_w = count as f32 * btn
                                    + (count.saturating_sub(1)) as f32 * gap
                                    + 6.0;
                                let bar = egui::Rect::from_min_size(
                                    pos2(rect.min.x + inset, rect.min.y + inset),
                                    vec2(bar_w, 30.0),
                                );
                                if pointer.map(|p| bar.contains(p)).unwrap_or(false) {
                                    bar_hover = true;
                                }
                                let painter = ui.painter().clone();
                                painter.rect_filled(
                                    bar,
                                    egui::CornerRadius::from(8),
                                    Color32::from_black_alpha(190),
                                );
                                painter.rect_stroke(
                                    bar,
                                    egui::CornerRadius::from(8),
                                    egui::Stroke::new(1.0, Color32::from_white_alpha(45)),
                                    egui::StrokeKind::Inside,
                                );

                                // CapCap 的顺序：编辑/OCR/复制是可选，拖出/保存/关闭常驻；
                                // 宽度不够时从左往右隐藏。
                                let items: [(&str, &str, &str, u8); 6] = [
                                    ("✎", "编辑", "Edit", 0),
                                    ("文", "识别文字", "OCR", 1),
                                    ("❐", "复制", "Copy", 2),
                                    ("✥", "拖出", "Drag", 3),
                                    ("⇩", "保存", "Save", 4),
                                    ("×", "关闭", "Close", 5),
                                ];
                                let shown = &items[6 - count..];
                                let mut x = bar.min.x + 3.0;
                                for (i, (_glyph, tip_zh, tip_en, kind)) in shown.iter().enumerate() {
                                    let btn_rect = egui::Rect::from_min_size(
                                        pos2(x, bar.min.y + 2.0),
                                        vec2(btn, 26.0),
                                    );
                                    let r = ui
                                        .interact(
                                            btn_rect,
                                            Id::unique(("pin-tool", seq, i, *kind)),
                                            Sense::click_and_drag(),
                                        )
                                        .on_hover_text(
                                            egui::RichText::new(tr(lang, tip_zh, tip_en)).size(11.0),
                                        );
                                    if r.hovered() {
                                        bar_hover = true;
                                        painter.rect_filled(
                                            btn_rect,
                                            egui::CornerRadius::from(5),
                                            Color32::from_white_alpha(35),
                                        );
                                    }
                                    let fg = if *kind == 5 {
                                        padada_ui::theme::danger_fg()
                                    } else {
                                        Color32::WHITE
                                    };
                                    paint_pin_icon(&painter, btn_rect, *kind, fg);
                                    if *kind == 3 && r.drag_started() {
                                        if let Err(e) =
                                            padada_platform::drag::drag_out(&title, &image)
                                        {
                                            *status
                                                .lock()
                                                .unwrap_or_else(|e| e.into_inner()) =
                                                Some((format!("拖出失败：{e}"), Instant::now()));
                                            ui.ctx().request_repaint();
                                        }
                                    }
                                    if r.clicked() {
                                        match kind {
                                            0 => {
                                                enqueue_pin_command(
                                                    ui.ctx(),
                                                    &commands,
                                                    PinCommand::Edit((*image).clone()),
                                                );
                                                *status
                                                    .lock()
                                                    .unwrap_or_else(|e| e.into_inner()) =
                                                    Some((
                                                        tr(lang, "已打开编辑器", "Opened in editor")
                                                            .to_owned(),
                                                        Instant::now(),
                                                    ));
                                                ui.ctx().request_repaint();
                                            }
                                            1 => {
                                                let img = image.clone();
                                                let st = status.clone();
                                                std::thread::spawn(move || {
                                                    let msg = match padada_platform::ocr::recognize_text(&img) {
                                                        Ok(text) if text.trim().is_empty() => {
                                                            tr(lang, "没有识别到文字", "No text found").to_owned()
                                                        }
                                                        Ok(text) => match padada_platform::clipboard::copy_text(&text) {
                                                            Ok(()) => tr(lang, "已识别并复制", "OCR copied").to_owned(),
                                                            Err(e) => format!("识别成功，但复制失败：{e}"),
                                                        },
                                                        Err(e) => format!("识别失败：{e}"),
                                                    };
                                                    *st.lock().unwrap_or_else(|e| e.into_inner()) =
                                                        Some((msg, Instant::now()));
                                                });
                                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
                                            }
                                            2 => {
                                                let msg = match padada_platform::clipboard::copy_image(&image) {
                                                    Ok(()) => tr(lang, "已复制", "Copied").to_owned(),
                                                    Err(e) => format!("复制失败：{e}"),
                                                };
                                                *status.lock().unwrap_or_else(|e| e.into_inner()) =
                                                    Some((msg, Instant::now()));
                                                ui.ctx().request_repaint();
                                            }
                                            4 => {
                                                // 异步保存：文件对话框 + 写盘都在后台线程，UI 不冻结。
                                                let dir = padada_platform::storage::default_save_dir();
                                                let img = image.clone();
                                                let st = status.clone();
                                                let name = format!("padada-pin-{seq}.png");
                                                std::thread::spawn(move || {
                                                    let dest = pollster::block_on(
                                                        rfd::AsyncFileDialog::new()
                                                            .set_directory(&dir)
                                                            .set_file_name(&name)
                                                            .add_filter("PNG", &["png"])
                                                            .save_file(),
                                                    )
                                                    .map(|h| h.path().to_path_buf());
                                                    let Some(dest) = dest else { return };
                                                    let dest = if dest.extension().is_none() {
                                                        dest.with_extension("png")
                                                    } else {
                                                        dest
                                                    };
                                                    let msg = match img.save(&dest) {
                                                        Ok(()) => tr(lang, "已保存", "Saved").to_owned(),
                                                        Err(e) => format!("保存失败：{e}"),
                                                    };
                                                    *st.lock().unwrap_or_else(|e| e.into_inner()) =
                                                        Some((msg, Instant::now()));
                                                });
                                                ui.ctx().request_repaint_after(
                                                    std::time::Duration::from_millis(150),
                                                );
                                            }
                                            5 => {
                                                did_close = true;
                                                close_pin_window(ui.ctx(), &alive);
                                            }
                                            _ => {}
                                        }
                                    }
                                    x += btn + gap;
                                }
                                if let Some(st) = status_text {
                                    let font = egui::FontId::proportional(11.0);
                                    let galley = painter.layout_no_wrap(
                                        st.clone(),
                                        font.clone(),
                                        Color32::WHITE,
                                    );
                                    let max_w = (rect.width() - inset * 2.0).max(44.0);
                                    let w = (galley.size().x + 16.0).clamp(44.0, max_w);
                                    let chip = egui::Rect::from_min_size(
                                        pos2(bar.min.x, bar.max.y + 5.0),
                                        vec2(w, 22.0),
                                    );
                                    painter.rect_filled(
                                        chip,
                                        egui::CornerRadius::from(6),
                                        Color32::from_black_alpha(175),
                                    );
                                    padada_ui::widgets::text_ink_centered(
                                        &painter,
                                        chip,
                                        &st,
                                        font,
                                        Color32::WHITE,
                                        w - 4.0,
                                    );
                                }
                            }

                            // × 的几何兜底：按住再松开才触发（和普通按钮一致），
                            // 按下即关会让手还没抬起来窗口就消失。按下与松开都必须在 × 内；
                            // 正常点击已经由上面的按钮响应，这里用 did_close 去重。
                            if in_bar && !did_close {
                                if let Some(p) = pointer {
                                    let avail = (rect.width() - 16.0).max(0.0);
                                    let count: usize = if avail >= 184.0 { 6 } else if avail >= 154.0 { 5 } else if avail >= 124.0 { 4 } else { 3 };
                                    let close_rect = egui::Rect::from_min_size(
                                        pos2(
                                            rect.min.x + 8.0 + 3.0 + (count.saturating_sub(1)) as f32 * 30.0,
                                            rect.min.y + 8.0 + 2.0,
                                        ),
                                        vec2(28.0, 26.0),
                                    );
                                    let key = egui::Id::unique(("pin-close-arm", seq));
                                    if ui.input(|i| i.pointer.any_pressed()) {
                                        ui.data_mut(|d| d.insert_temp(key, close_rect.contains(p)));
                                    }
                                    if ui.input(|i| i.pointer.any_released()) {
                                        let armed: bool =
                                            ui.data(|d| d.get_temp(key)).unwrap_or(false);
                                        ui.data_mut(|d| d.remove_temp::<bool>(key));
                                        if armed && close_rect.contains(p) {
                                            ui.data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("pin-alpha-target", seq))));
                                            close_pin_window(ui.ctx(), &alive);
                                        }
                                    }
                                }
                            }

                            // 整窗 LWA_ALPHA：平时用当前不透明度；悬停条显示时拉回 1 保证可读。
                            {
                                let opacity = *alpha.lock().unwrap_or_else(|e| e.into_inner());
                                let target = if bar_hover { 1.0 } else { opacity };
                                let aid = egui::Id::unique(("pin-alpha-target", seq));
                                let last: Option<f32> = ui.data(|d| d.get_temp(aid));
                                if last != Some(target) {
                                    let _ = padada_platform::window_pin::set_window_alpha(&title, target);
                                    ui.data_mut(|d| d.insert_temp(aid, target));
                                }
                            }

                            // 工具条按钮先注册、画布交互后注册；指针在条上时干脆不注册画布，
                            // 否则 click_and_drag 会抢走按钮的点击。
                            let resp = if in_bar {
                                None
                            } else {
                                Some(ui.interact(
                                    rect,
                                    Id::unique(("pin-surface", seq)),
                                    Sense::click_and_drag(),
                                ))
                            };
                            if resp.is_some() {
                                let menu_resp = ui.interact(
                                    rect,
                                    Id::unique(("pin-menu", seq)),
                                    Sense::click(),
                                );
                                menu_resp.context_menu(|ui| {
                                // 钉图窗较矮，收紧菜单行高，避免 7 项被子视口裁掉。
                                ui.spacing_mut().button_padding = vec2(8.0, 2.0);
                                ui.spacing_mut().interact_size.y = 16.0;
                                ui.spacing_mut().item_spacing.y = 2.0;
                                if ui
                                    .button(padada_core::i18n::tr(lang, "复制图片", "Copy image"))
                                    .clicked()
                                {
                                    let msg = match padada_platform::clipboard::copy_image(&image) {
                                        Ok(()) => padada_core::i18n::tr(lang, "已复制", "Copied").to_owned(),
                                        Err(e) => format!("复制失败：{e}"),
                                    };
                                    *status.lock().unwrap_or_else(|e| e.into_inner()) =
                                        Some((msg, Instant::now()));

                                }
                                if ui
                                    .button(padada_core::i18n::tr(lang, "编辑", "Edit"))
                                    .clicked()
                                {
                                    enqueue_pin_command(
                                        ui.ctx(),
                                        &commands,
                                        PinCommand::Edit((*image).clone()),
                                    );
                                }
                                if ui
                                    .button(padada_core::i18n::tr(lang, "OCR 这张钉图", "OCR this pin"))
                                    .clicked()
                                {
                                    enqueue_pin_command(
                                        ui.ctx(),
                                        &commands,
                                        PinCommand::Ocr((*image).clone()),
                                    );
                                }
                                if ui
                                    .button(padada_core::i18n::tr(lang, "另存为…", "Save as…"))
                                    .clicked()
                                {
                                    enqueue_pin_command(
                                        ui.ctx(),
                                        &commands,
                                        PinCommand::SaveAs((*image).clone()),
                                    );
                                }
                                ui.separator();
                                if ui
                                    .button(padada_core::i18n::tr(lang, "重置 1:1", "Reset 1:1"))
                                    .clicked()
                                {
                                    let s = pin_fit_size(
                                        image.width(),
                                        image.height(),
                                        ui.ctx().pixels_per_point().max(0.1),
                                        PIN_MAX_POINTS,
                                    );
                                    size = s;
                                    *size_handle.lock().unwrap_or_else(|e| e.into_inner()) = s;
                                    ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(s));
                                }
                                ui.separator();
                                if ui
                                    .button(padada_core::i18n::tr(lang, "关闭贴图", "Close pin"))
                                    .clicked()
                                {
                                    ui.data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("pin-alpha-target", seq))));
                                    close_pin_window(ui.ctx(), &alive);
                                }
                                if ui
                                    .button(padada_core::i18n::tr(lang, "关闭全部钉图", "Close all pins"))
                                    .clicked()
                                {
                                    enqueue_pin_command(ui.ctx(), &commands, PinCommand::CloseAll);
                                }
                            });
                            }

                            // 右下角缩放手柄：保持原图宽高比。
                            let grip = egui::Rect::from_min_size(
                                pos2(rect.max.x - 18.0, rect.max.y - 18.0),
                                vec2(18.0, 18.0),
                            );
                            let rz = ui.interact(
                                grip,
                                Id::unique(("pin-resize", seq)),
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
                            if rz.hovered() || rz.dragged() {
                                let a = padada_ui::theme::accent();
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
                            }

                            if resp.as_ref().is_some_and(|r| r.drag_started())
                                && !rz.hovered()
                                && !bar_hover
                            {
                                if ui.input(|i| i.modifiers.command) {
                                    let out = padada_platform::drag::drag_out(&title, &image);
                                    if let Err(e) = out {
                                        *status
                                            .lock()
                                            .unwrap_or_else(|e| e.into_inner()) =
                                            Some((format!("拖出失败：{e}"), Instant::now()));
                                    }
                                } else {
                                    ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                                }
                            }
                            // 不再用“双击关闭”：钉图窗口会跟着鼠标移动，连续拖动容易被
                            // egui 判成双击，表现为“拖几次就关几次”。关窗只留 Esc / X / ×。
                            if ui.input(|i| {
                                i.key_pressed(Key::Escape) || i.key_pressed(Key::X)
                            }) {
                                close_pin_window(ui.ctx(), &alive);
                            }
                        });
                },
            );
        }
        self.pins.retain(|p| p.alive.load(Ordering::Relaxed));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_fit_size_keeps_aspect_for_wide_and_tall() {
        for (w, h) in [(2400u32, 600u32), (600, 2400), (1000, 1000)] {
            let s = pin_fit_size(w, h, 2.0, 560.0);
            let want = w as f32 / h as f32;
            assert!((s.x / s.y - want).abs() < 0.001, "{w}x{h} -> {s:?}");
            assert!(s.x <= 560.0 + 0.01 && s.y <= 560.0 + 0.01);
        }
    }

    #[test]
    fn cascade_pin_pos_offsets_stacked_pins_and_stays_on_monitor() {
        let mon = padada_core::Rect::new(0.0, 0.0, 1536.0, 960.0);
        let size = egui::vec2(1120.0, 700.0);
        let p1 = cascade_pin_pos(pos2(0.0, 0.0), size, mon, &[]);
        let p2 = cascade_pin_pos(pos2(0.0, 0.0), size, mon, &[p1]);
        assert!((p2.x - p1.x).abs() > 8.0 || (p2.y - p1.y).abs() > 8.0);
        assert!(p2.x >= 4.0 && p2.x + size.x <= mon.right() - 4.0 + 0.01);
        assert!(p2.y >= 4.0 && p2.y + size.y <= mon.bottom() - 4.0 + 0.01);
    }
}

/// 文本贴图正文：复用 pin 视口，只读可划选；拖动顶栏移动，Esc/× 关闭。
fn text_pin_ui(
    ui: &mut egui::Ui,
    text: &str,
    alive: &Arc<AtomicBool>,
    seq: u64,
    lang: Lang,
    commands: &Arc<Mutex<Vec<PinCommand>>>,
) {
    let full = ui.max_rect();
    ui.painter()
        .rect_filled(full, egui::CornerRadius::ZERO, padada_ui::theme::bg_popover());
    ui.painter().rect_stroke(
        full,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0, padada_ui::theme::border_popover()),
        egui::StrokeKind::Inside,
    );
    let header_h = 34.0;
    let header = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), header_h));
    let close_rect = egui::Rect::from_center_size(
        egui::pos2(full.right() - 18.0, full.top() + 17.0),
        egui::vec2(24.0, 24.0),
    );
    let drag_rect = egui::Rect::from_min_max(
        header.min,
        egui::pos2(close_rect.left() - 4.0, header.max.y),
    );
    let drag = ui.interact(
        drag_rect,
        egui::Id::unique(("pin-text-drag", seq)),
        egui::Sense::drag(),
    );
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    ui.painter().text(
        egui::pos2(header.left() + 12.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        padada_core::i18n::tr(lang, "已钉住的文字", "Pinned OCR text"),
        egui::FontId::proportional(13.0),
        padada_ui::theme::text_secondary(),
    );
    if ui
        .put(
            close_rect,
            egui::Button::new(
                egui::RichText::new("×")
                    .size(16.0)
                    .color(padada_ui::theme::text_secondary()),
            )
            .frame(false),
        )
        .clicked()
    {
        close_pin_window(ui.ctx(), alive);
    }
    ui.painter().line_segment(
        [
            egui::pos2(full.left(), header.bottom()),
            egui::pos2(full.right(), header.bottom()),
        ],
        egui::Stroke::new(1.0, padada_ui::theme::border_divider()),
    );

    let body = egui::Rect::from_min_max(
        egui::pos2(full.left() + 12.0, header.bottom() + 8.0),
        egui::pos2(full.right() - 12.0, full.bottom() - 8.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        let text_frame = egui::Frame::NONE
            .fill(padada_ui::theme::bg_input())
            .stroke(egui::Stroke::new(1.0, padada_ui::theme::border_input()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(8.0);
        let mut buffer = text.to_owned();
        let frame_resp = text_frame.show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height((body.height() - 40.0).max(40.0))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut buffer)
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .desired_rows(6),
                    )
                })
                .inner
        });
        let resp = frame_resp.inner;
        resp.context_menu(|ui| {
            if ui
                .button(padada_core::i18n::tr(lang, "复制全部", "Copy all"))
                .clicked()
            {
                let _ = padada_platform::clipboard::copy_text(text);
            }
            if ui
                .button(padada_core::i18n::tr(lang, "另存为文本…", "Save as text…"))
                .clicked()
            {
                enqueue_pin_command(ui.ctx(), commands, PinCommand::SaveTextAs(text.to_owned()));
            }
            ui.separator();
            if ui
                .button(padada_core::i18n::tr(lang, "关闭全部钉图", "Close all pins"))
                .clicked()
            {
                enqueue_pin_command(ui.ctx(), commands, PinCommand::CloseAll);
            }
            let _ = alive;
        });
        let (w, color) = if resp.has_focus() {
            (1.5, padada_ui::theme::border_focus())
        } else {
            (1.0, padada_ui::theme::border_input())
        };
        ui.painter().rect_stroke(
            resp.rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(w, color),
            egui::StrokeKind::Inside,
        );
        ui.add_space(6.0);
        if padada_ui::widgets::button_enabled(
            ui,
            padada_core::i18n::tr(lang, "复制全部", "Copy all"),
            padada_ui::widgets::ButtonVariant::Secondary,
            padada_ui::widgets::ButtonSize::Sm,
            true,
        )
        .clicked()
        {
            let _ = padada_platform::clipboard::copy_text(text);
        }
    });
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        close_pin_window(ui.ctx(), alive);
    }
}
