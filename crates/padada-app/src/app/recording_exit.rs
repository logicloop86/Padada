//! 退出路径下的录制收尾（阻塞式保存 + 消息框）。

use std::time::Duration;

use super::recording::move_file;
use super::App;

impl App {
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

}
