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
use super::{App, Mode};

fn move_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(from, to)?;
            std::fs::remove_file(from)
        }
    }
}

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
            Record => {
                if self.mode == Mode::Edit {
                    self.toggle_recording(ctx);
                } else {
                    self.toast("请先进入编辑");
                }
            }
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
        let Some(path) = rfd::FileDialog::new()
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_file()
        else {
            return;
        };
        match image::open(&path) {
            Ok(img) => self.open_image_doc(ctx, img.to_rgba8()),
            Err(e) => self.toast(format!("打开图片失败：{e}")),
        }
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
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_files()
        else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let mut images = Vec::new();
        for path in &paths {
            match image::open(path) {
                Ok(img) => images.push(img.to_rgba8()),
                Err(e) => {
                    self.toast(format!("打开 {} 失败：{e}", path.display()));
                    return;
                }
            }
        }
        if images.len() == 1 {
            self.open_image_doc(ctx, images.remove(0));
            return;
        }
        match padada_core::merge::stack_vertical(&images, 12, [255, 255, 255, 255]) {
            Some(merged) => self.open_image_doc(ctx, merged),
            None => self.toast("图片过多或尺寸过大，无法合并"),
        }
    }

    // ------------------------------------------------------------------
    // 滚动截图
    // ------------------------------------------------------------------

    const SCROLL_STATUS_W: f32 = 320.0;
    const SCROLL_STATUS_H: f32 = 96.0;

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
        let status_pos = pos2(
            bounds.x + bounds.w - Self::SCROLL_STATUS_W - 16.0,
            bounds.y + bounds.h - Self::SCROLL_STATUS_H - 16.0,
        );
        self.scroll = Some(ScrollCapture {
            stitched: initial.clone(),
            prev: initial,
            selection: sel,
            bounds,
            scale: self.screen_scale.max(0.0001),
            status_pos,
            frames: 0,
            misses: 0,
            last_shot: Instant::now() - Duration::from_secs(1),
            hint: None,
        });
        self.mode = Mode::Scroll;
        self.show_scroll_status(ctx);
    }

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
            self.finish_scroll(&ctx, false);
            return;
        }
        let Some(sc) = self.scroll.as_ref() else {
            self.mode = Mode::Edit;
            return;
        };
        let frames = sc.frames;
        let height = sc.stitched.height();
        let hint = sc.hint.clone();
        let due = sc.last_shot.elapsed() >= Duration::from_millis(450);
        let action = {
            let view = padada_ui::scroll::ScrollView {
                frames,
                height,
                lang: self.settings.lang,
                hint: hint.as_deref(),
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
            None => {}
        }
        if due {
            self.capture_scroll_step(&ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn capture_scroll_step(&mut self, ctx: &egui::Context) {
        let Some(mut sc) = self.scroll.take() else {
            return;
        };
        sc.last_shot = Instant::now();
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
        if move_aside {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(-4000.0, -4000.0)));
            std::thread::sleep(Duration::from_millis(90));
        }
        let shot = padada_platform::capture_screen(sc.bounds);
        if move_aside {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(sc.status_pos));
            std::thread::sleep(Duration::from_millis(30));
        }
        match shot {
            Ok(snapshot) => {
                if let Some(frame) = crop_frame(&snapshot.image, sc.selection) {
                    match padada_core::stitch::step(&sc.prev, &frame) {
                        padada_core::stitch::Step::Appended(img, added) => {
                            if img.height() > 20_000 {
                                sc.hint = Some("已达到最大高度，点击完成".into());
                            } else {
                                sc.stitched = img;
                                sc.prev = frame;
                                sc.frames += 1;
                                sc.misses = 0;
                                sc.hint = None;
                                let _ = added;
                            }
                        }
                        padada_core::stitch::Step::Unchanged => {
                            sc.misses = 0;
                            sc.hint = Some("请滚动页面，自动拼接中…".into());
                        }
                        padada_core::stitch::Step::NoOverlap => {
                            sc.misses += 1;
                            sc.hint = Some("没找到重叠，请慢一点滚动".into());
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
        let stop = sc.misses >= 4;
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

    /// 录制按钮：未录制则开始，正在录制则停止并保存。
    pub(crate) fn toggle_recording(&mut self, ctx: &egui::Context) {
        if self.recorder.is_some() {
            self.stop_recording(ctx);
        } else {
            self.start_recording(ctx);
        }
    }

    fn start_recording(&mut self, ctx: &egui::Context) {
        if self.record_rx.is_some() {
            self.toast("正在保存上一段录制…");
            return;
        }
        if !padada_platform::record::record_supported() {
            self.toast("当前系统不支持屏幕录制");
            return;
        }
        let dir = self
            .settings
            .record_dir
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                padada_platform::storage::default_save_dir()
                    .parent()
                    .map(|p| p.join("record"))
                    .unwrap_or_else(|| padada_platform::storage::default_save_dir().join("record"))
            });
        let explicit = self.settings.ffmpeg_path.as_deref().map(std::path::Path::new);
        if padada_platform::record::locate_ffmpeg(explicit).is_none() {
            let Some(picked) = rfd::FileDialog::new()
                .set_title("选择 ffmpeg.exe")
                .add_filter("ffmpeg", &["exe"])
                .pick_file()
            else {
                self.toast("未找到 ffmpeg：请安装并加入 PATH，或把 ffmpeg.exe 放到程序目录");
                return;
            };
            self.settings.ffmpeg_path = Some(picked.display().to_string());
            self.persist_settings();
        }
        let _ = std::fs::create_dir_all(&dir);
        let size = self.doc.as_ref().map(|d| d.size()).unwrap_or((1920, 1080));
        let format = self.settings.record_format;
        let manual = matches!(format, padada_core::settings::RecordFormat::Manual);
        let gif = !manual && matches!(format, padada_core::settings::RecordFormat::Gif);
        let stem = self.expanded_record_name(&dir, size);
        let path = if manual {
            // 先录到临时 MP4；停止后再让用户选保存位置与 MP4/GIF。
            dir.join(format!("{stem}-recording.mp4"))
        } else {
            let ext = if gif { "gif" } else { "mp4" };
            dir.join(format!("{stem}.{ext}"))
        };
        self.record_manual = manual;
        self.record_default_name = Some(stem);
        let mic = if self.settings.record_mic {
            self.settings.mic_device.clone()
        } else {
            None
        };
        let region = self.selection.map(|sel| {
            let scale = self.screen_scale.max(0.0001);
            let width = ((sel.w.round() as u32).max(2)) & !1;
            let height = ((sel.h.round() as u32).max(2)) & !1;
            padada_platform::record::RecordRegion {
                x: (self.screen_bounds.x * scale + sel.x).round() as i32,
                y: (self.screen_bounds.y * scale + sel.y).round() as i32,
                width,
                height,
            }
        });
        let req = padada_platform::record::RecordRequest {
            output: path.clone(),
            fps: 30,
            gif,
            mic,
            region,
            ffmpeg: self.settings.ffmpeg_path.as_ref().map(std::path::PathBuf::from),
        };
        match padada_platform::record::start_recording(&req) {
            Ok(rec) => {
                self.recorder = Some(rec);
                self.record_started = Some(Instant::now());
                self.record_output = Some(path);
                let note = if self.settings.record_system_audio {
                    "（系统声音暂不支持）"
                } else {
                    ""
                };
                self.toast(format!("开始录制{note}，再点一次停止"));
                ctx.request_repaint();
            }
            Err(e) => {
                self.record_manual = false;
                self.record_default_name = None;
                self.toast(format!("开始录制失败：{e}"));
            }
        }
    }

    fn finish_manual_record(
        &mut self,
        ctx: &egui::Context,
        temp: &std::path::Path,
        stem: &str,
    ) {
        let dir = temp
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let Some(dest) = rfd::FileDialog::new()
            .set_directory(&dir)
            .set_file_name(format!("{stem}.mp4"))
            .add_filter("MP4 视频", &["mp4"])
            .add_filter("GIF 动图", &["gif"])
            .save_file()
        else {
            let _ = std::fs::remove_file(temp);
            self.toast("已取消保存录制");
            return;
        };
        let dest = if dest.extension().is_none() {
            dest.with_extension("mp4")
        } else {
            dest
        };
        let gif = dest
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gif"))
            .unwrap_or(false);
        let result: Result<(), String> = if gif {
            padada_platform::record::convert_to_gif(
                temp,
                &dest,
                self.settings.ffmpeg_path.as_deref().map(std::path::Path::new),
            )
            .map_err(|e| e.to_string())
        } else {
            move_file(temp, &dest).map_err(|e| e.to_string())
        };
        match result {
            Ok(()) => {
                if gif {
                    let _ = std::fs::remove_file(temp);
                }
                self.toast(format!("已保存录制：{}", dest.display()));
                if self.settings.show_in_finder {
                    let _ = padada_platform::shell::reveal_in_file_manager(&dest);
                }
            }
            Err(e) => self.toast(format!(
                "保存录制失败：{e}（临时文件：{}）",
                temp.display()
            )),
        }
        ctx.request_repaint();
    }

    pub(crate) fn stop_recording(&mut self, ctx: &egui::Context) {
        let Some(mut rec) = self.recorder.take() else {
            return;
        };
        self.record_started = None;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = rec.stop().map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.record_rx = Some(rx);
        self.toast("正在保存录制…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    pub(crate) fn poll_record(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.record_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(path)) => {
                self.record_rx = None;
                self.record_output = None;
                if self.record_manual {
                    self.record_manual = false;
                    let stem = self
                        .record_default_name
                        .take()
                        .unwrap_or_else(|| "padada-rec".to_owned());
                    self.finish_manual_record(ctx, &path, &stem);
                } else {
                    self.toast(format!("已保存录制：{}", path.display()));
                    if self.settings.show_in_finder {
                        let _ = padada_platform::shell::reveal_in_file_manager(&path);
                    }
                }
            }
            Ok(Err(e)) => {
                self.record_rx = None;
                self.record_output = None;
                self.record_manual = false;
                self.record_default_name = None;
                self.toast(format!("保存录制失败：{e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.record_rx = None;
                self.record_output = None;
                self.toast("录制线程异常退出");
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
            self.load_thumbs(ctx);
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
        self.load_thumbs(ctx);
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