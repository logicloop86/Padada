//! 全局快捷键分发、倒计时视图、剪贴板/全屏入口。
//!
//! 这里只做「收到一个动作后走哪个用例」，不重复 capture/edit/output 里已有的实现。

use std::time::{Duration, Instant};

use capcap_core::shortcut::Action;
use capcap_core::{Doc, Rect};
use capcap_platform::hotkey::HotkeyEvent;
use capcap_ui::tex;
use egui::{pos2, Align2, Color32, FontId, Key, Ui};

use super::{App, Mode};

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
                self.settings_tab = capcap_ui::settings_panel::SettingsTab::History;
                self.show_settings_window(ctx);
            }
            Eyedropper => {
                if self.mode == Mode::Edit {
                    self.tool = capcap_core::Tool::Select;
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
            UploadFile | Ocr | CopyImageText | TranslateCapture | Record | MergeImages
            | PinClipboardText => {
                // 这些动作的入口已存在，底层能力（上传 / OCR / 录制 / 合并）还没接，
                // 明确告知用户而不是静默失败。
                self.toast(format!("{} 暂不可用", ev.action.name(self.settings.lang)));
            }
        }
    }

    // ------------------------------------------------------------------
    // 倒计时
    // ------------------------------------------------------------------

    pub(crate) fn begin_countdown(&mut self, ctx: &egui::Context) {
        let Some(target) = capcap_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        let secs = self.settings.countdown_secs.max(1);
        self.countdown_total = secs;
        self.countdown_bounds = Some(target.bounds);
        self.countdown_until = Some(Instant::now() + Duration::from_secs(secs as u64));
        self.mode = Mode::Countdown;
        self.fill_screen(ctx, target.bounds);
        ctx.request_repaint();
    }

    pub(crate) fn view_countdown(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        ui.painter()
            .rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(150));

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.cancel_countdown(&ctx);
            return;
        }

        let now = Instant::now();
        let Some(until) = self.countdown_until else {
            self.cancel_countdown(&ctx);
            return;
        };
        let remain = until.saturating_duration_since(now).as_secs_f32().ceil() as u32;
        if remain == 0 {
            let Some(bounds) = self.countdown_bounds else {
                self.cancel_countdown(&ctx);
                return;
            };
            self.countdown_until = None;
            self.begin_capture_on(&ctx, bounds);
            return;
        }
        let painter = ui.painter();
        painter.text(
            pos2(full.center().x, full.center().y - 10.0),
            Align2::CENTER_CENTER,
            remain.to_string(),
            FontId::proportional(96.0),
            Color32::WHITE,
        );
        painter.text(
            pos2(full.center().x, full.center().y + 62.0),
            Align2::CENTER_CENTER,
            format!(
                "{} · {}",
                capcap_core::i18n::tr(self.settings.lang, "准备截图", "Get ready"),
                capcap_core::i18n::tr(self.settings.lang, "按 Esc 取消", "Press Esc to cancel")
            ),
            FontId::proportional(14.0),
            Color32::from_white_alpha(210),
        );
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
        let Some(target) = capcap_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        let Ok(snapshot) = capcap_platform::capture_screen(target.bounds) else {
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
        self.doc = Some(Doc::new(img));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, target.bounds);
        self.rebuild_preview(ctx);
    }

    pub(crate) fn edit_clipboard_image(&mut self, ctx: &egui::Context) {
        match capcap_platform::clipboard::read_clipboard_image() {
            Ok(Some(img)) => self.open_image_doc(ctx, img),
            Ok(None) => self.toast("剪贴板里没有图片"),
            Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
        }
    }

    pub(crate) fn pin_clipboard_image(&mut self, ctx: &egui::Context) {
        match capcap_platform::clipboard::read_clipboard_image() {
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
        let bounds = capcap_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        self.frozen = None;
        self.frozen_tex = None;
        self.screen_bounds = bounds;
        self.selection = None;
        self.doc = Some(Doc::new(img));
        self.mode = Mode::Edit;
        self.active_id = None;
        self.selected = None;
        self.current_history = None;
        self.fill_screen(ctx, bounds);
        self.rebuild_preview(ctx);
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
