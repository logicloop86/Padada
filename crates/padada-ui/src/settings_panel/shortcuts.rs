//! 快捷键页：每个动作一个行块（录制 / 右键清除 / 重置）。

use padada_core::i18n::tr;
use padada_core::shortcut::{Action, Trigger};
use egui::{pos2, vec2, Align, Layout, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

// ---------------------------------------------------------------------------
// 快捷键
// ---------------------------------------------------------------------------

/// 右侧「录制」按钮宽、快捷键胶囊宽、两者之间的间隙，与 padada 实测一致。
/// 快捷键页的行更高：padada 实测行节奏 59px（58 + 1px 分隔线）。
const SC_BLOCK_H: f32 = crate::layout::shortcuts::BLOCK_H;
const SC_BLOCK_GAP: f32 = crate::layout::shortcuts::BLOCK_GAP;
const SC_BTN_W: f32 = 44.0;
const SC_CAP_W: f32 = 108.0;
const SC_GAP: f32 = 8.0;
/// 「录制」按钮右端距卡片右沿（实测按钮 649..692，卡片右 723 → 31；早先按 12 画，按钮宽到 58 且贴到卡边）
const SC_BTN_RIGHT: f32 = 31.0;

pub(super) fn shortcuts(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    // 本页节奏由 row_block 自带（块高 + 间隙），外层 item_spacing 必须清零，
    // 否则 47+12+8 = 67 会把每行往下推，基线全部错位。
    ui.spacing_mut().item_spacing.y = 0.0;

    // 原版快捷键页是**每行一个独立圆角块**（块高 47、间隙 12），
    // 不是"一张大卡 + 分隔线"——那是通用页的形态。容器原语共用 widgets::row_block。
    for action in Action::ALL.iter() {
        widgets::row_block(ui, SC_BLOCK_H, SC_BLOCK_GAP, |ui, rect| {
            // 行块内所有元素同一条中线：真机 47 高块里键帽 105..130（中心 117.5），
            // 块 95..141（中心 118）→ 中线 = 块中心 - 0.5。
            // 以前这里 +TEXT_OPTICAL_DY(3) 是给 `Align2::LEFT_CENTER` 补行盒偏差的，
            // 结果整行比真机低 3~4px；现在全部改墨迹居中，不再需要那个补偿。
            let cy = rect.center().y - 0.5;
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(rect.min.x + widgets::ROW_PAD, cy - 10.0),
                    pos2(rect.max.x - 160.0, cy + 10.0),
                ),
                action.name(lang),
                theme::text_label(),
                theme::text(),
                f32::INFINITY,
            );

            let btn = Rect::from_center_size(
                pos2(rect.max.x - SC_BTN_RIGHT - SC_BTN_W / 2.0, cy),
                vec2(SC_BTN_W, 26.0),
            );
            let cap = Rect::from_center_size(
                pos2(btn.min.x - SC_GAP - SC_CAP_W / 2.0, cy),
                vec2(SC_CAP_W, 26.0),
            );

            let recording = view.recording == Some(*action);
            let bound = view
                .settings
                .shortcuts
                .get(action.id())
                .and_then(|s| Trigger::parse(s));
            let text = if recording {
                tr(lang, "按下快捷键…", "Press keys…").to_string()
            } else {
                bound
                    .map(|t| t.label(lang))
                    .unwrap_or_else(|| tr(lang, "未设置", "Not set").to_string())
            };

            widgets::paint_key_capsule(ui.painter(), cap, &text, bound.is_none() && !recording);
            let cap_resp = ui.interact(
                cap,
                ui.scope_id().with(("sc-cap", action.id())),
                Sense::click(),
            );
            if cap_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }
            if cap_resp.secondary_clicked() {
                actions.push(SettingsAction::ShortcutClear(*action));
            }

            let btn_resp = ui.interact(
                btn,
                ui.scope_id().with(("sc-btn", action.id())),
                Sense::click(),
            );
            widgets::paint_chip(
                ui.painter(),
                btn,
                tr(lang, "录制", "Record"),
                btn_resp.hovered(),
            );
            if btn_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }

            // 录制中需要持续重绘，否则按键来了界面不刷新
            if recording {
                ui.ctx().request_repaint();
            }
        });
    }

    ui.add_space(12.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::chip_button(
            ui,
            tr(lang, "重置为默认", "Reset to defaults"),
            106.0,
        ) {
            actions.push(SettingsAction::ShortcutsReset);
        }
    });
}
