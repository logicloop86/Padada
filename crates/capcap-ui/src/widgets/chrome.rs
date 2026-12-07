//! 按钮与装饰件：宽按钮、胶囊按钮、快捷键帽、应用图标、箭头、图标底衬。

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::theme::{self, cr};

use super::{card, paint_corner_arcs, paint_vertical_gradient, text_ink_centered, ROW_PAD};

/// 菜单里的一行：真机是深灰弹窗 + 蓝底选中行 + 前置 ✓。

/// 大号次级按钮（高 34，用于页面底部「重置…」之类）。
pub fn wide_button(ui: &mut Ui, text: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let painter = ui.painter();
    let bg = if resp.hovered() {
        theme::control_disabled()
    } else {
        theme::control_bg()
    };
    painter.rect_filled(rect, cr(7), bg);
    text_ink_centered(
        painter,
        rect,
        text,
        theme::text_label(),
        theme::text(),
        rect.width(),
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
            theme::text_small(),
            theme::text_dim(),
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
    p.rect_filled(rect, cr(6), theme::capsule_bg());
    p.rect_stroke(
        rect,
        cr(6),
        Stroke::new(1.0, theme::row_sep()),
        egui::StrokeKind::Inside,
    );
    text_ink_centered(
        p,
        rect,
        text,
        theme::text_label(),
        if dim { theme::text_dim() } else { theme::text() },
        rect.width(),
    );
}

/// 关于页左上角的应用图标：橙色圆角方块 + 白色裁切框四角 + 白色 P + 右上星光。
///
/// 形状与色值取自品牌图：橙色底上亮下暗（实测上端 (245,109,5) → 下端 (174,49,1)），
/// 元素全部为白色。全部矢量重绘，不使用位图。
/// `bg` 是图标身后的底色（卡片底）：圆角靠把四角补成 `bg` 来"削"出来。
pub fn paint_app_icon(p: &Painter, rect: Rect, bg: Color32) {
    let s = rect.width();
    let x = |t: f32| rect.min.x + s * t;
    let y = |t: f32| rect.min.y + s * t;

    // 底：公共渐变实现铺满 + 四角补底色削圆角（不允许再写第二套折角）。
    paint_vertical_gradient(p, rect, theme::app_icon_top(), theme::app_icon_bottom());
    paint_corner_arcs(p, rect, 10.0, bg);

    let ink = theme::app_icon_ink();
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let r = Rect::from_min_max(
            pos2(x(x0.min(x1)), y(y0.min(y1))),
            pos2(x(x0.max(x1)), y(y0.max(y1))),
        );
        p.rect_filled(r, cr(1), ink);
    };

    // 白色裁切框：四角各一个 L，外框 0.137..0.827 × 0.200..0.855，线宽 0.036、臂长 0.165。
    const W: f32 = 0.036;
    const L: f32 = 0.165;
    let (xl, xr, yt, yb) = (0.137, 0.827, 0.200, 0.855);
    for (cx, sx) in [(xl, 1.0_f32), (xr, -1.0)] {
        for (cy, sy) in [(yt, 1.0_f32), (yb, -1.0)] {
            bar(cx, cy - W / 2.0, cx + sx * L, cy + W / 2.0);
            bar(cx - W / 2.0, cy, cx + W / 2.0, cy + sy * L);
        }
    }

    // 字母 P：竖杆（圆头）+ 右侧圆环；圆环左半被竖杆盖住，露出的是"D"形碗。
    let stem_w = 0.090;
    let stem = Rect::from_min_max(
        pos2(x(0.310 - stem_w / 2.0), y(0.300)),
        pos2(x(0.310 + stem_w / 2.0), y(0.830)),
    );
    p.rect_filled(stem, cr(2), ink);
    p.circle_stroke(
        pos2(x(0.5075), y(0.5025)),
        s * 0.1725,
        Stroke::new(s * stem_w, ink),
    );

    // 右上四角星光：竖向 + 横向两枚瘦菱形叠成。
    let star = pos2(x(0.812), y(0.180));
    let (long, waist) = (s * 0.072, s * 0.019);
    for pts in [
        [
            pos2(star.x, star.y - long),
            pos2(star.x + waist, star.y),
            pos2(star.x, star.y + long),
            pos2(star.x - waist, star.y),
        ],
        [
            pos2(star.x - long, star.y),
            pos2(star.x, star.y + waist),
            pos2(star.x + long, star.y),
            pos2(star.x, star.y - waist),
        ],
    ] {
        p.add(egui::Shape::convex_polygon(pts.to_vec(), ink, Stroke::NONE));
    }
}

/// 行尾「前往」箭头：4 宽 × 8 高的细 `>`（真机 ink 687..690 × 313..320）。
pub fn paint_link_chevron(p: &Painter, right: f32, cy: f32, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    p.line_segment([pos2(right - 3.0, cy - 3.5), pos2(right, cy)], stroke);
    p.line_segment([pos2(right, cy), pos2(right - 3.0, cy + 3.5)], stroke);
}

/// 小号次级按钮：高 26、圆角 6、底色 `#3A3A3C`。
pub fn chip_button(ui: &mut Ui, text: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    paint_chip(ui.painter(), rect, text, resp.hovered());
    resp.clicked()
}

/// 次级按钮外观的唯一实现。
/// 侧栏导航图标底衬：26×26 圆角方块 + 1px 描边，返回图标可用的方形区。
///
/// 这是**全项目唯一**画底衬的地方。选中态是纯白底 + 图标反色（原版行为），
/// 未选中是极淡白 + 更淡的描边；少了描边整条侧栏会"糊在背景上"。
pub fn paint_icon_chip(p: &Painter, center: Pos2, selected: bool, hovered: bool) -> Rect {
    use crate::layout::side;
    let chip = Rect::from_center_size(center, Vec2::splat(side::ICON_CHIP));
    let radius = CornerRadius::from(side::ICON_CHIP_RADIUS);
    // 选中态底衬是**垂直渐变**（真机实测：上 124,155,226 → 下 84,124,218），
    // 不是白色叠加、更不是单色方块。渐变用 mesh 铺满，四角再用胶囊底色削圆
    // —— egui::Mesh 自己不支持圆角，这是全项目统一的折角办法。
    if selected {
        paint_vertical_gradient(p, chip, theme::icon_chip_top(), theme::icon_chip_bottom());
        paint_corner_arcs(p, chip, side::ICON_CHIP_RADIUS as f32, theme::nav_selected());
    } else {
        p.rect_filled(chip, radius, theme::icon_chip_solid(false, hovered));
        p.rect_stroke(
            chip,
            radius,
            Stroke::new(1.0, theme::icon_chip_stroke()),
            StrokeKind::Inside,
        );
    }
    Rect::from_center_size(center, Vec2::splat(side::ICON_GLYPH))
}

/// 侧栏分组之间的 1px 分隔线（原版每组之间都有一条，缺了分组会连成一片）。
pub fn paint_nav_sep(p: &Painter, left: f32, right: f32, y: f32) {
    use crate::layout::side;
    p.line_segment(
        [pos2(left + side::NAV_SEP_INSET, y), pos2(right - side::NAV_SEP_INSET, y)],
        Stroke::new(1.0, theme::nav_sep()),
    );
}

pub fn paint_chip(p: &Painter, rect: Rect, text: &str, hovered: bool) {
    let bg = if hovered {
        theme::control_disabled()
    } else {
        theme::control_bg()
    };
    p.rect_filled(rect, cr(6), bg);
    text_ink_centered(p, rect, text, theme::text_label(), theme::text(), rect.width());
}

/// 宽度随文字自适应的胶囊按钮（底部「重置…」这类）。
///
/// 真机的按钮宽度是**文字宽 + 左右各 14**，不是写死的数字；
/// 换语言、换字号都不会挤出文字（铁律六·9）。
pub fn chip_button_auto(ui: &mut Ui, text: &str) -> bool {
    let font = theme::text_label();
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font.clone(), theme::text())
            .size()
            .x
    });
    let width = text_w + 28.0;
    chip_button(ui, text, width)
}
