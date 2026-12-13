//! 录屏控制条：无系统边框的置顶胶囊（呼吸红点 / 计时 / 暂停 / 停止 / 取消）。

use std::time::Duration;

use egui::{pos2, vec2, Rect, Sense, Stroke, Ui, ViewportCommand};
use padada_core::{i18n::tr, Lang};

use crate::theme;
use crate::widgets;

pub enum RecordingAction {
    Stop,
    Cancel,
    TogglePause,
}

pub struct RecordingView<'a> {
    pub elapsed: Option<Duration>,
    pub paused: bool,
    pub pause_supported: bool,
    pub system_audio: bool,
    pub mic: bool,
    pub lang: Lang,
    pub status: Option<&'a str>,
    /// GIF 录制时（帧数，估算原始内存字节）。
    pub gif: Option<(usize, u64)>,
}

/// 控制条计时：mm:ss（超过 59 分钟继续累加分钟）。
fn elapsed_label(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn title(lang: Lang) -> &'static str {
    tr(lang, "屏幕录制", "Screen recording")
}

pub fn show(ui: &mut Ui, view: &RecordingView<'_>) -> Option<RecordingAction> {
    let ctx = ui.ctx();
    let close = ctx.input(|input| input.viewport().close_requested());
    if close {
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        return Some(RecordingAction::Stop);
    }
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    painter.rect_filled(full, egui::CornerRadius::ZERO, theme::bg_window());
    let pill = full.shrink2(vec2(2.0, 2.0));
    painter.rect_filled(pill, crate::theme::cr(22), theme::bg_overlay_bar());
    painter.rect_stroke(
        pill,
        crate::theme::cr(22),
        Stroke::new(1.0, theme::border_popover()),
        egui::StrokeKind::Inside,
    );

    let Some(elapsed) = view.elapsed else {
        widgets::text_ink_centered(
            &painter,
            pill,
            view.status.unwrap_or("正在保存录制…"),
            theme::text_sub(),
            theme::text_primary(),
            pill.width(),
        );
        return None;
    };

    ctx.request_repaint_after(Duration::from_millis(100));
    // 呼吸红点：亮度按时间正弦波动，和“正在录制”状态同步。
    let t = ctx.input(|i| i.time) as f32;
    let breathe = 0.55 + 0.45 * (t * 4.0).sin();
    let dot = pos2(pill.min.x + 16.0, pill.center().y);
    painter.circle_filled(dot, 4.5, theme::danger_solid().gamma_multiply(breathe));

    let label = elapsed_label(elapsed);
    widgets::text_ink_left(
        &painter,
        Rect::from_min_max(pos2(pill.min.x + 28.0, pill.min.y), pos2(pill.min.x + 84.0, pill.max.y)),
        &label,
        theme::text_caption_mono(),
        theme::text_primary(),
        f32::INFINITY,
    );

    if let Some((frames, bytes)) = view.gif {
        widgets::text_ink_left(
            &painter,
            Rect::from_min_max(
                pos2(pill.min.x + 74.0, pill.min.y),
                pos2(pill.max.x - 210.0, pill.max.y),
            ),
            &if view.paused {
                format!("已暂停 · {frames}帧 · {:.1}M", bytes as f64 / 1048576.0)
            } else {
                format!("GIF {frames}帧 · {:.1}M", bytes as f64 / 1048576.0)
            },
            theme::text_micro(),
            theme::text_secondary(),
            f32::INFINITY,
        );
    }
    // 暂停时把音频徽标让给「已暂停」，避免重叠。
    if !view.paused {
        let mut x = pill.min.x + 88.0;
        for (on, text) in [
            (view.system_audio, tr(view.lang, "系统音", "System")),
            (view.mic, tr(view.lang, "麦克风", "Mic")),
        ] {
            if on {
                let b = Rect::from_min_size(pos2(x, pill.center().y - 9.0), vec2(34.0, 18.0));
                painter.rect_filled(b, crate::theme::cr(4), theme::success_bg());
                widgets::text_ink_centered(
                    &painter,
                    b,
                    text,
                    theme::text_micro(),
                    theme::success_fg(),
                    b.width(),
                );
            }
            x += 38.0;
        }
    }

    // 暂停/继续：后端支持时可用；不支持时置灰说明。
    let pause = Rect::from_center_size(pos2(pill.max.x - 92.0, pill.center().y), vec2(26.0, 26.0));
    let pause_resp = ui
        .interact(pause, ui.scope_id().with("rec-pause"), Sense::click())
        .on_hover_cursor(if view.pause_supported {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::NotAllowed
        })
        .on_hover_text(if view.pause_supported {
            if view.paused {
                tr(view.lang, "继续录制", "Resume recording")
            } else {
                tr(view.lang, "暂停录制", "Pause recording")
            }
        } else {
            tr(
                view.lang,
                "当前录制后端暂不支持暂停",
                "Pause is not supported by the recording backend yet",
            )
        });
    let (bg, fg) = if view.pause_supported {
        (theme::control_bg(), theme::text_primary())
    } else {
        (theme::control_disabled(), theme::text_disabled())
    };
    painter.circle_filled(pause.center(), 10.0, bg);
    if view.paused {
        painter.add(egui::Shape::convex_polygon(
            vec![
                pos2(pause.center().x - 2.5, pause.center().y - 4.5),
                pos2(pause.center().x + 4.5, pause.center().y),
                pos2(pause.center().x - 2.5, pause.center().y + 4.5),
            ],
            fg,
            Stroke::NONE,
        ));
    } else {
        for dx in [-3.0_f32, 1.5] {
            painter.rect_filled(
                Rect::from_center_size(pos2(pause.center().x + dx, pause.center().y), vec2(2.0, 8.0)),
                1,
                fg,
            );
        }
    }
    if view.paused && view.gif.is_none() {
        widgets::text_ink_left(
            &painter,
            Rect::from_min_max(pos2(pill.min.x + 150.0, pill.min.y), pos2(pill.max.x - 110.0, pill.max.y)),
            tr(view.lang, "已暂停", "Paused"),
            theme::text_micro(),
            theme::warning_fg(),
            f32::INFINITY,
        );
    }

    // 停止：红色圆钮 + 白色方块。
    let stop = Rect::from_center_size(pos2(pill.max.x - 58.0, pill.center().y), vec2(26.0, 26.0));
    let stop_resp = ui
        .interact(stop, ui.scope_id().with("rec-stop"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr(view.lang, "停止并保存", "Stop and save"));
    painter.circle_filled(stop.center(), 10.0, theme::danger_solid());
    painter.rect_filled(
        Rect::from_center_size(stop.center(), vec2(7.0, 7.0)),
        crate::theme::cr(2),
        theme::text_on_accent(),
    );

    // 取消：×（停止并删除本次录制）。
    let cancel = Rect::from_center_size(pos2(pill.max.x - 24.0, pill.center().y), vec2(24.0, 24.0));
    let cancel_resp = ui
        .interact(cancel, ui.scope_id().with("rec-cancel"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr(view.lang, "取消录制", "Cancel recording"));
    if cancel_resp.hovered() {
        painter.rect_filled(cancel, crate::theme::cr(5), theme::tile_hover());
    }
    let c = cancel.center();
    for s in [-4.0_f32, 4.0] {
        painter.line_segment(
            [pos2(c.x - 4.0, c.y + s), pos2(c.x + 4.0, c.y - s)],
            Stroke::new(1.3, theme::text_secondary()),
        );
    }

    if stop_resp.clicked() {
        Some(RecordingAction::Stop)
    } else if cancel_resp.clicked() {
        Some(RecordingAction::Cancel)
    } else if pause_resp.clicked() && view.pause_supported {
        Some(RecordingAction::TogglePause)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_label_is_monotonic_mm_ss() {
        assert_eq!(elapsed_label(Duration::from_secs(0)), "00:00");
        assert_eq!(elapsed_label(Duration::from_secs(65)), "01:05");
        assert_eq!(elapsed_label(Duration::from_secs(3_600)), "60:00");
    }
}
