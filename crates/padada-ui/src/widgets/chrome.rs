//! 按钮与装饰件：宽按钮、胶囊按钮、快捷键帽、应用图标、箭头、图标底衬。

use egui::{
    pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::theme::{self, cr};

use super::{card, paint_corner_arcs, paint_vertical_gradient, text_ink_centered, text_ink_left, ROW_PAD};

/// 菜单里的一行：真机是深灰弹窗 + 蓝底选中行 + 前置 ✓。

/// 大号次级按钮（高 34，用于页面底部「重置…」之类）。
pub fn wide_button(ui: &mut Ui, text: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let state = super::resolve_state(
        ui.is_enabled(),
        resp.is_pointer_button_down_on(),
        resp.hovered(),
    );
    super::paint_button(
        ui.painter(),
        rect,
        text,
        super::ButtonVariant::Secondary,
        super::ButtonSize::Md,
        state,
        resp.has_focus(),
    );
    resp.clicked()
}

/// 占位提示：页面尚未实现时显示，避免用假数据冒充完成。
pub fn pending_hint(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    card(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        text_ink_left(
            ui.painter(),
            Rect::from_min_max(pos2(rect.min.x + ROW_PAD, rect.min.y), rect.max),
            text,
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
    });
}

/// 快捷键胶囊：高 26、圆角 6、底色 `#1F1F21`、1px 描边。
/// `dim = true` 时文字为灰色（未设置/占位）。
pub fn key_capsule(ui: &mut Ui, text: &str, width: f32, dim: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, crate::layout::control::KEYCAP_H),
        Sense::click(),
    );
    paint_key_capsule(ui.painter(), rect, text, dim);
    resp
}

/// 胶囊外观的唯一实现（页面需要自己排矩形时调用它，别重画一遍）。
pub fn paint_key_capsule(p: &Painter, rect: Rect, text: &str, dim: bool) {
    let radius = cr(crate::layout::control::KEYCAP_RADIUS);
    p.rect_filled(rect, radius, theme::bg_subtle());
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, theme::border_divider()),
        egui::StrokeKind::Inside,
    );
    text_ink_centered(
        p,
        rect,
        text,
        theme::text_mono(theme::size::SUB),
        if dim { theme::text_dim() } else { theme::text() },
        rect.width(),
    );
}

/// 关于页左上角的应用图标：直接使用品牌图位图资源（裁切 + 透明圆角后的 PNG，全平台共用）。
///
/// 品牌图提供后不再矢量手绘近似：位图按 1:1 反映品牌图（含裁切框四角、P、星光与
/// 边缘阴影），换肤只影响它身后的卡片底色。纹理只在首帧解码上传一次，之后缓存复用。
pub fn paint_app_icon(p: &Painter, rect: Rect) {
    let id = egui::Id::unique("padada-app-icon-texture");
    if let Some(tex) = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        p.image(
            tex.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    // 资源是编译期嵌入的 PNG；解码失败（理论不可达）就跳过绘制，不 panic。
    let Ok(img) = image::load_from_memory(include_bytes!("../../assets/brand/app-icon.png")) else {
        return;
    };
    let tex = crate::tex::upload(p.ctx(), "padada-app-icon", &img.to_rgba8());
    p.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
    p.image(
        tex.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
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
    super::paint_button(
        p,
        rect,
        text,
        super::ButtonVariant::Secondary,
        super::ButtonSize::Md,
        if hovered {
            super::ButtonState::Hover
        } else {
            super::ButtonState::Normal
        },
        false,
    );
}

/// 宽度随文字自适应的胶囊按钮（底部「重置…」这类）。
///
/// 真机的按钮宽度是**文字宽 + 左右各 14**，不是写死的数字；
/// 换语言、换字号都不会挤出文字（铁律六·9）。
pub fn chip_button_auto(ui: &mut Ui, text: &str) -> bool {
    let font = theme::text_body();
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font.clone(), theme::text())
            .size()
            .x
    });
    let width = text_w + 28.0;
    chip_button(ui, text, width)
}

/// 选区尺寸标签（overlay 框选态与编辑器浮动编辑态共用）。
///
/// `at` 是标签左上角；返回实际占用矩形，方便调用方做边界夹取。
pub fn paint_size_chip(p: &Painter, at: Pos2, text: &str) -> Rect {
    let g = p.layout_no_wrap(
        text.to_owned(),
        theme::text_caption(),
        theme::text(),
    );
    let chip = Rect::from_min_size(at, g.size() + vec2(14.0, 8.0));
    p.rect_filled(chip, cr(4), theme::toolbar_bg());
    p.galley(chip.min + vec2(7.0, 4.0), g, theme::text());
    chip
}

/// 指针是否落在选区边沿的命中带上（不含内区）。
///
/// 边沿只移动绿色虚线框，松手后从冻结帧重裁，框里的截图不跟着滑。
/// 手形的内区也是同一件事；其它工具的内区留给标注。
/// 手柄由 `selection_handle_points` 另行判断，调用方应先测手柄。
pub fn pointer_on_selection_edge(rect: Rect, p: Pos2, tol: f32) -> bool {
    if tol <= 0.0 || !rect.expand(tol).contains(p) {
        return false;
    }
    let inner = rect.shrink(tol);
    if inner.width() <= 0.0 || inner.height() <= 0.0 {
        return true;
    }
    !inner.contains(p)
}

/// 8 个手柄的位置（顺序同 `padada_core::geometry::Rect::handles`：左上起顺时针）。
pub fn selection_handle_points(r: Rect) -> [Pos2; 8] {
    let c = r.center();
    [
        r.left_top(),
        Pos2::new(c.x, r.min.y),
        r.right_top(),
        Pos2::new(r.max.x, c.y),
        r.right_bottom(),
        Pos2::new(c.x, r.max.y),
        r.left_bottom(),
        Pos2::new(r.min.x, c.y),
    ]
}

/// 选区外框：绿色虚线（padada 的框选样式，实线框是旧样式）。
pub fn paint_selection_border(p: &Painter, r: Rect) {
    let stroke = Stroke::new(1.5, theme::capture_accent());
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for i in 0..4 {
        p.add(egui::Shape::dashed_line(
            &[corners[i], corners[(i + 1) % 4]],
            stroke,
            6.0,
            4.0,
        ));
    }
}

/// 8 个绿色圆手柄（padada 样式；白色方手柄是旧样式）。
pub fn paint_selection_handles(p: &Painter, r: Rect) {
    // 白底 + 2pt 翡翠绿描边：亮底/暗底都清晰（规范 Step 5）。
    for h in selection_handle_points(r) {
        p.circle_filled(h, 5.0, theme::text_on_accent());
        p.circle_stroke(h, 4.0, Stroke::new(2.0, theme::capture_accent()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_edge_is_the_frame_not_the_interior() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 80.0));
        let tol = 7.0;
        assert!(pointer_on_selection_edge(rect, pos2(50.0, 3.0), tol));
        assert!(pointer_on_selection_edge(rect, pos2(50.0, -4.0), tol));
        assert!(!pointer_on_selection_edge(rect, pos2(50.0, 40.0), tol));
        assert!(!pointer_on_selection_edge(rect, pos2(50.0, -9.0), tol));
    }
}
