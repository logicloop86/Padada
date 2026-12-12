//! 轻提示（toast）与「延时自动收起」的唯一实现。

use std::time::{Duration, Instant};

use super::App;

const TOAST_MS: u64 = 1600;

impl App {
    /// 弹一条提示。错误、保存、抓屏失败都走这里，不受「复制成功后显示提示」影响。
    pub(crate) fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        // 全局 Toast 视口：设置/框选/隐藏态也能看到，不依赖当前由谁画 UI。
        self.toast_view_text = Some(msg.clone());
        self.toast_view_until = Some(Instant::now() + Duration::from_millis(TOAST_MS));
        self.toast = Some((msg, Instant::now() + Duration::from_millis(TOAST_MS)));
    }

    /// 复制进剪贴板成功后的提示。开关关掉时什么都不弹。
    pub(crate) fn toast_copied(&mut self, msg: impl Into<String>) {
        if self.settings.copy_toast {
            self.toast(msg);
        }
    }

    /// 每帧调用：到期的提示自动清除。
    pub(crate) fn expire_toast(&mut self) {
        if let Some((_, until)) = &self.toast {
            if *until <= Instant::now() {
                self.toast = None;
            }
        }
    }

    /// 复制成功后的独立小浮窗：编辑器已经立刻收起，提示不能跟着一起消失。
    ///
    /// 用 deferred viewport 单独开一个小窗口，到点后停止 show，外壳会回收它。
    pub(crate) fn show_toast_viewport(&mut self, ctx: &egui::Context) {
        let Some(until) = self.toast_view_until else {
            return;
        };
        let now = Instant::now();
        if now >= until {
            self.toast_view_until = None;
            self.toast_view_text = None;
            return;
        }
        let Some(text) = self.toast_view_text.clone() else {
            return;
        };
        let id = egui::ViewportId::from_hash_of("padada-copy-toast");
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
        let w = 340.0f32;
        let h = 56.0f32;
        // 主屏 bounds 含任务栏；再抬 96pt，避免提示压在任务栏上。
        let pos = egui::pos2(bounds.x + bounds.w - w - 24.0, bounds.y + bounds.h - h - 96.0);
        let builder = egui::ViewportBuilder::default()
            .with_title("padada-copy-toast")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false)
            .with_inner_size([w, h])
            .with_position(pos);
        ctx.show_viewport_deferred(id, builder, move |ctx, _class| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    let painter = ui.painter();
                    painter.rect_filled(
                        rect,
                        egui::CornerRadius::from(10),
                        egui::Color32::from_black_alpha(212),
                    );
                    let galley = painter.layout(
                        text.clone(),
                        egui::FontId::proportional(13.0),
                        egui::Color32::WHITE,
                        rect.width() - 24.0,
                    );
                    painter.galley(
                        rect.center() - galley.size() / 2.0,
                        galley,
                        egui::Color32::WHITE,
                    );
                });
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    /// 到点则该隐藏。
    pub(crate) fn close_due(&self) -> bool {
        self.hide_at.map(|at| Instant::now() >= at).unwrap_or(false)
    }
}
