//! 托盘图标：跟着「显示菜单栏图标」开关显隐，并把菜单动作交回主流程。

use egui::Context;
use padada_core::i18n::tr;
use padada_platform::tray::{self, TrayAction};

use super::{App, Mode};

impl App {
    /// 按当前设置把托盘显示或收起。文案跟界面语言走。
    pub(crate) fn sync_tray(&self) {
        let lang = self.settings.lang;
        self.tray.set_visible(
            self.settings.show_menu_bar_icon,
            tray::TrayLabels {
                screenshot: tr(lang, "截图", "Screenshot").to_owned(),
                fullscreen: tr(lang, "截全屏", "Capture full screen").to_owned(),
                merge: tr(lang, "合并图片", "Merge images").to_owned(),
                qrcode: tr(lang, "文本二维码", "Text QR code").to_owned(),
                upload: tr(lang, "上传当前截图", "Upload current capture").to_owned(),
                record: tr(lang, "开始/停止录制", "Start/stop recording").to_owned(),
                clipboard_image: tr(lang, "编辑剪贴板图片", "Edit clipboard image").to_owned(),
                history: tr(lang, "历史面板", "History panel").to_owned(),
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
        // 录制收尾是后台线程：必须等它把 MP4 finalize 完再退，否则文件可能没写完。
        if self.recorder.is_some() {
            self.stop_recording(ctx);
        }
        if let Some(rx) = self.record_rx.take() {
            // 最多等 10 秒；超时也照常退出，避免程序卡在这里。
            let _ = rx.recv_timeout(std::time::Duration::from_secs(10));
        }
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
