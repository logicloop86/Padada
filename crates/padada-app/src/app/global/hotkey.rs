//! 全局快捷键分发：动作 → 对应用例。

use padada_core::shortcut::Action;
use padada_platform::hotkey::HotkeyEvent;

use crate::app::{App, Mode};

impl App {
    /// 全局快捷键（任何窗口状态下都可能到达）。
    pub(crate) fn handle_hotkey(&mut self, ctx: &egui::Context, ev: HotkeyEvent) {
        self.debug_log(&format!("hotkey {:?} mode={:?}", ev.action, self.mode));
        // 录制中只允许「录制」本身（停止），其余全局热键屏蔽，避免触发截图等干扰。
        if self.recorder.is_some() && ev.action != Action::Record {
            return;
        }
        use Action::*;
        match ev.action {
            Capture if ev.countdown => {
                if matches!(self.mode, Mode::Hidden | Mode::Settings) {
                    self.begin_countdown(ctx);
                }
            }
            Capture => self.begin_capture(ctx),
            CaptureFullScreen => self.request_capture(ctx, true),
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
            HistoryPanel => self.toggle_history_popup(ctx),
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
            MergeImages => {
                // 编辑态：Ctrl+Shift+8 = 与上一张并排 A|B；隐藏态：多选文件合并。
                if self.mode == Mode::Edit && self.doc.is_some() {
                    self.compare_with_previous(ctx);
                } else {
                    self.merge_images(ctx);
                }
            }
            Undo | Redo | DeleteSelected => {}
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
}
