//! 行容器与行控件：分隔线、开关行、带右侧控件的行、滑杆行。

use egui::{pos2, vec2, Align, Color32, Layout, Painter, Rect, Sense, Stroke, Ui, UiBuilder};

use crate::layout::shortcuts::BLOCK_RADIUS;
use crate::theme;

use super::{paint_surface, paint_toggle_ex, text_ink_left, text_ink_right};
use super::{CONTROL_H, ROW_H, ROW_H_SUB, ROW_PAD, TOGGLE_H, TOGGLE_W};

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
    // 单层表面：行块不再有自己的底与描边，只用 1px 极淡线分隔。
    paint_surface(ui.painter(), rect, BLOCK_RADIUS, theme::bg_card(), None);
    ui.painter().line_segment(
        [pos2(rect.min.x, rect.max.y), pos2(rect.max.x, rect.max.y)],
        Stroke::new(1.0, theme::border_divider()),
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
        Stroke::new(1.0, theme::border_divider()),
    );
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
    let t = crate::widgets::toggle_progress(ui, resp.id, *on, resp.clicked());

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
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
    }

    let trect = Rect::from_center_size(
        pos2(rect.max.x - ROW_PAD - TOGGLE_W / 2.0, rect.center().y),
        vec2(TOGGLE_W, TOGGLE_H),
    );
    // 全项目统一一种开关（44×20、圆把手）：不按行高/页面切换形状。
    paint_toggle_ex(p, trect, t, ui.is_enabled(), resp.hovered(), resp.has_focus());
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
    let t = crate::widgets::toggle_progress(ui, resp.id, *on, resp.clicked());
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
            theme::text_body_medium(),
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
    paint_toggle_ex(p, trect, t, ui.is_enabled(), resp.hovered(), resp.has_focus());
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
    pub filled: bool,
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
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        text_ink_right(
            p,
            title_rect,
            &label,
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );

        let track = Rect::from_min_max(
            pos2(rect.min.x + ROW_PAD, rect.min.y + self.slider_dy),
            pos2(rect.max.x - ROW_PAD, rect.min.y + self.slider_dy + crate::slider::metrics::H),
        );
        let mut v = self.value;
        let (_, changed) = crate::slider::show_in_opts(
            ui,
            self.id,
            track,
            &mut v,
            self.range,
            crate::slider::Options {
                filled: self.filled,
                ticks: Some(self.ticks),
            },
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
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );
    text_ink_left(
        p,
        Rect::from_min_size(
            pos2(rect.min.x + ROW_PAD, rect.min.y + text_dy - 8.0),
            vec2(rect.width() - ROW_PAD, 16.0),
        ),
        subtitle,
        theme::text_sub(),
        theme::text_secondary(),
        f32::INFINITY,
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
    let t = crate::widgets::toggle_progress(ui, resp.id, *on, resp.clicked());
    let p = ui.painter();
    paint_row_two_lines(p, rect, title, subtitle, title_dy, text_dy);
    // 双行开关行也用同一套开关（44×20、圆把手）；不再有"大号胶囊把手"变体。
    let trect = Rect::from_center_size(
        // 中心再上提 0.5：真机滑块 ink 与轨道中心差半像素（AppKit 是光学居中）。
        pos2(rect.max.x - ROW_PAD - TOGGLE_W / 2.0, rect.center().y - 0.5),
        vec2(TOGGLE_W, TOGGLE_H),
    );
    paint_toggle_ex(p, trect, t, ui.is_enabled(), resp.hovered(), resp.has_focus());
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
        theme::text_body_medium(),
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
