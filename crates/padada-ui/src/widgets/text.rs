//! 文字原语：页面标题与按 ink（墨迹）对齐的三种文字摆放。

use egui::{vec2, Align2, Color32, Painter, Rect, Sense, Ui};

use crate::theme;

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
        theme::text_page_title(),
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

/// 左对齐、**单行省略**、按墨迹垂直居中；返回是否被截断（供 tooltip 使用）。
///
/// 下拉触发器、菜单项与路径这类"不许折行、不许撑爆"的文字统一走这里。
pub fn text_ink_left_ellipsis(
    p: &Painter,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_w: f32,
) -> bool {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_w.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    let galley = p.ctx().fonts_mut(|f| f.layout_job(job));
    let truncated = galley.elided;
    let ink = galley.mesh_bounds;
    let pos = egui::pos2(rect.min.x - ink.min.x, rect.center().y - ink.center().y);
    p.galley(pos, galley, color);
    truncated
}
