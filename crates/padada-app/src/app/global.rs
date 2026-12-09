//! 全局快捷键分发、倒计时视图、剪贴板/全屏入口。
//!
//! 这里只做「收到一个动作后走哪个用例」，不重复 capture/edit/output 里已有的实现。

use std::time::{Duration, Instant};

use padada_core::shortcut::Action;
use padada_core::{Doc, Rect};
use padada_platform::hotkey::HotkeyEvent;
use padada_ui::tex;
use egui::{pos2, Key, Ui};

use super::mode::ScrollCapture;

/// 滚动截图的后台任务状态：抓屏/拼接在独立线程里跑，UI 只读它。
pub(crate) struct ScrollJob {
    pub stitched: image::RgbaImage,
    pub frames: usize,
    pub hint: Option<String>,
    pub auto: bool,
    pub finished: bool,
    pub cancel: bool,
    pub action: Option<padada_ui::scroll::ScrollAction>,
}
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
        let (w, h) = (img.width() as f32, img.height() as f32);
        self.frozen_tex = Some(tex::upload(ctx, "frozen", &img));
        self.frozen = Some(img.clone());
        self.screen_bounds = snapshot.bounds;
        self.screen_scale = if snapshot.bounds.w > 0.0 {
            img.width() as f32 / snapshot.bounds.w
        } else {
            1.0
        };
        self.selection = Some(Rect::new(0.0, 0.0, w, h));
        self.selection_is_window = false;
        self.enter_editor_canvas();
        self.doc = Some(Doc::new(img));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, target.bounds);
        self.rebuild_preview(ctx);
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

    /// 滚动面板的共享状态：面板是独立 viewport（和贴图窗口同一套），
    /// 点击事件由它自己的窗口接收，root 只负责跑抓屏/拼接。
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
            prev: initial.clone(),
            selection: sel,
            bounds,
            scale,
            status_pos,
            frames: 0,
            misses: 0,
            stalls: 0,
            last_shot: Instant::now(),
            hint: None,
            started: true,
            auto: false,
            scroll_pt,
        });
        let job = std::sync::Arc::new(std::sync::Mutex::new(ScrollJob {
            stitched: initial.clone(),
            frames: 0,
            hint: None,
            auto: false,
            finished: false,
            cancel: false,
            action: None,
        }));
        self.scroll_job = Some(job.clone());
        spawn_scroll_worker(ctx.clone(), job, initial, sel, bounds, scale, scroll_pt);
        self.mode = Mode::Scroll;
        // 主窗口缩成 2x2 藏在右下角：不能挪到屏幕外，否则 Windows 停掉重绘。
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(2.0, 2.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(
            bounds.x + bounds.w - 4.0,
            bounds.y + bounds.h - 4.0,
        )));
        ctx.request_repaint();
    }

    fn show_scroll_panel(&mut self, ctx: &egui::Context) {
        let (Some(sc), Some(job)) = (self.scroll.as_ref(), self.scroll_job.clone()) else {
            return;
        };
        let id = egui::ViewportId::from_hash_of("padada-scroll-panel");
        let lang = self.settings.lang;
        let pos = sc.status_pos;
        let builder = egui::ViewportBuilder::default()
            .with_title("padada-scroll-panel")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size([Self::SCROLL_STATUS_W, Self::SCROLL_STATUS_H])
            .with_position(pos);
        ctx.show_viewport_deferred(id, builder, move |ctx, _class| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let (auto, frames, height, hint) = {
                        let j = job.lock().unwrap_or_else(|e| e.into_inner());
                        (j.auto, j.frames, j.stitched.height(), j.hint.clone())
                    };
                    let view = padada_ui::scroll::ScrollView {
                        frames,
                        height,
                        lang,
                        hint: hint.as_deref(),
                        auto,
                        started: true,
                    };
                    if let Some(a) = padada_ui::scroll::show(ui, &view) {
                        let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                        j.action = Some(a);
                    }
                });
            // 主窗口缩成 2x2 后可能不再收到重绘；由面板每帧叫醒 root，
            // 让 view_scroll 能轮询到 finished 并真正收尾。
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        });
    }

    pub(crate) fn view_scroll(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.finish_scroll(&ctx, false);
            return;
        }
        let Some(job) = self.scroll_job.clone() else {
            self.mode = Mode::Edit;
            return;
        };
        let (action, finished, frames) = {
            let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
            (j.action.take(), j.finished, j.frames)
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
                let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                j.auto = !j.auto;
                if !j.auto {
                    padada_platform::restore_pointer();
                }
            }
            _ => {}
        }
        if finished {
            self.finish_scroll(&ctx, frames > 0);
            return;
        }
        self.show_scroll_panel(&ctx);
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn finish_scroll(&mut self, ctx: &egui::Context, keep: bool) {
        let Some(sc) = self.scroll.take() else {
            return;
        };
        padada_platform::restore_pointer();
        let stitched = self.scroll_job.take().map(|job| {
            let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
            j.cancel = true;
            (j.stitched.clone(), j.frames)
        });
        self.fill_screen(ctx, sc.bounds);
        match (keep, stitched) {
            (true, Some((img, frames))) if frames > 0 => {
                self.open_image_doc(ctx, img);
                self.toast(format!("已拼接 {} 帧", frames));
            }
            (true, _) => {
                self.mode = Mode::Edit;
                self.toast("没有检测到滚动");
            }
            (false, _) => {
                self.mode = Mode::Edit;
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
/// 滚动截图后台任务：每 450ms 抓一帧并拼接，不再依赖主窗口重绘。
fn spawn_scroll_worker(
    ctx: egui::Context,
    job: std::sync::Arc<std::sync::Mutex<ScrollJob>>,
    initial: image::RgbaImage,
    selection: padada_core::Rect,
    bounds: padada_core::Rect,
    scale: f32,
    point: egui::Pos2,
) {
    std::thread::spawn(move || {
        let mut prev = initial;
        let mut stitched = prev.clone();
        let mut stalls: u32 = 0;
        loop {
            let (cancel, auto) = {
                let j = job.lock().unwrap_or_else(|e| e.into_inner());
                (j.cancel, j.auto)
            };
            if cancel {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(450));
            let cancel = {
                let j = job.lock().unwrap_or_else(|e| e.into_inner());
                j.cancel
            };
            if cancel {
                break;
            }
            if auto {
                let _ = padada_platform::scroll_wheel_at(point.x * scale, point.y * scale, 3);
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            let shot = match padada_platform::capture_screen(bounds) {
                Ok(s) => s,
                Err(e) => {
                    stalls += 1;
                    let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                    j.hint = Some(format!("抓屏失败：{e}"));
                    drop(j);
                    ctx.request_repaint();
                    if stalls >= 8 {
                        break;
                    }
                    continue;
                }
            };
            let Some(frame) = crop_frame(&shot.image, selection) else {
                stalls += 1;
                if stalls >= 8 {
                    break;
                }
                continue;
            };
            let mut finished = false;
            {
                let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
                match padada_core::stitch::step(&prev, &frame) {
                    padada_core::stitch::Step::Appended(added) => {
                        let w = stitched.width();
                        let h0 = prev.height();
                        let strip =
                            image::imageops::crop_imm(&frame, 0, h0 - added, w, added).to_image();
                        let mut out = image::RgbaImage::new(w, stitched.height() + added);
                        image::imageops::overlay(&mut out, &stitched, 0, 0);
                        image::imageops::overlay(&mut out, &strip, 0, stitched.height() as i64);
                        stitched = out;
                        prev = frame;
                        j.stitched = stitched.clone();
                        j.frames += 1;
                        j.hint = None;
                        stalls = 0;
                        if stitched.height() > 20_000 {
                            j.hint = Some("已达到最大高度".into());
                            finished = true;
                        }
                    }
                    padada_core::stitch::Step::Unchanged => {
                        stalls += 1;
                        j.hint = Some(if j.auto {
                            "自动滚动中…".into()
                        } else {
                            "请滚动页面；停止滚动约 3 秒后自动完成".into()
                        });
                    }
                    padada_core::stitch::Step::NoOverlap => {
                        stalls += 1;
                        j.hint = Some("没找到重叠，请慢一点滚动".into());
                    }
                }
                let limit = if j.auto { 3 } else { 6 };
                if stalls >= limit && (j.frames > 0 || stalls >= 15) {
                    finished = true;
                    j.finished = true;
                }
            }
            ctx.request_repaint();
            if finished {
                break;
            }
        }
        let mut j = job.lock().unwrap_or_else(|e| e.into_inner());
        j.finished = true;
        drop(j);
        ctx.request_repaint();
    });
}
