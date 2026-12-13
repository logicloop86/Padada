//! 文件与输出页：保存路径 / 截图质量 / 文件名规则。

use padada_core::i18n::tr;
use egui::Ui;

use crate::widgets;

use super::{SettingsAction, SettingsView};

pub(super) fn files_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let pick = tr(lang, "选择", "Choose");
    let reveal = tr(lang, "显示", "Show");

    // 本页三张卡都比其它页窄 17px（真机右沿 706）
    let card_w = crate::layout::grid::card_width(ui.available_width());
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "保存路径", "Save location"));
        widgets::sep(ui);
        if let Some(a) = widgets::row_path(
            ui,
            tr(lang, "截图保存路径", "Screenshot folder"),
            view.save_dir_label,
            pick,
            reveal,
        ) {
            actions.push(match a {
                widgets::PathAction::Pick => SettingsAction::PickSaveDir,
                widgets::PathAction::Reveal => SettingsAction::RevealSaveDir,
            });
        }
        widgets::sep(ui);
        if let Some(a) = widgets::row_path(
            ui,
            tr(lang, "录制保存路径", "Recording folder"),
            view.record_dir_label,
            pick,
            reveal,
        ) {
            actions.push(match a {
                widgets::PathAction::Pick => SettingsAction::PickRecordDir,
                widgets::PathAction::Reveal => SettingsAction::RevealRecordDir,
            });
        }
        widgets::sep(ui);
        if widgets::row_toggle_h(
            ui,
            tr(lang, "询问保存位置", "Ask where to save"),
            None,
            crate::layout::files::TOGGLE_H,
            &mut view.settings.ask_save_path,
        ) {
            actions.push(SettingsAction::AskSavePath(view.settings.ask_save_path));
        }
        widgets::sep(ui);
        let reveal_title = if view.window_controls_left {
            tr(lang, "在 Finder 中显示", "Show in Finder")
        } else {
            tr(lang, "在文件资源管理器中显示", "Show in File Explorer")
        };
        if widgets::row_toggle_h(
            ui,
            reveal_title,
            None,
            crate::layout::files::TOGGLE_H,
            &mut view.settings.show_in_finder,
        ) {
            actions.push(SettingsAction::ShowInFinder(
                view.settings.show_in_finder,
            ));
        }
    });

    // 卡2「截图质量」：上传 / 保存到文件 / 复制到剪贴板，各一个「原图/压缩」下拉。
    const Q_W: f32 = 139.0;
    let q_label = |q: &padada_core::settings::OutputQuality| -> String {
        match q {
            padada_core::settings::OutputQuality::Original => tr(lang, "原图", "Original"),
            padada_core::settings::OutputQuality::Compressed => tr(lang, "压缩", "Compressed"),
        }
        .to_owned()
    };
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "截图质量", "Image quality"));
        widgets::sep(ui);
        let q = view.settings.quality_upload;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "上传", "Upload"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-upload",
                    Q_W,
                    &q,
                    &padada_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_upload = next;
            actions.push(SettingsAction::QualityUpload(next));
        }
        widgets::sep(ui);
        let q = view.settings.quality_save;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "保存到文件", "Save to file"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-save",
                    Q_W,
                    &q,
                    &padada_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_save = next;
            actions.push(SettingsAction::QualitySave(next));
        }
        widgets::sep(ui);
        let q = view.settings.quality_clipboard;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "复制到剪贴板", "Copy to clipboard"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-clip",
                    Q_W,
                    &q,
                    &padada_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_clipboard = next;
            actions.push(SettingsAction::QualityClipboard(next));
        }
        widgets::sep(ui);
        let row = widgets::SliderRow {
            title: tr(lang, "JPEG 质量", "JPEG quality"),
            value: view.settings.jpeg_quality as f32,
            range: (1.0, 100.0),
            filled: true,
            ticks: crate::slider::Ticks::default_metrics(),
            h: 58.0,
            title_dy: 6.0,
            slider_dy: 30.0,
            id: "files-jpeg-quality",
        };
        let (changed, v) = row.show(ui);
        if changed {
            let q = (v.round() as u8).clamp(1, 100);
            view.settings.jpeg_quality = q;
            actions.push(SettingsAction::JpegQuality(q));
        }
        widgets::sep(ui);
        let row = widgets::SliderRow {
            title: tr(lang, "PNG 压缩等级", "PNG compression"),
            value: view.settings.png_compression as f32,
            range: (0.0, 9.0),
            filled: false,
            ticks: crate::slider::Ticks::default_metrics(),
            h: 58.0,
            title_dy: 6.0,
            slider_dy: 30.0,
            id: "files-png-compression",
        };
        let (changed, v) = row.show(ui);
        if changed {
            let q = (v.round() as u8).min(9);
            view.settings.png_compression = q;
            actions.push(SettingsAction::PngCompression(q));
        }
    });

    // 卡3「文件名规则」：预设下拉 + 图片/录制模板输入框 + 变量胶囊。
    // 真机行为（AX 实测）：选预设会同时改写两个模板；手改模板则预设自动变「自定义」；
    // 「恢复默认」等价于选「简短」。扩展名不在模板里，保存时自动补。
    let preset_name = |p: &padada_core::settings::NamePreset| -> String {
        match p {
            padada_core::settings::NamePreset::Custom => tr(lang, "自定义", "Custom"),
            padada_core::settings::NamePreset::Short => tr(lang, "简短", "Short"),
            padada_core::settings::NamePreset::ShortLink => tr(lang, "超短链接", "Tiny link"),
            padada_core::settings::NamePreset::Unique => tr(lang, "防重名", "Unique"),
            padada_core::settings::NamePreset::DailyCount => tr(lang, "每日计数", "Daily count"),
        }
        .to_owned()
    };
    // 「恢复默认」不是一个枚举值，而是选完就落成「简短」的动作，故不进 ALL 列表。
    let preset = view.settings.name_preset;
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "文件名规则", "File naming"));
        widgets::sep(ui);
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "预设", "Preset"),
            crate::layout::files::PRESET_W,
            crate::layout::files::ROW_H,
            |ui| {
                let reset = tr(lang, "恢复默认", "Restore defaults").to_owned();
                widgets::popup_choice(
                    ui,
                    "files-preset",
                    crate::layout::files::PRESET_W,
                    &preset,
                    &padada_core::settings::NamePreset::ALL,
                    preset_name,
                    Some(&reset),
                )
            },
        ) {
            // 「恢复默认」在真机上等价于选「简短」（选完下拉标签就显示「简短」）。
            let next = match next {
                widgets::Pick::Item(p) => p,
                widgets::Pick::Footer => padada_core::settings::NamePreset::Short,
            };
            view.settings.name_preset = next;
            if let Some((img, rec)) = next.templates() {
                view.settings.image_template = img.to_owned();
                view.settings.record_template = rec.to_owned();
            }
            actions.push(SettingsAction::FileNaming);
        }
        widgets::sep(ui);

        let (img_changed, img_focus) = widgets::row_template(
            ui,
            tr(lang, "图片", "Image"),
            "png",
            "files-img",
            &mut view.settings.image_template,
            view.naming,
            crate::layout::files::ROW_INPUT_H,
        );
        widgets::sep(ui);
        let (rec_changed, rec_focus) = widgets::row_template(
            ui,
            tr(lang, "录制", "Recording"),
            "mp4",
            "files-rec",
            &mut view.settings.record_template,
            view.naming_record,
            crate::layout::files::ROW_INPUT_H,
        );
        if img_focus {
            *view.naming_target = 0;
        } else if rec_focus {
            *view.naming_target = 1;
        }
        if img_changed || rec_changed {
            view.settings.name_preset = padada_core::settings::NamePreset::detect(
                &view.settings.image_template,
                &view.settings.record_template,
            );
            actions.push(SettingsAction::FileNaming);
        }
        widgets::sep(ui);

        let vars: [(&'static str, String); 5] = [
            (padada_core::naming::VAR_DATE, tr(lang, "日期", "Date").to_owned()),
            (padada_core::naming::VAR_TIME, tr(lang, "时间", "Time").to_owned()),
            (padada_core::naming::VAR_DAILY, tr(lang, "每日编号", "Daily").to_owned()),
            (padada_core::naming::VAR_RAND, tr(lang, "随机码", "Random").to_owned()),
            (padada_core::naming::VAR_SIZE, tr(lang, "尺寸", "Size").to_owned()),
        ];
        let refs: Vec<(&'static str, &str)> = vars.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let target_name = if *view.naming_target == 0 {
            tr(lang, "图片模板", "image template")
        } else {
            tr(lang, "录制模板", "recording template")
        };
        let vars_title = format!("{}（{}：{}）", tr(lang, "变量", "Variables"), tr(lang, "插入到", "for"), target_name);
        if let Some(var) = widgets::row_chips(
            ui,
            &vars_title,
            &refs,
            crate::layout::files::ROW_VAR_H,
        ) {
            let target = if *view.naming_target == 0 {
                &mut view.settings.image_template
            } else {
                &mut view.settings.record_template
            };
            target.push_str(var);
            view.settings.name_preset = padada_core::settings::NamePreset::detect(
                &view.settings.image_template,
                &view.settings.record_template,
            );
            actions.push(SettingsAction::FileNaming);
        }
    });

    // 卡4「店铺水印」：开关 + 文字 / 图片 + 位置 + 不透明度 + 边距。
    // 参数只在导出/复制时叠加，不写进标注模型；编辑器预览走同一套几何。
    let pos_label = |p: &padada_core::watermark::WatermarkPosition| -> String {
        p.label(lang).to_owned()
    };
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "店铺水印", "Shop watermark"));
        widgets::sep(ui);
        if widgets::row_toggle_h(
            ui,
            tr(lang, "启用店铺水印", "Enable watermark"),
            None,
            crate::layout::files::TOGGLE_H,
            &mut view.settings.watermark.enabled,
        ) {
            actions.push(SettingsAction::WatermarkChanged);
        }
        widgets::sep(ui);
        let changed = widgets::row_widget_h(
            ui,
            tr(lang, "水印文字", "Watermark text"),
            200.0,
            crate::layout::files::ROW_H,
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut view.settings.watermark.text)
                        .desired_width(200.0)
                        .hint_text(tr(lang, "例如：我的店铺", "e.g. My shop")),
                )
                .changed()
            },
        );
        if changed {
            actions.push(SettingsAction::WatermarkChanged);
        }
        widgets::sep(ui);
        let file_name = std::path::Path::new(&view.settings.watermark.image_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty());
        widgets::row_widget_h(
            ui,
            tr(lang, "水印图片", "Watermark image"),
            200.0,
            crate::layout::files::ROW_H,
            |ui| {
                if widgets::button_enabled(
                    ui,
                    tr(lang, "选择图片", "Choose image"),
                    widgets::ButtonVariant::Secondary,
                    widgets::ButtonSize::Sm,
                    true,
                )
                .clicked()
                {
                    actions.push(SettingsAction::PickWatermarkImage);
                }
                ui.label(
                    egui::RichText::new(
                        file_name
                            .clone()
                            .unwrap_or_else(|| tr(lang, "未选择", "None").to_owned()),
                    )
                    .size(12.0)
                    .color(crate::theme::text_secondary()),
                );
            },
        );
        widgets::sep(ui);
        let position = view.settings.watermark.position;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "位置", "Position"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-watermark-pos",
                    Q_W,
                    &position,
                    &padada_core::watermark::WatermarkPosition::ALL,
                    pos_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.watermark.position = next;
            actions.push(SettingsAction::WatermarkChanged);
        }
        widgets::sep(ui);
        let row = widgets::SliderRow {
            title: tr(lang, "不透明度", "Opacity"),
            value: view.settings.watermark.opacity as f32,
            range: (0.0, 100.0),
            filled: true,
            ticks: crate::slider::Ticks::default_metrics(),
            h: 58.0,
            title_dy: 6.0,
            slider_dy: 30.0,
            id: "files-watermark-opacity",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.watermark.opacity = (v.round() as u8).min(100);
            actions.push(SettingsAction::WatermarkChanged);
        }
        widgets::sep(ui);
        let row = widgets::SliderRow {
            title: tr(lang, "边距", "Margin"),
            value: view.settings.watermark.margin as f32,
            range: (0.0, 160.0),
            filled: false,
            ticks: crate::slider::Ticks::default_metrics(),
            h: 58.0,
            title_dy: 6.0,
            slider_dy: 30.0,
            id: "files-watermark-margin",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.watermark.margin = v.round().clamp(0.0, 160.0) as u32;
            actions.push(SettingsAction::WatermarkChanged);
        }
    });
}
