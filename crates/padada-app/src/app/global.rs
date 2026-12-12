//! 全局快捷键分发、倒计时视图、剪贴板/全屏入口。
//!
//! 这里只做「收到一个动作后走哪个用例」，不重复 capture/edit/output 里已有的实现。

use std::time::{Duration, Instant};

use padada_core::shortcut::Action;
use padada_core::{Doc, Rect};
use padada_platform::hotkey::HotkeyEvent;
use padada_ui::tex;
use egui::{pos2, Key, Ui};

use super::mode::{ScrollCapture, ScrollShotPhase};
use super::image_picker::ImagePick;
use super::{App, Mode};

fn crop_frame(img: &image::RgbaImage, sel: padada_core::Rect) -> Option<image::RgbaImage> {
    let x = sel.x.round().max(0.0) as u32;
    let y = sel.y.round().max(0.0) as u32;
    let w = sel.w.round().max(1.0) as u32;
    let h = sel.h.round().max(1.0) as u32;
    let x1 = (x + w).min(img.width());
    let y1 = (y + h).min(img.height());
    if x1 <= x || y1 <= y || x >= img.width() || y >= img.height() {
        return None;
    }
    Some(image::imageops::crop_imm(img, x, y, x1 - x, y1 - y).to_image())
}

impl App {
    /// 全局快捷键（任何窗口状态下都可能到达）。
    pub(crate) fn handle_hotkey(&mut self, ctx: &egui::Context, ev: HotkeyEvent) {
        self.debug_log(&format!("hotkey {:?} mode={:?}", ev.action, self.mode));
        use Action::*;
        match ev.action {
            Capture => {
                if matches!(self.mode, Mode::Hidden | Mode::Settings) {
                    if ev.countdown {
                        self.begin_countdown(ctx);
                    } else {
                        self.begin_capture(ctx);
                    }
                }
            }
            CaptureFullScreen => {
                if !matches!(self.mode, Mode::Capture | Mode::Countdown | Mode::Edit) {
                    self.begin_fullscreen_capture(ctx);
                }
            }
            CopyToClipboard => {
                if self.mode == Mode::Edit {
                    self.copy_current(ctx);
                }
            }
            SaveToFile => {
                if self.mode == Mode::Edit {
                    self.save_current(ctx);
                }
            }
            PrevCapture => {
                if self.mode == Mode::Edit {
                    self.cycle_history(ctx, -1);
                }
            }
            NextCapture => {
                if self.mode == Mode::Edit {
                    self.cycle_history(ctx, 1);
                }
            }
            HistoryPanel => {
                self.settings_tab = padada_ui::settings_panel::SettingsTab::History;
                self.show_settings_window(ctx);
            }
            Eyedropper => {
                if self.mode == Mode::Edit {
                    self.tool = padada_core::Tool::Select;
                    self.hand_tool = false;
                    self.eyedropper = true;
                } else {
                    self.toast("请先进入编辑");
                }
            }
            EditClipboardImage => self.edit_clipboard_image(ctx),
            EditSelectedImage => self.pick_image_to_edit(ctx),
            QuickPin | PinCurrentOrClipboard | PinSelectedImage => {
                if self.mode == Mode::Edit {
                    self.pin_current(ctx);
                } else {
                    self.pin_clipboard_image(ctx);
                }
            }
            Ocr | CopyImageText => {
                if self.mode == Mode::Edit {
                    self.start_ocr(ctx);
                } else {
                    self.toast("请先进入编辑");
                }
            }
            TranslateCapture => {
                if self.mode == Mode::Edit {
                    self.start_screenshot_translate(ctx);
                } else {
                    self.toast("请先进入编辑");
                }
            }
            UploadFile => {
                if self.mode == Mode::Edit {
                    self.start_upload(ctx);
                } else {
                    self.toast("请先进入编辑");
                }
            }
            Record => self.toggle_recording_from_global(ctx),
            MergeImages => self.merge_images(ctx),
            PinClipboardText => {
                match padada_platform::clipboard::read_clipboard_text() {
                    Ok(Some(text)) if !text.trim().is_empty() => {
                        let img = padada_core::export::text_card(&text);
                        self.pin_image(ctx, &img);
                    }
                    Ok(_) => self.toast("剪贴板里没有文本"),
                    Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // 倒计时
    // ------------------------------------------------------------------

    pub(crate) fn begin_countdown(&mut self, ctx: &egui::Context) {
        let Some(target) = padada_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        // 先抓冻结帧、再倒数：倒数窗口本身是全屏置顶的，如果等倒数结束再抓，
        // 抓到的是我们自己的黑窗口。先冻结既避开自我捕获，也让用户看到"这一刻"。
        self.begin_capture_on(ctx, target.bounds);
        if self.mode != Mode::Capture {
            return;
        }
        let secs = self.settings.countdown_secs.max(1);
        self.countdown_total = secs;
        self.countdown_bounds = Some(target.bounds);
        self.countdown_until = Some(Instant::now() + Duration::from_secs(secs as u64));
        self.mode = Mode::Countdown;
        ctx.request_repaint();
    }

    pub(crate) fn view_countdown(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.cancel_countdown(&ctx);
            return;
        }
        let Some(until) = self.countdown_until else {
            self.cancel_countdown(&ctx);
            return;
        };
        let remain = until.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32;
        if remain == 0 {
            // 冻结帧已经抓好了，直接回到框选态，不再抓第二次。
            self.countdown_until = None;
            self.mode = Mode::Capture;
            ctx.request_repaint();
            return;
        }
        let Some(texture) = self.frozen_tex.as_ref() else {
            self.cancel_countdown(&ctx);
            return;
        };
        let view = padada_ui::countdown::CountdownView {
            texture,
            remaining: remain,
            total: self.countdown_total,
            lang: self.settings.lang,
        };
        padada_ui::countdown::show(ui, &view);
        ctx.request_repaint_after(Duration::from_millis(40));
    }

    fn cancel_countdown(&mut self, ctx: &egui::Context) {
        self.countdown_until = None;
        self.countdown_bounds = None;
        self.go_hidden(ctx);
    }

    // ------------------------------------------------------------------
    // 全屏截图 / 外部图片进编辑器 / 剪贴板
    // ------------------------------------------------------------------

    pub(crate) fn begin_fullscreen_capture(&mut self, ctx: &egui::Context) {
        let Some(target) = padada_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        let Ok(snapshot) = padada_platform::capture_screen(target.bounds) else {
            self.toast("抓屏失败");
            return;
        };
        let img = snapshot.image;
        let (px_w, px_h) = (img.width(), img.height());
        let (w, h) = (px_w as f32, px_h as f32);
        self.capture_pixels = Some((px_w, px_h));
        // 整屏截图是"直进编辑器"：选区盖满屏幕，背景层整帧跳过，
        // 冻结帧纹理和 CPU 副本都用不上。以前这里 upload 一份、clone 一份、
        // doc 再拿走一份 = 同一张图存三份（4K 下 71MB）；现在只留 doc 那份。
        self.frozen = None;
        self.frozen_tex = None;
        self.screen_bounds = snapshot.bounds;
        self.screen_scale = if snapshot.bounds.w > 0.0 {
            w / snapshot.bounds.w
        } else {
            1.0
        };
        self.selection = Some(Rect::new(0.0, 0.0, w, h));
        self.selection_is_window = false;
        self.enter_editor_canvas();
        // Arc 共享：doc 直接持有这张图，不再复制。
        self.doc = Some(Doc::from_arc(std::sync::Arc::new(img)));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, target.bounds);
        self.rebuild_preview(ctx);
        // 编辑态用不到抓屏会话（4K 下 ~33MB），立刻放掉；下次唤起重建约 10ms。
        padada_platform::drop_capture_session();
    }

    pub(crate) fn edit_clipboard_image(&mut self, ctx: &egui::Context) {
        match padada_platform::clipboard::read_clipboard_image() {
            Ok(Some(img)) => self.open_image_doc(ctx, img),
            Ok(None) => self.toast("剪贴板里没有图片"),
            Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
        }
    }

    pub(crate) fn pin_clipboard_image(&mut self, ctx: &egui::Context) {
        match padada_platform::clipboard::read_clipboard_image() {
            Ok(Some(img)) => self.pin_image(ctx, &img),
            Ok(None) => self.toast("剪贴板里没有图片"),
            Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
        }
    }

    fn pick_image_to_edit(&mut self, ctx: &egui::Context) {
        self.start_image_pick(ctx, ImagePick::Open);
    }

    /// 把一张外部图片放进编辑器（剪贴板 / 文件 / 历史共用）。
    pub(crate) fn open_image_doc(&mut self, ctx: &egui::Context, img: image::RgbaImage) {
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        self.frozen = None;
        self.frozen_tex = None;
        self.capture_pixels = None;
        self.screen_bounds = bounds;
        self.selection = None;
        self.selection_is_window = false;
        self.enter_editor_canvas();
        self.doc = Some(Doc::new(img));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, bounds);
        self.rebuild_preview(ctx);
    }

    /// 合并图片：多选文件 → 竖向拼接 → 进编辑器。
    /// 把剪贴板文本生成二维码，进编辑器。
    pub(crate) fn qr_from_clipboard(&mut self, ctx: &egui::Context) {
        match padada_platform::clipboard::read_clipboard_text() {
            Ok(Some(text)) if !text.trim().is_empty() => {
                match padada_core::qrcode::render(&text, 6) {
                    Some(img) => self.open_image_doc(ctx, img),
                    None => self.toast("文本太长，无法生成二维码"),
                }
            }
            Ok(_) => self.toast("剪贴板里没有文本"),
            Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
        }
    }

    pub(crate) fn merge_images(&mut self, ctx: &egui::Context) {
        self.start_image_pick(ctx, ImagePick::Merge);
    }

    // ------------------------------------------------------------------
    // 滚动截图
    // ------------------------------------------------------------------

    const SCROLL_STATUS_W: f32 = 320.0;
    const SCROLL_STATUS_H: f32 = 116.0;

    #[allow(dead_code)] // 滚动截图改版期间保留，入口暂时关闭。
    pub(crate) fn begin_scroll_capture(&mut self, ctx: &egui::Context) {
        let (Some(doc), Some(sel)) = (self.doc.as_ref(), self.selection) else {
            self.toast("请先框选一个区域");
            return;
        };
        let initial = padada_core::export::render(doc);
        if initial.width() < 2 || initial.height() < 2 {
            self.toast("选区太小");
            return;
        }
        let bounds = self.screen_bounds;
        let scale = self.screen_scale.max(0.0001);
        // 状态窗原来贴着屏幕底边（bounds 含任务栏），按钮会被任务栏盖住点不到；
        // 抬到任务栏上方，并且尽量放在选区之外，避免每帧抓屏都要把它挪走。
        let sel_screen = egui::Rect::from_min_max(
            pos2(bounds.x + sel.x / scale, bounds.y + sel.y / scale),
            pos2(
                bounds.x + (sel.x + sel.w) / scale,
                bounds.y + (sel.y + sel.h) / scale,
            ),
        );
        let panel = |x: f32, y: f32| {
            egui::Rect::from_min_size(
                pos2(x, y),
                egui::vec2(Self::SCROLL_STATUS_W, Self::SCROLL_STATUS_H),
            )
        };
        let bottom_right = pos2(
            bounds.x + bounds.w - Self::SCROLL_STATUS_W - 16.0,
            bounds.y + bounds.h - Self::SCROLL_STATUS_H - 64.0,
        );
        let top_right = pos2(
            bounds.x + bounds.w - Self::SCROLL_STATUS_W - 16.0,
            bounds.y + 16.0,
        );
        let top_left = pos2(bounds.x + 16.0, bounds.y + 16.0);
        let bottom_left = pos2(
            bounds.x + 16.0,
            bounds.y + bounds.h - Self::SCROLL_STATUS_H - 64.0,
        );
        let status_pos = [bottom_right, top_right, top_left, bottom_left]
            .into_iter()
            .find(|p| !panel(p.x, p.y).intersects(sel_screen))
            .unwrap_or(bottom_right);
        let scroll_pt = pos2(
            bounds.x + (sel.x + sel.w * 0.5) / scale,
            bounds.y + (sel.y + sel.h * 0.5) / scale,
        );
        self.scroll = Some(ScrollCapture {
            stitched: initial.clone(),
            prev: initial,
            selection: sel,
            bounds,
            scale,
            status_pos,
            frames: 0,
            misses: 0,
            stalls: 0,
            last_shot: Instant::now() - Duration::from_secs(1),
            hint: None,
            // 手动模式直接开始：面板按钮在缩小的窗口里可能收不到点击，
            // 但 Enter 完成 / Esc 取消 / 停滚自动完成都不依赖按钮。
            started: true,
            auto: false,
            scroll_pt,
            last_change: Instant::now(),
            shot_phase: ScrollShotPhase::Idle,
        });
        self.mode = Mode::Scroll;
        self.show_scroll_status(ctx);
    }

    #[allow(dead_code)]
    fn show_scroll_status(&self, ctx: &egui::Context) {
        let Some(sc) = self.scroll.as_ref() else {
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            Self::SCROLL_STATUS_W,
            Self::SCROLL_STATUS_H,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(sc.status_pos));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub(crate) fn view_scroll(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.scroll_preview_open {
                self.close_scroll_preview(&ctx);
            } else {
                self.finish_scroll(&ctx, false);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.toggle_scroll_preview(&ctx);
            // 关预览的那一帧先把窗口挪回 status_pos，等它落地；否则同一帧会带着
            // 「已移开」的旧相位直接抓屏，把状态窗/900×700 预览窗烧进长图。
            ctx.request_repaint();
            return;
        }
        // 预览打开时暂停抓帧，让用户安静看长图；P/Esc 返回后继续。
        if self.scroll_preview_open {
            self.show_scroll_preview(&ctx, ui);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            self.finish_scroll(&ctx, true);
            return;
        }
        let Some(sc) = self.scroll.as_ref() else {
            self.mode = Mode::Edit;
            return;
        };
        let frames = sc.frames;
        let height = sc.stitched.height();
        let hint = sc.hint.clone();
        let auto = sc.auto;
        let started = sc.started;
        // 手动抓得更勤：每 200ms 一帧，鼠标滚轮的步长小一点，重叠更容易命中，
        // 长图里就不容易缺一段。自动模式要等页面滚完，保留 450ms。
        let interval = if sc.auto { 450 } else { 200 };
        // 分段抓屏的等待阶段也要进来推进（按 resume_at 等待，不按抓屏间隔）。
        let waiting = !matches!(sc.shot_phase, ScrollShotPhase::Idle);
        let due = waiting || sc.last_shot.elapsed() >= Duration::from_millis(interval);
        let action = {
            let view = padada_ui::scroll::ScrollView {
                frames,
                height,
                lang: self.settings.lang,
                hint: hint.as_deref(),
                auto,
                started,
            };
            padada_ui::scroll::show(ui, &view)
        };
        match action {
            Some(padada_ui::scroll::ScrollAction::Done) => {
                self.finish_scroll(&ctx, true);
                return;
            }
            Some(padada_ui::scroll::ScrollAction::Cancel) => {
                self.finish_scroll(&ctx, false);
                return;
            }
            Some(padada_ui::scroll::ScrollAction::ToggleAuto) => {
                if let Some(sc) = self.scroll.as_mut() {
                    sc.auto = !sc.auto;
                    sc.stalls = 0;
                    sc.hint = None;
                    if !sc.auto {
                        padada_platform::restore_pointer();
                    }
                }
            }
            Some(padada_ui::scroll::ScrollAction::StartAuto) => {
                if let Some(sc) = self.scroll.as_mut() {
                    sc.started = true;
                    sc.auto = true;
                    sc.stalls = 0;
                    sc.last_shot = Instant::now() - Duration::from_secs(1);
                }
            }
            Some(padada_ui::scroll::ScrollAction::StartManual) => {
                padada_platform::restore_pointer();
                if let Some(sc) = self.scroll.as_mut() {
                    sc.started = true;
                    sc.auto = false;
                    sc.stalls = 0;
                    sc.last_shot = Instant::now() - Duration::from_secs(1);
                    sc.hint = None;
                }
            }
            None => {}
        }
        if started && due {
            self.capture_scroll_step(&ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// P：把滚动面板临时放大成长图预览（再按 P / Esc 返回）。
    fn toggle_scroll_preview(&mut self, ctx: &egui::Context) {
        if self.scroll_preview_open {
            self.close_scroll_preview(ctx);
            return;
        }
        self.scroll_preview_open = true;
        self.scroll_preview_zoom = 1.0;
        self.scroll_preview_offset = egui::Vec2::ZERO;
        self.scroll_preview_at = Instant::now() - Duration::from_secs(1);
        // 预览会把窗口挪到屏幕中央；期间不抓屏，恢复后必须重新判断 move_aside。
        if let Some(sc) = self.scroll.as_mut() {
            sc.shot_phase = ScrollShotPhase::Idle;
        }
        let b = self.screen_bounds;
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ))
        ;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(900.0, 700.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(
            b.x + (b.w - 900.0) * 0.5,
            b.y + (b.h - 700.0) * 0.5,
        )));
        ctx.request_repaint();
    }

    fn close_scroll_preview(&mut self, ctx: &egui::Context) {
        self.scroll_preview_open = false;
        self.scroll_preview_tex = None;
        if let Some(sc) = self.scroll.as_mut() {
            // 预览把窗口挪到过屏幕中央；回到状态窗后必须让下一次抓屏重新算 move_aside，
            // 不能沿用「已移开」的旧相位（否则会把状态窗直接拍进长图）。
            sc.shot_phase = ScrollShotPhase::Idle;
            let status_pos = sc.status_pos;
            // 预览把窗口层级改成了 Normal；关掉后要恢复状态窗原本的置顶，
            // 否则它会落到别的窗口后面，用户连「完成/取消」都点不到（实测）。
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                Self::SCROLL_STATUS_W,
                Self::SCROLL_STATUS_H,
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(status_pos));
        }
        ctx.request_repaint();
    }

    fn show_scroll_preview(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        if self.scroll_preview_at.elapsed() >= Duration::from_millis(600) {
            if let Some(sc) = self.scroll.as_ref() {
                let (w, h) = (
                    sc.stitched.width().max(1) as f32,
                    sc.stitched.height().max(1) as f32,
                );
                let scale = (1400.0 / w).min(1600.0 / h).min(1.0);
                let tw = (w * scale).round().max(1.0) as u32;
                let th = (h * scale).round().max(1.0) as u32;
                let img = image::imageops::resize(
                    &sc.stitched,
                    tw,
                    th,
                    image::imageops::FilterType::Triangle,
                );
                self.scroll_preview_tex = Some(tex::upload(ctx, "scroll-preview", &img));
                self.scroll_preview_at = Instant::now();
            }
        }
        let full = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(full, 0, padada_ui::theme::toolbar_bg());
        if let Some(t) = &self.scroll_preview_tex {
            let ts = t.size_vec2();
            let fit = (full.width() / ts.x).min(full.height() / ts.y).min(1.0);
            let zoom = self.scroll_preview_zoom.clamp(0.5, 8.0);
            let draw = ts * fit * zoom;
            let rect =
                egui::Rect::from_center_size(full.center() + self.scroll_preview_offset, draw);
            painter.image(
                t.id(),
                rect,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let resp = ui.interact(
            full,
            egui::Id::unique("scroll-preview"),
            egui::Sense::drag(),
        );
        if resp.dragged() {
            self.scroll_preview_offset += resp.drag_delta();
        }
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            self.scroll_preview_zoom =
                (self.scroll_preview_zoom * (1.0 + wheel * 0.0015)).clamp(0.5, 8.0);
        }
        padada_ui::widgets::text_ink_centered(
            painter,
            egui::Rect::from_min_size(
                pos2(full.left(), full.bottom() - 28.0),
                egui::vec2(full.width(), 22.0),
            ),
            "滚轮缩放 · 拖动平移 · P/Esc 返回",
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
            full.width() - 20.0,
        );
        ctx.request_repaint_after(Duration::from_millis(60));
    }

    fn capture_scroll_step(&mut self, ctx: &egui::Context) {
        let Some(mut sc) = self.scroll.take() else {
            return;
        };
        let now = Instant::now();
        let mut already_moved = false;
        match sc.shot_phase {
            ScrollShotPhase::MovedAway { resume_at } => {
                if now < resume_at {
                    self.scroll = Some(sc);
                    ctx.request_repaint_after(resume_at.saturating_duration_since(now));
                    return;
                }
                // 只信相位不够：预览/其它视口命令可能已经把窗口挪回来了。
                // 用外壳读根窗口的真实位置；确实在屏幕外才继续这次抓屏，
                // 否则回 Idle，重新走移开流程。
                if padada_shell::root_is_offscreen() {
                    // 状态窗已经移出屏幕，继续这一次抓屏（不重新计抓屏间隔）。
                    already_moved = true;
                } else {
                    sc.shot_phase = ScrollShotPhase::Idle;
                }
            }
            ScrollShotPhase::Restored { resume_at } => {
                if now < resume_at {
                    self.scroll = Some(sc);
                    ctx.request_repaint_after(resume_at.saturating_duration_since(now));
                    return;
                }
                sc.shot_phase = ScrollShotPhase::Idle;
            }
            ScrollShotPhase::Idle => {}
        }
        // 抓屏间隔只在「开始新的一次抓屏」时重置；等待阶段不计时，
        // 否则每一帧都会把 auto 的 450ms / 手动的 200ms 往后推。
        if !already_moved {
            let interval = if sc.auto {
                Duration::from_millis(450)
            } else {
                Duration::from_millis(200)
            };
            let elapsed = sc.last_shot.elapsed();
            if elapsed < interval {
                self.scroll = Some(sc);
                ctx.request_repaint_after(interval - elapsed);
                return;
            }
            sc.last_shot = now;
        }
        let status = egui::Rect::from_min_size(
            sc.status_pos,
            egui::vec2(Self::SCROLL_STATUS_W, Self::SCROLL_STATUS_H),
        );
        let sel_screen = egui::Rect::from_min_max(
            pos2(
                sc.bounds.x + sc.selection.x / sc.scale,
                sc.bounds.y + sc.selection.y / sc.scale,
            ),
            pos2(
                sc.bounds.x + (sc.selection.x + sc.selection.w) / sc.scale,
                sc.bounds.y + (sc.selection.y + sc.selection.h) / sc.scale,
            ),
        );
        let move_aside = status.intersects(sel_screen);
        if move_aside && !already_moved {
            // 状态窗压住选区：先移开，这一帧不抓。下一帧（90ms 后）再拍，
            // 期间 UI 线程照常处理事件，不再 sleep（铁律六·32）。
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(-4000.0, -4000.0)));
            sc.shot_phase = ScrollShotPhase::MovedAway {
                resume_at: now + Duration::from_millis(90),
            };
            self.scroll = Some(sc);
            ctx.request_repaint_after(Duration::from_millis(90));
            return;
        }
        let shot = padada_platform::capture_screen(sc.bounds);
        if already_moved {
            // 抓完立刻把状态窗移回，给 30ms 让合成器落地再开始下一轮。
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(sc.status_pos));
            sc.shot_phase = ScrollShotPhase::Restored {
                resume_at: Instant::now() + Duration::from_millis(30),
            };
        }
        match shot {
            Ok(snapshot) => {
                if let Some(frame) = crop_frame(&snapshot.image, sc.selection) {
                    match padada_core::stitch::step(&sc.prev, &frame) {
                        padada_core::stitch::Step::Appended(added) => {
                            let w = sc.stitched.width();
                            let h0 = sc.prev.height();
                            let next_h = sc.stitched.height().saturating_add(added);
                            if next_h > 20_000 || added == 0 || added > h0 {
                                sc.hint = Some("已达到最大高度，点击完成".into());
                            } else {
                                // step 只告诉我们 overlap；真正接上去的是 next 末尾 added 行，
                                // 这样长图才会一帧一帧往上长，而不是每次都被两张帧的临时图覆盖。
                                let strip = image::imageops::crop_imm(
                                    &frame,
                                    0,
                                    h0 - added,
                                    w,
                                    added,
                                )
                                .to_image();
                                let mut out =
                                    image::RgbaImage::new(w, sc.stitched.height() + added);
                                image::imageops::overlay(&mut out, &sc.stitched, 0, 0);
                                image::imageops::overlay(
                                    &mut out,
                                    &strip,
                                    0,
                                    sc.stitched.height() as i64,
                                );
                                sc.stitched = out;
                                sc.prev = frame;
                                sc.frames += 1;
                                sc.misses = 0;
                                sc.stalls = 0;
                                sc.last_change = Instant::now();
                                sc.hint = None;
                            }
                        }
                        padada_core::stitch::Step::Unchanged => {
                            sc.misses = 0;
                            sc.stalls += 1;
                            sc.hint = Some(if sc.auto {
                                "自动滚动中…".into()
                            } else {
                                "请滚动页面；停止约 3 秒后自动完成".into()
                            });
                        }
                        padada_core::stitch::Step::NoOverlap => {
                            // 滚太快没对上重叠：整帧接上去，宁可重复一屏也不丢内容。
                            let w = sc.stitched.width();
                            let h0 = frame.height();
                            let mut out =
                                image::RgbaImage::new(w, sc.stitched.height() + h0);
                            image::imageops::overlay(&mut out, &sc.stitched, 0, 0);
                            image::imageops::overlay(
                                &mut out,
                                &frame,
                                0,
                                sc.stitched.height() as i64,
                            );
                            sc.stitched = out;
                            sc.prev = frame;
                            sc.frames += 1;
                            sc.misses = 0;
                            sc.stalls = 0;
                            sc.last_change = Instant::now();
                            sc.hint = Some("重叠不足，已整帧接上".into());
                        }
                    }
                } else {
                    sc.misses += 1;
                    sc.hint = Some("选区超出屏幕".into());
                }
            }
            Err(e) => {
                sc.misses += 1;
                sc.hint = Some(format!("抓屏失败：{e}"));
            }
        }
        // 手动模式只在用户明确结束（Enter / Esc / 面板按钮）时收尾，
        // 不再因为“停了几秒”自动暂停——用户可能只是在看页面。
        // 连续抓屏失败 40 次才放弃，避免设备异常时无限空转。
        let stop = (sc.auto && sc.stalls >= 3)
            || sc.misses >= 40
            || sc.stitched.height() > 20_000;
        // 抓完这一帧再把页面往前滚，下一次 tick（450ms 后）抓滚过的内容。
        if sc.auto && !stop {
            let x = sc.scroll_pt.x * sc.scale;
            let y = sc.scroll_pt.y * sc.scale;
            if let Err(e) = padada_platform::scroll_wheel_at(x, y, 3) {
                sc.auto = false;
                sc.hint = Some(format!("自动滚动不可用，请手动滚动：{e}"));
            }
        }
        self.scroll = Some(sc);
        if stop {
            self.finish_scroll(ctx, true);
        } else {
            ctx.request_repaint();
        }
    }

    fn finish_scroll(&mut self, ctx: &egui::Context, keep: bool) {
        let Some(sc) = self.scroll.take() else {
            return;
        };
        self.scroll_preview_open = false;
        self.scroll_preview_tex = None;
        padada_platform::restore_pointer();
        self.fill_screen(ctx, sc.bounds);
        if keep && sc.frames > 0 {
            self.open_image_doc(ctx, sc.stitched);
            self.toast(format!("已拼接 {} 帧", sc.frames));
        } else {
            self.mode = Mode::Edit;
            if keep {
                self.toast("没有检测到滚动");
            } else {
                self.toast("已取消滚动截图");
            }
        }
    }

    /// 剪贴板文本历史：开启时把文本渲染成卡片写进历史列表。
    pub(crate) fn record_clipboard_text(&mut self, ctx: &egui::Context, text: &str) {
        if !self.settings.history_clipboard || self.settings.history_locked {
            return;
        }
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let short: String = if trimmed.chars().count() > 4000 {
            trimmed.chars().take(4000).collect()
        } else {
            trimmed.to_owned()
        };
        let img = padada_core::export::text_card(&short);
        if let Ok(entry) = padada_platform::storage::push_history_kind(
            &img,
            self.settings.history_text_limit,
            padada_core::history::HistoryKind::Text,
        ) {
            self.history.insert(0, entry);
            // 缩略图不在这里上传：隐藏态/其它页看不到历史，等真正打开历史页再懒加载。
            if self.history_popup {
                self.load_thumbs(ctx);
            }
            ctx.request_repaint();
        }
    }

    /// 剪贴板文件历史：开启时记录文件引用，不复制文件。
    pub(crate) fn record_clipboard_files(
        &mut self,
        ctx: &egui::Context,
        files: &[std::path::PathBuf],
    ) {
        if !self.settings.history_clipboard || self.settings.history_locked {
            return;
        }
        for path in files.iter().take(20) {
            if let Ok(entry) = padada_platform::storage::push_file_history(
                path,
                self.settings.history_text_limit,
            ) {
                self.history.retain(|e| e.id != entry.id);
                self.history.insert(0, entry);
            }
        }
        if self.history_popup {
            self.load_thumbs(ctx);
        }
        ctx.request_repaint();
    }

    /// 把当前画布上传到设置页启用的图床（当前实现：自定义 HTTP）。
    pub(crate) fn start_upload(&mut self, ctx: &egui::Context) {
        if self.upload_rx.is_some() {
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let Some((provider, values)) = self.active_upload_provider() else {
            self.toast("请先在设置 → 图床中启用并填好一家图床");
            return;
        };
        let provider_id = provider.id().to_owned();
        let compressed = matches!(
            self.settings.quality_upload,
            padada_core::settings::OutputQuality::Compressed
        );
        let (bytes, content_type, ext) = if compressed {
            match padada_core::encode::jpeg_bytes(&img, padada_core::encode::JPEG_QUALITY) {
                Ok(bytes) => (bytes, "image/jpeg", "jpg"),
                Err(e) => {
                    self.toast(format!("编码 JPEG 失败：{e}"));
                    return;
                }
            }
        } else {
            let mut bytes = Vec::new();
            {
                let mut cursor = std::io::Cursor::new(&mut bytes);
                if image::DynamicImage::ImageRgba8(img.clone())
                    .write_to(&mut cursor, image::ImageFormat::Png)
                    .is_err()
                {
                    self.toast("编码 PNG 失败");
                    return;
                }
            }
            (bytes, "image/png", "png")
        };
        let dir = self
            .settings
            .save_dir
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let file_name = format!("{}.{}", self.expanded_image_name(&dir, &img), ext);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let req = padada_platform::upload::UploadRequest {
                provider: provider_id,
                file_name,
                content_type: content_type.to_owned(),
                bytes,
                values,
            };
            let out = padada_platform::upload::upload_image(&req).map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.upload_rx = Some(rx);
        self.upload_provider = Some(provider.id().to_owned());
        self.toast("正在上传…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 默认图床优先，其次第一家「已启用 + 必填齐全」的图床。
    fn active_upload_provider(
        &self,
    ) -> Option<(
        padada_core::imagehost::Provider,
        std::collections::BTreeMap<String, String>,
    )> {
        let pick = |p: padada_core::imagehost::Provider| {
            let form = self.settings.imagehost.form_or_default(p);
            if form.enabled && form.is_valid(p) {
                Some((p, form.values))
            } else {
                None
            }
        };
        if let Some(id) = &self.settings.imagehost.default_provider {
            if let Some(p) = padada_core::imagehost::Provider::ALL
                .iter()
                .copied()
                .find(|p| p.id() == id)
            {
                if let Some(hit) = pick(p) {
                    return Some(hit);
                }
            }
        }
        padada_core::imagehost::Provider::ALL
            .iter()
            .copied()
            .find_map(pick)
    }

    /// 每帧非阻塞收上传结果：复制链接 + 写图床日志。
    pub(crate) fn poll_upload(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.upload_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(url)) => {
                self.upload_rx = None;
                let provider = self.upload_provider.take().unwrap_or_default();
                let link = if self.settings.imagehost.markdown_link {
                    format!("![image]({url})")
                } else {
                    url.clone()
                };
                if let Err(e) = padada_platform::clipboard::copy_text(&link) {
                    self.toast(format!("上传成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已上传并复制链接");
                }
                self.log_upload(&provider, format!("上传成功: {url}"));
            }
            Ok(Err(e)) => {
                self.upload_rx = None;
                let provider = self.upload_provider.take().unwrap_or_default();
                self.toast(format!("上传失败：{e}"));
                self.log_upload(&provider, format!("上传失败: {e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.upload_rx = None;
                self.upload_provider = None;
                self.toast("上传线程异常退出");
            }
        }
    }

    fn log_upload(&mut self, provider: &str, msg: String) {
        if provider.is_empty() {
            return;
        }
        let now = padada_platform::local_now();
        let hms = format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second);
        let line = format!("{} {msg}", padada_core::imagehost::log_stamp_of(&hms));
        self.settings.imagehost.push_log(provider, line);
        self.persist_settings();
    }

    /// 截图翻译：先 OCR，再用设置页启用的第一家完整配置的提供商翻译。
    pub(crate) fn start_screenshot_translate(&mut self, ctx: &egui::Context) {
        if self.translate_rx.is_some() {
            return;
        }
        if !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let Some((provider, values)) = self.active_translate_provider() else {
            self.toast("请先在设置 → 翻译中启用并填好一家提供商");
            return;
        };
        let target = if self.settings.lang == padada_core::Lang::Zh {
            "zh"
        } else {
            "en"
        }
        .to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = (|| -> Result<String, String> {
                let text = padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string())?;
                if text.trim().is_empty() {
                    return Ok(String::new());
                }
                let req = padada_platform::translate::TranslateRequest {
                    provider,
                    text,
                    target_lang: target,
                    values,
                };
                padada_platform::translate::translate_text(&req).map_err(|e| e.to_string())
            })();
            let _ = tx.send(out);
        });
        self.translate_rx = Some(rx);
        self.toast("正在识别并翻译…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 第一家「已启用 + 必填字段齐全」的提供商；Apple 端侧翻译在 Windows 不可用，跳过。
    fn active_translate_provider(&self) -> Option<(String, std::collections::BTreeMap<String, String>)> {
        for p in padada_core::translate::providers() {
            if p.id == "apple" {
                continue;
            }
            let form = self.settings.translate.form(p.id);
            if form.enabled && form.missing(p).is_empty() {
                return Some((p.id.to_owned(), form.values));
            }
        }
        None
    }

    /// 每帧非阻塞收翻译结果。
    pub(crate) fn poll_translate(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.translate_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                self.translate_rx = None;
                if text.trim().is_empty() {
                    self.toast("没有识别到文字");
                } else if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                    self.toast(format!("翻译成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已翻译并复制译文");
                }
            }
            Ok(Err(e)) => {
                self.translate_rx = None;
                self.toast(format!("翻译失败：{e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.translate_rx = None;
                self.toast("翻译线程异常退出");
            }
        }
    }

    /// 启动本机 OCR（后台线程，结果回主线程剪贴板）。
    pub(crate) fn start_ocr(&mut self, ctx: &egui::Context) {
        if self.ocr_rx.is_some() {
            return;
        }
        if !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.ocr_rx = Some(rx);
        self.toast("正在识别文字…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 每帧非阻塞收 OCR 结果；识别期间定时唤醒，避免窗口没事件时结果躺着。
    pub(crate) fn poll_ocr(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.ocr_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                self.ocr_rx = None;
                if text.trim().is_empty() {
                    self.toast("没有识别到文字");
                } else if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                    self.toast(format!("识别成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已识别并复制文字");
                }
            }
            Ok(Err(e)) => {
                self.ocr_rx = None;
                self.toast(format!("识别失败：{e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ocr_rx = None;
                self.toast("识别线程异常退出");
            }
        }
    }

    /// 上一张 / 下一张历史截图（只在编辑态有效）。
    pub(crate) fn cycle_history(&mut self, ctx: &egui::Context, delta: isize) {
        if self.history.is_empty() {
            self.toast("还没有历史截图");
            return;
        }
        let len = self.history.len();
        let current = self
            .current_history
            .as_ref()
            .and_then(|id| self.history.iter().position(|e| &e.id == id));
        let next = match current {
            Some(i) => (i as isize + delta).rem_euclid(len as isize) as usize,
            None => 0,
        };
        let id = self.history[next].id.clone();
        self.open_history_doc(ctx, &id);
    }
}