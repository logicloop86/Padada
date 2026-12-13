//! 截图与贴图页：倒计时、窗口阴影、投影大小、贴图跨桌面。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};
use crate::widgets;

use super::{SettingsAction, SettingsView};

// ---------------------------------------------------------------------------
// 截图与贴图
// ---------------------------------------------------------------------------

/// 本页（真机 760×560）三张卡片的静态布局。
///
/// 所有纵向位置来自 `layout::capture` 的实测常量，**不放行内魔数**：
/// 上一版把 dy 写在页面里，改一处凹陷就整体错位。
pub(super) fn capture_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::layout::capture as c;
    let lang = view.settings.lang;
    // Step 1 起全站卡片统一 grid::card_width（上限 620），不再为滚动条单独收窄。
    // 本页插图仍按旧 14pt 内缩绘制；卡片变宽后插图右侧多出约 18pt 留白，
    // 属 Step 3/4 页面重做范围。
    let card_w = crate::layout::grid::card_width(ui.available_width());
    ui.spacing_mut().item_spacing.y = 0.0;

    // ================= 卡片 1：倒计时秒数 =================
    let card1 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C1_H));
    ui.allocate_rect(card1, Sense::hover());
    widgets::paint_card(ui.painter(), card1, crate::layout::grid::RADIUS_LG);
    let inner = Rect::from_min_max(
        pos2(card1.left() + c::PAD, card1.top()),
        pos2(card1.right() - c::PAD, card1.bottom()),
    );

    let head = Rect::from_center_size(
        pos2(inner.center().x, card1.top() + c::C1_HEAD_DY),
        vec2(inner.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        head,
        tr(lang, "倒计时秒数", "Countdown"),
        theme::text_body_medium(),
        theme::text(),
        inner.width(),
    );
    let secs_txt = format!("{}{}", view.settings.countdown_secs, tr(lang, "秒", "s"));
    widgets::text_ink_right(
        ui.painter(),
        head,
        &secs_txt,
        theme::text_body_medium(),
        theme::text(),
        inner.width(),
    );

    let s1 = Rect::from_min_size(
        pos2(inner.left(), card1.top() + c::C1_SLIDER_DY - crate::slider::H / 2.0),
        vec2(inner.width(), crate::slider::H),
    );
    let mut secs = view.settings.countdown_secs as f32;
    let (_, secs_changed) = crate::slider::show_in_opts(
        ui,
        "countdown-slider",
        s1,
        &mut secs,
        (3.0, 60.0),
        crate::slider::Options {
            filled: false,
            ticks: Some(crate::slider::Ticks::default_metrics()),
        },
    );
    if secs_changed {
        view.settings.countdown_secs = secs as u32;
        actions.push(SettingsAction::CountdownSecs(secs as u32));
    }

    let hint1 = Rect::from_center_size(
        pos2(inner.center().x, card1.top() + c::C1_HINT_DY),
        vec2(inner.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        hint1,
        if view.window_controls_left {
            tr(
                lang,
                "按住 ⌥ Option 后双击 ⌘ 或按截图快捷键，先弹出倒计时再截图，按 Esc 取消",
                "Hold ⌥ and double-press ⌘ (or use the capture shortcut) to start a countdown; press Esc to cancel",
            )
        } else {
            tr(
                lang,
                "按住 Alt 后双击 Ctrl 或按截图快捷键，先弹出倒计时再截图，按 Esc 取消",
                "Hold Alt and double-press Ctrl (or use the capture shortcut) to start a countdown; press Esc to cancel",
            )
        },
        // 真机这行说明墨迹 380 宽（中文 24 字），text_sub(11.5) 会排到 401 宽
        theme::text_caption(),
        theme::text_dim(),
        inner.width(),
    );

    ui.add_space(c::CARD_GAP);

    // ================= 卡片 2：窗口截图阴影 + 投影大小 =================
    let card2 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C2_H));
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_card(ui.painter(), card2, crate::layout::grid::RADIUS_LG);
    let inner2 = Rect::from_min_max(
        pos2(card2.left() + c::PAD, card2.top()),
        pos2(card2.right() - c::PAD, card2.bottom()),
    );

    // 标题 + 大号开关
    let h2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_HEAD_DY),
        vec2(inner2.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h2,
        tr(lang, "窗口截图阴影", "Window shadow"),
        theme::text_body_medium(),
        theme::text(),
        inner2.width(),
    );
    let sw2 = Rect::from_center_size(
        pos2(inner2.right() - crate::widgets::TOGGLE_W / 2.0, card2.top() + c::TOGGLE_DY),
        vec2(crate::widgets::TOGGLE_W, crate::widgets::TOGGLE_H),
    );
    if widgets::toggle_at(ui, sw2, "window-shadow", &mut view.settings.window_shadow) {
        actions.push(SettingsAction::WindowShadow(view.settings.window_shadow));
    }

    let sub2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_SUB_DY),
        vec2(inner2.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        sub2,
        tr(
            lang,
            "点选窗口截图时自动裁出圆角，并加上柔和投影",
            "Rounded corners and a soft drop shadow are applied to window captures",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner2.width(),
    );

    let sep_y = card2.top() + c::C2_SEP_DY;
    ui.painter().line_segment(
        [pos2(inner2.left(), sep_y), pos2(inner2.right(), sep_y)],
        Stroke::new(1.0, theme::row_sep()),
    );

    let h3 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_SIZE_DY),
        vec2(inner2.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h3,
        tr(lang, "投影大小", "Shadow size"),
        theme::text_body_medium(),
        theme::text(),
        inner2.width(),
    );
    let size_txt = format!("{}", view.settings.shadow_size);
    widgets::text_ink_right(
        ui.painter(),
        h3,
        &size_txt,
        theme::text_body_medium(),
        theme::text(),
        inner2.width(),
    );

    let s2 = Rect::from_min_size(
        pos2(inner2.left(), card2.top() + c::C2_SLIDER_DY - crate::slider::H / 2.0),
        vec2(inner2.width(), crate::slider::H),
    );
    let mut shadow = view.settings.shadow_size as f32;
    let shadow_changed = ui
        .add_enabled_ui(view.settings.window_shadow, |ui| {
            let (_, changed) = crate::slider::show_in_opts(
                ui,
                "shadow-slider",
                s2,
                &mut shadow,
                (1.0, 70.0),
                crate::slider::Options::default(),
            );
            changed
        })
        .inner;
    if shadow_changed {
        view.settings.shadow_size = shadow as u32;
        actions.push(SettingsAction::ShadowSize(shadow as u32));
    }

    // 预览插图
    // 插图的左右缩进是 **14**（旧真机 x 286..692，卡左 272/卡右 706；外沿已统一 724），
    // 不是正文行用的 16；用 inner2 会让插图比真机每侧宽 2px、还溢出卡右沿。
    let pv = Rect::from_min_size(
        pos2(card2.left() + c::PREVIEW_PAD, card2.top() + c::C2_PREVIEW_TOP),
        vec2(card2.width() - c::PREVIEW_PAD * 2.0, c::C2_PREVIEW_H),
    );
    paint_shadow_preview(
        ui.painter(),
        pv,
        view.settings.window_shadow,
        view.settings.shadow_size,
        view.window_controls_left,
    );

    let hint2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_HINT_DY),
        vec2(inner2.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        hint2,
        tr(
            lang,
            "数值越大投影越柔和、扩散越远，窗口看起来悬浮得越高",
            "Higher values make the shadow softer and wider, so the window appears to float higher",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner2.width(),
    );

    ui.add_space(c::CARD_GAP);

    // ================= 卡片 3：贴图跨桌面显示 =================
    let card3 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C3_H));
    ui.allocate_rect(card3, Sense::hover());
    widgets::paint_card(ui.painter(), card3, crate::layout::grid::RADIUS_LG);
    let inner3 = Rect::from_min_max(
        pos2(card3.left() + c::PAD, card3.top()),
        pos2(card3.right() - c::PAD, card3.bottom()),
    );
    let h4 = Rect::from_center_size(
        pos2(inner3.center().x, card3.top() + c::C3_HEAD_DY),
        vec2(inner3.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h4,
        tr(lang, "贴图跨桌面显示", "Show pins on all desktops"),
        theme::text_body_medium(),
        theme::text(),
        inner3.width(),
    );
    let sw3 = Rect::from_center_size(
        pos2(inner3.right() - crate::widgets::TOGGLE_W / 2.0, card3.top() + c::TOGGLE_DY),
        vec2(crate::widgets::TOGGLE_W, crate::widgets::TOGGLE_H),
    );
    if widgets::toggle_at(ui, sw3, "pin-all-spaces", &mut view.settings.pin_all_spaces) {
        actions.push(SettingsAction::PinAllSpaces(view.settings.pin_all_spaces));
    }
    let sub3 = Rect::from_center_size(
        pos2(inner3.center().x, card3.top() + c::C3_SUB_DY),
        vec2(inner3.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        sub3,
        tr(
            lang,
            if view.window_controls_left {
                "开启后新贴图会出现在所有桌面与全屏空间"
            } else {
                "开启后新贴图会出现在所有虚拟桌面"
            },
            "New pins will appear on every desktop and full-screen space",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner3.width(),
    );
}
/// 投影预览插图：浅色渐变底 + 一枚带柔和投影的小窗口。
///
/// 关掉「窗口截图阴影」时只去掉投影，圆角与标题栏保留 —— 与开关联动，这也是真机行为。
fn paint_shadow_preview(
    p: &egui::Painter,
    rect: Rect,
    shadow_on: bool,
    shadow_size: u32,
    mac: bool,
) {
    use crate::layout::capture as c;
    widgets::paint_vertical_gradient(
        p,
        rect,
        theme::capture_preview_top(),
        theme::capture_preview_bottom(),
    );
    // 真机插图的四个角是圆的（半径约 6），直接画渐变会得到直角块，
    // 一眼就和右边那条"贴边的方块"不同。和侧栏同一套做法：先铺直角渐变，
    // 再用卡片底色把四个角削圆。
    widgets::paint_corner_arcs(p, rect, c::PREVIEW_RADIUS as f32, theme::card_bg());
    // 窗口在预览框内水平居中（Step 3：卡片变宽后不再沿用固定左偏）。
    let win = Rect::from_min_size(
        pos2(
            rect.center().x - c::WIN_W / 2.0,
            rect.min.y + c::WIN_Y,
        ),
        vec2(c::WIN_W, c::WIN_H),
    );
    // 注意：开关只控制**投影**，圆角与标题栏始终存在（真机实测关闭后窗口仍是圆角带红绿灯）
    let radius = c::WIN_RADIUS;

    if shadow_on {
        // 投影随「投影大小」实时变化：以 22 为基准缩放扩散距离，alpha 同步。
        let scale = (shadow_size.max(1) as f32 / 22.0).clamp(0.15, 3.2);
        for k in 0..8u8 {
            let grow = (1.0 + k as f32 * 2.2) * scale;
            let alpha = (40u8.saturating_sub(k * 5) as f32 * scale.min(1.6)).min(70.0) as u8;
            // 真机的投影主要**向下**扩散，两侧只有一点点：直接 expand 会在左边留下一条暗边
            let r = Rect::from_min_max(
                pos2(win.left() - grow * 0.35, win.top() + grow * 0.25),
                pos2(win.right() + grow * 0.35, win.bottom() + grow),
            );
            p.rect_filled(
                r,
                cr((radius as f32 + grow) as u8),
                theme::capture_preview_shadow(alpha),
            );
        }
    }
    p.rect_filled(win, cr(radius), theme::capture_preview_window());
    // 标题栏：只削上两角，底色比内容区灰一档（真机 #F1F1F1，没有分隔线）
    {
        let bar = Rect::from_min_size(win.min, vec2(win.width(), c::WIN_BAR_H));
        p.rect_filled(
            bar,
            egui::CornerRadius {
                nw: radius,
                ne: radius,
                sw: 0,
                se: 0,
            },
            theme::capture_preview_bar(),
        );
    }
    if mac {
        // macOS：三个红黄绿圆点。
        let dot_r = c::DOT_D / 2.0;
        let colors = [
            theme::capture_dot_close(),
            theme::capture_dot_min(),
            theme::capture_dot_zoom(),
        ];
        for (i, col) in colors.into_iter().enumerate() {
            let cx = win.left() + c::DOT_LEFT + dot_r + i as f32 * (c::DOT_D + c::DOT_GAP);
            p.circle_filled(pos2(cx, win.top() + c::DOT_TOP + dot_r), dot_r, col);
        }
    } else {
        // Windows：标题栏右侧简洁控制符（最小化横线 + 关闭 ×），不画 macOS 红绿灯。
        let cy = win.top() + c::WIN_BAR_H / 2.0;
        let ink = theme::text_muted();
        let s = 1.0;
        let min_c = pos2(win.right() - 38.0, cy);
        p.line_segment(
            [pos2(min_c.x - 4.0, min_c.y), pos2(min_c.x + 4.0, min_c.y)],
            Stroke::new(1.0, ink),
        );
        let close_c = pos2(win.right() - 18.0, cy);
        p.line_segment(
            [pos2(close_c.x - s * 3.5, close_c.y - s * 3.5), pos2(close_c.x + s * 3.5, close_c.y + s * 3.5)],
            Stroke::new(1.0, ink),
        );
        p.line_segment(
            [pos2(close_c.x - s * 3.5, close_c.y + s * 3.5), pos2(close_c.x + s * 3.5, close_c.y - s * 3.5)],
            Stroke::new(1.0, ink),
        );
    }
}
