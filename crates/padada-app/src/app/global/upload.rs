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
        let compressed = matches!(
            self.settings.quality_upload,
            padada_core::settings::OutputQuality::Compressed
        );
        let (bytes, content_type, ext) = if compressed {
            match padada_core::encode::jpeg_bytes(&img, padada_core::encode::JPEG_QUALITY) {
                Ok(bytes) => (bytes, "image/jpeg", "jpg"),
                Err(e) => {
                    self.toast(format!("编码 JPEG 失败：{e}"));
                    return;
                }
            }
        } else {
            let mut bytes = Vec::new();
            {
                let mut cursor = std::io::Cursor::new(&mut bytes);
                if image::DynamicImage::ImageRgba8(img.clone())
                    .write_to(&mut cursor, image::ImageFormat::Png)
                    .is_err()
                {
                    self.toast("编码 PNG 失败");
                    return;
                }
            }
            (bytes, "image/png", "png")
        };
        let dir = self
            .settings
            .save_dir
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(padada_platform::storage::default_save_dir);
        let file_name = format!("{}.{}", self.expanded_image_name(&dir, &img), ext);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let req = padada_platform::upload::UploadRequest {
                provider: provider_id,
                file_name,
                content_type: content_type.to_owned(),
                bytes,
                values,
            };
            let out = padada_platform::upload::upload_image(&req).map_err(|e| e.to_string());
            let _ = tx.send(out);
        });
        // 真正发起正常上传时才清掉测试标记；测试仍在跑时上面的 early-return 不会误清。
        self.upload_is_test = false;
        self.upload_rx = Some(rx);
        self.upload_provider = Some(provider.id().to_owned());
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
                self.log_upload(&provider, format!("上传成功: {url}"));
            }
            Ok(Err(e)) => {
                self.upload_rx = None;
                let provider = self.upload_provider.take().unwrap_or_default();
                if self.upload_is_test {
                    self.upload_is_test = false;
                    self.log_upload(&provider, format!("测试上传失败: {e}"));
                    self.toast(format!("测试上传失败：{e}"));
                } else {
                    self.toast(format!("上传失败：{e}"));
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
