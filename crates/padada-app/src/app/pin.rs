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
}

const PIN_MAX_W: u32 = 1400;
const PIN_MAX_POINTS: f32 = 560.0;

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
    pub(crate) fn pin_current(&mut self, ctx: &Context) {
        let Some(img) = self.doc.as_ref().map(export::render) else {
            return;
        };
        self.pin_image(ctx, &img);
        // 钉图后收起编辑器，让贴图窗口真正可操作（尤其是 Ctrl+拖动拖出）。
        // 录制中保留编辑器，避免打断录制控制。
        if self.recorder.is_none() {
            self.go_hidden(ctx);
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
            pos: {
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
                point.map(|p| {
                    pos2(
                        p.x.clamp(
                            mon.x + 4.0,
                            (mon.right() - size.x - 4.0).max(mon.x + 4.0),
                        ),
                        p.y.clamp(
                            mon.y + 4.0,
                            (mon.bottom() - size.y - 4.0).max(mon.y + 4.0),
                        ),
                    )
                })
            },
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

    /// 消化贴图窗口发回主线程的动作。
    pub(crate) fn poll_pin_commands(&mut self, ctx: &Context) {
        let commands = {
            let mut q = self.pin_commands.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *q)
        };
        for cmd in commands {
            match cmd {
                PinCommand::Edit(image) => self.open_image_doc(ctx, image),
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
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let rect = ui.max_rect();
                            let mut size = *size_handle.lock().unwrap_or_else(|e| e.into_inner());
                            // 滚轮缩放（保持比例）；Ctrl+滚轮调透明度。
                            let (scroll, ctrl) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command));
                            if scroll.abs() > 0.01 && rect.contains(ui.ctx().pointer_hover_pos().unwrap_or(pos2(-1.0, -1.0))) {
                                if ctrl {
                                    let mut a = *alpha.lock().unwrap_or_else(|e| e.into_inner());
                                    a = (a + scroll * 0.0015).clamp(0.2, 1.0);
                                    *alpha.lock().unwrap_or_else(|e| e.into_inner()) = a;
                                    let _ = padada_platform::window_pin::set_window_alpha(&title, a);
                                } else {
                                    let scale = (1.0 + scroll * 0.0015).clamp(0.5, 2.0);
                                    let w = (size.x * scale).clamp(80.0, 1400.0);
                                    size = vec2(w, (w / aspect).max(40.0));
                                    *size_handle.lock().unwrap_or_else(|e| e.into_inner()) = size;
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

                            // 右键菜单：复制 / 关闭（后续可加保存）。
                            let canvas = ui.interact(
                                rect,
                                Id::unique(("pin-canvas", seq)),
                                Sense::click(),
                            );
                            canvas.context_menu(|ui| {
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
                                    commands
                                        .lock()
                                        .unwrap_or_else(|e| e.into_inner())
                                        .push(PinCommand::Edit((*image).clone()));
                                }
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
                                if ui
                                    .button(padada_core::i18n::tr(lang, "关闭贴图", "Close pin"))
                                    .clicked()
                                {
                                    alive.store(false, Ordering::Relaxed);
                                    ui.data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("pin-alpha-target", seq))));
                                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                                }
                            });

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
                                            Id::unique(("pin-tool", i, *kind)),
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
                                                commands
                                                    .lock()
                                                    .unwrap_or_else(|e| e.into_inner())
                                                    .push(PinCommand::Edit((*image).clone()));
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
                                                alive.store(false, Ordering::Relaxed);
                                                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                                            }
                                            _ => {}
                                        }
                                    }
                                    x += btn + gap;
                                }
                                if let Some(st) = status_text {
                                    let chip = egui::Rect::from_min_size(
                                        pos2(bar.min.x, bar.max.y + 5.0),
                                        vec2(200.0, 22.0),
                                    );
                                    painter.rect_filled(
                                        chip,
                                        egui::CornerRadius::from(5),
                                        Color32::from_black_alpha(175),
                                    );
                                    padada_ui::widgets::text_ink_centered(
                                        &painter,
                                        chip,
                                        &st,
                                        egui::FontId::proportional(11.0),
                                        Color32::WHITE,
                                        196.0,
                                    );
                                }
                            }

                            // 第一次点击常常落在“工具条刚出现”的那一帧，egui 还没把按钮登记为
                            // 可点击控件，于是第一下点空、要再点一次。这里按几何直接处理 ×，
                            // 保证第一次点击就能关闭。
                            if in_bar {
                                if let Some(p) = pointer {
                                    if ui.input(|i| i.pointer.any_pressed()) {
                                        let avail = (rect.width() - 16.0).max(0.0);
                                        let count: usize = if avail >= 184.0 { 6 } else if avail >= 154.0 { 5 } else if avail >= 124.0 { 4 } else { 3 };
                                        let close_rect = egui::Rect::from_min_size(
                                            pos2(
                                                rect.min.x + 8.0 + 3.0 + (count.saturating_sub(1)) as f32 * 30.0,
                                                rect.min.y + 8.0 + 2.0,
                                            ),
                                            vec2(28.0, 26.0),
                                        );
                                        if close_rect.contains(p) {
                                            alive.store(false, Ordering::Relaxed);
                                            ui.data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("pin-alpha-target", seq))));
                                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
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
                                    Id::unique("pin-surface"),
                                    Sense::click_and_drag(),
                                ))
                            };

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
}
