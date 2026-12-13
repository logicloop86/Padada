//! 抓屏一帧：状态窗避让、重叠匹配拼接、自动滚动与停止判定。

use egui::pos2;
use std::time::{Duration, Instant};

use crate::app::mode::ScrollShotPhase;
use crate::app::App;

use super::super::crop_frame;

impl App {
    pub(super) fn capture_scroll_step(&mut self, ctx: &egui::Context) {
        let Some(mut sc) = self.scroll.take() else {
            return;
        };
        let now = Instant::now();
        let mut already_moved = false;
        match sc.shot_phase {
            ScrollShotPhase::MovedAway { resume_at } => {
                if now < resume_at {
                    self.scroll = Some(sc);
                    ctx.request_repaint_after(resume_at.saturating_duration_since(now));
                    return;
                }
                // 只信相位不够：预览/其它视口命令可能已经把窗口挪回来了。
                // 用外壳读根窗口的真实位置；确实在屏幕外才继续这次抓屏，
                // 否则回 Idle，重新走移开流程。
                if padada_shell::root_is_offscreen() {
                    // 状态窗已经移出屏幕，继续这一次抓屏（不重新计抓屏间隔）。
                    already_moved = true;
                } else {
                    sc.shot_phase = ScrollShotPhase::Idle;
                }
            }
            ScrollShotPhase::Restored { resume_at } => {
                if now < resume_at {
                    self.scroll = Some(sc);
                    ctx.request_repaint_after(resume_at.saturating_duration_since(now));
                    return;
                }
                sc.shot_phase = ScrollShotPhase::Idle;
            }
            ScrollShotPhase::Idle => {}
        }
        // 抓屏间隔只在「开始新的一次抓屏」时重置；等待阶段不计时，
        // 否则每一帧都会把 auto 的 450ms / 手动的 200ms 往后推。
        if !already_moved {
            let interval = if sc.auto {
                Duration::from_millis(450)
            } else {
                Duration::from_millis(200)
            };
            let elapsed = sc.last_shot.elapsed();
            if elapsed < interval {
                self.scroll = Some(sc);
                ctx.request_repaint_after(interval - elapsed);
                return;
            }
            sc.last_shot = now;
        }
        let status = egui::Rect::from_min_size(
            sc.status_pos,
            egui::vec2(Self::SCROLL_STATUS_W, Self::SCROLL_STATUS_H),
        );
        let sel_screen = egui::Rect::from_min_max(
            pos2(
                sc.bounds.x + sc.selection.x / sc.scale,
                sc.bounds.y + sc.selection.y / sc.scale,
            ),
            pos2(
                sc.bounds.x + (sc.selection.x + sc.selection.w) / sc.scale,
                sc.bounds.y + (sc.selection.y + sc.selection.h) / sc.scale,
            ),
        );
        let move_aside = status.intersects(sel_screen);
        if move_aside && !already_moved {
            // 状态窗压住选区：先移开，这一帧不抓。下一帧（90ms 后）再拍，
            // 期间 UI 线程照常处理事件，不再 sleep（铁律六·32）。
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(-4000.0, -4000.0)));
            sc.shot_phase = ScrollShotPhase::MovedAway {
                resume_at: now + Duration::from_millis(90),
            };
            self.scroll = Some(sc);
            ctx.request_repaint_after(Duration::from_millis(90));
            return;
        }
        let shot = padada_platform::capture_screen(sc.bounds);
        if already_moved {
            // 抓完立刻把状态窗移回，给 30ms 让合成器落地再开始下一轮。
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(sc.status_pos));
            sc.shot_phase = ScrollShotPhase::Restored {
                resume_at: Instant::now() + Duration::from_millis(30),
            };
        }
        match shot {
            Ok(snapshot) => {
                if let Some(frame) = crop_frame(&snapshot.image, sc.selection) {
                    match padada_core::stitch::step(&sc.prev, &frame) {
                        padada_core::stitch::Step::Appended(added) => {
                            let w = sc.stitched.width();
                            let h0 = sc.prev.height();
                            let next_h = sc.stitched.height().saturating_add(added);
                            if next_h > 20_000 || added == 0 || added > h0 {
                                sc.hint = Some("已达到最大高度，点击完成".into());
                            } else {
                                // step 只告诉我们 overlap；真正接上去的是 next 末尾 added 行，
                                // 这样长图才会一帧一帧往上长，而不是每次都被两张帧的临时图覆盖。
                                let strip = image::imageops::crop_imm(
                                    &frame,
                                    0,
                                    h0 - added,
                                    w,
                                    added,
                                )
                                .to_image();
                                let mut out =
                                    image::RgbaImage::new(w, sc.stitched.height() + added);
                                image::imageops::overlay(&mut out, &sc.stitched, 0, 0);
                                image::imageops::overlay(
                                    &mut out,
                                    &strip,
                                    0,
                                    sc.stitched.height() as i64,
                                );
                                sc.stitched = out;
                                sc.prev = frame;
                                sc.frames += 1;
                                sc.misses = 0;
                                sc.stalls = 0;
                                sc.last_change = Instant::now();
                                sc.hint = None;
                            }
                        }
                        padada_core::stitch::Step::Unchanged => {
                            sc.misses = 0;
                            sc.stalls += 1;
                            sc.hint = Some(if sc.auto {
                                "自动滚动中…".into()
                            } else {
                                "请滚动页面；停止约 3 秒后自动完成".into()
                            });
                        }
                        padada_core::stitch::Step::NoOverlap => {
                            // 滚太快没对上重叠：整帧接上去，宁可重复一屏也不丢内容。
                            let w = sc.stitched.width();
                            let h0 = frame.height();
                            let mut out =
                                image::RgbaImage::new(w, sc.stitched.height() + h0);
                            image::imageops::overlay(&mut out, &sc.stitched, 0, 0);
                            image::imageops::overlay(
                                &mut out,
                                &frame,
                                0,
                                sc.stitched.height() as i64,
                            );
                            sc.stitched = out;
                            sc.prev = frame;
                            sc.frames += 1;
                            sc.misses = 0;
                            sc.stalls = 0;
                            sc.last_change = Instant::now();
                            sc.hint = Some("重叠不足，已整帧接上".into());
                        }
                    }
                } else {
                    sc.misses += 1;
                    sc.hint = Some("选区超出屏幕".into());
                }
            }
            Err(e) => {
                sc.misses += 1;
                sc.hint = Some(format!("抓屏失败：{e}"));
            }
        }
        // 手动模式只在用户明确结束（Enter / Esc / 面板按钮）时收尾，
        // 不再因为“停了几秒”自动暂停——用户可能只是在看页面。
        // 连续抓屏失败 40 次才放弃，避免设备异常时无限空转。
        let stop = (sc.auto && sc.stalls >= 3)
            || sc.misses >= 40
            || sc.stitched.height() > 20_000;
        // 抓完这一帧再把页面往前滚，下一次 tick（450ms 后）抓滚过的内容。
        if sc.auto && !stop {
            let x = sc.scroll_pt.x * sc.scale;
            let y = sc.scroll_pt.y * sc.scale;
            if let Err(e) = padada_platform::scroll_wheel_at(x, y, 3) {
                sc.auto = false;
                sc.hint = Some(format!("自动滚动不可用，请手动滚动：{e}"));
            }
        }
        self.scroll = Some(sc);
        if stop {
            self.finish_scroll(ctx, true);
        } else {
            ctx.request_repaint();
        }
    }


}
