//! 翻译：OCR 截图翻译、OCR 面板文字翻译、provider 选择与结果面板。

use std::time::Duration;

use crate::app::App;

impl App {
    /// 截图翻译：先 OCR，再翻译识别出的文字。
    pub(crate) fn start_screenshot_translate(&mut self, ctx: &egui::Context) {
        if self.translate_rx.is_some() {
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        self.ocr_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let (ocr_provider, ocr_plan) = match self.ocr_plan() {
            Ok(v) => v,
            Err(e) => {
                self.toast(e);
                return;
            }
        };
        if matches!(ocr_plan, crate::app::global::ocr::OcrPlan::Local)
            && !padada_platform::ocr::ocr_supported()
        {
            self.toast("当前系统不支持本机文字识别");
            return;
        }
        let Some((provider, values)) = self.active_translate_provider() else {
            self.toast("请先在设置 → 翻译中启用并填好一家提供商");
            return;
        };
        let target = self.target_lang();
        let dictionary_mode = self.settings.translate.dictionary_mode;
        self.debug_log(&format!(
            "translate start provider={provider} ocr={ocr_provider}"
        ));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = (|| -> Result<(String, String, bool), String> {
                let source = match ocr_plan {
                    crate::app::global::ocr::OcrPlan::Local => {
                        padada_platform::ocr::recognize_text(&img).map_err(|e| e.to_string())?
                    }
                    crate::app::global::ocr::OcrPlan::Cloud(req) => {
                        padada_platform::ocr_cloud::recognize(&req, &img)
                            .map_err(|e| e.to_string())?
                    }
                };
                if source.trim().is_empty() {
                    return Ok((source, String::new(), false));
                }
                let dictionary = dictionary_mode && is_dictionary_query(&source);
                let req = padada_platform::translate::TranslateRequest {
                    provider,
                    text: source.clone(),
                    target_lang: target,
                    dictionary,
                    values,
                };
                let result =
                    padada_platform::translate::translate_text(&req).map_err(|e| e.to_string())?;
                Ok((source, result, dictionary))
            })();
            let _ = tx.send(out);
        });
        self.translate_rx = Some(rx);
        self.toast("正在识别并翻译…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 翻译一段已有文字（OCR 结果面板的「翻译」按钮）。
    pub(crate) fn start_translate_text(&mut self, ctx: &egui::Context, text: &str) {
        if self.translate_rx.is_some() {
            self.toast("正在翻译，请稍候…");
            return;
        }
        let text = text.trim();
        if text.is_empty() {
            self.toast("没有可翻译的文字");
            return;
        }
        self.ocr_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let Some((provider, values)) = self.active_translate_provider() else {
            self.toast("请先在设置 → 翻译中启用并填好一家提供商");
            return;
        };
        let target = self.target_lang();
        let dictionary = self.settings.translate.dictionary_mode && is_dictionary_query(text);
        let source = text.to_owned();
        self.debug_log(&format!(
            "translate text provider={provider} dictionary={dictionary}"
        ));
        let req = padada_platform::translate::TranslateRequest {
            provider,
            text: source.clone(),
            target_lang: target,
            dictionary,
            values,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = padada_platform::translate::translate_text(&req)
                .map(|result| (source, result, dictionary))
                .map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.translate_rx = Some(rx);
        self.toast("正在翻译…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn target_lang(&self) -> String {
        self.settings
            .translate
            .target_lang
            .code(self.settings.lang)
            .to_owned()
    }

    /// 第一家「已启用 + 必填字段齐全」的提供商；Apple 端侧翻译在 Windows 不可用，跳过。
    fn active_translate_provider(
        &self,
    ) -> Option<(String, std::collections::BTreeMap<String, String>)> {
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

    /// 每帧非阻塞收翻译结果；成功打开结果面板，失败按分类 Toast。
    pub(crate) fn poll_translate(&mut self, ctx: &egui::Context) {
        let outcome = {
            let Some(rx) = self.translate_rx.as_ref() else {
                return;
            };
            rx.try_recv()
        };
        let empty = matches!(&outcome, Err(std::sync::mpsc::TryRecvError::Empty));
        if !empty && self.ocr_cancel.load(std::sync::atomic::Ordering::Relaxed) {
            self.translate_rx = None;
            self.ocr_cancel
                .store(false, std::sync::atomic::Ordering::Relaxed);
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "已取消",
                "Cancelled",
            ));
            return;
        }
        match outcome {
            Ok(Ok((source, result, dictionary))) => {
                self.translate_rx = None;
                if result.trim().is_empty() {
                    self.toast("没有识别到可翻译的文字");
                } else {
                    self.debug_log(&format!(
                        "translate ok chars={} dictionary={dictionary}",
                        result.chars().count()
                    ));
                    self.translate_panel = Some(
                        crate::app::edit::translate_panel::TranslatePanel {
                            source,
                            result,
                            dictionary,
                            compare: false,
                        },
                    );
                }
            }
            Ok(Err(e)) => {
                self.translate_rx = None;
                self.debug_log(&format!("translate fail {e}"));
                self.toast(translate_error_summary(&e, self.settings.lang));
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

/// 失败 Toast 只给 1 行分类提示；完整 URL/错误码进诊断日志，避免顶出 Toast 框。
fn translate_error_summary(err: &str, lang: padada_core::Lang) -> String {
    use padada_core::i18n::tr;
    let msg = if err.contains("鉴权失败") {
        tr(lang, "API Key 无效或未授权", "invalid or unauthorized API key")
    } else if err.contains("请求限流") {
        tr(lang, "请求过于频繁，请稍后再试", "too many requests; try again later")
    } else if err.contains("超时") {
        tr(lang, "翻译请求超时，请检查网络", "translation timed out; check your network")
    } else if err.contains("网络错误") {
        tr(
            lang,
            "网络无法连接，请检查接口地址/网络",
            "cannot connect; check the endpoint and network",
        )
    } else if err.contains("内容错误") {
        tr(
            lang,
            "翻译内容无效或为空",
            "the translation content is empty or invalid",
        )
    } else if err.contains("服务端错误") {
        tr(
            lang,
            "翻译服务暂时不可用，请稍后重试",
            "translation service unavailable; try later",
        )
    } else {
        tr(lang, "翻译失败，请稍后重试", "translation failed; try again later")
    };
    format!("{}：{msg}", tr(lang, "翻译失败", "Translation failed"))
}

/// 词典模式只对单个英文词/缩略词生效；整句仍走普通翻译。
fn is_dictionary_query(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && !text.contains(char::is_whitespace)
        && text.len() <= 48
        && text
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'')
}

#[cfg(test)]
mod tests {
    use super::is_dictionary_query;

    #[test]
    fn dictionary_query_is_single_english_word() {
        assert!(is_dictionary_query("resilient"));
        assert!(is_dictionary_query("well-being"));
        assert!(is_dictionary_query("don't"));
        assert!(!is_dictionary_query("hello world"));
        assert!(!is_dictionary_query("你好"));
        assert!(!is_dictionary_query(""));
    }
}

#[cfg(test)]
mod error_summary_tests {
    use super::translate_error_summary;

    #[test]
    fn failure_toast_is_short_and_classified() {
        use padada_core::Lang;
        assert_eq!(
            translate_error_summary(
                "网络错误：http://127.0.0.1:1/x Connection refused",
                Lang::Zh
            ),
            "翻译失败：网络无法连接，请检查接口地址/网络"
        );
        assert_eq!(
            translate_error_summary("鉴权失败（HTTP 401）：bad key", Lang::Zh),
            "翻译失败：API Key 无效或未授权"
        );
        assert_eq!(
            translate_error_summary("请求限流（HTTP 429）", Lang::Zh),
            "翻译失败：请求过于频繁，请稍后再试"
        );
        assert_eq!(
            translate_error_summary("超时：timed out", Lang::Zh),
            "翻译失败：翻译请求超时，请检查网络"
        );
        assert_eq!(
            translate_error_summary("服务端错误（HTTP 503）", Lang::Zh),
            "翻译失败：翻译服务暂时不可用，请稍后重试"
        );
        assert_eq!(
            translate_error_summary("内容错误：响应里没有翻译结果", Lang::Zh),
            "翻译失败：翻译内容无效或为空"
        );
        assert_eq!(
            translate_error_summary("network error", Lang::En),
            "Translation failed：translation failed; try again later"
        );
    }
}
