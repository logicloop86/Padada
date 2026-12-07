//! 输出用例：预览重建、复制、保存、写历史。所有产物渲染都走 `capcap_core::export`。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use capcap_core::export;
use capcap_platform::{clipboard, storage};
use capcap_ui::tex;
use egui::Context;

use super::App;

/// 预览纹理的最大宽度：超过就等比缩小，避免每次标注都把 4K 大图推给 GPU。
const PREVIEW_MAX_W: u32 = 2200;

impl App {
    /// 标注变更后重建预览纹理。
    pub(crate) fn rebuild_preview(&mut self, ctx: &Context) {
        let Some(doc) = &self.doc else { return };
        let img = export::render(doc);
        let fitted = tex::fit_width(&img, PREVIEW_MAX_W);
        self.preview_tex = Some(tex::upload(ctx, "preview", fitted.as_ref()));
        self.preview_dirty = false;
    }

    /// 复制到剪贴板，并写入历史。
    pub(crate) fn copy_current(&mut self, ctx: &Context) {
        let Some(img) = self.doc.as_ref().map(export::render) else {
            return;
        };
        if let Err(e) = clipboard::copy_image(&img) {
            self.toast(format!("复制失败：{e}"));
            return;
        }
        self.push_history(&img);
        self.toast_copied("已复制到剪贴板");
        self.schedule_close(650);
        ctx.request_repaint();
    }

    /// 保存为 PNG：按设置决定询问路径还是直存统一目录。
    pub(crate) fn save_current(&mut self, ctx: &Context) {
        let Some(img) = self.doc.as_ref().map(export::render) else {
            return;
        };
        let dir = self
            .settings
            .save_dir
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(storage::default_save_dir);
        let _ = std::fs::create_dir_all(&dir);

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let default_name = format!("{}_{stamp}.png", capcap_core::brand::NAME);

        let path = if self.settings.ask_save_path {
            rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name(&default_name)
                .add_filter("PNG", &["png"])
                .save_file()
        } else {
            Some(dir.join(&default_name))
        };
        let Some(path) = path else { return };

        match img.save_with_format(&path, image::ImageFormat::Png) {
            Ok(_) => {
                self.push_history(&img);
                self.toast(format!("已保存：{}", path.display()));
            }
            Err(e) => self.toast(format!("保存失败：{e}")),
        }
        ctx.request_repaint();
    }

    /// 写入历史（受开关与上限约束）。
    pub(crate) fn push_history(&mut self, img: &image::RgbaImage) {
        if !self.settings.history_enabled {
            return;
        }
        if let Ok(entry) = storage::push_history(img, self.settings.history_limit) {
            self.history.insert(0, entry);
        }
    }
}
