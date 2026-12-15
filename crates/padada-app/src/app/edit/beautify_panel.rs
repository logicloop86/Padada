//! 美化面板：左侧固定预览，右侧参数；风格沿用 padada popover + 控件。

use crate::app::App;
use padada_core::beautify::{
    BeautifyBackground, BeautifyPreset, BeautifySettings, WallpaperFit,
};
use padada_ui::widgets;

impl App {
    /// 启动/面板选择后的壁纸后台加载结果；每帧由 App::ui 轮询。
    pub(crate) fn poll_beautify_wallpaper(&mut self) {
        let Some(rx) = self.beautify_wallpaper_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Some((path, img))) => {
                self.settings.beautify.wallpaper_path = path;
                self.beautify_wallpaper = Some(img);
                self.beautify_dirty = true;
                self.beautify_dirty_at = None;
                self.beautify_wallpaper_rx = None;
                self.persist_settings();
            }
            Ok(None) => self.beautify_wallpaper_rx = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.beautify_wallpaper_rx = None;
            }
        }
    }

    /// 退出编辑/关闭设置/退出应用前，把防抖中的美化设置立刻落盘。
    pub(crate) fn flush_beautify_persist(&mut self) {
        if self.beautify_persist_at.take().is_some() {
            self.persist_settings();
        }
    }

    pub(crate) fn show_beautify_panel(&mut self, ctx: &egui::Context) {
        if !self.beautify_panel {
            self.beautify_panel_rect = None;
            return;
        }
        let lang = self.settings.lang;
        let mut open = true;
        let mut changed = false;
        let mut pick_wallpaper = false;
        let mut reset = false;

        let preview_due = self.beautify_dirty
            && self
                .beautify_dirty_at
                .map_or(true, |t| t.elapsed() >= std::time::Duration::from_millis(150));
        if preview_due {
            if let Some(doc) = self.doc.as_ref() {
                let full = padada_core::export::render(doc);
                let (w, h) = full.dimensions();
                let scale = (560.0 / w.max(h) as f32).min(1.0);
                let nw = ((w as f32 * scale).round() as u32).max(1);
                let nh = ((h as f32 * scale).round() as u32).max(1);
                let small =
                    image::imageops::resize(&full, nw, nh, image::imageops::FilterType::Triangle);
                let img = padada_core::beautify::render_at(
                    &small,
                    &self.settings.beautify,
                    self.beautify_wallpaper.as_deref(),
                    scale,
                );
                self.beautify_preview =
                    Some(padada_ui::tex::upload(ctx, "beautify-preview", &img));
                self.beautify_dirty = false;
                self.beautify_dirty_at = None;
                // 主画布与弹层预览共用同一份美化参数：弹层刚重绘完，下一帧就把
                // 同一结果烘到主画布纹理上，避免两套渲染结果不一致。
                self.beautify_main_dirty = true;
                self.preview_dirty = true;
                ctx.request_repaint();
            }
        } else if self.beautify_dirty {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }

        let window = egui::Window::new(padada_core::i18n::tr(lang, "美化", "Beautify"))
            .id(egui::Id::unique("padada-beautify-panel"))
            .default_pos(egui::pos2(80.0, 60.0))
            .default_size([760.0, 560.0])
            .collapsible(false)
            .resizable(true)
            .frame(crate::app::edit::ocr_panel::popover_frame())
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.label(
                            egui::RichText::new(padada_core::i18n::tr(
                                lang,
                                "实时预览",
                                "Live preview",
                            ))
                            .strong(),
                        );
                        if let Some(tex) = &self.beautify_preview {
                            let size = tex.size_vec2();
                            let scale = (292.0 / size.x).min(1.0);
                            ui.add(egui::Image::new((tex.id(), size * scale)));
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        egui::ScrollArea::vertical()
                            .max_height(500.0)
                            .show(ui, |ui| {
                                let s = &mut self.settings.beautify;
                                changed |= widgets::row_toggle(
                                    ui,
                                    padada_core::i18n::tr(lang, "启用美化", "Enable beautify"),
                                    None,
                                    &mut s.enabled,
                                );
                                widgets::sep(ui);
                                ui.horizontal(|ui| {
                                    ui.add_space(widgets::ROW_PAD);
                                    ui.label(padada_core::i18n::tr(lang, "预设", "Preset"));
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(widgets::ROW_PAD);
                                    for p in BeautifyPreset::ALL {
                                        let selected = s.preset == p;
                                        if widgets::button_enabled(
                                            ui,
                                            preset_name(p, lang),
                                            if selected {
                                                widgets::ButtonVariant::Primary
                                            } else {
                                                widgets::ButtonVariant::Secondary
                                            },
                                            widgets::ButtonSize::Sm,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            s.apply_preset(p);
                                            changed = true;
                                        }
                                    }
                                });
                                widgets::sep(ui);
                                let next = widgets::row_widget_h(
                                    ui,
                                    padada_core::i18n::tr(lang, "背景", "Background"),
                                    180.0,
                                    widgets::ROW_H,
                                    |ui| {
                                        widgets::popup_choice(
                                            ui,
                                            "beautify-bg",
                                            180.0,
                                            &s.background,
                                            &[
                                                BeautifyBackground::Solid,
                                                BeautifyBackground::Gradient,
                                                BeautifyBackground::Wallpaper,
                                            ],
                                            |b| bg_name(*b, lang).to_owned(),
                                            None,
                                        )
                                        .and_then(|p| match p {
                                            widgets::Pick::Item(v) => Some(v),
                                            widgets::Pick::Footer => None,
                                        })
                                    },
                                );
                                if let Some(next) = next {
                                    s.background = next;
                                    changed = true;
                                }
                                if s.background != BeautifyBackground::Wallpaper {
                                    // CapCap 圆形渐变色珠：一键套用背景渐变。
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_space(widgets::ROW_PAD);
                                        for bead in padada_ui::theme::BEAUTY_BEADS {
                                            let top = padada_ui::theme::to_color(bead[0]);
                                            let bottom = padada_ui::theme::to_color(bead[1]);
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(24.0, 24.0),
                                                egui::Sense::click(),
                                            );
                                            if ui.is_rect_visible(rect) {
                                                widgets::paint_gradient_bead(
                                                    ui.painter(),
                                                    rect.center(),
                                                    11.0,
                                                    top,
                                                    bottom,
                                                );
                                                if s.top_color == [bead[0][0], bead[0][1], bead[0][2]]
                                                    && s.bottom_color
                                                        == [bead[1][0], bead[1][1], bead[1][2]]
                                                {
                                                    ui.painter().circle_stroke(
                                                        rect.center(),
                                                        13.0,
                                                        egui::Stroke::new(2.0, padada_ui::theme::accent()),
                                                    );
                                                }
                                            }
                                            if resp.clicked() {
                                                s.background = BeautifyBackground::Gradient;
                                                s.top_color =
                                                    [bead[0][0], bead[0][1], bead[0][2]];
                                                s.bottom_color =
                                                    [bead[1][0], bead[1][1], bead[1][2]];
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add_space(widgets::ROW_PAD);
                                        ui.label(if s.background == BeautifyBackground::Solid {
                                            padada_core::i18n::tr(lang, "背景色", "Background")
                                        } else {
                                            padada_core::i18n::tr(lang, "顶色", "Top")
                                        });
                                        changed |=
                                            ui.color_edit_button_srgb(&mut s.top_color).changed();
                                        if s.background == BeautifyBackground::Gradient {
                                            ui.label(padada_core::i18n::tr(
                                                lang, "底色", "Bottom",
                                            ));
                                            changed |= ui
                                                .color_edit_button_srgb(&mut s.bottom_color)
                                                .changed();
                                        }
                                    });
                                }
                                if s.background == BeautifyBackground::Wallpaper {
                                    ui.horizontal(|ui| {
                                        ui.add_space(widgets::ROW_PAD);
                                        if widgets::button_enabled(
                                            ui,
                                            padada_core::i18n::tr(
                                                lang,
                                                "选择壁纸…",
                                                "Choose wallpaper…",
                                            ),
                                            widgets::ButtonVariant::Secondary,
                                            widgets::ButtonSize::Sm,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            pick_wallpaper = true;
                                        }
                                    });
                                    let next_fit = widgets::row_widget_h(
                                        ui,
                                        padada_core::i18n::tr(lang, "壁纸适应", "Wallpaper fit"),
                                        140.0,
                                        widgets::ROW_H,
                                        |ui| {
                                            widgets::popup_choice(
                                                ui,
                                                "beautify-fit",
                                                140.0,
                                                &s.wallpaper_fit,
                                                &[WallpaperFit::Cover, WallpaperFit::Contain],
                                                |v| match v {
                                                    WallpaperFit::Cover => {
                                                        padada_core::i18n::tr(
                                                            lang, "填充", "Cover",
                                                        )
                                                        .to_owned()
                                                    }
                                                    WallpaperFit::Contain => {
                                                        padada_core::i18n::tr(
                                                            lang, "适应", "Contain",
                                                        )
                                                        .to_owned()
                                                    }
                                                },
                                                None,
                                            )
                                            .and_then(|p| match p {
                                                widgets::Pick::Item(v) => Some(v),
                                                widgets::Pick::Footer => None,
                                            })
                                        },
                                    );
                                    if let Some(v) = next_fit {
                                        s.wallpaper_fit = v;
                                        changed = true;
                                    }
                                }
                                widgets::sep(ui);
                                changed |= slider_u32(
                                    ui,
                                    padada_core::i18n::tr(lang, "内边距", "Padding"),
                                    &mut s.padding,
                                    (0.0, 200.0),
                                    "bf-padding",
                                );
                                changed |= slider_u32(
                                    ui,
                                    padada_core::i18n::tr(lang, "圆角", "Radius"),
                                    &mut s.radius,
                                    (0.0, 64.0),
                                    "bf-radius",
                                );
                                changed |= slider_u32(
                                    ui,
                                    padada_core::i18n::tr(lang, "投影模糊", "Shadow blur"),
                                    &mut s.shadow,
                                    (0.0, 70.0),
                                    "bf-shadow",
                                );
                                changed |= slider_u32(
                                    ui,
                                    padada_core::i18n::tr(lang, "投影偏移", "Shadow offset"),
                                    &mut s.shadow_offset,
                                    (0.0, 70.0),
                                    "bf-offset",
                                );
                                changed |= slider_percent(
                                    ui,
                                    padada_core::i18n::tr(
                                        lang,
                                        "投影强度 (%)",
                                        "Shadow strength (%)",
                                    ),
                                    &mut s.shadow_strength,
                                    "bf-strength",
                                );
                                widgets::sep(ui);
                                changed |= widgets::row_toggle(
                                    ui,
                                    padada_core::i18n::tr(lang, "窗口标题栏", "Window title bar"),
                                    None,
                                    &mut s.title_bar,
                                );
                                if !s.title_bar {
                                    s.dots = false;
                                }
                                ui.add_enabled_ui(s.title_bar, |ui| {
                                    changed |= widgets::row_toggle(
                                        ui,
                                        padada_core::i18n::tr(lang, "窗口圆点", "Window dots"),
                                        None,
                                        &mut s.dots,
                                    );
                                });
                                widgets::sep(ui);
                                if widgets::button_enabled(
                                    ui,
                                    padada_core::i18n::tr(lang, "恢复默认", "Reset"),
                                    widgets::ButtonVariant::Ghost,
                                    widgets::ButtonSize::Sm,
                                    true,
                                )
                                .clicked()
                                {
                                    reset = true;
                                }
                            });
                    });
                });
            });
        self.beautify_panel_rect = window.map(|r| r.response.rect);
        if reset {
            let enabled = self.settings.beautify.enabled;
            self.settings.beautify = BeautifySettings::default();
            self.settings.beautify.enabled = enabled;
            self.beautify_dirty = true;
            changed = true;
        }
        if pick_wallpaper && self.beautify_wallpaper_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let wake = self.hotkey_wake.clone();
            std::thread::spawn(move || {
                let out = rfd::FileDialog::new()
                    .add_filter("Image", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file()
                    .and_then(|path| {
                        image::open(&path).ok().map(|img| {
                            (
                                path.display().to_string(),
                                std::sync::Arc::new(img.to_rgba8()),
                            )
                        })
                    });
                let _ = tx.send(out);
                wake();
            });
            self.beautify_wallpaper_rx = Some(rx);
        }
        if changed {
            self.beautify_dirty = true;
            if self.beautify_dirty_at.is_none() {
                self.beautify_dirty_at = Some(std::time::Instant::now());
            }
            self.beautify_persist_at = Some(std::time::Instant::now());
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if self
            .beautify_persist_at
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(200))
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        } else if self.beautify_persist_at.take().is_some() {
            self.persist_settings();
        }
        if !open {
            if self.beautify_dirty {
                self.beautify_main_dirty = true;
                self.preview_dirty = true;
                self.beautify_dirty = false;
                self.beautify_dirty_at = None;
                ctx.request_repaint();
            }
            if self.beautify_persist_at.take().is_some() {
                self.persist_settings();
            }
            self.beautify_panel = false;
            self.beautify_panel_rect = None;
        }
    }
}

fn slider_u32(
    ui: &mut egui::Ui,
    title: &str,
    value: &mut u32,
    range: (f32, f32),
    id: &str,
) -> bool {
    let row = widgets::SliderRow {
        title,
        value: *value as f32,
        range,
        filled: true,
        ticks: padada_ui::slider::Ticks::default_metrics(),
        h: 42.0,
        title_dy: 4.0,
        slider_dy: 24.0,
        id,
    };
    let (changed, v) = row.show(ui);
    if changed {
        *value = v.round().clamp(range.0, range.1) as u32;
    }
    changed
}

fn slider_percent(ui: &mut egui::Ui, title: &str, value: &mut f32, id: &str) -> bool {
    let row = widgets::SliderRow {
        title,
        value: *value * 100.0,
        range: (0.0, 100.0),
        filled: true,
        ticks: padada_ui::slider::Ticks::default_metrics(),
        h: 42.0,
        title_dy: 4.0,
        slider_dy: 24.0,
        id,
    };
    let (changed, v) = row.show(ui);
    if changed {
        *value = (v / 100.0).clamp(0.0, 1.0);
    }
    changed
}

fn bg_name(b: BeautifyBackground, lang: padada_core::Lang) -> &'static str {
    match b {
        BeautifyBackground::Solid => padada_core::i18n::tr(lang, "纯色", "Solid"),
        BeautifyBackground::Gradient => padada_core::i18n::tr(lang, "渐变", "Gradient"),
        BeautifyBackground::Wallpaper => padada_core::i18n::tr(lang, "壁纸", "Wallpaper"),
    }
}

fn preset_name(p: BeautifyPreset, lang: padada_core::Lang) -> &'static str {
    match p {
        BeautifyPreset::Paper => padada_core::i18n::tr(lang, "纸张", "Paper"),
        BeautifyPreset::Midnight => padada_core::i18n::tr(lang, "午夜", "Midnight"),
        BeautifyPreset::Ocean => padada_core::i18n::tr(lang, "海洋", "Ocean"),
        BeautifyPreset::Sunset => padada_core::i18n::tr(lang, "日落", "Sunset"),
    }
}
