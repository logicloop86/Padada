//! 录制页：格式 / 系统音频 / 麦克风 / 输入设备。

use egui::Ui;
use padada_core::i18n::tr;

use crate::widgets;

use super::{SettingsAction, SettingsView};

/// 录制页（设置第 4 项）。
///
/// 真机结构（padada 1.7.27，760×560 实测）：**一张卡**，四行，分隔线在 140 / 217 / 294。
///   行1 46 高：录制格式 + 宽 153 的下拉
///   行2 77 高：录制系统音频 + 说明 + 开关
///   行3 77 高：录制麦克风 + 说明 + 开关
///   行4 46 高：麦克风输入设备 + 宽 153 的下拉（**麦克风关着时整行禁用**）
/// 行高与文字偏移全走 `layout::recording`，与「文件与输出」页的 41 / 57.5 不通用。
pub(super) fn recording_tab(
    ui: &mut Ui,
    view: &mut SettingsView,
    actions: &mut Vec<SettingsAction>,
) {
    use crate::layout::recording as rl;
    use padada_core::settings::RecordFormat;
    let lang = view.settings.lang;
    let fmt_label = |f: &RecordFormat| -> String {
        match f {
            RecordFormat::Mp4 => "MP4".to_owned(),
            RecordFormat::Gif => "GIF".to_owned(),
            _ => "MP4".to_owned(),
        }
    };
    let save_label = |s: &padada_core::settings::RecordSave| -> String {
        match s {
            padada_core::settings::RecordSave::Auto => {
                tr(lang, "自动保存", "Save automatically").to_owned()
            }
            padada_core::settings::RecordSave::Ask => {
                tr(lang, "录制后询问", "Ask after recording").to_owned()
            }
        }
    };

    let audio_row = |ui: &mut Ui, available: bool, title, detail, unavailable: &str, height, setting: &mut bool| {
        let mut checked = available && *setting;
        let subtitle = if available { detail } else { unavailable };
        if ui
            .add_enabled_ui(available, |ui| {
                widgets::row_toggle_sub(
                    ui,
                    title,
                    subtitle,
                    height,
                    rl::SUB_TITLE_DY,
                    rl::SUB_TEXT_DY,
                    &mut checked,
                )
            })
            .inner
        {
            *setting = checked;
            true
        } else {
            false
        }
    };

    // 用 `card_flat`：本页按真机原始坐标摆（内容从 94 起、行高 46/77/77/46），
    // 用 `card` 会因描边内缩整体 +1px，导致开关/下拉这些居中控件偏低。
    widgets::card_flat(ui, |ui| {
        // ---- 行1：录制格式 ----
        let f = view.settings.record_format;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "录制保存方式", "Save after recording"),
            rl::SELECT_W,
            rl::ROW_H1,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "rec-format",
                    rl::SELECT_W,
                    &f,
                    &RecordFormat::ALL,
                    fmt_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.record_format = next;
            actions.push(SettingsAction::RecordFormat(next));
        }
        widgets::sep_at(ui, -1.0);
        let sv = view.settings.record_save;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "保存方式", "Save method"),
            rl::SELECT_W,
            rl::ROW_H1,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "rec-save",
                    rl::SELECT_W,
                    &sv,
                    &padada_core::settings::RecordSave::ALL,
                    save_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.record_save = next;
            actions.push(SettingsAction::RecordSave(next));
        }
        widgets::sep_at(ui, -1.0);
        let gif = view.settings.record_format == RecordFormat::Gif;

        if gif {
            let fps = view.settings.record_gif_fps;
            if let Some(next) = widgets::row_widget_h(
                ui,
                tr(lang, "GIF 帧率", "GIF frame rate"),
                rl::SELECT_W,
                rl::ROW_H1,
                |ui| {
                    widgets::popup_choice(
                        ui,
                        "rec-gif-fps",
                        rl::SELECT_W,
                        &fps,
                        &[5u32, 10, 15],
                        |v| format!("{v} fps"),
                        None,
                    )
                    .and_then(|p| match p {
                        widgets::Pick::Item(v) => Some(v),
                        widgets::Pick::Footer => None,
                    })
                },
            ) {
                view.settings.record_gif_fps = next;
                actions.push(SettingsAction::RecordGifFps(next));
            }
            widgets::sep_at(ui, -1.0);
        }

        // ---- 行2：录制系统音频 ----
        if audio_row(
            ui,
            view.record_system_audio_available && !gif,
            tr(lang, "录制系统音频", "Record system audio"),
            if gif {
                tr(lang, "GIF 不支持音频", "GIF does not support audio")
            } else {
                tr(
                    lang,
                    "录屏时捕获应用和系统声音，下次录制生效",
                    "Capture app and system sound; applies to the next recording",
                )
            },
            if gif {
                tr(lang, "GIF 不支持音频", "GIF does not support audio")
            } else {
                tr(lang, "当前系统暂不可用", "Unavailable on this system")
            },
            rl::ROW_H2,
            &mut view.settings.record_system_audio,
        ) {
            actions.push(SettingsAction::RecordSystemAudio(
                view.settings.record_system_audio,
            ));
        }
        widgets::sep_at(ui, -1.0);

        // ---- 行3：录制麦克风 ----
        if audio_row(
            ui,
            view.record_microphone_available && !gif,
            tr(lang, "录制麦克风", "Record microphone"),
            if gif {
                tr(lang, "GIF 不支持音频", "GIF does not support audio")
            } else {
                tr(
                    lang,
                    "录屏时捕获你的声音，下次录制生效",
                    "Capture your voice; applies to the next recording",
                )
            },
            if gif {
                tr(lang, "GIF 不支持音频", "GIF does not support audio")
            } else {
                tr(lang, "当前系统暂不可用", "Unavailable on this system")
            },
            rl::ROW_H3,
            &mut view.settings.record_mic,
        ) {
            actions.push(SettingsAction::RecordMic(view.settings.record_mic));
        }
        widgets::sep(ui);

        // ---- 行4：麦克风输入设备（麦克风关着时整行禁用）----
        let mic_on = !gif && view.record_microphone_available && view.settings.record_mic;
        let cur = view.settings.mic_device.clone();
        let cur_label = match &cur {
            None => tr(lang, "系统默认", "System default").to_owned(),
            Some(name) => name.clone(),
        };
        if mic_on {
            // 可选设备由 app 层注入（平台层枚举）；「系统默认」永远在第一项。
            let mut items: Vec<Option<String>> = vec![None];
            items.extend(view.mic_devices.iter().cloned().map(Some));
            let picked = widgets::row_widget_h(
                ui,
                tr(lang, "麦克风输入设备", "Microphone input"),
                rl::SELECT_W + 56.0,
                rl::ROW_H4,
                |ui| {
                    if widgets::button(
                        ui,
                        tr(lang, "刷新", "Refresh"),
                        widgets::ButtonVariant::Secondary,
                        widgets::ButtonSize::Sm,
                    )
                    .clicked()
                    {
                        actions.push(SettingsAction::RefreshMicDevices);
                    }
                    widgets::popup_choice(
                        ui,
                        "rec-mic-device",
                        rl::SELECT_W,
                        &cur,
                        &items,
                        |o| match o {
                            None => tr(lang, "系统默认", "System default").to_owned(),
                            Some(n) => n.clone(),
                        },
                        None,
                    )
                    .and_then(|p| match p {
                        widgets::Pick::Item(v) => Some(v),
                        widgets::Pick::Footer => None,
                    })
                },
            );
            if let Some(next) = picked {
                view.settings.mic_device = next.clone();
                actions.push(SettingsAction::MicDevice(next));
            }
        } else {
            widgets::row_widget_off(
                ui,
                tr(lang, "麦克风输入设备", "Microphone input"),
                rl::SELECT_W,
                rl::ROW_H4,
                |ui| widgets::popup_choice_off(ui, rl::SELECT_W, &cur_label),
            );
        }
    });
}
