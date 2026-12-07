//! 按钮与装饰件：宽按钮、胶囊按钮、快捷键帽、应用图标、五角星、箭头、图标底衬。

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

/// 关于页左上角的应用图标：圆角青绿渐变方块 + 浅色内块 + 深青 "⌘" 字。
///
/// 真机是 AppIcon.icns（46×46 显示），色调实测：外块左上 (112,202,189) →
/// 右下 (60,128,120)；内块 (200,236,230) → (150,210,200)；字形 (68,127,121)。
/// 不用原版图标位图，全部矢量重绘，避免把别人的美术资源打进包里。
pub fn paint_app_icon(p: &Painter, rect: Rect) {
    let grad = |t: f32, a: (u8, u8, u8), b: (u8, u8, u8)| {
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgb(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
    };
    const N: usize = 12;
    let step = rect.height() / N as f32;
    for i in 0..N {
        let rect_i = Rect::from_min_max(
            pos2(rect.min.x, rect.min.y + step * i as f32),
            pos2(rect.max.x, rect.min.y + step * (i + 1) as f32),
        );
        let r = if i == 0 || i == N - 1 { 10 } else { 0 };
        p.rect_filled(rect_i, cr(r), grad(i as f32 / (N - 1) as f32, (112, 202, 189), (60, 128, 120)));
    }
    let inner = rect.shrink(5.0);
    p.rect_filled(inner, cr(6), grad(0.35, (200, 236, 230), (150, 210, 200)));
    text_ink_centered(
        p,
        inner,
        "\u{2318}",
        egui::FontId::proportional(inner.height() * 0.82),
        Color32::from_rgb(60, 120, 114),
        inner.width(),
    );
}

/// 五角星（关于页 Star 行的 emoji 替身）：10 点凸多边形填充。
pub fn paint_star(p: &Painter, c: Pos2, r: f32) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.42 };
        pts.push(pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin()));
    }
    p.add(egui::Shape::convex_polygon(
        pts,
        Color32::from_rgb(243, 197, 74),
        Stroke::NONE,
    ));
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
