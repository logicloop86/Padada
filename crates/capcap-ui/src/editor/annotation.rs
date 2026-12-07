//! 标注绘制：工具名、单条标注光栅化、选中态高亮框。

use capcap_core::i18n::tr;
use capcap_core::{Annotation, AnnotationKind, Lang, Pt, Rect, Tool};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect as ERect, Stroke};

use crate::theme::{self, cr};

pub fn tool_name(tool: Tool, lang: Lang) -> &'static str {
    match tool {
        Tool::Select => tr(lang, "选择", "Select"),
        Tool::Rect => tr(lang, "矩形", "Rectangle"),
        Tool::Ellipse => tr(lang, "椭圆", "Ellipse"),
        Tool::Line => tr(lang, "直线", "Line"),
        Tool::Arrow => tr(lang, "箭头", "Arrow"),
        Tool::Pen => tr(lang, "画笔", "Pen"),
        Tool::Highlighter => tr(lang, "高亮笔", "Highlighter"),
        Tool::Mosaic => tr(lang, "马赛克", "Mosaic"),
        Tool::Blur => tr(lang, "模糊", "Blur"),
        Tool::Text => tr(lang, "文字", "Text"),
        Tool::Number => tr(lang, "序号", "Number"),
        Tool::Eraser => tr(lang, "橡皮擦", "Eraser"),
    }
}

/// 把一条标注画到屏幕上（草稿 / 选中态预览都用它）。
pub fn paint_annotation(
    painter: &egui::Painter,
    a: &Annotation,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
    spx: f32,
    color_hint: Color32,
) {
    let color = theme::to_color(a.color);
    let _ = color_hint;
    let width = (a.width * spx).max(1.0);

    match &a.kind {
        AnnotationKind::Rect => {
            if a.points.len() >= 2 {
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                if a.filled {
                    painter.rect_filled(r, cr(0), color);
                } else {
                    painter.rect_stroke(r, cr(0), Stroke::new(width, color), egui::StrokeKind::Middle);
                }
            }
        }
        AnnotationKind::Ellipse => {
            if a.points.len() >= 2 {
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                if a.filled {
                    painter.add(egui::Shape::ellipse_filled(r.center(), r.size() / 2.0, color));
                } else {
                    painter.add(egui::Shape::ellipse_stroke(
                        r.center(),
                        r.size() / 2.0,
                        Stroke::new(width, color),
                    ));
                }
            }
        }
        AnnotationKind::Line => {
            if a.points.len() >= 2 {
                painter.line_segment(
                    [to_screen(a.points[0]), to_screen(a.points[1])],
                    Stroke::new(width, color),
                );
            }
        }
        AnnotationKind::Arrow => {
            if a.points.len() >= 2 {
                let from = to_screen(a.points[0]);
                let to = to_screen(a.points[1]);
                let dir = to - from;
                let len = dir.length().max(0.001);
                let unit = dir / len;
                let head_len = (a.width * 3.6 * spx).max(9.0).min(len * 0.6);
                let base = to - unit * head_len;
                painter.line_segment([from, base], Stroke::new(width, color));
                let normal = vec2(-unit.y, unit.x) * (head_len * 0.38);
                painter.add(egui::Shape::convex_polygon(
                    vec![to, base + normal, base - normal],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        AnnotationKind::Pen | AnnotationKind::Highlighter => {
            if a.points.len() >= 2 {
                let pts: Vec<egui::Pos2> = a.points.iter().map(|p| to_screen(*p)).collect();
                let w = if matches!(a.kind, AnnotationKind::Highlighter) {
                    width * 4.0
                } else {
                    width
                };
                let c = if matches!(a.kind, AnnotationKind::Highlighter) {
                    color.gamma_multiply(0.42)
                } else {
                    color
                };
                painter.add(egui::Shape::line(pts, Stroke::new(w, c)));
            }
        }
        AnnotationKind::Mosaic | AnnotationKind::Blur => {
            if a.points.len() >= 2 {
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                if matches!(a.kind, AnnotationKind::Mosaic) {
                    painter.rect_filled(r, cr(0), Color32::from_black_alpha(40));
                    let cell = (a.block * spx).max(3.0);
                    let mut y = r.min.y;
                    while y < r.max.y {
                        let mut x = r.min.x;
                        while x < r.max.x {
                            painter.rect_filled(
                                ERect::from_min_size(pos2(x, y), vec2(cell - 1.0, cell - 1.0)),
                                cr(0),
                                Color32::from_white_alpha(16),
                            );
                            x += cell;
                        }
                        y += cell;
                    }
                    painter.rect_stroke(r, cr(0), Stroke::new(1.0, color.gamma_multiply(0.8)), egui::StrokeKind::Inside);
                } else {
                    painter.rect_filled(r, cr(0), Color32::from_white_alpha(20));
                    painter.rect_stroke(r, cr(0), Stroke::new(1.0, color.gamma_multiply(0.8)), egui::StrokeKind::Inside);
                }
            }
        }
        AnnotationKind::Text(t) => {
            if let Some(anchor) = a.points.first() {
                let pos = to_screen(*anchor);
                let fs = (a.font_size * spx).max(6.0);
                let display = if t.is_empty() { "输入文字…" } else { t.as_str() };
                let c = if t.is_empty() { color.gamma_multiply(0.6) } else { color };
                painter.text(pos, Align2::LEFT_TOP, display, FontId::proportional(fs), c);
            }
        }
        AnnotationKind::Number(n) => {
            if let Some(anchor) = a.points.first() {
                let c = to_screen(*anchor);
                let r = (a.badge_radius() * spx).max(8.0);
                painter.circle_filled(c, r, color);
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    n.to_string(),
                    FontId::proportional((r * 1.15).max(8.0)),
                    Color32::WHITE,
                );
            }
        }
    }

    // 选中态：虚线包围盒 + 四角手柄
    let b = a.bounds();
    let br = ERect::from_min_max(to_screen(Pt::new(b.x, b.y)), to_screen(Pt::new(b.right(), b.bottom())));
    let _ = br;
}

/// 选中框四角手柄的中心（屏幕坐标）。
///
/// 绘制与命中必须共用这一份几何：早先画框和试命中各算一遍，
/// 拖手柄时会出现"画在这里、点在别处"的偏移。
pub fn selection_handles(
    bounds: Rect,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
) -> [egui::Pos2; 4] {
    let r = ERect::from_min_max(
        to_screen(Pt::new(bounds.x, bounds.y)),
        to_screen(Pt::new(bounds.right(), bounds.bottom())),
    )
    .expand(3.0);
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// 选中标注的高亮框（单独暴露，避免影响普通绘制路径）。
pub fn paint_selection_box(painter: &egui::Painter, bounds: Rect, to_screen: &impl Fn(Pt) -> egui::Pos2) {
    let r = ERect::from_min_max(
        to_screen(Pt::new(bounds.x, bounds.y)),
        to_screen(Pt::new(bounds.right(), bounds.bottom())),
    )
    .expand(3.0);
    painter.rect_stroke(
        r,
        cr(2),
        Stroke::new(1.0, theme::accent().gamma_multiply(0.9)),
        egui::StrokeKind::Outside,
    );
    for p in selection_handles(bounds, to_screen) {
        painter.rect_filled(ERect::from_center_size(p, vec2(5.0, 5.0)), cr(0), theme::accent());
    }
}
