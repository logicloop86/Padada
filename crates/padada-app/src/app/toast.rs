//! 轻提示（toast）与「延时自动收起」的唯一实现。

use std::time::{Duration, Instant};

use super::App;

/// Toast 正文最大行数；超出时按真实排版二分截断并补省略号（见 `truncate_to_rows`）。
const TOAST_MAX_ROWS: usize = 3;
/// 每行行高（13pt，约 1.54x）。
const TOAST_LINE_H: f32 = 20.0;
/// 上下内边距之和：1 行 44 / 2 行 64 / 3 行 84。
const TOAST_V_PAD: f32 = 24.0;

/// 把一段文字截到至多 `max_rows` 行，超出部分用省略号收尾。
///
/// 旧实现只按 `chars * max_rows / total_rows` 截一次，遇到 CJK 折行、标点悬挂
/// 或省略号本身占位时仍会剩 4–5 行；而高度又被 `clamp(1, 3)` 锁死，最后两行
/// 直接被裁掉。这里用**真实排版行数**做二分查找，保证最终的 `galley` 一定
/// ≤ `max_rows`，高度可按 `galley.size().y` 精确给出。
fn truncate_to_rows(text: &str, max_rows: usize, rows_of: impl Fn(&str) -> usize) -> String {
    if rows_of(text) <= max_rows {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let make = |keep: usize| {
        let mut s: String = chars[..keep].iter().collect();
        s.push('…');
        s
    };
    // 行数随保留字数单调不减，可以二分找「最大仍 ≤ max_rows 的保留数」，
    // 避免逐字回退时对长文本做上百次排版。
    if chars.len() <= 1 || rows_of(&make(0)) > max_rows {
        return "…".to_owned();
    }
    let (mut lo, mut hi, mut best) = (0usize, chars.len() - 1, 0usize);
    while lo <= hi {
        let mid = (lo + hi) / 2;
        if rows_of(&make(mid)) <= max_rows {
            best = mid;
            lo = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }
    make(best)
}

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
            f.layout(text.clone(), font.clone(), padada_ui::theme::text_primary(), f32::INFINITY)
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
                    color: padada_ui::theme::text_primary(),
                    line_height: Some(TOAST_LINE_H),
                    ..Default::default()
                },
            );
            job
        };
        // 截断到 ≤3 行：`chars*3/rows` 单次估算在 CJK 折行时仍会剩 4–5 行，
        // 再被旧的高度 clamp 裁掉。这里以真实 galley.rows 为准（二分）。
        //
        // 结果按「文本 + 宽度」缓存到 ctx：viewport 每帧都会进来，不能每帧重排。
        let fit_key = egui::Id::unique(("padada-toast-fit", &text, max_text_w as i32));
        let cached = ctx.data(|d| d.get_temp::<String>(fit_key));
        let body = match cached {
            Some(b) => b,
            None => {
                let b = truncate_to_rows(&text, TOAST_MAX_ROWS, |s| {
                    ctx.fonts_mut(|f| f.layout_job(job(s)).rows.len())
                });
                ctx.data_mut(|d| d.insert_temp(fit_key, b.clone()));
                b
            }
        };
        let galley = ctx.fonts_mut(|f| f.layout_job(job(&body)));
        // 高度按**最终** galley 给：1 行 44 / 2 行 64 / 3 行 84，上下留白恒定 24。
        let h = TOAST_V_PAD + galley.size().y.max(TOAST_LINE_H);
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
            // ViewportBuilder 的尺寸/位置只在首次创建时生效；Toast 存活期间来了
            // 新文案（1 行→3 行）必须显式改视口，否则旧窗口把新 galley 裁边。
            let size_ok = ctx.input(|i| {
                i.viewport()
                    .inner_rect
                    .is_some_and(|r| (r.width() - w).abs() < 1.0 && (r.height() - h).abs() < 1.0)
            });
            if !size_ok {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
            }
            let pos_ok = ctx.input(|i| {
                i.viewport()
                    .outer_rect
                    .is_some_and(|r| (r.min.x - pos.x).abs() < 1.0 && (r.min.y - pos.y).abs() < 1.0)
            });
            if !pos_ok {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    let painter = ui.painter();
                    painter.rect_filled(
                        rect,
                        egui::CornerRadius::from(12),
                        padada_ui::theme::bg_popover(),
                    );
                    painter.rect_stroke(
                        rect,
                        egui::CornerRadius::from(12),
                        egui::Stroke::new(1.0, padada_ui::theme::border_popover()),
                        egui::StrokeKind::Inside,
                    );
                    // 文字块整体在胶囊里竖直居中；图标与**首行文字中线**对齐，
                    // 多行时不会浮在两行缝隙里（审计 P0-1 建议）。
                    let galley = painter.layout_job(job_for_paint.clone());
                    let text_top = rect.center().y - galley.size().y / 2.0;
                    let first_line_cy = text_top + TOAST_LINE_H / 2.0;
                    // 14pt 语义图标：成功绿勾 / 信息蓝 i / 警告琥珀 ! / 错误红 ×。
                    let ic = egui::Rect::from_center_size(
                        egui::pos2(rect.min.x + 24.0, first_line_cy),
                        egui::vec2(16.0, 16.0),
                    );
                    let color = match level {
                        1 => padada_ui::theme::success_fg(),
                        2 => padada_ui::theme::warning_fg(),
                        3 => padada_ui::theme::danger_fg(),
                        _ => padada_ui::theme::accent(),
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
                    painter.galley(
                        egui::pos2(rect.min.x + 44.0, text_top),
                        galley,
                        padada_ui::theme::text_primary(),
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
    use super::{toast_level, truncate_to_rows};

    /// 假排版：每 10 个字符算一行（含省略号），用于验证截断不变式。
    fn fake_rows(s: &str) -> usize {
        s.chars().count().div_ceil(10)
    }

    #[test]
    fn truncate_keeps_short_text_verbatim() {
        assert_eq!(truncate_to_rows("已复制", 3, fake_rows), "已复制");
        // 恰好 3 行（30 字）不截断。
        let three = "a".repeat(30);
        assert_eq!(truncate_to_rows(&three, 3, fake_rows), three);
    }

    #[test]
    fn truncate_never_exceeds_max_rows_and_ends_with_ellipsis() {
        for n in [31usize, 45, 120] {
            let long = "中".repeat(n);
            let out = truncate_to_rows(&long, 3, fake_rows);
            assert!(fake_rows(&out) <= 3, "{n} 字截断后仍 {} 行", fake_rows(&out));
            assert!(out.ends_with('…'), "{n} 字截断后缺省略号：{out}");
        }
    }

    #[test]
    fn truncate_handles_empty_and_single_char() {
        assert_eq!(truncate_to_rows("", 3, fake_rows), "");
        assert_eq!(truncate_to_rows("x", 3, fake_rows), "x");
    }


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
