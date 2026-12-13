//! 快捷键页：全局/编辑器两组卡片、跨平台键帽、实时冲突检测、重置。

use std::collections::BTreeMap;

use padada_core::i18n::tr;
use padada_core::shortcut::{Action, Trigger};
use padada_core::toolbar::{effective_shortcut, ToolbarItem};
use egui::{Stroke, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

const CAP_W: f32 = 150.0;
const BTN_W: f32 = 64.0;
const GAP: f32 = 8.0;

/// 绑定冲突表：同 chord + 同作用域（全局/编辑器）才算冲突。
pub(crate) fn conflicts(settings: &padada_core::Settings) -> BTreeMap<(String, bool), Vec<Action>> {
    let mut users: BTreeMap<(String, bool), Vec<Action>> = BTreeMap::new();
    for action in Action::ALL {
        if let Some(t) = settings
            .shortcuts
            .get(action.id())
            .and_then(|s| Trigger::parse(s))
        {
            users
                .entry((t.to_id(), action.is_global()))
                .or_default()
                .push(action);
        }
    }
    users
}

pub(super) fn shortcuts(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let mac = view.window_controls_left;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 冲突检测：同一 Trigger 绑定到多个同作用域动作时，所有相关项都标警示。
    let users = conflicts(view.settings);
    let tool_keys: BTreeMap<String, String> = ToolbarItem::ALL
        .iter()
        .filter_map(|item| {
            effective_shortcut(*item, &view.settings.tool_shortcuts)
                .map(|t| (t.to_id(), item.title(lang).to_owned()))
        })
        .collect();
    let conflict_of = |action: &Action| -> Option<Vec<String>> {
        let t = view
            .settings
            .shortcuts
            .get(action.id())
            .and_then(|s| Trigger::parse(s))?;
        let mut others = users
            .get(&(t.to_id(), action.is_global()))
            .map(|list| {
                list.iter()
                    .filter(|a| *a != action)
                    .map(|a| a.name(lang).to_owned())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if let Some(tool) = tool_keys.get(&t.to_id()) {
            others.push(format!("工具：{tool}"));
        }
        if others.is_empty() {
            None
        } else {
            Some(others)
        }
    };

    // 页顶汇总：不依赖 hover/tooltip，录制出新冲突时下一帧即可看到。
    let mut conflict_lines = Vec::new();
    for action in Action::ALL {
        if let Some(others) = conflict_of(&action) {
            let line = format!("{} ↔ {}", action.name(lang), others.join(" / "));
            if !conflict_lines.contains(&line) {
                conflict_lines.push(line);
            }
        }
    }
    if !conflict_lines.is_empty() {
        widgets::card(ui, |ui| {
            ui.colored_label(
                theme::warning_fg(),
                format!(
                    "⚠ {} ({})",
                    tr(
                        lang,
                        "发现快捷键冲突，请调整绑定；冲突键仍可保存，触发时动作键优先",
                        "Shortcut conflicts found; you can still save, the action key wins when triggered",
                    ),
                    conflict_lines.len()
                ),
            );
            for line in &conflict_lines {
                ui.colored_label(theme::warning_fg(), format!("· {line}"));
            }
        });
        ui.add_space(12.0);
    }

    let global: Vec<Action> = Action::ALL.iter().copied().filter(|a| a.is_global()).collect();
    let editor: Vec<Action> = Action::ALL.iter().copied().filter(|a| !a.is_global()).collect();

    shortcuts_card(
        ui,
        tr(lang, "全局快捷键", "Global shortcuts"),
        &global,
        view,
        actions,
        &conflict_of,
        mac,
    );
    ui.add_space(12.0);
    shortcuts_card(
        ui,
        tr(lang, "编辑器内快捷键", "In-editor shortcuts"),
        &editor,
        view,
        actions,
        &conflict_of,
        mac,
    );

    ui.add_space(12.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::button(
            ui,
            tr(lang, "重置全部快捷键", "Reset all shortcuts"),
            widgets::ButtonVariant::Ghost,
            widgets::ButtonSize::Sm,
        )
        .clicked()
        {
            actions.push(SettingsAction::ShortcutsReset);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn shortcuts_card(
    ui: &mut Ui,
    title: &str,
    list: &[Action],
    view: &SettingsView,
    actions: &mut Vec<SettingsAction>,
    conflict_of: &impl Fn(&Action) -> Option<Vec<String>>,
    mac: bool,
) {
    let lang = view.settings.lang;
    widgets::card(ui, |ui| {
        widgets::group_label(ui, title);
        for (i, action) in list.iter().enumerate() {
            if i > 0 {
                widgets::sep(ui);
            }
            let recording = view.recording == Some(*action);
            let bound = view
                .settings
                .shortcuts
                .get(action.id())
                .and_then(|s| Trigger::parse(s));
            let text = if recording {
                tr(lang, "按下快捷键，Esc 取消", "Press keys, Esc to cancel").to_owned()
            } else {
                bound
                    .map(|t| t.label_platform(lang, mac))
                    .unwrap_or_else(|| tr(lang, "未设置", "Not set").to_owned())
            };
            let conflicts = conflict_of(action);
            let dim = bound.is_none() && !recording;

            widgets::row_widget_h(
                ui,
                action.name(lang),
                CAP_W + GAP + BTN_W,
                widgets::ROW_H,
                |ui| {
                    if widgets::button_enabled(
                        ui,
                        tr(lang, "录制", "Record"),
                        widgets::ButtonVariant::Secondary,
                        widgets::ButtonSize::Sm,
                        true,
                    )
                    .clicked()
                    {
                        actions.push(SettingsAction::ShortcutRecord(*action));
                    }
                    let cap = widgets::key_capsule(ui, &text, CAP_W, dim);
                    if conflicts.is_some() {
                        ui.painter().rect_stroke(
                            cap.rect,
                            crate::theme::cr(crate::layout::control::RADIUS),
                            Stroke::new(1.5, theme::warning_fg()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let cap = if let Some(others) = conflicts {
                        cap.on_hover_text(format!(
                            "{} {}",
                            tr(lang, "与以下项冲突（动作键优先）：", "Conflicts with (action key wins):"),
                            others.join(" / ")
                        ))
                    } else {
                        cap
                    };
                    let cap = cap.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if cap.clicked() {
                        actions.push(SettingsAction::ShortcutRecord(*action));
                    }
                    if cap.secondary_clicked() {
                        actions.push(SettingsAction::ShortcutClear(*action));
                    }
                },
            );
            // 录制中需要持续重绘，按键事件才能刷新界面。
            if recording {
                ui.ctx().request_repaint();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use padada_core::Settings;

    #[test]
    fn default_bindings_do_not_conflict_across_scopes() {
        let users = conflicts(&Settings::default());
        // 截图（全局）独占 double:meta；复制默认不再绑定，所以编辑器作用域
        // 不应再出现 CopyToClipboard。作用域隔离仍由其余默认键覆盖。
        let dbl = Trigger::DoubleMod(padada_core::shortcut::MOD_META).to_id();
        let global = users.get(&(dbl.clone(), true)).cloned().unwrap_or_default();
        let editor = users.get(&(dbl, false)).cloned().unwrap_or_default();
        assert!(global.contains(&Action::Capture));
        assert!(!global.contains(&Action::CopyToClipboard));
        assert!(!editor.contains(&Action::CopyToClipboard));
        assert!(global.iter().all(|a| a.is_global()));
        assert!(editor.iter().all(|a| !a.is_global()));
    }

    #[test]
    fn duplicate_global_binding_is_reported() {
        let mut s = Settings::default();
        let dup = s.shortcuts[Action::Capture.id()].clone();
        s.shortcuts.insert(Action::HistoryPanel.id().to_owned(), dup);
        let users = conflicts(&s);
        let dbl = Trigger::parse(&s.shortcuts[Action::Capture.id()]).unwrap().to_id();
        let hit = users.get(&(dbl, true)).unwrap();
        assert!(hit.contains(&Action::Capture) && hit.contains(&Action::HistoryPanel));
    }

    #[test]
    fn conflicts_are_scoped_and_ignore_empty_bindings() {
        let mut s = Settings::default();
        // 同一 double:meta 同时给 Capture（全局）和 CopyToClipboard（编辑器）不算冲突。
        s.shortcuts.insert(Action::CopyToClipboard.id().to_owned(), "double:meta".to_owned());
        let users = conflicts(&s);
        let dbl = Trigger::DoubleMod(padada_core::shortcut::MOD_META).to_id();
        assert_eq!(users.get(&(dbl.clone(), true)).unwrap(), &vec![Action::Capture]);
        assert_eq!(users.get(&(dbl, false)).unwrap(), &vec![Action::CopyToClipboard]);
        // 清空不进入冲突表。
        s.shortcuts.insert(Action::Capture.id().to_owned(), String::new());
        assert!(conflicts(&s).values().all(|v| !v.contains(&Action::Capture)));
    }
}
