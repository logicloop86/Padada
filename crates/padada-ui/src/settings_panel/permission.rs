//! 权限页：三行授权状态导航。

use padada_core::PermissionKind;
use egui::Ui;

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

/// 「权限」页：一张卡片装三行导航，点任一行跳到系统设置对应面板。
///
/// 徽章配色用 `theme::badge_ok_*` / `badge_warn_*`，换肤时跟着皮肤走；
/// 文案与顺序全部来自 `padada_core::PermissionKind`，UI 这里不硬编码任何一项。
pub(super) fn permission_tab(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    widgets::card(ui, |ui| {
        for (i, kind) in PermissionKind::ALL.iter().enumerate() {
            let state = view.permissions[i];
            let badge = state.badge(lang).map(|text| {
                if state.is_ok() {
                    (text, theme::badge_ok_fg(), theme::badge_ok_bg())
                } else {
                    (text, theme::badge_warn_fg(), theme::badge_warn_bg())
                }
            });
            let last = i + 1 == PermissionKind::ALL.len();
            let h = crate::layout::row::PERMISSION_HS[i];
            let dy = crate::layout::row::PERMISSION_DY[i];
            let resp = widgets::row_link(
                ui,
                h,
                dy,
                kind.title(lang),
                kind.subtitle(lang),
                badge,
                !last,
            );
            if resp.clicked() {
                actions.push(SettingsAction::OpenPermission(*kind));
            }
        }
    });
}
