//! 文字识别：发起与轮询结果。

use std::time::Duration;
use crate::app::App;

pub(crate) enum OcrPlan {
    Local,
    Cloud(padada_platform::ocr_cloud::CloudOcrRequest),
}

impl App {
    /// 当前选择的 OCR 提供商；配置不全或未实现时按下一家已启用且完整的云端回退。
    pub(crate) fn ocr_plan(&self) -> Result<(String, OcrPlan), String> {
        let selected = self.settings.ocr_provider;
        let try_endpoint = |p: padada_core::ocr::OcrProvider, require_enabled: bool| {
            let Some(cfg) = self.settings.ocr_cloud.endpoint(p) else {
                return None;
            };
            if require_enabled && !cfg.enabled {
                return None;
            }
            let complete = !cfg.base_url.trim().is_empty()
                && !cfg.model.trim().is_empty()
                && (p != padada_core::ocr::OcrProvider::OpenAiCompatible
                    || !cfg.api_key.trim().is_empty());
            complete.then(|| {
                (
                    p.id().to_owned(),
                    OcrPlan::Cloud(padada_platform::ocr_cloud::CloudOcrRequest {
                        provider: p.id().to_owned(),
                        base_url: cfg.base_url.clone(),
                        api_key: cfg.api_key.clone(),
                        model: cfg.model.clone(),
                        max_side: 1600,
                        jpeg_quality: self.settings.jpeg_quality,
                    }),
                )
            })
        };
        if selected == padada_core::ocr::OcrProvider::Apple {
            return Ok(("apple".to_owned(), OcrPlan::Local));
        }
        if let Some(hit) = try_endpoint(selected, true) {
            return Ok(hit);
        }
        for p in [
            padada_core::ocr::OcrProvider::OpenAiCompatible,
            padada_core::ocr::OcrProvider::Ollama,
        ] {
            if p != selected {
                if let Some(hit) = try_endpoint(p, true) {
                    return Ok(hit);
                }
            }
        }
        Err("请先在设置 → 文字识别中启用并填好一家云端 OCR".to_owned())
    }

    /// 启动 OCR（本机或云端，后台线程，结果回主线程面板）。
    pub(crate) fn start_ocr(&mut self, ctx: &egui::Context) {
        if self.ocr_rx.is_some() {
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let (provider, plan) = match self.ocr_plan() {
            Ok(v) => v,
            Err(e) => {
                self.toast(e);
                return;
            }
        };
        if matches!(plan, OcrPlan::Local) && !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        self.debug_log(&format!(
            "ocr start {}x{} provider={provider}",
            img.width(),
            img.height()
        ));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = match plan {
                OcrPlan::Local => {
                    padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string())
                }
                OcrPlan::Cloud(req) => {
                    padada_platform::ocr_cloud::recognize(&req, &img).map_err(|e| e.to_string())
                }
            };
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
                } else {
                    self.debug_log(&format!("ocr ok chars={}", text.chars().count()));
                    self.ocr_panel = Some(crate::app::edit::ocr_panel::OcrPanel { text });
                }
            }
            Ok(Err(e)) => {
                self.ocr_rx = None;
                self.debug_log(&format!("ocr fail {e}"));
                self.toast(ocr_error_summary(&e));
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

fn ocr_error_summary(err: &str) -> String {
    let msg = if err.contains("鉴权失败") {
        "鉴权失败，请检查 API Key"
    } else if err.contains("请求限流") {
        "请求过于频繁，请稍后再试"
    } else if err.contains("超时") {
        "识别超时，请检查网络"
    } else if err.contains("网络错误") {
        "网络无法连接，请检查接口地址/网络"
    } else if err.contains("内容错误") {
        "识别内容无效或为空"
    } else if err.contains("服务端错误") {
        "OCR 服务暂时不可用，请稍后重试"
    } else {
        "识别失败，请稍后重试"
    };
    format!("识别失败：{msg}")
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use padada_core::ocr::OcrProvider;

    #[test]
    fn selected_cloud_uses_it_and_falls_back_to_other_enabled_endpoint() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.settings.ocr_provider = OcrProvider::OpenAiCompatible;
        app.settings.ocr_cloud.openai.enabled = true;
        app.settings.ocr_cloud.openai.api_key = "k".into();
        app.settings.ocr_cloud.openai.base_url = "http://127.0.0.1:1/v1".into();
        app.settings.ocr_cloud.openai.model = "m".into();
        let (provider, plan) = app.ocr_plan().unwrap();
        assert_eq!(provider, "openai-compatible");
        assert!(matches!(plan, OcrPlan::Cloud(_)));

        app.settings.ocr_cloud.openai.api_key.clear();
        app.settings.ocr_cloud.ollama.enabled = true;
        app.settings.ocr_cloud.ollama.base_url = "http://127.0.0.1:2".into();
        app.settings.ocr_cloud.ollama.model = "llava".into();
        let (provider, _) = app.ocr_plan().unwrap();
        assert_eq!(provider, "ollama");
    }

    #[test]
    fn apple_uses_local_engine() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.settings.ocr_provider = OcrProvider::Apple;
        let (provider, plan) = app.ocr_plan().unwrap();
        assert_eq!(provider, "apple");
        assert!(matches!(plan, OcrPlan::Local));
    }
}
