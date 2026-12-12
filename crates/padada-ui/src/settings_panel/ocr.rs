//! 文字识别页：标准卡片 + 平台本地引擎说明 + 提供商文档。
//!
//! Q3：云端 / Ollama 等尚未接通后端的提供商入口先隐藏，只展示当前平台真正
//! 可用的本地 OCR 能力。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn ocr_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let mac = view.window_controls_left;
    let engine = if mac {
        tr(lang, "Apple 本地识别（离线）", "Apple on-device OCR (offline)")
    } else {
        tr(lang, "Windows 本地 OCR（离线）", "Windows on-device OCR (offline)")
    };
    let note = if mac {
        tr(
            lang,
            "使用 Apple Vision 在本机识别，图片不会上传到网络",
            "Uses Apple Vision on this Mac; the image never leaves the device",
        )
    } else {
        tr(
            lang,
            "使用 Windows 系统自带 OCR 在本机识别，图片不会上传到网络",
            "Uses the built-in Windows OCR engine; the image never leaves the device",
        )
    };
    let docs_url = if mac {
        "https://support.apple.com/guide/mac-help/welcome/mac"
    } else {
        "https://learn.microsoft.com/windows/win32/ocr/"
    };

    widgets::card(ui, |ui| {
        widgets::group_label(ui, tr(lang, "文字识别", "Text recognition"));
        // 引擎行：左侧标题，右侧显示当前平台唯一可用的本地引擎。
        let row_h = 44.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(
                pos2(rect.min.x + widgets::ROW_PAD, rect.min.y),
                pos2(rect.max.x - 260.0, rect.max.y),
            ),
            tr(lang, "OCR 引擎", "OCR engine"),
            theme::text_body_medium(),
            theme::text_primary(),
            f32::INFINITY,
        );
        let chip = Rect::from_center_size(
            pos2(rect.max.x - widgets::ROW_PAD - 110.0, rect.center().y),
            vec2(220.0, 26.0),
        );
        widgets::paint_chip(ui.painter(), chip, &engine, false);
        ui.advance_cursor_after_rect(rect);

        widgets::sep(ui);
        let (note_rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), 52.0),
            Sense::hover(),
        );
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(
                pos2(note_rect.min.x + widgets::ROW_PAD, note_rect.min.y),
                pos2(note_rect.max.x - widgets::ROW_PAD, note_rect.max.y),
            ),
            note,
            theme::text_sub(),
            theme::text_secondary(),
            note_rect.width() - widgets::ROW_PAD * 2.0,
        );

        widgets::sep(ui);
        let (btn_row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), 52.0),
            Sense::hover(),
        );
        let btn = Rect::from_min_size(
            pos2(btn_row.min.x + widgets::ROW_PAD, btn_row.center().y - 13.0),
            vec2(112.0, 26.0),
        );
        let resp = ui
            .interact(btn, ui.scope_id().with("ocr-docs"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        widgets::paint_chip(
            ui.painter(),
            btn,
            tr(lang, "提供商文档", "Provider docs"),
            resp.hovered(),
        );
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(docs_url));
        }
        ui.advance_cursor_after_rect(btn_row);
    });

    // ---------------- 云端 OCR：当前实现 OpenAI 兼容 / Ollama ----------------
    use padada_core::ocr::OcrProvider;
    let providers = OcrProvider::all().to_vec();
    let provider_label = |p: OcrProvider| {
        if p == OcrProvider::Apple && !mac {
            tr(lang, "Windows 本地 OCR（离线）", "Windows on-device OCR (offline)").to_owned()
        } else {
            p.label(lang)
        }
    };
    widgets::card(ui, |ui| {
        widgets::group_label(ui, tr(lang, "云端 OCR", "Cloud OCR"));
        widgets::sep(ui);
        let current = view.settings.ocr_provider;
        let next = widgets::row_widget_h(
            ui,
            tr(lang, "OCR 提供商", "OCR provider"),
            230.0,
            widgets::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "ocr-provider",
                    230.0,
                    &current,
                    &providers,
                    |p: &OcrProvider| provider_label(*p),
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        );
        if let Some(next) = next {
            view.settings.ocr_provider = next;
            if let Some(cfg) = view.settings.ocr_cloud.endpoint_mut(next) {
                cfg.enabled = true;
            }
            actions.push(SettingsAction::OcrProvider(next));
        }

        let selected = view.settings.ocr_provider;
        if let Some(cfg) = view.settings.ocr_cloud.endpoint(selected) {
            let mut enabled = cfg.enabled;
            let mut base = cfg.base_url.clone();
            let mut key = cfg.api_key.clone();
            let mut secret = cfg.api_secret.clone();
            let mut region = cfg.region.clone();
            let mut model = cfg.model.clone();
            let mut changed = false;
            widgets::sep(ui);
            if widgets::row_toggle(
                ui,
                tr(lang, "启用此提供商", "Enable this provider"),
                None,
                &mut enabled,
            ) {
                changed = true;
            }
            widgets::sep(ui);
            let base_label = match selected {
                OcrProvider::AzureVision => tr(lang, "Endpoint", "Endpoint"),
                _ => tr(lang, "接口地址", "Endpoint"),
            };
            changed |= widgets::row_widget_h(
                ui,
                base_label,
                300.0,
                widgets::ROW_H,
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut base)
                            .desired_width(300.0)
                            .hint_text("https://…"),
                    )
                    .changed()
                },
            );
            if matches!(selected, OcrProvider::OpenAiCompatible | OcrProvider::Ollama) {
                widgets::sep(ui);
                changed |= widgets::row_widget_h(
                    ui,
                    tr(lang, "模型", "Model"),
                    300.0,
                    widgets::ROW_H,
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut model)
                                .desired_width(300.0)
                                .hint_text("gpt-4o-mini / llava"),
                        )
                        .changed()
                    },
                );
            }
            if selected != OcrProvider::Ollama {
                let key_label = match selected {
                    OcrProvider::Tencent => tr(lang, "SecretId", "SecretId"),
                    _ => tr(lang, "API Key", "API Key"),
                };
                widgets::sep(ui);
                changed |= widgets::row_widget_h(
                    ui,
                    key_label,
                    300.0,
                    widgets::ROW_H,
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut key)
                                .desired_width(300.0)
                                .password(true)
                                .hint_text("API Key"),
                        )
                        .changed()
                    },
                );
            }
            if matches!(selected, OcrProvider::Baidu | OcrProvider::Tencent) {
                let secret_label = if selected == OcrProvider::Baidu {
                    tr(lang, "Secret Key", "Secret Key")
                } else {
                    tr(lang, "SecretKey", "SecretKey")
                };
                widgets::sep(ui);
                changed |= widgets::row_widget_h(
                    ui,
                    secret_label,
                    300.0,
                    widgets::ROW_H,
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut secret)
                                .desired_width(300.0)
                                .password(true)
                                .hint_text("Secret"),
                        )
                        .changed()
                    },
                );
            }
            if selected == OcrProvider::Tencent {
                widgets::sep(ui);
                changed |= widgets::row_widget_h(
                    ui,
                    tr(lang, "地域", "Region"),
                    300.0,
                    widgets::ROW_H,
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut region)
                                .desired_width(300.0)
                                .hint_text("ap-guangzhou"),
                        )
                        .changed()
                    },
                );
            }
            if changed {
                if let Some(cfg) = view.settings.ocr_cloud.endpoint_mut(selected) {
                    cfg.enabled = enabled;
                    cfg.base_url = base;
                    cfg.api_key = key;
                    cfg.api_secret = secret;
                    cfg.region = region;
                    cfg.model = model;
                }
                actions.push(SettingsAction::OcrProvider(selected));
            }
        }
        if selected == OcrProvider::Apple {
            ui.label(
                tr(
                    lang,
                    "当前使用系统本机 OCR；选 OpenAI 兼容或 Ollama 可切换到云端。",
                    "Using the on-device OCR. Choose OpenAI-compatible or Ollama for cloud OCR.",
                ),
            );
        }

    });
}
