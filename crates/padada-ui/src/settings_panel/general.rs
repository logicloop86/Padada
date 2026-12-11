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
        if widgets::row_toggle(
            ui,
            tr(lang, "显示菜单栏图标", "Show menu bar icon"),
            None,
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

        // Windows 专属：UIPI 会挡住非提权进程对提权前台窗口的按键观察，
        // 「任务管理器上双击 Ctrl 没反应」只能靠以管理员身份运行解决。
        // 默认不自动提权（避免每次启动弹 UAC），这里给一个手动入口。
        if view.elevation_supported {
            widgets::sep(ui);
            let mut on = view.elevated;
            let subtitle = if view.elevated {
                tr(
                    lang,
                    "已提权：任务管理器等窗口在前台时，快捷键也能生效",
                    "Elevated: shortcuts work while Task Manager is in front",
                )
            } else {
                tr(
                    lang,
                    "前台是管理员窗口时，全局快捷键需要管理员权限",
                    "Needed for shortcuts while Task Manager is in front",
                )
            };
            if widgets::row_toggle(
                ui,
                tr(lang, "以管理员身份运行", "Run as administrator"),
                Some(subtitle),
                &mut on,
            ) {
                actions.push(SettingsAction::RelaunchElevated);
            }
        }
    });
}
