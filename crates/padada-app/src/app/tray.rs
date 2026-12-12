//! 托盘图标：跟着「显示菜单栏图标」开关显隐，并把菜单动作交回主流程。

use egui::Context;
use padada_core::i18n::tr;
use padada_platform::tray::{self, TrayAction};

use super::{App, Mode};

impl App {
    /// 按当前设置把托盘显示或收起。文案跟界面语言走。
    pub(crate) fn sync_tray(&self) {
        use padada_core::shortcut::{default_bindings, Action, Trigger};
        let lang = self.settings.lang;
        let binds = default_bindings();
        let cut = |action: Action| {
            self.settings
                .shortcuts
                .get(action.id())
                .or_else(|| binds.get(action.id()))
                .and_then(|raw| Trigger::parse(raw))
                .map(|t| format!("  {}", t.label_platform(lang, cfg!(target_os = "macos"))))
                .unwrap_or_default()
        };
        let with_cut = |text: &str, action: Action| format!("{text}{}", cut(action));
        let recording = self.recorder.is_some();
        let record = if recording {
            tr(lang, "停止录制", "Stop recording")
        } else {
            tr(lang, "开始录制", "Start recording")
        };
        self.tray.set_visible(
            self.settings.show_menu_bar_icon,
            tray::TrayLabels {
                screenshot: with_cut(tr(lang, "截图", "Screenshot"), Action::Capture),
                fullscreen: with_cut(tr(lang, "截全屏", "Capture full screen"), Action::CaptureFullScreen),
                merge: with_cut(tr(lang, "合并图片", "Merge images"), Action::MergeImages),
                qrcode: tr(lang, "文本二维码", "Text QR code").to_owned(),
                upload: with_cut(tr(lang, "上传当前截图", "Upload current capture"), Action::UploadFile),
                record: format!("{record}{}", cut(Action::Record)),
                clipboard_image: with_cut(tr(lang, "编辑剪贴板图片", "Edit clipboard image"), Action::EditClipboardImage),
                history: with_cut(tr(lang, "历史面板", "History panel"), Action::HistoryPanel),
                settings: tr(lang, "设置", "Settings").to_owned(),
                quit: tr(lang, "退出应用", "Quit").to_owned(),
            },
        );
    }

    /// 真正退出进程：设置落盘、录制收尾、收起托盘图标，然后退出。
    ///
    /// 托盘菜单「退出」与设置侧栏「退出应用」共用这一条路径。
    pub(crate) fn quit_app(&mut self, ctx: &Context) {
        // persist 必须在 show_menu_bar_icon=false 之前，否则会把「退出时收起图标」写进设置。
        self.persist_settings();
        // 录制收尾：等 MP4 finalize；手动模式让用户选保存位置，自动模式明确提示保存路径。
        self.finish_recording_on_exit(ctx);
        self.settings.show_menu_bar_icon = false;
        self.sync_tray();
        self.tray
            .wait_icon_removed(std::time::Duration::from_millis(300));
        std::process::exit(0);
    }

    /// 消化托盘线程送回来的点击。隐藏态每 60ms 醒一次，够用。
    pub(crate) fn poll_tray(&mut self, ctx: &Context) {
        while let Ok(action) = self.tray_events.try_recv() {
            if self.image_picker.is_pending() && !matches!(action, TrayAction::Quit) {
                continue;
            }
            match action {
                TrayAction::Screenshot => {
                    if self.mode != Mode::Capture {
                        self.begin_capture(ctx);
                    }
                }
                TrayAction::CaptureFullScreen => {
                    if !matches!(self.mode, Mode::Capture | Mode::Countdown | Mode::Edit) {
                        self.begin_fullscreen_capture(ctx);
                    }
                }
                TrayAction::MergeImages => self.merge_images(ctx),
                TrayAction::QrCode => self.qr_from_clipboard(ctx),
                TrayAction::Upload => {
                    if self.doc.is_some() {
                        self.start_upload(ctx);
                    } else {
                        self.toast("请先截图再上传");
                    }
                }
                TrayAction::Record => self.toggle_recording_from_global(ctx),
                TrayAction::History => {
                    if self.history_popup {
                        self.close_history_popup(ctx);
                    } else {
                        self.load_history();
                        self.load_thumbs(ctx);
                        self.history_popup_cursor = 0;
                        self.history_popup_pos = None;
                        self.history_popup = true;
                    }
                }
                TrayAction::ClipboardImage => {
                    match padada_platform::clipboard::read_clipboard_image() {
                        Ok(Some(img)) => self.open_image_doc(ctx, img),
                        Ok(None) => self.toast("剪贴板里没有图片"),
                        Err(e) => self.toast(format!("读取剪贴板失败：{e}")),
                    }
                }
                TrayAction::Settings => {
                    self.show_settings_window(ctx);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Quit => self.quit_app(&ctx),
            }
        }
    }
}
