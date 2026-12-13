//! 美化面板：背景/留白/圆角/投影/装饰的实时预览。

use crate::app::App;
use padada_core::beautify::{
    BeautifyBackground, BeautifyPreset, BeautifySettings, WallpaperFit,
};

impl App {
    pub(crate) fn show_beautify_panel(&mut self, ctx: &egui::Context) {
        if !self.beautify_panel {
            return;
        }
        let lang = self.settings.lang;
        let mut open = true;
        let mut changed = false;
        let mut pick_wallpaper = false;
        let mut reset = false;
        egui::Window::new(padada_core::i18n::tr(lang, "美化", "Beautify"))
            .id(egui::Id::unique("padada-beautify-panel"))
            .default_pos(egui::pos2(80.0, 80.0))
            .default_size([520.0, 620.0])
            .max_height(640.0)
            .vscroll(true)
            .resizable(true)
            .open(&mut open)
            .show(ctx, |ui| {
                let s = &mut self.settings.beautify;
                changed |= ui
                    .checkbox(
                        &mut s.enabled,
                        padada_core::i18n::tr(lang, "启用美化", "Enable beautify"),
                    )
                    .changed();
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(padada_core::i18n::tr(lang, "预设", "Preset"));
                    for p in BeautifyPreset::ALL {
                        let name = match p {
                            BeautifyPreset::Paper => {
                                padada_core::i18n::tr(lang, "纸张", "Paper")
                            }
                            BeautifyPreset::Midnight => {
                                padada_core::i18n::tr(lang, "午夜", "Midnight")
                            }
                            BeautifyPreset::Ocean => {
                                padada_core::i18n::tr(lang, "海洋", "Ocean")
                            }
                            BeautifyPreset::Sunset => {
                                padada_core::i18n::tr(lang, "日落", "Sunset")
                            }
                        };
                        if ui.button(name).clicked() {
                            s.apply_preset(p);
                            changed = true;
                        }
                    }
                });
                ui.separator();
                let bg_label = bg_name(s.background, lang);
                egui::ComboBox::from_id_salt("beautify-bg")
                    .selected_text(bg_label)
                    .show_ui(ui, |ui| {
                        for b in [
                            BeautifyBackground::Solid,
                            BeautifyBackground::Gradient,
                            BeautifyBackground::Wallpaper,
                        ] {
                            changed |= ui
                                .selectable_value(&mut s.background, b, bg_name(b, lang))
                                .changed();
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label(padada_core::i18n::tr(lang, "顶色", "Top"));
                    changed |= ui.color_edit_button_srgb(&mut s.top_color).changed();
                    if s.background == BeautifyBackground::Gradient {
                        ui.label(padada_core::i18n::tr(lang, "底色", "Bottom"));
                        changed |= ui.color_edit_button_srgb(&mut s.bottom_color).changed();
                    }
                });
                if s.background == BeautifyBackground::Wallpaper {
                    if ui
                        .button(padada_core::i18n::tr(lang, "选择壁纸…", "Choose wallpaper…"))
                        .clicked()
                    {
                        pick_wallpaper = true;
                    }
                    let fit = if s.wallpaper_fit == WallpaperFit::Cover {
                        padada_core::i18n::tr(lang, "填充", "Cover")
                    } else {
                        padada_core::i18n::tr(lang, "适应", "Contain")
                    };
                    egui::ComboBox::from_id_salt("beautify-wall-fit")
                        .selected_text(fit)
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(
                                    &mut s.wallpaper_fit,
                                    WallpaperFit::Cover,
                                    padada_core::i18n::tr(lang, "填充", "Cover"),
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut s.wallpaper_fit,
                                    WallpaperFit::Contain,
                                    padada_core::i18n::tr(lang, "适应", "Contain"),
                                )
                                .changed();
                        });
                }
                ui.separator();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut s.padding, 0..=200)
                            .text(padada_core::i18n::tr(lang, "内边距", "Padding")),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut s.radius, 0..=64)
                            .text(padada_core::i18n::tr(lang, "圆角", "Radius")),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut s.shadow, 0..=70)
                            .text(padada_core::i18n::tr(lang, "投影模糊", "Shadow blur")),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut s.shadow_offset, 0..=70)
                            .text(padada_core::i18n::tr(lang, "投影偏移", "Shadow offset")),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut s.shadow_strength, 0.0..=1.0)
                            .text(padada_core::i18n::tr(lang, "投影强度", "Shadow strength")),
                    )
                    .changed();
                ui.separator();
                changed |= ui
                    .checkbox(
                        &mut s.title_bar,
                        padada_core::i18n::tr(lang, "标题栏", "Title bar"),
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut s.dots,
                        padada_core::i18n::tr(lang, "窗口圆点", "Window dots"),
                    )
                    .changed();
                ui.separator();
                if ui
                    .button(padada_core::i18n::tr(lang, "恢复默认", "Reset"))
                    .clicked()
                {
                    reset = true;
                }
                ui.separator();
                if self.beautify_dirty {
                    if let Some(doc) = self.doc.as_ref() {
                        let (w, h) = doc.image.dimensions();
                        let scale = (520.0 / w.max(h) as f32).min(1.0);
                        let nw = ((w as f32 * scale).round() as u32).max(1);
                        let nh = ((h as f32 * scale).round() as u32).max(1);
                        let small = image::imageops::resize(
                            &*doc.image,
                            nw,
                            nh,
                            image::imageops::FilterType::Triangle,
                        );
                        let img = padada_core::beautify::render(
                            &small,
                            &self.settings.beautify,
                            self.beautify_wallpaper.as_deref(),
                        );
                        self.beautify_preview =
                            Some(padada_ui::tex::upload(ctx, "beautify-preview", &img));
                        self.beautify_dirty = false;
                    }
                }
                if let Some(tex) = &self.beautify_preview {
                    let size = tex.size_vec2();
                    let scale = (ui.available_width() / size.x).min(1.0);
                    ui.add(egui::Image::new((tex.id(), size * scale)));
                }
            });
        if reset {
            let enabled = self.settings.beautify.enabled;
            self.settings.beautify = BeautifySettings::default();
            self.settings.beautify.enabled = enabled;
            self.beautify_dirty = true;
            changed = true;
        }
        if pick_wallpaper {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "webp", "bmp"])
                .pick_file()
            {
                if let Ok(img) = image::open(&path) {
                    self.settings.beautify.wallpaper_path = path.display().to_string();
                    self.beautify_wallpaper = Some(std::sync::Arc::new(img.to_rgba8()));
                    self.beautify_dirty = true;
                    changed = true;
                }
            }
        }
        if changed {
            self.persist_settings();
            self.beautify_dirty = true;
        }
        if !open {
            self.beautify_panel = false;
        }
    }
}

fn bg_name(b: BeautifyBackground, lang: padada_core::Lang) -> &'static str {
    match b {
        BeautifyBackground::Solid => padada_core::i18n::tr(lang, "纯色", "Solid"),
        BeautifyBackground::Gradient => padada_core::i18n::tr(lang, "渐变", "Gradient"),
        BeautifyBackground::Wallpaper => padada_core::i18n::tr(lang, "壁纸", "Wallpaper"),
    }
}
