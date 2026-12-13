//! 图床上传：发起、选择图床、轮询结果与日志。

use std::time::Duration;
use crate::app::{App, BatchUploadEvent};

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
                    // 上传成功的历史条目一落盘就带上链接，避免主线程按到达顺序
                    // 猜测「哪个新条目对应这次上传」。
                    let entry = match &out {
                        Ok(url) => padada_platform::storage::set_history_link(
                            &entry.id,
                            Some(url.clone()),
                        )
                        .unwrap_or(entry),
                        Err(_) => entry,
                    };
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

    pub(crate) fn active_upload_provider(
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
                let link = padada_core::imagehost::format_link(
                    &url,
                    self.settings.imagehost.markdown_link,
                );
                if let Err(e) = padada_platform::clipboard::copy_text(&link) {
                    self.toast(format!("上传成功，但复制失败：{e}"));
                } else {
                    self.toast_copied("已上传并复制链接");
                }
                // 编辑器里打开的是历史条目：把链接写回去，链接管理页立刻可见。
                if let Some(id) = self.current_history.clone() {
                    self.set_history_link(&id, url.clone());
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


    pub(crate) fn log_upload(&mut self, provider: &str, msg: String) {
        if provider.is_empty() {
            return;
        }
        let now = padada_platform::local_now();
        let hms = format!("{:02}:{:02}:{:02}", now.hour, now.minute, now.second);
        let line = format!("{} {msg}", padada_core::imagehost::log_stamp_of(&hms));
        self.settings.imagehost.push_log(provider, line);
        self.persist_settings();
    }

    /// 把上传成功后的链接写回历史条目（内存 + index.json）。
    ///
    /// 只改 `link` 字段：图片、缩略图和其它历史字段都不动。
    pub(crate) fn set_history_link(&mut self, id: &str, url: String) {
        if let Some(entry) = self.history.iter_mut().find(|e| e.id == id) {
            entry.link = Some(url.clone());
        }
        padada_platform::storage::set_history_link(id, Some(url));
    }

    /// 删除链接记录；本地历史与图片保留。
    pub(crate) fn remove_history_link(&mut self, id: &str) {
        if let Some(entry) = self.history.iter_mut().find(|e| e.id == id) {
            entry.link = None;
        }
        padada_platform::storage::set_history_link(id, None);
    }

    /// 历史页「上传所选」：把当前筛选结果里选中的条目建成队列。
    pub(crate) fn start_selected_batch_upload(&mut self, ctx: &egui::Context) {
        if self.upload_queue_busy
            || self
                .upload_queue
                .as_ref()
                .is_some_and(|q| !q.finished())
        {
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "已有上传任务进行中，请稍候",
                "another upload is running; wait for it to finish",
            ));
            return;
        }
        let visible: std::collections::BTreeSet<String> =
            self.filtered_history_ids().into_iter().collect();
        let ids: Vec<String> = self
            .history_selected
            .iter()
            .filter(|id| visible.contains(*id))
            .cloned()
            .collect();
        if ids.is_empty() {
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "先选中要上传的历史",
                "select history entries to upload first",
            ));
            return;
        }
        let Some((provider, _values)) = self.active_upload_provider() else {
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "请先在设置 → 图床中启用并填好一家图床",
                "enable and fill in an image host in Settings first",
            ));
            return;
        };
        let lang = self.settings.lang;
        let mut items = Vec::new();
        for id in &ids {
            let Some(entry) = self.history.iter().find(|e| &e.id == id) else {
                continue;
            };
            let label = entry.time_label();
            if entry.kind != padada_core::history::HistoryKind::Screenshot
                || entry.image.is_empty()
            {
                items.push(padada_core::upload_queue::QueueItem::skipped(
                    entry.id.clone(),
                    label,
                    padada_core::i18n::tr(
                        lang,
                        "仅图片历史可上传",
                        "only image history can be uploaded",
                    ),
                ));
            } else {
                items.push(padada_core::upload_queue::QueueItem::new(
                    entry.id.clone(),
                    label,
                ));
            }
        }
        let total = items.len();
        self.upload_queue = Some(padada_core::upload_queue::UploadQueue::new(items));
        self.upload_queue_provider = Some(provider.id().to_owned());
        self.upload_queue_busy = false;
        self.upload_queue_notified = false;
        self.toast(format!(
            "{} {} {}",
            total,
            padada_core::i18n::tr(lang, "项已加入上传队列", "queued"),
            padada_core::i18n::tr(lang, "· 失败项可逐项重试", "· retry failures individually")
        ));
        ctx.request_repaint();
    }

    /// 单项重试：只把失败项放回队列，下一次 `pump` 继续。
    pub(crate) fn retry_upload_item(&mut self, ctx: &egui::Context, index: usize) {
        if self.upload_queue_busy {
            return;
        }
        let Some(queue) = self.upload_queue.as_mut() else {
            return;
        };
        if queue.retry(index) {
            self.upload_queue_notified = false;
            ctx.request_repaint();
        }
    }

    /// 关闭队列。上传中不允许打断后台线程。
    pub(crate) fn clear_upload_queue(&mut self) {
        if self.upload_queue_busy {
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "上传中，完成后才能清空队列",
                "upload in progress; clear the queue after it finishes",
            ));
            return;
        }
        self.upload_queue = None;
        self.upload_queue_provider = None;
        self.upload_queue_notified = false;
    }

    /// 每条消息只推进一项：取出下一个 Queued -> 标 Uploading -> 启动后台线程。
    ///
    /// 单项一个线程，让「进度 / 失败重试」都以同一份队列状态为准；
    /// 顺序由队列保证，不并发占用图床的连接数。
    pub(crate) fn pump_upload_queue(&mut self, ctx: &egui::Context) {
        if self.upload_queue_busy {
            return;
        }
        let Some(index) = self
            .upload_queue
            .as_ref()
            .and_then(|q| q.next_queued())
        else {
            return;
        };
        let Some(id) = self
            .upload_queue
            .as_ref()
            .and_then(|q| q.items().get(index))
            .map(|i| i.id.clone())
        else {
            return;
        };
        let Some(entry) = self.history.iter().find(|e| e.id == id).cloned() else {
            if let Some(queue) = self.upload_queue.as_mut() {
                queue.fail(
                    index,
                    padada_core::i18n::tr(
                        self.settings.lang,
                        "历史条目已不存在",
                        "history entry no longer exists",
                    ),
                );
            }
            return;
        };
        let Some((provider, values)) = self.active_upload_provider() else {
            if let Some(queue) = self.upload_queue.as_mut() {
                queue.fail(
                    index,
                    padada_core::i18n::tr(
                        self.settings.lang,
                        "没有可用的图床配置",
                        "no usable image host configuration",
                    ),
                );
            }
            return;
        };
        let Some(queue) = self.upload_queue.as_mut() else {
            return;
        };
        if !queue.mark_uploading(index) {
            return;
        }
        self.upload_queue_busy = true;
        let provider_id = provider.id().to_owned();
        self.upload_queue_provider = Some(provider_id.clone());
        let compressed = matches!(
            self.settings.quality_upload,
            padada_core::settings::OutputQuality::Compressed
        );
        let jpeg_quality = self.settings.jpeg_quality;
        let png_compression = self.settings.png_compression;
        let file_name = if compressed {
            format!("{}.jpg", entry.id)
        } else {
            entry.image.clone()
        };
        let path = padada_platform::storage::image_path(&entry);
        let tx = self.upload_batch_tx.clone();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let img = image::open(&path)
                    .map_err(|e| format!("读取历史图片失败：{e}"))?
                    .to_rgba8();
                let (bytes, content_type) = if compressed {
                    (
                        padada_core::encode::jpeg_bytes(&img, jpeg_quality)
                            .map_err(|e| e.to_string())?,
                        "image/jpeg",
                    )
                } else {
                    (
                        padada_core::encode::png_bytes(&img, png_compression)
                            .map_err(|e| e.to_string())?,
                        "image/png",
                    )
                };
                let req = padada_platform::upload::UploadRequest {
                    provider: provider_id,
                    file_name,
                    content_type: content_type.to_owned(),
                    bytes,
                    values,
                };
                padada_platform::upload::upload_image(&req).map_err(|e| e.to_string())
            })();
            let _ = tx.send(BatchUploadEvent { index, result });
            wake.request_repaint();
        });
    }

    /// 每帧非阻塞收批量上传结果；成功时把链接写回对应历史条目。
    pub(crate) fn poll_upload_queue(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        while let Ok(event) = self.upload_batch_rx.try_recv() {
            events.push(event);
        }
        for event in events {
            self.upload_queue_busy = false;
            let provider = self.upload_queue_provider.clone().unwrap_or_default();
            let (id, accepted) = {
                let Some(queue) = self.upload_queue.as_mut() else {
                    continue;
                };
                let id = queue
                    .items()
                    .get(event.index)
                    .map(|i| i.id.clone())
                    .unwrap_or_default();
                let accepted = match &event.result {
                    Ok(url) => queue.succeed(event.index, url.clone()),
                    Err(e) => queue.fail(event.index, e.clone()),
                };
                (id, accepted)
            };
            if !accepted {
                continue;
            }
            match event.result {
                Ok(url) => {
                    if !id.is_empty() {
                        self.set_history_link(&id, url.clone());
                    }
                    self.log_upload(&provider, format!("上传成功: {url}"));
                }
                Err(e) => {
                    self.log_upload(&provider, format!("上传失败: {e}"));
                }
            }
        }
        if let Some(queue) = self.upload_queue.as_ref() {
            if queue.finished() && !queue.is_empty() && !self.upload_queue_notified {
                self.upload_queue_notified = true;
                let (done, failed, skipped, total) = queue.counts();
                let lang = self.settings.lang;
                self.toast(format!(
                    "{} {done}/{total} · {} {failed} · {} {skipped}",
                    padada_core::i18n::tr(lang, "上传完成", "Upload finished"),
                    padada_core::i18n::tr(lang, "失败", "failed"),
                    padada_core::i18n::tr(lang, "跳过", "skipped"),
                ));
            }
        }
        if self.upload_queue_busy || self.upload_queue.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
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
