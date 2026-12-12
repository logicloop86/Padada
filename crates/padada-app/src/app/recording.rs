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
        let manual = self.settings.record_format == padada_core::settings::RecordFormat::Manual;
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

    fn open_recording(&mut self, ctx: &egui::Context, req: padada_platform::record::RecordRequest) {
        match padada_platform::record::start_recording(&req) {
            Ok(rec) => {
                self.go_hidden(ctx);
                self.recorder = Some(rec);
                self.record_started = Some(Instant::now());
                self.record_output = Some(req.output);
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

    fn finish_manual_record(&mut self, ctx: &egui::Context, temp: &std::path::Path, stem: &str) {
        let dir = temp
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let Some(dest) = rfd::FileDialog::new()
            .set_directory(&dir)
            .set_file_name(format!("{stem}.mp4"))
            .add_filter(
                padada_core::tr!(self.settings.lang, "MP4 视频", "MP4 video"),
                &["mp4"],
            )
            .save_file()
        else {
            let _ = std::fs::remove_file(temp);
            self.toast("已取消保存录制");
            return;
        };
        let dest = if dest
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
        {
            dest
        } else {
            // The panel only approved overwriting the name the user entered.
            super::output::unique_path(&dest.with_extension("mp4"))
        };
        match move_file(temp, &dest) {
            Ok(()) => {
                self.toast(format!("已保存录制：{}", dest.display()));
                if self.settings.show_in_finder {
                    let _ = padada_platform::shell::reveal_in_file_manager(&dest);
                }
            }
            Err(e) => self.toast(format!("保存录制失败：{e}（临时文件：{}）", temp.display())),
        }
        ctx.request_repaint();
    }

    /// 退出前收尾录制：结束录制并等 MP4 finalize。
    ///
    /// 手动保存模式弹出保存位置对话框；自动保存模式用消息框明确告诉用户保存到了哪里。
    /// 必须在 `std::process::exit` 之前调用——进程一退，后台 finalize 线程和 toast 都没了。
    pub(crate) fn finish_recording_on_exit(&mut self, ctx: &egui::Context) {
        // 还没真正开始的录制直接丢弃：退出后没有进程再去写这个文件。
        self.pending_record = None;
        if self.recorder.is_some() {
            self.stop_recording(ctx);
        }
        let Some(rx) = self.record_rx.take() else {
            return;
        };
        let lang = self.settings.lang;
        let pending_path = self.record_output.clone();
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(path)) => {
                self.record_rx = None;
                self.record_output = None;
                if self.record_manual {
                    self.record_manual = false;
                    let stem = self
                        .record_default_name
                        .take()
                        .unwrap_or_else(|| "padada-rec".to_owned());
                    self.save_manual_on_exit(&path, &stem, lang);
                } else {
                    if self.settings.show_in_finder {
                        let _ = padada_platform::shell::reveal_in_file_manager(&path);
                    }
                    padada_shell::show_message_box(
                        padada_core::brand::NAME,
                        &format!(
                            "{}{}",
                            padada_core::tr!(lang, "录制已保存到：", "Recording saved to:"),
                            path.display()
                        ),
                        padada_shell::MessageKind::Info,
                    );
                }
            }
            Ok(Err(e)) => {
                self.record_rx = None;
                self.record_output = None;
                padada_shell::show_message_box(
                    padada_core::brand::NAME,
                    &format!(
                        "{}{e}",
                        padada_core::tr!(lang, "保存录制失败：", "Could not save recording: ")
                    ),
                    padada_shell::MessageKind::Error,
                );
            }
            Err(_) => {
                // 等满 10 秒还没 finalize：如实告诉用户文件可能不完整。
                let path = pending_path
                    .map(|p| format!(" {}", p.display()))
                    .unwrap_or_default();
                padada_shell::show_message_box(
                    padada_core::brand::NAME,
                    &format!(
                        "{}{path}",
                        padada_core::tr!(
                            lang,
                            "录制保存超时，文件可能不完整：",
                            "Timed out while saving the recording; the file may be incomplete:"
                        )
                    ),
                    padada_shell::MessageKind::Warning,
                );
            }
        }
    }

    /// 退出路径下的手动保存。取消保存就删掉临时文件（与正常停止一致）；
    /// 失败用消息框说明，因为进程马上要退，toast 已经没机会显示。
    fn save_manual_on_exit(
        &mut self,
        temp: &std::path::Path,
        stem: &str,
        lang: padada_core::Lang,
    ) {
        let dir = temp
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let Some(dest) = rfd::FileDialog::new()
            .set_directory(&dir)
            .set_file_name(format!("{stem}.mp4"))
            .add_filter(padada_core::tr!(lang, "MP4 视频", "MP4 video"), &["mp4"])
            .save_file()
        else {
            let _ = std::fs::remove_file(temp);
            return;
        };
        let dest = if dest
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
        {
            dest
        } else {
            super::output::unique_path(&dest.with_extension("mp4"))
        };
        match move_file(temp, &dest) {
            Ok(()) => {
                if self.settings.show_in_finder {
                    let _ = padada_platform::shell::reveal_in_file_manager(&dest);
                }
            }
            Err(e) => {
                padada_shell::show_message_box(
                    padada_core::brand::NAME,
                    &format!("{e}（{}）", temp.display()),
                    padada_shell::MessageKind::Error,
                );
            }
        }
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
