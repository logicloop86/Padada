//! 独立历史弹窗（延迟视口）。
//!
//! 主窗口隐藏时也能显示：数据在开窗那一刻克隆，闭包只持有只读副本与
//! 动作通道，用户操作回到主线程后再改业务状态。

use std::sync::{Arc, Mutex};

use egui::{Context, ViewportCommand, ViewportId};
use padada_ui::history_panel::{self, HistoryPanelAction, HistoryPanelView};

use super::App;

fn history_id() -> ViewportId {
    ViewportId::from_hash_of("padada-history-popup")
}

fn compute_notch_pos() -> [f32; 2] {
    let mut best = None;
    for m in padada_platform::monitors() {
        if m.primary {
            best = Some(m.bounds);
            break;
        }
    }
    let b = best
        .or_else(|| padada_platform::monitors().first().map(|m| m.bounds))
        .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
    [
        b.x + (b.w - padada_ui::layout::history_popup::NOTCH_W) / 2.0,
        b.y + 8.0,
    ]
}


impl App {
    pub(crate) fn close_history_popup(&mut self, ctx: &Context) {
        self.history_popup = false;
        // 关掉弹窗就放掉缩略图纹理；下次打开再按需上传。
        self.thumbs.clear();
        ctx.send_viewport_cmd_to(history_id(), ViewportCommand::Close);
    }

    /// 托盘与全局快捷键共用：打开/关闭同一个历史浮窗。
    pub(crate) fn toggle_history_popup(&mut self, ctx: &Context) {
        if self.history_popup {
            self.close_history_popup(ctx);
        } else {
            self.load_history();
            self.load_thumbs(ctx);
            self.history_popup_cursor = 0;
            self.history_popup_pos = None;
            self.history_popup = true;
            self.show_history_popup(ctx);
        }
    }

    pub(crate) fn show_history_popup(&mut self, ctx: &Context) {
        if !self.history_popup {
            return;
        }
        // 缩略图只保留一路解码：有后台任务先收；没有时按每帧 16 张同步补缺项。
        self.poll_thumbs(ctx);
        if self.thumb_rx.is_none()
            && self.history.iter().any(|e| !e.thumb.is_empty() && !self.thumbs.contains_key(&e.id))
        {
            self.load_thumbs_now(ctx);
        }
        let entries = self.history.clone();
        let thumbs = self.thumbs.clone();
        let lang = self.settings.lang;
        let actions = Arc::new(Mutex::new(Vec::new()));
        let sink = actions.clone();
        let cursor = Arc::new(std::sync::atomic::AtomicUsize::new(self.history_popup_cursor));
        let cursor_view = cursor.clone();
        let local_offset = if self.history_offset_secs != 0 {
            self.history_offset_secs
        } else {
            let now = padada_platform::local_now();
            padada_core::history::unix_from_civil(
                now.year as i64,
                now.month,
                now.day,
                now.hour,
                now.minute,
                now.second,
            ) - std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        };
        let notch = self.settings.history_notch;
        let mut builder = egui::ViewportBuilder::default()
            .with_title(padada_core::i18n::tr(lang, "历史", "History"))
            .with_resizable(!notch)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false);
        if notch {
            let pos = *self.history_popup_pos.get_or_insert_with(compute_notch_pos);
            builder = builder
                .with_inner_size([
                    padada_ui::layout::history_popup::NOTCH_W,
                    padada_ui::layout::history_popup::NOTCH_H,
                ])
                .with_position(pos);
        } else {
            builder = builder.with_inner_size([
                padada_ui::layout::history_popup::WIDTH,
                padada_ui::layout::history_popup::HEIGHT,
            ]);
        }
        ctx.show_viewport_deferred(
            history_id(),
            builder,
            move |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(padada_ui::theme::window_bg()))
                    .show(ctx, |ui| {
                        let view = HistoryPanelView {
                            lang,
                            entries: &entries,
                            thumbs: &thumbs,
                            cursor: cursor_view.load(std::sync::atomic::Ordering::Relaxed),
                            local_offset_secs: local_offset,
                            mac: cfg!(target_os = "macos"),
                        };
                        let acts = if notch {
                            history_panel::show_notch(ui, &view)
                        } else {
                            history_panel::show(ui, &view)
                        };
                        if let Ok(mut a) = sink.lock() {
                            a.extend(acts);
                        }
                    });
                if entries.iter().any(|e| !e.thumb.is_empty() && !thumbs.contains_key(&e.id)) {
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                }
                if ctx.input(|i| i.viewport().close_requested()) {
                    if let Ok(mut a) = sink.lock() {
                        a.push(HistoryPanelAction::Close);
                    }
                }
            },
        );

        let acts = actions
            .lock()
            .map(|mut a| std::mem::take(&mut *a))
            .unwrap_or_default();
        for action in acts {
            match action {
                HistoryPanelAction::Close => self.close_history_popup(ctx),
                HistoryPanelAction::Copy(id) => {
                    self.copy_history(&id);
                    self.history_popup_cursor = 0;
                    cursor.store(0, std::sync::atomic::Ordering::Relaxed);
                    ctx.request_repaint();
                }
                HistoryPanelAction::Edit(id) => {
                    self.persist_settings();
                    self.open_history_doc(ctx, &id);
                    self.close_history_popup(ctx);
                }
                HistoryPanelAction::Select(index) => {
                    if index < self.history.len() {
                        self.history_popup_cursor = index;
                        cursor.store(index, std::sync::atomic::Ordering::Relaxed);
                        ctx.request_repaint();
                    }
                }
                HistoryPanelAction::Move(delta) => {
                    let len = self.history.len();
                    if len > 0 {
                        self.history_popup_cursor = (self.history_popup_cursor as i32 + delta)
                            .clamp(0, len as i32 - 1) as usize;
                        cursor.store(
                            self.history_popup_cursor,
                            std::sync::atomic::Ordering::Relaxed,
                        );
                        ctx.request_repaint();
                    }
                }
                HistoryPanelAction::Pin(id) => {
                    if let Some(e) = self.history.iter().find(|e| e.id == id) {
                        if let Some(img) = padada_platform::storage::load_history_image(e) {
                            self.pin_image(ctx, &img);
                        }
                    }
                }
                HistoryPanelAction::OpenSettings => {
                    self.close_history_popup(ctx);
                    self.settings_tab = padada_ui::settings_panel::SettingsTab::History;
                    self.show_settings_window(ctx);
                }
            }
        }
    }
}