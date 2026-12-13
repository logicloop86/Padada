//! 合并图片的布局选择浮窗（竖向 / 横向 / 2×2）。
//!
//! 入口只有一个：热键 / 托盘 / 编辑器「合并图片」。先选布局，再选文件，
//! 全程两步；不额外弹确认框，Esc 或「取消」随时退出。
//!
//! 用独立 deferred viewport，隐藏态（托盘常驻）也能显示。

use std::sync::{Arc, Mutex};

use egui::{Context, ViewportCommand, ViewportId};
use padada_core::merge::MergeMode;

use padada_ui::{theme, widgets};

use crate::app::image_picker::ImagePick;
use crate::app::App;

fn merge_id() -> ViewportId {
    ViewportId::from_hash_of("padada-merge-picker")
}

/// 浮窗里做出的选择。
#[derive(Clone, Copy)]
enum Choice {
    Mode(MergeMode),
    Cancel,
}

impl App {
    /// 打开布局选择浮窗。重复触发只保留一个。
    pub(crate) fn open_merge_panel(&mut self, ctx: &Context) {
        self.merge_panel = true;
        ctx.request_repaint();
    }

    pub(crate) fn show_merge_panel(&mut self, ctx: &Context) {
        if !self.merge_panel {
            return;
        }
        let lang = self.settings.lang;
        let current = self.settings.merge_mode;
        let choice = Arc::new(Mutex::new(None::<Choice>));
        let sink = choice.clone();
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
        let (w, h) = (320.0, 236.0);
        let pos = egui::pos2(
            bounds.x + (bounds.w - w) / 2.0,
            bounds.y + (bounds.h - h) / 2.0,
        );
        let builder = egui::ViewportBuilder::default()
            .with_title(padada_core::i18n::tr(lang, "合并图片", "Merge images"))
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size([w, h])
            .with_position(pos);
        ctx.show_viewport_deferred(merge_id(), builder, move |ctx, _class| {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if let Ok(mut c) = sink.lock() {
                    *c = Some(Choice::Cancel);
                }
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::bg_popover()))
                .show(ctx, |ui| {
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new(padada_core::i18n::tr(lang, "合并图片", "Merge images"))
                            .size(15.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(padada_core::i18n::tr(
                            lang,
                            "选择排布方式，随后选择图片",
                            "Choose a layout, then pick images",
                        ))
                        .size(12.0)
                        .color(theme::text_secondary()),
                    );
                    ui.add_space(8.0);
                    for mode in MergeMode::ALL {
                        let label = mode.label(lang);
                        let text = if mode == current {
                            format!("✓ {label}")
                        } else {
                            label.to_owned()
                        };
                        if widgets::button_enabled(
                            ui,
                            &text,
                            widgets::ButtonVariant::Secondary,
                            widgets::ButtonSize::Md,
                            true,
                        )
                        .clicked()
                        {
                            if let Ok(mut c) = sink.lock() {
                                *c = Some(Choice::Mode(mode));
                            }
                        }
                    }
                    ui.with_layout(
                        egui::Layout::bottom_up(egui::Align::Center),
                        |ui| {
                            if widgets::button_enabled(
                                ui,
                                padada_core::i18n::tr(lang, "取消", "Cancel"),
                                widgets::ButtonVariant::Ghost,
                                widgets::ButtonSize::Sm,
                                true,
                            )
                            .clicked()
                            {
                                if let Ok(mut c) = sink.lock() {
                                    *c = Some(Choice::Cancel);
                                }
                            }
                        },
                    );
                });
        });

        let picked = choice.lock().map(|c| *c).unwrap_or(None);
        match picked {
            Some(Choice::Mode(mode)) => {
                self.merge_panel = false;
                self.settings.merge_mode = mode;
                self.persist_settings();
                ctx.send_viewport_cmd_to(merge_id(), ViewportCommand::Close);
                self.start_image_pick(ctx, ImagePick::Merge(mode));
            }
            Some(Choice::Cancel) => {
                self.merge_panel = false;
                ctx.send_viewport_cmd_to(merge_id(), ViewportCommand::Close);
            }
            None => ctx.request_repaint(),
        }
    }
}
