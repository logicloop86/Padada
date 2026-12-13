//! 文件与输出页的路径行与小按钮。

use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme::{self, cr};

use super::{text_ink_centered, text_ink_left, CONTROL_H, ROW_PAD};

// ---- 小按钮与路径行（文件与输出页）----

/// 行内小按钮（真机「选择」「显示」：高 20、圆角 6、左右 padding 8、11pt）。
/// 全项目只此一份，禁止页面里再 `ui.button` 自造小按钮。
pub fn small_button(ui: &mut Ui, label: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::text_sub(),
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
        theme::text_sub(),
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
        theme::text_body(),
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

/// 按钮组左沿（路径文字可用的右边界）。
fn group_left(rect: Rect) -> f32 {
    use crate::layout::files::{BTN_GAP, BTN_W, BTN_RIGHT};
    rect.max.x - BTN_RIGHT - (BTN_W * 2.0 + BTN_GAP) - 8.0
}

/// 超长文本中间省略：保留头尾，放不下就整体省略成 `…`。
pub fn ellipsize(text: &str, max_w: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 2 {
        return "…".to_owned();
    }
    for keep in (1..chars.len()).rev() {
        let head = (keep + 1) / 2;
        let tail = keep / 2;
        let mut s: String = chars[..head].iter().collect();
        s.push('…');
        s.extend(chars[chars.len() - tail..].iter());
        if measure(&s) <= max_w {
            return s;
        }
    }
    "…".to_owned()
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
        theme::text_body_medium(),
        theme::text(),
        f32::INFINITY,
    );

    // 路径文字：左对齐固定在路径列，超长中间省略；悬停显示完整路径。
    let p = ui.painter();
    let max_w = (group_left(rect) - (rect.min.x + PATH_DX) - 8.0).max(40.0);
    let shown = ellipsize(path_text, max_w, |s| {
        p.layout_no_wrap(s.to_owned(), theme::text_sub(), theme::text_dim())
            .size()
            .x
    });
    let path_rect = Rect::from_min_size(
        pos2(rect.min.x + PATH_DX, rect.min.y),
        vec2(max_w, rect.height()),
    );
    ui.interact(path_rect, row_id.with("path-hover"), Sense::hover())
        .on_hover_text(path_text);
    let galley = p.layout_no_wrap(shown, theme::text_sub(), theme::text_dim());
    let gh = galley.size().y;
    let ink_dy = p
        .layout_no_wrap("Hg".to_owned(), theme::text_sub(), theme::text_dim())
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
            theme::text_sub(),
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_path_is_middle_elided() {
        let measure = |s: &str| s.chars().count() as f32 * 10.0;
        let s = ellipsize("C:/Users/dd420/Documents/screenshots/very-long-folder", 120.0, measure);
        assert!(s.contains('…'));
        assert!(measure(&s) <= 120.0);
        assert!(s.starts_with("C:/") && s.ends_with("older"));
        assert_eq!(ellipsize("short", 120.0, measure), "short");
    }
}
