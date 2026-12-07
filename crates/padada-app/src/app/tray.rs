//! 托盘图标：跟着「显示菜单栏图标」开关显隐，并把菜单动作交回主流程。

use padada_core::i18n::tr;
use padada_platform::tray::{self, TrayAction};
use egui::Context;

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
                settings: tr(lang, "设置", "Settings").to_owned(),
                quit: tr(lang, "退出应用", "Quit").to_owned(),
            },
        );
    }

    /// 消化托盘线程送回来的点击。隐藏态每 60ms 醒一次，够用。
    pub(crate) fn poll_tray(&mut self, ctx: &Context) {
        while let Ok(action) = self.tray_events.try_recv() {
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
                TrayAction::Settings => {
                    self.show_settings_window(ctx);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Quit => {
                    self.settings.show_menu_bar_icon = false;
                    self.sync_tray();
                    std::process::exit(0);
                }
            }
        }
    }
}
