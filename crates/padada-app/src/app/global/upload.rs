//! 图床上传：发起、选择图床、轮询结果与日志。

use std::time::Duration;
use crate::app::App;

impl App {
    pub(crate) fn start_upload(&mut self, ctx: &egui::Context) {
        if self.upload_rx.is_some() {
            return;
        }
        let Some(img) = self.doc.as_ref().map(padada_core::export::render) else {
            return;
        };
        let Some((provider, values)) = self.active_upload_provider() else {
            self.toast("请先在设置 → 图床中启用并填好一家图床");
            return;
        };
        let provider_id = provider.id().to_owned();
        let log_provider = provider_id.clone();
        let compressed = matches!(
            self.settings.quality_upload,
            padada_core::settings::OutputQuality::Compressed
        );
        let jpeg_quality = self.settings.jpeg_quality;
        let png_compression = self.settings.png_compression;
        let ext = if compressed { "jpg" } else { "png" };
        let dir = self
            .settings
            .save_dir
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let file_name = format!("{}.{}", self.expanded_image_name(&dir, &img), ext);
        let want_history = self.settings.history_enabled && !self.settings.history_locked;
        let history_limit = self.settings.history_limit;
        let history_tx = self.history_done_tx.clone();
        let (beautify, wallpaper) = self.beautify_parts();
        let wm = self.watermark_export_parts();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let img = if beautify.enabled {
                padada_core::beautify::render(&img, &beautify, wallpaper.as_deref())
            } else {
                img
            };
            let img = crate::app::watermark::apply(img, &wm);
            let (bytes, content_type) = if compressed {
                match padada_core::encode::jpeg_bytes(&img, jpeg_quality) {
                    Ok(bytes) => (bytes, "image/jpeg"),
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string()));
                        return;
                    }
                }
            } else {
                match padada_core::encode::png_bytes(&img, png_compression) {
                    Ok(bytes) => (bytes, "image/png"),
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string()));
                        return;
                    }
                }
            };
            let req = padada_platform::upload::UploadRequest {
                provider: provider_id,
                file_name,
                content_type: content_type.to_owned(),
                bytes,
                values,
            };
            let out = padada_platform::upload::upload_image(&req).map_err(|e| e.to_string());
            if out.is_ok() && want_history {
                if let Ok(entry) = padada_platform::storage::push_history(&img, history_limit) {
                    let _ = history_tx.send(entry);
                }
            }
            let _ = tx.send(out);
        });
        // 真正发起正常上传时才清掉测试标记；测试仍在跑时上面的 early-return 不会误清。
        self.upload_is_test = false;
        self.upload_rx = Some(rx);
        self.upload_provider = Some(provider.id().to_owned());
        self.debug_log(&format!("upload start provider={log_provider}"));
        self.toast("正在上传…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 默认图床优先，其次第一家「已启用 + 必填齐全」的图床。

    fn active_upload_provider(
        &self,
    ) -> Option<(
        padada_core::imagehost::Provider,
        std::collections::BTreeMap<String, String>,
    )> {
        let pick = |p: padada_core::imagehost::Provider| {
            let form = self.settings.imagehost.form_or_default(p);
            if form.enabled && form.is_valid(p) {
                Some((p, form.values))
            } else {
                None
            }
        };
        if let Some(id) = &self.settings.imagehost.default_provider {
            if let Some(p) = padada_core::imagehost::Provider::ALL
                .iter()
                .copied()
                .find(|p| p.id() == id)
            {
                if let Some(hit) = pick(p) {
                    return Some(hit);
                }
            }
        }
        padada_core::imagehost::Provider::ALL
            .iter()
            .copied()
            .find_map(pick)
    }

    /// 设置页「测试」：用一张 64×64 纯色 PNG 真实上传一次，不复制链接。
    pub(crate) fn start_test_upload(
        &mut self,
        ctx: &egui::Context,
        provider: padada_core::imagehost::Provider,
    ) {
        if self.upload_rx.is_some() {
            self.toast("正在上传，请稍候…");
            return;
        }
        let form = self.settings.imagehost.form_or_default(provider);
        let missing = form.missing(provider);
        if !missing.is_empty() {
            let line = padada_core::imagehost::missing_line(self.settings.lang, &missing);
            self.settings.imagehost.push_log(provider.id(), line);
            self.persist_settings();
            self.toast("请先填好必填项");
            return;
        }
        let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([59, 130, 246, 255]));
        let mut bytes = Vec::new();
        {
            let mut cursor = std::io::Cursor::new(&mut bytes);
            if image::DynamicImage::ImageRgba8(img)
                .write_to(&mut cursor, image::ImageFormat::Png)
                .is_err()
            {
                self.toast("编码测试图片失败");
                return;
            }
        }
        let provider_id = provider.id().to_owned();
        let log_provider = provider_id.clone();
        let values = form.values;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let req = padada_platform::upload::UploadRequest {
                provider: provider_id,
                file_name: "padada-test.png".to_owned(),
                content_type: "image/png".to_owned(),
                bytes,
                values,
            };
            let out = padada_platform::upload::upload_image(&req).map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        self.upload_rx = Some(rx);
        self.upload_provider = Some(provider.id().to_owned());
        self.upload_is_test = true;
        self.debug_log(&format!("upload test start provider={log_provider}"));
        self.toast("正在测试上传…");
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    /// 每帧非阻塞收上传结果：复制链接 + 写图床日志。

    pub(crate) fn poll_upload(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.upload_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(url)) => {
                self.upload_rx = None;
                let provider = self.upload_provider.take().unwrap_or_default();
                if self.upload_is_test {
                    self.upload_is_test = false;
                    self.log_upload(&provider, format!("测试上传成功: {url}"));
                    self.debug_log(&format!("upload test ok provider={provider}"));
                    self.toast("测试上传成功");
                    return;
                }
                let link = if self.settings.imagehost.markdown_link {
                    format!("![image]({url})")
                } else {
                    url.clone()
                };
                if let Err(e) = padada_platform::clipboard::copy_text(&link) {
                    self.toast(format!("上传成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已上传并复制链接");
                }
                self.debug_log(&format!("upload ok provider={provider}"));
                self.log_upload(&provider, format!("上传成功: {url}"));
            }
            Ok(Err(e)) => {
                self.upload_rx = None;
                let provider = self.upload_provider.take().unwrap_or_default();
                self.debug_log(&format!("upload fail provider={provider} {e}"));
                if self.upload_is_test {
                    self.upload_is_test = false;
                    self.log_upload(&provider, format!("测试上传失败: {e}"));
                    self.toast(upload_error_summary(&e, self.settings.lang));
                } else {
                    self.toast(format!(
                        "{} · {}",
                        upload_error_summary(&e, self.settings.lang),
                        padada_core::i18n::tr(
                            self.settings.lang,
                            "截图仍在，按 Enter 复制原图兜底",
                            "capture kept; press Enter to copy it instead"
                        )
                    ));
                    self.log_upload(&provider, format!("上传失败: {e}"));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.upload_rx = None;
                self.upload_provider = None;
                self.upload_is_test = false;
                self.toast("上传线程异常退出");
            }
        }
    }


    fn log_upload(&mut self, provider: &str, msg: String) {
        if provider.is_empty() {
            return;
        }
        let now = padada_platform::local_now();
        let hms = format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second);
        let line = format!("{} {msg}", padada_core::imagehost::log_stamp_of(&hms));
        self.settings.imagehost.push_log(provider, line);
        self.persist_settings();
    }


}

/// 上传失败 Toast 只显示 1 行分类；完整错误进诊断日志/图床日志。
fn upload_error_summary(err: &str, lang: padada_core::Lang) -> String {
    use padada_core::i18n::tr;
    let msg = if err.contains("鉴权失败") {
        tr(lang, "鉴权失败，请检查密钥", "authentication failed; check your credentials")
    } else if err.contains("请求限流") {
        tr(lang, "请求过于频繁，请稍后再试", "too many requests; try again later")
    } else if err.contains("超时") {
        tr(lang, "上传超时，请检查网络", "upload timed out; check your network")
    } else if err.contains("网络错误") {
        tr(lang, "网络无法连接，请检查地址/网络", "cannot connect; check the endpoint and network")
    } else if err.contains("请求内容无效") {
        tr(lang, "请求参数无效，请检查图床配置", "invalid request; check the image host settings")
    } else if err.contains("服务端错误") {
        tr(lang, "图床服务暂时不可用，请稍后重试", "image host unavailable; try later")
    } else {
        tr(lang, "上传失败，请稍后重试", "upload failed; try again later")
    };
    let sep = if lang == padada_core::Lang::Zh { "：" } else { ": " };
    format!("{}{sep}{msg}", tr(lang, "上传失败", "Upload failed"))
}

#[cfg(test)]
mod upload_error_tests {
    use super::upload_error_summary;
    use padada_core::Lang;

    #[test]
    fn upload_failure_toast_is_short_and_classified() {
        assert_eq!(
            upload_error_summary("网络错误：http://x Connection refused", Lang::Zh),
            "上传失败：网络无法连接，请检查地址/网络"
        );
        assert_eq!(
            upload_error_summary("鉴权失败（HTTP 403）：denied", Lang::Zh),
            "上传失败：鉴权失败，请检查密钥"
        );
        assert_eq!(
            upload_error_summary("服务端错误（HTTP 503）", Lang::En),
            "Upload failed: image host unavailable; try later"
        );
    }
}
