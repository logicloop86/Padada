//! 历史最近截图直拼抽屉：勾选 2–4 张，横向并排或竖向合成。
//!
//! 免去系统文件选择器；默认预勾选最近两张，主操作是「竖向合成证据长图」。

use std::sync::{Arc, Mutex};

use egui::{Context, ViewportCommand, ViewportId};
use padada_core::i18n::tr;

use padada_ui::{theme, widgets};

use crate::app::App;

fn stitch_id() -> ViewportId {
    ViewportId::from_hash_of("padada-stitch-drawer")
}

#[derive(Clone, Copy)]
enum Choice {
    Horizontal,
    Vertical,
    Cancel,
}

impl App {
    pub(crate) fn show_stitch_drawer(&mut self, ctx: &Context) {
        if !self.stitch_drawer {
            return;
        }
        let lang = self.settings.lang;
        let local = self.history_offset_secs;
        let entries: Vec<padada_core::HistoryEntry> = self
            .history
            .iter()
            .filter(|e| e.kind == padada_core::history::HistoryKind::Screenshot)
            .take(6)
            .cloned()
            .collect();
        if entries.is_empty() {
            self.toast("还没有历史截图，先截两张再来拼图");
            self.stitch_drawer = false;
            return;
        }
        // 首次打开：默认勾选最近两张。
        if self.stitch_selected.is_empty() {
            for e in entries.iter().take(2) {
                self.stitch_selected.insert(e.id.clone());
            }
        }
        // 缩略图按需上传一次。
        for e in &entries {
            if !self.stitch_tex.contains_key(&e.id) {
                let path = padada_platform::storage::thumb_path(e);
                if let Ok(img) = image::open(path) {
                    let img = img.into_rgba8();
                    let handle = padada_ui::tex::upload(ctx, format!("stitch-{}", e.id), &img);
                    self.stitch_tex.insert(e.id.clone(), handle);
                }
            }
        }
        let rows: Vec<(String, String, Option<egui::TextureHandle>)> = entries
            .iter()
            .map(|e| {
                (
                    e.id.clone(),
                    format!(
                        "{} · {}×{}",
                        padada_core::history::format_time_offset(e.created_at, local),
                        e.width,
                        e.height
                    ),
                    self.stitch_tex.get(&e.id).cloned(),
                )
            })
            .collect();
        let selected: Vec<String> = self.stitch_selected.iter().cloned().collect();
        let selected_arc = Arc::new(Mutex::new(selected));
        let selection = selected_arc.clone();
        let choice = Arc::new(Mutex::new(None::<Choice>));
        let sink = choice.clone();
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
        let (w, h) = (380.0, 440.0);
        let pos = egui::pos2(
            bounds.x + (bounds.w - w) / 2.0,
            bounds.y + (bounds.h - h) / 3.0,
        );
        let builder = egui::ViewportBuilder::default()
            .with_title(tr(lang, "拼最近截图", "Stitch recent captures"))
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size([w, h])
            .with_position(pos);
        ctx.show_viewport_deferred(stitch_id(), builder, move |ctx, _class| {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if let Ok(mut c) = sink.lock() {
                    *c = Some(Choice::Cancel);
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                if selection.lock().map(|s| s.len() >= 2).unwrap_or(false) {
                    if let Ok(mut c) = sink.lock() {
                        *c = Some(Choice::Vertical);
                    }
                }
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::bg_popover()))
                .show(ctx, |ui| {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(tr(lang, "拼最近截图", "Stitch recent captures"))
                            .size(15.0)
                            .strong()
                            .color(theme::text_primary()),
                    );
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "勾选 2–4 张，横向对比或竖向合成",
                            "Pick 2–4 captures: side by side or stacked",
                        ))
                        .size(12.0)
                        .color(theme::text_secondary()),
                    );
                    ui.add_space(6.0);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (id, label, tex) in &rows {
                        let checked = selection
                            .lock()
                            .map(|s| s.contains(id))
                            .unwrap_or(false);
                        let mut is_checked = checked;
                        ui.horizontal(|ui| {
                            let resp = widgets::checkbox(ui, &mut is_checked);
                            if let Some(tex) = tex {
                                ui.image((
                                    tex.id(),
                                    egui::vec2(
                                        64.0,
                                        (64.0 * tex.size()[1] as f32
                                            / tex.size()[0].max(1) as f32)
                                            .min(48.0),
                                    ),
                                ));
                            }
                            ui.label(
                                egui::RichText::new(label)
                                    .size(12.0)
                                    .color(theme::text()),
                            );
                            if resp.changed() {
                                if let Ok(mut s) = selection.lock() {
                                    if is_checked {
                                        if s.len() < 4 {
                                            s.push(id.clone());
                                        }
                                    } else {
                                        s.retain(|x| x != id);
                                    }
                                }
                            }
                        });
                    }
                    let count = selection.lock().map(|s| s.len()).unwrap_or(0);
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                        ui.add_space(2.0);
                        if widgets::button_enabled(
                            ui,
                            &format!(
                                "{} (Enter)",
                                tr(lang, "竖向合成证据长图", "Stack vertically")
                            ),
                            widgets::ButtonVariant::Primary,
                            widgets::ButtonSize::Md,
                            count >= 2,
                        )
                        .clicked()
                        {
                            if let Ok(mut c) = sink.lock() {
                                *c = Some(Choice::Vertical);
                            }
                        }
                        if widgets::button_enabled(
                            ui,
                            tr(lang, "横向并排 (A | B)", "Side by side (A | B)"),
                            widgets::ButtonVariant::Secondary,
                            widgets::ButtonSize::Md,
                            count >= 2,
                        )
                        .clicked()
                        {
                            if let Ok(mut c) = sink.lock() {
                                *c = Some(Choice::Horizontal);
                            }
                        }
                        if widgets::button_enabled(
                            ui,
                            tr(lang, "取消", "Cancel"),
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
                    });
                });
        });

        let picked = choice.lock().map(|c| *c).unwrap_or(None);
        let chosen: Vec<String> = selected_arc
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        match picked {
            Some(Choice::Cancel) => {
                self.stitch_drawer = false;
                ctx.send_viewport_cmd_to(stitch_id(), ViewportCommand::Close);
            }
            Some(mode) => {
                self.stitch_drawer = false;
                ctx.send_viewport_cmd_to(stitch_id(), ViewportCommand::Close);
                self.stitch_selected.clear();
                self.stitch_images(ctx, &chosen, matches!(mode, Choice::Horizontal));
            }
            None => ctx.request_repaint(),
        }
    }

    fn stitch_images(&mut self, ctx: &Context, ids: &[String], horizontal: bool) {
        // 按历史顺序（最新在前）取图；竖向拼图把最新放最上面。
        let images: Vec<image::RgbaImage> = self
            .history
            .iter()
            .filter(|e| ids.contains(&e.id))
            .filter_map(|e| padada_platform::storage::load_history_image(e))
            .collect();
        if images.len() < 2 {
            self.toast("所选历史图片不足两张");
            return;
        }
        let mut images = images;
        if horizontal {
            let gap = 16u32;
            let widths: Vec<(u32, u32)> =
                images.iter().map(|i| (i.width(), i.height())).collect();
            if let Some(mut merged) =
                padada_core::merge::stack_horizontal(&images, gap, [255, 255, 255, 255])
            {
                let height = widths.iter().map(|(_, h)| *h).max().unwrap_or(0);
                let mut x = 0u32;
                let mut panels = Vec::new();
                for (w, h) in &widths {
                    panels.push((x, (height.saturating_sub(*h)) / 2));
                    x += *w + gap;
                }
                let labels: Vec<&str> = (0..panels.len())
                    .map(|i| match i {
                        0 => "A",
                        1 => "B",
                        2 => "C",
                        _ => "D",
                    })
                    .collect();
                padada_core::merge::label_panels(&mut merged, &panels, &labels);
                self.open_image_doc(ctx, merged);
                self.toast("已横向并排 · Ctrl+Z 可撤回标注");
            }
        } else {
            // 竖向：最新在最上。
            images.truncate(4);
            if let Some(merged) =
                padada_core::merge::stack_vertical(&images, 12, [255, 255, 255, 255])
            {
                self.open_image_doc(ctx, merged);
                self.toast("已竖向合成证据长图");
            }
        }
    }
}
