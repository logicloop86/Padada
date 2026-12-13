//! 轻提示（toast）与「延时自动收起」的唯一实现。

use std::time::{Duration, Instant};

use super::App;

/// 0 info / 1 success / 2 warning / 3 error；返回级别与展示时长。
fn toast_level(msg: &str) -> (u8, u64) {
    let lower = msg.to_lowercase();
    let error = [
        "失败", "错误", "异常", "不支持", "无法", "拒绝", "未授权",
        "could not", "failed", "error", "unavailable", "unable", "denied",
    ];
    let warning = ["请先", "没有", "不可", "注意", "please", "no ", "nothing"];
    let level = if error.iter().any(|k| lower.contains(k)) {
        3
    } else if lower.contains("后台运行") {
        0
    } else if warning.iter().any(|k| lower.contains(k)) {
        2
    } else if msg.starts_with('已')
        || lower.contains("成功")
        || lower.starts_with("copied")
        || lower.starts_with("saved")
        || lower.starts_with("done")
    {
        1
    } else {
        0
    };
    // 错误/警告/首次托盘引导读得慢，给 3.2s；其余 1.8s。
    let ms = if level >= 2 || lower.contains("后台运行") || lower.contains("background") {
        3200
    } else {
        1800
    };
    (level, ms)
}

impl App {
    /// 弹一条提示。错误、保存、抓屏失败都走这里，不受「复制成功后显示提示」影响。
    pub(crate) fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        let (level, ms) = toast_level(&msg);
        // 全局 Toast 视口：设置/框选/隐藏态也能看到，不依赖当前由谁画 UI。
        self.toast_view_text = Some(msg.clone());
        self.toast_view_level = level;
        self.toast_view_until = Some(Instant::now() + Duration::from_millis(ms));
        self.toast = Some((msg, Instant::now() + Duration::from_millis(ms)));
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
        // 按真实字形宽度测量（CJK 每字约 13px，不能用 chars*8 估）。
        let font = egui::FontId::proportional(13.0);
        let text_w = ctx.fonts_mut(|f| {
            f.layout(text.clone(), font.clone(), egui::Color32::WHITE, f32::INFINITY)
                .size()
                .x
        });
        let w = (text_w + 60.0).clamp(200.0, 420.0);
        let max_text_w = w - 60.0;
        let job = |body: &str| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = max_text_w;
            job.append(
                body,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: egui::Color32::WHITE,
                    line_height: Some(20.0),
                    ..Default::default()
                },
            );
            job
        };
        let mut body = text.clone();
        let mut galley = ctx.fonts_mut(|f| f.layout_job(job(&body)));
        if galley.rows.len() > 3 {
            let keep = (body.chars().count() * 3 / galley.rows.len()).saturating_sub(1);
            body = body.chars().take(keep).collect::<String>() + "…";
            galley = ctx.fonts_mut(|f| f.layout_job(job(&body)));
        }
        let lines = galley.rows.len().clamp(1, 3);
        let h = 24.0 + 20.0 * lines as f32;
        let job_for_paint = job(&body);
        let level = self.toast_view_level;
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
                    painter.rect_filled(rect, egui::CornerRadius::from(10), egui::Color32::from_rgb(28, 31, 38));
                    painter.rect_stroke(
                        rect,
                        egui::CornerRadius::from(10),
                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(38)),
                        egui::StrokeKind::Inside,
                    );
                    // 14pt 语义图标：成功绿勾 / 信息蓝 i / 警告琥珀 ! / 错误红 ×。
                    let ic = egui::Rect::from_center_size(
                        egui::pos2(rect.min.x + 24.0, rect.center().y),
                        egui::vec2(16.0, 16.0),
                    );
                    let color = match level {
                        1 => egui::Color32::from_rgb(34, 197, 94),
                        2 => egui::Color32::from_rgb(245, 158, 11),
                        3 => egui::Color32::from_rgb(239, 68, 68),
                        _ => egui::Color32::from_rgb(59, 130, 246),
                    };
                    let st = egui::Stroke::new(1.6, color);
                    match level {
                        1 => {
                            painter.line_segment([egui::pos2(ic.left(), ic.center().y), egui::pos2(ic.center().x - 1.0, ic.bottom())], st);
                            painter.line_segment([egui::pos2(ic.center().x - 1.0, ic.bottom()), egui::pos2(ic.right(), ic.top())], st);
                        }
                        2 => {
                            painter.add(egui::Shape::convex_polygon(
                                vec![egui::pos2(ic.center().x, ic.top()), egui::pos2(ic.right(), ic.bottom()), egui::pos2(ic.left(), ic.bottom())],
                                egui::Color32::TRANSPARENT,
                                st,
                            ));
                            painter.line_segment([egui::pos2(ic.center().x, ic.top() + 4.0), egui::pos2(ic.center().x, ic.center().y)], st);
                            painter.circle_filled(egui::pos2(ic.center().x, ic.bottom() - 2.0), 1.0, color);
                        }
                        3 => {
                            painter.line_segment([ic.left_top(), ic.right_bottom()], st);
                            painter.line_segment([ic.right_top(), ic.left_bottom()], st);
                        }
                        _ => {
                            painter.circle_stroke(ic.center(), 6.0, st);
                            painter.line_segment([egui::pos2(ic.center().x, ic.top() + 4.0), egui::pos2(ic.center().x, ic.center().y)], st);
                            painter.circle_filled(egui::pos2(ic.center().x, ic.bottom() - 2.0), 1.0, color);
                        }
                    }
                    let galley = painter.layout_job(job_for_paint.clone());
                    painter.galley(
                        egui::pos2(rect.min.x + 44.0, rect.center().y - galley.size().y / 2.0),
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

#[cfg(test)]
mod tests {
    use super::toast_level;

    #[test]
    fn toast_levels_cover_zh_and_en() {
        assert_eq!(toast_level("Could not save recording: disk full").0, 3);
        assert_eq!(
            toast_level("History panel could not be registered (already in use)").0,
            3
        );
        assert_eq!(toast_level("保存录制失败：x").0, 3);
        assert_eq!(toast_level("Copied").0, 1);
        assert_eq!(toast_level("Saved").0, 1);
        assert_eq!(toast_level("已复制到剪贴板").0, 1);
        assert_eq!(toast_level("Please select an area").0, 2);
        assert_eq!(toast_level("Padada is running in the background").1, 3200);
        assert_eq!(toast_level("Hello").1, 1800);
    }
}
