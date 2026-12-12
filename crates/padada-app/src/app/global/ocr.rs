//! 文字识别：发起与轮询结果。

use std::time::Duration;
use crate::app::App;

pub(crate) enum OcrPlan {
    Local,
    Cloud(padada_platform::ocr_cloud::CloudOcrRequest),
}

impl App {
    /// 当前选择的 OCR 提供商；配置不全或不可用时按下一家已启用且完整的
    /// 云端 provider 回退（顺序同设置页）。
    pub(crate) fn ocr_plan(&self) -> Result<(String, OcrPlan), String> {
        let selected = self.settings.ocr_provider;
        let try_endpoint = |p: padada_core::ocr::OcrProvider, require_enabled: bool| {
            let cfg = self.settings.ocr_cloud.endpoint(p)?;
            if require_enabled && !cfg.enabled {
                return None;
            }
            let need_key = !matches!(
                p,
                padada_core::ocr::OcrProvider::Ollama | padada_core::ocr::OcrProvider::AzureVision
            ) || p == padada_core::ocr::OcrProvider::AzureVision;
            let complete = !cfg.base_url.trim().is_empty()
                && (!need_key || !cfg.api_key.trim().is_empty())
                && (!matches!(
                    p,
                    padada_core::ocr::OcrProvider::Baidu
                        | padada_core::ocr::OcrProvider::Tencent
                ) || !cfg.api_secret.trim().is_empty())
                && (!matches!(
                    p,
                    padada_core::ocr::OcrProvider::OpenAiCompatible
                        | padada_core::ocr::OcrProvider::Ollama
                ) || !cfg.model.trim().is_empty())
                && (p != padada_core::ocr::OcrProvider::Tencent
                    || !cfg.region.trim().is_empty());
            complete.then(|| {
                (
                    p.id().to_owned(),
                    OcrPlan::Cloud(padada_platform::ocr_cloud::CloudOcrRequest {
                        provider: p.id().to_owned(),
                        base_url: cfg.base_url.clone(),
                        api_key: cfg.api_key.clone(),
                        api_secret: cfg.api_secret.clone(),
                        region: cfg.region.clone(),
                        model: cfg.model.clone(),
                        max_side: 1600,
                        jpeg_quality: self.settings.jpeg_quality,
                        cancel: Some(self.ocr_cancel.clone()),
                    }),
                )
            })
        };
        if selected == padada_core::ocr::OcrProvider::Apple {
            return Ok(("apple".to_owned(), OcrPlan::Local));
        }
        if let Some(hit) = try_endpoint(selected, false) {
            return Ok(hit);
        }
        for p in [
            padada_core::ocr::OcrProvider::Baidu,
            padada_core::ocr::OcrProvider::Tencent,
            padada_core::ocr::OcrProvider::GoogleVision,
            padada_core::ocr::OcrProvider::AzureVision,
            padada_core::ocr::OcrProvider::OcrSpace,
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
        self.ocr_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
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
        self.ocr_last_provider = Some(provider.clone());
        self.toast("正在识别文字…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 每帧非阻塞收 OCR 结果；识别期间定时唤醒，避免窗口没事件时结果躺着。

    pub(crate) fn poll_ocr(&mut self, ctx: &egui::Context) {
        let outcome = {
            let Some(rx) = self.ocr_rx.as_ref() else {
                return;
            };
            rx.try_recv()
        };
        let empty = matches!(&outcome, Err(std::sync::mpsc::TryRecvError::Empty));
        if !empty && self.ocr_cancel.load(std::sync::atomic::Ordering::Relaxed) {
            self.ocr_rx = None;
            self.ocr_cancel
                .store(false, std::sync::atomic::Ordering::Relaxed);
            self.ocr_last_provider = None;
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "已取消",
                "Cancelled",
            ));
            return;
        }
        match outcome {
            Ok(Ok(text)) => {
                self.ocr_rx = None;
                if text.trim().is_empty() {
                    self.toast("没有识别到文字");
                } else {
                    self.debug_log(&format!("ocr ok chars={}", text.chars().count()));
                    let source = self
                        .ocr_last_provider
                        .take()
                        .map(|id| ocr_source_label(&id, self.settings.lang));
                    self.ocr_panel =
                        Some(crate::app::edit::ocr_panel::OcrPanel { text, source });
                }
            }
            Ok(Err(e)) => {
                self.ocr_rx = None;
                let summary = ocr_error_summary(&e, self.settings.lang);
                self.debug_log(&format!("ocr fail {summary}"));
                self.toast(summary);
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

fn ocr_source_label(id: &str, lang: padada_core::Lang) -> String {
    use padada_core::ocr::OcrProvider;
    match id {
        "apple" => {
            if cfg!(windows) {
                padada_core::i18n::tr(lang, "Windows 本地 OCR", "Windows on-device OCR").to_owned()
            } else {
                padada_core::i18n::tr(lang, "Apple 本地识别", "Apple on-device").to_owned()
            }
        }
        other => OcrProvider::all()
            .into_iter()
            .find(|p| p.id() == other)
            .map(|p| p.label(lang))
            .unwrap_or_else(|| other.to_owned()),
    }
}

fn ocr_error_summary(err: &str, lang: padada_core::Lang) -> String {
    use padada_core::i18n::tr;
    let msg = if err.contains("鉴权失败") {
        tr(lang, "鉴权失败，请检查 API Key", "authentication failed; check the API key")
    } else if err.contains("请求限流") {
        tr(lang, "请求过于频繁，请稍后再试", "too many requests; try again later")
    } else if err.contains("超时") {
        tr(lang, "识别超时，请检查网络", "OCR timed out; check your network")
    } else if err.contains("网络错误") {
        tr(lang, "网络无法连接，请检查接口地址/网络", "cannot connect; check the endpoint and network")
    } else if err.contains("内容错误") {
        tr(lang, "识别内容无效或为空", "the OCR result is empty or invalid")
    } else if err.contains("服务端错误") {
        tr(lang, "OCR 服务暂时不可用，请稍后重试", "OCR service unavailable; try later")
    } else if err.contains("已取消") {
        return tr(lang, "已取消", "Cancelled").to_owned();
    } else {
        tr(lang, "识别失败，请稍后重试", "OCR failed; try again later")
    };
    let sep = if lang == padada_core::Lang::Zh { "：" } else { ": " };
    format!("{}{sep}{msg}", tr(lang, "识别失败", "OCR failed"))
}

#[cfg(test)]
mod error_summary_tests {
    use super::ocr_error_summary;

    #[test]
    fn failure_toast_is_localized_and_short() {
        use padada_core::Lang;
        assert_eq!(
            ocr_error_summary("网络错误：http://x refused", Lang::Zh),
            "识别失败：网络无法连接，请检查接口地址/网络"
        );
        assert_eq!(
            ocr_error_summary("鉴权失败（HTTP 401）", Lang::En),
            "OCR failed: authentication failed; check the API key"
        );
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use padada_core::ocr::OcrProvider;

    #[test]
    fn selected_cloud_uses_it_and_falls_back_to_other_enabled_endpoint() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.settings.ocr_cloud = padada_core::ocr::OcrCloudSettings::default();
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
        app.settings.ocr_cloud = padada_core::ocr::OcrCloudSettings::default();
        app.settings.ocr_provider = OcrProvider::Apple;
        let (provider, plan) = app.ocr_plan().unwrap();
        assert_eq!(provider, "apple");
        assert!(matches!(plan, OcrPlan::Local));
    }
}
