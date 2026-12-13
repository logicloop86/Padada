//! 长图预览：P 打开/关闭、缩放平移与窗口层级恢复。

use padada_ui::tex;

use std::time::{Duration, Instant};

use egui::{pos2, Ui};

use crate::app::mode::ScrollShotPhase;
use crate::app::App;

impl App {
    /// P：把滚动面板临时放大成长图预览（再按 P / Esc 返回）。
    pub(super) fn toggle_scroll_preview(&mut self, ctx: &egui::Context) {
        if self.scroll_preview_open {
            self.close_scroll_preview(ctx);
            return;
        }
        self.scroll_preview_open = true;
        self.scroll_preview_zoom = 1.0;
        self.scroll_preview_offset = egui::Vec2::ZERO;
        self.scroll_preview_at = Instant::now() - Duration::from_secs(1);
        // 预览会把窗口挪到屏幕中央；期间不抓屏，恢复后必须重新判断 move_aside。
        if let Some(sc) = self.scroll.as_mut() {
            sc.shot_phase = ScrollShotPhase::Idle;
        }
        let b = self.screen_bounds;
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ))
        ;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(900.0, 700.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(
            b.x + (b.w - 900.0) * 0.5,
            b.y + (b.h - 700.0) * 0.5,
        )));
        ctx.request_repaint();
    }


    pub(super) fn close_scroll_preview(&mut self, ctx: &egui::Context) {
        self.scroll_preview_open = false;
        self.scroll_preview_tex = None;
        if let Some(sc) = self.scroll.as_mut() {
            // 预览把窗口挪到过屏幕中央；回到状态窗后必须让下一次抓屏重新算 move_aside，
            // 不能沿用「已移开」的旧相位（否则会把状态窗直接拍进长图）。
            sc.shot_phase = ScrollShotPhase::Idle;
            let status_pos = sc.status_pos;
            // 预览把窗口层级改成了 Normal；关掉后要恢复状态窗原本的置顶，
            // 否则它会落到别的窗口后面，用户连「完成/取消」都点不到（实测）。
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                Self::SCROLL_STATUS_W,
                Self::SCROLL_STATUS_H,
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(status_pos));
        }
        ctx.request_repaint();
    }


    pub(super) fn show_scroll_preview(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        if self.scroll_preview_at.elapsed() >= Duration::from_millis(600) {
            if let Some(sc) = self.scroll.as_ref() {
                let (w, h) = (
                    sc.stitcher.image().width().max(1) as f32,
                    sc.stitcher.image().height().max(1) as f32,
                );
                let scale = (1400.0 / w).min(1600.0 / h).min(1.0);
                let tw = (w * scale).round().max(1.0) as u32;
                let th = (h * scale).round().max(1.0) as u32;
                let img = image::imageops::resize(
                    sc.stitcher.image(),
                    tw,
                    th,
                    image::imageops::FilterType::Triangle,
                );
                self.scroll_preview_tex = Some(tex::upload(ctx, "scroll-preview", &img));
                self.scroll_preview_at = Instant::now();
            }
        }
        let full = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(full, 0, padada_ui::theme::toolbar_bg());
        if let Some(t) = &self.scroll_preview_tex {
            let ts = t.size_vec2();
            let fit = (full.width() / ts.x).min(full.height() / ts.y).min(1.0);
            let zoom = self.scroll_preview_zoom.clamp(0.5, 8.0);
            let draw = ts * fit * zoom;
            let rect =
                egui::Rect::from_center_size(full.center() + self.scroll_preview_offset, draw);
            painter.image(
                t.id(),
                rect,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        let resp = ui.interact(
            full,
            egui::Id::unique("scroll-preview"),
            egui::Sense::drag(),
        );
        if resp.dragged() {
            self.scroll_preview_offset += resp.drag_delta();
        }
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            self.scroll_preview_zoom =
                (self.scroll_preview_zoom * (1.0 + wheel * 0.0015)).clamp(0.5, 8.0);
        }
        padada_ui::widgets::text_ink_centered(
            painter,
            egui::Rect::from_min_size(
                pos2(full.left(), full.bottom() - 28.0),
                egui::vec2(full.width(), 22.0),
            ),
            "滚轮缩放 · 拖动平移 · P/Esc 返回",
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
            full.width() - 20.0,
        );
        ctx.request_repaint_after(Duration::from_millis(60));
    }


}
