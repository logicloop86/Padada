//! 托盘图标：跟着「显示菜单栏图标」开关显隐，并把菜单动作交回主流程。

use egui::Context;
use padada_core::i18n::tr;
use padada_platform::tray::{self, TrayAction};

use super::App;

impl App {
    /// 按当前设置把托盘显示或收起。文案跟界面语言走。
    pub(crate) fn sync_tray(&self) {
        use padada_core::shortcut::{binding_label, Action};
        let lang = self.settings.lang;
        let cut = |action: Action| {
            binding_label(
                &self.settings.shortcuts,
                action,
                lang,
                cfg!(target_os = "macos"),
            )
            .map(|label| format!("  {label}"))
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
                crossborder: tr(lang, "跨境运营", "Cross-border").to_owned(),
                translate: with_cut(tr(lang, "截图即译", "Translate screenshot"), Action::TranslateCapture),
                compare: with_cut(tr(lang, "竞品并排对比", "Compare side by side"), Action::MergeImages),
                scroll: tr(lang, "网页长截图", "Scrolling capture").to_owned(),
                ocr: with_cut(tr(lang, "提取外文文案 OCR", "Extract text (OCR)"), Action::Ocr),
                ecommerce: tr(lang, "电商客服", "E-commerce support").to_owned(),
                credential: tr(lang, "凭证截图（隐私打码）", "Receipt (privacy mask)").to_owned(),
                steps: tr(lang, "步骤图说明（①②③）", "Step annotations (①②③)").to_owned(),
                chat_stitch: tr(lang, "聊天 / 订单竖拼", "Stitch chat / orders").to_owned(),
                upload_after: with_cut(tr(lang, "截后直传图床", "Capture & upload"), Action::UploadFile),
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
        // 已下载并校验完成的更新：在进程退出前启动替换脚本。
        // 脚本会等本进程退出后再替换，失败时自动回滚旧版。
        self.maybe_install_ready_on_exit();
        std::process::exit(0);
    }

    /// 消化托盘线程送回来的点击。隐藏态每 60ms 醒一次，够用。
    pub(crate) fn poll_tray(&mut self, ctx: &Context) {
        // macOS 的状态栏项只能在主线程建；首帧起每帧泵一次，
        // 把「显示菜单栏图标」开关落到 NSStatusItem 上。
        padada_platform::tray::pump_tray();
        while let Ok(action) = self.tray_events.try_recv() {
            if self.image_picker.is_pending() && !matches!(action, TrayAction::Quit) {
                continue;
            }
            match action {
                TrayAction::Screenshot => self.begin_capture(ctx),
                TrayAction::CaptureFullScreen => self.request_capture(ctx, true),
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
                TrayAction::History => self.toggle_history_popup(ctx),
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
                TrayAction::TranslateShot => {
                    self.start_workflow(&ctx, super::WorkflowPreset::Translate)
                }
                TrayAction::CompareSideBySide => {
                    self.start_workflow(&ctx, super::WorkflowPreset::Compare)
                }
                TrayAction::ScrollCapture => {
                    self.start_workflow(&ctx, super::WorkflowPreset::Scroll)
                }
                TrayAction::OcrExtract => self.start_workflow(&ctx, super::WorkflowPreset::Ocr),
                TrayAction::CredentialShot => {
                    self.start_workflow(&ctx, super::WorkflowPreset::Credential)
                }
                TrayAction::StepShot => self.start_workflow(&ctx, super::WorkflowPreset::Steps),
                TrayAction::ChatStitch => self.open_stitch_drawer(&ctx),
                TrayAction::UploadAfterShot => {
                    self.start_workflow(&ctx, super::WorkflowPreset::UploadAfter)
                }
            }
        }
    }
}
