//! 倒计时、全屏截图、外部图片进编辑器、剪贴板图片/二维码/合并入口。

use std::time::{Duration, Instant};

use padada_core::{Doc, Rect};
use egui::{Key, Ui};

use crate::app::image_picker::ImagePick;
use crate::app::window::viewport_points;
use crate::app::{App, Mode};

fn should_cancel_pending(elapsed: Duration, offscreen: bool) -> bool {
    elapsed >= Duration::from_millis(700) && !offscreen
}

impl App {
    pub(super) fn begin_countdown(&mut self, ctx: &egui::Context) {
        let Some(target) = padada_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        // 规范 Step 5：先倒计时、屏幕保持实时可操作，归零后再抓屏。
        // 倒计时窗口缩成 240×120 的小胶囊，居中放在目标屏，避免遮住要截的内容。
        let secs = self.settings.countdown_secs.max(1);
        self.countdown_total = secs;
        self.countdown_bounds = Some(target.bounds);
        self.countdown_until = Some(Instant::now() + Duration::from_secs(secs as u64));
        self.countdown_pending_capture = None;
        self.mode = Mode::Countdown;
        let (w, h) = (240.0, 120.0);
        // 目标屏中心 + 240×120 先换回视口点；mixed-DPI 下隐藏窗的 ppp 可能还是 1。
        let rect = Rect::new(
            target.bounds.x + target.bounds.w / 2.0 - w / 2.0,
            target.bounds.y + target.bounds.h / 2.0 - h / 2.0,
            w,
            h,
        );
        let (x, y, vw, vh) =
            viewport_points(rect, target.scale, ctx.pixels_per_point());
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(0.0, 0.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::viewport::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(vw, vh)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub(crate) fn view_countdown(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // 归零后先把小窗口移出屏幕；确认外壳已读到屏幕外位置再抓屏，
        // 不能只靠 60ms 定时（混合 DPI/合成器慢时窗口可能还在屏内）。
        if self.countdown_pending_capture.is_some() {
            if padada_shell::root_is_offscreen() {
                let bounds = self.countdown_pending_capture.take().unwrap();
                self.begin_capture_on(&ctx, bounds);
            } else {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.cancel_countdown(&ctx);
            return;
        }
        let Some(until) = self.countdown_until else {
            self.cancel_countdown(&ctx);
            return;
        };
        let remain = until
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u32;
        if remain == 0 {
            self.countdown_until = None;
            if let Some(bounds) = self.countdown_bounds.take() {
                self.countdown_pending_capture = Some(bounds);
                self.move_window_offscreen(&ctx);
                // 给合成器一帧时间把窗口真正移走，再抓屏。
                ctx.request_repaint_after(Duration::from_millis(60));
            } else {
                self.cancel_countdown(&ctx);
            }
            return;
        }
        let view = padada_ui::countdown::CountdownView {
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

    pub(crate) fn request_capture(&mut self, ctx: &egui::Context, fullscreen: bool) {
        if self.pending_capture.is_some() || self.recorder.is_some()
            || matches!(self.mode, Mode::Countdown | Mode::Scroll)
        {
            return;
        }
        if self.mode == Mode::Edit && (self.text_editor.is_some()
            || self.doc.as_ref().is_some_and(|doc| !doc.annotations.is_empty()))
        {
            self.toast(padada_core::i18n::tr(self.settings.lang,
                "请先保存当前标注或按 Esc 退出", "Save your edits or press Esc before recapturing"));
            return;
        }
        let Some(target) = padada_platform::monitor_under_pointer() else {
            crate::app::timing::on_capture_failed("monitor");
            self.toast("抓屏失败");
            return;
        };
        // Freeze the visible settings window before reusing its HWND for the
        // overlay. The background window enumerator excludes our own process.
        if self.mode == Mode::Settings && !self.history_popup {
            if let Some(rect) = settings_target(ctx, target.bounds, target.scale) {
                self.capture_now(ctx, target.bounds, fullscreen);
                if self.mode == Mode::Capture {
                    self.window_list.insert(0, padada_platform::WindowInfo {
                        rect,
                        title: padada_core::brand::NAME.to_owned(),
                        app: padada_core::brand::NAME.to_owned(),
                    });
                }
                return;
            }
        }
        if self.mode == Mode::Hidden && !self.history_popup && padada_shell::root_is_offscreen() {
            self.capture_now(ctx, target.bounds, fullscreen);
            return;
        }
        // Let the compositor remove both the old canvas and its toolbars first.
        self.go_hidden(ctx);
        self.pending_capture = Some(crate::app::PendingCapture {
            bounds: target.bounds,
            started: Instant::now(),
            fullscreen,
        });
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    pub(crate) fn poll_pending_capture(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_capture.take() else { return };
        if self.mode != Mode::Hidden || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        let elapsed = pending.started.elapsed();
        if elapsed < Duration::from_millis(16) || !padada_shell::root_is_offscreen() {
            if should_cancel_pending(elapsed, false) {
                self.debug_log("desktop capture cancelled: window still onscreen");
                self.toast(padada_core::i18n::tr(
                    self.settings.lang,
                    "抓屏超时，请重试",
                    "Screen capture timed out, try again",
                ));
                ctx.request_repaint();
                return;
            }
            self.pending_capture = Some(pending);
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }
        self.capture_now(ctx, pending.bounds, pending.fullscreen);
    }

    fn capture_now(&mut self, ctx: &egui::Context, bounds: Rect, fullscreen: bool) {
        if fullscreen {
            self.capture_fullscreen_now(ctx, bounds);
        } else {
            self.begin_capture_on(ctx, bounds);
        }
    }

    fn capture_fullscreen_now(&mut self, ctx: &egui::Context, bounds: Rect) {
        let Ok(snapshot) = padada_platform::capture_desktop_frame(bounds) else {
            self.toast("抓屏失败");
            self.go_hidden(ctx);
            return;
        };
        self.debug_log(&format!(
            "fullscreen capture {}x{} bounds={:?} path={:?} scale={}",
            snapshot.image.width(),
            snapshot.image.height(),
            snapshot.bounds,
            snapshot.path.as_str(),
            snapshot.image_scale
        ));
        let img = snapshot.image;
        let (px_w, px_h) = (img.width(), img.height());
        let (w, h) = (px_w as f32, px_h as f32);
        self.capture_pixels = Some((px_w, px_h));
        // 直进编辑器：只保留 doc 那一份图；首帧按整屏物理尺寸建纹理，
        // 避免沿用上一次窗口/预览尺寸导致第一次全屏看起来发糊。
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
        self.doc = Some(Doc::from_arc(std::sync::Arc::new(img)));
        self.last_image_px = Some((px_w, px_h));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, bounds);
        self.rebuild_preview(ctx);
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

    pub(super) fn pick_image_to_edit(&mut self, ctx: &egui::Context) {
        self.start_image_pick(ctx, ImagePick::Open);
    }

    /// 把一张外部图片放进编辑器（剪贴板 / 文件 / 历史共用）。
    pub(crate) fn open_image_doc(&mut self, ctx: &egui::Context, img: image::RgbaImage) {
        self.stash_editor_draft();
        self.ocr_panel = None;
        self.ocr_panel_rect = None;
        self.ocr_panel_pos = None;
        self.translate_panel = None;
        self.translate_panel_rect = None;
        self.translate_panel_pos = None;
        self.beautify_panel = false;
        self.beautify_panel_rect = None;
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
        self.resume_edit_after_settings = false;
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
        // 先选排布（竖向 / 横向 / 2×2），再选文件；Esc 可随时退出。
        self.open_merge_panel(ctx);
    }

}

fn settings_target(ctx: &egui::Context, screen: Rect, scale: f32) -> Option<Rect> {
    let ratio = ctx.pixels_per_point() / scale;
    ctx.input(|i| {
        let vp = i.viewport();
        if vp.minimized == Some(true) || !(i.focused || i.pointer.hover_pos().is_some()) {
            return None;
        }
        let r = vp.outer_rect.or(vp.inner_rect)?;
        let visible = Rect::new(
            r.min.x * ratio, r.min.y * ratio, r.width() * ratio, r.height() * ratio,
        ).intersect(screen);
        (visible.w > 4.0 && visible.h > 4.0).then_some(visible)
    })
}

#[cfg(test)]
mod settings_capture_tests {
    use super::*;

    #[test]
    fn visible_settings_are_capturable_on_hover_or_focus() {
        for (focus, hover, minimized, expected) in [
            (true, false, false, true), (false, true, false, true),
            (false, false, false, false), (true, true, true, false),
        ] {
            let ctx = egui::Context::default();
            let mut input = egui::RawInput { focused: focus, ..Default::default() };
            let vp = input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
            vp.outer_rect = Some(egui::Rect::from_min_size(
                egui::pos2(80., 40.), egui::vec2(880., 640.),
            ));
            vp.minimized = Some(minimized);
            if hover {
                input.events.push(egui::Event::PointerMoved(egui::pos2(12., 14.)));
            }
            ctx.begin_pass(input);
            let hit = settings_target(&ctx, Rect::new(0., 0., 1536., 960.), 1.);
            assert_eq!(hit.is_some(), expected);
            let mut out = ctx.end_pass();
            out.textures_delta.clear();
        }
    }
}
#[cfg(test)]
mod pending_capture_tests {
    use super::should_cancel_pending;
    use std::time::Duration;

    #[test]
    fn timeout_cancels_only_when_window_still_onscreen() {
        assert!(should_cancel_pending(Duration::from_millis(700), false));
        assert!(should_cancel_pending(Duration::from_millis(900), false));
        assert!(!should_cancel_pending(Duration::from_millis(699), false));
        assert!(!should_cancel_pending(Duration::from_millis(900), true));
    }
}
