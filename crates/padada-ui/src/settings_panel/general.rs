//! 通用页：语言、菜单栏图标、开机自启、复制提示。

use padada_core::i18n::tr;
use padada_core::Lang;
use egui::Ui;

use crate::widgets;

use super::{SettingsAction, SettingsView};

// ---------------------------------------------------------------------------
// 通用
// ---------------------------------------------------------------------------

pub(super) fn general(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;

    widgets::card(ui, |ui| {
        // 外观主题（Q7）：跟随系统 / 浅色 / 深色，实时热切换。
        let pref = view.settings.theme;
        let mut picked_pref = None;
        widgets::row_widget(
            ui,
            tr(lang, "外观主题", "Appearance"),
            228.0,
            |ui| {
                let items = [
                    (padada_core::ThemePref::Dark, tr(lang, "深色", "Dark")),
                    (padada_core::ThemePref::Light, tr(lang, "浅色", "Light")),
                    (padada_core::ThemePref::System, tr(lang, "跟随系统", "System")),
                ];
                let labels: Vec<&str> = items.iter().map(|(_, l)| *l).collect();
                let selected = items.iter().position(|(t, _)| *t == pref).unwrap_or(0);
                if let Some(idx) = widgets::segmented(ui, "theme-seg", &labels, selected) {
                    picked_pref = Some(items[idx].0);
                }
            },
        );
        if let Some(theme) = picked_pref {
            view.settings.theme = theme;
            actions.push(SettingsAction::Theme(theme));
        }

        widgets::sep(ui);
        // 语言
        let picked = view.settings.lang;
        // 卡片首行：真机首行 48 高，中间行 37（见 layout::row::FIRST_EXTRA）
        if let Some(next) = widgets::row_widget_extra(
            ui,
            tr(lang, "语言", "Language"),
            98.0,
            widgets::ROW_FIRST_EXTRA,
            |ui| {
                widgets::popup_choice(ui, "settings-lang", 98.0, &picked, &Lang::all(), |l| {
                    l.label().to_owned()
                }, None)
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.lang = next;
            actions.push(SettingsAction::Lang(next));
        }

        widgets::sep(ui);
        let tray_title = if view.window_controls_left {
            tr(lang, "显示菜单栏图标", "Show menu bar icon")
        } else {
            tr(lang, "显示系统托盘图标", "Show system tray icon")
        };
        let tray_sub = (!view.window_controls_left).then(|| {
            tr(
                lang,
                "Win11 的托盘图标可能收在「^」溢出区，可拖出固定到任务栏",
                "On Windows 11 the tray icon may sit in the ^ overflow; drag it out to pin it",
            )
        });
        if widgets::row_toggle(
            ui,
            tray_title,
            tray_sub,
            &mut view.settings.show_menu_bar_icon,
        ) {
            actions.push(SettingsAction::ShowMenuBarIcon(
                view.settings.show_menu_bar_icon,
            ));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "开机自动启动", "Launch at login"),
            None,
            &mut view.settings.auto_start,
        ) {
            actions.push(SettingsAction::AutoStart(view.settings.auto_start));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "复制成功后显示提示", "Show toast after copying"),
            Some(tr(
                lang,
                "关闭后不再弹出已添加到剪贴板的提示，错误提示不受影响",
                "When off, the \"copied to clipboard\" toast is hidden; error toasts still show",
            )),
            &mut view.settings.copy_toast,
        ) {
            actions.push(SettingsAction::CopyToast(view.settings.copy_toast));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "启动时检查更新", "Check for updates at startup"),
            Some(tr(lang, "24 小时内最多检查一次", "At most once every 24 hours")),
            &mut view.settings.update_check,
        ) {
            actions.push(SettingsAction::SetUpdateCheck(view.settings.update_check));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(
                lang,
                "自动下载更新",
                "Download updates automatically",
            ),
            Some(tr(
                lang,
                "发现新版本后后台下载，下载完成可立即重启或下次退出时自动安装",
                "Downloads in the background; install now or on next quit",
            )),
            &mut view.settings.auto_download_update,
        ) {
            actions.push(SettingsAction::SetAutoDownload(
                view.settings.auto_download_update,
            ));
        }

        widgets::sep(ui);
        let src = view.settings.update_source;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "更新源", "Update source"),
            220.0,
            widgets::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "update-source",
                    220.0,
                    &src,
                    &padada_core::update::UpdateSource::ALL,
                    |s| s.label(lang).to_owned(),
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.update_source = next;
            actions.push(SettingsAction::SetUpdateSource(next));
        }
    });
}
