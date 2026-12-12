//! 输入与模板控件：跳转行、模板输入框、预览行、变量胶囊。

use egui::{
    pos2, vec2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui,
};

use crate::theme::{self, cr};

use super::{text_ink_centered, text_ink_left, ROW_PAD};

/// 权限页那种「标题 + 状态徽章 / 说明 / 右侧箭头」的导航行。
///
/// **为什么要单独一个函数**：它和 `row_toggle`（右侧开关）、`row_widget`（右侧控件）
/// 是三种不同的行，但共用同一套「内边距 + 两行文字基线」的节奏。
/// 12 个设置页里凡是要"点一下跳到系统设置"的行都用这一份，不许各页自己画。
///
/// `badge` 为 `(文案, 文字色, 底色)`；不需要徽章就传 `None`。
/// 返回的 `Response` 用于判定点击（跳转系统设置）。
pub fn row_link(
    ui: &mut Ui,
    h: f32,
    dy: f32,
    title: &str,
    subtitle: &str,
    badge: Option<(&str, Color32, Color32)>,
    bottom_sep: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let p = ui.painter();

    let title_galley = p.layout_no_wrap(title.to_owned(), theme::text_body_medium(), theme::text());
    p.galley(
        pos2(
            rect.min.x + ROW_PAD,
            rect.min.y + crate::layout::row::LINK_TITLE_DY + dy - title_galley.size().y / 2.0,
        ),
        title_galley.clone(),
        theme::text(),
    );

    if let Some((text, fg, bg)) = badge {
        let g = p.layout_no_wrap(text.to_owned(), theme::text_micro(), fg);
        // 左右各 12：真机徽章 360..387（宽 28），文字 ink 365..380。
        let w = g.size().x + 12.0;
        const BADGE_H: f32 = 17.0;
        let brect = Rect::from_min_size(
            pos2(
                rect.min.x + ROW_PAD + title_galley.size().x + 8.0,
                // 胶囊中心与标题墨迹中心同高（真机 110..126 / 标题 ink 112..124）。
                rect.min.y + crate::layout::row::LINK_TITLE_DY + dy - 2.0 - BADGE_H / 2.0,
            ),
            vec2(w, BADGE_H),
        );
        p.rect_filled(brect, cr(4), bg);
        text_ink_centered(p, brect, text, theme::text_micro(), fg, f32::INFINITY);
    }

    text_ink_left(
        p,
        Rect::from_min_size(
            pos2(rect.min.x + ROW_PAD, rect.min.y + crate::layout::row::LINK_SUB_DY + dy - 8.0),
            vec2(rect.width() - ROW_PAD, 16.0),
        ),
        subtitle,
        theme::text_sub(),
        theme::text_secondary(),
        f32::INFINITY,
    );

    // 右侧 ">"：两条短线。颜色比正文暗一档，用 mix 从主题派生，换肤自动跟随。
    // 箭头中心与标题墨迹同一条水平线：真机 125..132（中心 128.5）。
    let c = pos2(
        rect.max.x - crate::layout::row::LINK_CHEVRON_RIGHT,
        rect.min.y + 34.0 + dy,
    );
    // 真机箭头 ink 703..708 × 125..132（8 行）：臂 3.5、笔画 1.5。
    let col = theme::mix(theme::text_dim(), theme::content_panel(), 0.40);
    let st = Stroke::new(1.5, col);
    p.line_segment([pos2(c.x - 3.0, c.y - 3.5), pos2(c.x, c.y)], st);
    p.line_segment([pos2(c.x, c.y), pos2(c.x - 3.0, c.y + 3.5)], st);

    // 通栏分隔线（不缩进，真机实测 x 与卡片同宽）。画在行底边上，不额外占高——
    // 用 `widgets::sep` 会多占 1px，三行下来卡片高会被撑到 188（真机 186）。
    if bottom_sep {
        p.line_segment(
            [pos2(rect.min.x, rect.max.y), pos2(rect.max.x, rect.max.y)],
            Stroke::new(1.0, theme::link_sep()),
        );
    }

    resp
}

// ---- 文件名规则用的三个控件（模板输入框 / 预览行 / 变量胶囊）----

/// 单行模板输入框（占位版）：真机深色底、圆角 6、高 23、等宽 13pt、无可见边框。
/// 只此一份，页面上不许再 `ui.add(TextEdit::singleline(..))` 自造输入框。
pub fn text_field(ui: &mut Ui, id: &str, value: &mut String, width: f32) -> bool {
    let h = crate::layout::files::FIELD_H;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let changed = text_field_at(ui, id, value, rect);
    ui.advance_cursor_after_rect(rect);
    changed
}

/// 单行模板输入框（绝对定位版）：同一份绘制/交互实现，供已知矩形的行使用。
pub fn text_field_at(ui: &mut Ui, id: &str, value: &mut String, rect: Rect) -> bool {
    ui.painter()
        .rect_filled(rect, cr(crate::layout::control::RADIUS), theme::bg_input());
    let inner = rect.shrink2(vec2(crate::layout::files::FIELD_PAD_X, 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let resp = egui::TextEdit::singleline(value)
        .id(ui.scope_id().with(id))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(theme::text_caption_mono())
        .text_color(theme::text_primary())
        .align(egui::Align2::LEFT_CENTER)
        .show(&mut child)
        .response;
    // 规范 3.5：输入框常显 1px border_input，聚焦切 1.5 border_focus。
    let focused = resp.has_focus();
    ui.painter().rect_stroke(
        rect,
        cr(crate::layout::control::RADIUS),
        Stroke::new(
            if focused { 1.5 } else { 1.0 },
            if focused {
                theme::border_focus()
            } else {
                theme::border_input()
            },
        ),
        StrokeKind::Inside,
    );
    resp.changed()
}

/// 模板行：标题 + 输入框 + 下面一行灰字预览（真机行高 63/64）。
/// 返回 `(模板是否被改, 输入框当前是否有焦点)`。
pub fn row_template(
    ui: &mut Ui,
    title: &str,
    ext: &str,
    id: &str,
    value: &mut String,
    ctx: &padada_core::naming::ExpandCtx,
    h: f32,
) -> (bool, bool) {
    let row_id = ui.next_auto_id();
    let full_w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
    let pad = crate::layout::row::PAD;
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(rect.min.x + pad, rect.min.y + 10.0),
            pos2(rect.min.x + pad + 200.0, rect.min.y + 33.0),
        ),
        title,
        theme::text_body(),
        theme::text(),
        f32::INFINITY,
    );
    let field = Rect::from_min_size(
        pos2(
            rect.min.x + crate::layout::files::VALUE_DX,
            rect.min.y + crate::layout::files::FIELD_DY,
        ),
        vec2(
            full_w - crate::layout::files::VALUE_DX - pad,
            crate::layout::files::FIELD_H,
        ),
    );
    let changed = text_field_at(ui, &format!("{id}-{row_id:?}"), value, field);
    let focused = ui
        .memory(|m| m.has_focus(ui.scope_id().with(&format!("{id}-{row_id:?}"))));
    // 预览：真机 11pt 等宽灰字，左端与输入框内文字对齐，中心在行顶 +46.5
    let name = format!("{}.{}", padada_core::naming::expand(value, ctx), ext);
    let mid = rect.min.y + crate::layout::files::PREVIEW_DY;
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(
            pos2(field.min.x + crate::layout::files::PREVIEW_DX, mid - 9.0),
            pos2(rect.max.x, mid + 9.0),
        ),
        &name,
        theme::text_mono(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    ui.advance_cursor_after_rect(rect);
    (changed, focused)
}

/// 预览行：输入框下面那行灰字（真机 11pt 等宽、左端与输入框内文字对齐）。
pub fn preview_text(ui: &mut Ui, text: &str, dx: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + dx, rect.min.y), pos2(rect.max.x, rect.max.y)),
        text,
        theme::text_mono(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
}

/// 变量胶囊按钮（日期 / 时间 / 每日编号 / 随机码 / 尺寸）。
pub fn chip(ui: &mut Ui, id: &str, label: &str) -> bool {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::text_sub(), theme::text());
    let w = galley.size().x + crate::layout::files::CHIP_PAD_X;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, crate::layout::files::CHIP_H),
        Sense::click(),
    );
    let _ = id;
    let bg = if resp.hovered() {
        theme::control_bg_hover()
    } else {
        theme::control_bg()
    };
    ui.painter()
        .rect_filled(rect, cr(crate::layout::control::RADIUS), bg);
    text_ink_centered(
        ui.painter(),
        rect,
        label,
        theme::text_sub(),
        theme::text(),
        f32::INFINITY,
    );
    resp.clicked()
}

/// 变量行：左标题 + 右对齐的一排胶囊按钮，返回被点的变量文本。
///
/// 胶囊从右往左排，保证右侧与卡片内边距对齐（真机就是这样靠右贴的）。
pub fn row_chips(
    ui: &mut Ui,
    title: &str,
    items: &[(&'static str, &str)],
    h: f32,
) -> Option<&'static str> {
    let row_id = ui.next_auto_id();
    let full_w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
    let pad = crate::layout::row::PAD;
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + pad, rect.min.y), pos2(rect.min.x + pad + 120.0, rect.max.y)),
        title,
        theme::text_body(),
        theme::text(),
        f32::INFINITY,
    );
    let gap = crate::layout::files::CHIP_GAP;
    let h_chip = crate::layout::files::CHIP_H;
    let cy = rect.center().y;
    let mut right = rect.max.x - crate::layout::files::CHIP_RIGHT;
    let mut clicked = None;
    for (var, label) in items.iter().rev() {
        let galley = ui
            .painter()
            .layout_no_wrap((*label).to_owned(), theme::text_sub(), theme::text());
        let w = galley.size().x + crate::layout::files::CHIP_PAD_X;
        let r = Rect::from_min_size(pos2(right - w, cy - h_chip * 0.5), vec2(w, h_chip));
        let resp = ui.interact(r, row_id.with(*var), Sense::click());
        let bg = if resp.hovered() {
            theme::control_bg_hover()
        } else {
            theme::control_bg()
        };
        ui.painter()
            .rect_filled(r, cr(crate::layout::control::RADIUS), bg);
        text_ink_centered(ui.painter(), r, label, theme::text_sub(), theme::text(), f32::INFINITY);
        if resp.clicked() {
            clicked = Some(*var);
        }
        right = r.min.x - gap;
    }
    clicked
}
