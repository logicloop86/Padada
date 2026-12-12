//! 文字识别：发起与轮询结果。

use std::time::Duration;
use crate::app::App;

impl App {
    /// 启动本机 OCR（后台线程，结果回主线程剪贴板）。
    pub(crate) fn start_ocr(&mut self, ctx: &egui::Context) {
        if self.ocr_rx.is_some() {
            return;
        }
        if !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        self.debug_log(&format!("ocr start {}x{}", img.width(), img.height()));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.ocr_rx = Some(rx);
        self.toast("正在识别文字…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 每帧非阻塞收 OCR 结果；识别期间定时唤醒，避免窗口没事件时结果躺着。

    pub(crate) fn poll_ocr(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.ocr_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                self.ocr_rx = None;
                if text.trim().is_empty() {
                    self.toast("没有识别到文字");
                } else if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                    self.toast(format!("识别成功，但复制失败：{e}"));
                } else {
                    self.debug_log(&format!("ocr ok chars={}", text.chars().count()));
                    self.toast_copied("已识别并复制文字");
                }
            }
            Ok(Err(e)) => {
                self.ocr_rx = None;
                self.debug_log(&format!("ocr fail {e}"));
                self.toast(format!("识别失败：{e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ocr_rx = None;
                self.toast("识别线程异常退出");
            }
        }
    }


}
