//! 「面」原语：卡片、行块背景、虚线框。所有面共用同一份绘制逻辑。

use egui::{pos2, vec2, Color32, Painter, Rect, Stroke, StrokeKind, Ui};

use crate::theme::{self, cr};


pub fn paint_surface(painter: &Painter, rect: Rect, radius: u8, fill: Color32, stroke: Option<Color32>) {
    painter.rect_filled(rect, cr(radius), fill);
    if let Some(c) = stroke {
        painter.rect_stroke(rect, cr(radius), Stroke::new(1.0, c), StrokeKind::Inside);
    }
}

/// 卡片底：**横向渐变** + 描边（真机卡片左边比右边亮 6 个色阶）。
///
/// egui 的圆角填充只支持纯色，所以横向切成 16 条色带，只有最左/最右两条带圆角，
/// 中间色带是直边——直边正好落在卡片直的上下边上，圆角处不会漏出方角。
pub fn paint_card(painter: &Painter, rect: Rect, radius: u8) {
    const STRIPS: usize = 16;
    let w = rect.width() / STRIPS as f32;
    let (a, b) = (theme::card_bg(), theme::card_bg_end());
    for i in 0..STRIPS {
        let t = i as f32 / (STRIPS - 1) as f32;
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        let c = Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()));
        let x0 = rect.min.x + w * i as f32;
        let x1 = if i == STRIPS - 1 { rect.max.x } else { x0 + w };
        let rr = if i == 0 || i == STRIPS - 1 { radius } else { 0 };
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, rect.min.y), pos2(x1, rect.max.y)),
            cr(rr),
            c,
        );
    }
    painter.rect_stroke(
        rect,
        cr(radius),
        Stroke::new(1.0, theme::card_stroke()),
        StrokeKind::Inside,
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
    egui::Frame::new()
        // Frame 只能纯色填充，用渐变中值（左 #343740 / 右 #2E3137 的中点）
        .fill(theme::card_bg_mid())
        .stroke(Stroke::new(1.0, theme::card_stroke()))
        .corner_radius(cr(10))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// `card` 的**定宽**版：本页（文件与输出）真机卡片右沿 706，比其它页窄 17px。
/// 只有宽度不同，外观/描边/圆角与 `card` 完全一致，所以共用同一段 Frame 配置。
pub fn card_w(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) {
    // 注意：Frame 里的子 ui 在 set_width 之前可用宽度是 0，直接传负值会让 egui panic，
    // 所以这里先做下限保护。
    let w = w.max(1.0);
    egui::Frame::new()
        .fill(theme::card_bg_mid())
        .stroke(Stroke::new(1.0, theme::card_stroke()))
        .corner_radius(cr(10))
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
    let stroke = Stroke::new(1.0, theme::card_stroke());
    let r = egui::Frame::new()
        // Frame 只能纯色填充，用渐变中值（左 #343740 / 右 #2E3137 的中点）
        .fill(theme::card_bg_mid())
        .corner_radius(cr(10))
        .inner_margin(egui::Margin { left: 1, right: 1, top: 0, bottom: 0 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.painter()
        .rect_stroke(r.response.rect, cr(10), stroke, StrokeKind::Inside);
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
