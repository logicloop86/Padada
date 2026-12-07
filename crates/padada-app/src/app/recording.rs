//! 录制启动、停止和输出保存。

use std::time::{Duration, Instant};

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

impl App {
    pub(crate) fn toggle_recording_from_global(&mut self, ctx: &egui::Context) {
        if self.recorder.is_some() || self.pending_record.is_some() || self.mode == Mode::Edit {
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
            self.toast(padada_core::tr!(
                self.settings.lang,
                "当前系统不支持屏幕录制",
                "Screen recording is unavailable on this system"
            ));
            return;
        }
        let format = self.settings.record_format;
        let manual = matches!(format, padada_core::settings::RecordFormat::Manual);
        let gif = matches!(format, padada_core::settings::RecordFormat::Gif);
        if gif && !padada_platform::record::record_gif_supported() {
            self.toast(padada_core::tr!(
                self.settings.lang,
                "当前系统请使用 MP4 录制",
                "Select MP4 to record on this system"
            ));
            return;
        }
        if self.settings.record_system_audio
            && !padada_platform::record::record_system_audio_supported()
        {
            self.toast(padada_core::tr!(
                self.settings.lang,
                "当前系统暂不支持录制系统声音",
                "System audio capture is unavailable on this system"
            ));
            return;
        }
        let mic = if self.settings.record_mic {
            if !padada_platform::record::record_microphone_supported() {
                self.toast(padada_core::tr!(
                    self.settings.lang,
                    "当前系统暂不支持录制麦克风",
                    "Microphone capture is unavailable on this system"
                ));
                return;
            }
            let Some(device) = self.settings.mic_device.clone() else {
                self.toast(padada_core::tr!(
                    self.settings.lang,
                    "请在录制设置中选择麦克风设备",
                    "Select a microphone device in Recording settings"
                ));
                return;
            };
            Some(device)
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
            // 先录到临时 MP4；停止后再让用户选保存位置与 MP4/GIF。
            dir.join(format!("{stem}-recording.mp4"))
        } else {
            let ext = if gif { "gif" } else { "mp4" };
            dir.join(format!("{stem}.{ext}"))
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
        let mut req = padada_platform::record::RecordRequest {
            output: super::output::unique_path(&path),
            fps: 30,
            gif,
            system_audio: self.settings.record_system_audio,
            mic,
            region,
            ffmpeg: self
                .settings
                .ffmpeg_path
                .as_ref()
                .map(std::path::PathBuf::from),
        };
        if padada_platform::record::record_needs_ffmpeg(&req)
            && padada_platform::record::locate_ffmpeg(req.ffmpeg.as_deref()).is_none()
        {
            let Some(picked) = rfd::FileDialog::new()
                .set_title("选择 ffmpeg.exe")
                .add_filter("ffmpeg", &["exe"])
                .pick_file()
            else {
                self.toast("未找到 ffmpeg：请安装并加入 PATH，或把 ffmpeg.exe 放到程序目录");
                self.record_manual = false;
                self.record_default_name = None;
                return;
            };
            self.settings.ffmpeg_path = Some(picked.display().to_string());
            req.ffmpeg = Some(picked);
            self.persist_settings();
        }
        if matches!(self.mode, Mode::Capture | Mode::Edit)
            && !padada_platform::record::record_needs_ffmpeg(&req)
        {
            // Move the frozen overlay away before the first live frame.
            self.move_window_offscreen(ctx);
            self.pending_record = Some(req);
            ctx.request_repaint_after(Duration::from_millis(60));
        } else {
            self.open_recording(ctx, req);
        }
    }

    fn open_recording(&mut self, ctx: &egui::Context, req: padada_platform::record::RecordRequest) {
        let native = !padada_platform::record::record_needs_ffmpeg(&req);
        match padada_platform::record::start_recording(&req) {
            Ok(rec) => {
                if native {
                    self.go_hidden(ctx);
                }
                self.recorder = Some(rec);
                self.record_started = Some(Instant::now());
                self.record_output = Some(req.output);
                if self.mode == Mode::Hidden {
                    self.show_recording_window(ctx);
                }
                ctx.request_repaint();
            }
            Err(e) => {
                if native && matches!(self.mode, Mode::Capture | Mode::Edit) {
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

    fn finish_manual_record(&mut self, ctx: &egui::Context, temp: &std::path::Path, stem: &str) {
        let dir = temp
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let mut dialog = rfd::FileDialog::new()
            .set_directory(&dir)
            .set_file_name(format!("{stem}.mp4"))
            .add_filter(
                padada_core::tr!(self.settings.lang, "MP4 视频", "MP4 video"),
                &["mp4"],
            );
        if padada_platform::record::record_gif_supported() {
            dialog = dialog.add_filter(
                padada_core::tr!(self.settings.lang, "GIF 动图", "Animated GIF"),
                &["gif"],
            );
        }
        let Some(dest) = dialog.save_file() else {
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
                self.settings
                    .ffmpeg_path
                    .as_deref()
                    .map(std::path::Path::new),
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
            Err(e) => self.toast(format!("保存录制失败：{e}（临时文件：{}）", temp.display())),
        }
        ctx.request_repaint();
    }

    pub(crate) fn stop_recording(&mut self, ctx: &egui::Context) {
        let Some(mut rec) = self.recorder.take() else {
            return;
        };
        self.record_started = None;
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let out = rec.stop().map_err(|e| e.to_string());
            let _ = tx.send(out);
            repaint.request_repaint_of(egui::ViewportId::ROOT);
        });
        self.record_rx = Some(rx);
        self.toast("正在保存录制…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    pub(crate) fn view_recording(&mut self, ui: &mut egui::Ui) {
        let elapsed = self.record_started.map(|started| started.elapsed());
        if let Some(padada_ui::recording::RecordingAction::Stop) =
            padada_ui::recording::show(ui, self.settings.lang, elapsed)
        {
            self.stop_recording(&ui.ctx().clone());
        }
    }

    pub(crate) fn poll_record(&mut self, ctx: &egui::Context) {
        if let Some(request) = self.pending_record.take() {
            self.open_recording(ctx, request);
        }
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
        if self.record_rx.is_none() && self.mode == Mode::Hidden {
            self.go_hidden(ctx);
        }
    }
}
