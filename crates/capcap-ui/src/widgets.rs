//! 设置界面的通用控件原语。
//!
//! 这些是「写一次、各页复用」的最小零件：页面标题、卡片、分隔线、胶囊开关、行容器。
//! 任何设置页都只允许调用这里的函数拼装，禁止自己再画一遍开关或卡片，
//! 否则 12 个页面会出现 12 种高度和圆角，后期无法统一修改。

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Painter, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

use crate::theme::{self, cr};

// 尺寸不在本文件定义：全部来自 `layout`（唯一真源）。
pub use crate::layout::control::H as CONTROL_H;
pub use crate::layout::control::TOGGLE_H;
pub use crate::layout::control::{SUB_TOGGLE_H, SUB_TOGGLE_W, TOGGLE_W};
pub use crate::layout::row::H as ROW_H;
pub use crate::layout::row::H_SUB as ROW_H_SUB;
pub use crate::layout::row::FIRST_EXTRA as ROW_FIRST_EXTRA;
pub use crate::layout::row::PAD as ROW_PAD;
use crate::layout::shortcuts::BLOCK_RADIUS;

/// 页面标题（20pt 加粗纯白）。
pub fn page_title(ui: &mut Ui, text: &str) {
    use crate::layout::content;
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), content::TITLE_H),
        Sense::hover(),
    );
    // 标题是 22pt 粗体，行盒比 TITLE_H 高 2~4px。若直接用 ui.painter() 画，
    // 会被分配框的 clip 把字形底部切平（看着"只显示上半截"）。
    // 这里把 clip 上下各放宽 8px：字形完整画出，卡片的起始位置一格不动。
    let p = ui
        .painter()
        .with_clip_rect(rect.expand2(vec2(0.0, 8.0)));
    // 原版标题是**顶部对齐**（字形块起点就是内容区上沿 y=59），不是居中。
    p.text(
        rect.left_top() + vec2(0.0, theme::TITLE_INK_DY),
        Align2::LEFT_TOP,
        text,
        theme::text_title(),
        theme::text(),
    );
}

/// 所有"面"（卡片、独立行块、胶囊底）的唯一绘制实现：
/// 底色 + 圆角 + 1px 内描边。任何地方要画一块面都必须调它，不许自己 `rect_filled`。
/// 把一段文字按**墨迹（ink）**在 `rect` 内水平垂直居中。
///
/// 为什么不用 `Align2::CENTER_CENTER`：epaint 居中的是**行盒**（含 ascent/descent
/// 的空白），小字号中文字形在行盒里偏上，实测 8pt 会偏 4px，看起来就是"文字靠上"。
/// 所有自绘文字一律走这里，禁止各页面自己手调 dy。
pub fn text_ink_centered(
    p: &Painter,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: Color32,
    wrap_w: f32,
) {
    let galley = p
        .ctx()
        .fonts_mut(|f| f.layout(text.to_owned(), font, color, wrap_w));
    let ink = galley.mesh_bounds;
    let pos = rect.center() - ink.size() / 2.0 - ink.min.to_vec2();
    p.galley(pos, galley, color);
}

/// 左对齐 + **按墨迹**垂直居中。
///
/// `Align2::LEFT_CENTER` 居中的是**行盒**，中文字体的行盒上下留白不对称，
/// 用它在 24px 行盒里会整体偏上 2~3px（真机菜单第一行 425.5 / 我们 423 就是这么来的）。
pub fn text_ink_left(
    p: &Painter,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: Color32,
    wrap_w: f32,
) {
    let galley = p
        .ctx()
        .fonts_mut(|f| f.layout(text.to_owned(), font, color, wrap_w));
    let ink = galley.mesh_bounds;
    let pos = egui::pos2(rect.min.x - ink.min.x, rect.center().y - ink.center().y);
    p.galley(pos, galley, color);
}

/// 右对齐 + **按墨迹**垂直居中（`Align2::RIGHT_CENTER` 同样会偏上）。
pub fn text_ink_right(
    p: &Painter,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: Color32,
    wrap_w: f32,
) {
    let galley = p
        .ctx()
        .fonts_mut(|f| f.layout(text.to_owned(), font, color, wrap_w));
    let ink = galley.mesh_bounds;
    let pos = egui::pos2(
        rect.right() - ink.width() - ink.min.x,
        rect.center().y - ink.height() / 2.0 - ink.min.y,
    );
    p.galley(pos, galley, color);
}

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
pub fn scrollbar_thumb(
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) -> Option<Rect> {
    if content_h <= view_h + 0.5 {
        return None;
    }
    let ratio = (view_h / content_h).clamp(0.0, 1.0);
    let h = (track.height() * ratio).max(crate::layout::content::SCROLLBAR_MIN_H);
    let travel = (track.height() - h).max(0.0);
    let max_off = (content_h - view_h).max(1.0);
    let t = (offset_y / max_off).clamp(0.0, 1.0);
    let y = track.min.y + travel * t;
    Some(Rect::from_min_size(pos2(track.min.x, y), vec2(track.width(), h)))
}

/// 滚动条的鼠标交互：返回"这一帧应该滚到的偏移"。
///
/// 规则与 macOS 一致：
/// ① 按住滑块拖动 → 1:1 跟手（抓取点相对滑块的位置保持不变）
/// ② 点轨道空白 → 直接跳到点击处（不做翻页动画，省得再引入一条动画状态）
pub fn scrollbar_interact(
    ui: &mut Ui,
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) -> Option<f32> {
    let thumb = scrollbar_thumb(track, offset_y, content_h, view_h)?;
    let resp = ui.interact(
        track,
        ui.scope_id().with("ccwin-scrollbar"),
        Sense::click_and_drag(),
    );
    // **点轨道要能跳**：单击是「按下 + 抬起」两个事件，抬起那一帧
    // `is_pointer_button_down_on()` 已经是 false、`dragged()` 也是 false，
    // 只有 `clicked()` 为真。旧写法在这里直接 return None，于是点滚动条
    // 完全没反应（只能拖、不能点）。
    let clicked = resp.clicked();
    let holding = resp.is_pointer_button_down_on() || resp.dragged();
    if !holding && !clicked {
        return None;
    }
    // **只吃左键**：`is_pointer_button_down_on` 不区分按键，右键按住轨道
    // 也会被当成拖动（右键本该什么都不做——原版 NSScroller 就是只认左键）。
    if holding && !ui.input(|i| i.pointer.primary_down()) && !clicked {
        return None;
    }
    let pos = ui.input(|i| i.pointer.interact_pos())?;
    let travel = (track.height() - thumb.height()).max(0.0);
    let max_off = (content_h - view_h).max(1.0);
    // 抓取点：按住时记一次，之后一直用，避免滑块"跳"到指针中心。
    let grab_key = egui::Id::unique("ccwin-scrollbar-grab");
    let grab: f32 = if resp.drag_started() || resp.clicked() {
        let g = if thumb.contains(pos) {
            (pos.y - thumb.min.y).clamp(0.0, thumb.height())
        } else {
            thumb.height() / 2.0
        };
        ui.ctx().data_mut(|d| d.insert_temp(grab_key, g));
        g
    } else {
        ui.ctx()
            .data(|d| d.get_temp::<f32>(grab_key))
            .unwrap_or(thumb.height() / 2.0)
    };
    let y = (pos.y - grab).clamp(track.min.y, track.min.y + travel);
    let t = if travel > 0.0 { (y - track.min.y) / travel } else { 0.0 };
    Some(t * max_off)
}

pub fn paint_scrollbar(
    painter: &Painter,
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) {
    // 内容装得下就整条不画（真机通用页没有滚动条）。
    if content_h <= view_h + 0.5 {
        return;
    }
    // 真机实测（工具栏页，需滚动）：轨道 x 732..742、y 93..536，色 (46,48,55)；
    // 滑块同宽、色 (162,163,167)，高 = 视口 × 内容比。
    // 三点关键：① 有轨道（比面板底亮一档）② **常显**、不淡出
    // ③ **不占位** —— 卡右边界任何页面都是 723，滚动条浮在右侧留白里。
    painter.rect_filled(
        track,
        cr(crate::layout::content::SCROLLBAR_RADIUS),
        theme::scroll_track(),
    );
    let Some(r) = scrollbar_thumb(track, offset_y, content_h, view_h) else {
        return;
    };
    painter.rect_filled(
        r,
        cr(crate::layout::content::SCROLLBAR_RADIUS),
        theme::scroll_thumb(),
    );
}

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

/// 独立行块（每行自己一块底，行与行之间留 `gap`，不画内部分隔线）。
///
/// 为什么和 `card` 分开：原版"通用"页是多行同卡 + 分隔线，"快捷键"页是
/// **每行一个独立圆角块**，两者是不同容器，但"面"的绘制共用 `paint_surface`。
/// `height` 是块本身的高度，`gap` 是块后留白（一起占位，节奏不受外层 item_spacing 影响）。
pub fn row_block(ui: &mut Ui, height: f32, gap: f32, add: impl FnOnce(&mut Ui, Rect)) -> Rect {
    let (slot, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), height + gap),
        Sense::hover(),
    );
    let rect = Rect::from_min_size(slot.min, vec2(slot.width(), height));
    paint_surface(
        ui.painter(),
        rect,
        BLOCK_RADIUS,
        theme::block_bg(),
        Some(theme::block_stroke()),
    );
    add(ui, rect);
    rect
}

/// 卡内行分隔线：1px，左右各留 16 的内边距。
pub fn sep(ui: &mut Ui) {
    sep_at(ui, 0.0);
}

/// 分隔线，但允许纵向偏移（**像素级对齐用**）。
///
/// 存在理由只有一个：`card` 的 1px 描边会让 egui 把内容整体内缩 1px，
/// 而真机（AppKit）描边不占内容。录制页按真机原始行高布局，就必须把
/// 分隔线往上补回这 1px，否则四行会逐条累积偏移。
pub fn sep_at(ui: &mut Ui, dy: f32) {
    // **不占高度、不缩进**：真机的行分隔线是通栏的（x 与卡片同宽）且画在行边界上，
    // 高度的 1px 已经算在行高里。早先版本 allocate 了 1px 又左右各缩 14，
    // 结果是「每页卡片比真机高 N px、线短一截、颜色还比卡底暗到看不见」。
    // 用已用区域底边，不用 cursor：`ui.cursor()` 在 Frame 内与 min_rect 不一致，
    // 曾让分隔线比行底高 10px，行高看起来「少了一截」。
    let top = ui.min_rect().max.y + dy;
    let x0 = ui.max_rect().min.x;
    let x1 = ui.max_rect().max.x;
    ui.painter().line_segment(
        [pos2(x0, top + 0.5), pos2(x1, top + 0.5)],
        Stroke::new(1.0, theme::card_stroke()),
    );
}

/// 只画开关本体，不处理交互（供行容器复用，保证全应用只有一份开关外观）。
fn paint_toggle(p: &Painter, rect: Rect, on: bool, t: f32) {
    paint_toggle_shaped(p, rect, on, t, ToggleShape::Circle)
}

/// 开关把手的两种形状（对应真机两种 controlSize）：
/// - `Circle`：常规尺寸（34×20），把手是正圆 ⌀16；
/// - `Pill`：large 尺寸（42×21），把手是 26×18 的圆角条，**不是圆**。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToggleShape {
    Circle,
    Pill,
}

pub fn paint_toggle_shaped(p: &Painter, rect: Rect, on: bool, t: f32, shape: ToggleShape) {
    let track = lerp_color(theme::toggle_off(), theme::switch_on(), t);
    p.rect_filled(rect, cr((rect.height() / 2.0) as u8), track);
    let kn_h = rect.height() - 4.0;
    let kn_w = match shape {
        ToggleShape::Circle => kn_h,
        // 真机大号开关：轨道 44×20、滑块 26×16，左右各留 2（实测 666..709 / 668..693）
        ToggleShape::Pill => 26.0,
    };
    let r = kn_w / 2.0;
    let travel = rect.width() - kn_w - 4.0;
    let cx = rect.min.x + 2.0 + r + travel * t;
    match shape {
        ToggleShape::Circle => {
            p.circle_filled(pos2(cx, rect.center().y), kn_h / 2.0, Color32::WHITE);
        }
        ToggleShape::Pill => {
            let kr = Rect::from_center_size(pos2(cx, rect.center().y), vec2(kn_w, kn_h));
            p.rect_filled(kr, cr((kn_h / 2.0) as u8), theme::toggle_knob());
        }
    }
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

/// 指定尺寸的开关（本页 large 尺寸 42×21 用）。外观仍走 `paint_toggle`，不另写一份。
pub fn toggle_at(ui: &mut Ui, rect: Rect, id: &str, on: &mut bool) -> bool {
    toggle_at_shaped(ui, rect, id, on, ToggleShape::Pill)
}

/// 指定把手形状的开关（large 尺寸用 `Pill`）。
pub fn toggle_at_shaped(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    on: &mut bool,
    shape: ToggleShape,
) -> bool {
    let mut resp = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    paint_toggle_shaped(ui.painter(), rect, *on, t, shape);
    resp.changed()
}

/// 整行可点的开关行：左侧主文字 + 可选副标题，右侧胶囊开关。返回是否被改变。
pub fn row_toggle(ui: &mut Ui, title: &str, subtitle: Option<&str>, on: &mut bool) -> bool {
    row_toggle_extra(ui, title, subtitle, 0.0, on)
}

/// 同上，但可给「卡片首行」加高（传 `ROW_FIRST_EXTRA`）。
/// 真机每张卡的首行都比中间行高 11px，中间行一律 37。
pub fn row_toggle_extra(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    extra_top: f32,
    on: &mut bool,
) -> bool {
    let base = if subtitle.is_some() { ROW_H_SUB } else { ROW_H };
    row_toggle_h(ui, title, subtitle, base + extra_top, on)
}

/// 指定行高的开关行。文件与输出页的开关行是 57.5，比通用页的 37 高，
/// 所以行高必须由调用方显式传入，不能写死在控件里。
pub fn row_toggle_h(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    h_in: f32,
    on: &mut bool,
) -> bool {
    let h = h_in;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui.ctx().animate_bool(resp.id, *on);

    let p = ui.painter();
    if let Some(sub) = subtitle {
        // 两行文字的纵向位置**随页不同**（58 高行 +18.5/+39，录制页 77 高行 +30.5/+48），
        // 所以由 layout 常量给值，绝不在控件里写死任何一个偏移。
        paint_row_two_lines(
            p,
            rect,
            title,
            sub,
            crate::layout::row::SUB_TITLE_DY,
            crate::layout::row::SUB_TEXT_DY,
        );
    } else {
        text_ink_left(
            p,
            Rect::from_min_max(
                pos2(rect.min.x + ROW_PAD, rect.min.y),
                pos2(rect.max.x, rect.max.y),
            ),
            title,
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
    }

    let trect = Rect::from_center_size(
        pos2(rect.max.x - ROW_PAD - TOGGLE_W / 2.0, rect.center().y),
        vec2(TOGGLE_W, TOGGLE_H),
    );
    // 行高 ≥50 的是「大号」开关（文件与输出页 57.5 行）：把手是 26×16 的圆角条、
    // 颜色 (227,228,228)；矮行（通用页 37）是 ⌀16 的纯白圆。放大 6 倍一眼可辨。
    let shape = if h >= 50.0 {
        ToggleShape::Pill
    } else {
        ToggleShape::Circle
    };
    paint_toggle_shaped(p, trect, *on, t, shape);
    changed
}

/// 指定行高**且指定两行文字纵向位置**的开关行。
///
/// 历史记录页的行是 52 高（标题中心 +21、副标题 +38），与通用页 58 高的
/// +18.5/+39 不是一套；行高和位置都由 `layout` 给。
/// 历史页大行开关相对行盒中心的下移量（真机实测 3px）
const TOGGLE_DY: f32 = 3.0;

pub fn row_toggle_h2(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    h: f32,
    title_dy: f32,
    sub_dy: f32,
    on: &mut bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let p = ui.painter();
    if let Some(sub) = subtitle {
        paint_row_two_lines(p, rect, title, sub, title_dy, sub_dy);
    } else {
        text_ink_left(
            p,
            Rect::from_min_max(
                pos2(rect.min.x + ROW_PAD, rect.min.y),
                pos2(rect.max.x, rect.max.y),
            ),
            title,
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
    }
    // 真机历史页的开关比行盒中心低 3px（行 1 轨道 114..133、行 3 247..262，
    // 行盒中心分别在 121 / 252），差值是统一的，故按常量下移。
    let trect = Rect::from_center_size(
        pos2(rect.max.x - ROW_PAD - TOGGLE_W / 2.0, rect.center().y + TOGGLE_DY),
        vec2(TOGGLE_W, TOGGLE_H),
    );
    let shape = if h >= 50.0 {
        ToggleShape::Pill
    } else {
        ToggleShape::Circle
    };
    paint_toggle_shaped(p, trect, *on, t, shape);
    changed
}

/// 「标题 + 右侧数值 + 下方滑杆」的一行（历史记录页的两条数量滑杆）。
///
/// 滑杆走 `crate::slider::show_in_ticks`（唯一实现），本函数只管这一行的排版：
/// 标题墨迹顶 = 行顶 + `title_dy`、数值右对齐同基线、滑杆矩形顶 = 行顶 + `slider_dy`。
pub struct SliderRow<'a> {
    pub title: &'a str,
    pub value: f32,
    pub range: (f32, f32),
    pub style: crate::slider::Style,
    pub ticks: crate::slider::Ticks,
    pub h: f32,
    pub title_dy: f32,
    pub slider_dy: f32,
    pub id: &'a str,
}

impl SliderRow<'_> {
    /// 返回值变化（拖拽/点击改了数值）。
    pub fn show(self, ui: &mut Ui) -> (bool, f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), self.h), Sense::hover());
        let p = ui.painter();
        let title_rect = Rect::from_min_max(
            pos2(rect.min.x + ROW_PAD, rect.min.y + self.title_dy),
            pos2(rect.max.x - ROW_PAD, rect.min.y + self.title_dy + 18.0),
        );
        let label = format!("{}", self.value as i64);
        text_ink_left(
            p,
            title_rect,
            self.title,
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
        text_ink_right(
            p,
            title_rect,
            &label,
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );

        let track = Rect::from_min_max(
            pos2(rect.min.x + ROW_PAD, rect.min.y + self.slider_dy),
            pos2(rect.max.x - ROW_PAD, rect.min.y + self.slider_dy + crate::slider::metrics::H),
        );
        let mut v = self.value;
        let (_, changed) = crate::slider::show_in_ticks(
            ui, self.id, track, &mut v, self.range, self.style, self.ticks,
        );
        (changed, v)
    }
}

/// 「标题 + 副标题」两行文字在行内的**唯一**绘制实现。
///
/// 两个 `dy` 都是**字形中心相对行顶**：真机 58 高的行是 18.5 / 39，
/// 录制页 77 高的行是 30.5 / 48。差得不是比例，是两套排版，所以必须传值。
///
/// 标题走 `text_ink_left`（按墨迹对齐），副标题走 `p.text` + `LEFT_CENTER`：
/// 这是真机实测出来的组合，两者不能互换——副标题若也按墨迹居中会低 1px 左右。
pub fn paint_row_two_lines(
    p: &Painter,
    rect: Rect,
    title: &str,
    subtitle: &str,
    title_dy: f32,
    text_dy: f32,
) {
    text_ink_left(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + ROW_PAD, rect.min.y + title_dy - 8.0),
            pos2(rect.max.x, rect.min.y + title_dy + 8.0),
        ),
        title,
        theme::text_label_medium(),
        theme::text(),
        f32::INFINITY,
    );
    p.text(
        pos2(rect.min.x + ROW_PAD, rect.min.y + text_dy),
        Align2::LEFT_CENTER,
        subtitle,
        theme::text_link_sub(),
        theme::text_dim(),
    );
}

/// 带副标题的开关行，行高与两个文字偏移全部由调用方给
/// （录制页要 77 / 30.5 / 48，其它页要 58 / 18.5 / 39 —— 不存在"通用值"）。
pub fn row_toggle_sub(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    h: f32,
    title_dy: f32,
    text_dy: f32,
    on: &mut bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let p = ui.painter();
    paint_row_two_lines(p, rect, title, subtitle, title_dy, text_dy);
    // 双行开关行用的是**大号**开关：真机轨道 666..709（44×20）、滑块 668..693
    // （26×16）、滑块色 (227,228,228)——不是 16 的纯白圆点。圆形和胶囊在缩略图上
    // 看不出、放大 2x 一眼就不同，是逐像素对比最容易漏的一处。
    let trect = Rect::from_center_size(
        // 中心再上提 0.5：真机滑块 ink 171..186 而轨道中心在 179.5，
        // AppKit 的大号开关是光学居中（不是几何居中），差这半像素滑块就整体低 1px。
        pos2(rect.max.x - ROW_PAD - SUB_TOGGLE_W / 2.0, rect.center().y - 0.5),
        vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
    );
    paint_toggle_shaped(p, trect, *on, t, ToggleShape::Pill);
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
    row_widget_extra(ui, title, right_width, 0.0, add)
}

/// 同上，首行可加高（`ROW_FIRST_EXTRA`）。
pub fn row_widget_extra<R>(
    ui: &mut Ui,
    title: &str,
    right_width: f32,
    extra_top: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row_widget_h(ui, title, right_width, ROW_H + extra_top, add)
}

/// 指定行高的「左标题 + 右侧控件」行。行高不由控件写死，
/// 因为真机不同设置页的行高并不相同（通用页 37、文件与输出页 41）。
pub fn row_widget_h<R>(
    ui: &mut Ui,
    title: &str,
    right_width: f32,
    h_in: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let h = h_in;
    row_widget_tone(ui, title, right_width, h, theme::text(), add)
}

/// 同上，但标题可以换色（禁用行用 `theme::text_off()`）。
pub fn row_widget_off<R>(
    ui: &mut Ui,
    title: &str,
    right_width: f32,
    h: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row_widget_tone(ui, title, right_width, h, theme::text_off(), add)
}

fn row_widget_tone<R>(
    ui: &mut Ui,
    title: &str,
    right_width: f32,
    h: f32,
    title_color: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + ROW_PAD, rect.min.y), pos2(rect.max.x, rect.max.y)),
        title,
        theme::text_link_medium(),
        title_color,
        f32::INFINITY,
    );
    let pad_v = (h - CONTROL_H) / 2.0;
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
    // 子 Ui 里只要 allocate（popup_choice 就会），父光标就被拽回到**右侧控件**
    // 的底边（本例 130），下一行从那里开始，整页被压掉 13px、分隔线全部提前。
    // scope_builder 之后必须把光标推回本行底边。
    ui.advance_cursor_after_rect(rect);
    out_wrapped.unwrap()
}

// ---- 弹出式选择 ----

/// 上下两个 chevron，capcap 的弹出按钮用它表示「可展开」。
fn paint_chevrons(painter: &egui::Painter, c: egui::Pos2, color: Color32) {
    // 真机是上下两个独立的小 V（实测 ink 6 宽 × 9 高，上 V 顶点 114、臂末 117；
    // 下 V 顶点 122、臂末 119，两 V 之间空 1px）。dx/dy/arm 三个数都是从这段
    // ink 反推的，不要凭感觉改——早先 dy=3.4/arm=0.2 会把两个 V 糊成一坨菱形。
    // 复量（真机录制页下拉，x 695..700 / y 114..122）：上 V 顶点 (697.5,114)、
    // 臂末 (695,117)/(700,117)；下 V 顶点 (698,122)、臂末 y=119；两 V 中间空 1 行。
    // 即 dx=2.5、顶点 ±4.0、臂末 ±1.0。
    // 复量真机（x 695..700 / y 114..122，中心 118）：上 V 顶点 (697.5,114)、臂末 y=117；
    // 下 V 顶点 y=122、臂末 y=119。即顶点距中线 4、臂末距中线 1
    // （`arm` 是臂末到中线的距离，不是臂长；写成 3 会把 V 压成一条横线）。
    // 逐像素对齐过：真机 ink 695..700 × 114..122（上 V 114/115/116，空 117，
    // 下 V 119..122），笔画 1px、峰值亮度 219；我方 1.2 宽 + dx2.5 会外扩到 694..701。
    let dx = 2.0;
    let dy = 4.0;
    let arm = 1.0;
    let stroke = Stroke::new(1.0, color);
    for dir in [-1.0_f32, 1.0] {
        let tip = pos2(c.x, c.y + dir * dy);
        painter.line_segment([pos2(c.x - dx, c.y + dir * arm), tip], stroke);
        painter.line_segment([tip, pos2(c.x + dx, c.y + dir * arm)], stroke);
    }
}


/// 卡片右上角的一枚「展开 / 收起」箭头（真机翻译页每卡两枚：∧ 收起、∨ 展开）。
///
/// 几何与下拉右侧的 ⇕ 同源（同一份 `paint_chevrons` 常数），这里只画一半。
pub fn chevron_hit(ui: &mut Ui, center: Pos2, up: bool, key: &str) -> bool {
    let rect = Rect::from_center_size(center, vec2(16.0, 16.0));
    let resp = ui.interact(rect, ui.scope_id().with(("chev", key, up)), Sense::click());
    let color = if resp.hovered() {
        theme::text()
    } else {
        theme::text_dim()
    };
    let dx = 2.3;
    let dy = 3.5;
    let arm = 1.0;
    let dir = if up { -1.0_f32 } else { 1.0 };
    let tip = pos2(center.x, center.y + dir * dy);
    let stroke = Stroke::new(1.2, color);
    ui.painter().line_segment([pos2(center.x - dx, center.y + dir * arm), tip], stroke);
    ui.painter().line_segment([tip, pos2(center.x + dx, center.y + dir * arm)], stroke);
    resp.clicked()
}

/// 弹出按钮的**外观**（底 + 文字 + 右侧 ⇕），全项目唯一实现。
/// 正常态、禁用态只是换色，几何一律走这里，避免两套圆角/内边距。
pub fn paint_popup_face(
    p: &Painter,
    rect: Rect,
    label: &str,
    bg: Color32,
    fg: Color32,
    chevron: Color32,
) {
    p.rect_filled(rect, cr(6), bg);
    // 必须走 ink 居中（`text_ink_left`）：`Painter::text` 配 `Align2::LEFT_CENTER`
    // 是按**行高盒**居中，苹方的行高盒比字形 ink 高、且 y_offset 已挪 -3，
    // 结果文字整体偏上 2.5px（实测 ink 109..121，真机 113..123）。
    // 下拉值字号是 12（真机「手动选择」4 字 ink 宽 47 ≈ 12×4），
    // 标题才是 13（「录制格式」ink 51）；早先统一用 13 导致值比标题还宽。
    text_ink_left(
        p,
        Rect::from_min_max(
            // 左内距 10、整块比按钮低 1：真机 ink 起点 (570,113)、按钮 560..709/108..127，
            // 即 AppKit 的"行盒居中 + 光学下移 0.5~1"；我方按 ink 居中会正好高 1px。
            pos2(rect.min.x + 10.0, rect.min.y + 1.0),
            pos2(rect.max.x - 24.0, rect.max.y + 1.0),
        ),
        label,
        theme::text_small(),
        fg,
        f32::INFINITY,
    );
    // chevron 中心比按钮几何中心低 0.5：真机 ink 114..122（中心 118），
    // 按钮 108..127（中心 117.5）——同样是 AppKit 的光学居中。
    // 箭头峰值真机 219，比下拉文字 226 略暗：直接给 text() 会到 242。
    paint_chevrons(
        p,
        pos2(rect.max.x - 12.0, rect.center().y + 1.0),
        chevron.gamma_multiply(0.9),
    );
}

/// **禁用**的弹出按钮：只显示当前值，点不开、无 hover。
///
/// 真机录制页「麦克风输入设备」行：麦克风关着时整行禁用，
/// 底色比正常下拉暗一档 (55,58,63)，文字 (105,107,112)，右侧仍有 ⇕ 但同为灰。
pub fn popup_choice_off(ui: &mut Ui, width: f32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::hover());
    paint_popup_face(
        ui.painter(),
        rect,
        label,
        theme::control_bg_off(),
        theme::text_off_dim(),
        theme::text_off_dim(),
    );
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
    footer: Option<&str>,
) -> Option<Pick<T>> {
    popup_choice_sized_bg(
        ui,
        id,
        width,
        CONTROL_H,
        (width * 1.5).max(160.0),
        current,
        items,
        label,
        footer,
        None,
    )
}

/// `popup_choice` 的可变尺寸版本：`height` 是按钮高、`menu_w` 是弹出菜单宽。
///
/// 真机两处实测不同：录制页是行内下拉（宽 149 / 高 20 / 菜单 223 宽），
/// 文字识别页是整行下拉（宽 451 / **高 24** / 菜单只有 200 宽）。
/// 其它页面一律走上面的 `popup_choice`，不要各自复制一份绘制。
#[allow(clippy::too_many_arguments)]
pub fn popup_choice_sized<T: PartialEq + Clone + 'static>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    height: f32,
    menu_w: f32,
    current: &T,
    items: &[T],
    label: impl Fn(&T) -> String,
    footer: Option<&str>,
) -> Option<Pick<T>> {
    popup_choice_sized_bg(ui, id, width, height, menu_w, current, items, label, footer, None)
}

/// `popup_choice_sized` 的**面底色可覆盖**版本：文字识别页的下拉浮在窗口底上
/// （真机 (57,60,68)），行内下拉浮在卡片上（(65,67,74)），同一控件的底色随背景变，
/// 所以底色是参数而不是常量。两者共用同一份绘制，不允许各写一遍。
#[allow(clippy::too_many_arguments)]
pub fn popup_choice_sized_bg<T: PartialEq + Clone + 'static>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    height: f32,
    menu_w: f32,
    current: &T,
    items: &[T],
    label: impl Fn(&T) -> String,
    footer: Option<&str>,
    face_bg: Option<Color32>,
) -> Option<Pick<T>> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let base = face_bg.unwrap_or_else(theme::select_bg);
    let bg = if resp.hovered() {
        theme::control_bg_hover()
    } else {
        base
    };
    // 箭头也用前景白：真机箭头最亮像素 (219,219,220)，与下拉文字 (226,226,227) 同级，
    // 用 text_dim 会暗一大截（看起来像禁用）。
    paint_popup_face(ui.painter(), rect, &label(current), bg, theme::text(), theme::text());

    // 菜单用 Area 手绘：`egui::Popup::menu` 的子 Ui 实测画不出文字（底色能画、label 全丢），
    // 换成 Foreground 层的 Area 后完全正常，且宽度/位置完全可控。
    // 用**字符串定值 id**：`ui.make_persistent_id` 依赖 ui.id，行内 scope 变化时会丢状态。
    let open_id = egui::Id::unique(("ccwin-popup-open", id));
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let menu_id = egui::Id::unique(("ccwin-popup-menu", id));
    if resp.clicked() {
        open = !open;
    }
    // 真机（AppKit NSPopUpButton）实测三条：
    //   1) 菜单**当前选中项压在按钮上**（选中行中心 == 按钮中心），所以菜单顶可能高于按钮顶；
    //   2) 行高 24、菜单上下 padding 3、行左右各缩 4、选中行圆角 8；
    //   3) 菜单宽 = 按钮宽 × 1.5，**允许溢出窗口被裁**（真机就是裁的，不是收进窗口）。
    //
    // 绘制**直接往 Foreground 层画**（`layer_painter`），不走 Area/Frame：
    // Area 在本版本里连 `Frame::fill(RED)` 都画不出来（实测 0 红像素），
    // 而 layer_painter 是纯 mesh 提交，必画、且 clip 就是整屏，越界自然被窗口裁掉。
    let row_h = 24.0;
    let row_pad = 3.0;
    let rows = items.len() + usize::from(footer.is_some());
    let sel_idx = items.iter().position(|it| it == current).unwrap_or(0) as f32;
    let menu_rect = Rect::from_min_size(
        pos2(
            rect.min.x - 5.0,
            rect.center().y - (sel_idx + 0.5) * row_h - row_pad,
        ),
        vec2(menu_w, rows as f32 * row_h + row_pad * 2.0),
    );
    let row_at = |p: Pos2| -> Option<usize> {
        if menu_rect.x_range().contains(p.x) && p.y >= menu_rect.min.y + row_pad {
            let i = ((p.y - menu_rect.min.y - row_pad) / row_h).floor();
            if i >= 0.0 && (i as usize) < rows {
                return Some(i as usize);
            }
        }
        None
    };

    let mut out = None;
    if open {
        let pointer = ui.input(|i| i.pointer.hover_pos());
        // 用 **press** 而不是 click：release 那一帧 `any_click()` 实测恒为 false
        // （点击被判成拖动），只有 `any_pressed()` 可靠。
        let (clicked, click_pos) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let hover_row = pointer.and_then(row_at);
        // **Area 只用来“建立这一层”**：layer 不建立时，painter 提交的 mesh 会被整帧丢弃。
        // 这是踩了两轮的坑——`layer_painter` 单独用画不出任何东西，`Frame` 在
        // `interactable(false)` 的 Area 里也画不出。层建好之后全部用 `ui.painter()`
        // 直接按坐标提交，不 allocate、不依赖布局，几何完全可控。
        let texts: Vec<(String, bool)> = items
            .iter()
            .map(|it| (label(it), it == current))
            .chain(footer.map(|f| (f.to_owned(), false)))
            .collect();
        egui::Area::new(menu_id)
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                let p = ui.painter();
                p.rect_filled(menu_rect, cr(10), theme::popup_bg());
                p.rect_stroke(
                    menu_rect,
                    cr(10),
                    Stroke::new(1.0, theme::stroke_subtle()),
                    egui::StrokeKind::Inside,
                );
                for (i, (text, selected)) in texts.iter().enumerate() {
                    let row_rect = Rect::from_min_size(
                        pos2(
                            menu_rect.min.x + 4.0,
                            menu_rect.min.y + row_pad + i as f32 * row_h,
                        ),
                        // 高亮条宽 = min(按钮宽, 菜单宽) − 1：录制页菜单比按钮宽（条 = 按钮宽 −1），
                        // 文字识别页菜单比按钮窄（条 = 菜单宽 −1），两处都能对上。
                        vec2(width.min(menu_w) - 1.0, row_h),
                    );
                    let bg = if *selected {
                        theme::menu_selected()
                    } else if hover_row == Some(i) {
                        theme::control_bg()
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    if bg != egui::Color32::TRANSPARENT {
                        p.rect_filled(row_rect, cr(8), bg);
                    }
                    let cy = row_rect.center().y;
                    // 真机：勾选相对行左 +9、文字相对行左 +25.5（实测 462/478.5，行左 453）。
                    let x = row_rect.min.x + 9.0;
                    if *selected {
                        p.text(
                            pos2(x, cy),
                            Align2::LEFT_CENTER,
                            "✓",
                            theme::text_label(),
                            theme::text(),
                        );
                    }
                    p.text(
                        pos2(x + 16.5, cy),
                        Align2::LEFT_CENTER,
                        text,
                        theme::text_label(),
                        theme::text(),
                    );
                }
            });

        if clicked {
            if let Some(pos) = click_pos {
                if let Some(i) = row_at(pos) {
                    if i < items.len() {
                        out = Some(Pick::Item(items[i].clone()));
                    } else if footer.is_some() {
                        out = Some(Pick::Footer);
                    }
                    if out.is_some() {
                        open = false;
                    }
                } else if !rect.contains(pos) && !menu_rect.contains(pos) {
                    open = false;
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    out
}

/// 下拉选择结果。`Footer` 是「恢复默认」这类动作项 —— 真机它是菜单最后一项，
/// 点完落成某个预设（标签也变回那一项），所以它不进 `items` 列表。
pub enum Pick<T> {
    Item(T),
    Footer,
}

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

/// 竖向渐变填满一个**直角**矩形 —— 用于铺满 `rect` 后再由调用方补圆角。
///
/// egui 的 `Mesh` 不支持圆角，`rect_filled` 又不支持渐变。
/// 所以「圆角 + 渐变」必须两步做：先铺直角渐变，再用 [`paint_corner_arcs`] 盖上四角。
pub fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    paint_gradient(painter, rect, top, bottom, false);
}

/// 横向渐变（左 → 右）—— 顶栏底色用：真机左上 (35,42,55) → 右上 (28,34,46)。
pub fn paint_horizontal_gradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    paint_gradient(painter, rect, left, right, true);
}

/// 渐变的**唯一实现**：四角着色 + 两个三角形。`horizontal` 决定哪两端同色。
fn paint_gradient(
    painter: &egui::Painter,
    rect: Rect,
    a: Color32,
    b: Color32,
    horizontal: bool,
) {
    let (tl, tr, bl, br) = if horizontal {
        (a, b, a, b)
    } else {
        (a, a, b, b)
    };
    let mut mesh = egui::Mesh::default();
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// 用 `color` 覆盖 `rect` 的四个**圆角之外**的小区域，把直角“削”成圆角。
///
/// 配合 [`paint_vertical_gradient`] 使用：渐变铺满整块 → 四角补背景色 → 视觉上是圆角渐变。
pub fn paint_corner_arcs(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    if radius <= 0.0 {
        return;
    }
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    // (圆心, 角点, 起始角, 结束角)，角度按屏幕坐标（y 向下）
    let corners = [
        (
            pos2(rect.min.x + r, rect.min.y + r),
            rect.left_top(),
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
        ),
        (
            pos2(rect.max.x - r, rect.min.y + r),
            rect.right_top(),
            1.5 * std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        ),
        (
            pos2(rect.max.x - r, rect.max.y - r),
            rect.right_bottom(),
            0.0,
            0.5 * std::f32::consts::PI,
        ),
        (
            pos2(rect.min.x + r, rect.max.y - r),
            rect.left_bottom(),
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
        ),
    ];
    const STEPS: usize = 8;
    for (center, corner, a0, a1) in corners {
        let mut pts = Vec::with_capacity(STEPS + 1);
        for s in 0..=STEPS {
            let t = a0 + (a1 - a0) * (s as f32 / STEPS as f32);
            pts.push(pos2(center.x + r * t.cos(), center.y + r * t.sin()));
        }
        // 角点 → 弧上的每段，组成弓形（= 直角区域减掉圆角）
        for s in 0..STEPS {
            painter.add(egui::Shape::convex_polygon(
                vec![corner, pts[s], pts[s + 1]],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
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

    let title_galley = p.layout_no_wrap(title.to_owned(), theme::text_link_medium(), theme::text());
    p.galley(
        pos2(
            rect.min.x + ROW_PAD,
            rect.min.y + crate::layout::row::LINK_TITLE_DY + dy - title_galley.size().y / 2.0,
        ),
        title_galley.clone(),
        theme::text(),
    );

    if let Some((text, fg, bg)) = badge {
        let g = p.layout_no_wrap(text.to_owned(), theme::text_tiny(), fg);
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
        p.text(brect.center(), Align2::CENTER_CENTER, text, theme::text_tiny(), fg);
    }

    p.text(
        pos2(rect.min.x + ROW_PAD, rect.min.y + crate::layout::row::LINK_SUB_DY + dy),
        Align2::LEFT_CENTER,
        subtitle,
        theme::text_link_sub(),
        theme::text_dim(),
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

// ---- 小按钮与路径行（文件与输出页）----

/// 行内小按钮（真机「选择」「显示」：高 20、圆角 6、左右 padding 8、11pt）。
/// 全项目只此一份，禁止页面里再 `ui.button` 自造小按钮。
pub fn small_button(ui: &mut Ui, label: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::text_link_sub(),
        theme::text(),
    );
    let w = galley.size().x + crate::layout::files::CHIP_PAD_X;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CONTROL_H), Sense::click());
    let bg = if resp.hovered() {
        theme::control_bg_hover()
    } else {
        theme::control_bg()
    };
    ui.painter().rect_filled(rect, cr(crate::layout::control::RADIUS), bg);
    text_ink_centered(
        ui.painter(),
        rect,
        label,
        theme::text_link_sub(),
        theme::text(),
        f32::INFINITY,
    );
    resp.clicked()
}

/// 卡片内的「组标题」行：真机每张卡顶部有一行小字组名（「保存路径」）。
pub fn group_label(ui: &mut Ui, text: &str) {
    let h = crate::layout::files::GROUP_H;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + ROW_PAD, rect.min.y), pos2(rect.max.x, rect.max.y)),
        text,
        theme::text_link_regular(),
        theme::text(),
        f32::INFINITY,
    );
}

/// 路径行的返回动作。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PathAction {
    /// 选择目录
    Pick,
    /// 在 Finder / 资源管理器中显示
    Reveal,
}

/// 「左侧标题 + 固定列路径文字 + 选择/显示两个小按钮」的行。
///
/// 真机实测：标题 ink 起 `行左+0`，路径文字 ink 起 `行左+136`（左对齐，不是右对齐），
/// 两个按钮各 44 宽、间距 4、组右端 = 行右 − 14。
pub fn row_path(
    ui: &mut Ui,
    title: &str,
    path_text: &str,
    pick_label: &str,
    reveal_label: &str,
) -> Option<PathAction> {
    use crate::layout::files::{BTN_GAP, BTN_W, PATH_DX, ROW_H};
    // 同一张卡里会有多行「选择/显示」，按钮 id 必须每行唯一，
    // 这里先给本行取一个自增 id，再在行内拼序号。
    let row_id = ui.next_auto_id();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());

    text_ink_left(
        ui.painter(),
        Rect::from_min_max(pos2(rect.min.x + ROW_PAD, rect.min.y), pos2(rect.max.x, rect.max.y)),
        title,
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );

    // 路径文字：左对齐固定在路径列，垂直居中。
    let p = ui.painter();
    let galley = p.layout_no_wrap(path_text.to_owned(), theme::text_link_sub(), theme::text_dim());
    let gh = galley.size().y;
    let ink_dy = p
        .layout_no_wrap("Hg".to_owned(), theme::text_link_sub(), theme::text_dim())
        .mesh_bounds
        .center()
        .y
        - gh / 2.0;
    p.galley(
        pos2(rect.min.x + PATH_DX, rect.center().y - gh / 2.0 - ink_dy),
        galley,
        theme::text_dim(),
    );

    // 两个小按钮：右端贴行右 − 11（真机「显示」按钮右沿 694），左起倒推。
    let group_right = rect.max.x - crate::layout::files::BTN_RIGHT;
    let mut cx = group_right - (BTN_W * 2.0 + BTN_GAP);
    let mut out = None;
    for (i, (label, act)) in [(pick_label, PathAction::Pick), (reveal_label, PathAction::Reveal)]
        .into_iter()
        .enumerate()
    {
        let r = Rect::from_min_max(
            pos2(cx, rect.center().y - CONTROL_H / 2.0),
            pos2(cx + BTN_W, rect.center().y + CONTROL_H / 2.0),
        );
        // 每行都有同名的两个按钮，id 必须带上行内唯一序号，
        // 否则第二行会爆 "First use of widget with same id"。
        let resp = ui.interact(r, row_id.with(("row-path-btn", i)), Sense::click());
        let bg = if resp.hovered() {
            theme::control_bg_hover()
        } else {
            theme::control_bg()
        };
        ui.painter()
            .rect_filled(r, cr(crate::layout::control::RADIUS), bg);
        text_ink_centered(
            ui.painter(),
            r,
            label,
            theme::text_link_sub(),
            theme::text(),
            f32::INFINITY,
        );
        if resp.clicked() {
            out = Some(act);
        }
        cx += BTN_W + BTN_GAP;
    }
    ui.advance_cursor_after_rect(rect);
    out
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
        .rect_filled(rect, cr(crate::layout::control::RADIUS), theme::field_bg());
    let inner = rect.shrink2(vec2(crate::layout::files::FIELD_PAD_X, 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    egui::TextEdit::singleline(value)
        .id(ui.scope_id().with(id))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(theme::text_mono(11.0))
        .text_color(theme::text())
        .align(egui::Align2::LEFT_CENTER)
        .show(&mut child)
        .response
        .changed()
}

/// 模板行：标题 + 输入框 + 下面一行灰字预览（真机行高 63/64）。
/// 返回 `(模板是否被改, 输入框当前是否有焦点)`。
pub fn row_template(
    ui: &mut Ui,
    title: &str,
    ext: &str,
    id: &str,
    value: &mut String,
    ctx: &capcap_core::naming::ExpandCtx,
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
        theme::text_link_regular(),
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
    let name = format!("{}.{}", capcap_core::naming::expand(value, ctx), ext);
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
        .layout_no_wrap(label.to_owned(), theme::text_link_sub(), theme::text());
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
        theme::text_link_sub(),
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
        theme::text_link_regular(),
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
            .layout_no_wrap((*label).to_owned(), theme::text_link_sub(), theme::text());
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
        text_ink_centered(ui.painter(), r, label, theme::text_link_sub(), theme::text(), f32::INFINITY);
        if resp.clicked() {
            clicked = Some(*var);
        }
        right = r.min.x - gap;
    }
    clicked
}

/// 单行输入框：**全项目唯一实现**（图床页的密钥 / 桶名 / 地域等都用它）。
///
/// 真机的框是"深色半透明底 + 1px 亮描边 + 6 圆角，文字距左沿 7px"，
/// 而 egui 的 `TextEdit` 自带一整圈 padding 和选中底色。所以这里自己画底，
/// `TextEdit` 只负责文字与光标（`frame(false)`）。
pub fn ih_text_field(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    text: &mut String,
    placeholder: &str,
    secret: bool,
) -> egui::Response {
    let p = ui.painter();
    // 真机输入框**没有描边**，只有一块 23 高的圆角底（R0 实测：233..255 全是 (35,34,33)，
    // 上下都没有亮线）。我方以前多画了一圈 `input_stroke`，上下各吃掉 1px，
    // 于是框看起来矮 2px、还多出一道边。
    p.rect_filled(rect, cr(crate::layout::control::RADIUS), theme::input_bg());

    let inner = Rect::from_min_max(
        pos2(rect.min.x + 6.0, rect.min.y + 1.0),
        pos2(rect.max.x - 6.0, rect.max.y - 1.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        // 真机设置页所有输入框内文字都是 11pt（3x 放大实测 ink 高 11），
        // 14pt 会让长 URL 提前省略（翻译页 base_url 被截成 chat/complet…）。
        .font(theme::text_link_sub())
        .text_color(theme::text())
        .password(secret)
        .hint_text(
            egui::RichText::new(placeholder)
                .font(theme::text_link_sub())
                .color(theme::text_dim()),
        )
        .desired_width(inner.width());
    edit.show(&mut child).response.response
}

/// 小号按钮（高可指定）：图床展开卡里的「清空 / 保存 / 设为默认」。
///
/// 与 `chip_button` 的区别只有高度：那一个是 26，真机这三个是 20。
pub fn ih_button(ui: &mut Ui, rect: Rect, text: &str, enabled: bool) -> bool {
    // id 必须带位置：同一页现在有多张卡各有一组「清空 / 保存」，
    // 只按文字取 id 会撞车，egui 直接弹 "First use of widget ID" 红条。
    let id = ui
        .scope_id()
        .with((text, rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered() && enabled;
    // 真机禁用态**没有底色**：底色采样 (48,52,57) 与卡底 (47,50,57) 相同，
    // 只有字变灰（峰值 78）。旧假设"禁用保留底色"是错的。
    let bg = if !enabled {
        None
    } else if hovered {
        Some(theme::control_disabled())
    } else {
        Some(theme::control_bg())
    };
    if let Some(bg) = bg {
        ui.painter().rect_filled(rect, cr(6), bg);
    }
    text_ink_centered(
        ui.painter(),
        rect,
        text,
        // 真机「清空」墨迹 21×10，13pt 会到 24×13，偏大一档 → NOTE 档（10.8）。
        theme::text_note(),
        // 真机禁用按钮字最亮 78（≈(75,77,82)），text_dim 172 明显过亮。
        if enabled { theme::text() } else { theme::text_btn_off() },
        // 按钮文字**永不换行**：真机「设为默认」字宽 43 > 框宽 41，允许左右各溢 1px，
        // 早期传 rect.width() 会让它折成两行。
        rect.width().max(240.0),
    );
    enabled && resp.clicked()
}

/// 状态胶囊：小圆点 + 文案（真机「无效的配置」是橙点 + 暗橙字）。
pub fn status_pill(p: &Painter, left: f32, center_y: f32, text: &str, ok: bool) {
    let color = if ok {
        theme::text_dim()
    } else {
        theme::status_warn()
    };
    // 真机状态行是**一颗胶囊**（R0 实测：底 (76,64,59)、左 287、y 432..449、圆角 9、
    // 圆点 ⌀6 起于 +7、文字起于 +20、右内边距 9），不是"圆点 + 裸文字"。
    // 底色 = 前景色 14% 叠在卡底上（(76,64,59) 正好是 (240,151,72) 的 14%）。
    let galley = p
        .ctx()
        .fonts_mut(|f| f.layout(text.to_owned(), theme::text_link_sub(), color, f32::INFINITY));
    let ink = galley.mesh_bounds;
    let (pad_l, dot, gap, pad_r, h) = (7.0, 6.0, 3.0, 7.0, 18.0);
    let w = pad_l + dot + gap + ink.width() + pad_r;
    let rect = Rect::from_min_size(pos2(left, center_y - h / 2.0), vec2(w, h));
    // 注意 egui 的 Color32 是**预乘**的：不能先造带 alpha 的颜色再混，
    // 那样 alpha 会被乘两次（实测底变成 47,48,54，比卡底还暗）。直接 lerp 分量。
    let bg = if ok {
        blend_over(color, theme::card_bg(), 0.13)
    } else {
        theme::status_warn_bg()
    };
    p.rect_filled(rect, cr(9), bg);
    let dot_rect = Rect::from_center_size(
        pos2(left + pad_l + dot / 2.0, center_y),
        Vec2::splat(dot),
    );
    p.rect_filled(dot_rect, CornerRadius::from(3), color);
    // 按**墨迹**居中（`galley.size()` 含行距，直接用会整体偏上 3px）
    let text_pos = pos2(left + pad_l + dot + gap - ink.min.x, center_y - ink.center().y);
    p.galley(text_pos, galley, color);
}

/// 把带 alpha 的颜色叠到不透明底色上，得到不透明结果。
fn blend_over(fg: Color32, bg: Color32, a: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * a + y as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(f(fg.r(), bg.r()), f(fg.g(), bg.g()), f(fg.b(), bg.b()))
}

/// 等宽日志框：深底 + 橙字 + 自动换行（真机展开卡最下面那一块）。
///
/// 换行用的是**悬挂缩进**：续行不顶格，而是对齐到时间戳之后那段文字的起点
/// （真机 `[11:55:59] 缺少必填字段: accessKeyId, secretAccessKey,`
/// 换行后 `accountId, bucket` 与 `缺少` 左对齐）。早先顶格回绕，续行会跑到
/// `[` 下面，和真机差一条时间戳的宽度。
pub fn log_box(p: &Painter, rect: Rect, lines: &[String]) {
    p.rect_filled(rect, cr(6), theme::log_bg());
    let inset = 7.0;
    let avail = rect.width() - 14.0;
    let mut y = rect.min.y + 7.0;
    for line in lines {
        // `[HH:MM:SS] ` 前缀：悬挂缩进的宽度就是它的墨迹宽度。
        let (prefix, rest) = match line.find("] ") {
            Some(i) => line.split_at(i + 2),
            None => ("", line.as_str()),
        };
        let mut x0 = rect.min.x + inset;
        let mut first_w = avail;
        if !prefix.is_empty() {
            let pg = p.ctx().fonts_mut(|f| {
                f.layout(
                    prefix.to_owned(),
                    theme::text_mono(11.0),
                    theme::status_warn(),
                    f32::INFINITY,
                )
            });
            let pw = pg.size().x;
            p.galley(pos2(x0, y), pg, theme::status_warn());
            x0 += pw;
            first_w -= pw;
        }
        // 整段按「去掉前缀后的可用宽」排版，然后整体画在 x0：
        // 首行紧跟时间戳，续行左沿也落在 x0 —— 这就是悬挂缩进。
        let g = p.ctx().fonts_mut(|f| {
            f.layout(
                rest.to_owned(),
                theme::text_mono(11.0),
                theme::status_warn(),
                first_w.max(40.0),
            )
        });
        p.galley(pos2(x0, y), g.clone(), theme::status_warn());
        y += g.size().y + 2.0;
    }
}

/// 眼睛图标（显示/隐藏密钥）：**全项目唯一实现**。
///
/// 真机是标准 eye 形：两段贝塞尔合成杏仁轮廓 + 中间实心瞳孔。
/// 早先用"圆环 + 圆点"占位，在 2x 对比里一眼就能看出不是眼睛。
pub fn paint_eye(p: &egui::Painter, center: Pos2, open: bool) {
    use egui::epaint::CubicBezierShape;
    let w = 5.0;
    let h = 3.4;
    let color = theme::text_dim();
    let mk = || egui::epaint::PathStroke::new(1.0, color);
    let (cx, cy) = (center.x, center.y);
    // 上弧：左眼尾 → 眼顶 → 右眼尾
    p.add(CubicBezierShape::from_points_stroke(
        [
            pos2(cx - w, cy),
            pos2(cx - w * 0.45, cy - h),
            pos2(cx + w * 0.45, cy - h),
            pos2(cx + w, cy),
        ],
        false,
        egui::Color32::TRANSPARENT,
        mk(),
    ));
    // 下弧：镜像
    p.add(CubicBezierShape::from_points_stroke(
        [
            pos2(cx + w, cy),
            pos2(cx + w * 0.45, cy + h),
            pos2(cx - w * 0.45, cy + h),
            pos2(cx - w, cy),
        ],
        false,
        egui::Color32::TRANSPARENT,
        mk(),
    ));
    if open {
        p.circle_filled(center, 1.9, color);
    } else {
        // 隐藏态：眼上一条斜杠（真机同款遮挡）
        p.line_segment(
            [pos2(cx - w, cy + h), pos2(cx + w, cy - h)],
            egui::Stroke::new(1.0, color),
        );
    }
}
