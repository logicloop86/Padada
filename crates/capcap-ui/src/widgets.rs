//! 设置界面的通用控件原语。
//!
//! 这些是「写一次、各页复用」的最小零件：页面标题、卡片、分隔线、胶囊开关、行容器。
//! 任何设置页都只允许调用这里的函数拼装，禁止自己再画一遍开关或卡片，
//! 否则 12 个页面会出现 12 种高度和圆角，后期无法统一修改。

use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Painter, Rect, Response, Sense, Stroke, Ui,
    UiBuilder,
};

use crate::theme::{self, cr};

/// 普通行高（只有主文字）。
pub const ROW_H: f32 = 44.0;
/// 带副标题的行高。
pub const ROW_H_SUB: f32 = 48.0;
/// 胶囊开关宽高。
pub const TOGGLE_W: f32 = 34.0;
pub const TOGGLE_H: f32 = 20.0;
/// 行内左右内边距。
pub const ROW_PAD: f32 = 14.0;
/// 开关关闭态轨道色。
pub const TOGGLE_OFF: Color32 = Color32::from_rgb(0x48, 0x48, 0x4A);

/// 页面标题（20pt 加粗纯白）。
pub fn page_title(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        theme::title_font(22.0),
        theme::TEXT,
    );
}

/// 圆角卡片容器，内部行自行管理左右内边距与分隔线。
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(theme::CARD_BG)
        .corner_radius(cr(10))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// 卡内行分隔线：1px，左右各留 16 的内边距。
pub fn sep(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.min.x + ROW_PAD, rect.center().y),
            pos2(rect.max.x - ROW_PAD, rect.center().y),
        ],
        Stroke::new(1.0, theme::ROW_SEP),
    );
}

/// 只画开关本体，不处理交互（供行容器复用，保证全应用只有一份开关外观）。
fn paint_toggle(p: &Painter, rect: Rect, on: bool, t: f32) {
    let track = lerp_color(TOGGLE_OFF, theme::SWITCH_ON, t);
    p.rect_filled(rect, cr((TOGGLE_H / 2.0) as u8), track);
    let r = (TOGGLE_H - 4.0) / 2.0;
    let travel = rect.width() - 2.0 * r - 4.0;
    let cx = rect.min.x + 2.0 + r + travel * t;
    p.circle_filled(pos2(cx, rect.center().y), r, Color32::WHITE);
    let _ = on;
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 独立的胶囊开关（用于没有整行标题的场景）。
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(TOGGLE_W, TOGGLE_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    paint_toggle(ui.painter(), rect, *on, t);
    resp
}

/// 整行可点的开关行：左侧主文字 + 可选副标题，右侧胶囊开关。返回是否被改变。
pub fn row_toggle(ui: &mut Ui, title: &str, subtitle: Option<&str>, on: &mut bool) -> bool {
    let h = if subtitle.is_some() { ROW_H_SUB } else { ROW_H };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui.ctx().animate_bool(resp.id, *on);

    let p = ui.painter();
    if let Some(sub) = subtitle {
        p.text(
            pos2(rect.min.x + ROW_PAD, rect.min.y + 15.0),
            Align2::LEFT_CENTER,
            title,
            theme::font(14.0),
            theme::TEXT,
        );
        p.text(
            pos2(rect.min.x + ROW_PAD, rect.min.y + 33.0),
            Align2::LEFT_CENTER,
            sub,
            theme::font(11.0),
            theme::TEXT_DIM,
        );
    } else {
        p.text(
            pos2(rect.min.x + ROW_PAD, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            theme::font(14.0),
            theme::TEXT,
        );
    }

    let trect = Rect::from_center_size(
        pos2(rect.max.x - ROW_PAD - TOGGLE_W / 2.0, rect.center().y),
        vec2(TOGGLE_W, TOGGLE_H),
    );
    paint_toggle(p, trect, *on, t);
    changed
}

/// 左侧文字 + 右侧任意控件的行（下拉框、按钮、快捷键胶囊等）。
/// `add` 拿到的是右对齐的子 Ui，返回值原样透出。
pub fn row_widget<R>(
    ui: &mut Ui,
    title: &str,
    right_width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let h = ROW_H;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    ui.painter().text(
        pos2(rect.min.x + ROW_PAD, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::font(14.0),
        theme::TEXT,
    );
    let pad_v = (h - 26.0) / 2.0;
    let right = Rect::from_min_max(
        pos2(rect.max.x - ROW_PAD - right_width, rect.min.y + pad_v),
        pos2(rect.max.x - ROW_PAD, rect.max.y - pad_v),
    );
    let mut out_wrapped: Option<R> = None;
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(right)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            out_wrapped = Some(add(ui));
        },
    );
    out_wrapped.unwrap()
}

// ---- 弹出式选择 ----

/// 控件统一高度（弹出式选择 / 次级按钮 / 快捷键胶囊）。
pub const CONTROL_H: f32 = 26.0;

/// 上下两个 chevron，capcap 的弹出按钮用它表示「可展开」。
fn paint_chevrons(painter: &egui::Painter, c: egui::Pos2, color: Color32) {
    let dx = 3.2;
    let dy = 2.6;
    let stroke = Stroke::new(1.2, color);
    for dir in [-1.0_f32, 1.0] {
        let tip = pos2(c.x, c.y + dir * dy);
        painter.line_segment([pos2(c.x - dx, c.y + dir * 0.2), tip], stroke);
        painter.line_segment([tip, pos2(c.x + dx, c.y + dir * 0.2)], stroke);
    }
}

/// 弹出式单选框。外观与 capcap 一致：宽 `width`、高 26、圆角 6、
/// 右侧 ⇕ 箭头，点开在下方弹出列表。
///
/// **全项目只有这一份**：任何页面都不许再用 `egui::ComboBox` 自绘，
/// 否则高度、箭头、圆角会各写一套，必然不一致。
/// 返回 `Some(新值)` 表示用户这次选了别的项。
pub fn popup_choice<T: PartialEq + Clone + 'static>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    current: &T,
    items: &[T],
    label: impl Fn(&T) -> String,
) -> Option<T> {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, CONTROL_H),
        Sense::click(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if resp.hovered() {
        theme::CONTROL_BG_HOVER
    } else {
        theme::CONTROL_BG
    };
    let painter = ui.painter();
    painter.rect_filled(rect, cr(6), bg);
    painter.text(
        pos2(rect.min.x + 9.0, rect.center().y),
        Align2::LEFT_CENTER,
        label(current),
        theme::font(13.0),
        theme::TEXT,
    );
    paint_chevrons(painter, pos2(rect.max.x - 11.0, rect.center().y), theme::TEXT_DIM);

    let mut out = None;
    egui::Popup::menu(&resp)
        .id(ui.make_persistent_id(id))
        .width(width.max(120.0))
        .show(|ui| {
            ui.set_min_width(width.max(120.0));
            for item in items {
                if ui.selectable_label(item == current, label(item)).clicked() {
                    out = Some(item.clone());
                    ui.close();
                }
            }
        });
    out
}

/// 大号次级按钮（高 34，用于页面底部「重置…」之类）。
pub fn wide_button(ui: &mut Ui, text: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let painter = ui.painter();
    let bg = if resp.hovered() {
        Color32::from_rgb(0x4A, 0x4A, 0x4E)
    } else {
        theme::CONTROL_BG
    };
    painter.rect_filled(rect, cr(7), bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(13.0),
        theme::TEXT,
    );
    resp.clicked()
}

/// 占位提示：页面尚未实现时显示，避免用假数据冒充完成。
pub fn pending_hint(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    card(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        ui.painter().text(
            pos2(rect.min.x + ROW_PAD, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            theme::font(12.0),
            theme::TEXT_DIM,
        );
    });
}

/// 快捷键胶囊：高 26、圆角 6、底色 `#1F1F21`、1px 描边。
/// `dim = true` 时文字为灰色（未设置/占位）。
pub fn key_capsule(ui: &mut Ui, text: &str, width: f32, dim: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    paint_key_capsule(ui.painter(), rect, text, dim);
    resp
}

/// 胶囊外观的唯一实现（页面需要自己排矩形时调用它，别重画一遍）。
pub fn paint_key_capsule(p: &Painter, rect: Rect, text: &str, dim: bool) {
    p.rect_filled(rect, cr(6), Color32::from_rgb(0x1F, 0x1F, 0x21));
    p.rect_stroke(
        rect,
        cr(6),
        Stroke::new(1.0, theme::ROW_SEP),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(13.0),
        if dim { theme::TEXT_DIM } else { theme::TEXT },
    );
}

/// 小号次级按钮：高 26、圆角 6、底色 `#3A3A3C`。
pub fn chip_button(ui: &mut Ui, text: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    paint_chip(ui.painter(), rect, text, resp.hovered());
    resp.clicked()
}

/// 次级按钮外观的唯一实现。
pub fn paint_chip(p: &Painter, rect: Rect, text: &str, hovered: bool) {
    let bg = if hovered {
        Color32::from_rgb(0x4A, 0x4A, 0x4E)
    } else {
        theme::CONTROL_BG
    };
    p.rect_filled(rect, cr(6), bg);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(13.0),
        theme::TEXT,
    );
}
