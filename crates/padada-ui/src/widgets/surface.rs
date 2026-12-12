//! 「面」原语：卡片、行块背景、虚线框。所有面共用同一份绘制逻辑。

use egui::{pos2, vec2, Color32, Painter, Rect, Stroke, StrokeKind, Ui};

use crate::theme::{self, cr};


pub fn paint_surface(painter: &Painter, rect: Rect, radius: u8, fill: Color32, stroke: Option<Color32>) {
    painter.rect_filled(rect, cr(radius), fill);
    if let Some(c) = stroke {
        painter.rect_stroke(rect, cr(radius), Stroke::new(1.0, c), StrokeKind::Inside);
    }
}

/// 浮层投影层级（规范 3.4）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    None,
    Low,
    Float,
}

/// 投影层参数：`(dy, grow, alpha)`，从内到外 alpha 递减。
///
/// 纯函数便于单测；实际绘制只是同心圆角矩形扩张，不做高斯模糊。
pub fn elevation_layers(level: Elevation, dark: bool) -> &'static [(f32, f32, u8)] {
    match (level, dark) {
        (Elevation::None, _) => &[],
        (Elevation::Low, true) => &[(3.0, 1.0, 32), (6.0, 3.0, 16)],
        (Elevation::Low, false) => &[(3.0, 1.0, 18), (6.0, 3.0, 8)],
        (Elevation::Float, true) => &[(4.0, 1.0, 40), (8.0, 3.0, 22), (14.0, 5.0, 10)],
        (Elevation::Float, false) => &[(4.0, 1.0, 22), (8.0, 3.0, 12), (14.0, 5.0, 6)],
    }
}

/// 在浮层下方画轻量投影（2–3 层同心圆角矩形，性能开销 < 0.05ms）。
pub fn paint_elevation(painter: &Painter, rect: Rect, radius: u8, level: Elevation) {
    for (dy, grow, alpha) in elevation_layers(level, theme::is_dark()) {
        let layer = Rect::from_min_max(
            pos2(rect.min.x - grow, rect.min.y - grow + dy),
            pos2(rect.max.x + grow, rect.max.y + grow + dy),
        );
        painter.rect_filled(
            layer,
            cr((radius as f32 + grow) as u8),
            Color32::from_rgba_unmultiplied(0, 0, 0, *alpha),
        );
    }
}

/// 卡片底：纯色 `bg_card` + 1px `border_card`（规范 3.4：卡片一律 `card_flat`）。
pub fn paint_card(painter: &Painter, rect: Rect, radius: u8) {
    paint_surface(
        painter,
        rect,
        radius,
        theme::bg_card(),
        Some(theme::border_card()),
    );
}

/// 滚动条：**全项目唯一实现**。
///
/// 不用 egui 自带滚动条的原因：它会按 `ui.clip_rect()` 反推位置，
/// 我们在"窗口内嵌内容面板"这种结构里会被算到侧栏上去（实测画到 x=212）。
/// 这里自己按 track 绝对矩形画，位置、粗细、颜色都可控，各页共用。
/// 滑块的几何：绘制与命中判定**共用这一份**。
///
/// 以前只有 `paint_scrollbar` 会用这套算式，于是滚动条是"画出来的图片"——
/// 右键、拖动、点轨道全都没反应（用户实测反馈）。命中区必须由同一函数给出，
/// 否则画的和点的地方会差几像素。
/// 圆角卡片容器（一个卡里放多行，行间用 `sep` 分隔），内部行自行管理左右内边距。
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    // 1px 描边：真机每张卡片顶边都有一条比卡底亮一档的线（实测 (63,65,72)
    // 对卡底 (51,53,61)）。少了它卡片会"糊"在页面底上，12 个页面都一样。
    //
    // 注意：`egui::Frame` 带 stroke 会把**内容再内缩 1px**（内容从卡顶 +1 开始），
    // 真机 AppKit 不会。所以凡是用 `card` 的页面，行高/文字 dy 的实测值都是
    // "内容已内缩 1px" 前提下的值，不能直接套真机原始行高。
    let w = crate::layout::grid::card_width(ui.available_width());
    egui::Frame::new()
        .fill(theme::bg_card())
        .stroke(Stroke::new(1.0, theme::border_card()))
        .corner_radius(cr(crate::layout::grid::RADIUS_LG))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// `card` 的**定宽**版：宽度同样受 `grid::card_width` 上限约束。
/// 外观/描边/圆角与 `card` 完全一致，所以共用同一段 Frame 配置。
pub fn card_w(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) {
    // 注意：Frame 里的子 ui 在 set_width 之前可用宽度是 0，直接传负值会让 egui panic，
    // 所以这里先做下限保护。
    let w = crate::layout::grid::card_width(w);
    egui::Frame::new()
        .fill(theme::bg_card())
        .stroke(Stroke::new(1.0, theme::border_card()))
        .corner_radius(cr(crate::layout::grid::RADIUS_LG))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// 与 `card` 外观完全一致，唯一差别：**内容不被 1px 描边内缩**。
///
/// `egui::Frame` 一旦带 stroke，会把内容 rect 再内缩 stroke 宽度（内容从卡顶 +1 起），
/// 而真机 AppKit 的描边是画在层上、不占内容。逐像素对齐的页面（如设置-录制页：
/// 四行 46/77/77/46、分隔线 94/140/217/294/340、开关与下拉的行内居中）
/// 用 `card` 会整体晚 1px——文字还能用 dy 硬凑，居中控件凑不了，只能逐行调参。
///
/// 所以这里：描边最后画（只压最外 1px，左右留白 14px 不会盖字），
/// 内容横向仍然缩进 1px（真机卡框画在 x=272、内容从 273 起），纵向不缩。
pub fn card_flat(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let stroke = Stroke::new(1.0, theme::border_card());
    let w = crate::layout::grid::card_width(ui.available_width());
    let r = egui::Frame::new()
        .fill(theme::bg_card())
        .corner_radius(cr(crate::layout::grid::RADIUS_LG))
        .inner_margin(egui::Margin { left: 1, right: 1, top: 0, bottom: 0 })
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.painter().rect_stroke(
        r.response.rect,
        cr(crate::layout::grid::RADIUS_LG),
        stroke,
        StrokeKind::Inside,
    );
}

/// 虚线圆角“面”：**全项目唯一实现**（工具格空槽位、裁剪图标共用）。
///
/// egui 自带的 `Shape::dashed_line` 只处理直段，圆角处会断成直角，
/// 所以四条边按 `dash/gap` 切段、四个角用采样弧补上，视觉上才是连续的虚线圆角框。
pub fn paint_dashed_surface(
    painter: &Painter,
    rect: Rect,
    radius: u8,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let r = (radius as f32).min(rect.width() / 2.0).min(rect.height() / 2.0);
    let a = rect.min;
    let b = rect.max;

    // 四条直边（两端各让出圆角半径）
    let edges = [
        [pos2(a.x + r, a.y), pos2(b.x - r, a.y)],
        [pos2(b.x, a.y + r), pos2(b.x, b.y - r)],
        [pos2(b.x - r, b.y), pos2(a.x + r, b.y)],
        [pos2(a.x, b.y - r), pos2(a.x, a.y + r)],
    ];
    for e in edges {
        if (e[1] - e[0]).length() > 0.5 {
            painter.extend(egui::Shape::dashed_line(&e, stroke, dash, gap));
        }
    }

    // 四个圆角：每段 90° 采样成折线，实线（长度只有几像素，虚化反而看不出圆角）
    let corners = [
        (pos2(a.x + r, a.y + r), std::f32::consts::PI, std::f32::consts::PI * 1.5),
        (pos2(b.x - r, a.y + r), std::f32::consts::PI * 1.5, std::f32::consts::PI * 2.0),
        (pos2(b.x - r, b.y - r), 0.0, std::f32::consts::PI * 0.5),
        (pos2(a.x + r, b.y - r), std::f32::consts::PI * 0.5, std::f32::consts::PI),
    ];
    for (center, from, to) in corners {
        if r <= 0.5 {
            continue;
        }
        let steps = 5;
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = from + (to - from) * (i as f32 / steps as f32);
            pts.push(center + vec2(r * t.cos(), r * t.sin()));
        }
        painter.add(egui::Shape::line(pts, stroke));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_layer_counts_and_falloff() {
        assert!(elevation_layers(Elevation::None, true).is_empty());
        assert_eq!(elevation_layers(Elevation::Low, true).len(), 2);
        assert_eq!(elevation_layers(Elevation::Float, true).len(), 3);
        for dark in [true, false] {
            for level in [Elevation::Low, Elevation::Float] {
                let layers = elevation_layers(level, dark);
                assert!(
                    layers.windows(2).all(|w| w[1].2 <= w[0].2),
                    "投影必须由内到外递减：{layers:?}"
                );
                assert!(layers.windows(2).all(|w| w[0].1 <= w[1].1));
            }
        }
        // 深色底需要更强的影子才看得出来。
        let d: u8 = elevation_layers(Elevation::Low, true)[0].2;
        let l: u8 = elevation_layers(Elevation::Low, false)[0].2;
        assert!(d > l);
    }
}
