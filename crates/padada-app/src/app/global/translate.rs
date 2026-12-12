//! 截图翻译：发起、选择 provider、轮询结果。

use std::time::Duration;
use crate::app::App;

impl App {
    /// 截图翻译：先 OCR，再用设置页启用的第一家完整配置的提供商翻译。
    pub(crate) fn start_screenshot_translate(&mut self, ctx: &egui::Context) {
        if self.translate_rx.is_some() {
            return;
        }
        if !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let Some((provider, values)) = self.active_translate_provider() else {
            self.toast("请先在设置 → 翻译中启用并填好一家提供商");
            return;
        };
        self.debug_log(&format!("translate start provider={provider}"));
        let target = if self.settings.lang == padada_core::Lang::Zh {
            "zh"
        } else {
            "en"
        }
        .to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = (|| -> Result<String, String> {
                let text = padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string())?;
                if text.trim().is_empty() {
                    return Ok(String::new());
                }
                let req = padada_platform::translate::TranslateRequest {
                    provider,
                    text,
                    target_lang: target,
                    values,
                };
                padada_platform::translate::translate_text(&req).map_err(|e| e.to_string())
            })();
            let _ = tx.send(out);
        });
        self.translate_rx = Some(rx);
        self.toast("正在识别并翻译…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 第一家「已启用 + 必填字段齐全」的提供商；Apple 端侧翻译在 Windows 不可用，跳过。

    fn active_translate_provider(&self) -> Option<(String, std::collections::BTreeMap<String, String>)> {
        for p in padada_core::translate::providers() {
            if p.id == "apple" {
                continue;
            }
            let form = self.settings.translate.form(p.id);
            if form.enabled && form.missing(p).is_empty() {
                return Some((p.id.to_owned(), form.values));
            }
        }
        None
    }

    /// 每帧非阻塞收翻译结果。

    pub(crate) fn poll_translate(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.translate_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                self.translate_rx = None;
                if text.trim().is_empty() {
                    self.toast("没有识别到文字");
                } else if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                    self.toast(format!("翻译成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已翻译并复制译文");
                }
            }
            Ok(Err(e)) => {
                self.translate_rx = None;
                self.toast(format!("翻译失败：{e}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.translate_rx = None;
                self.toast("翻译线程异常退出");
            }
        }
    }


}
