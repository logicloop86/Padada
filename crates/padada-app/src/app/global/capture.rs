//! 倒计时、全屏截图、外部图片进编辑器、剪贴板图片/二维码/合并入口。

use std::time::{Duration, Instant};

use padada_core::{Doc, Rect};
use egui::{Key, Ui};

use crate::app::image_picker::ImagePick;
use crate::app::{App, Mode};

impl App {
    pub(super) fn begin_countdown(&mut self, ctx: &egui::Context) {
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

    pub(super) fn pick_image_to_edit(&mut self, ctx: &egui::Context) {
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

}
