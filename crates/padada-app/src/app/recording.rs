//! 录制启动、停止和输出保存。

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{App, Mode};

pub(super) fn move_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(from, to)?;
            std::fs::remove_file(from)
        }
    }
}

pub(crate) struct GifSession {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    frames: Arc<AtomicUsize>,
    limit: Arc<AtomicBool>,
    path: std::path::PathBuf,
    done: std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>,
}

impl App {
    pub(crate) fn toggle_recording_from_global(&mut self, ctx: &egui::Context) {
        if self.recorder.is_some() || self.gif.is_some() || self.pending_record.is_some() || self.mode == Mode::Edit {
            self.toggle_recording(ctx);
        } else {
            self.toast(padada_core::tr!(
                self.settings.lang,
                "请先框选录制区域",
                "Select an area to record first"
            ));
        }
    }

    /// 录制按钮：未录制则开始，正在录制则停止并保存。
    pub(crate) fn toggle_recording(&mut self, ctx: &egui::Context) {
        if self.pending_record.take().is_some() {
            self.record_manual = false;
            self.record_default_name = None;
            if matches!(self.mode, Mode::Capture | Mode::Edit) {
                self.fill_screen(ctx, self.screen_bounds);
            }
            return;
        }
        if self.recorder.is_some() || self.gif.is_some() {
            self.stop_recording(ctx);
        } else {
            self.start_recording(ctx);
        }
    }

    fn start_recording(&mut self, ctx: &egui::Context) {
        if self.record_rx.is_some() || self.record_save_rx.is_some() {
            self.toast("正在保存上一段录制…");
            return;
        }
        if self.settings.record_format == padada_core::settings::RecordFormat::Gif {
            self.start_gif_recording(ctx);
            return;
        }
        if !padada_platform::record::record_supported() {
            self.toast(padada_core::tr!(
                self.settings.lang,
                "当前系统不支持屏幕录制",
                "Screen recording is unavailable on this system"
            ));
            return;
        }
        let manual = self.settings.record_save == padada_core::settings::RecordSave::Ask;
        let system_audio = self.settings.record_system_audio
            && padada_platform::record::record_system_audio_supported();
        let mic =
            if self.settings.record_mic && padada_platform::record::record_microphone_supported() {
                // 开关打开且设备为「系统默认」时 mic_device 是 None，不能当成“不录”。
                Some(self.settings.mic_device.clone().unwrap_or_default())
            } else {
                None
            };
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
        let _ = std::fs::create_dir_all(&dir);
        let size = self.doc.as_ref().map(|d| d.size()).unwrap_or((1920, 1080));
        let stem = self.expanded_record_name(&dir, size);
        let path = if manual {
            // 先录到临时 MP4；停止后再让用户选 MP4 的保存位置。
            dir.join(format!("{stem}-recording.mp4"))
        } else {
            dir.join(format!("{stem}.mp4"))
        };
        self.record_manual = manual;
        self.record_default_name = Some(stem);
        let region = self.selection.map(|sel| {
            let scale = self.screen_scale.max(0.0001);
            let width = ((sel.w.round() as u32).max(2)) & !1;
            let height = ((sel.h.round() as u32).max(2)) & !1;
            padada_platform::record::RecordRegion {
                x: (self.screen_bounds.x * scale + sel.x).round() as i32,
                y: (self.screen_bounds.y * scale + sel.y).round() as i32,
                width,
                height,
                pixels_per_point: scale,
            }
        });
        let req = padada_platform::record::RecordRequest {
            output: super::output::unique_path(&path),
            fps: 30,
            system_audio,
            mic,
            region,
        };
        if matches!(self.mode, Mode::Capture | Mode::Edit) {
            // Move the frozen overlay away before the first live frame.
            self.move_window_offscreen(ctx);
            self.pending_record = Some(req);
            ctx.request_repaint_after(Duration::from_millis(60));
        } else {
            self.open_recording(ctx, req);
        }
    }

    fn start_gif_recording(&mut self, ctx: &egui::Context) {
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
        let _ = std::fs::create_dir_all(&dir);
        let size = self.doc.as_ref().map(|d| d.size()).unwrap_or((1920, 1080));
        let stem = self.expanded_record_name(&dir, size);
        let manual = self.settings.record_save == padada_core::settings::RecordSave::Ask;
        let path = if manual {
            super::output::unique_path(&dir.join(format!("{stem}-recording.gif")))
        } else {
            super::output::unique_path(&dir.join(format!("{stem}.gif")))
        };
        let scale = self.screen_scale.max(0.0001);
        let region = self.selection.map(|sel| {
            let width = (sel.w.round() as u32).max(2) & !1;
            let height = (sel.h.round() as u32).max(2) & !1;
            padada_platform::record::RecordRegion {
                x: (self.screen_bounds.x * scale + sel.x).round() as i32,
                y: (self.screen_bounds.y * scale + sel.y).round() as i32,
                width,
                height,
                pixels_per_point: scale,
            }
        });
        let bounds = region
            .as_ref()
            .map(|r| padada_core::Rect::new(r.x as f32, r.y as f32, r.width as f32, r.height as f32))
            .unwrap_or(self.screen_bounds);
        let fps = self.settings.record_gif_fps.clamp(1, 30);
        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let frames = Arc::new(AtomicUsize::new(0));
        let limit = Arc::new(AtomicBool::new(false));
        let limit2 = limit.clone();
        let (tx, done) = std::sync::mpsc::channel();
        let path2 = path.clone();
        let stop2 = stop.clone();
        let paused2 = paused.clone();
        let frames2 = frames.clone();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let interval = Duration::from_millis(1000 / fps.max(1) as u64);
            let mut out = Vec::new();
            let mut memory = 0usize;
            let mut next = Instant::now();
            while !stop2.load(Ordering::Relaxed) && out.len() < 600 {
                if !paused2.load(Ordering::Relaxed) {
                    if let Ok(img) = padada_platform::capture_screen(bounds) {
                        let frame = padada_core::gif_encode::fit_max_side(&img.image, 800);
                        let bytes = frame.width() as usize * frame.height() as usize * 4;
                        if memory + bytes > 256 * 1024 * 1024 {
                            limit2.store(true, Ordering::Relaxed);
                            break;
                        }
                        memory += bytes;
                        out.push(frame);
                        frames2.store(out.len(), Ordering::Relaxed);
                        if out.len() >= 600 {
                            limit2.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                }
                next += interval;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    next = now;
                }
            }
            let result = padada_core::gif_encode::save_gif(&out, fps, &path2)
                .map(|()| path2.clone())
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            wake.request_repaint_of(egui::ViewportId::ROOT);
        });
        self.move_window_offscreen(ctx);
        self.go_hidden(ctx);
        self.gif = Some(GifSession { stop, paused, frames, limit, path: path.clone(), done });
        self.record_manual = manual;
        self.record_default_name = manual.then(|| stem.clone());
        self.record_started = Some(Instant::now());
        self.record_paused_at = None;
        self.record_paused_total = Duration::ZERO;
        self.record_output = Some(path);
        self.record_frame = region.and_then(padada_platform::record_frame::show);
        self.sync_tray();
        self.show_recording_window(ctx);
        self.debug_log(&format!("gif start fps={fps} bounds={bounds:?}"));
        self.toast("开始录制 GIF…");
        ctx.request_repaint();
    }

    fn open_recording(&mut self, ctx: &egui::Context, req: padada_platform::record::RecordRequest) {
        match padada_platform::record::start_recording(&req) {
            Ok(rec) => {
                self.go_hidden(ctx);
                self.recorder = Some(rec);
                self.record_started = Some(Instant::now());
                self.record_paused_at = None;
                self.record_paused_total = Duration::ZERO;
                self.record_output = Some(req.output);
                self.record_frame = req
                    .region
                    .and_then(padada_platform::record_frame::show);
                self.sync_tray();
                self.show_recording_window(ctx);
                ctx.request_repaint();
            }
            Err(e) => {
                if matches!(self.mode, Mode::Capture | Mode::Edit) {
                    self.fill_screen(ctx, self.screen_bounds);
                }
                self.record_manual = false;
                self.record_default_name = None;
                let lang = self.settings.lang;
                if e.is_permission() {
                    self.toast(padada_core::tr!(
                        lang,
                        "系统拒绝屏幕录制权限。请检查系统隐私设置，授权后重启拍嗒。",
                        "Screen recording permission was denied. Check system privacy settings and restart Padada after granting access."
                    ));
                } else {
                    self.toast(format!(
                        "{}{e}",
                        padada_core::tr!(lang, "开始录制失败：", "Could not start recording: ")
                    ));
                }
            }
        }
    }

    /// 正常停止后的手动保存：异步文件对话框，UI 线程不阻塞。
    fn start_manual_save(&mut self, ctx: &egui::Context, temp: &std::path::Path, stem: &str) {
        let dir = temp
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let lang = self.settings.lang;
        let is_gif = temp.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"));
        let ext = if is_gif { "gif" } else { "mp4" };
        let file_name = format!("{stem}.{ext}");
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let dest = pollster::block_on(
                rfd::AsyncFileDialog::new()
                    .set_directory(&dir)
                    .set_file_name(&file_name)
                    .add_filter(
                        if is_gif {
                            padada_core::tr!(lang, "GIF 动图", "GIF image")
                        } else {
                            padada_core::tr!(lang, "MP4 视频", "MP4 video")
                        },
                        &[ext],
                    )
                    .save_file(),
            )
            .map(|h| h.path().to_path_buf());
            let _ = tx.send(dest);
            wake.request_repaint();
        });
        self.record_save_rx = Some(rx);
        self.record_save_meta = Some((temp.to_path_buf(), stem.to_owned()));
        self.toast("请选择录制保存位置…");
        ctx.request_repaint();
    }

    pub(crate) fn stop_recording(&mut self, ctx: &egui::Context) {
        self.stop_recording_with(ctx, false);
    }

    pub(crate) fn stop_recording_discard(&mut self, ctx: &egui::Context) {
        self.stop_recording_with(ctx, true);
    }

    fn stop_recording_with(&mut self, ctx: &egui::Context, discard: bool) {
        if let Some(g) = self.gif.take() {
            g.stop.store(true, Ordering::Relaxed);
            self.record_frame = None;
            self.record_discard = discard;
            self.record_started = None;
            self.record_paused_at = None;
            self.record_paused_total = Duration::ZERO;
            self.record_rx = Some(g.done);
            self.record_output = Some(g.path);
            self.record_manual = false;
            self.record_default_name = None;
            self.sync_tray();
            self.toast("正在编码 GIF…");
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let Some(mut rec) = self.recorder.take() else {
            return;
        };
        self.record_frame = None;
        self.record_discard = discard;
        self.record_started = None;
        self.record_paused_at = None;
        self.record_paused_total = Duration::ZERO;
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let out = rec.stop().map_err(|e| e.to_string());
            let _ = tx.send(out);
            repaint.request_repaint_of(egui::ViewportId::ROOT);
        });
        self.record_rx = Some(rx);
        self.sync_tray();
        self.toast("正在保存录制…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    pub(crate) fn view_recording(&mut self, ui: &mut egui::Ui) {
        let elapsed = self.record_started.map(|started| {
            super::recording_clock::effective_elapsed(
                started.elapsed(),
                self.record_paused_total,
                self.record_paused_at.map(|t| t.elapsed()),
            )
        });
        let pause_supported = self.gif.is_some()
            || self
                .recorder
                .as_ref()
                .is_some_and(|rec| rec.pause_supported());
        let gif_info = self.gif.as_ref().map(|g| {
            let n = g.frames.load(Ordering::Relaxed);
            (n, n as u64 * 800 * 800 * 4)
        });
        let paused = self.record_paused_at.is_some();
        let view = padada_ui::recording::RecordingView {
            elapsed,
            paused,
            pause_supported,
            system_audio: self.gif.is_none() && self.settings.record_system_audio,
            mic: self.gif.is_none() && self.settings.record_mic,
            lang: self.settings.lang,
            status: (elapsed.is_none()).then_some("正在保存录制…"),
            gif: gif_info,
        };
        match padada_ui::recording::show(ui, &view) {
            Some(padada_ui::recording::RecordingAction::Stop) => {
                self.stop_recording(&ui.ctx().clone());
            }
            Some(padada_ui::recording::RecordingAction::Cancel) => {
                self.stop_recording_discard(&ui.ctx().clone());
            }
            Some(padada_ui::recording::RecordingAction::TogglePause) => {
                self.toggle_record_pause(&ui.ctx().clone());
            }
            None => {}
        }
    }

    /// 暂停/继续：计时按实际录制时长剔除暂停段。
    fn toggle_record_pause(&mut self, ctx: &egui::Context) {
        if let Some(g) = self.gif.as_ref() {
            if self.record_paused_at.is_some() {
                g.paused.store(false, Ordering::Relaxed);
                if let Some(at) = self.record_paused_at.take() {
                    self.record_paused_total += at.elapsed();
                }
            } else {
                g.paused.store(true, Ordering::Relaxed);
                self.record_paused_at = Some(Instant::now());
            }
            ctx.request_repaint();
            return;
        }
        let Some(rec) = self.recorder.as_mut() else {
            return;
        };
        if self.record_paused_at.is_some() {
            if rec.resume().is_ok() {
                if let Some(at) = self.record_paused_at.take() {
                    self.record_paused_total += at.elapsed();
                }
            }
        } else if rec.pause().is_ok() {
            self.record_paused_at = Some(Instant::now());
        }
        ctx.request_repaint();
    }

    pub(crate) fn poll_record(&mut self, ctx: &egui::Context) {
        if let Some(g) = self.gif.as_ref() {
            if let Ok(result) = g.done.try_recv() {
                let limit = g.limit.load(Ordering::Relaxed);
                let path = g.path.clone();
                let manual = self.record_manual;
                let stem = self.record_default_name.clone().unwrap_or_else(|| "padada-rec".to_owned());
                self.gif = None;
                self.record_started = None;
                self.record_frame = None;
                self.record_paused_at = None;
                self.record_paused_total = Duration::ZERO;
                if limit {
                    self.toast("已达到 GIF 上限，已停止并保存");
                }
                match result {
                    Ok(p) => {
                        if manual {
                            self.start_manual_save(ctx, &p, &stem);
                        } else {
                            self.naming_daily_key = None;
                            self.toast(format!("已保存录制：{}", p.display()));
                            if self.settings.show_in_finder {
                                let _ = padada_platform::shell::reveal_in_file_manager(&p);
                            }
                        }
                    }
                    Err(e) => {
                        self.debug_log(&format!("gif fail {e}"));
                        self.toast(format!("GIF 编码失败：{e}"));
                        let _ = std::fs::remove_file(&path);
                    }
                }
                self.record_manual = false;
                self.record_default_name = None;
                self.record_output = None;
                self.sync_tray();
                ctx.request_repaint();
            }
        }

        if let Some(request) = self.pending_record.take() {
            self.open_recording(ctx, request);
        }
        // 手动保存的异步对话框：不阻塞 UI，结果回来后再移动文件。
        if let Some(rx) = self.record_save_rx.as_ref() {
            match rx.try_recv() {
                Ok(dest) => {
                    self.record_save_rx = None;
                    let (temp, _stem) = self
                        .record_save_meta
                        .take()
                        .unwrap_or_else(|| (std::path::PathBuf::new(), "padada-rec".to_owned()));
                    match dest {
                        Some(dest) => {
                            let want_ext = temp
                                .extension()
                                .map(|e| e.to_string_lossy().to_string())
                                .unwrap_or_else(|| "mp4".to_owned());
                            let dest = if dest
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case(&want_ext))
                            {
                                dest
                            } else {
                                super::output::unique_path(&dest.with_extension(&want_ext))
                            };
                            match move_file(&temp, &dest) {
                                Ok(()) => {
                                    self.naming_daily_key = None;
                                    self.toast(format!("已保存录制：{}", dest.display()));
                                    if self.settings.show_in_finder {
                                        let _ = padada_platform::shell::reveal_in_file_manager(
                                            &dest,
                                        );
                                    }
                                }
                                Err(e) => self.toast(format!("保存录制失败：{e}")),
                            }
                        }
                        None => {
                            let _ = std::fs::remove_file(&temp);
                            self.toast("已取消保存录制");
                        }
                    }
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.record_save_rx = None;
                    if let Some((temp, _)) = self.record_save_meta.take() {
                        let _ = std::fs::remove_file(temp);
                    }
                    self.toast("保存对话框异常关闭");
                }
            }
        }
        let Some(rx) = self.record_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(path)) => {
                self.record_rx = None;
                if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")) {
                    self.debug_log(&format!("gif ok path={}", path.display()));
                }
                self.record_output = None;
                if self.record_discard {
                    self.record_discard = false;
                    let _ = std::fs::remove_file(&path);
                    self.record_manual = false;
                    self.record_default_name = None;
                    // 临时文件已删；daily 预览缓存失效，下次进设置页重算。
                    self.naming_daily_key = None;
                    self.toast("已取消录制");
                } else if self.record_manual {
                    self.record_manual = false;
                    let stem = self
                        .record_default_name
                        .take()
                        .unwrap_or_else(|| "padada-rec".to_owned());
                    self.start_manual_save(ctx, &path, &stem);
                } else {
                    self.naming_daily_key = None;
                    self.toast(format!("已保存录制：{}", path.display()));
                    if self.settings.show_in_finder {
                        let _ = padada_platform::shell::reveal_in_file_manager(&path);
                    }
                }
            }
            Ok(Err(e)) => {
                self.record_rx = None;
                if self
                    .record_output
                    .as_ref()
                    .is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")))
                {
                    self.debug_log(&format!("gif fail {e}"));
                }
                self.record_output = None;
                self.record_manual = false;
                self.record_default_name = None;
                self.record_discard = false;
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
        // 录制进行中（record_started Some）要保留控制条；只有保存也结束时才藏。
        if self.record_rx.is_none()
            && self.record_started.is_none()
            && self.mode == Mode::Hidden
        {
            self.go_hidden(ctx);
        }
    }
}
