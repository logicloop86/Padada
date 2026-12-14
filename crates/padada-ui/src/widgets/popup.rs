//! 弹出式选择：按钮外观、菜单绘制与几何命中（不走 egui::Popup）。

use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};

use super::{text_ink_right, CONTROL_H};

// ---- 弹出式选择 ----

/// 上下两个 chevron，padada 的弹出按钮用它表示「可展开」。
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


/// `chevron_hit` 的命中框边长。调用方留空位时用它，避免再写一个 16。
pub const CHEVRON_HIT: f32 = 16.0;

/// 卡片右上角的一枚「展开 / 收起」箭头（真机翻译页每卡两枚：∧ 收起、∨ 展开）。
///
/// 几何与下拉右侧的 ⇕ 同源（同一份 `paint_chevrons` 常数），这里只画一半。
/// `hint` 非空时作为悬停说明；空字符串表示不额外提示。
pub fn chevron_hit(ui: &mut Ui, center: Pos2, up: bool, key: &str, hint: &str) -> bool {
    let rect = Rect::from_center_size(center, vec2(CHEVRON_HIT, CHEVRON_HIT));
    let mut resp = ui.interact(rect, ui.scope_id().with(("chev", key, up)), Sense::click());
    resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !hint.is_empty() {
        resp = resp.on_hover_text(hint);
    }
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
    border: Color32,
    border_w: f32,
) {
    p.rect_filled(rect, cr(crate::layout::control::RADIUS), bg);
    p.rect_stroke(
        rect,
        cr(crate::layout::control::RADIUS),
        Stroke::new(border_w, border),
        egui::StrokeKind::Inside,
    );
    // 必须走 ink 居中（`text_ink_left`）：`Painter::text` 配 `Align2::LEFT_CENTER`
    // 是按**行高盒**居中，苹方的行高盒比字形 ink 高、且 y_offset 已挪 -3，
    // 结果文字整体偏上 2.5px（实测 ink 109..121，真机 113..123）。
    // 下拉值字号是 12（真机「手动选择」4 字 ink 宽 47 ≈ 12×4），
    // 标题才是 13（「录制格式」ink 51）；早先统一用 13 导致值比标题还宽。
    // 单行省略：超长值绝不撑爆/折行；完整值由调用方挂 Tooltip。
    super::text_ink_left_ellipsis(
        p,
        Rect::from_min_max(
            pos2(rect.min.x + 10.0, rect.min.y + 1.0),
            pos2(rect.max.x - 24.0, rect.max.y + 1.0),
        ),
        label,
        theme::text_body(),
        fg,
        (rect.width() - 34.0).max(20.0),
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
        theme::control_disabled(),
        theme::text_disabled(),
        theme::text_disabled(),
        theme::border_card(),
        1.0,
    );
}

/// 菜单度量（规范 3.5）。
pub const MENU_ROW_H: f32 = 34.0;
pub const MENU_PAD: f32 = 6.0;
pub const MENU_RADIUS: u8 = 12;
pub const MENU_ROW_RADIUS: u8 = 7;
/// 菜单最大高度（超出走细滚动条）。
pub const MENU_MAX_H: f32 = 280.0;

/// 触发器当前填充态（Focus 是独立外环，不参与此优先级）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerState {
    Disabled,
    Active,
    Hover,
    Normal,
}

pub fn trigger_state(enabled: bool, active: bool, hovered: bool) -> TriggerState {
    if !enabled {
        TriggerState::Disabled
    } else if active {
        TriggerState::Active
    } else if hovered {
        TriggerState::Hover
    } else {
        TriggerState::Normal
    }
}

/// 触发器描边：Focus 1.5 border_focus，否则 1 border_input。
pub fn trigger_border(focused: bool) -> (f32, Color32) {
    if focused {
        (1.5, theme::border_focus())
    } else {
        (1.0, theme::border_input())
    }
}

/// 菜单落点：默认贴按钮左下展开；超出窗口时水平/垂直翻转或夹回窗口内。
///
/// 规范 2.1 已废止「像 AppKit 一样向右溢出被窗口裁切」，菜单必须完整可见。
pub fn menu_pos(button: Rect, size: egui::Vec2, screen: Rect) -> Pos2 {
    let margin = 4.0;
    let mut x = button.min.x - 5.0;
    let max_x = (screen.max.x - size.x - margin).max(screen.min.x + margin);
    x = x.clamp(screen.min.x + margin, max_x);
    // 规范 3.5：常规在按钮下方弹出；底边放不下再翻到按钮上方。
    let mut y = button.max.y + margin;
    if y + size.y > screen.max.y - margin {
        y = button.min.y - size.y - margin;
    }
    let max_y = (screen.max.y - size.y - margin).max(screen.min.y + margin);
    y = y.clamp(screen.min.y + margin, max_y);
    pos2(x, y)
}

/// 键盘移动高亮行：上下循环、Home/End 跳首尾。
pub fn move_highlight(current: usize, rows: usize, key: egui::Key) -> usize {
    if rows == 0 {
        return 0;
    }
    match key {
        egui::Key::ArrowDown => (current + 1) % rows,
        egui::Key::ArrowUp => (current + rows - 1) % rows,
        egui::Key::Home => 0,
        egui::Key::End => rows - 1,
        _ => current,
    }
}

/// 弹出式单选框。外观：宽 `width`、高 28、圆角 6、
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

/// 下拉/右键菜单的公共绘制（组件总览直接复用）。
///
/// `selected` 是当前值所在行（蓝底白字 + ✓），`active` 是键盘/悬停高亮行。
/// 几何与命中都基于 `MENU_ROW_H`/`MENU_PAD`，与 `popup_choice` 完全同源。
pub fn paint_menu(
    p: &Painter,
    menu_rect: Rect,
    texts: &[String],
    selected: Option<usize>,
    active: Option<usize>,
) {
    paint_menu_scrolled(p, menu_rect, texts, selected, active, 0.0);
}

/// 带滚动偏移的菜单绘制：超高菜单只显示前 280px，滚轮上下移动内容。
pub fn paint_menu_scrolled(
    p: &Painter,
    menu_rect: Rect,
    texts: &[String],
    selected: Option<usize>,
    active: Option<usize>,
    scroll: f32,
) {
    let menu_w = menu_rect.width();
    super::paint_elevation(p, menu_rect, MENU_RADIUS, super::Elevation::Float);
    p.rect_filled(menu_rect, cr(MENU_RADIUS), theme::bg_popover());
    p.rect_stroke(
        menu_rect,
        cr(MENU_RADIUS),
        Stroke::new(1.0, theme::border_popover()),
        egui::StrokeKind::Inside,
    );
    let clip = p.with_clip_rect(menu_rect);
    for (i, text) in texts.iter().enumerate() {
        let row_rect = Rect::from_min_size(
            pos2(
                menu_rect.min.x + 4.0,
                menu_rect.min.y + MENU_PAD + i as f32 * MENU_ROW_H - scroll,
            ),
            vec2(menu_w - 8.0, MENU_ROW_H),
        );
        if row_rect.max.y < menu_rect.min.y || row_rect.min.y > menu_rect.max.y {
            continue;
        }
        let is_selected = selected == Some(i);
        let bg = if is_selected {
            theme::accent_subtle()
        } else if active == Some(i) {
            theme::tile_hover()
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            clip.rect_filled(row_rect, cr(MENU_ROW_RADIUS), bg);
        }
        let cy = row_rect.center().y;
        let x = row_rect.min.x + 10.0;
        let fg = if is_selected {
            theme::accent()
        } else {
            theme::text_primary()
        };
        let tw = row_rect.width() - 34.0;
        let truncated = super::text_ink_left_ellipsis(
            &clip,
            Rect::from_min_size(pos2(x, cy - 10.0), vec2(tw, 20.0)),
            text,
            theme::text_body(),
            fg,
            tw,
        );
        let _ = truncated;
        if is_selected {
            text_ink_right(
                &clip,
                Rect::from_min_size(
                    pos2(row_rect.max.x - 26.0, cy - 10.0),
                    vec2(16.0, 20.0),
                ),
                "✓",
                theme::text_body(),
                theme::accent(),
                f32::INFINITY,
            );
        }
    }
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
    let enabled = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let base = face_bg.unwrap_or_else(theme::bg_select);
    let (bg, fg) = match trigger_state(
        enabled,
        resp.is_pointer_button_down_on(),
        resp.hovered(),
    ) {
        TriggerState::Disabled => (theme::control_disabled(), theme::text_disabled()),
        TriggerState::Active => (theme::control_active(), theme::text_primary()),
        TriggerState::Hover => (theme::control_hover(), theme::text_primary()),
        TriggerState::Normal => (base, theme::text_primary()),
    };
    let focused = resp.has_focus() && enabled;
    let open = resp.has_focus() || resp.is_pointer_button_down_on();
    let (border_w, border) = if open {
        (1.5, theme::border_focus())
    } else {
        trigger_border(focused)
    };
    if open {
        // 2px 柔蓝外环（Open/Focus 共用）。
        ui.painter().rect_stroke(
            rect.expand(2.0),
            cr(crate::layout::control::RADIUS + 2),
            Stroke::new(2.0, theme::accent_subtle()),
            egui::StrokeKind::Inside,
        );
    }
    let current_label = label(current);
    paint_popup_face(
        ui.painter(),
        rect,
        &current_label,
        bg,
        fg,
        fg,
        border,
        border_w,
    );
    let label_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(current_label.clone(), theme::text_body(), theme::text_primary())
            .size()
            .x
    });
    let resp = if label_w > rect.width() - 34.0 {
        resp.on_hover_text(current_label.clone())
    } else {
        resp
    };

    // 菜单用 Area 手绘：`egui::Popup::menu` 的子 Ui 实测画不出文字（底色能画、label 全丢），
    // 换成 Foreground 层的 Area 后完全正常，且宽度/位置完全可控。
    // 用**字符串定值 id**：`ui.make_persistent_id` 依赖 ui.id，行内 scope 变化时会丢状态。
    let open_id = egui::Id::unique(("padada-popup-open", id));
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let menu_id = egui::Id::unique(("padada-popup-menu", id));
    if resp.clicked() && enabled {
        open = !open;
    }
    // 规范 3.5：菜单行高 30、上下内距 4、菜单圆角 8、选中行圆角 6；
    // 菜单完整留在窗口内（Step 1 已废止 AppKit 的向右溢出裁切）。
    let row_h = MENU_ROW_H;
    let row_pad = MENU_PAD;
    let rows = items.len() + usize::from(footer.is_some());
    let sel_idx = items.iter().position(|it| it == current).unwrap_or(0) as f32;
    // 菜单宽度：触发器宽与"内容最宽 + 36"取大；高度封顶 280（超出滚动）。
    let texts: Vec<(String, bool)> = items
        .iter()
        .map(|it| (label(it), it == current))
        .chain(footer.map(|f| (f.to_owned(), false)))
        .collect();
    let widest = texts
        .iter()
        .map(|(t, _)| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(t.clone(), theme::text_body(), theme::text_primary())
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    let menu_w = menu_w.max(width).max(widest + 36.0);
    let content_h = rows as f32 * row_h + row_pad * 2.0;
    let menu_h = content_h.min(MENU_MAX_H);
    let screen = ui.ctx().content_rect();
    let menu_size = vec2(menu_w, menu_h);
    let menu_rect = Rect::from_min_size(
        menu_pos(rect, menu_size, screen),
        menu_size,
    );
    let scroll_id = egui::Id::unique(("padada-popup-scroll", id));
    let mut scroll: f32 = ui
        .ctx()
        .data(|d| d.get_temp(scroll_id))
        .unwrap_or(0.0);
    let max_scroll = (content_h - menu_h).max(0.0);
    scroll = scroll.clamp(0.0, max_scroll);
    let row_at = |p: Pos2, scroll: f32| -> Option<usize> {
        if menu_rect.x_range().contains(p.x) && p.y >= menu_rect.min.y + row_pad {
            let i = ((p.y - menu_rect.min.y - row_pad + scroll) / row_h).floor();
            if i >= 0.0 && (i as usize) < rows {
                return Some(i as usize);
            }
        }
        None
    };

    let mut out = None;
    let was_open = open;
    if open {
        // 键盘高亮：打开时定位到当前选中项。
        let kp_id = egui::Id::unique(("padada-popup-kp", id));
        if !was_open {
            ui.ctx().data_mut(|d| d.insert_temp(kp_id, sel_idx as usize));
        }
        let mut kp: usize = ui
            .ctx()
            .data(|d| d.get_temp(kp_id))
            .unwrap_or(sel_idx as usize);
        for key in [
            egui::Key::ArrowDown,
            egui::Key::ArrowUp,
            egui::Key::Home,
            egui::Key::End,
        ] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                kp = move_highlight(kp, rows, key);
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(kp_id, kp));

        let pointer = ui.input(|i| i.pointer.hover_pos());
        // 用 **press** 而不是 click：release 那一帧 `any_click()` 实测恒为 false
        // （点击被判成拖动），只有 `any_pressed()` 可靠。
        let (clicked, click_pos) =
            ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let hover_row = pointer.and_then(|p| row_at(p, scroll));
        let active_row = hover_row.or(Some(kp).filter(|k| *k < rows));
        // **Area 只用来“建立这一层”**：layer 不建立时，painter 提交的 mesh 会被整帧丢弃。
        // 这是踩了两轮的坑——`layer_painter` 单独用画不出任何东西，`Frame` 在
        // `interactable(false)` 的 Area 里也画不出。层建好之后全部用 `ui.painter()`
        // 直接按坐标提交，不 allocate、不依赖布局，几何完全可控。
        // 滚轮：指针在菜单内时滚动菜单（不传给页面）。
        if max_scroll > 0.0 {
            if let Some(pos) = pointer {
                if menu_rect.contains(pos) {
                    let delta = ui.input(|i| i.smooth_scroll_delta.y);
                    if delta.abs() > 0.0 {
                        scroll = (scroll - delta).clamp(0.0, max_scroll);
                        ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                    }
                }
            }
        }
        egui::Area::new(menu_id)
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                // 顶层先占住菜单矩形：下层开关/按钮收不到这次点击，修掉点击穿透。
                let _block = ui.allocate_rect(menu_rect, egui::Sense::click());
                let p = ui.painter();
                paint_menu_scrolled(
                    p,
                    menu_rect,
                    &texts.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>(),
                    texts.iter().position(|(_, selected)| *selected),
                    active_row,
                    scroll,
                );
            });

        // 键盘确认：Enter / Space 选中当前高亮行。
        for key in [egui::Key::Enter, egui::Key::Space] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                if kp < items.len() {
                    out = Some(Pick::Item(items[kp].clone()));
                } else if footer.is_some() {
                    out = Some(Pick::Footer);
                }
                if out.is_some() {
                    open = false;
                }
            }
        }

        if clicked && out.is_none() {
            if let Some(pos) = click_pos {
                if let Some(i) = row_at(pos, scroll) {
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
        // consume_key：Esc 只关菜单，不连带关设置窗口。
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));
    out
}

/// 下拉选择结果。`Footer` 是「恢复默认」这类动作项 —— 真机它是菜单最后一项，
/// 点完落成某个预设（标签也变回那一项），所以它不进 `items` 列表。
pub enum Pick<T> {
    Item(T),
    Footer,
}


#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(760.0, 560.0))
    }

    #[test]
    fn menu_never_leaves_window() {
        let size = vec2(200.0, 120.0);
        for (bx, by) in [(0.0, 0.0), (550.0, 0.0), (550.0, 500.0), (300.0, 250.0)] {
            let button = Rect::from_min_size(pos2(bx, by), vec2(150.0, 28.0));
            let p = menu_pos(button, size, screen());
            assert!(p.x >= 4.0 && p.x + size.x <= 756.0, "x 越界: {p:?}");
            assert!(p.y >= 4.0 && p.y + size.y <= 556.0, "y 越界: {p:?}");
        }
    }

    #[test]
    fn trigger_has_five_states_and_spec_metrics() {
        assert_eq!(MENU_ROW_H, 34.0);
        assert_eq!(MENU_PAD, 6.0);
        assert_eq!(MENU_RADIUS, 12);
        assert_eq!(MENU_ROW_RADIUS, 7);
        assert_eq!(trigger_state(false, true, true), TriggerState::Disabled);
        assert_eq!(trigger_state(true, true, true), TriggerState::Active);
        assert_eq!(trigger_state(true, false, true), TriggerState::Hover);
        assert_eq!(trigger_state(true, false, false), TriggerState::Normal);
        assert_eq!(trigger_border(true).0, 1.5);
        assert_eq!(trigger_border(false).0, 1.0);
    }

    #[test]
    fn menu_drops_below_unless_no_room_then_flips_above() {
        let size = vec2(200.0, 120.0);
        let top = Rect::from_min_size(pos2(100.0, 40.0), vec2(150.0, 28.0));
        let p = menu_pos(top, size, screen());
        assert_eq!(p.y, 40.0 + 28.0 + 4.0, "默认应在按钮下方");

        let bottom = Rect::from_min_size(pos2(100.0, 480.0), vec2(150.0, 28.0));
        let p = menu_pos(bottom, size, screen());
        assert_eq!(p.y, 480.0 - 120.0 - 4.0, "底边放不下应翻到按钮上方");
        assert!(p.y + size.y <= bottom.min.y);
    }

    #[test]
    fn keyboard_highlight_wraps() {
        assert_eq!(move_highlight(0, 4, egui::Key::ArrowDown), 1);
        assert_eq!(move_highlight(3, 4, egui::Key::ArrowDown), 0);
        assert_eq!(move_highlight(0, 4, egui::Key::ArrowUp), 3);
        assert_eq!(move_highlight(2, 4, egui::Key::Home), 0);
        assert_eq!(move_highlight(1, 4, egui::Key::End), 3);
        assert_eq!(move_highlight(1, 0, egui::Key::ArrowDown), 0);
    }
}
