//! 长截图：状态窗、主循环、预览与收尾（抓屏一帧在 `step`）。

mod preview;
mod step;

use std::time::{Duration, Instant};

use egui::{pos2, Key, Ui};

use crate::app::mode::{ScrollCapture, ScrollShotPhase};
use crate::app::{App, Mode};

impl App {
    const SCROLL_STATUS_W: f32 = 320.0;
    const SCROLL_STATUS_H: f32 = 116.0;

    #[allow(dead_code)] // 滚动截图改版期间保留，入口暂时关闭。
    pub(crate) fn begin_scroll_capture(&mut self, ctx: &egui::Context) {
        let (Some(doc), Some(sel)) = (self.doc.as_ref(), self.selection) else {
            self.toast("请先框选一个区域");
            return;
        };
        let initial = padada_core::export::render(doc);
        if initial.width() < 2 || initial.height() < 2 {
            self.toast("选区太小");
            return;
        }
        self.debug_log(&format!(
            "scroll start {}x{}",
            initial.width(),
            initial.height()
        ));
        let bounds = self.screen_bounds;
        let scale = self.screen_scale.max(0.0001);
        // 状态窗原来贴着屏幕底边（bounds 含任务栏），按钮会被任务栏盖住点不到；
        // 抬到任务栏上方，并且尽量放在选区之外，避免每帧抓屏都要把它挪走。
        let sel_screen = egui::Rect::from_min_max(
            pos2(bounds.x + sel.x / scale, bounds.y + sel.y / scale),
            pos2(
                bounds.x + (sel.x + sel.w) / scale,
                bounds.y + (sel.y + sel.h) / scale,
            ),
        );
        let panel = |x: f32, y: f32| {
            egui::Rect::from_min_size(
                pos2(x, y),
                egui::vec2(Self::SCROLL_STATUS_W, Self::SCROLL_STATUS_H),
            )
        };
        let bottom_right = pos2(
            bounds.x + bounds.w - Self::SCROLL_STATUS_W - 16.0,
            bounds.y + bounds.h - Self::SCROLL_STATUS_H - 64.0,
        );
        let top_right = pos2(
            bounds.x + bounds.w - Self::SCROLL_STATUS_W - 16.0,
            bounds.y + 16.0,
        );
        let top_left = pos2(bounds.x + 16.0, bounds.y + 16.0);
        let bottom_left = pos2(
            bounds.x + 16.0,
            bounds.y + bounds.h - Self::SCROLL_STATUS_H - 64.0,
        );
        let status_pos = [bottom_right, top_right, top_left, bottom_left]
            .into_iter()
            .find(|p| !panel(p.x, p.y).intersects(sel_screen))
            .unwrap_or(bottom_right);
        let scroll_pt = pos2(
            bounds.x + (sel.x + sel.w * 0.5) / scale,
            bounds.y + (sel.y + sel.h * 0.5) / scale,
        );
        self.scroll = Some(ScrollCapture {
            stitcher: padada_core::stitch::Stitcher::new(initial),
            selection: sel,
            bounds,
            scale,
            status_pos,
            frames: 0,
            misses: 0,
            stalls: 0,
            last_shot: Instant::now() - Duration::from_secs(1),
            hint: None,
            // 手动模式直接开始：面板按钮在缩小的窗口里可能收不到点击，
            // 但 Enter 完成 / Esc 取消 / 停滚自动完成都不依赖按钮。
            started: true,
            auto: false,
            scroll_pt,
            last_change: Instant::now(),
            shot_phase: ScrollShotPhase::Idle,
        });
        self.mode = Mode::Scroll;
        self.show_scroll_status(ctx);
    }

    #[allow(dead_code)]

    fn show_scroll_status(&self, ctx: &egui::Context) {
        let Some(sc) = self.scroll.as_ref() else {
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            Self::SCROLL_STATUS_W,
            Self::SCROLL_STATUS_H,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(sc.status_pos));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }


    pub(crate) fn view_scroll(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.scroll_preview_open {
                self.close_scroll_preview(&ctx);
            } else {
                self.finish_scroll(&ctx, false);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.toggle_scroll_preview(&ctx);
            // 关预览的那一帧先把窗口挪回 status_pos，等它落地；否则同一帧会带着
            // 「已移开」的旧相位直接抓屏，把状态窗/900×700 预览窗烧进长图。
            ctx.request_repaint();
            return;
        }
        // 预览打开时暂停抓帧，让用户安静看长图；P/Esc 返回后继续。
        if self.scroll_preview_open {
            self.show_scroll_preview(&ctx, ui);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            self.finish_scroll(&ctx, true);
            return;
        }
        let Some(sc) = self.scroll.as_ref() else {
            self.mode = Mode::Edit;
            return;
        };
        let frames = sc.frames;
        let height = sc.stitcher.height();
        let hint = sc.hint.clone();
        let auto = sc.auto;
        let started = sc.started;
        // 手动抓得更勤：每 200ms 一帧，鼠标滚轮的步长小一点，重叠更容易命中，
        // 长图里就不容易缺一段。自动模式要等页面滚完，保留 450ms。
        let interval = if sc.auto { 450 } else { 200 };
        // 分段抓屏的等待阶段也要进来推进（按 resume_at 等待，不按抓屏间隔）。
        let waiting = !matches!(sc.shot_phase, ScrollShotPhase::Idle);
        let due = waiting || sc.last_shot.elapsed() >= Duration::from_millis(interval);
        let action = {
            let view = padada_ui::scroll::ScrollView {
                frames,
                height,
                lang: self.settings.lang,
                hint: hint.as_deref(),
                auto,
                started,
            };
            padada_ui::scroll::show(ui, &view)
        };
        match action {
            Some(padada_ui::scroll::ScrollAction::Done) => {
                self.finish_scroll(&ctx, true);
                return;
            }
            Some(padada_ui::scroll::ScrollAction::Cancel) => {
                self.finish_scroll(&ctx, false);
                return;
            }
            Some(padada_ui::scroll::ScrollAction::ToggleAuto) => {
                if let Some(sc) = self.scroll.as_mut() {
                    sc.auto = !sc.auto;
                    sc.stalls = 0;
                    sc.hint = None;
                    if !sc.auto {
                        padada_platform::restore_pointer();
                    }
                }
            }
            Some(padada_ui::scroll::ScrollAction::StartAuto) => {
                if let Some(sc) = self.scroll.as_mut() {
                    sc.started = true;
                    sc.auto = true;
                    sc.stalls = 0;
                    sc.last_shot = Instant::now() - Duration::from_secs(1);
                }
            }
            Some(padada_ui::scroll::ScrollAction::StartManual) => {
                padada_platform::restore_pointer();
                if let Some(sc) = self.scroll.as_mut() {
                    sc.started = true;
                    sc.auto = false;
                    sc.stalls = 0;
                    sc.last_shot = Instant::now() - Duration::from_secs(1);
                    sc.hint = None;
                }
            }
            None => {}
        }
        if started && due {
            self.capture_scroll_step(&ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn finish_scroll(&mut self, ctx: &egui::Context, keep: bool) {
        let Some(sc) = self.scroll.take() else {
            return;
        };
        self.scroll_preview_open = false;
        self.scroll_preview_tex = None;
        padada_platform::restore_pointer();
        self.fill_screen(ctx, sc.bounds);
        if keep && sc.frames > 0 {
            let dedup = sc.stitcher.dedup_active();
            let bands = sc.stitcher.bands();
            let img = sc.stitcher.into_finished();
            self.open_image_doc(ctx, img);
            if dedup {
                self.toast(format!(
                    "已拼接 {} 帧 · 已去除固定页头 {}px / 页脚 {}px",
                    sc.frames, bands.header, bands.footer
                ));
            } else {
                self.toast(format!("已拼接 {} 帧", sc.frames));
            }
        } else {
            self.mode = Mode::Edit;
            if keep {
                self.toast("没有检测到滚动");
            } else {
                self.toast("已取消滚动截图");
            }
        }
    }


}
