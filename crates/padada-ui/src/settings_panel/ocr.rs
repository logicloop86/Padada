//! 文字识别页：单一 OCR 引擎卡（本机 + 7 家云端）。

use padada_core::i18n::tr;
use padada_core::ocr::{OcrEndpoint, OcrProvider};
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

/// 一个云端 provider 的必填字段是否齐全（enabled 不参与，选中即生效）。
fn complete(p: OcrProvider, c: &OcrEndpoint) -> bool {
    if c.base_url.trim().is_empty() {
        return false;
    }
    let key_needed = p != OcrProvider::Ollama;
    let secret_needed = matches!(p, OcrProvider::Baidu | OcrProvider::Tencent);
    let model_needed = matches!(p, OcrProvider::OpenAiCompatible | OcrProvider::Ollama);
    (!key_needed || !c.api_key.trim().is_empty())
        && (!secret_needed || !c.api_secret.trim().is_empty())
        && (!model_needed || !c.model.trim().is_empty())
        && (p != OcrProvider::Tencent || !c.region.trim().is_empty())
}

fn provider_label(p: OcrProvider, lang: padada_core::Lang, mac: bool) -> String {
    if p == OcrProvider::Apple && !mac {
        tr(lang, "Windows 本地 OCR（离线）", "Windows on-device OCR (offline)").to_owned()
    } else {
        p.label(lang)
    }
}

fn docs_url(p: OcrProvider, mac: bool) -> &'static str {
    match p {
        OcrProvider::Apple if mac => "https://support.apple.com/guide/mac-help/welcome/mac",
        OcrProvider::Apple => "https://learn.microsoft.com/windows/win32/ocr/",
        OcrProvider::Baidu => "https://cloud.baidu.com/doc/OCR/index.html",
        OcrProvider::Tencent => "https://cloud.tencent.com/document/product/866",
        OcrProvider::GoogleVision => "https://cloud.google.com/vision/docs/ocr",
        OcrProvider::AzureVision => {
            "https://learn.microsoft.com/azure/ai-services/computer-vision/overview-ocr"
        }
        OcrProvider::OcrSpace => "https://ocr.space/ocrapi",
        OcrProvider::OpenAiCompatible => "https://platform.openai.com/docs/guides/vision",
        OcrProvider::Ollama => "https://ollama.com/",
    }
}

fn field_row(
    ui: &mut Ui,
    title: &str,
    text: &mut String,
    id: egui::Id,
    hint: &str,
    secret: bool,
    width: f32,
) -> bool {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), widgets::ROW_H), Sense::hover());
    widgets::text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(row.min.x + widgets::ROW_PAD, row.center().y - 10.0),
            pos2(row.max.x - width - widgets::ROW_PAD - 8.0, row.center().y + 10.0),
        ),
        title,
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    let field = Rect::from_center_size(
        pos2(row.max.x - widgets::ROW_PAD - width / 2.0, row.center().y),
        vec2(width, 26.0),
    );
    let resp = if secret {
        widgets::ih_secret_field(ui, field, id, text, hint)
    } else {
        widgets::ih_text_field(ui, field, id, text, hint, false)
    };
    resp.changed()
}

pub(super) fn ocr_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let mac = view.window_controls_left;
    let providers = OcrProvider::all().to_vec();
    let current = view.settings.ocr_provider;
    let field_w = 300.0;
    let mut selected = current;
    let mut dirty = false;

    widgets::card(ui, |ui| {
        widgets::group_label(ui, tr(lang, "OCR 引擎", "OCR engine"));
        widgets::sep(ui);

        let next = widgets::row_widget_h(
            ui,
            tr(lang, "OCR 提供商", "OCR provider"),
            field_w,
            widgets::ROW_H,
            |ui| {
                widgets::popup_choice_sized(
                    ui,
                    "ocr-provider",
                    field_w,
                    widgets::CONTROL_H,
                    field_w,
                    &current,
                    &providers,
                    |p: &OcrProvider| provider_label(*p, lang, mac),
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        );
        if let Some(next) = next {
            selected = next;
            view.settings.ocr_provider = next;
            if let Some(cfg) = view.settings.ocr_cloud.endpoint_mut(next) {
                cfg.enabled = true;
            }
            actions.push(SettingsAction::OcrProvider(next));
            dirty = true;
        }

        widgets::sep(ui);
        let note = if selected == OcrProvider::Apple {
            if mac {
                tr(
                    lang,
                    "使用 Apple Vision 在本机识别，图片不会上传到网络。",
                    "Uses Apple Vision on this Mac; the image never leaves the device.",
                )
            } else {
                tr(
                    lang,
                    "使用 Windows 系统自带 OCR 在本机识别，图片不会上传到网络。",
                    "Uses the built-in Windows OCR engine; the image never leaves the device.",
                )
            }
        } else if selected == OcrProvider::Ollama {
            tr(
                lang,
                "通过本机或局域网 Ollama 服务识别，图片不会上传到公网；密钥只保存在本机设置中。",
                "Uses a local or LAN Ollama service; the image is not uploaded to the public internet.",
            )
        } else {
            tr(
                lang,
                "云端识别会把当前图片上传到所选提供商；密钥只保存在本机设置中。",
                "Cloud OCR uploads the image to the selected provider; keys stay in local settings.",
            )
        };
        let (note_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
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

        if let Some(cfg) = view.settings.ocr_cloud.endpoint(selected) {
            let mut base = cfg.base_url.clone();
            let mut key = cfg.api_key.clone();
            let mut secret = cfg.api_secret.clone();
            let mut region = cfg.region.clone();
            let mut model = cfg.model.clone();
            widgets::sep(ui);
            dirty |= field_row(
                ui,
                tr(lang, "接口地址", "Endpoint"),
                &mut base,
                egui::Id::unique(("ocr-base", selected.id())),
                match selected {
                    OcrProvider::OpenAiCompatible => "https://api.openai.com/v1",
                    OcrProvider::Ollama => "http://127.0.0.1:11434",
                    OcrProvider::Baidu => "https://aip.baidubce.com",
                    OcrProvider::Tencent => "https://ocr.tencentcloudapi.com",
                    OcrProvider::GoogleVision => "https://vision.googleapis.com",
                    OcrProvider::AzureVision => "https://<resource>.cognitiveservices.azure.com",
                    OcrProvider::OcrSpace => "https://api.ocr.space/parse/image",
                    OcrProvider::Apple => "",
                },
                false,
                field_w,
            );
            if matches!(selected, OcrProvider::OpenAiCompatible | OcrProvider::Ollama) {
                widgets::sep(ui);
                dirty |= field_row(
                    ui,
                    tr(lang, "模型", "Model"),
                    &mut model,
                    egui::Id::unique(("ocr-model", selected.id())),
                    if selected == OcrProvider::Ollama {
                        "llava"
                    } else {
                        "gpt-4o-mini"
                    },
                    false,
                    field_w,
                );
            }
            if selected != OcrProvider::Ollama {
                widgets::sep(ui);
                dirty |= field_row(
                    ui,
                    if selected == OcrProvider::Tencent {
                        "SecretId"
                    } else {
                        tr(lang, "API Key", "API Key")
                    },
                    &mut key,
                    egui::Id::unique(("ocr-key", selected.id())),
                    if selected == OcrProvider::Tencent {
                        "AKID…"
                    } else {
                        "API Key"
                    },
                    true,
                    field_w,
                );
            }
            if matches!(selected, OcrProvider::Baidu | OcrProvider::Tencent) {
                widgets::sep(ui);
                dirty |= field_row(
                    ui,
                    if selected == OcrProvider::Baidu {
                        tr(lang, "Secret Key", "Secret Key")
                    } else {
                        "SecretKey"
                    },
                    &mut secret,
                    egui::Id::unique(("ocr-secret", selected.id())),
                    "Secret",
                    true,
                    field_w,
                );
            }
            if selected == OcrProvider::Tencent {
                widgets::sep(ui);
                dirty |= field_row(
                    ui,
                    tr(lang, "地域", "Region"),
                    &mut region,
                    egui::Id::unique(("ocr-region", selected.id())),
                    "ap-guangzhou",
                    false,
                    field_w,
                );
            }
            if dirty {
                if let Some(cfg) = view.settings.ocr_cloud.endpoint_mut(selected) {
                    cfg.base_url = base;
                    cfg.api_key = key;
                    cfg.api_secret = secret;
                    cfg.region = region;
                    cfg.model = model;
                }
                actions.push(SettingsAction::OcrProvider(selected));
            }

        }

        widgets::sep(ui);
        let (status, ok) = if selected == OcrProvider::Apple {
            (tr(lang, "本机识别", "On-device"), true)
        } else {
            let complete_now = view
                .settings
                .ocr_cloud
                .endpoint(selected)
                .map(|c| complete(selected, c))
                .unwrap_or(false);
            (
                if complete_now {
                    tr(lang, "配置完整", "Configured")
                } else {
                    tr(lang, "缺少必填项", "Missing required fields")
                },
                complete_now,
            )
        };
        let (btn_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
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
        widgets::status_pill(
            ui.painter(),
            btn.max.x + 12.0,
            btn.center().y,
            status,
            ok,
        );
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(docs_url(selected, mac)));
        }
    });
}
