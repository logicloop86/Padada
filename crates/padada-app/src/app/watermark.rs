//! 店铺水印的运行时装配：图片水印预加载 + 导出叠加。
//!
//! 参数本身在 `padada_core::watermark`；这里只负责「什么时候读文件、什么时候叠」。
//! 图片文件只在路径变化/启动时读一次，导出线程直接拿 `Arc` 克隆。

use std::sync::Arc;

use image::RgbaImage;

use crate::app::App;

impl App {
    /// 重新加载图片水印。路径为空或读取失败时清空（不报错、不影响文字水印）。
    pub(crate) fn reload_watermark_image(&mut self) {
        self.watermark_tex = None;
        let path = self.settings.watermark.image_path.trim();
        if path.is_empty() {
            self.watermark_image = None;
            return;
        }
        self.watermark_image = image::open(path)
            .ok()
            .map(|img| Arc::new(img.into_rgba8()));
    }

    /// 导出线程用：拿走一份参数 + 图片引用，不碰 UI。
    pub(crate) fn watermark_export_parts(
        &self,
    ) -> (
        padada_core::watermark::WatermarkSettings,
        Option<Arc<RgbaImage>>,
    ) {
        (self.effective_watermark(), self.watermark_image.clone())
    }

    /// 把凭证水印合进用户水印参数（凭证模式默认开启，文字带时间戳）。
    ///
    /// 这是**派生值**，不改 `settings`：退出凭证模式后普通水印立即恢复。
    pub(crate) fn effective_watermark(&self) -> padada_core::watermark::WatermarkSettings {
        let mut wm = self.settings.watermark.clone();
        if self.credential_watermark {
            let now = padada_platform::local_now();
            wm.enabled = true;
            wm.text = format!(
                "仅用于客服核验 · {:04}-{:02}-{:02} {:02}:{:02}",
                now.year, now.month, now.day, now.hour, now.minute
            );
            wm.image_path.clear();
            wm.position = padada_core::watermark::WatermarkPosition::BottomRight;
            wm.opacity = 70;
            wm.margin = wm.margin.min(20);
            wm.font_size = wm.font_size.max(16.0);
        }
        wm
    }
}

/// 在导出/复制的最后一步叠水印。关掉开关时原样返回。
pub(crate) fn apply(
    img: RgbaImage,
    parts: &(
        padada_core::watermark::WatermarkSettings,
        Option<Arc<RgbaImage>>,
    ),
) -> RgbaImage {
    if !parts.0.enabled {
        return img;
    }
    padada_core::watermark::apply(&img, &parts.0, parts.1.as_deref())
}
